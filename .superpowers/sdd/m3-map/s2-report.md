# Tile map, stage 2: loader and tile state

Branch `claude/m3-waste`, on `claude/m3-map` at 77d2e76e. Plan: `Docs/superpowers/plans/2026-12-25-tile-map-stage-2.md`. Paths are under `engine/`.

## Names for stage 3

`fes_data` (`tiles.rs`, `tiles/land.rs`, `source.rs`):

```rust
TileMap.land: Option<LandTiles>                       // None: the file has none of the new columns
TileMap::neighbour(&self, tile: usize, direction: u8) -> Option<usize>  // 0..5, the order of `neighbours`
TileMap::distance(&self, a: usize, b: usize) -> i32   // fewest steps over any ground, with the wrap
LandTiles { holder: Vec<Option<String>>, road: Vec<RoadGrade>, flow: Vec<Option<u8>>, shore: Vec<bool> }
RoadGrade { None = 0, Road = 1, Paved = 2, Highway = 3 }  // Ord, ALL, from_u8
OverlaySource::new(top, base); OverlaySource::next(root: PathBuf)  // <root>/next over <root>
SimulationConfig { tile_city_range, tile_village_range }  // `tile.city_range` 2, `tile.village_range` 1
```

`fes_sim::world` (`world/tiles.rs`):

```rust
TileRoads { grade: Vec<RoadGrade> }                   // world component, saved as `world.tile_roads`
TileRoads::new(land: &LandTiles) -> TileRoads
TileHolders::new(land: &LandTiles, nodes: &NodeTable) -> Result<TileHolders, SimError>  // service, not saved
TileHolders::{of, region, nation}(&self, tile: usize) -> i32   // node index, -1 for none
holders_by_range(tiles: &TileMap, nodes: &NodeTable, holders: &TileHolders, config: &SimulationConfig) -> Vec<i32>
```

Both states exist only for a set with the new columns: read them with `try_get` until both data sets are switched. `LandTiles::road` is the start; `TileRoads::grade` is the road now.

## Choices (design, section 11)

- The four columns come together: a file with some of them is refused.
- `flow` is required on every river tile and refused elsewhere.
- Only the road grade is saved. Stretches with condition and owner, and rights, come with stage 4; the player's tile and last region with stage 5. Each needs its own section or a new version of this one.
- `node` on an office is refused in a file with the new columns ("`node` holds settlements only").
- A road web counts road tiles of its own continent only. A settlement's own tile needs a road.
- The two range keys stay out of the data hash at their default, so the hash of the shipped sets does not change.
- The range rule is not a check at load: 7.1 does not list it, and a changed config key would then refuse the map. `holders_by_range` states the rule, and the tests of the new data files use it.

## Unclear places in the design, and the reading used

1. **"A region's tile lies in that region's nation" (7.1).** The file names no nation beside the holder, so a region tile on the wrong side of a border cannot be seen. Checked instead: the holder lies in a nation, and a settlement stands on land of its own region. The border itself only the tool can check.
2. **"Every port nation has one" (7.1).** Read as: every nation has a port (7.1 step 3 and the tool's checks in section 9 say so).
3. **"No tile of a range is waste" (9) against "the range rule never moves a national border" (7.2).** A tile in range of a foreign settlement only is waste of its own nation. So the rule holds within a nation.
4. **7.2, nearest settlement out of range, a farther one in range** (a village at 2 tiles, a city at 2 with a higher index). Read as: the nearest among those in whose range the tile lies; otherwise 9 would be broken. The files of stage 1 follow the same reading.

## Tests

New: `fes-data/tests/tiles_land.rs`, two in `tests/tiles.rs`, one in `tests/config_trail.rs`, `fes-sim/tests/tile_state.rs`.
Both new data sets (`next/` of `claude/eager-planck-4wbhpn` at d91129f2, merged here for the tests) load with every check, and each tile's holder is the one `holders_by_range` gives: `the_next_small_map…` and `the_next_large_map…` in `tile_state.rs`.
Removed: none. No wasm leftover was met.

Results: fmt clean; clippy on the workspace clean; fes-data, fes-save and the neighbouring fes-sim tests (world, trail, road, save, terrain, tile, map, view, config, module, probe, component, service): 604 run, 603 passed.
The one left is `stock_market::stock_market_views_cover_every_continent_and_nation` (full-scale, caught by the filter's "view"): cut off at 229 s in that run, and timed out at its limit of 300 s when run alone. It never came to an assertion. The full-scale tests of this file timed out on this machine before this stage too, and this stage adds no work to a turn, but the base was not run for comparison.

## Not checked

- No turn was run on a map with the new columns, only build, save and load. Until stage 3 its land ways are the trails alone.
- The full suite, golden runs, benches and long runs.
- A river running in a circle, and a `shore` mark on a tile without water beside it, load: 7.1 does not list them.
- A saved road on a water tile is not refused.

## For the client, after M3

`MapTilesView` is unchanged. It will need holder, road grade, flow and shore (design 7.11).
