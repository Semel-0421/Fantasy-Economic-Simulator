//! World layout from `map_nodes.csv` and `map_routes.csv`, matching C# `MapDef` and `CsvMapSource`.
use crate::tiles::{TileMap, MAP_TILES_FILE};
use crate::{CsvEnum, CsvTable, DataError, DataSource};
use fes_core::det::det_hash::{combine, of};
use fes_core::{Climate, Hemisphere, RouteTerrain, WorldLevel};

pub const NODES_FILE: &str = "map_nodes.csv";
pub const ROUTES_FILE: &str = "map_routes.csv";

/// The most weeks a route takes, its terrain counted: a turn and a route's weeks stay far inside i32.
pub const MOST_ROUTE_TURNS: i32 = 1_000;
/// The most a route charges, per unit or per trip, its terrain counted. A raw `Fx` charge is then
/// below 2^36, so its raw product with a vehicle's factor stays inside i64 up to a factor of 2^11.
pub const MOST_ROUTE_CHARGE: i32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapNodeDef {
    pub key: String,
    pub name: String,
    pub level: WorldLevel,
    /// Parent node key; empty for continents.
    pub parent_key: String,
    /// The node at the heart of this class: where its seat stands. Empty: the first town in it.
    pub core_key: String,
    /// Terrain tags; specialties follow from them.
    pub tags: Vec<String>,
    /// Toll on entering the node, in permille of the cargo's value; -1 = config default.
    pub tariff_permille: i32,
    /// Extra toll on goods in the node's specialty categories; -1 = config default.
    pub specialty_surcharge_permille: i32,
    pub international_bank: bool,
    /// Road danger of a region, in permille of the normal level; -1 = config default.
    pub danger_permille: i32,
    pub port: bool,
    /// Starting population; -1 = the config default for the node's level.
    pub population: i32,
    /// `None` takes the parent's; a continent needs its own and no row below a region has one.
    pub climate: Option<Climate>,
    pub hemisphere: Option<Hemisphere>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteDef {
    pub from_key: String,
    pub to_key: String,
    pub travel_turns: i32,
    pub cost_per_unit: i32,
    /// Paid once per trip, whatever the cargo.
    pub base_fee: i32,
    pub terrain: RouteTerrain,
    pub paved: bool,
}

impl RouteDef {
    /// What makes the route's own values unusable.
    pub fn fault(&self) -> Option<String> {
        let [turns, cost, fee] =
            [self.travel_turns, self.cost_per_unit, self.base_fee].map(i64::from);
        let fault = route_fault(turns, cost, fee)?;
        Some(format!("Route {}->{}: {fault}", self.from_key, self.to_key))
    }
}

/// What makes the values of a route unusable, before or after its terrain counts.
pub fn route_fault(turns: i64, cost: i64, fee: i64) -> Option<String> {
    let bounds = [
        ("travel_turns", turns, 1, MOST_ROUTE_TURNS),
        ("cost_per_unit", cost, 0, MOST_ROUTE_CHARGE),
        ("base_fee", fee, 0, MOST_ROUTE_CHARGE),
    ];
    bounds.into_iter().find_map(|(name, value, least, most)| {
        if value < least {
            Some(format!("{name} must be >= {least}."))
        } else if value > i64::from(most) {
            Some(format!("{name} must be <= {most}, not {value}."))
        } else {
            None
        }
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapDef {
    pub nodes: Vec<MapNodeDef>,
    pub routes: Vec<RouteDef>,
    pub tiles: Option<TileMap>,
}

impl MapDef {
    /// Loads the nodes file (required) and the routes and tiles files (optional).
    pub fn load(source: &dyn DataSource) -> Result<MapDef, DataError> {
        let mut map = MapDef::default();
        let nodes = CsvTable::parse(NODES_FILE, &source.read_text(NODES_FILE)?)?;
        for r in 0..nodes.row_count() {
            let node = read_node(&nodes, r)?;
            check_climate(&node)?;
            map.nodes.push(node);
        }
        if source.exists(ROUTES_FILE) {
            let routes = CsvTable::parse(ROUTES_FILE, &source.read_text(ROUTES_FILE)?)?;
            for r in 0..routes.row_count() {
                map.routes.push(read_route(&routes, r)?);
            }
        }
        if source.exists(MAP_TILES_FILE) {
            let text = source.read_text(MAP_TILES_FILE)?;
            map.tiles = Some(TileMap::parse(&text, &map.nodes)?);
            map.refuse_land_routes()?;
        }
        Ok(map)
    }

    /// Where the tiles hold the roads, a land route would be a second truth.
    fn refuse_land_routes(&self) -> Result<(), DataError> {
        let stored = self.tiles.as_ref().is_some_and(|t| t.land.is_some());
        match self.routes.iter().find(|r| !r.terrain.is_water()) {
            Some(r) if stored => Err(DataError::Format(format!(
                "{ROUTES_FILE}: {}->{} is a land route, but {MAP_TILES_FILE} holds the roads.",
                r.from_key, r.to_key
            ))),
            _ => Ok(()),
        }
    }

    /// Structural hash (keys, levels, parents, routes, tiles) so saves can detect a changed map.
    pub fn compute_hash(&self) -> u64 {
        let mut h = u64::from(of("map"));
        for n in &self.nodes {
            h = hash_node(h, n);
        }
        for r in &self.routes {
            h = hash_route(h, r);
        }
        if let Some(tiles) = &self.tiles {
            h = tiles.hash_into(h);
        }
        h
    }
}

fn u32_bits(value: i32) -> u64 {
    u64::from(value as u32)
}

fn hash_node(mut h: u64, n: &MapNodeDef) -> u64 {
    h = combine(
        h,
        combine(
            u64::from(of(&n.key)),
            combine(u64::from(n.level as u8), u64::from(of(&n.parent_key))),
        ),
    );
    for tag in &n.tags {
        h = combine(h, u64::from(of(tag)));
    }
    if !n.core_key.is_empty() {
        h = combine(h, u64::from(of(&n.core_key)));
    }
    h = combine(
        h,
        combine(
            u32_bits(n.tariff_permille),
            u32_bits(n.specialty_surcharge_permille),
        ),
    );
    if n.international_bank {
        h = combine(h, u64::from(of("international_bank")));
    }
    h = combine(h, u32_bits(n.danger_permille));
    if n.port {
        h = combine(h, u64::from(of("port")));
    }
    if n.population >= 0 {
        h = combine(h, combine(u64::from(of("population")), n.population as u64));
    }
    if let Some(climate) = n.climate {
        h = combine(h, combine(u64::from(of("climate")), climate as u64));
    }
    if let Some(hemisphere) = n.hemisphere {
        h = combine(h, combine(u64::from(of("hemisphere")), hemisphere as u64));
    }
    h
}

fn hash_route(h: u64, r: &RouteDef) -> u64 {
    let tail = combine(u64::from(r.terrain as u8), u64::from(r.paved));
    let tail = combine(u32_bits(r.base_fee), tail);
    let tail = combine(u32_bits(r.cost_per_unit), tail);
    let tail = combine(u32_bits(r.travel_turns), tail);
    let tail = combine(u64::from(of(&r.to_key)), tail);
    combine(h, combine(u64::from(of(&r.from_key)), tail))
}

fn read_node(t: &CsvTable, r: usize) -> Result<MapNodeDef, DataError> {
    let key = t.get_string(r, "key")?;
    let name = t.get_string_or(r, "name", &t.get_string(r, "key")?)?;
    Ok(MapNodeDef {
        key,
        name,
        level: t.get_enum(r, "level")?,
        parent_key: t.get_string(r, "parent")?,
        core_key: t.get_string_or(r, "core", "")?,
        tags: parse_tags(&t.get_string_or(r, "tags", "")?),
        tariff_permille: t.get_int_or(r, "tariff_permille", -1)?,
        specialty_surcharge_permille: t.get_int_or(r, "specialty_surcharge_permille", -1)?,
        international_bank: t.get_int_or(r, "international_bank", 0)? != 0,
        danger_permille: t.get_int_or(r, "danger_permille", -1)?,
        port: t.get_int_or(r, "port", 0)? != 0,
        population: t.get_int_or(r, "population", -1)?,
        climate: own_enum(t, r, "climate")?,
        hemisphere: own_enum(t, r, "hemisphere")?,
    })
}

/// A blank cell or a missing column is `None`.
fn own_enum<T: CsvEnum>(t: &CsvTable, r: usize, column: &str) -> Result<Option<T>, DataError> {
    if t.get_string_or(r, column, "")?.is_empty() {
        return Ok(None);
    }
    t.get_enum(r, column).map(Some)
}

/// Every node of a region shares one harvest calendar, so no row below it sets its own.
fn check_climate(n: &MapNodeDef) -> Result<(), DataError> {
    let what = if n.level == WorldLevel::Continent {
        if n.climate.is_some() && n.hemisphere.is_some() {
            return Ok(());
        }
        "a continent needs a climate and a hemisphere"
    } else {
        if n.level <= WorldLevel::Region || n.climate.is_none() && n.hemisphere.is_none() {
            return Ok(());
        }
        "only a continent, nation or region sets a climate or a hemisphere"
    };
    Err(DataError::Format(format!(
        "{NODES_FILE}: node '{}': {what}.",
        n.key
    )))
}

fn read_route(t: &CsvTable, r: usize) -> Result<RouteDef, DataError> {
    let route = RouteDef {
        from_key: t.get_string(r, "from")?,
        to_key: t.get_string(r, "to")?,
        travel_turns: t.get_int(r, "travel_turns")?,
        cost_per_unit: t.get_int(r, "cost_per_unit")?,
        base_fee: t.get_int_or(r, "base_fee", 0)?,
        terrain: read_terrain(t, r)?,
        paved: t.get_int_or(r, "paved", 0)? != 0,
    };
    match route.fault() {
        Some(fault) => Err(DataError::Format(format!(
            "{} row {}: {fault}",
            t.name(),
            r + 1
        ))),
        None => Ok(route),
    }
}

/// Road when empty. Trails are made from the tiles, so the data may not name one.
fn read_terrain(t: &CsvTable, r: usize) -> Result<RouteTerrain, DataError> {
    if t.get_string_or(r, "terrain", "")?.is_empty() {
        return Ok(RouteTerrain::Road);
    }
    match t.get_enum(r, "terrain")? {
        RouteTerrain::Trail => Err(DataError::Format(format!(
            "{} row {}: 'terrain' may not be Trail; trails come from the tile file.",
            t.name(),
            r + 1
        ))),
        terrain => Ok(terrain),
    }
}

/// Tags are separated by '|'; blanks are ignored.
fn parse_tags(text: &str) -> Vec<String> {
    text.split('|')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}
