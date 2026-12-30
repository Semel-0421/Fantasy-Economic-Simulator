//! What a checkpoint does for its territory (building race design BK4): it watches its tile and the
//! six around it. Whoever enters the territory there pays its toll as on a road, and the danger is
//! lower there. The books say what entered without a toll, by tile.
use super::BuildingState;
use crate::world::{TileHolders, TileWorks, WorkKind, WorldState};
use fes_data::TileMap;
use std::collections::BTreeMap;

/// The tiles one checkpoint watches: its own and those beside it, of its territory alone.
fn in_sight<'a>(
    map: &'a TileMap,
    holders: &'a TileHolders,
    tile: usize,
) -> impl Iterator<Item = usize> + 'a {
    let own = holders.region(tile);
    let around = map.neighbours(tile).chain([tile]);
    around.filter(move |&near| own >= 0 && holders.region(near) == own)
}

/// By tile, whether a checkpoint watches it; one does as long as it stands.
pub fn watched(works: &TileWorks, map: &TileMap, holders: &TileHolders) -> Vec<bool> {
    let mut watched = vec![false; map.terrain.len()];
    let posts = works
        .iter()
        .filter(|work| work.is_standing() && work.kind == WorkKind::Checkpoint);
    let posts = posts.flat_map(|work| work.tiles.iter().map(|&tile| tile as usize));
    // A save is read against the ways before its works are checked.
    for post in posts.filter(|&tile| tile < map.terrain.len()) {
        for tile in in_sight(map, holders, post) {
            watched[tile] = true;
        }
    }
    watched
}

/// The tolls of last year that a checkpoint on `tile` would have taken.
pub fn gain_at(
    state: &BuildingState,
    map: &TileMap,
    holders: &TileHolders,
    watched: &[bool],
    tile: usize,
) -> i64 {
    let unseen = in_sight(map, holders, tile).filter(|&near| !watched[near]);
    let coins = unseen.filter_map(|near| state.untolled_last.get(&(near as u32)));
    coins.sum()
}

/// Counts what cargo would have paid at the tiles where it entered a territory.
pub(crate) fn count_untolled(
    world: &mut WorldState,
    entries: impl IntoIterator<Item = (u32, i64)>,
) {
    let Some(state) = world.try_get_mut::<BuildingState>() else {
        return;
    };
    for (tile, coins) in entries.into_iter().filter(|&(_, coins)| coins > 0) {
        *state.untolled_year.entry(tile).or_default() += coins;
    }
}

/// The books of the year are closed.
pub(super) fn start_year(state: &mut BuildingState) {
    state.untolled_last = std::mem::take(&mut state.untolled_year);
}

/// Whether read books hold coins alone.
pub(super) fn is_sound(books: &BTreeMap<u32, i64>) -> bool {
    books.values().all(|&coins| coins > 0)
}
