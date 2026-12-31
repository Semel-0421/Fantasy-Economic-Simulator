//! R-45/R-52: the merchant pass pays for an arrival before releasing it from carriage.
//! The after-pass hook records the sale and places the accepted lots on the shelf.
use super::payment::record_supply_sale;
use super::supply_week::{advance_draw, Row};
use super::{account, SupplyContractBroken};
use crate::agents::cargo::CargoLot;
use crate::agents::contracts::ContractTable;
use crate::agents::intermediation::{DeliveryTerm, Settlement, TitleEvent};
use crate::context::SimContext;
use crate::economy::markets::lot_owner_currency;
use crate::economy::MarketStore;
use crate::stats::{Account, GoodsRecord};
use crate::world::{node_currency, NodeTable, WorldState};
use fes_core::Fx;
use std::collections::BTreeMap;

/// Supply rows read by the merchant job while its cash and freight columns are detached.
#[derive(Default)]
pub(crate) struct SupplyIntake {
    pub(crate) deposit_share: Fx,
    pub(crate) rows: BTreeMap<i32, SupplyIntakeRow>,
    pub(crate) legs: BTreeMap<i32, i32>,
}

pub(crate) struct SupplyIntakeRow {
    pub(crate) seller: Account,
    pub(crate) buyer: Account,
    pub(crate) unit: i64,
    pub(crate) prepaid: i64,
    pub(crate) stopped: bool,
    pub(crate) expiry: i32,
    pub(crate) legs: Vec<i32>,
}

impl SupplyIntake {
    pub(crate) fn read(world: &WorldState, deposit_share: Fx) -> Self {
        let mut intake = Self {
            deposit_share,
            ..Self::default()
        };
        let Some(table) = world.try_get::<ContractTable>() else {
            return intake;
        };
        for r in 0..table.count() {
            let row = Row::read(table, r);
            let terms = &table.intermediation.supply[&row.id];
            if row.term != DeliveryTerm::SupplierCarries || terms.dispatch_schedule.is_empty() {
                continue;
            }
            let legs = terms
                .dispatch_schedule
                .iter()
                .map(|dispatch| dispatch.shipment)
                .collect::<Vec<_>>();
            intake.legs.extend(legs.iter().map(|&leg| (leg, row.id)));
            intake.rows.insert(
                row.id,
                SupplyIntakeRow {
                    seller: account(row.seller),
                    buyer: account(row.buyer),
                    unit: row.unit,
                    prepaid: table.prepaid[r],
                    stopped: terms.closed_turn.is_some(),
                    expiry: table.end_turn[r],
                    legs,
                },
            );
        }
        intake
    }
}

impl SupplyIntakeRow {
    pub(crate) fn draw(&self, share: Fx) -> impl Fn(i64) -> i64 + 'static {
        let (prepaid, unit) = (self.prepaid, self.unit);
        move |qty| advance_draw(share, prepaid, qty, unit)
    }
}

/// One supplier-carried leg's physical intake and its already posted cash.
pub(crate) struct SupplyArrival {
    pub(crate) leg: i32,
    pub(crate) cell: usize,
    pub(crate) owner: Account,
    pub(crate) row: Option<i32>,
    pub(crate) units: i32,
    pub(crate) purchased: i32,
    pub(crate) draw: i64,
    pub(crate) payment: i64,
    pub(crate) breach: Option<(i32, i64)>,
    pub(crate) lots: Vec<CargoLot>,
}

impl SupplyArrival {
    pub(crate) fn new(leg: i32, cell: usize, owner: Account, units: i32) -> Self {
        Self {
            leg,
            cell,
            owner,
            row: None,
            units,
            purchased: 0,
            draw: 0,
            payment: 0,
            breach: None,
            lots: Vec::new(),
        }
    }
}

/// Record each arrival in execution order, consuming the shelf room reserved by carriage.
pub(crate) fn accept_supply_arrivals(ctx: &mut SimContext, arrivals: Vec<SupplyArrival>) {
    for arrival in arrivals {
        ctx.world
            .get_mut::<MarketStore>()
            .lots
            .release_intake_room(arrival.cell, arrival.units);
        accept(ctx, arrival);
    }
}

fn consign(ctx: &mut SimContext, cell: usize, owner: Account, lot: CargoLot) {
    let nodes = ctx.services.get::<NodeTable>();
    let owner_currency = lot_owner_currency(&ctx.world, nodes, owner);
    let shelf = ctx.world.get_mut::<MarketStore>();
    assert!(
        shelf.consign_owned_at(cell, owner, lot.units, lot.basis, lot.basis_currency),
        "the carriage intake reserved the shelf room"
    );
    shelf.seal_last(cell, lot.mark);
    let market = shelf.market_for_cell(cell);
    if owner_currency != Some(node_currency(nodes, market)) {
        shelf.lots.reserve_for_foreign_settlement(cell, owner);
    }
}

fn accept(ctx: &mut SimContext, arrival: SupplyArrival) {
    let Some(id) = arrival.row else {
        for lot in arrival.lots {
            consign(ctx, arrival.cell, arrival.owner, lot);
        }
        return;
    };
    let turn = ctx.turn();
    let table = ctx.world.get::<ContractTable>();
    let r = table
        .intermediation
        .supply_ids
        .iter()
        .position(|&row_id| row_id == id)
        .expect("the intake's supply row is still active");
    let row = Row::read(table, r);
    let currency = node_currency(ctx.services.get::<NodeTable>(), row.to_node);
    place_arrival(ctx, &arrival, row, currency);
    let table = ctx.world.get_mut::<ContractTable>();
    table.prepaid[r] -= arrival.draw;
    let terms = table.intermediation.supply.get_mut(&id).unwrap();
    terms.advance_applied += arrival.draw;
    terms.settled_units += arrival.purchased;
    if arrival.purchased > 0 {
        terms.settlements.push(settlement(
            turn,
            currency,
            arrival.purchased,
            arrival.payment,
        ));
        terms.title_events.push(TitleEvent {
            turn,
            lot: arrival.leg,
            owner: account(row.buyer),
            units: arrival.purchased,
        });
    }
    if arrival.units > arrival.purchased {
        terms.settlements.push(settlement(
            turn,
            currency,
            arrival.units - arrival.purchased,
            0,
        ));
    }
    if let Some((units, unpaid)) = arrival.breach {
        terms.closed_turn = Some(turn);
        ctx.events.publish(SupplyContractBroken {
            seller: row.seller,
            buyer: row.buyer,
            responsible: row.buyer,
            undelivered: i64::from(units),
            unpaid,
        });
    }
}

fn place_arrival(ctx: &mut SimContext, arrival: &SupplyArrival, row: Row, currency: i32) {
    let turn = ctx.turn();
    let (buyer, seller) = (account(row.buyer), account(row.seller));
    let good = ctx.world.get::<MarketStore>().cell_good[arrival.cell];
    let mut purchased = arrival.purchased;
    for mut lot in arrival.lots.iter().copied() {
        let sold = purchased.min(lot.units);
        if sold > 0 {
            let mut acquired = lot.allocate(sold);
            lot.units -= sold;
            if let Some((remaining, sold_basis)) = lot.basis.as_mut().zip(acquired.basis) {
                remaining.subtract(sold_basis);
            }
            let qty = i64::from(sold);
            let sale = GoodsRecord {
                seller,
                buyer,
                good,
                qty,
                value: qty * row.unit,
                turn,
            };
            acquired.basis =
                record_supply_sale(ctx, sale, acquired.basis, acquired.basis_currency, currency);
            acquired.basis_currency = None;
            consign(ctx, arrival.cell, buyer, acquired);
            purchased -= sold;
        }
        if lot.units > 0 {
            consign(ctx, arrival.cell, arrival.owner, lot);
        }
    }
}

fn settlement(turn: i32, currency: i32, units: i32, payment: i64) -> Settlement {
    Settlement {
        turn,
        currency,
        units,
        payment,
        refund: 0,
        damages: 0,
        penalty: 0,
    }
}
