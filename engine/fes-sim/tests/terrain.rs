//! Terrain tags on facilities: placement, the primary fallback, repurposing and exclusive goods.
use crate::common;

use common::{build, data_dir};
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use fes_data::{DataError, DataSource, FileDataSource, MapDef};
use fes_sim::agents::facilities::{FacilityTable, OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::investment::may_stand;
use fes_sim::commands::facility::RepurposeFacility;
use fes_sim::seasons::crops::StandingCrops;
use fes_sim::world::{build_nodes, NodeTable};
use fes_sim::{Command, CommandResult, Simulation};
use std::collections::HashMap;
use std::sync::Arc;

const PLENTY: i64 = 1_000_000_000;

/// The shipped data with some files replaced.
struct Overlay {
    inner: FileDataSource,
    files: HashMap<String, String>,
}

impl DataSource for Overlay {
    fn exists(&self, name: &str) -> bool {
        self.files.contains_key(name) || self.inner.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        match self.files.get(name) {
            Some(text) => Ok(text.clone()),
            None => self.inner.read_text(name),
        }
    }
}

fn shipped() -> Overlay {
    Overlay {
        inner: FileDataSource::new(data_dir()),
        files: HashMap::new(),
    }
}

/// The shipped map with the tags of these villages removed.
fn bare_villages(keys: &[&str]) -> Overlay {
    let mut source = shipped();
    let text = source.read_text("map_nodes.csv").expect("map_nodes.csv");
    let mut lines = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let mut cells: Vec<String> = line.split(',').map(str::to_string).collect();
        if i > 0 && keys.contains(&cells[0].as_str()) {
            cells[4].clear();
        }
        lines.push(cells.join(","));
    }
    source.files.insert(
        "map_nodes.csv".to_string(),
        lines.join(
            "
",
        ) + "
",
    );
    source
}

fn nodes(sim: &Simulation) -> NodeTable {
    sim.context().services.get::<NodeTable>().clone()
}

fn is_drawn_primary(db: &GameDatabase, def_index: i32) -> bool {
    let def = &db.facilities[def_index as usize];
    def.tier == fes_core::IndustryTier::Primary && def.terrain_mask & db.exclusive_tag_mask() == 0
}

#[test]
fn primary_stands_only_on_its_terrain() {
    let sim = build(&shipped(), 42);
    let db = Arc::clone(&sim.context().services.database);
    let nodes = nodes(&sim);
    let table = sim.world().get::<FacilityTable>();
    let mut checked = 0;
    for f in 0..table.count() {
        let def = &db.facilities[table.def_index[f] as usize];
        if def.terrain_mask == 0 {
            continue;
        }
        assert_ne!(
            nodes.tag_mask[table.node[f] as usize] & def.terrain_mask,
            0,
            "{} stands at {} without its terrain",
            def.key,
            nodes.key_of(table.node[f])
        );
        checked += 1;
    }
    assert!(checked > 10, "only {checked} terrain facilities were drawn");
}

#[test]
fn village_without_matching_terrain_gets_no_primary() {
    let bare_keys = ["aur_n1_r1_c1_v1", "bor_n1_r2_c2_v1"];
    let sim = build(&bare_villages(&bare_keys), 42);
    let db = Arc::clone(&sim.context().services.database);
    let nodes = nodes(&sim);
    let table = sim.world().get::<FacilityTable>();
    let bare: Vec<i32> = (0..nodes.count() as i32)
        .filter(|&n| nodes.level_of(n) == WorldLevel::Village && nodes.tag_mask[n as usize] == 0)
        .collect();
    assert_eq!(bare.len(), bare_keys.len(), "the villages without tags");
    for f in 0..table.count() {
        if bare.contains(&table.node[f]) {
            assert!(
                !is_drawn_primary(&db, table.def_index[f]),
                "{} at a village without terrain",
                db.facilities[table.def_index[f] as usize].key
            );
        }
    }
    // Villages that do carry tags still get primaries.
    let tagged = (0..table.count()).any(|f| {
        nodes.level_of(table.node[f]) == WorldLevel::Village
            && is_drawn_primary(&db, table.def_index[f])
    });
    assert!(tagged);
}

#[test]
fn repurpose_refused_without_terrain() {
    let mut sim = build(&shipped(), 42);
    let db = Arc::clone(&sim.context().services.database);
    let n = nodes(&sim);
    let plains = db.tag_bit("plains").expect("plains tag");
    // A village with plains but neither pasture nor mountain, running a plains facility.
    let outside = db.tag_bit("pasture").unwrap() | db.tag_bit("mountain").unwrap();
    let (f, node) = {
        let t = sim.world().get::<FacilityTable>();
        (0..t.count())
            .find(|&f| {
                let mask = n.tag_mask[t.node[f] as usize];
                t.owner[f] == OWNER_NPC
                    && n.level_of(t.node[f]) == WorldLevel::Village
                    && mask & plains != 0
                    && mask & outside == 0
                    && db.facilities[t.def_index[f] as usize].terrain_mask == plains
            })
            .map(|f| (f, t.node[f]))
            .expect("a plains village with a plains facility")
    };
    let current = sim.world().get::<FacilityTable>().def_index[f];
    {
        let t = sim.context_mut().world.get_mut::<FacilityTable>();
        t.owner[f] = OWNER_PLAYER;
        t.repurposable[f] = 1;
        t.level[f] = 2;
    }
    // Its field is empty: a standing crop would be refused before the terrain is asked.
    *sim.context_mut().world.get_mut::<StandingCrops>() = StandingCrops::default();
    sim.context_mut()
        .world
        .get_mut::<fes_sim::agents::player::PlayerState>()
        .node = node;
    let continent = n.continent[node as usize] as usize;
    sim.context_mut()
        .world
        .get_mut::<fes_sim::agents::player::PlayerState>()
        .coins[continent] = PLENTY;
    let validate = |sim: &Simulation, key: &str| {
        RepurposeFacility {
            facility: f as i32,
            def_key: key.to_string(),
        }
        .validate(sim.context())
    };
    // Pasture and mountain facilities may not stand here; the engine's own check agrees.
    for key in ["ranch", "mine"] {
        let def = db.facilities.iter().find(|d| d.key == key).unwrap();
        assert!(!may_stand(def, &n, node), "{key}");
        assert_eq!(
            validate(&sim, key),
            CommandResult::Error("That use is not possible here.".to_string()),
            "{key}"
        );
    }
    // Another plains facility is fine.
    let other = db
        .facilities
        .iter()
        .find(|d| d.index != current && d.terrain_mask == plains && !d.state_owned)
        .expect("another plains facility");
    assert_eq!(validate(&sim, &other.key), CommandResult::Ok);
}

#[test]
fn exclusive_good_spawns_on_tagged_villages() {
    let source = shipped();
    let db = GameDatabase::load(&source).expect("database");
    let map = MapDef::load(&source).expect("map");
    let mut nodes = build_nodes(&map, &db.config).expect("nodes");
    nodes.set_tag_masks(&map, &db);
    let table = FacilityTable::spawn(&nodes, &db, 42, &fes_sim::WorldState::default());
    let per = db.config.continental_producers as usize;
    let makers: Vec<&fes_data::defs::FacilityDef> = db
        .facilities
        .iter()
        .filter(|d| d.terrain_mask & db.exclusive_tag_mask() != 0)
        .collect();
    assert_eq!(makers.len(), 10, "the ten specialty raw facilities");
    // They are never drawn at random: the table holds exactly `per` of each, in facility index
    // order, after the drawn producers.
    let first = (0..table.count())
        .find(|&f| makers.iter().any(|d| d.index == table.def_index[f]))
        .expect("an exclusive producer");
    for (i, def) in makers.iter().enumerate() {
        for f in 0..first {
            assert_ne!(table.def_index[f], def.index, "{} drawn at random", def.key);
        }
        let rows = first + i * per..first + (i + 1) * per;
        let mut at: Vec<i32> = Vec::new();
        for f in rows {
            assert_eq!(table.def_index[f], def.index);
            assert_eq!(table.owner[f], OWNER_NPC);
            assert_ne!(nodes.tag_mask[table.node[f] as usize] & def.terrain_mask, 0);
            assert_eq!(nodes.level_of(table.node[f]), WorldLevel::Village);
            at.push(table.node[f]);
        }
        at.sort_unstable();
        at.dedup();
        let tags = def.terrain_mask & db.exclusive_tag_mask();
        let villages = (0..nodes.count())
            .filter(|&n| {
                nodes.level_of(n as i32) == WorldLevel::Village && nodes.tag_mask[n] & tags != 0
            })
            .count();
        assert_eq!(
            at.len(),
            per.min(villages),
            "{}: spread across tagged villages",
            def.key
        );
    }
}

/// Types with no node on a continent where they may stand and the tier has a slot.
const NO_SITE: [(&str, usize); 0] = [];

fn has_producer(table: &FacilityTable, nodes: &NodeTable, def: i32, continent: i32) -> bool {
    (0..table.count())
        .any(|f| table.def_index[f] == def && nodes.continent[table.node[f] as usize] == continent)
}

#[test]
fn every_facility_type_has_a_producer_per_continent() {
    for seed in [1u64, 2, 3] {
        let sim = build(&shipped(), seed);
        let db = Arc::clone(&sim.context().services.database);
        let nodes = nodes(&sim);
        let table = sim.world().get::<FacilityTable>();
        let types = db
            .facilities
            .iter()
            .filter(|d| d.terrain_mask & db.exclusive_tag_mask() == 0);
        for def in types {
            for continent in 0..nodes.continent_count() {
                let excepted = NO_SITE.contains(&(def.key.as_str(), continent as usize));
                let has = has_producer(table, &nodes, def.index, continent);
                assert!(
                    has || excepted,
                    "seed {seed}: no {} on continent {continent}",
                    def.key
                );
            }
        }
    }
}

#[test]
fn subsidy_selects_a_terrain_bound_good_dear_in_the_nation() {
    use fes_core::QualityGrade;
    use fes_sim::agents::development::{DevelopmentState, SubsidyPolicy};
    use fes_sim::agents::subsidies::SubsidySystem;
    use fes_sim::agents::{BankState, PurseState};
    use fes_sim::economy::MarketStore;
    use fes_sim::System;

    let config = common::sample_config(&["state.subsidy_max_per_nation,1"])
        .read_text("config.csv")
        .expect("config");
    let mut source = shipped();
    source.files.insert("config.csv".to_string(), config);
    let mut sim = build(&source, 42);
    sim.step().expect("step");
    while !sim.context().clock().is_new_year() {
        sim.step().expect("step");
    }
    let db = Arc::clone(&sim.context().services.database);
    let grain = db
        .try_get_good("grain", QualityGrade::Mid)
        .expect("grain")
        .0;
    let farm = db
        .facilities
        .iter()
        .find(|d| d.key == "grain_farm")
        .unwrap();
    assert_ne!(farm.terrain_mask, 0);
    let nation_node = {
        let world = &mut sim.context_mut().world;
        world.get_mut::<DevelopmentState>().subsidies.clear();
        world.get_mut::<BankState>().reserve[0] += 10_000_000;
        let nodes = world.get::<PurseState>().nation_nodes[0].clone();
        let markets = world.get_mut::<MarketStore>();
        for &n in &nodes {
            if let Some(cell) = markets.try_find_cell(n as usize, grain) {
                markets.price[cell] = markets.good_base_price[grain as usize] * 50;
            }
        }
        nodes
    };
    assert!(!nation_node.is_empty());
    SubsidySystem::default()
        .execute(sim.context_mut())
        .expect("subsidies");
    let policies: Vec<SubsidyPolicy> = sim
        .world()
        .get::<DevelopmentState>()
        .subsidies
        .iter()
        .filter(|p| p.nation == 0)
        .cloned()
        .collect();
    assert_eq!(policies.len(), 1);
    assert_eq!(policies[0].good, grain, "the dearest good is grain");
}
