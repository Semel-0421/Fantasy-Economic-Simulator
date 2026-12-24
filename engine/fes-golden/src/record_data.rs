//! Recording of the data-only fixtures: `data/*.json`, `build/*.json` and `fullscale/turns.json`.
use crate::data_dir;
use fes_data::database::{data_hash, GameDatabase};
use fes_data::{CsvTable, FileDataSource, MapDef, SimulationConfig};
use fes_sim::agents::AgentsModule;
use fes_sim::economy::EconomyModule;
use fes_sim::world::{build_nodes, build_routes, WorldModule};
use fes_sim::{module_order, Module, SimulationBuilder};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Turns of the full-scale world whose hashes `fullscale/turns.json` keeps (0 through this).
const FULLSCALE_LAST_TURN: i32 = 11;

/// Writes one compact JSON document and a final newline, creating the directory.
pub fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    write_bytes(path, (text + "\n").as_bytes())
}

pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn specialty_tags(dir: &Path) -> Result<Vec<String>, String> {
    let path = dir.join("specialties.csv");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let table = CsvTable::parse("specialties.csv", &text).map_err(|e| e.to_string())?;
    let mut tags: Vec<String> = Vec::new();
    for row in 0..table.row_count() {
        let tag = table.get_string(row, "tag").map_err(|e| e.to_string())?;
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    Ok(tags)
}

fn load_shipped(fixtures: &Path, data: Option<&Path>) -> Result<(GameDatabase, MapDef), String> {
    let source = FileDataSource::new(data_dir(fixtures, data));
    let db = GameDatabase::load(&source).map_err(|e| e.to_string())?;
    let map = MapDef::load(&source).map_err(|e| e.to_string())?;
    Ok((db, map))
}

/// Writes `data/*.json` for the shipped data; returns the files written.
pub fn record_data(fixtures: &Path, data: Option<&Path>) -> Result<Vec<PathBuf>, String> {
    let (db, map) = load_shipped(fixtures, data)?;
    let defaults = SimulationConfig::load(None).map_err(|e| e.to_string())?;
    let tags = specialty_tags(&data_dir(fixtures, data))?;
    let mut definitions = db.to_parity_json(&tags);
    if let Some(object) = definitions.as_object_mut() {
        object.insert("Map".to_string(), map.to_parity_json());
    }
    let hashes = json!({
        "content_hash": db.content_hash().to_string(),
        "map_hash": map.compute_hash().to_string(),
        "data_hash": data_hash(&db, &map).to_string(),
        "config_hash": db.config.compute_hash().to_string(),
    });
    let out = fixtures.join("data");
    let files: [(&str, Value); 5] = [
        ("config_effective.json", json!(db.config.effective_values())),
        (
            "config_defaults_effective.json",
            json!(defaults.effective_values()),
        ),
        ("config_fields.json", db.config.to_parity_json()),
        ("definitions.json", definitions),
        ("hashes.json", hashes),
    ];
    let mut written = Vec::new();
    for (name, value) in files {
        write_json(&out.join(name), &value)?;
        written.push(out.join(name));
    }
    Ok(written)
}

fn slice(all: &[i32], start: i32, count: i32) -> Value {
    json!(&all[start as usize..(start + count) as usize])
}

fn nodes_json(db: &GameDatabase, map: &MapDef) -> Result<Value, String> {
    let nodes = build_nodes(map, &db.config).map_err(|e| e.to_string())?;
    let (routes, _) = build_routes(map, &nodes, &db.config).map_err(|e| e.to_string())?;
    let node_rows: Vec<Value> = (0..nodes.count())
        .map(|i| {
            json!({
                "key": nodes.key_of(i as i32),
                "level": nodes.level[i],
                "parent": nodes.parent[i],
                "continent": nodes.continent[i],
                "core": nodes.core[i],
                "child_start": nodes.child_start[i],
                "child_count": nodes.child_count[i],
                "children": slice(&nodes.children, nodes.child_start[i], nodes.child_count[i]),
            })
        })
        .collect();
    let route_rows: Vec<Value> = (0..routes.count())
        .map(|r| {
            json!({
                "from": routes.from[r],
                "to": routes.to[r],
                "travel_turns": routes.travel_turns[r],
                "cost_per_unit": routes.cost_per_unit[r],
                "base_fee": routes.base_fee[r],
                "terrain": routes.terrain[r],
            })
        })
        .collect();
    let outgoing: Vec<Value> = (0..nodes.count())
        .map(|n| {
            json!({
                "out_start": routes.out_start[n],
                "out_count": routes.out_count[n],
                "routes": slice(&routes.route_index, routes.out_start[n], routes.out_count[n]),
            })
        })
        .collect();
    Ok(json!({"nodes": node_rows, "routes": route_rows, "outgoing": outgoing}))
}

fn systems_json(db: &GameDatabase, map: &MapDef) -> Result<Value, String> {
    let sim = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .map_err(|e| e.to_string())?;
    let systems: Vec<Value> = sim
        .system_infos()
        .into_iter()
        .map(|(id, phase, order)| json!({"id": id, "phase": format!("{phase:?}"), "order": order}))
        .collect();
    let modules: Vec<Box<dyn Module>> = vec![
        Box::new(WorldModule),
        Box::new(EconomyModule),
        Box::new(AgentsModule),
    ];
    let order = module_order(&modules).map_err(|e| e.to_string())?;
    let modules: Vec<Value> = order
        .into_iter()
        .map(|i| json!({"id": modules[i].id(), "requires": modules[i].requires()}))
        .collect();
    Ok(json!({"systems": systems, "modules": modules}))
}

/// Writes `build/nodes.json` and `build/systems.json` for the shipped data.
pub fn record_build(fixtures: &Path, data: Option<&Path>) -> Result<Vec<PathBuf>, String> {
    let (db, map) = load_shipped(fixtures, data)?;
    let out = fixtures.join("build");
    write_json(&out.join("nodes.json"), &nodes_json(&db, &map)?)?;
    write_json(&out.join("systems.json"), &systems_json(&db, &map)?)?;
    Ok(vec![out.join("nodes.json"), out.join("systems.json")])
}

/// Writes `fullscale/turns.json`: the world hash of the full-scale world (seed 1) at turns 0-11.
pub fn record_fullscale(fixtures: &Path) -> Result<PathBuf, String> {
    let source = FileDataSource::new(fixtures.join("../../data/fullscale"));
    let mut sim = SimulationBuilder::from_data(&source, 1)
        .and_then(SimulationBuilder::build)
        .map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for turn in 0..=FULLSCALE_LAST_TURN {
        if turn > 0 {
            sim.step().map_err(|e| e.to_string())?;
        }
        rows.push(format!(
            "{{\"turn\":{turn},\"world_hash\":\"{}\"}}",
            sim.world_hash()
        ));
    }
    let path = fixtures.join("fullscale/turns.json");
    let text = format!("{{\"seed\":\"1\",\"turns\":[\n{}\n]}}\n", rows.join(",\n"));
    write_bytes(&path, text.as_bytes())?;
    Ok(path)
}
