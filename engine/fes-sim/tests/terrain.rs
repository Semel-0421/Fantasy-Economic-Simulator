//! Terrain tags on facilities: placement, the primary fallback, repurposing and exclusive goods.
mod common;

use common::{build, data_dir};
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use fes_data::{DataError, DataSource, FileDataSource, MapDef};
use fes_sim::agents::facilities::{FacilityTable, OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::investment::may_stand;
use fes_sim::commands::facility::RepurposeFacility;
use fes_sim::world::{build_nodes, NodeTable};
use fes_sim::{Command, CommandResult, Simulation};
use std::collections::HashMap;
use std::sync::Arc;

const PLENTY: i64 = 1_000_000_000;

/// The terrain every drawn primary facility of the shipped data gets in these tests.
const TERRAIN: [(&str, &str); 9] = [
    ("wheat_farm", "plains"),
    ("barley_farm", "plains"),
    ("bean_farm", "plains"),
    ("vegetable_farm", "plains"),
    ("fishery", "plains"),
    ("iron_mine", "mountain"),
    ("copper_mine", "mountain"),
    ("sheep_pasture", "pasture"),
    ("dairy", "pasture"),
];

const AFFINITY: &str = "tag,good,kind\nplains,wheat,affinity\nmountain,iron_ore,affinity\nmountain,copper_ore,affinity\npasture,wool,affinity\nsmithing,iron_tools,affinity\n";
const EXCLUSIVE: &str = "tag,good,kind\nplains,wheat,affinity\nmountain,iron_ore,exclusive\nmountain,copper_ore,exclusive\npasture,wool,affinity\nsmithing,iron_tools,affinity\n";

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

/// The shipped facilities with a `terrain` column, and these specialties when given.
fn terrain_data(specialties: Option<&str>) -> Overlay {
    let inner = FileDataSource::new(data_dir());
    let base = inner.read_text("facilities.csv").expect("facilities.csv");
    let mut lines = Vec::new();
    for (i, line) in base.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let key = line.split(',').next().unwrap_or("");
        let terrain = if i == 0 {
            "terrain"
        } else {
            TERRAIN.iter().find(|(k, _)| *k == key).map_or("", |t| t.1)
        };
        lines.push(format!("{line},{terrain}"));
    }
    let mut files = HashMap::new();
    files.insert("facilities.csv".to_string(), lines.join("\n") + "\n");
    if let Some(text) = specialties {
        files.insert("specialties.csv".to_string(), text.to_string());
    }
    Overlay { inner, files }
}

fn nodes(sim: &Simulation) -> NodeTable {
    sim.context().services.get::<NodeTable>().clone()
}

fn is_drawn_primary(db: &GameDatabase, def_index: i32) -> bool {
    let def = &db.facilities[def_index as usize];
    def.tier == fes_core::IndustryTier::Primary && def.continent.is_none()
}

#[test]
fn primary_stands_only_on_its_terrain() {
    let sim = build(&terrain_data(None), 42);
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
    let sim = build(&terrain_data(None), 42);
    let db = Arc::clone(&sim.context().services.database);
    let nodes = nodes(&sim);
    let table = sim.world().get::<FacilityTable>();
    let bare: Vec<i32> = (0..nodes.count() as i32)
        .filter(|&n| nodes.level_of(n) == WorldLevel::Village && nodes.tag_mask[n as usize] == 0)
        .collect();
    assert!(
        !bare.is_empty(),
        "the shipped map has villages without tags"
    );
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
    let mut sim = build(&terrain_data(None), 42);
    let db = Arc::clone(&sim.context().services.database);
    let n = nodes(&sim);
    let plains = db.tag_bit("plains").expect("plains tag");
    let (f, node) = {
        let t = sim.world().get::<FacilityTable>();
        (0..t.count())
            .find(|&f| {
                t.owner[f] == OWNER_NPC
                    && n.level_of(t.node[f]) == WorldLevel::Village
                    && n.tag_mask[t.node[f] as usize] == plains
                    && db.facilities[t.def_index[f] as usize].terrain_mask == plains
            })
            .map(|f| (f, t.node[f]))
            .expect("a plains-only village with a plains facility")
    };
    let current = sim.world().get::<FacilityTable>().def_index[f];
    {
        let t = sim.context_mut().world.get_mut::<FacilityTable>();
        t.owner[f] = OWNER_PLAYER;
        t.repurposable[f] = 1;
        t.level[f] = 2;
    }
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
    for key in ["sheep_pasture", "dairy"] {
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
    let spawned = |specialties: &str| {
        let source = terrain_data(Some(specialties));
        let db = GameDatabase::load(&source).expect("database");
        let map = MapDef::load(&source).expect("map");
        let mut nodes = build_nodes(&map, &db.config).expect("nodes");
        nodes.set_tag_masks(&map, &db);
        let table = FacilityTable::spawn(&nodes, &db, 42).expect("spawn");
        (db, nodes, table)
    };
    let (db, nodes, table) = spawned(EXCLUSIVE);
    let (_, _, plain) = spawned(AFFINITY);
    let per = db.config.continental_producers as usize;
    let mountain = db.tag_bit("mountain").unwrap();
    assert_eq!(db.exclusive_tag_mask(), mountain);
    let makers: Vec<i32> = db
        .facilities
        .iter()
        .filter(|d| d.terrain_mask & mountain != 0)
        .map(|d| d.index)
        .collect();
    assert_eq!(makers.len(), 2, "iron and copper mines");
    assert_eq!(table.count(), plain.count() + makers.len() * per);
    // The extra producers close the table, facility by facility in index order.
    let tail = plain.count();
    for (i, &index) in makers.iter().enumerate() {
        let rows = tail + i * per..tail + (i + 1) * per;
        let mut at: Vec<i32> = Vec::new();
        for f in rows {
            assert_eq!(table.def_index[f], index);
            assert_eq!(table.owner[f], OWNER_NPC);
            assert_ne!(nodes.tag_mask[table.node[f] as usize] & mountain, 0);
            assert_eq!(nodes.level_of(table.node[f]), WorldLevel::Village);
            at.push(table.node[f]);
        }
        at.sort_unstable();
        at.dedup();
        assert_eq!(at.len(), per, "spread over distinct villages");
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
    let mut source = terrain_data(None);
    source.files.insert("config.csv".to_string(), config);
    let mut sim = build(&source, 42);
    sim.step().expect("step");
    while !sim.context().clock().is_new_year() {
        sim.step().expect("step");
    }
    let db = Arc::clone(&sim.context().services.database);
    let wheat = db
        .try_get_good("wheat", QualityGrade::Mid)
        .expect("wheat")
        .0;
    let farm = db
        .facilities
        .iter()
        .find(|d| d.key == "wheat_farm")
        .unwrap();
    assert_ne!(farm.terrain_mask, 0);
    let nation_node = {
        let world = &mut sim.context_mut().world;
        world.get_mut::<DevelopmentState>().subsidies.clear();
        world.get_mut::<BankState>().reserve[0] += 10_000_000;
        let nodes = world.get::<PurseState>().nation_nodes[0].clone();
        let markets = world.get_mut::<MarketStore>();
        for &n in &nodes {
            if let Some(cell) = markets.try_find_cell(n as usize, wheat) {
                markets.price[cell] = markets.good_base_price[wheat as usize] * 50;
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
    assert_eq!(policies[0].good, wheat, "the dearest good is wheat");
}
