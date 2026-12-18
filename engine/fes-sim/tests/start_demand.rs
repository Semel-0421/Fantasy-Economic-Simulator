//! The build-time demand solver of the living start (spec 5.1): regions, household and industry
//! demand, the placements that serve it, the balance factor.
use crate::common;
use common::{build, data_dir};
use fes_core::{IndustryTier, QualityGrade, WorldLevel};
use fes_data::FileDataSource;
use fes_sim::agents::places::allowed;
use fes_sim::agents::start::demand::{balance_permille, regions, solve, Placement, StartDemand};
use fes_sim::economy::HouseholdState;
use fes_sim::world::NodeTable;
use fes_sim::Simulation;

fn free_world(seed: u64) -> Simulation {
    build(&FileDataSource::new(data_dir()), seed)
}

// Large demand keeps integer rounding from obscuring the solver's scaling and chain relationships.
fn high_demand_world() -> Simulation {
    build(
        &common::sample_config(&[
            "demand.continent.weight_permille,40000",
            "demand.nation.weight_permille,5330",
            "demand.region.weight_permille,2670",
            "demand.city.weight_permille,4000",
            "demand.village.weight_permille,4950",
        ]),
        1,
    )
}

fn solved(sim: &Simulation) -> (StartDemand, Vec<Placement>) {
    let services = &sim.context().services;
    solve(
        &services.database,
        services.get::<NodeTable>(),
        sim.world(),
        1,
    )
}

fn base_good(sim: &Simulation, key: &str) -> i32 {
    let db = &sim.context().services.database;
    db.try_get_good(key, QualityGrade::Mid)
        .unwrap_or_else(|| panic!("good {key}"))
        .base_index()
}

fn def_index(sim: &Simulation, key: &str) -> i32 {
    let db = &sim.context().services.database;
    db.facilities
        .iter()
        .find(|d| d.key == key)
        .unwrap_or_else(|| panic!("facility {key}"))
        .index
}

#[test]
fn regions_group_each_city_with_its_villages() {
    let sim = free_world(1);
    let nodes = sim.context().services.get::<NodeTable>();
    let regions = regions(nodes);
    let cities = (0..nodes.count() as i32)
        .filter(|&n| nodes.level_of(n) == WorldLevel::City)
        .count();
    assert!(cities > 0);
    assert_eq!(regions.len(), cities);
    let mut seen = vec![0; nodes.count()];
    for region in &regions {
        assert_eq!(nodes.level_of(region.city), WorldLevel::City);
        assert_eq!(region.nodes[0], region.city);
        for &n in &region.nodes {
            seen[n as usize] += 1;
            if n != region.city {
                assert_eq!(nodes.level_of(n), WorldLevel::Village);
                assert_eq!(nodes.parent[n as usize], region.city);
            }
        }
    }
    for n in 0..nodes.count() as i32 {
        let level = nodes.level_of(n);
        let expected = i32::from(level == WorldLevel::City || level == WorldLevel::Village);
        assert_eq!(seen[n as usize], expected, "node {}", nodes.key_of(n));
    }
}

#[test]
fn household_demand_scales_with_population() {
    let mut sim = high_demand_world();
    let produce = base_good(&sim, "produce");
    let (before, _) = solved(&sim);
    for p in &mut sim
        .context_mut()
        .world
        .get_mut::<HouseholdState>()
        .population
    {
        *p *= 2;
    }
    let (after, _) = solved(&sim);
    let regions = regions(sim.context().services.get::<NodeTable>()).len();
    let sum = |d: &StartDemand| (0..regions).map(|r| d.weekly(r, produce)).sum::<i64>();
    let (a, b) = (sum(&before), sum(&after));
    assert!(a > 0, "households want produce");
    assert!(
        (b * 100 - a * 200).abs() <= a * 4,
        "twice the people, twice the demand: {a} then {b}"
    );
}

#[test]
fn industry_demand_reaches_raws() {
    let sim = high_demand_world();
    let (demand, placements) = solved(&sim);
    let n = regions(sim.context().services.get::<NodeTable>()).len();
    let total = |good: i32| (0..n).map(|r| demand.weekly(r, good)).sum::<i64>();
    // Households never buy flour or grain; only the bakers and the millers do.
    assert!(total(base_good(&sim, "bread")) > 0);
    assert!(total(base_good(&sim, "flour")) > 0);
    assert!(total(base_good(&sim, "grain")) > 0);
    for key in ["bakery", "mill", "grain_farm"] {
        let def = def_index(&sim, key);
        let count: i32 = placements
            .iter()
            .filter(|p| p.facility_def == def)
            .map(|p| p.count)
            .sum();
        assert!(count > 0, "{key} is placed");
    }
}

#[test]
fn no_placement_without_terrain() {
    let sim = free_world(1);
    let services = &sim.context().services;
    let db = &services.database;
    let nodes = services.get::<NodeTable>();
    let regions = regions(nodes);
    let (_, placements) = solved(&sim);
    assert!(!placements.is_empty());
    for p in &placements {
        let def = &db.facilities[p.facility_def as usize];
        assert!(p.count > 0 && p.level >= 1);
        let region = &regions[p.region];
        assert!(
            region.nodes.iter().any(|&n| allowed(def, nodes, n)),
            "{} stands in a region with no terrain for it",
            def.key
        );
    }
    // A fishery needs a coast: none in a region that has none.
    let fishery = def_index(&sim, "fishery");
    let coast = db.tag_bit("coast").expect("coast tag");
    let fisheries: Vec<_> = placements
        .iter()
        .filter(|p| p.facility_def == fishery)
        .collect();
    assert!(!fisheries.is_empty());
    for p in fisheries {
        let region = &regions[p.region];
        assert!(region
            .nodes
            .iter()
            .any(|&n| nodes.tag_mask[n as usize] & coast != 0));
    }
}

#[test]
fn balance_spread_is_seeded_and_bounded() {
    let spread = 250;
    let mut values = std::collections::BTreeSet::new();
    for region in 0..8 {
        for def in 0..40 {
            let a = balance_permille(7, region, def, 500, spread);
            assert_eq!(a, balance_permille(7, region, def, 500, spread), "seeded");
            assert!((1500 - spread..=1500 + spread).contains(&a), "bounded: {a}");
            values.insert(a);
        }
    }
    assert!(values.len() > 50, "the spread varies");
    assert!((0..40)
        .any(|d| balance_permille(7, 3, d, 0, spread) != balance_permille(8, 3, d, 0, spread)));
    assert_eq!(balance_permille(7, 3, 5, 0, 0), 1000);
    // The world's seed reaches the solver.
    let (_, one) = solved(&free_world(1));
    let (_, two) = solved(&free_world(2));
    assert_ne!(one, two);
}

#[test]
fn solve_is_deterministic() {
    let sim = free_world(1);
    let first = solved(&sim);
    let second = solved(&sim);
    assert_eq!(first, second);
    assert_eq!(first, solved(&free_world(1)));
}

/// Hand tools the primary producers of a region (every one if `region` is `None`) ask for.
fn primary_tool_need(sim: &Simulation, placements: &[Placement], tools: i32, region: usize) -> i64 {
    let db = &sim.context().services.database;
    let mut need = 0;
    for p in placements.iter().filter(|p| p.region == region) {
        let def = &db.facilities[p.facility_def as usize];
        if def.tier != IndustryTier::Primary {
            continue;
        }
        let aids = &db.recipes[def.recipe].aids;
        let per: i64 = aids
            .iter()
            .filter(|l| l.good.base_index() == tools)
            .map(|l| i64::from(l.quantity))
            .sum();
        need += per * i64::from(p.count);
    }
    need
}

#[test]
fn hand_tools_supply_covers_primary_need() {
    let sim = high_demand_world();
    let nodes = sim.context().services.get::<NodeTable>();
    let regions = regions(nodes);
    let tools = base_good(&sim, "hand_tools");
    let (demand, placements) = solved(&sim);
    let toolsmith = def_index(&sim, "toolsmith");
    for continent in 0..nodes.continent_count() {
        let mine: Vec<usize> = (0..regions.len())
            .filter(|&r| nodes.continent[regions[r].city as usize] == continent)
            .collect();
        let supply: i64 = mine.iter().map(|&r| demand.supply(r, tools)).sum();
        let need: i64 = mine
            .iter()
            .map(|&r| primary_tool_need(&sim, &placements, tools, r))
            .sum();
        let smiths: i32 = placements
            .iter()
            .filter(|p| p.facility_def == toolsmith && mine.contains(&p.region))
            .map(|p| p.count)
            .sum();
        println!("continent {continent}: toolsmiths {smiths}, hand tools {supply} vs primary need {need}");
        assert!(need > 0);
        assert!(
            supply * 100 >= need * 80,
            "continent {continent}: {supply} vs {need}"
        );
    }
}

#[test]
fn sanity_report() {
    let sim = free_world(1);
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let regions = regions(nodes);
    let (demand, placements) = solved(&sim);
    for r in [0, 1, 4] {
        println!("region {r} ({}):", nodes.key_of(regions[r].city));
        for p in placements.iter().filter(|p| p.region == r) {
            let def = &db.facilities[p.facility_def as usize];
            println!("  {} x{} level {}", def.key, p.count, p.level);
        }
    }
    for key in ["produce", "bread", "hand_tools", "grain"] {
        let g = base_good(&sim, key);
        let line: Vec<String> = (0..regions.len())
            .map(|r| format!("{}/{}", demand.weekly(r, g), demand.supply(r, g)))
            .collect();
        println!("{key} demand/supply per region: {}", line.join(" "));
    }
}

#[test]
fn balance_does_not_compound_up_the_chain() {
    let sim = high_demand_world();
    let (demand, _) = solved(&sim);
    assert!(
        demand.settled(),
        "the industry demand settles within the passes"
    );
    let n = regions(sim.context().services.get::<NodeTable>()).len();
    let total = |key: &str| {
        let g = base_good(&sim, key);
        (0..n).map(|r| demand.weekly(r, g)).sum::<i64>()
    };
    // Bakery alone buys flour: 30 for 45 bread across all grades. Mill: 45 grain for 54 flour.
    let (bread, flour, grain) = (total("bread"), total("flour"), total("grain"));
    let want_flour = bread * 30 / 45;
    let want_grain = want_flour * 45 / 54;
    assert!(
        flour >= want_flour * 98 / 100,
        "flour {flour} vs {want_flour}"
    );
    assert!(
        grain >= want_grain * 98 / 100,
        "grain {grain} vs {want_grain}"
    );
    // A two-sided flour bound catches balance factors compounded into bakery inputs.
    assert!(
        flour <= want_flour * 102 / 100,
        "flour {flour} vs {want_flour}"
    );
}

#[test]
fn solver_places_today_scale_of_primaries() {
    let sim = free_world(1);
    let services = &sim.context().services;
    let db = &services.database;
    let nodes = services.get::<NodeTable>();
    let regions = regions(nodes);
    let (_, placements) = solved(&sim);
    let counts: Vec<i32> = (0..nodes.continent_count())
        .map(|continent| {
            placements
                .iter()
                .filter(|p| nodes.continent[regions[p.region].city as usize] == continent)
                .filter(|p| db.facilities[p.facility_def as usize].tier == IndustryTier::Primary)
                .map(|p| p.count)
                .sum()
        })
        .collect();
    println!("primaries per continent: {counts:?}");
    assert!(!counts.is_empty());
    assert!(
        counts.iter().all(|count| (55..=70).contains(count)),
        "expected 55-70 primaries per continent, got {counts:?}"
    );
}

#[test]
fn primaries_placed_per_continent() {
    let sim = free_world(1);
    let services = &sim.context().services;
    let db = &services.database;
    let nodes = services.get::<NodeTable>();
    let regions = regions(nodes);
    let (demand, placements) = solved(&sim);
    let tools = base_good(&sim, "hand_tools");
    let toolsmith = def_index(&sim, "toolsmith");
    let facilities = sim.world().get::<fes_sim::agents::FacilityTable>();
    for continent in 0..nodes.continent_count() {
        let placed: i32 = placements
            .iter()
            .filter(|p| nodes.continent[regions[p.region].city as usize] == continent)
            .filter(|p| db.facilities[p.facility_def as usize].tier == IndustryTier::Primary)
            .map(|p| p.count)
            .sum();
        let today = (0..facilities.count())
            .filter(|&f| nodes.continent[facilities.node[f] as usize] == continent)
            .filter(|&f| {
                db.facilities[facilities.def_index[f] as usize].tier == IndustryTier::Primary
            })
            .count();
        println!("continent {continent}: primaries placed {placed}, today's start {today}");
        let mine = |r: usize| nodes.continent[regions[r].city as usize] == continent;
        let smiths: i32 = placements
            .iter()
            .filter(|p| mine(p.region) && p.facility_def == toolsmith)
            .map(|p| p.count)
            .sum();
        let supply: i64 = (0..regions.len())
            .filter(|&r| mine(r))
            .map(|r| demand.supply(r, tools))
            .sum();
        let need: i64 = (0..regions.len())
            .filter(|&r| mine(r))
            .map(|r| primary_tool_need(&sim, &placements, tools, r))
            .sum();
        println!("continent {continent}: toolsmiths {smiths}, hand tools {supply} vs primary need {need}");
        assert!(placed > 0);
    }
}
