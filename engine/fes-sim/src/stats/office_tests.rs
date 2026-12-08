use super::aggregate::{Flows, QuarterStats, Scope, StatsHistory};
use super::office::{published_cash_by_counterparty, Period};
use super::{Sector, TransferKind};

/// End-to-end full-scale check for the two different CPI evidence windows and loss ownership.
#[test]
#[ignore = "full-scale two-year evidence audit"]
fn fullscale_price_windows_and_loss_classes() {
    use super::losses::LossClass;
    use crate::world::NodeTable;
    use fes_core::testing::fullscale_data_dir;
    use fes_data::FileDataSource;
    let source = FileDataSource::new(fullscale_data_dir());
    let mut sim = crate::SimulationBuilder::from_data(&source, 623546)
        .unwrap()
        .build()
        .unwrap();
    let start = sim.turn();
    while sim.turn() < 104 {
        sim.step().unwrap();
    }
    let world = sim.world();
    let prices = &world.price_evidence;
    let q1 = prices.first_quarter.as_ref().expect("complete Q1 basket");
    let y2 = prices.second_year.as_ref().expect("complete Y2 basket");
    assert_eq!((q1.weeks, y2.weeks), (13, 52));
    let delivered: i128 = q1.deliveries.values().copied().map(i128::from).sum();
    let demand: i128 = y2
        .cells
        .iter()
        .map(|c| i128::from(c.net_market_demand().unwrap()))
        .sum();
    assert!(delivered > 0 && demand > 0);
    println!("seed=623546 start={start} end={} hash={} Q1_delivered={delivered} Y2_market_demand={demand} eligible_cells={}",sim.turn(),sim.world_hash(),y2.cells.len());
    let period = world.loss_evidence.yearly.back().unwrap();
    let nodes = sim.context().services.get::<NodeTable>();
    assert_eq!((period.year, period.weeks), (2, 52));
    use super::production_accounts::ProductionClass::{
        DeliveredOffer, DeliveryBillFace, DeliveryFloatCoins,
    };
    let production = world
        .production_evidence
        .yearly
        .back()
        .unwrap()
        .by_industry(nodes, Scope::World);
    let sum = |class| {
        production
            .iter()
            .filter(|((_, kind), _)| *kind == class)
            .map(|(_, amount)| amount.value_q16)
            .sum::<i128>()
    };
    let (offer, coins, bills) = (
        sum(DeliveredOffer),
        sum(DeliveryFloatCoins),
        sum(DeliveryBillFace),
    );
    assert!(offer > 0 && coins + bills <= offer);
    println!(
        "Y2_deliveries reference_q16 offer={offer} coins={coins} bills={bills} uncompensated={}",
        offer - coins - bills
    );
    for class in [
        LossClass::ProducerSpoilage,
        LossClass::UnverifiedConsignment,
        LossClass::TraderSpoilage,
        LossClass::UnclassifiedHomeSurplus,
    ] {
        let goods = period.by_good(nodes, Scope::World, class);
        let value: i128 = goods.values().map(|(_, v)| i128::from(*v)).sum();
        println!("Y2 {class:?} goods={} reference_coins={value}", goods.len());
    }
    assert_evidence_roundtrip(&sim);
    while sim.turn() < start + 104 {
        sim.step().unwrap();
    }
    println!(
        "two_played_years end={} hash={}",
        sim.turn(),
        sim.world_hash()
    );
}

fn assert_evidence_roundtrip(sim: &crate::Simulation) {
    let save = sim.save();
    let services = &sim.context().services;
    let resumed =
        crate::Simulation::load((*services.database).clone(), (*services.map).clone(), &save)
            .unwrap();
    assert_eq!(sim.world().loss_evidence, resumed.world().loss_evidence);
    assert_eq!(sim.world().price_evidence, resumed.world().price_evidence);
    assert_eq!(
        sim.world().regional_evidence,
        resumed.world().regional_evidence
    );
    assert_eq!(
        sim.world().production_evidence,
        resumed.world().production_evidence
    );
    println!("save_bytes={}", save.len());
}

#[test]
fn released_cash_reaches_the_actor_at_the_same_week_after_resume() {
    use super::office::{latest_actor_cash, office_table, Table};
    use super::visibility::EconomicActor;
    use crate::world::NodeTable;
    use fes_core::WorldLevel;
    let mut sim = super::journal_tests::fixture();
    for _ in 0..7 {
        sim.step().unwrap();
    }
    let ctx = sim.context();
    let db = (*ctx.services.database).clone();
    let map = (*ctx.services.map).clone();
    let nodes = ctx.services.get::<NodeTable>();
    let home = nodes.level_start(WorldLevel::Village);
    let actor = EconomicActor::Household(home);
    let region = Scope::Region(nodes.ancestor_at(home, WorldLevel::Region));
    let mut resumed = crate::Simulation::load(db, map, &sim.save()).unwrap();
    for _ in 7..14 {
        sim.step().unwrap();
        resumed.step().unwrap();
    }
    assert!(latest_actor_cash(resumed.context(), actor).is_none());
    sim.step().unwrap();
    resumed.step().unwrap();
    let published = latest_actor_cash(resumed.context(), actor).unwrap();
    assert_eq!(published.period, Period::Quarter(1, 1));
    assert!(published.by_scope.contains_key(&region));
    assert!(!published.by_scope.contains_key(&Scope::World));
    let table = |s: &crate::Simulation, scope| {
        office_table(
            s.context(),
            actor,
            scope,
            published.period,
            Table::SectorCashFlow,
        )
    };
    assert!(table(&sim, region).is_some());
    assert_eq!(table(&sim, region), table(&resumed, region));
    assert!(table(&sim, Scope::World).is_none());
    assert_eq!(sim.world().price_evidence, resumed.world().price_evidence);
    assert_eq!(sim.world().loss_evidence, resumed.world().loss_evidence);
}

#[test]
fn only_completed_and_released_periods_are_readable() {
    let mut history = StatsHistory::default();
    for quarter in 1..=4 {
        history.push(QuarterStats {
            year: 1,
            quarter,
            ..Default::default()
        });
    }
    let q1 = Period::Quarter(1, 1);
    assert!(q1.published(&history, 12, 0).is_none());
    assert!(q1.published(&history, 13, 0).is_some());
    assert!(q1.published(&history, 14, 2).is_none());
    assert!(q1.published(&history, 15, 2).is_some());
    assert!(q1.published(&history, 20, 2).is_some());
    assert!(Period::Year(1).published(&history, 53, 2).is_none());
    assert_eq!(
        Period::Year(1).published(&history, 54, 2),
        history.yearly.front()
    );
    for invalid in [
        Period::Quarter(0, 1),
        Period::Quarter(1, 0),
        Period::Quarter(1, 5),
        Period::Year(i32::MAX),
    ] {
        assert!(invalid.published(&history, i32::MAX, 0).is_none());
    }
    assert!(Period::Year(2).published(&history, 150, 2).is_none());
}

#[test]
fn cash_rows_preserve_both_sides_of_internal_payments_and_exclude_accruals() {
    use Sector::{S11, S14, S2};
    use TransferKind::{Purchase, Wage};
    let mut flows = Flows::default();
    flows.cash.insert((S11, S11, Purchase), 30);
    flows.cash.insert((S11, S14, Wage), 20);
    flows.cash.insert((S2, S11, Purchase), 7);
    flows.accruals.insert((S11, S14, Wage), 9);
    let mut history = StatsHistory::default();
    let mut quarter = QuarterStats {
        year: 1,
        quarter: 1,
        ..Default::default()
    };
    quarter.by_scope.insert(Scope::World, flows);
    history.push(quarter);
    let query = |scope, week| {
        published_cash_by_counterparty(&history, scope, Period::Quarter(1, 1), week, 2)
    };
    assert!(query(Scope::World, 14).is_none());
    assert!(query(Scope::Region(123), 15).is_none());
    let cash = query(Scope::World, 15).unwrap();
    assert_eq!((cash[&S11].received, cash[&S11].paid), (37, 50));
    assert_eq!((cash[&S14].received, cash[&S14].paid), (20, 0));
    assert_eq!((cash[&S2].received, cash[&S2].paid), (0, 7));
    assert_eq!(cash.values().map(|v| v.received - v.paid).sum::<i128>(), 0);
}
