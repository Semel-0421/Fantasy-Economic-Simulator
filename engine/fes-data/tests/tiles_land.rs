//! Holders, roads, river ways and shore in `map_tiles.csv` (tile territory, spec 7.1).
use fes_data::map::{NODES_FILE, ROUTES_FILE};
use fes_data::tiles::{LandTiles, RoadGrade, MAP_TILES_FILE};
use fes_data::{DataError, DataSource, InMemoryDataSource, MapDef, OverlaySource};

const NODES: &str = "key,level,parent,port,climate,hemisphere\n\
    w,Continent,,,temperate,north\nn,Nation,w\nm,Nation,w\nr,Region,n\ns,Region,m\n\
    c,City,r,1\nd,City,s,1\nv,Village,c\n";
const ROUTES: &str = "from,to,travel_turns,cost_per_unit,terrain\nc,d,4,600,Sea\nd,c,2,300,River\n";
const FIRST: &str = "# cols=7 rows=2 wrap=0";
const HEADER: &str = "q,r,terrain,river,node,holder,road,flow,shore";
/// Two port cities on one road; the village hangs on it at `c`. `3,1` is waste of `n`.
const ROWS: [&str; 14] = [
    "0,0,water,,,,,,",
    "1,0,coast,,c,r,1,,1",
    "2,0,plains,,,r,1,,",
    "3,0,hills,,,r,2,,",
    "4,0,forest,,,s,3,,",
    "5,0,coast,,d,s,1,,1",
    "6,0,water,,,,,,",
    "0,1,water,,,,,,",
    "1,1,plains,,v,r,1,,",
    "2,1,plains,,,r,,,",
    "3,1,pasture,,,n,,,",
    "4,1,plains,1,,s,,0,",
    "5,1,plains,1,,s,,0,",
    "6,1,water,,,,,,",
];

struct Files {
    nodes: String,
    routes: String,
    rows: Vec<String>,
}

impl Files {
    fn good() -> Self {
        Self {
            nodes: NODES.into(),
            routes: ROUTES.into(),
            rows: ROWS.map(String::from).to_vec(),
        }
    }

    /// The good files with some tile rows replaced; a row stands where its `q,r` does.
    fn with(rows: &[&str]) -> Self {
        let mut files = Self::good();
        for row in rows {
            let at = |line: &str| line.splitn(3, ',').take(2).collect::<Vec<_>>().join(",");
            let old = files.rows.iter_mut().find(|r| at(r) == at(row)).unwrap();
            *old = (*row).to_string();
        }
        files
    }

    fn with_nodes(from: &str, to: &str) -> Self {
        assert!(NODES.contains(from));
        Self {
            nodes: NODES.replace(from, to),
            ..Self::good()
        }
    }

    fn source(&self) -> InMemoryDataSource {
        let mut source = InMemoryDataSource::new();
        source.add(NODES_FILE, &self.nodes);
        source.add(ROUTES_FILE, &self.routes);
        let tiles = format!("{FIRST}\n{HEADER}\n{}\n", self.rows.join("\n"));
        source.add(MAP_TILES_FILE, &tiles);
        source
    }

    fn load(&self) -> Result<MapDef, DataError> {
        MapDef::load(&self.source())
    }

    #[track_caller]
    fn refused(&self, parts: &[&str]) {
        match self.load() {
            Err(DataError::Format(message)) => {
                for part in parts {
                    assert!(message.contains(part), "'{message}' lacks '{part}'");
                }
            }
            other => panic!("expected a format error, got {other:?}"),
        }
    }
}

fn land(files: &Files) -> LandTiles {
    files.load().unwrap().tiles.unwrap().land.unwrap()
}

/// The file with only the first `count` columns.
fn cut(count: usize) -> InMemoryDataSource {
    let short = |line: &str| line.split(',').take(count).collect::<Vec<_>>().join(",");
    let rows: Vec<String> = ROWS.iter().map(|r| short(r)).collect();
    let mut source = Files::good().source();
    let text = format!("{FIRST}\n{}\n{}\n", short(HEADER), rows.join("\n"));
    source.add(MAP_TILES_FILE, &text);
    source
}

#[test]
fn a_good_file_loads() {
    let land = land(&Files::good());
    assert_eq!(land.holder[0], None);
    assert_eq!(land.holder[1].as_deref(), Some("r"));
    assert_eq!(land.holder[10].as_deref(), Some("n"));
    let grades = [RoadGrade::Road, RoadGrade::Paved, RoadGrade::Highway];
    assert_eq!(land.road[2..5], grades);
    assert_eq!(land.road[9], RoadGrade::None);
    assert_eq!((land.flow[11], land.flow[10]), (Some(0), None));
    assert_eq!((land.shore[1], land.shore[2]), (true, false));
    assert_eq!(Files::good().load(), Files::good().load());
}

#[test]
fn a_file_without_the_new_columns_loads_as_before() {
    let map = MapDef::load(&cut(5)).unwrap();
    assert_eq!(map.tiles.as_ref().unwrap().land, None);
    let mut full = Files::good().load().unwrap();
    assert_ne!(full.compute_hash(), map.compute_hash());
    full.tiles.as_mut().unwrap().land = None;
    assert_eq!(full.compute_hash(), map.compute_hash());
}

#[test]
fn some_of_the_new_columns_are_refused() {
    for count in 6..9 {
        let message = MapDef::load(&cut(count)).unwrap_err().to_string();
        assert!(message.contains("shore"), "{message}");
    }
}

#[test]
fn each_new_column_is_part_of_the_data_hash() {
    let hash = |rows: &[&str]| Files::with(rows).load().unwrap().compute_hash();
    let mut seen = [
        hash(&[]),
        hash(&["2,1,plains,,,n,,,"]),
        hash(&["2,1,plains,,,r,1,,"]),
        hash(&["1,1,plains,,v,r,1,,1"]),
        // The same river, leaving by another edge into the same sea.
        hash(&["5,1,plains,1,,s,,5,"]),
    ];
    seen.sort_unstable();
    assert!(seen.windows(2).all(|pair| pair[0] != pair[1]));
}

#[test]
fn a_bad_holder_is_refused() {
    let refused = |row: &str, parts: &[&str]| Files::with(&[row]).refused(parts);
    refused("2,1,plains,,,ghost,,,", &["row 10", "ghost"]);
    refused("2,1,plains,,,c,,,", &["row 10", "'c'", "region"]);
    refused("2,1,plains,,,w,,,", &["row 10", "'w'", "region"]);
    refused("2,1,plains,,,,,,", &["row 10", "no holder"]);
    refused("0,1,water,,,r,,,", &["row 8", "water", "holder"]);
}

#[test]
fn a_settlement_stands_on_the_land_of_its_region() {
    for holder in ["s", "n"] {
        let row = format!("1,1,plains,,v,{holder},1,,");
        Files::with(&[&row]).refused(&["'v'", holder, "'r'"]);
    }
}

#[test]
fn a_region_lies_in_a_nation() {
    Files::with_nodes("r,Region,n", "r,Region,w").refused(&["'r'", "nation"]);
}

#[test]
fn a_bad_road_is_refused() {
    Files::with(&["2,1,plains,,,r,4,,"]).refused(&["row 10", "road", "4"]);
    Files::with(&["0,1,water,,,,1,,"]).refused(&["row 8", "road", "water"]);
}

#[test]
fn a_settlement_off_the_road_web_is_refused() {
    Files::with(&["1,1,plains,,v,r,,,"]).refused(&["'v'", "road"]);
    Files::with(&["3,0,hills,,,r,,,"]).refused(&["'d'", "road web", "'w'"]);
}

#[test]
fn a_road_web_stays_on_its_continent() {
    let two = "x,Continent,,,temperate,north\nm,Nation,x";
    let nodes = |rows: &[&str]| Files {
        nodes: NODES.replace("m,Nation,w", two),
        ..Files::with(rows)
    };
    assert!(nodes(&["3,0,hills,,,r,,,"]).load().is_ok());
    // The way from `c` to `v` leads over a tile of the other continent.
    let through = [
        "2,0,plains,,,s,1,,",
        "3,0,hills,,v,r,2,,",
        "1,1,plains,,,r,,,",
    ];
    nodes(&through).refused(&["'v'", "road web", "'w'"]);
}

#[test]
fn an_office_with_a_tile_is_refused() {
    Files::with(&["2,1,plains,,r,r,,,"]).refused(&["'r'", "settlement"]);
}

#[test]
fn a_bad_river_way_is_refused() {
    let refused = |row: &str, parts: &[&str]| Files::with(&[row]).refused(parts);
    refused("4,1,plains,1,,s,,6,", &["row 12", "flow", "6"]);
    refused("4,1,plains,1,,s,,,", &["row 12", "flow"]);
    refused("4,1,plains,,,s,,0,", &["row 12", "flow", "river"]);
    refused("4,1,plains,1,,s,,3,", &["flow", "4,1"]);
    // Off the southern edge.
    refused("4,1,plains,1,,s,,1,", &["flow", "4,1"]);
}

#[test]
fn a_bad_shore_mark_is_refused() {
    Files::with(&["2,1,plains,,,r,,,2"]).refused(&["row 10", "shore", "2"]);
    Files::with(&["0,0,water,,,,,,1"]).refused(&["0,0", "water", "shore"]);
    Files::with(&["3,0,hills,,,r,2,,1"]).refused(&["3,0", "shore", "no water"]);
}

#[test]
fn a_port_off_the_shore_is_refused() {
    Files::with(&["1,0,coast,,c,r,1,,"]).refused(&["'c'", "port", "shore"]);
    Files::with_nodes("n,Nation,w", "n,Nation,w,1").refused(&["'n'", "port", "shore"]);
}

#[test]
fn a_nation_without_a_port_is_refused() {
    Files::with_nodes("d,City,s,1", "d,City,s").refused(&["'m'", "port"]);
}

#[test]
fn a_land_route_beside_stored_roads_is_refused() {
    for terrain in ["", "Road", "Mountain"] {
        let mut files = Files::good();
        files.routes += &format!("v,c,1,100,{terrain}\n");
        files.refused(&[ROUTES_FILE, "v->c", "land"]);
        let mut old = cut(5);
        old.add(ROUTES_FILE, &files.routes);
        assert!(MapDef::load(&old).is_ok());
    }
}

#[test]
fn an_overlay_reads_its_top_files_first() {
    let mut top = InMemoryDataSource::new();
    top.add("a", "new");
    let mut base = InMemoryDataSource::new();
    base.add("a", "old");
    base.add("b", "kept");
    let both = OverlaySource::new(top, base);
    assert_eq!(both.read_text("a").unwrap(), "new");
    assert_eq!(both.read_text("b").unwrap(), "kept");
    assert!(both.exists("a") && both.exists("b") && !both.exists("c"));
    assert!(both.read_text("c").is_err());
}
