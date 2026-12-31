# Tile map, stage 2: loader and tile state

Design: `Docs/superpowers/specs/2026-12-25-tile-territory-and-movement-design.md` (7.1, 7.2, 7.10, 9). No rule reads the new state in this stage; no shipped data file, view or route number changes. Paths are under `engine/`.

## Signatures for stage 3

```rust
// fes-data/src/tiles.rs
pub struct TileMap { /* as today */ pub land: Option<LandTiles> }
impl TileMap {
    pub fn neighbour(&self, tile: usize, direction: u8) -> Option<usize>;
    pub fn distance(&self, a: usize, b: usize) -> i32;
}
// fes-data/src/tiles/land.rs
pub enum RoadGrade { None = 0, Road = 1, Paved = 2, Highway = 3 }   // from_u8, Ord
pub struct LandTiles {
    pub holder: Vec<Option<String>>, pub road: Vec<RoadGrade>,
    pub flow: Vec<Option<u8>>, pub shore: Vec<bool>,
}
// fes-data/src/source.rs
pub struct OverlaySource;  // new(top, base); next(root): <root>/next over <root>
// fes-data config: tile_city_range (`tile.city_range`, 2), tile_village_range (`tile.village_range`, 1)
// fes-sim/src/world/tiles.rs
pub struct TileRoads { pub grade: Vec<RoadGrade> }   // saved, section `world.tile_roads`
pub struct TileHolders;                              // service, not saved
impl TileHolders {
    pub fn of(&self, tile: usize) -> i32;            // region or nation node, -1 on water
    pub fn region(&self, tile: usize) -> i32;        // -1 on waste and water
    pub fn nation(&self, tile: usize) -> i32;        // -1 on water
}
pub fn holders_by_range(tiles: &TileMap, nodes: &NodeTable, holders: &TileHolders, config: &SimulationConfig) -> Vec<i32>;
```

`TileRoads` and `TileHolders` exist only when the set has the new columns.

## Tasks (test first, one commit each)

1. **Columns, checks, data hash.** `fes-data/src/tiles.rs`, `tiles/land.rs`, `map.rs`. All four columns or none. Test `fes-data/tests/tiles_land.rs`: a good file loads, each fault of 7.1 is refused with its error, a file without the columns has `land: None`, each column moves the hash.
2. **Overlay.** `fes-data/src/source.rs`. Test in `tiles_land.rs`: a file of the top wins, the others come from the base.
3. **State, holders, saves.** `fes-data/src/config/tiles.rs`, `fes-sim/src/world/tiles.rs`, `world/mod.rs`. Test `fes-sim/tests/tile_state.rs`: two builds equal, save and load give the same state, another tile count or an unknown grade is refused, a set without the columns has neither state, the range rule against a brute-force check on random small maps.
4. **New data files**, if `origin/claude/eager-planck-4wbhpn` has them: one test a set.
5. fmt, clippy, neighbours, `.superpowers/sdd/m3-map/s2-report.md`.
