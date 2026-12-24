//! The bounds of the route file: every later product stays inside its type.
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_data::map::{MOST_ROUTE_CHARGE, MOST_ROUTE_TURNS, NODES_FILE, ROUTES_FILE};
use fes_data::{DataError, FileDataSource, InMemoryDataSource, MapDef};

fn load(turns: i64, cost: i64, fee: i64) -> Result<MapDef, DataError> {
    let mut source = InMemoryDataSource::new();
    source.add(
        NODES_FILE,
        "key,level,parent,climate,hemisphere\nw,Continent,,temperate,north\nc,City,w\nv,Village,c\n",
    );
    let header = "from,to,travel_turns,cost_per_unit,base_fee";
    source.add(
        ROUTES_FILE,
        &format!("{header}\nc,v,1,1,0\nv,c,{turns},{cost},{fee}\n"),
    );
    MapDef::load(&source)
}

#[test]
fn route_values_out_of_range_are_refused() {
    let (turns, charge) = (i64::from(MOST_ROUTE_TURNS), i64::from(MOST_ROUTE_CHARGE));
    let most = i64::from(i32::MAX);
    for (row, name) in [
        ((0, 1, 0), "travel_turns"),
        ((turns + 1, 1, 0), "travel_turns"),
        ((most, 1, 0), "travel_turns"),
        ((1, -1, 0), "cost_per_unit"),
        ((1, charge + 1, 0), "cost_per_unit"),
        ((1, most, 0), "cost_per_unit"),
        ((1, 1, -1), "base_fee"),
        ((1, 1, charge + 1), "base_fee"),
    ] {
        match load(row.0, row.1, row.2) {
            Err(DataError::Format(message)) => {
                for part in [name, "v->c", ROUTES_FILE] {
                    assert!(message.contains(part), "'{message}' lacks '{part}'");
                }
            }
            other => panic!("{row:?}: {other:?}"),
        }
    }
    assert!(load(1, 0, 0).is_ok());
    assert!(load(turns, charge, charge).is_ok());
}

#[test]
fn shipped_routes_are_inside_the_bounds() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let map = MapDef::load(&FileDataSource::new(dir)).unwrap();
        assert!(!map.routes.is_empty());
    }
}
