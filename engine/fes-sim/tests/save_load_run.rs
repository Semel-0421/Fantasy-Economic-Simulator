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

/// Era 1 of `data/free`, after one week with every good dear and every nation rich: each aid
/// policy the review enacts names a good that a recipe with an aid line makes (user 2026-12-22).
#[test]
fn era_one_aid_policies_name_goods_with_an_aid() {
    use fes_sim::agents::subsidies::SubsidySystem;
    use fes_sim::agents::{BankState, DevelopmentState};
    use fes_sim::economy::MarketStore;
    use fes_sim::System;
    // No product subsidy, which would rule out the aid subsidy.
    let (mut db, map) = definitions();
    db.config.subsidy_max_per_nation = 0;
    let mut sim = SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build");
    sim.step().expect("a week");
    let world = &mut sim.context_mut().world;
    world.get_mut::<fes_sim::SimClock>().turn = 52;
    let markets = world.get_mut::<MarketStore>();
    for c in 0..markets.cell_count() {
        markets.price[c] = markets.good_base_price[markets.cell_good[c] as usize] * 2;
    }
    for reserve in &mut world.get_mut::<BankState>().reserve {
        *reserve += 10_000_000;
    }
    world.get_mut::<DevelopmentState>().aid_policies.clear();
    SubsidySystem::default()
        .execute(sim.context_mut())
        .expect("review");
    let db = &sim.context().services.database;
    let aided = |good: i32| {
        db.facilities.iter().any(|def| {
            let recipe = &db.recipes[def.recipe];
            !recipe.aids.is_empty()
                && recipe
                    .outputs
                    .first()
                    .is_some_and(|out| out.good.base_index() == good)
        })
    };
    let policies = &sim.world().get::<DevelopmentState>().aid_policies;
    assert!(!policies.is_empty(), "the review enacts aid policies");
    for p in policies {
        assert!(aided(p.good), "policy {p:?} names a good without an aid");
    }
}
