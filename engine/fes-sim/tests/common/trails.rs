//! A small map with one trail, for the `trails_*` tests: two nations in a row,
//! west city - west village ~ east village - east city, where `~` is open land.
use super::{build, sample_config, Sample};
use fes_data::tiles::MAP_TILES_FILE;
use fes_data::{DataError, DataSource};
use fes_sim::world::{NodeTable, RouteTable};
use fes_sim::Simulation;

pub const WEST_CITY: &str = "x_n1_r1_c1";
pub const WEST: &str = "x_n1_r1_c1_v1";
pub const EAST: &str = "x_n2_r1_c1_v1";
pub const EAST_CITY: &str = "x_n2_r1_c1";

const NODES: &str = "\
key,name,level,parent,tags,tariff_permille,specialty_surcharge_permille,international_bank,danger_permille,port,core,climate,hemisphere
x,Xanth,Continent,,,,,,,,x_n1_r1_c1,temperate,north
x_n1,West Kingdom,Nation,x,,,,,,,x_n1_r1_c1
x_n1_r1,West Region,Region,x_n1,,,,,,,x_n1_r1_c1
x_n1_r1_c1,West City,City,x_n1_r1,,50,100,1,,,
x_n1_r1_c1_v1,West Village,Village,x_n1_r1_c1,plains|hills|sp_saffra,,,,,,
x_n2,East Kingdom,Nation,x,,,,,,,x_n2_r1_c1
x_n2_r1,East Region,Region,x_n2,,,,,,,x_n2_r1_c1
x_n2_r1_c1,East City,City,x_n2_r1,,50,100,,,,
x_n2_r1_c1_v1,East Village,Village,x_n2_r1_c1,plains|mountain|sp_argen,,,,,,
";

/// The small map over the shipped goods and config.
pub struct TrailMap {
    sample: Sample,
    /// Steps between the two villages.
    steps: i32,
    /// The row tail (`turns,cost,fee,terrain,paved`) of a data route between the villages.
    road: Option<String>,
    tiles: bool,
}

impl TrailMap {
    pub fn new(config: &[&str]) -> Self {
        Self {
            sample: sample_config(config),
            steps: 3,
            road: None,
            tiles: true,
        }
    }

    pub fn steps(self, steps: i32) -> Self {
        Self { steps, ..self }
    }

    /// The villages joined by a data route, which leaves no room for the trail.
    pub fn road(self, row: &str) -> Self {
        let road = Some(row.to_string());
        Self { road, ..self }
    }

    pub fn without_tiles(self) -> Self {
        let tiles = false;
        Self { tiles, ..self }
    }

    pub fn build(self) -> Simulation {
        build(&self, 42)
    }

    fn routes(&self) -> String {
        let mut rows = vec![
            (WEST, WEST_CITY, "1,1,2,,"),
            (WEST_CITY, EAST_CITY, "2,1,2,,"),
            (EAST_CITY, EAST, "1,1,2,,"),
        ];
        rows.extend(self.road.as_deref().map(|row| (WEST, EAST, row)));
        let mut text = "from,to,travel_turns,cost_per_unit,base_fee,terrain,paved\n".to_string();
        for (a, b, row) in rows {
            text += &format!("{a},{b},{row}\n{b},{a},{row}\n");
        }
        text
    }

    /// Three rows of plains, the places in the middle one, and water at both ends of each.
    fn grid(&self) -> String {
        let cols = self.steps + 7;
        let places = [
            (1, WEST_CITY),
            (3, WEST),
            (3 + self.steps, EAST),
            (5 + self.steps, EAST_CITY),
        ];
        let mut text = format!("# cols={cols} rows=3 wrap=1 seed=test\nq,r,terrain,river,node\n");
        for (r, column) in (0..3).flat_map(|r| (0..cols).map(move |column| (r, column))) {
            let shore = column == 0 || column == cols - 1;
            let terrain = if shore { "water" } else { "plains" };
            let place = places.iter().find(|p| r == 1 && p.0 == column);
            let node = place.map_or("", |p| p.1);
            text += &format!("{},{r},{terrain},,{node}\n", column - r / 2);
        }
        text
    }
}

impl DataSource for TrailMap {
    fn exists(&self, name: &str) -> bool {
        self.sample.exists(name) && (self.tiles || name != MAP_TILES_FILE)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        match name {
            "map_nodes.csv" => Ok(NODES.to_string()),
            "map_routes.csv" => Ok(self.routes()),
            MAP_TILES_FILE => Ok(self.grid()),
            _ => self.sample.read_text(name),
        }
    }
}

/// The shipped free map without its tile file.
pub struct NoTiles(pub Sample);

impl DataSource for NoTiles {
    fn exists(&self, name: &str) -> bool {
        name != MAP_TILES_FILE && self.0.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        self.0.read_text(name)
    }
}

pub fn routes(sim: &Simulation) -> &RouteTable {
    sim.context().services.get::<RouteTable>()
}

pub fn node(sim: &Simulation, key: &str) -> i32 {
    let nodes = sim.context().services.get::<NodeTable>();
    nodes.try_find(key).expect("a node of the map").0
}

/// The route from one place to another.
pub fn route(sim: &Simulation, from: &str, to: &str) -> usize {
    let (from, to) = (node(sim, from), node(sim, to));
    let route = fes_sim::commands::travel::find_route(routes(sim), from, to);
    usize::try_from(route).expect("a route")
}
