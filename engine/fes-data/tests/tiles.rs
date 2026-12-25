//! The tile map of a data set: `map_tiles.csv` (hex trails, spec 5.1).
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::WorldLevel;
use fes_data::map::{NODES_FILE, ROUTES_FILE};
use fes_data::tiles::{TileTerrain, MAP_TILES_FILE};
use fes_data::{DataError, FileDataSource, InMemoryDataSource, MapDef, TileMap};

const NODES: &str =
    "key,level,parent,climate,hemisphere\nw,Continent,,temperate,north\nc,City,w\nv,Village,c\n";
const FIRST: &str = "# cols=3 rows=2 wrap=1 seed=t";
const ROWS: [&str; 6] = [
    "0,0,plains,,c",
    "1,0,forest,1,",
    "2,0,water,,",
    "0,1,hills,,v",
    "1,1,mountain,,",
    "2,1,coast,,",
];

fn file(first: &str, rows: &[&str]) -> String {
    format!("{first}\nq,r,terrain,river,node\n{}\n", rows.join("\n"))
}

fn load(tiles: Option<&str>) -> Result<MapDef, DataError> {
    let mut source = InMemoryDataSource::new();
    source.add(NODES_FILE, NODES);
    source.add(ROUTES_FILE, "from,to,travel_turns,cost_per_unit\nc,v,1,1\n");
    if let Some(text) = tiles {
        source.add(MAP_TILES_FILE, text);
    }
    MapDef::load(&source)
}

/// The good rows with one replaced.
fn with_row(at: usize, row: &str) -> String {
    let mut rows = ROWS;
    rows[at] = row;
    file(FIRST, &rows)
}

#[track_caller]
fn assert_refused(text: &str, parts: &[&str]) {
    match load(Some(text)) {
        Err(DataError::Format(message)) => {
            for part in parts.iter().chain(&[MAP_TILES_FILE]) {
                assert!(message.contains(part), "'{message}' lacks '{part}'");
            }
        }
        other => panic!("expected a format error, got {other:?}"),
    }
}

#[test]
fn a_good_file_loads() {
    let tiles = load(Some(&file(FIRST, &ROWS))).unwrap().tiles.unwrap();
    assert_eq!((tiles.cols, tiles.rows, tiles.wrap), (3, 2, true));
    use TileTerrain::*;
    assert_eq!(
        tiles.terrain,
        [Plains, Forest, Water, Hills, Mountain, Coast]
    );
    assert_eq!(tiles.river, [false, true, false, false, false, false]);
    let keys: Vec<_> = tiles.node_key.iter().map(Option::as_deref).collect();
    assert_eq!(keys, [Some("c"), None, None, Some("v"), None, None]);
}

#[test]
fn rows_may_stand_in_any_order() {
    let mut rows = ROWS;
    rows.reverse();
    assert_eq!(
        load(Some(&file(FIRST, &rows))).unwrap(),
        load(Some(&file(FIRST, &ROWS))).unwrap()
    );
}

#[test]
fn no_file_means_no_tiles() {
    assert_eq!(load(None).unwrap().tiles, None);
}

#[test]
fn an_unknown_terrain_is_refused() {
    assert_refused(&with_row(1, "1,0,swamp,,"), &["row 2", "swamp"]);
}

#[test]
fn an_unknown_node_is_refused() {
    assert_refused(&with_row(1, "1,0,plains,,ghost"), &["row 2", "ghost"]);
}

#[test]
fn a_node_on_two_tiles_is_refused() {
    assert_refused(&with_row(1, "1,0,plains,,c"), &["row 2", "'c'"]);
}

#[test]
fn a_place_without_a_tile_is_refused() {
    assert_refused(&with_row(3, "0,1,hills,,"), &["'v'"]);
}

#[test]
fn a_node_on_water_is_refused() {
    assert_refused(&with_row(3, "0,1,water,,v"), &["row 4", "'v'", "water"]);
}

#[test]
fn a_tile_outside_the_grid_is_refused() {
    for row in [
        "3,0,plains,,",
        "-1,0,plains,,",
        "0,2,plains,,",
        "0,-1,plains,,",
    ] {
        assert_refused(&with_row(1, row), &["row 2", "outside"]);
    }
}

#[test]
fn a_repeated_coordinate_is_refused() {
    assert_refused(&with_row(1, "0,0,plains,,"), &["row 2", "twice"]);
}

#[test]
fn a_bad_river_mark_is_refused() {
    assert_refused(&with_row(1, "1,0,plains,2,"), &["row 2", "river"]);
}

#[test]
fn a_missing_or_bad_first_line_is_refused() {
    let good = file(FIRST, &ROWS);
    let headless = good.split_once('\n').unwrap().1;
    assert_refused(headless, &["first line"]);
    for first in [
        "# cols=3 rows=2",
        "# cols=x rows=2 wrap=1",
        "# cols=3 rows=0 wrap=1",
        "# cols=-3 rows=-2 wrap=1",
        "# cols=3 rows=2 wrap=2",
        "# cols=2147483647 rows=2147483647 wrap=1",
    ] {
        assert_refused(&file(first, &ROWS), &[]);
    }
}

#[test]
fn a_wrap_needs_three_columns() {
    for cols in 1..=3 {
        let rows: Vec<String> = (0..cols * 2)
            .map(|k| {
                let node = ["c", "v"].get(k as usize).unwrap_or(&"");
                format!("{},{},plains,,{node}", k % cols, k / cols)
            })
            .collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let text = |wrap: i32| file(&format!("# cols={cols} rows=2 wrap={wrap}"), &rows);
        assert!(load(Some(&text(0))).is_ok(), "{cols} columns");
        if cols < 3 {
            assert_refused(&text(1), &["wrap", "3 columns"]);
        } else {
            let tiles = load(Some(&text(1))).unwrap().tiles.unwrap();
            let mut near: Vec<usize> = tiles.neighbours(0).collect();
            near.sort_unstable();
            assert_eq!(near, [1, 2, 3, 5]);
        }
    }
}

#[test]
fn a_leading_bom_changes_nothing() {
    let good = file(FIRST, &ROWS);
    let marked = load(Some(&format!("\u{feff}{good}"))).expect("a file with a BOM");
    assert_eq!(marked, load(Some(&good)).unwrap());
}

#[test]
fn a_second_bom_is_refused() {
    let text = format!("\u{feff}\u{feff}{}", file(FIRST, &ROWS));
    assert_refused(&text, &["first line"]);
}

#[test]
fn an_unknown_header_key_is_refused() {
    for extra in ["warp=1", "Cols=3", "=3"] {
        assert_refused(&file(&format!("{FIRST} {extra}"), &ROWS), &[extra]);
    }
    assert!(load(Some(&file("# cols=3 rows=2 wrap=1", &ROWS))).is_ok());
}

#[test]
fn a_signed_header_number_is_refused() {
    for first in [
        "# cols=+3 rows=2 wrap=1",
        "# cols=3 rows=+2 wrap=1",
        "# cols=3 rows=2 wrap=+1",
        "# cols=3 rows=2 wrap=-0",
    ] {
        assert_refused(&file(first, &ROWS), &["first line"]);
    }
}

#[test]
fn a_repeated_header_key_is_refused() {
    for again in ["cols=3", "cols=4", "rows=2", "wrap=0"] {
        let key = again.split_once('=').unwrap().0;
        assert_refused(&file(&format!("{FIRST} {again}"), &ROWS), &[key, "twice"]);
    }
}

#[test]
fn missing_tiles_are_refused() {
    assert_refused(&file(FIRST, &ROWS[..5]), &["5", "6"]);
}

#[test]
fn the_tile_file_is_part_of_the_data_hash() {
    let hash = |text: Option<&str>| load(text).unwrap().compute_hash();
    let good = hash(Some(&file(FIRST, &ROWS)));
    assert_ne!(good, hash(Some(&with_row(4, "1,1,hills,,"))));
    assert_ne!(good, hash(Some(&with_row(4, "1,1,mountain,1,"))));
    let bare = MapDef {
        tiles: None,
        ..load(Some(&file(FIRST, &ROWS))).unwrap()
    };
    assert_ne!(good, bare.compute_hash());
    assert_eq!(bare.compute_hash(), hash(None));
}

#[test]
fn neighbours_wrap_east_west() {
    // Column 0 of row 1 is q = 0; column 3 of row 2 is q = 2.
    let mut rows = Vec::new();
    for r in 0..3 {
        for col in 0..4 {
            let node = match (col, r) {
                (0, 0) => "c",
                (1, 0) => "v",
                _ => "",
            };
            rows.push(format!("{},{r},plains,,{node}", col - r / 2));
        }
    }
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let near = |wrap: i32, q: i32, r: i32| {
        let text = file(&format!("# cols=4 rows=3 wrap={wrap}"), &rows);
        let tiles = load(Some(&text)).unwrap().tiles.unwrap();
        let mut found: Vec<usize> = tiles.neighbours(tiles.index(q, r).unwrap()).collect();
        found.sort_unstable();
        found
    };
    assert_eq!(near(1, 0, 0), [1, 3, 4, 7]);
    assert_eq!(near(0, 0, 0), [1, 4]);
    assert_eq!(near(1, 0, 1), [0, 1, 5, 7, 8, 9]);
    assert_eq!(near(1, 2, 2), [6, 7, 8, 10]);
}

#[test]
fn a_tile_and_its_axial_place_agree() {
    let tiles = load(Some(&file(FIRST, &ROWS))).unwrap().tiles.unwrap();
    for tile in 0..tiles.terrain.len() {
        let (q, r) = tiles.axial(tile);
        assert_eq!(tiles.index(q, r), Some(tile));
        assert_eq!(tiles.index(q + tiles.cols, r), Some(tile));
    }
    assert_eq!(tiles.index(0, 2), None);
}

#[test]
fn shipped_tile_files_load() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let map = MapDef::load(&FileDataSource::new(dir)).unwrap();
        let tiles = map.tiles.expect("a tile file");
        let placed = tiles.node_key.iter().flatten().count();
        let settled = |level| level == WorldLevel::City || level == WorldLevel::Village;
        let settlements = map.nodes.iter().filter(|n| settled(n.level)).count();
        assert_eq!(placed, settlements);
    }
}

#[test]
fn a_distance_is_the_fewest_steps() {
    for (cols, rows, wrap) in [(7, 6, 0), (7, 6, 1), (4, 9, 1), (3, 5, 1)] {
        let lines: Vec<String> = (0..cols * rows)
            .map(|k| {
                let (r, col) = (k / cols, k % cols);
                let node = ["c", "v"].get(k as usize).unwrap_or(&"");
                format!("{},{r},plains,,{node}", col - r / 2)
            })
            .collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let text = file(&format!("# cols={cols} rows={rows} wrap={wrap}"), &lines);
        let tiles = load(Some(&text)).unwrap().tiles.unwrap();
        for from in 0..lines.len() {
            let found: Vec<i32> = (0..lines.len()).map(|t| tiles.distance(from, t)).collect();
            assert_eq!(found, steps(&tiles, from), "{cols}x{rows} from {from}");
        }
    }
}

/// The steps to every tile, walked ring by ring.
fn steps(tiles: &TileMap, from: usize) -> Vec<i32> {
    let mut steps = vec![-1; tiles.terrain.len()];
    steps[from] = 0;
    let mut ring = vec![from];
    while !ring.is_empty() {
        let mut next = Vec::new();
        for &tile in &ring {
            let near: Vec<usize> = tiles.neighbours(tile).filter(|&t| steps[t] < 0).collect();
            near.iter().for_each(|&t| steps[t] = steps[tile] + 1);
            next.extend(near);
        }
        ring = next;
    }
    steps
}

#[test]
fn a_direction_names_one_neighbour() {
    let tiles = load(Some(&file(FIRST, &ROWS))).unwrap().tiles.unwrap();
    for tile in 0..tiles.terrain.len() {
        let near: Vec<usize> = (0..6).filter_map(|d| tiles.neighbour(tile, d)).collect();
        assert_eq!(near, tiles.neighbours(tile).collect::<Vec<_>>());
    }
    assert_eq!(tiles.neighbour(0, 6), None);
}
