//! Worlds that start in a later era, and saves that know which eras they hold (era change B1, L2).
use crate::common;
use common::eras::{build_in, db, mid};
use common::{assert_conserved, data_dir, free_config, sample_config, Sample};
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, Method};
use fes_data::{EraSpan, FileDataSource, MapDef};
use fes_save::{read_save, write_save};
use fes_sim::agents::eras::TradeState;
use fes_sim::agents::groups::KIND_STATE_ENTERPRISE;
use fes_sim::agents::research::Research;
use fes_sim::agents::{FacilityTable, GroupTable};
use fes_sim::world::NodeTable;
use fes_sim::{SimError, Simulation, SimulationBuilder};

const VEIN: &str = "aether_vein";

/// The free world as the game sizes it, without its unreported history.
fn sized() -> Sample {
    free_config(&["world.prehistory_weeks,0"])
}

/// A world in eras 3 and 4 whose second continent has no aether veins.
fn without_veins(source: &Sample) -> Simulation {
    let db = GameDatabase::load_eras(source, EraSpan { start: 3, last: 4 }).expect("database");
    let mut map = MapDef::load(source).expect("map");
    let barren = map.nodes.iter_mut().filter(|n| n.key.starts_with("bor"));
    barren.for_each(|node| node.tags.retain(|tag| tag != VEIN));
    let builder = SimulationBuilder::new(db, map, 42).with_default_modules();
    builder.expect("modules").build().expect("build")
}

/// Every workshop: its type, the method it runs and its continent.
fn workshops(sim: &Simulation) -> Vec<(FacilityDef, Method, i32)> {
    let (db, table) = (db(sim), sim.world().get::<FacilityTable>());
    let nodes = sim.context().services.get::<NodeTable>();
    let of = |f: usize| {
        let def = db.facilities[table.def_index[f] as usize].clone();
        let method = def.method(table.method[f]);
        assert_eq!(method.era, table.method[f], "{}", def.key);
        assert_eq!(table.method_turn[f], -1, "{}", def.key);
        (def, method, nodes.continent[table.node[f] as usize])
    };
    (0..table.count()).map(of).collect()
}

#[test]
fn a_start_in_era_three_is_whole() {
    let span = EraSpan { start: 3, last: 4 };
    let builder = SimulationBuilder::from_data_in(&sized(), span, 42).expect("builder");
    let mut sim = builder.build().expect("build");
    let db = db(&sim);

    for (def, method, _) in workshops(&sim) {
        assert_eq!(method, def.method(3), "{}", def.key);
    }

    let world = sim.world();
    let trade = world.get::<TradeState>();
    let in_trade = |key: &str| trade.in_trade[mid(&sim, key).base_index() as usize] == 1;
    assert!(in_trade("soap") && in_trade("canned_food"));
    let canned = mid(&sim, "canned_food").base_index();
    let greens = db.food_groups.iter().find(|group| group.key == "greens");
    assert!(greens.expect("the group").preserved.contains(&canned));

    let tree = &world.get::<Research>().tree;
    for (id, tech) in db.techs().iter().enumerate() {
        let id = id as u8;
        assert_eq!(
            tree.finished(-1, id),
            tech.era <= 3,
            "{} {}",
            tech.trade,
            tech.era
        );
        assert_eq!(
            tree.somewhere(id),
            tech.era <= 3,
            "{} {}",
            tech.trade,
            tech.era
        );
    }

    let (table, groups) = (world.get::<FacilityTable>(), world.get::<GroupTable>());
    let nodes = sim.context().services.get::<NodeTable>();
    let vein = db.tag_bit(VEIN).expect("a tag");
    let is_mine = |f: &usize| db.facilities[table.def_index[*f] as usize].key == "aether_mine";
    let mines: Vec<usize> = (0..table.count()).filter(is_mine).collect();
    for continent in 0..nodes.continent_count() {
        let here = |&f: &usize| nodes.continent[table.node[f] as usize] == continent;
        assert!(mines.iter().any(here), "a mine on continent {continent}");
    }
    for f in mines {
        assert_ne!(nodes.tag_mask[table.node[f] as usize] & vein, 0);
        assert_eq!(groups.kind[table.group[f] as usize], KIND_STATE_ENTERPRISE);
    }

    for week in 0..13 {
        assert_conserved(&sim, &format!("week {week}"));
        sim.step().expect("a week");
    }
    assert_conserved(&sim, "week 13");
}

#[test]
fn a_continent_without_fuel_starts_without_it() {
    for source in [sized(), sample_config(&[])] {
        let sim = without_veins(&source);
        let db = db(&sim);
        let fuel = mid(&sim, "aether_fuel").base_index();
        let burns = |method: &Method| {
            let inputs = &db.recipes[method.recipe].inputs;
            inputs.iter().any(|line| line.good.base_index() == fuel)
        };
        let (mut older, mut newest) = (0, 0);
        for (def, method, continent) in workshops(&sim) {
            if continent == 0 {
                assert_eq!(method, def.method(3), "{}", def.key);
                newest += i32::from(burns(&method));
                continue;
            }
            assert_ne!(def.key, "aether_mine");
            if burns(&method) {
                assert!(def.methods_to(3).iter().all(burns), "{}", def.key);
            } else if burns(&def.method(3)) {
                let without = def.methods_to(3).iter().rfind(|method| !burns(method));
                assert_eq!(Some(&method), without, "{}", def.key);
                older += 1;
            }
        }
        assert!(older > 0 && newest > 0, "workshops of both kinds stand");
    }
}

#[test]
fn a_save_finds_its_own_eras() {
    let source = FileDataSource::new(data_dir());
    for (start, last) in [(1, 1), (1, 4), (3, 4)] {
        let sim = build_in((start, last), 42);
        let loaded = Simulation::open(&source, &sim.save()).expect("its own eras");
        assert_eq!((db(&loaded).era(), db(&loaded).last_era()), (start, last));
        assert_eq!(loaded.world_hash(), sim.world_hash());
    }
}

#[test]
fn a_save_of_other_eras_is_refused_with_a_message() {
    let source = FileDataSource::new(data_dir());
    let is_foreign =
        |error: &SimError| matches!(error, SimError::Invalid(text) if text.contains("data hash"));
    let refusal = |bytes: &[u8]| {
        let db = GameDatabase::load_eras(&source, EraSpan { start: 1, last: 4 }).unwrap();
        let map = MapDef::load(&source).expect("map");
        match Simulation::load(db, map, bytes) {
            Err(error) => error,
            Ok(_) => panic!("the save was taken"),
        }
    };
    let error = refusal(&build_in((1, 2), 42).save());
    assert!(is_foreign(&error), "{error}");

    let (mut header, mut sections) = read_save(&build_in((1, 4), 42).save()).expect("a save");
    header.data_hash ^= 1;
    let error = Simulation::open(&source, &write_save(&header, &sections)).err();
    assert!(is_foreign(&error.expect("no eras fit")));

    header.data_hash ^= 1;
    sections.retain(|section| section.key != "agents.eras");
    let error = refusal(&write_save(&header, &sections)).to_string();
    assert!(error.contains("agents.eras"), "{error}");
}
