use fes_core::testing::free_data_dir;
use fes_core::{Climate, Fx, Hemisphere, RouteTerrain, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::map::{MapNodeDef, RouteDef, MOST_ROUTE_CHARGE, MOST_ROUTE_TURNS};
use fes_data::{FileDataSource, MapDef, SimulationConfig};
use fes_sim::world::{build_nodes, build_routes, RouteTable};
use fes_sim::SimError;
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    free_data_dir()
}

fn shipped() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(data_dir());
    (
        GameDatabase::load(&source).expect("database"),
        MapDef::load(&source).expect("map"),
    )
}

fn map_of(nodes: &[(&str, WorldLevel, &str)]) -> MapDef {
    let mut map = MapDef::default();
    for (key, level, parent) in nodes {
        map.nodes.push(MapNodeDef {
            key: (*key).to_string(),
            name: String::new(),
            level: *level,
            parent_key: (*parent).to_string(),
            core_key: String::new(),
            tags: Vec::new(),
            tariff_permille: -1,
            specialty_surcharge_permille: -1,
            international_bank: false,
            danger_permille: -1,
            port: false,
            population: -1,
            climate: (*level == WorldLevel::Continent).then_some(Climate::Temperate),
            hemisphere: (*level == WorldLevel::Continent).then_some(Hemisphere::North),
        });
    }
    map
}

fn config() -> SimulationConfig {
    shipped().0.config
}

fn error_message(result: Result<impl Sized, SimError>) -> String {
    match result {
        Ok(_) => panic!("expected an error"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn orders_by_level_and_allows_village_under_region() {
    let map = map_of(&[
        ("v_region", WorldLevel::Village, "r"),
        ("v_city", WorldLevel::Village, "c"),
        ("c", WorldLevel::City, "r"),
        ("r", WorldLevel::Region, "n"),
        ("n", WorldLevel::Nation, "k"),
        ("k", WorldLevel::Continent, ""),
    ]);
    let nodes = build_nodes(&map, &config()).expect("nodes");
    assert_eq!(nodes.count(), 6);
    for l in WorldLevel::ALL {
        let start = nodes.level_start(*l);
        for i in start..start + nodes.level_count(*l) {
            assert_eq!(nodes.level[i as usize], *l as u8);
        }
    }
    let region = nodes.try_find("r").expect("r").0;
    let hamlet = nodes.try_find("v_region").expect("v_region").0;
    assert_eq!(nodes.parent[hamlet as usize], region);
    assert_eq!(nodes.child_count[region as usize], 2); // city + hamlet
    let village = nodes.try_find("v_city").expect("v_city").0;
    assert_eq!(nodes.ancestor_at(village, WorldLevel::Region), region);
    assert_eq!(nodes.continent[village as usize], 0);
}

#[test]
fn rejects_invalid_parent() {
    let map = map_of(&[
        ("k", WorldLevel::Continent, ""),
        ("n", WorldLevel::Nation, "k"),
        ("v", WorldLevel::Village, "n"),
    ]);
    assert_eq!(
        error_message(build_nodes(&map, &config())),
        "Node 'v' (Village) cannot be a child of 'n' (Nation)."
    );
}

/// Two places with a route each way over `terrain`.
fn table_of(
    config: &SimulationConfig,
    terrain: RouteTerrain,
    (turns, cost, fee): (i32, i32, i32),
) -> Result<RouteTable, SimError> {
    let mut map = map_of(&[("k", WorldLevel::Continent, "")]);
    map.routes.push(RouteDef {
        from_key: "k".into(),
        to_key: "k".into(),
        travel_turns: turns,
        cost_per_unit: cost,
        base_fee: fee,
        terrain,
        paved: false,
    });
    let nodes = build_nodes(&map, config).expect("nodes");
    build_routes(&map, &nodes, config).map(|(table, _)| table)
}

#[test]
fn a_charge_survives_a_small_multiplier() {
    let mut config = config();
    for (permille, cost, charged) in [
        (1, 0, 0),
        (1, 100, 100),
        (1, 49_600, 100),
        (1, 200_000, 201),
        (0, 700, 100),
    ] {
        config
            .terrain_cost_multiplier
            .fill(Fx::from_permille(permille));
        let table = table_of(&config, RouteTerrain::Sea, (1, cost, cost)).unwrap();
        let got = (table.cost_per_unit[0], table.base_fee[0]);
        assert_eq!(got, (charged, charged), "{cost} by {permille}");
    }
}

#[test]
fn route_values_past_the_bounds_are_refused_not_cut() {
    let mut config = config();
    let most = (MOST_ROUTE_TURNS, MOST_ROUTE_CHARGE, MOST_ROUTE_CHARGE);
    let road = RouteTerrain::Road;
    let table = table_of(&config, road, most).unwrap();
    let kept = (
        table.travel_turns[0],
        table.cost_per_unit[0],
        table.base_fee[0],
    );
    assert_eq!(kept, most);
    for (row, name) in [
        ((most.0 + 1, 1, 0), "travel_turns"),
        ((i32::MAX, 1, 0), "travel_turns"),
        ((1, most.1 + 1, 0), "cost_per_unit"),
        ((1, 1, -1), "base_fee"),
        ((1, 1, most.2 + 1), "base_fee"),
    ] {
        let message = error_message(table_of(&config, road, row));
        assert!(message.contains(name), "{message}");
    }
    // Inside the bounds in the file, outside them once the terrain counts.
    config.terrain_cost_multiplier[road as usize] = Fx::from_int(2);
    config.terrain_extra_turns[road as usize] = 1;
    for (row, name) in [
        ((most.0, 1, 0), "travel_turns"),
        ((1, most.1 / 2 + 1, 0), "cost_per_unit"),
        ((1, 1, most.2 / 2 + 1), "base_fee"),
    ] {
        let message = error_message(table_of(&config, road, row));
        assert!(
            message.contains(name) && message.contains("Road"),
            "{message}"
        );
    }
    let half = (most.0 - 1, most.1 / 2, most.2 / 2);
    assert!(table_of(&config, road, half).is_ok());
}

#[test]
fn rejects_bad_route_without_allocating() {
    let mut map = map_of(&[("k", WorldLevel::Continent, "")]);
    let config = config();
    let route = |to: &str, turns: i32, cost: i32| RouteDef {
        from_key: "k".into(),
        to_key: to.into(),
        travel_turns: turns,
        cost_per_unit: cost,
        base_fee: 0,
        terrain: RouteTerrain::Road,
        paved: false,
    };
    let nodes = build_nodes(&map, &config).expect("nodes");
    map.routes.push(route("missing", 1, 0));
    assert_eq!(
        error_message(build_routes(&map, &nodes, &config)),
        "Route to unknown node 'missing'."
    );
    map.routes[0] = route("k", 0, 0);
    assert_eq!(
        error_message(build_routes(&map, &nodes, &config)),
        "Route k->k: travel_turns must be >= 1."
    );
    map.routes[0] = route("k", 1, -1);
    assert_eq!(
        error_message(build_routes(&map, &nodes, &config)),
        "Route k->k: cost_per_unit must be >= 0."
    );
}
