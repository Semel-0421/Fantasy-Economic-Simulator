//! Saving mid-run and loading continues the golden run (C# `GoldenRunTests` save/load).
use fes_core::testing::fixtures_dir;
use fes_core::testing::flat_free_data_dir as free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::full_run::{compare_turn, RunFixture};
use fes_sim::{Simulation, SimulationBuilder};

const RUN: &str = "Default_Seed1_ThirtyYears";

fn definitions() -> (GameDatabase, MapDef) {
    let dir = free_data_dir();
    let source = FileDataSource::new(dir);
    (
        GameDatabase::load(&source).expect("database"),
        MapDef::load(&source).expect("map"),
    )
}

#[test]
#[ignore = "long gate: replays 520 recorded turns with saves"]
fn save_load_mid_run_continues() {
    let (db, map) = definitions();
    let run = RunFixture::load(&fixtures_dir().join("runs").join(RUN)).expect("fixture");
    let mut sim = SimulationBuilder::new(db.clone(), map.clone(), run.seed)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build");
    let mut saves = Vec::new();
    for expected in run.turns.iter().take_while(|t| t.turn <= 520) {
        sim.step().expect("step");
        assert_eq!(compare_turn(&sim, expected), None, "turn {}", expected.turn);
        if expected.turn == 52 || expected.turn == 520 {
            saves.push((expected.turn, sim.save()));
        }
    }
    assert_eq!(saves.len(), 2);
    for (at, bytes) in saves {
        let mut loaded = Simulation::load(db.clone(), map.clone(), &bytes).expect("load");
        assert_eq!(loaded.turn(), at);
        for expected in run.turns.iter().filter(|t| t.turn > at).take(10) {
            loaded.step().expect("step");
            assert_eq!(
                compare_turn(&loaded, expected),
                None,
                "after load at {at}, turn {}",
                expected.turn
            );
        }
    }
}

fn built(seed: u64) -> Simulation {
    let (db, map) = definitions();
    SimulationBuilder::new(db, map, seed)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build")
}

/// An NPC facility with an owner group and an aid, its float and its first output's base good.
fn aided_facility(sim: &Simulation) -> (usize, i32, i32) {
    use fes_sim::agents::{FacilityTable, PurseState};
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let float = &sim.world().get::<PurseState>().node_float;
    (0..facilities.count())
        .find_map(|f| {
            let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize].recipe];
            let nation = float[facilities.node[f] as usize];
            (facilities.owner[f] == fes_sim::agents::facilities::OWNER_NPC
                && facilities.group[f] >= 0
                && !recipe.aids.is_empty()
                && nation >= 0)
                .then(|| (f, nation, recipe.outputs[0].good.base_index()))
        })
        .expect("an aided NPC facility")
}

#[test]
fn a_mandate_makes_a_frugal_owner_buy() {
    use fes_sim::agents::development::{AidPolicy, AID_MANDATE, AID_SUBSIDY};
    use fes_sim::agents::groups::{HABIT_CUSTOMARY, HABIT_FRUGAL};
    use fes_sim::agents::production::aid_week;
    use fes_sim::agents::{DevelopmentState, FacilityTable, GroupTable};
    let mut sim = built(1);
    let (f, nation, good) = aided_facility(&sim);
    let world = &mut sim.context_mut().world;
    let group = world.get::<FacilityTable>().group[f] as usize;
    world.get_mut::<GroupTable>().aid_habit[group] = HABIT_FRUGAL;
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let week = aid_week(sim.world(), &db);
    assert_eq!((week.habit[f], week.subsidy[f]), (HABIT_FRUGAL, 0));
    assert!(week.key[f] >= 0);
    let policies = &mut sim
        .context_mut()
        .world
        .get_mut::<DevelopmentState>()
        .aid_policies;
    for kind in [AID_MANDATE, AID_SUBSIDY] {
        policies.push(AidPolicy {
            kind,
            nation,
            good,
            end_year: 9,
        });
    }
    let week = aid_week(sim.world(), &db);
    let share = db.config.aid_subsidy_share.raw();
    assert_eq!((week.habit[f], week.subsidy[f]), (HABIT_CUSTOMARY, share));
}

#[test]
fn aid_policies_survive_a_save() {
    use fes_sim::agents::development::{AidPolicy, AID_SUBSIDY};
    use fes_sim::agents::DevelopmentState;
    let (db, map) = definitions();
    let mut sim = built(1);
    sim.step().expect("a week");
    let development = sim.context_mut().world.get_mut::<DevelopmentState>();
    development.aid_policies.push(AidPolicy {
        kind: AID_SUBSIDY,
        nation: 0,
        good: 3,
        end_year: 4,
    });
    assert!(
        development.aid_runs.iter().sum::<i32>() > 0,
        "a week counts runs"
    );
    let mut loaded = Simulation::load(db, map, &sim.save()).expect("load");
    let aid = |sim: &Simulation| {
        let d = sim.world().get::<DevelopmentState>();
        (
            d.aid_policies.clone(),
            d.aid_runs.clone(),
            d.aid_aided.clone(),
            d.aid_lined.clone(),
        )
    };
    assert_eq!(aid(&loaded), aid(&sim));
    sim.step().expect("a week");
    loaded.step().expect("a week after loading");
    assert_eq!(loaded.world_hash(), sim.world_hash());
}

/// Era 1 of `data/free`, after one week, with every nation rich and only two necessities dear:
/// bread, which no era-1 recipe makes with an aid line, dearest, and produce, whose farm has one,
/// less dear. Every aid policy the review enacts names a good its nation ran aid-lined last week,
/// and the mandate falls on produce, never on bread (user 2026-12-22).
#[test]
fn era_one_aid_policies_name_goods_with_an_aid() {
    use fes_sim::agents::development::AID_MANDATE;
    use fes_sim::agents::subsidies::SubsidySystem;
    use fes_sim::agents::{BankState, DevelopmentState};
    use fes_sim::economy::MarketStore;
    use fes_sim::System;
    // No product subsidy, which would rule out the aid subsidy.
    let (mut db, map) = definitions();
    db.config.subsidy_max_per_nation = 0;
    let base = |key: &str| {
        db.goods
            .iter()
            .find(|g| g.base_key == key)
            .map(|g| g.id.base_index())
            .expect(key)
    };
    let (bread, produce) = (base("bread"), base("produce"));
    let bases = db.base_good_count();
    let mut sim = SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build");
    sim.step().expect("a week");
    let world = &mut sim.context_mut().world;
    // Last week's counts, read before anything resets them.
    let lined = world.get::<DevelopmentState>().aid_lined.clone();
    assert!(
        lined
            .chunks(bases)
            .all(|nation| nation[bread as usize] == 0),
        "bread has no aid in era 1"
    );
    assert!(
        lined
            .chunks(bases)
            .any(|nation| nation[produce as usize] > 0),
        "some nation ran a produce farm aid-lined"
    );
    world.get_mut::<fes_sim::SimClock>().turn = 52;
    let markets = world.get_mut::<MarketStore>();
    for c in 0..markets.cell_count() {
        let good = markets.cell_good[c];
        let times = match fes_core::GoodId(good).base_index() {
            b if b == bread => 3,
            b if b == produce => 2,
            _ => 1,
        };
        markets.price[c] = markets.good_base_price[good as usize] * times;
    }
    for reserve in &mut world.get_mut::<BankState>().reserve {
        *reserve += 10_000_000;
    }
    world.get_mut::<DevelopmentState>().aid_policies.clear();
    SubsidySystem::default()
        .execute(sim.context_mut())
        .expect("review");
    let policies = &sim.world().get::<DevelopmentState>().aid_policies;
    assert!(
        policies.iter().any(|p| p.kind == AID_MANDATE),
        "the review enacts a mandate"
    );
    for p in policies {
        let key = p.nation as usize * bases + p.good as usize;
        assert!(
            lined.get(key).is_some_and(|&n| n > 0),
            "policy {p:?} names a good its nation did not run aid-lined"
        );
        assert!(
            p.kind != AID_MANDATE || p.good == produce,
            "mandate {p:?} is not on produce"
        );
    }
}

/// A save inside a grain season, its harvest partly in, runs on as the unsaved world does.
#[test]
fn a_save_in_mid_season_continues_the_same() {
    let mut land = crate::common::seasons::Farmland::new("grain_farm");
    let f = land.farms[0];
    land.until_mid_season(f);
    let (db, map) = crate::common::seasons::seed_data();
    let mut loaded = Simulation::load(db, map, &land.sim.save()).expect("load");
    for _ in 0..30 {
        land.step(1);
        loaded.step().unwrap();
        assert_eq!(land.sim.world_hash(), loaded.world_hash());
    }
}
