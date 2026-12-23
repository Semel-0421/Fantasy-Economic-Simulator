use super::*;
use crate::agents::production::seasons_now;
use crate::agents::{FacilityTable, InputStore, ProductionSystem};
use crate::economy::{HouseholdCash, HouseholdState, PricingSystem};
use crate::seasons::crops::{SeasonNow, StandingCrops};
use crate::world::WorldState;
use crate::System;
use fes_core::WorldLevel;

/// Past its first week, so its harvest is begun and has units due.
fn in_season(now: &SeasonNow) -> bool {
    now.weeks_done > 1 && now.weeks_done < now.length
}

/// A farm's harvest fills its seed store, so a full one would keep nothing.
fn empty_the_seed_stores(world: &mut WorldState) {
    let world_facilities = world.get::<FacilityTable>().count();
    let (crops, stores) = world.get2_mut::<StandingCrops, InputStore>();
    for f in 0..world_facilities {
        for line in crops.lines(f).iter().filter(|l| l.target > l.taken) {
            stores.take(f, line.good, stores.held(f, line.good));
        }
    }
}

#[test]
fn posted_production_keeps_store_withdrawals_separate_from_market_purchases() {
    let mut sim = super::super::journal_tests::fixture();
    while !seasons_now(sim.context()).iter().flatten().any(in_season) {
        sim.step().unwrap();
    }
    let ctx = sim.context_mut();
    empty_the_seed_stores(&mut ctx.world);
    ctx.world.production_evidence.current = ProductionPeriod::default();
    let facilities = ctx.world.get::<FacilityTable>();
    let stores = ctx.world.get::<InputStore>();
    let held = |stores: &InputStore, count| -> i64 {
        (0..count)
            .flat_map(|f| stores.slots(f))
            .map(|s| s.qty)
            .sum()
    };
    let count = facilities.count();
    let before = held(stores, count);
    ProductionSystem.execute(ctx).unwrap();
    let after = held(ctx.world.get::<InputStore>(), count);
    let nodes = ctx.services.get::<NodeTable>();
    let totals = ctx
        .world
        .production_evidence
        .current
        .by_industry(nodes, Scope::World);
    let class_sum = |class| {
        totals
            .iter()
            .filter(|((_, c), _)| *c == class)
            .map(|(_, amount)| amount.quantity)
            .sum::<i64>()
    };
    let used = class_sum(ProductionClass::StoredInput) + class_sum(ProductionClass::StoredAid);
    assert!(used > 0);
    // The farms' own seed goes back into their stores without a market handover.
    let kept = class_sum(ProductionClass::FacilityListOutput)
        - class_sum(ProductionClass::ConsignedOutput);
    assert!(kept > 0);
    assert_eq!(used, before - after + kept);
    assert_eq!(
        class_sum(ProductionClass::FacilityOutput),
        class_sum(ProductionClass::FacilityListOutput)
    );
}

#[test]
fn home_output_is_incremental_even_when_the_households_hold_purchased_goods() {
    let mut sim = super::super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let households = ctx.world.get_mut::<HouseholdState>();
    households.population.fill(0);
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let (n, cell, rate) = (0..nodes.count())
        .filter(|&n| nodes.level_of(n as i32) == WorldLevel::Village)
        .find_map(|n| {
            let outlet = if nodes.absorbed() {
                nodes.core[n] as usize
            } else {
                n
            };
            ctx.services.database.goods.iter().find_map(|g| {
                (g.traits.home_output > 0 && g.grade() == fes_core::QualityGrade::Low)
                    .then(|| markets.try_find_cell(outlet, g.id.0))
                    .flatten()
                    .map(|cell| (n, cell, g.traits.home_output))
            })
        })
        .unwrap();
    let key = (
        nodes.ancestor_at(n as i32, WorldLevel::Region),
        -1,
        markets.cell_good[cell],
        ProductionClass::HomeOutput as u8,
    );
    let price = markets.price[cell];
    ctx.world.get_mut::<HouseholdState>().population[n] = 1000;
    ctx.world.get_mut::<HouseholdCash>().home_grown[cell] = 700;
    PricingSystem::default().execute(ctx).unwrap();
    let row = ctx.world.production_evidence.current.totals[&key];
    assert_eq!(row.quantity, i64::from(rate));
    assert_eq!(row.local_value, i128::from(price) * i128::from(rate));
}

#[test]
fn transport_and_unpriced_goods_retain_scope_event_fx_and_partial_year_coverage() {
    let sim = super::super::journal_tests::fixture();
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let node = nodes.level_start(WorldLevel::Region);
    let provider = nodes.level_start(WorldLevel::Nation);
    let mut rates = vec![Fx::ONE; nodes.continent_count() as usize];
    let mut data = ProductionEvidence::default();
    for turn in [50, 51] {
        rates.fill(if turn == 50 {
            Fx::from_ratio(1, 2)
        } else {
            Fx::ONE
        });
        Observation::haul(15, 3, |e| {
            data.current
                .record_facility(nodes, &rates, node, provider, 3, e)
        });
        data.current.record(
            nodes,
            &rates,
            node,
            3,
            Observation::goods(ProductionClass::StoredAid, 0, 2, None),
        );
        data.finish_week(&SimClock { turn, seed: 0 });
    }
    let annual = &data.yearly[0];
    assert_eq!(annual.weeks, 2);
    assert!(!annual.complete());
    assert_eq!(data.quarters[0].totals, annual.totals);
    let rows = annual.by_industry(nodes, Scope::World);
    let unit = i128::from(Fx::ONE_RAW);
    assert_eq!(
        rows[&(-1, ProductionClass::TransportOutput)].value_q16,
        45 * unit / 2
    );
    assert_eq!(
        rows[&(3, ProductionClass::FacilityHaul)].value_q16,
        45 * unit / 2
    );
    assert_eq!(
        rows[&(-1, ProductionClass::TransportPaid)].value_q16,
        9 * unit / 2
    );
    assert_eq!(rows[&(3, ProductionClass::StoredAid)].unpriced_quantity, 4);
    let local = annual.by_industry(nodes, Scope::Region(node));
    assert_eq!(
        local[&(3, ProductionClass::FacilityHaul)].value_q16,
        30 * unit
    );
    assert!(!local.contains_key(&(-1, ProductionClass::TransportOutput)));
    assert!(data.valid_for(&ctx.world));
    let row = data.yearly[0].totals.values_mut().next().unwrap();
    row.reference_q16 = i128::MAX;
    assert!(!data.valid_for(&ctx.world));
}

#[test]
fn contract_freight_changes_transport_output_on_delivery_without_cash() {
    use crate::economy::CurrencyState;
    use crate::stats::freight::FreightDelivery;
    use crate::stats::{Account, Accrual, TransferKind};

    let mut sim = super::super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let week = ctx.turn();
    ctx.world.get_mut::<CurrencyState>().exchange_rate[1] = Fx::from_int(2);
    ctx.world.journal.accrue_freight(
        Accrual {
            week,
            payer: Account::Group(0),
            payee: Account::Group(1),
            amount: 20,
            kind: TransferKind::CarriageFreight,
        },
        FreightDelivery {
            contract: 7,
            dispatch: 12,
            destination: 0,
            currency: 1,
            unallocated_fee: 3,
        },
    );
    let cash_count = ctx.world.journal.records().len();
    record_carriage_week(&mut ctx.world, nodes, week);
    let period = &mut ctx.world.production_evidence.current;
    let rows = period.by_industry(nodes, Scope::World);
    let unit = i128::from(Fx::ONE_RAW);
    assert_eq!(
        rows[&(-1, ProductionClass::TransportOutput)].value_q16,
        40 * unit
    );
    assert!(!rows.contains_key(&(-1, ProductionClass::TransportPaid)));
    assert_eq!(ctx.world.journal.records().len(), cash_count);
    period.record(
        nodes,
        &[Fx::ONE, Fx::ONE],
        0,
        -1,
        Observation::coins(ProductionClass::TransportIntermediate, 7),
    );
    assert_eq!(
        period.transport_gross_value_added(nodes, Scope::World),
        33 * unit
    );
    ctx.world.journal.clear();
    assert_eq!(super::super::save_section(&ctx.world).version, 25);
}
