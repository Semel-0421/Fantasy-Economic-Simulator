//! What the fields, the shelves and the farms' purses hold on turn 0 (seasons design G8, S9).
use crate::common::seasons::{build, database, seed_data, Farmland};
use fes_core::{GoodId, QualityGrade};
use fes_sim::agents::start::demand::{regions, solve};
use fes_sim::agents::FacilityTable;
use fes_sim::economy::MarketStore;
use fes_sim::seasons::calendar::{released, Calendar};
use fes_sim::world::NodeTable;

const YEAR: i64 = 52;

/// Farm `f`'s fields against where turn 0 lies: on a season's start (0), inside a season (1),
/// outside one (2).
fn check_fields(land: &mut Farmland, f: usize) -> usize {
    let now = land.season(f);
    let node = land.table().node[f];
    let lines = land.crops().lines(f);
    let calendar = land.sim.context().services.get::<Calendar>();
    let good = GoodId(lines[0].good).base_index();
    let since = -calendar.last_start(node, good, 0).unwrap();
    let state = match since {
        0 => 0,
        weeks if weeks < now.length => 1,
        _ => 2,
    };
    for line in lines {
        assert_eq!((line.cost.book, line.growing_cost.book), (0, 0));
        let weeks = if state == 0 { YEAR } else { i64::from(since) };
        let weekly = line.growing / weeks;
        assert!(weekly > 0);
        assert_eq!(line.growing, weekly * weeks);
        let target = if state == 1 { weekly * YEAR } else { 0 };
        let out = released(target, now.length, since);
        assert_eq!((line.target, line.taken), (target, out), "farm {f}");
    }
    assert_eq!(land.crops().harvest_begun(f).is_none(), state == 0);
    state
}

#[test]
fn a_farm_starts_with_what_its_season_left_it() {
    let mut seen = [0; 3];
    // The usual start week; the places' own shifts spread the farms around it.
    for week in [0, 1, 26, 49] {
        let (mut db, map) = seed_data();
        db.config.world_sized_start = false;
        for row in &mut db.harvests {
            row.start_week = week;
        }
        let sim = build((db, map)).expect("a start that fits");
        let mut land = Farmland::of(sim, "produce_farm");
        let farms = land.farms.clone();
        let states: Vec<usize> = farms.iter().map(|&f| check_fields(&mut land, f)).collect();
        land.step(1);
        for (&f, state) in farms.iter().zip(states) {
            seen[state] += 1;
            assert!(state != 0 || land.left(f) > 0, "turn 0 begins the harvest");
        }
    }
    assert!(seen.iter().all(|&count| count > 0), "states met: {seen:?}");
}

/// Shelves and what the region's farms still bring in last to the next harvest, and never less
/// than the usual opening weeks.
#[test]
fn grain_shelves_hold_the_time_to_the_next_harvest() {
    let (mut db, map) = seed_data();
    db.config.start_balance_spread_permille = 0;
    let land = Farmland::of(build((db, map)).expect("a start that fits"), "grain_farm");
    let ctx = land.sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let calendar = ctx.services.get::<Calendar>();
    let db = &ctx.services.database;
    let grain = db
        .try_get_good("grain", QualityGrade::Mid)
        .unwrap()
        .base_index();
    let (demand, _) = solve(db, nodes, land.sim.world(), db.era());
    let markets = land.sim.world().get::<MarketStore>();
    let table = land.sim.world().get::<FacilityTable>();
    let mut checked = 0;
    for (r, region) in regions(nodes).iter().enumerate() {
        let weekly = demand.supply(r, grain);
        let shelf: i64 = region
            .nodes
            .iter()
            .flat_map(|&n| {
                let first = markets.market_cell_start[n as usize] as usize;
                first..first + markets.market_cell_count[n as usize] as usize
            })
            .filter(|&c| GoodId(markets.cell_good[c]).base_index() == grain)
            .map(|c| i64::from(markets.owned_units(c)))
            .sum();
        let due: i64 = (0..table.count())
            .filter(|&f| region.nodes.contains(&table.node[f]))
            .flat_map(|f| land.crops().lines(f))
            .filter(|line| GoodId(line.good).base_index() == grain)
            .map(|line| line.target - line.taken)
            .sum();
        let wait = i64::from(calendar.weeks_to_next_start(region.city, grain, 0).unwrap());
        let floor = weekly * i64::from(db.config.start_stock_weeks);
        assert_eq!(shelf, (weekly * wait - due).max(floor), "region {r}");
        checked += i32::from(weekly > 0);
    }
    assert!(checked > 0);
}

/// Opening cash runs a farm to the end of its next season.
#[test]
fn a_seasonal_farm_starts_with_cash_to_its_seasons_end() {
    for key in ["grain_farm", "produce_farm"] {
        let (mut db, map) = seed_data();
        db.config.start_balance_spread_permille = 0;
        let mut land = Farmland::of(build((db, map)).expect("a start that fits"), key);
        for f in land.farms.clone() {
            let node = land.table().node[f];
            let good = GoodId(land.crops().lines(f)[0].good).base_index();
            let calendar = land.sim.context().services.get::<Calendar>();
            let next = calendar.weeks_to_next_start(node, good, 0).unwrap();
            let end = next + land.season(f).length;
            while land.sim.turn() < end {
                land.step(1);
                assert_eq!(land.table().negative_cash_weeks[f], 0, "{key} {f}");
            }
        }
    }
}

/// `check_supply` refuses a start whose goods and purses exceed the coins.
#[test]
fn the_start_still_fits_the_money_supply() {
    for set in ["free", "fullscale"] {
        let (mut db, map) = database(set);
        db.config.world_prehistory_weeks = 0;
        assert!(build((db, map)).is_ok(), "{set}");
    }
}

#[test]
fn the_normal_start_has_working_farms() {
    for key in ["grain_farm", "produce_farm"] {
        let mut land = Farmland::of(build(database("free")).expect("a start"), key);
        for f in land.farms.clone() {
            if land.table().level[f] == 0 {
                continue;
            }
            assert!(land.crops().is_standing(f), "{key} {f}");
            assert_eq!(land.table().negative_cash_weeks[f], 0, "{key} {f}");
        }
    }
}
