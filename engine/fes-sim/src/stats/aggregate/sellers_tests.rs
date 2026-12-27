use super::*;
use crate::agents::intermediation::set_opening_member_group;
use crate::agents::{AgentTable, FacilityTable};
use crate::clock::SimClock;
use crate::parallel::ForkJoin;
use crate::stats::aggregate::current_quarter;
use crate::stats::journal::set_facility_group;
use crate::stats::journal_tests::fixture;
use crate::stats::{Account, Record, TransferKind};
use crate::world::NodeTable;
use crate::Simulation;

fn units_by<K: Ord>(
    rows: &SellerUnits,
    key: impl Fn(Scope, i32, i32) -> Option<K>,
) -> BTreeMap<K, i64> {
    let mut sums = BTreeMap::new();
    for (&(scope, good, group), sold) in rows {
        if let Some(key) = key(scope, good, group) {
            *sums.entry(key).or_default() += sold.units;
        }
    }
    sums
}

#[test]
fn seller_units_of_a_year_are_the_sum_of_its_quarters() {
    let mut sim = fixture();
    for _ in 0..52 {
        sim.step().unwrap();
    }
    let history = &sim.world().stats_history;
    let year = history.yearly.back().unwrap();
    let mut sum = SellerUnits::new();
    for quarter in history.quarters.iter().filter(|q| q.year == year.year) {
        merge(&mut sum, &quarter.seller_units);
    }
    assert!(!sum.is_empty());
    assert_eq!(year.seller_units, sum);
}

#[test]
fn world_units_are_the_sum_of_continent_units() {
    let mut sim = fixture();
    for _ in 0..13 {
        sim.step().unwrap();
    }
    let rows = &sim.world().stats_history.quarters[0].seller_units;
    let world = units_by(rows, |scope, good, _| {
        (scope == Scope::World).then_some(good)
    });
    let continents = units_by(rows, |scope, good, _| {
        matches!(scope, Scope::Continent(_)).then_some(good)
    });
    assert!(!world.is_empty());
    assert_eq!(world, continents);
}

#[test]
fn seller_units_equal_the_goods_records() {
    let mut sim = fixture();
    for _ in 0..13 {
        sim.step().unwrap();
    }
    let world = sim.world();
    let rows = &world.stats_history.quarters[0].seller_units;
    let period = world.journal_archive.read_period(12).unwrap().unwrap();
    let mut expected = BTreeMap::new();
    for entry in period.journal.goods() {
        *expected.entry(GoodId(entry.good).base_index()).or_default() += entry.qty;
    }
    let found = units_by(rows, |scope, good, _| {
        (scope == Scope::World).then_some(good)
    });
    assert!(!expected.is_empty());
    assert_eq!(found, expected);
}

fn sale(seller: Account, buyer: Account, good: i32, qty: i64, turn: i32) -> GoodsRecord {
    GoodsRecord {
        seller,
        buyer,
        good,
        qty,
        value: qty * 3,
        turn,
    }
}

#[test]
fn the_forked_fold_has_the_seller_units_of_the_serial_one() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    world.journal.clear();
    let sellers = [
        Account::Merchant(0),
        Account::Merchant(1),
        Account::Facility(0),
        Account::Facility(1),
        Account::Group(0),
    ];
    let buyer = Account::Households(Account::Merchant(0).node(world));
    for i in 0..20_000 {
        let seller = sellers[i as usize % sellers.len()];
        world
            .journal
            .record_goods(sale(seller, buyer, i % 24, i64::from(1 + i % 7), 0));
    }
    let nodes = ctx.services.get::<NodeTable>();
    let folded = |workers| {
        let fold = Fold::new(world, nodes, &world.journal).with_fork(ForkJoin::new(workers));
        fold.quarter(&fold.foreign_postings())
    };
    let (one, four) = (folded(1), folded(4));
    assert_eq!(one, four);
    let units = units_by(&one.seller_units, |scope, _, _| {
        (scope == Scope::World).then_some(())
    });
    let sold: i64 = world.journal.goods().iter().map(|g| g.qty).sum();
    assert_eq!(units[&()], sold);
}

#[test]
fn one_seller_has_hhi_one_million() {
    assert_eq!(hhi([7].into_iter()), Some(1_000_000));
    assert_eq!(hhi([0, 7].into_iter()), Some(1_000_000));
}

#[test]
fn four_equal_sellers_have_hhi_250000() {
    assert_eq!(hhi([5; 4].into_iter()), Some(250_000));
}

#[test]
fn no_sales_have_no_hhi() {
    assert_eq!(hhi(std::iter::empty()), None);
    assert_eq!(hhi([0, 0].into_iter()), None);
}

fn reloaded(sim: &Simulation) -> Simulation {
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    Simulation::load(db, map, &sim.save()).unwrap()
}

#[test]
fn a_sale_belongs_to_the_group_that_owned_the_seller_then() {
    const GOOD: i32 = 4;
    let mut sim = fixture();
    let world = &mut sim.context_mut().world;
    world.journal.clear();
    world.get_mut::<SimClock>().turn = 13;
    world.get_mut::<AgentTable>().group[0] = 0;
    world.get_mut::<FacilityTable>().group[0] = 2;
    let (merchant, facility) = (Account::Merchant(0), Account::Facility(0));
    let buyer = Account::Households(merchant.node(world));
    let sell = |world: &mut crate::world::WorldState, qty| {
        for seller in [merchant, facility] {
            world
                .journal
                .record_goods(sale(seller, buyer, GOOD, qty, 13));
        }
    };
    // More cash than goods records before the change: the lanes are cut at different places.
    for _ in 0..5 {
        world.journal.records.push(Record {
            payer: buyer,
            payee: buyer,
            amount: 1,
            kind: TransferKind::Purchase,
            turn: 13,
        });
    }
    sell(world, 3);
    set_opening_member_group(world, 0, 1).unwrap();
    set_facility_group(world, 0, 3);
    let mut resumed = reloaded(&sim);
    for sim in [&mut sim, &mut resumed] {
        sell(&mut sim.context_mut().world, 5);
        let ctx = sim.context();
        let stats = current_quarter(&ctx.world, ctx.services.get());
        let by_group = units_by(&stats.seller_units, |scope, good, group| {
            (scope == Scope::World && good == GoodId(GOOD).base_index()).then_some(group)
        });
        assert_eq!(by_group, BTreeMap::from([(0, 3), (1, 5), (2, 3), (3, 5)]));
    }
}
