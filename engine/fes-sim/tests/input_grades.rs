//! Economy-flow 13.2/13.3: real bakery lines, any input grade, and bounded start balances.
use crate::common;
use crate::common::shared_world;

use fes_core::{Fx, GoodId, QualityGrade};
use fes_sim::agents::{DemandForecast, FacilityTable, InputStore, LodState, ProductionSystem};
use fes_sim::economy::MarketStore;
use fes_sim::pipeline::System;
use fes_sim::{Simulation, SimulationBuilder};

fn bakery() -> (Simulation, usize) {
    let mut sim = common::build_sample(&["production.variance_permille,0"]);
    let db = &sim.context().services.database;
    let fs = sim.world().get::<FacilityTable>();
    let f = (0..fs.count())
        .find(|&f| db.facilities[fs.def_index[f] as usize].key == "bakery")
        .expect("bakery");
    sim.context_mut()
        .world
        .get_mut::<FacilityTable>()
        .level
        .fill(0);
    let fs = sim.context_mut().world.get_mut::<FacilityTable>();
    fs.level[f] = 1;
    fs.cash[f] = 1_000_000;
    *sim.context_mut().world.get_mut::<InputStore>() = InputStore::default();
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    for cell in 0..m.cell_count() {
        common::clear_market_cell(m, cell);
    }
    sim.context_mut()
        .world
        .get_mut::<DemandForecast>()
        .plan
        .fill(Fx::ONE_RAW);
    sim.context_mut()
        .services
        .get_mut::<LodState>()
        .detail
        .fill(0);
    (sim, f)
}

fn good(sim: &Simulation, key: &str, grade: QualityGrade) -> i32 {
    sim.context()
        .services
        .database
        .try_get_good(key, grade)
        .unwrap()
        .0
}

fn put(sim: &mut Simulation, f: usize, grade: QualityGrade, store: bool) -> usize {
    let g = good(sim, "flour", grade);
    let node = sim.world().get::<FacilityTable>().node[f] as usize;
    let cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(node, g)
        .unwrap();
    if store {
        let s = sim.context_mut().world.get_mut::<InputStore>();
        s.set_cap(f, g, 100);
        assert_eq!(0, s.add(f, g, 100));
    } else {
        common::set_market_offer(sim, cell, 100);
    }
    cell
}

fn produce(sim: &mut Simulation) {
    ProductionSystem.execute(sim.context_mut()).unwrap();
}

#[test]
fn bakery_uses_low_flour_when_mid_is_missing() {
    for store in [false, true] {
        let (mut sim, f) = bakery();
        let cell = put(&mut sim, f, QualityGrade::Low, store);
        produce(&mut sim);
        let g = good(&sim, "flour", QualityGrade::Low);
        let left = if store {
            sim.world().get::<InputStore>().held(f, g)
        } else {
            i64::from(sim.world().get::<MarketStore>().owned_units(cell))
        };
        assert_eq!(70, left, "bakery consumes 30 low flour; store={store}");
    }
}

#[test]
fn output_grade_capped_by_lowest_input() {
    let (mut sim, f) = bakery();
    put(&mut sim, f, QualityGrade::Low, true);
    produce(&mut sim);
    let bread = good(&sim, "bread", QualityGrade::Low);
    let markets = sim.world().get::<MarketStore>();
    let produced = &sim.world().get::<DemandForecast>().produced;
    let mut total = 0;
    for (c, &g) in markets.cell_good.iter().enumerate() {
        if GoodId(g).base_index() == GoodId(bread).base_index() {
            if g != bread {
                assert_eq!(0, produced[c], "no bread above low");
            }
            total += produced[c];
        }
    }
    assert_eq!(45, total, "all four output lines become low bread");
}

#[test]
fn recipe_grade_is_preferred_when_present() {
    for store in [false, true] {
        let (mut sim, f) = bakery();
        let low = put(&mut sim, f, QualityGrade::Low, store);
        let mid = put(&mut sim, f, QualityGrade::Mid, store);
        produce(&mut sim);
        if store {
            let low = good(&sim, "flour", QualityGrade::Low);
            let mid = good(&sim, "flour", QualityGrade::Mid);
            assert_eq!(100, sim.world().get::<InputStore>().held(f, low));
            assert_eq!(70, sim.world().get::<InputStore>().held(f, mid));
        } else {
            let m = sim.world().get::<MarketStore>();
            assert_eq!(100, m.owned_units(low));
            assert_eq!(70, m.owned_units(mid));
        }
    }
}

#[test]
fn mixed_grades_keep_all_or_nothing() {
    let (mut sim, f) = bakery();
    let low = put(&mut sim, f, QualityGrade::Low, false);
    let mid = put(&mut sim, f, QualityGrade::Mid, false);
    common::set_market_offer(&mut sim, low, 14);
    common::set_market_offer(&mut sim, mid, 15);
    produce(&mut sim);
    assert_eq!(14, sim.world().get::<MarketStore>().owned_units(low));
    assert_eq!(15, sim.world().get::<MarketStore>().owned_units(mid));
    common::set_market_offer(&mut sim, low, 15);
    produce(&mut sim);
    assert_eq!(0, sim.world().get::<MarketStore>().owned_units(low));
    assert_eq!(0, sim.world().get::<MarketStore>().owned_units(mid));
    let bread = good(&sim, "bread", QualityGrade::Low);
    let m = sim.world().get::<MarketStore>();
    let made = &sim.world().get::<DemandForecast>().produced;
    assert!(made.iter().sum::<i64>() > 0);
    for (c, &g) in m.cell_good.iter().enumerate() {
        if GoodId(g).base_index() == GoodId(bread).base_index() && g != bread {
            assert_eq!(0, made[c], "the low half caps the whole job");
        }
    }
}

#[test]
fn nearest_grade_tie_prefers_higher() {
    let (mut sim, f) = bakery();
    let low = put(&mut sim, f, QualityGrade::Low, false);
    let high = put(&mut sim, f, QualityGrade::High, false);
    produce(&mut sim);
    let m = sim.world().get::<MarketStore>();
    assert_eq!(100, m.owned_units(low));
    assert_eq!(70, m.owned_units(high));
}

#[test]
fn low_flour_is_found_in_input_reach() {
    let (mut sim, f) = bakery();
    let node = sim.world().get::<FacilityTable>().node[f];
    let village = sim
        .context()
        .services
        .get::<fes_sim::world::NodeTable>()
        .parent
        .iter()
        .position(|&p| p == node)
        .expect("village below bakery city");
    sim.context_mut().world.get_mut::<FacilityTable>().node[f] = village as i32;
    let g = good(&sim, "flour", QualityGrade::Low);
    let cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(node as usize, g)
        .unwrap();
    common::set_market_offer(&mut sim, cell, 100);
    produce(&mut sim);
    assert_eq!(70, sim.world().get::<MarketStore>().owned_units(cell));
}

fn another_market(sim: &Simulation, from: i32, except: i32, good: i32) -> usize {
    use fes_sim::world::{NodeTable, RoadDistances};
    let nodes = sim.context().services.get::<NodeTable>();
    let roads = sim.context().services.get::<RoadDistances>();
    let markets = sim.world().get::<MarketStore>();
    (0..nodes.count())
        .find(|&n| {
            n as i32 != except
                && nodes.level_of(n as i32) == fes_core::WorldLevel::City
                && roads.cost(from, n as i32).is_some()
                && markets.try_find_cell(n, good).is_some()
        })
        .expect("another reachable market")
}

#[test]
fn own_cell_low_grade_used_before_ancestor_recipe_grade() {
    use fes_sim::world::NodeTable;
    let (mut sim, f) = bakery();
    let node = sim.world().get::<FacilityTable>().node[f];
    let low = put(&mut sim, f, QualityGrade::Low, false);
    let mid = good(&sim, "flour", QualityGrade::Mid);
    let ancestor = another_market(&sim, node, node, mid);
    sim.context_mut().services.get_mut::<NodeTable>().parent[node as usize] = ancestor as i32;
    let cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(ancestor, mid)
        .unwrap();
    common::set_market_offer(&mut sim, cell, 100);
    produce(&mut sim);
    let markets = sim.world().get::<MarketStore>();
    assert_eq!(70, markets.owned_units(low), "own low flour is used first");
    assert_eq!(
        100,
        markets.owned_units(cell),
        "ancestor Mid is not preferred over the own location"
    );
    let bread = good(&sim, "bread", QualityGrade::Low);
    let made = &sim.world().get::<DemandForecast>().produced;
    assert!(made.iter().sum::<i64>() > 0);
    for (c, &g) in markets.cell_good.iter().enumerate() {
        if GoodId(g).base_index() == GoodId(bread).base_index() && g != bread {
            assert_eq!(0, made[c], "using the own Low input caps the job");
        }
    }
}

#[test]
fn input_haul_matches_reach_rules() {
    use fes_sim::agents::production::lines::INPUT_LINE;
    use fes_sim::world::{NodeTable, RoadDistances, RouteTable};
    for without_road in [false, true] {
        let (mut sim, f) = bakery();
        let city = sim.world().get::<FacilityTable>().node[f];
        let mid = good(&sim, "flour", QualityGrade::Mid);
        let village = {
            let nodes = sim.context().services.get::<NodeTable>();
            let markets = sim.world().get::<MarketStore>();
            (0..nodes.count())
                .find(|&n| nodes.parent[n] == city && markets.try_find_cell(n, mid).is_none())
                .expect("village without a flour cell")
        };
        let further = another_market(&sim, village as i32, city, mid);
        sim.context_mut().services.get_mut::<NodeTable>().parent[city as usize] = further as i32;
        sim.context_mut().world.get_mut::<FacilityTable>().node[f] = village as i32;
        if without_road {
            let services = &mut sim.context_mut().services;
            let roads =
                RoadDistances::build(services.get::<NodeTable>(), services.get::<RouteTable>(), 0);
            *services.get_mut::<RoadDistances>() = roads;
        }
        let lines = fes_sim::agents::production::lines_of(sim.context());
        let k = (lines.start[f]..lines.start[f + 1])
            .find(|&k| lines.is_input[k] == INPUT_LINE)
            .unwrap();
        let market = sim.world().get::<MarketStore>();
        let own = market.try_find_cell(city as usize, mid).unwrap();
        let extra = market.try_find_cell(further, mid).unwrap();
        let actual: Vec<_> = lines
            .inputs(k)
            .filter(|&(g, _, _)| g == mid)
            .map(|(_, c, h)| (c, h))
            .collect();
        // The nearest market is free; a market out of reach is no market.
        let roads = sim.context().services.get::<RoadDistances>();
        let reached = |to: i32| roads.cost(village as i32, to);
        assert_eq!(reached(city).is_none(), without_road);
        let near = reached(city).map(|_| (own, 0));
        let far = reached(further as i32).map(|cost| (extra, cost));
        let legacy: Vec<_> = near.into_iter().chain(far).collect();
        assert_eq!(
            legacy, actual,
            "same-grade sources preserve the existing rules"
        );
        common::set_market_offer(&mut sim, own, if without_road { 100 } else { 15 });
        common::set_market_offer(&mut sim, extra, 100);
        if !without_road {
            let cost = sim
                .context()
                .services
                .get::<RoadDistances>()
                .cost(village as i32, further as i32)
                .unwrap();
            assert!(cost > 0);
            assert!(
                actual.contains(&(extra, cost)),
                "further ancestor uses the existing road charge"
            );
        }
        produce(&mut sim);
        let m = sim.world().get::<MarketStore>();
        assert_eq!(if without_road { 100 } else { 0 }, m.owned_units(own));
        assert_eq!(if without_road { 100 } else { 85 }, m.owned_units(extra));
    }
}

#[test]
#[ignore = "long gate: two worlds stepped twenty turns"]
fn input_grades_replay_is_deterministic_for_twenty_turns() {
    let mut a = common::build_sample(&[]);
    let mut b = common::build_sample(&[]);
    let initial = a.world_hash();
    for turn in 1..=20 {
        a.step().unwrap();
        b.step().unwrap();
        assert_eq!(a.world_hash(), b.world_hash(), "replay after turn {turn}");
    }
    assert_ne!(initial, a.world_hash(), "the replay advanced the world");
}

#[test]
fn low_grade_aid_does_not_lower_output_grade() {
    let (mut sim, f) = bakery();
    put(&mut sim, f, QualityGrade::Mid, true);
    let mid = good(&sim, "hand_tools", QualityGrade::Mid);
    let low = good(&sim, "hand_tools", QualityGrade::Low);
    let ri = {
        let db = &sim.context().services.database;
        db.facilities[sim.world().get::<FacilityTable>().def_index[f] as usize].recipe
    };
    let recipe =
        &mut std::sync::Arc::make_mut(&mut sim.context_mut().services.database).recipes[ri];
    recipe.aids.push(fes_data::defs::RecipeLine {
        good: GoodId(mid),
        quantity: 1,
    });
    recipe.aid_kind = fes_data::defs::AidKind::Quantity;
    let store = sim.context_mut().world.get_mut::<InputStore>();
    store.set_cap(f, low, 1);
    assert_eq!(0, store.add(f, low, 1));
    produce(&mut sim);
    assert_eq!(
        0,
        sim.world().get::<InputStore>().held(f, low),
        "low aid consumed"
    );
    let bread = good(&sim, "bread", QualityGrade::Mid);
    let markets = sim.world().get::<MarketStore>();
    let produced = &sim.world().get::<DemandForecast>().produced;
    let mut by_grade = [0; QualityGrade::COUNT];
    for (c, &g) in markets.cell_good.iter().enumerate() {
        if GoodId(g).base_index() == GoodId(bread).base_index() {
            by_grade[GoodId(g).grade() as usize] += produced[c];
        }
    }
    // The recipe keeps its 18 Low bread; Mid flour caps the 24+2+1 higher units at Mid.
    assert_eq!(
        [18, 27, 0, 0],
        by_grade,
        "low aid preserves the input-grade cap"
    );
}

#[test]
fn specialty_upgrade_cannot_exceed_consumed_grade() {
    let (mut sim, f) = bakery();
    put(&mut sim, f, QualityGrade::Low, true);
    let bread = good(&sim, "bread", QualityGrade::Low);
    let node = sim.world().get::<FacilityTable>().node[f] as usize;
    let specialties = sim
        .context_mut()
        .services
        .get_mut::<fes_sim::world::NodeSpecialties>();
    specialties.start[node] = specialties.base_good.len() as i32;
    specialties.count[node] = 1;
    specialties.base_good.push(GoodId(bread).base_index());
    let db = std::sync::Arc::make_mut(&mut sim.context_mut().services.database);
    db.config.specialty_grade_up_chance = Fx::ONE;
    db.config.specialty_output_multiplier = Fx::ONE;
    let lines = fes_sim::agents::production::lines_of(sim.context());
    assert!(
        (lines.start[f]..lines.start[f + 1]).any(|k| lines.up_good[k] >= 0),
        "force the specialty upgrade path"
    );
    produce(&mut sim);
    let markets = sim.world().get::<MarketStore>();
    let made = &sim.world().get::<DemandForecast>().produced;
    assert_eq!(45, made.iter().sum::<i64>());
    for (c, &g) in markets.cell_good.iter().enumerate() {
        if GoodId(g).base_index() == GoodId(bread).base_index() && g != bread {
            assert_eq!(0, made[c], "specialty upgrades obey the low ceiling");
        }
    }
}

#[test]
fn input_grades_are_deterministic() {
    let (mut a, f) = bakery();
    let (mut b, g) = bakery();
    put(&mut a, f, QualityGrade::Low, false);
    put(&mut b, g, QualityGrade::Low, false);
    produce(&mut a);
    produce(&mut b);
    assert_eq!(a.world_hash(), b.world_hash());
}

#[test]
fn build_fails_when_start_balances_exceed_supply() {
    for row in [
        "currency.coin_supply,1",
        "start.facility_cash_weeks,100000",
        "start.noble_purse_weeks,100000",
        "start.stock_weeks,100000",
    ] {
        let source = common::sample_config(&["world.sized_start,1", row]);
        let result = SimulationBuilder::from_data(&source, 1).unwrap().build();
        let error = match result {
            Ok(_) => panic!("start balances exceed supply"),
            Err(e) => e.to_string(),
        };
        assert!(
            error.contains("start balances")
                && error.contains("continent")
                && error.contains("supply"),
            "{error}"
        );
    }
}

#[test]
fn flat_start_rejects_insufficient_supply_too() {
    let source = common::sample_config(&["currency.coin_supply,1"]);
    let result = SimulationBuilder::from_data(&source, 1).unwrap().build();
    let error = match result {
        Ok(_) => panic!("flat start cannot seed negative money"),
        Err(e) => e.to_string(),
    };
    assert!(error.contains("start balances"), "{error}");
}

#[test]
fn alternate_grade_store_is_still_used_after_repurposing() {
    let (mut sim, f) = bakery();
    put(&mut sim, f, QualityGrade::Low, true);
    let g = good(&sim, "flour", QualityGrade::Low);
    let ctx = sim.context_mut();
    fes_sim::agents::input_store::consign_unused_store(
        &mut ctx.world,
        &ctx.services.database,
        ctx.services.get::<fes_sim::world::NodeTable>(),
        f,
    );
    assert_eq!(100, sim.world().get::<InputStore>().held(f, g));
}

#[test]
#[ignore = "long gate: Full-scale worlds, three seeds with prehistory"]
fn fullscale_supply_covers_opening_balances() {
    use fes_core::testing::fullscale_data_dir;
    use fes_data::{database::GameDatabase, FileDataSource};
    use fes_sim::agents::seeding::other_money;
    use fes_sim::world::NodeTable;

    let source = FileDataSource::new(fullscale_data_dir());
    let original = GameDatabase::load(&source).unwrap();
    let shipped = original.config.initial_coin_supply;
    let mut required = 0;
    for seed in 1..=3 {
        let mut db = original.clone();
        // Measure opening reservations before prehistory, with enough coins to inspect every continent.
        db.config.initial_coin_supply = 1_000_000_000;
        db.config.world_prehistory_weeks = 0;
        let map = fes_data::MapDef::load(&source).unwrap();
        let sim = SimulationBuilder::new(db, map, seed)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        common::assert_conserved(&sim, "fullscale opening supply probe");
        let nodes = sim.context().services.get::<NodeTable>();
        let m = sim.world().get::<MarketStore>();
        for (c, coins) in other_money(sim.world(), nodes).into_iter().enumerate() {
            let stock: i64 = (0..nodes.count())
                .filter(|&n| nodes.continent[n] as usize == c)
                .flat_map(|n| {
                    let first = m.market_cell_start[n] as usize;
                    first..first + m.market_cell_count[n] as usize
                })
                .map(|i| i64::from(m.owned_units(i)) * i64::from(m.price[i]))
                .sum();
            let low = minimum_supply(coins + stock, &original.config);
            println!("fullscale seed {seed}, continent {c}: fixed coins {coins}, stock {stock}, minimum supply {low}");
            required = required.max(low);
        }
    }
    println!("fullscale seeds 1-3: required {required}, shipped {shipped}");
    assert!(
        shipped >= required,
        "fullscale needs supply >= {required}, shipped {shipped}"
    );
    for seed in 1..=3 {
        let sim = common::build(&source, seed);
        if seed == 1 {
            shared_world::publish(shared_world::FREE, &sim.save());
        }
        common::assert_conserved(&sim, "shipped fullscale arrival");
        println!("fullscale seed {seed}: shipped supply builds through prehistory");
    }
}

fn minimum_supply(fixed: i64, config: &fes_data::SimulationConfig) -> i64 {
    let need = |supply| {
        fixed
            + config.bank_initial_reserve_share.mul_int(supply)
            + config.international_bank_reserve_share.mul_int(supply)
    };
    let (mut low, mut high) = (0, 1_000_000_000);
    while low < high {
        let mid = low + (high - low) / 2;
        if need(mid) <= mid {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    assert!(need(low) <= low && (low == 0 || need(low - 1) > low - 1));
    low
}

#[test]
fn off_grade_input_from_far_market_needs_a_road() {
    use fes_sim::world::{NodeTable, RoadDistances, RouteTable};
    for with_road in [false, true] {
        let (mut sim, f) = bakery();
        let node = sim.world().get::<FacilityTable>().node[f];
        let low = good(&sim, "flour", QualityGrade::Low);
        let far = another_market(&sim, node, node, low);
        sim.context_mut().services.get_mut::<NodeTable>().parent[node as usize] = far as i32;
        let cell = sim
            .world()
            .get::<MarketStore>()
            .try_find_cell(far, low)
            .unwrap();
        // The off-grade exists only at the distant market; the recipe's own cell stays local.
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        let own = markets.try_find_cell(node as usize, low).unwrap();
        markets.cell_good[own] = low + 1;
        common::set_market_offer(&mut sim, cell, 100);
        if !with_road {
            let services = &mut sim.context_mut().services;
            *services.get_mut::<RoadDistances>() =
                RoadDistances::build(services.get::<NodeTable>(), services.get::<RouteTable>(), 0);
        }
        let lines = fes_sim::agents::production::lines_of(sim.context());
        let k = (lines.start[f]..lines.start[f + 1])
            .find(|&k| lines.is_input[k] == fes_sim::agents::production::lines::INPUT_LINE)
            .unwrap();
        let source = lines.inputs(k).find(|&(g, c, _)| g == low && c == cell);
        if with_road {
            let cost = sim
                .context()
                .services
                .get::<RoadDistances>()
                .cost(node, far as i32)
                .unwrap();
            assert!(cost > 0);
            assert_eq!(
                Some((low, cell, cost)),
                source,
                "off-grade pays the road haul"
            );
        } else {
            assert_eq!(None, source, "distant off-grade needs a road");
        }
    }
}
