use super::*;

#[test]
fn only_spoilage_beyond_all_possible_resale_stock_is_confirmed() {
    let mut evidence = LossEvidence::default();
    let mut markets = MarketStore::new(1, 1, 1);
    markets.market_cell_count[0] = 1;
    markets.price[0] = 6;
    // A legacy consignment of three, and seven new units of which up to two
    // had already entered the household's inventory before this week's harvest.
    markets.consigned[0] = 3;
    evidence.consign(0, markets.consigned[0], 7, 2);
    markets.consign(0, 7);
    markets.stock[0] = 13;
    markets.sell_out(0, 2, Fx::ZERO);
    markets.stock[0] -= 2;
    let lost = 16;
    let consigned = markets.spoil(0, lost);
    assert_eq!(consigned, 7);
    let observation = Spoilage {
        market: 0,
        cell: 0,
        quantity: lost,
        consigned,
        remaining_consigned: markets.consigned[0],
    };
    evidence.record_spoilage(observation, &markets, Fx::from_ratio(3, 2));
    let rows = &evidence.current;
    assert_eq!(
        rows[&(0, 0, LossClass::ProducerSpoilage as u8)],
        LossTotals {
            quantity: 2,
            value: 12,
            reference_value: 18
        }
    );
    assert_eq!(
        rows[&(0, 0, LossClass::UnverifiedConsignment as u8)].quantity,
        5
    );
    assert_eq!(rows[&(0, 0, LossClass::TraderSpoilage as u8)].quantity, 9);
    assert_eq!(rows.values().map(|r| r.quantity).sum::<i64>(), lost);
    assert_eq!(evidence.unknown_consigned[&0], 1);
}

#[test]
fn mixed_home_remainder_is_separate_and_partial_years_keep_observed_weeks() {
    let mut evidence = LossEvidence::default();
    let mut clock = SimClock { seed: 0, turn: 49 };
    for _ in 0..3 {
        evidence.record(0, 0, LossClass::UnclassifiedHomeSurplus, 3, 2, Fx::ONE);
        evidence.finish_week(&clock);
        clock.advance();
    }
    let quarter = evidence.quarters.back().unwrap();
    assert_eq!((quarter.year, quarter.quarter, quarter.weeks), (1, 4, 3));
    let year = evidence.yearly.back().unwrap();
    assert_eq!(year.weeks, 3);
    assert_eq!(year.totals, quarter.totals);
    assert_eq!(year.totals.len(), 1);
    assert_eq!(
        year.totals[&(0, 0, LossClass::UnclassifiedHomeSurplus as u8)].quantity,
        9
    );
    assert_eq!(evidence.current_weeks, 0);
}

#[test]
fn invalid_provenance_class_or_outlet_fails_validation() {
    let mut evidence = LossEvidence::default();
    let mut markets = MarketStore::new(1, 1, 1);
    markets.market_cell_count[0] = 1;
    evidence.current_weeks = 1;
    evidence.record(0, 0, LossClass::ProducerSpoilage, 1, 2, Fx::ONE);
    assert!(evidence.valid_for(Some(&markets)));
    let row = evidence.current.remove(&(0, 0, 0)).unwrap();
    evidence.current.insert((0, 0, 99), row);
    assert!(!evidence.valid_for(Some(&markets)));
    evidence.current.clear();
    evidence.current.insert((4, 0, 0), row);
    assert!(!evidence.valid_for(Some(&markets)));
}

#[test]
fn pricing_and_home_surplus_preserve_provenance_across_the_statistics_save() {
    use crate::agents::HomeSurplusSystem;
    use crate::economy::{HouseholdCash, PricingSystem};
    use crate::{Simulation, System};
    use std::sync::Arc;

    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let db = (*ctx.services.database).clone();
    let cfg = &mut Arc::make_mut(&mut ctx.services.database).config;
    cfg.market_decay_permille = 1000;
    cfg.market_decay_cover_weeks = 0;
    cfg.request_store_weeks = 1;
    let nodes = ctx.services.get::<NodeTable>();
    let m = ctx.world.get::<MarketStore>();
    let (node, cell) = (0..m.market_count())
        .filter(|&n| ctx.is_due(nodes.level_of(n as i32)))
        .find_map(|n| {
            let first = m.market_cell_start[n] as usize;
            (first..first + m.market_cell_count[n] as usize)
                .find(|&c| m.good_raw[m.cell_good[c] as usize] == 1)
                .map(|c| (n, c))
        })
        .unwrap();
    let good = m.cell_good[cell];
    let cash = ctx.world.get_mut::<HouseholdCash>();
    cash.before_harvest.resize(cash.home_grown.len(), 0);
    cash.before_harvest[cell] = 20;
    cash.home_grown[cell] = 1200;
    let m = ctx.world.get_mut::<MarketStore>();
    m.weekly_demand[cell] = 1000;
    m.consigned[cell] = 0;
    m.stock[cell] = 10_000;
    m.supply[cell] = 0;
    m.demand[cell] = 0;
    m.good_base_demand[good as usize] = 0;
    HomeSurplusSystem.execute(ctx).unwrap();
    let key = |class| (node as i32, good, class as u8);
    assert_eq!(
        ctx.world.loss_evidence.current[&key(LossClass::UnclassifiedHomeSurplus)].quantity,
        200
    );
    assert_eq!(ctx.world.loss_evidence.unknown_consigned[&cell], 20);
    PricingSystem::default().execute(ctx).unwrap();
    let loss = &ctx.world.loss_evidence.current;
    assert_eq!(ctx.world.get::<MarketStore>().stock[cell], 0);
    assert_eq!(loss[&key(LossClass::ProducerSpoilage)].quantity, 980);
    assert_eq!(loss[&key(LossClass::UnverifiedConsignment)].quantity, 20);
    assert_eq!(loss[&key(LossClass::TraderSpoilage)].quantity, 10_000);

    ctx.world.loss_evidence.finish_week(&SimClock::default());
    let map = (*ctx.services.map).clone();
    let restored = Simulation::load(db, map, &sim.save()).unwrap();
    assert_eq!(restored.world().loss_evidence, sim.world().loss_evidence);
}
