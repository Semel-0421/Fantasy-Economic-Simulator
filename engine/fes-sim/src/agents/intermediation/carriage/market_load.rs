//! R-43: one supply dispatch is one carriage contract. Procured market lots keep their title and
//! basis and go straight into transit on the signed leg: detailed mode loads them onto the
//! carrying row; aggregate mode stages them, titled and reserved, on the carrying row's own holder
//! at the origin for the aggregate departure. The supply row itself never holds stock.
use super::dispatch::{
    aggregate_load_room, carriage_weeks, carrier_source, detailed_load_room, invalid, signed_terms,
    DetailedOrder, Signing,
};
use super::quote::CarriageMode;
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::intermediation::relocation::row_is_committed;
use crate::agents::intermediation::{
    AggregateCarriage, CarriageAssignment, CarriageIntake, CarriageProgress, Escrow, RiskTerms,
    SettlementStatus,
};
use crate::agents::merchants::exits::dormancy::rests;
use crate::agents::requests::RequestBoard;
use crate::agents::{AgentTable, CargoTable, ContractTable};
use crate::economy::markets::LotFill;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::{SimContext, SimError};

/// Move a titled lot onto the carrying holder. Direct facility shipments keep the delivery
/// title without a carriage contract ID.
pub(super) fn stage_titled_cargo(
    cargo: &mut CargoTable,
    holder: i32,
    good: i32,
    lot: CargoLot,
    owner: Account,
    contract: Option<i32>,
    loading_node: Option<i32>,
) {
    let titled = match contract {
        Some(id) => lot.with_carriage_title(owner, id, false),
        None => lot.with_delivery_title(owner),
    };
    cargo.add_lot(
        holder,
        good,
        loading_node.map_or(titled, |node| titled.with_loading_node(node)),
    );
}

/// Aggregate loads reserve the carrying holder at origin. Detailed loads mark the loading node.
pub(super) fn stage_market_lots(
    cargo: &mut CargoTable,
    holder: i32,
    good: i32,
    contract: i32,
    loading_node: Option<i32>,
    lots: impl IntoIterator<Item = LotFill>,
) {
    for fill in lots {
        stage_titled_cargo(
            cargo,
            holder,
            good,
            CargoLot::in_currency(fill.units, fill.basis, fill.basis_currency),
            fill.owner,
            Some(contract),
            loading_node,
        );
    }
}

/// One supply leg before signing. `carrier` is the carrier or trading-company group, or, for a
/// merchant-row party carrying with its own vehicle (R-46), the carrying row itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MarketLeg {
    pub shipper: Account,
    pub carrier: Account,
    pub row: i32,
    pub destination: i32,
    pub good: i32,
    pub unit_price: i64,
    pub freight: i64,
    pub risk: RiskTerms,
}

impl MarketLeg {
    fn order(&self, units: i32) -> DetailedOrder {
        DetailedOrder {
            shipper: self.shipper,
            carrier: match self.carrier {
                Account::Group(group) => group,
                _ => -1,
            },
            row: self.row,
            source_holder: merchant_holder(self.row),
            destination: self.destination,
            intake: CarriageIntake::MarketShelf,
            good: self.good,
            units,
            unit_price: self.unit_price,
            freight: self.freight,
            risk: self.risk.clone(),
        }
    }

    fn self_carried(&self) -> bool {
        self.carrier == Account::Merchant(self.row) && self.shipper == self.carrier
    }
}

/// The units the leg's row can take this week toward the destination, or `None` when the row
/// cannot carry for this carrier now.
pub(crate) fn market_leg_room(ctx: &SimContext, leg: &MarketLeg) -> Option<i32> {
    let aggregate = CarriageMode::for_row(ctx, leg.row)?.aggregate();
    let source = leg_source(ctx, leg, aggregate).ok()?;
    carriage_weeks(ctx, source, leg.destination, aggregate)?;
    let order = leg.order(0);
    Some(if aggregate {
        aggregate_load_room(ctx, &order)
    } else {
        detailed_load_room(ctx, leg.row, leg.destination, leg.good)
    })
}

/// Where the leg's row stands to load, after the same availability checks as a signed shipment.
pub(crate) fn leg_source(
    ctx: &SimContext,
    leg: &MarketLeg,
    aggregate: bool,
) -> Result<i32, SimError> {
    match leg.carrier {
        Account::Group(group) => carrier_source(ctx, leg.row, group, aggregate),
        _ if leg.self_carried() => self_source(ctx, leg.row),
        _ => Err(invalid(
            "a supply leg is carried by a group or by its own row",
        )),
    }
}

fn self_source(ctx: &SimContext, row: i32) -> Result<i32, SimError> {
    let world = &ctx.world;
    let agents = world.get::<AgentTable>();
    let at = usize::try_from(row).map_err(|_| invalid("unknown carrying row"))?;
    let source = *agents
        .node
        .get(at)
        .ok_or_else(|| invalid("unknown carrying row"))?;
    let table = world.get::<ContractTable>();
    let busy = table.detailed_carriage.iter().any(|(&id, assignment)| {
        assignment.row == row
            && table.intermediation.carriage[&id].status != SettlementStatus::Closed
            && table.intermediation.carriage[&id].carrier != Account::Merchant(row)
    });
    if agents.mode[at] != MODE_AUTOMATED
        || agents.destination[at] >= 0
        || row_is_committed(world, row)
        || rests(world, row)
        || table.intermediation.employment.contains_key(&row)
        || world.get::<RequestBoard>().lot_of(row).is_some()
        || busy
    {
        return Err(invalid("self-carrying row is unavailable"));
    }
    Ok(source)
}

/// A screened dispatch. Procurement and title may change after screening, but the caller
/// must keep the freight in the shipper's spending budget until this leg is committed.
pub(crate) struct PreparedMarketLeg {
    order: DetailedOrder,
    carrier: Account,
    aggregate: bool,
    signing: Signing,
}

pub(crate) fn prepare_market_leg(
    ctx: &SimContext,
    leg: &MarketLeg,
    units: i32,
) -> Result<PreparedMarketLeg, SimError> {
    let order = leg.order(units);
    let aggregate = CarriageMode::for_row(ctx, leg.row)
        .ok_or_else(|| invalid("unknown carrying row"))?
        .aggregate();
    if order.units <= 0 || order.unit_price < 0 || order.freight < 0 {
        return Err(invalid("invalid supply leg quantity or money terms"));
    }
    let source = leg_source(ctx, leg, aggregate)?;
    let nodes = ctx.services.get::<NodeTable>();
    if source == leg.destination || (leg.destination as usize) >= nodes.count() {
        return Err(invalid("invalid supply leg route"));
    }
    let travel = carriage_weeks(ctx, source, leg.destination, aggregate)
        .ok_or_else(|| invalid("no carriage route to the supply destination"))?;
    let deadline = ctx
        .turn()
        .checked_add(travel)
        .and_then(|turn| turn.checked_add(order.risk.deadline_margin))
        .ok_or_else(|| invalid("supply leg deadline overflows"))?;
    let replacement_deadline = deadline
        .checked_add(order.risk.replacement_weeks)
        .ok_or_else(|| invalid("supply leg replacement deadline overflows"))?;
    let next = ctx
        .world
        .get::<ContractTable>()
        .intermediation
        .next_contract_id;
    if !(0..=i32::MAX - 2).contains(&next) {
        return Err(invalid("cannot allocate supply leg IDs"));
    }
    let room = if aggregate {
        aggregate_load_room(ctx, &order)
    } else {
        detailed_load_room(ctx, leg.row, leg.destination, leg.good)
    };
    if room < order.units {
        return Err(invalid("supply leg exceeds the carrying row's room"));
    }
    if leg
        .shipper
        .spendable(&ctx.world)
        .is_none_or(|cash| cash.max(0) < order.freight)
    {
        return Err(invalid("shipper cannot fund the supply leg escrow"));
    }
    let principal_node = leg.shipper.node(&ctx.world);
    Ok(PreparedMarketLeg {
        order,
        carrier: leg.carrier,
        aggregate,
        signing: Signing {
            source,
            principal_node,
            currency: node_currency(nodes, principal_node),
            deadline,
            replacement_deadline,
        },
    })
}

/// Sign the screened supply leg with its procured and titled lots.
pub(crate) fn commit_market_leg(
    ctx: &mut SimContext,
    prepared: PreparedMarketLeg,
    lots: Vec<LotFill>,
) -> i32 {
    let PreparedMarketLeg {
        order,
        carrier,
        aggregate,
        signing,
    } = prepared;
    assert!(lots
        .iter()
        .all(|lot| lot.units > 0 && lot.owner == order.shipper));
    assert_eq!(
        lots.iter().map(|lot| i64::from(lot.units)).sum::<i64>(),
        i64::from(order.units),
        "screened supply leg's actual lots"
    );
    let holder = merchant_holder(order.row);
    let table = ctx.world.get_mut::<ContractTable>();
    let state = &mut table.intermediation;
    let id = state.allocate_contract_id();
    let replacement_dispatch = state.allocate_contract_id();
    state.escrows.insert(
        id,
        Escrow {
            principal: order.shipper,
            currency: signing.currency,
            node: signing.principal_node,
            balance: 0,
        },
    );
    let mut terms = signed_terms(&order, &signing, id, order.shipper, aggregate);
    terms.carrier = carrier;
    state.carriage.insert(id, terms);
    table.detailed_carriage.insert(
        id,
        CarriageAssignment {
            row: order.row,
            destination: order.destination,
            good: order.good,
            deadline_value: None,
            replacement_losses: Vec::new(),
        },
    );
    table.carriage_progress.insert(
        id,
        CarriageProgress::new(CarriageIntake::MarketShelf, id, replacement_dispatch),
    );
    if aggregate {
        table.aggregate_carriage.insert(
            id,
            AggregateCarriage {
                source_holder: holder,
                origin: signing.source,
                replacement_ready: None,
            },
        );
    }
    if order.freight > 0 {
        let start = ctx.world.journal.records().len();
        let paid = transfer(
            &mut ctx.world,
            order.shipper,
            Account::ContractEscrow(id),
            order.freight,
            TransferKind::InternalFunding,
        );
        assert_eq!(paid, order.freight, "screened supply leg escrow");
        let end = ctx.world.journal.records().len();
        ctx.world.journal.link_carriage(start..end, &[(id, id)]);
    }
    stage_market_lots(
        ctx.world.get_mut::<CargoTable>(),
        holder,
        order.good,
        id,
        (!aggregate).then_some(signing.source),
        lots,
    );
    id
}
