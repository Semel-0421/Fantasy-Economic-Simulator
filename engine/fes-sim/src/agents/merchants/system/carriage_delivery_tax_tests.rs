use super::*;
use crate::agents::intermediation::tax::TaxEntryKind;
use crate::world::WorldState;

struct OneEarning {
    id: i32,
    shipper: Account,
    carrier: i32,
    destination: i32,
    currency: i32,
}

fn assert_one_earning(world: &WorldState, expected: &OneEarning) {
    let OneEarning {
        id,
        shipper,
        carrier,
        destination,
        currency,
    } = *expected;
    let evidence: Vec<_> = world.journal.freight_services().collect();
    assert_eq!(evidence.len(), 1);
    let (_, entry, delivery) = evidence[0];
    assert_eq!(
        (entry.week, entry.payer, entry.payee, entry.amount),
        (0, shipper, Account::Group(carrier), 10)
    );
    assert_eq!(
        (
            delivery.contract,
            delivery.dispatch,
            delivery.destination,
            delivery.currency,
            delivery.unallocated_fee,
        ),
        (id, id, destination, currency, 1)
    );
}

#[test]
fn freight_is_earned_before_blocked_payment_and_only_once_across_reload() {
    use crate::agents::intermediation::{Loss, LossCause};

    let (mut rig, id, _, destination) = raid_replacement_rig(12, 0);
    let ctx = rig.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let currency = node_currency(nodes, destination);
    let foreign = (0..nodes.count() as i32)
        .find(|&node| node_currency(nodes, node) != currency)
        .unwrap();
    let foreign_currency = node_currency(nodes, foreign);
    let table = ctx.world.get_mut::<ContractTable>();
    let terms = table.intermediation.carriage.get_mut(&id).unwrap();
    // Eighty accepted units earn nine coins. The two units allowed on closure earn one
    // more, so delivered units alone cannot reconstruct the prior accrual after loading.
    terms.signed_units = 82;
    terms.losses = vec![Loss {
        cause: LossCause::Spoilage,
        units: 2,
    }];
    terms.allowance_units = 2;
    terms.freight = 10;
    let shipper = terms.shipper;
    let Account::Group(carrier) = terms.carrier else {
        unreachable!()
    };
    table.intermediation.escrows.get_mut(&id).unwrap().balance = 10;
    ctx.world.get_mut::<GroupTable>().node[u(carrier)] = foreign;
    ctx.world.get_mut::<BankState>().international_reserve[u(foreign_currency)] = 0;
    ctx.world
        .get_mut::<CurrencyState>()
        .exchange_rate
        .fill(Fx::ONE);
    rig.system.caches.prepare_coins(ctx);
    run_carriage(&mut rig, 0);

    let ctx = rig.sim.context();
    let table = ctx.world.get::<ContractTable>();
    assert_eq!(table.intermediation.carriage[&id].delivered_units, 80);
    assert_eq!(table.carriage_progress[&id].original_paid, 0);
    assert_eq!(table.earned_freight_unpaid.get(&id), Some(&10));
    let earning = OneEarning {
        id,
        shipper,
        carrier,
        destination,
        currency,
    };
    assert_one_earning(&ctx.world, &earning);
    rig.sim = Simulation::load(
        (*ctx.services.database).clone(),
        (*ctx.services.map).clone(),
        &rig.sim.save(),
    )
    .unwrap();
    run_carriage(&mut rig, 1);
    assert_one_earning(rig.sim.world(), &earning);
    assert_eq!(
        rig.sim.world().get::<ContractTable>().carriage_progress[&id].original_paid,
        0
    );
    rig.sim
        .context_mut()
        .world
        .get_mut::<BankState>()
        .international_reserve[u(foreign_currency)] = 100;
    run_carriage(&mut rig, 2);
    assert_one_earning(rig.sim.world(), &earning);
    let table = rig.sim.world().get::<ContractTable>();
    assert_eq!(table.carriage_progress[&id].original_paid, 10);
    assert!(table.earned_freight_unpaid.is_empty());
    assert_eq!(
        table.intermediation.carriage[&id].status,
        SettlementStatus::Closed
    );
}

#[test]
fn detailed_freight_is_deducted_in_sale_cost_only() {
    use crate::economy::markets::InventoryBasis;

    let (mut rig, id, _, destination) = raid_replacement_rig(12, 0);
    let world = &mut rig.sim.context_mut().world;
    let table = world.get_mut::<ContractTable>();
    let terms = table.intermediation.carriage.get_mut(&id).unwrap();
    terms.signed_units = 80;
    terms.losses.clear();
    terms.allowance_units = 0;
    terms.freight = 10;
    let owner = terms.owner;
    let currency = terms.currency;
    table.intermediation.escrows.get_mut(&id).unwrap().balance = 10;
    let cargo = world.get_mut::<crate::agents::CargoTable>();
    let holder = merchant_holder(rig.group as i32);
    for mut lot in cargo.take_carriage(holder, rig.good, Some(id), 80) {
        lot.basis = Some(InventoryBasis {
            book: 60,
            group: None,
            tax: None,
        });
        lot.basis_currency = Some(currency);
        cargo.add_lot(holder, rig.good, lot);
    }
    open_carriage_tax(&mut rig, owner, currency);

    run_carriage(&mut rig, 0);
    accrue_carriage_tax(&mut rig);
    assert!(carriage_tax_deductions(&rig, owner).is_empty());

    sell_carried_lot(&mut rig, destination, 80, 1);
    accrue_carriage_tax(&mut rig);
    assert_eq!(
        carriage_tax_deductions(&rig, owner),
        [(1, TaxEntryKind::CostOfGoodsSold, 70)]
    );
}

fn shipper_books(rig: &Rig, shipper: Account, id: i32) -> Vec<(i32, TaxEntryKind, i128)> {
    rig.sim
        .world()
        .get::<ContractTable>()
        .company_tax
        .accruals()
        .iter()
        .filter(|entry| {
            entry.actor == shipper
                && (matches!(
                    entry.kind,
                    TaxEntryKind::CostOfGoodsSold
                        | TaxEntryKind::CargoLoss
                        | TaxEntryKind::CompensationIncome
                        | TaxEntryKind::PenaltyIncome
                ) || entry.kind == TaxEntryKind::Fee && entry.links == [(id, id)])
        })
        .map(|entry| {
            (
                entry.week,
                entry.kind,
                entry.amount.raw() / i128::from(Fx::ONE_RAW),
            )
        })
        .collect()
}

fn freight_evidence(rig: &Rig) -> Vec<(i32, i64, i64)> {
    rig.sim
        .world()
        .journal
        .freight_services()
        .map(|(_, entry, delivery)| (entry.week, entry.amount, delivery.unallocated_fee))
        .collect()
}

#[test]
fn compensated_shortfall_freight_is_expensed_when_earned() {
    use crate::agents::cargo::warehouse_holder;
    use crate::agents::intermediation::tax_books::settle_carrier_fault_damages;
    use crate::economy::markets::InventoryBasis;

    let (mut rig, id, _, destination) = carrier_fault_rig(0, 4);
    let world = &mut rig.sim.context_mut().world;
    let table = world.get_mut::<ContractTable>();
    let progress = table.carriage_progress.get_mut(&id).unwrap();
    let CarriageIntake::FacilityInput(facility) = progress.intake else {
        unreachable!();
    };
    progress.intake = CarriageIntake::FacilityWarehouse(facility);
    let terms = &table.intermediation.carriage[&id];
    let (shipper, carrier, currency) = (terms.shipper, terms.carrier, terms.currency);
    let basis = |book| InventoryBasis {
        book,
        group: None,
        tax: None,
    };
    let cargo = world.get_mut::<crate::agents::CargoTable>();
    let holder = merchant_holder(rig.group as i32);
    for mut lot in cargo.take_carriage(holder, rig.good, Some(id), 90) {
        lot.basis = Some(basis(i64::from(lot.units) * 7));
        lot.basis_currency = Some(currency);
        cargo.add_lot(holder, rig.good, lot);
    }
    open_carriage_tax(&mut rig, shipper, currency);
    open_carriage_tax(&mut rig, carrier, currency);
    run_carriage(&mut rig, 0);
    assert_eq!(freight_evidence(&rig), [(0, 45, 0)]);
    accrue_carriage_tax(&mut rig);
    assert_eq!(shipper_books(&rig, shipper, id), []);

    // Keep the first delivery off the market until it can all be sold to an
    // outside buyer. Otherwise the carrier buys it as an in-kind replacement.
    let world = &mut rig.sim.context_mut().world;
    let lots = world
        .get_mut::<crate::agents::CargoTable>()
        .take_available_title(warehouse_holder(facility), rig.good, shipper, 90);
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(u(destination), rig.good).unwrap();
    for lot in lots {
        assert!(markets.consign_owned_at(cell, shipper, lot.units, lot.basis, lot.basis_currency));
    }
    sell_carried_lot(&mut rig, destination, 90, 1);
    run_carriage(&mut rig, 1);
    accrue_carriage_tax(&mut rig);
    let sale = shipper_books(&rig, shipper, id);
    assert!(sale
        .iter()
        .all(|&(week, kind, _)| (week, kind) == (1, TaxEntryKind::CostOfGoodsSold)));
    assert_eq!(sale.iter().map(|&(_, _, amount)| amount).sum::<i128>(), 675);
    for week in 2..=4 {
        run_carriage(&mut rig, week);
    }
    // The loss fixture supplies the separate basis of the eight compensated units.
    settle_carrier_fault_damages(
        &mut rig.sim.context_mut().world,
        shipper,
        currency,
        Some(basis(56)),
    );
    accrue_carriage_tax(&mut rig);
    assert_eq!(freight_evidence(&rig), [(0, 45, 0), (4, 5, 5)]);
    assert_eq!(
        &shipper_books(&rig, shipper, id)[sale.len()..],
        [
            (4, TaxEntryKind::CargoLoss, 56),
            (4, TaxEntryKind::CompensationIncome, 96),
            (4, TaxEntryKind::PenaltyIncome, 10),
            (4, TaxEntryKind::Fee, 5),
        ]
    );
    let revenue: Vec<_> = carriage_tax_deductions(&rig, carrier)
        .into_iter()
        .filter(|&(_, kind, _)| kind == TaxEntryKind::FreightRevenue)
        .collect();
    assert_eq!(
        revenue,
        [
            (0, TaxEntryKind::FreightRevenue, 45),
            (4, TaxEntryKind::FreightRevenue, 5)
        ]
    );
}

#[test]
fn in_kind_replacement_sells_at_zero_tax_cost_after_the_loss() {
    use crate::agents::intermediation::tax_books;
    use crate::economy::markets::InventoryBasis;

    let (mut rig, id, source, destination) = carrier_fault_rig(8, 20);
    let ctx = rig.sim.context_mut();
    let roads = ctx.services.get::<crate::world::RoadDistances>();
    let travel =
        roads.turns(destination, source).unwrap() + roads.turns(source, destination).unwrap();
    let terms = &ctx.world.get::<ContractTable>().intermediation.carriage[&id];
    let (owner, currency) = (terms.owner, terms.currency);
    let Account::Group(group) = owner else {
        unreachable!()
    };
    open_carriage_tax(&mut rig, owner, currency);
    tax_books::record_lost_lot(
        &mut rig.sim.context_mut().world,
        owner,
        currency,
        Some(InventoryBasis {
            book: 56,
            group: None,
            tax: None,
        }),
    );
    assert_eq!(
        carriage_tax_deductions(&rig, owner),
        [(0, TaxEntryKind::CargoLoss, 56)]
    );
    run_carriage(&mut rig, 0);
    rig.sim
        .context_mut()
        .world
        .get_mut::<ContractTable>()
        .carriage_progress
        .get_mut(&id)
        .unwrap()
        .intake = CarriageIntake::MarketShelf;
    for turn in 1..=travel {
        run_carriage(&mut rig, turn);
    }
    let market = rig.sim.world().get::<MarketStore>();
    let cell = market.try_find_cell(u(destination), rig.good).unwrap();
    let sold = market.quote_owned(cell, Account::Genesis, 8);
    assert_eq!(sold.iter().map(|fill| fill.units).sum::<i32>(), 8);
    for fill in sold {
        let basis = fill.basis.unwrap();
        assert!(basis.book > 0);
        assert_eq!(basis.tax, basis.with_tax(group, 0).tax);
    }

    sell_carried_lot(&mut rig, destination, 8, travel + 1);
    accrue_carriage_tax(&mut rig);
    assert_eq!(
        carriage_tax_deductions(&rig, owner),
        [(0, TaxEntryKind::CargoLoss, 56)]
    );
}

fn open_carriage_tax(rig: &mut Rig, owner: Account, currency: i32) {
    use crate::agents::groups::KIND_TRADING_COMPANY;
    use crate::agents::intermediation::tax::{TaxJurisdictionPeriod, TaxPeriodKey};

    let Account::Group(group) = owner else {
        unreachable!()
    };
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<GroupTable>().kind[u(group)] = KIND_TRADING_COMPANY;
    assert!(world.get_mut::<ContractTable>().company_tax.open_period(
        TaxPeriodKey {
            taxpayer: owner,
            start_turn: 0
        },
        TaxJurisdictionPeriod {
            nation: 0,
            currency,
            rate_permille: 200,
            end_turn: None
        },
    ));
}

fn accrue_carriage_tax(rig: &mut Rig) {
    let ctx = rig.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    crate::agents::intermediation::tax_books::accrue_week(&mut ctx.world, nodes);
}

fn carriage_tax_deductions(
    rig: &Rig,
    owner: Account,
) -> Vec<(i32, crate::agents::intermediation::tax::TaxEntryKind, i128)> {
    rig.sim
        .world()
        .get::<ContractTable>()
        .company_tax
        .accruals()
        .iter()
        .filter(|entry| entry.actor == owner && !matches!(entry.kind, TaxEntryKind::GoodsRevenue))
        .map(|entry| {
            (
                entry.week,
                entry.kind,
                entry.amount.raw() / i128::from(Fx::ONE_RAW),
            )
        })
        .collect()
}

fn sell_carried_lot(rig: &mut Rig, destination: i32, units: i32, turn: i32) {
    use crate::economy::settlement::{clear_market_order, MarketOrder};

    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = turn;
    let cell = ctx
        .world
        .get::<MarketStore>()
        .try_find_cell(u(destination), rig.good)
        .unwrap();
    let groups = ctx.world.get_mut::<GroupTable>();
    let buyer = groups.add_wholesaler(destination);
    groups.cash[u(buyer)] = 10_000;
    let purchase = clear_market_order(
        ctx,
        MarketOrder {
            buyer: Account::Group(buyer),
            cell,
            units,
            limit: i32::MAX,
        },
    )
    .unwrap();
    assert_eq!(
        purchase.fills.iter().map(|fill| fill.units).sum::<i32>(),
        units
    );
}
