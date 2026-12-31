//! A small map whose tiles have holders, roads, flows and shores, for the tests of tile movement.
//! One road crosses it from west to east through two regions, crown waste and a second nation.
use super::{build, sample_config, Sample};
use fes_data::tiles::MAP_TILES_FILE;
use fes_data::{DataError, DataSource, TileMap};
use fes_sim::world::NodeTable;
use fes_sim::Simulation;

pub const WEST: &str = "x_n1_r1_c1";
pub const VILLAGE: &str = "x_n1_r1_c1_v1";
pub const MIDDLE: &str = "x_n1_r2_c1";
pub const EAST: &str = "x_n2_r1_c1";

const NODES: &str = "\
key,name,level,parent,tags,tariff_permille,specialty_surcharge_permille,international_bank,danger_permille,port,core,climate,hemisphere
x,Xanth,Continent,,,,,,,,x_n1_r1_c1,temperate,north
x_n1,West Kingdom,Nation,x,,,,,,,x_n1_r1_c1
x_n1_r1,West Region,Region,x_n1,,30,,,,,x_n1_r1_c1
x_n1_r1_c1,West City,City,x_n1_r1,,,100,1,,1,
x_n1_r1_c1_v1,West Village,Village,x_n1_r1_c1,plains|hills|sp_saffra,,100,,,,
x_n1_r2,Middle Region,Region,x_n1,,50,,,,,x_n1_r2_c1
x_n1_r2_c1,Middle City,City,x_n1_r2,,,100,,,,
x_n1_r2_c1_v1,Middle Village,Village,x_n1_r2_c1,plains|pasture,,,,,,
x_n2,East Kingdom,Nation,x,,,,,,,x_n2_r1_c1
x_n2_r1,East Region,Region,x_n2,,80,,,,,x_n2_r1_c1
x_n2_r1_c1,East City,City,x_n2_r1,,,100,,,1,
x_n2_r1_c1_v1,East Village,Village,x_n2_r1_c1,plains|mountain|sp_argen,,,,,,
";

const ROUTES: &str = "\
from,to,travel_turns,cost_per_unit,base_fee,terrain,paved
x_n1_r1_c1,x_n2_r1_c1,2,1,2,Sea,
x_n2_r1_c1,x_n1_r1_c1,2,1,2,Sea,
";

/// `~` water, `.` plains, `^` mountain, `=` plains with a river that leaves for the next column.
const TERRAIN: [&str; 4] = [
    "~............~",
    "~............~",
    "~.........===~",
    "~..^^^^......~",
];
/// `1` and `2` the regions of the first nation, `w` its waste, `3` the region of the second.
const HOLDER: [&str; 4] = ["~1111ww222333~"; 4];
const ROAD: [&str; 4] = [
    "..............",
    ".111111211111.",
    "..............",
    "..............",
];
const PLACES: [(&str, usize); 6] = [
    (WEST, 1),
    (VILLAGE, 3),
    (MIDDLE, 8),
    ("x_n1_r2_c1_v1", 9),
    (EAST, 12),
    ("x_n2_r1_c1_v1", 10),
];
/// The row of the road and of all settlements.
const ROAD_ROW: i32 = 1;

pub struct LandMap {
    sample: Sample,
    columns: bool,
    aside: bool,
    fertile: bool,
}

impl LandMap {
    pub fn new(config: &[&str]) -> Self {
        Self {
            sample: sample_config(config),
            columns: true,
            aside: false,
            fertile: false,
        }
    }

    /// The same tiles in a file without the columns of the territory.
    pub fn without_columns(self) -> Self {
        let columns = false;
        Self { columns, ..self }
    }

    /// The village and the middle city lie beside the road, each on a road tile of its own.
    pub fn aside(self) -> Self {
        Self {
            aside: true,
            ..self
        }
    }

    /// Middle City has fields, as no town of the data does.
    pub fn fertile(self) -> Self {
        let fertile = true;
        Self { fertile, ..self }
    }

    fn nodes(&self) -> String {
        let town = "Middle City,City,x_n1_r2,";
        let tags = if self.fertile { "plains" } else { "" };
        NODES.replace(town, &format!("{town}{tags}"))
    }

    pub fn build(&self) -> Simulation {
        build(self, 42)
    }

    fn row_of(&self, place: &str) -> i32 {
        ROAD_ROW - i32::from(self.aside && [VILLAGE, MIDDLE].contains(&place))
    }

    fn grid(&self) -> String {
        let (cols, rows) = (TERRAIN[0].len(), TERRAIN.len());
        let more = if self.columns {
            ",holder,road,flow,shore"
        } else {
            ""
        };
        let mut text = format!("# cols={cols} rows={rows} wrap=0\nq,r,terrain,river,node{more}\n");
        for (r, column) in (0..rows).flat_map(|r| (0..cols).map(move |column| (r, column))) {
            let at = |layer: &[&str; 4]| layer[r].as_bytes()[column];
            let (ground, river) = match at(&TERRAIN) {
                b'~' => ("water", ""),
                b'^' => ("mountain", ""),
                b'=' => ("plains", "1"),
                _ => ("plains", ""),
            };
            let place = PLACES
                .iter()
                .find(|p| (self.row_of(p.0), column) == (r as i32, p.1));
            let node = place.map_or("", |p| p.0);
            text += &format!(
                "{},{r},{ground},{river},{node}",
                column as i32 - r as i32 / 2
            );
            if self.columns {
                let holder = match at(&HOLDER) {
                    b'1' => "x_n1_r1",
                    b'2' => "x_n1_r2",
                    b'3' => "x_n2_r1",
                    b'w' => "x_n1",
                    _ => "",
                };
                let road = match at(&ROAD) {
                    b'.' if place.is_none() => "",
                    b'2' => "2",
                    _ => "1",
                };
                let flow = river.replace('0', "").replace('1', "0");
                let shore = ground != "water" && (column == 1 || column == cols - 2);
                text += &format!(",{holder},{road},{flow},{}", if shore { "1" } else { "" });
            }
            text += "\n";
        }
        text
    }
}

impl DataSource for LandMap {
    fn exists(&self, name: &str) -> bool {
        self.sample.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        match name {
            "map_nodes.csv" => Ok(self.nodes()),
            "map_routes.csv" => Ok(ROUTES.to_string()),
            MAP_TILES_FILE => Ok(self.grid()),
            _ => self.sample.read_text(name),
        }
    }
}

pub fn tiles(sim: &Simulation) -> &TileMap {
    sim.context().services.map.tiles.as_ref().expect("tiles")
}

pub fn node(sim: &Simulation, key: &str) -> i32 {
    let nodes = sim.context().services.get::<NodeTable>();
    nodes.try_find(key).expect("a node of the map").0
}
