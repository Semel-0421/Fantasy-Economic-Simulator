# Hex Trails Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Places whose land touches on the hex map get a trail between them: a back way that costs by the tiles it crosses, pays no tariff, needs no licence, is the most dangerous kind of route and cannot be insured.

**Architecture:** The tile map becomes data (`map_tiles.csv`), read by `fes-data` into `MapDef`. `build_routes` computes trails from the tiles with integer math and appends them to `RouteTable` as routes of a new terrain kind `Trail`, so every consumer of routes sees them. The back-way rules are small terrain checks at the places that charge tariffs, check licences and sell insurance.

**Tech Stack:** Rust workspace `engine/` (fes-core, fes-data, fes-sim), nextest, the project's own seeded RNG for property tests (no new dependency). One Node script for the tile tool, outside the engine build.

**Spec:** `Docs/superpowers/specs/2026-12-22-hex-trails-design.md` (approved by the user 2026-12-22). Read it whole before any task.

## Global Constraints

- Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first. Commit by explicit path (`git commit -- <paths>`); never `git add -A`; do not push.
- Where tests run: `D:/FES-work/briefs/test-place-order.md`. On the PC only `cargo fmt --all --check`, `cargo check`, and this plan's own new or changed tests, under the build lock `D:/FES-work/build.lock`, with `--lib` or `--test integration` and `-j 4`. Clippy, neighbouring suites and the default suite run in the cloud after review. No benches, no 10 or 30-year runs.
- Integer math only in trail computation; a fixed order everywhere; no new random draw and no moved draw in the simulation.
- A data set without `map_tiles.csv` behaves exactly as before this plan (same route count, same ids).
- Every number in the spec's tables is a placeholder config default, never a constant in code.
- No recorded hash or recorded number is a gate (user, 2026-12-08 and 2026-12-22). Fixtures that change are listed in the report under `FOR THE CLOUD`, not re-recorded here.
- Files stay under the repository's published size limits (refactoring standards); split a file rather than grow one past them.
- Precondition (spec section 8): start only after the seed-founding fix and the merchant facility-demand fix have joined `claude/plan4a-impl`; branch from that head.
- From Task 1 on, `data/free` and `data/fullscale` carry a tile file, and from Task 4 on their worlds have trails. Existing tests on those data sets that pin a route count, a hash or a merchant outcome may fail: fix a test that pins a route count or a data or config hash in the task that breaks it when it is in the files you run; list every other expected failure under `FOR THE CLOUD` with the reason. Never loosen a test of a rule.
- Each task ends with a report section in `.superpowers/sdd/hex-trails/report.md`: what changed, tests with output, own decisions with why, what is not checked.

## Review Focus

1. A tile file whose node set differs from `map_nodes.csv` (a city without a tile, a tile naming an unknown node, a node on a water tile): refused at load with a clear error, nothing built. Test in Task 1.
2. Two places whose only land link runs through a third place's tile or across the east-west wrap: the trail exists and its path is the cheapest one. Test in Task 3.
3. A save made before prehistory ends and loaded again: the route table rebuilt by `restore_roads` has the same trails with the same ids. Test in Task 4.
4. Goods bought in one nation, carried by a trail into another nation by a group with no licence, then onward by a road: tariff is skipped only on the trail leg and charged on the road leg. Test in Task 5.
5. A player in mid-trip on a trail when the game is saved and loaded: arrival happens on the same turn with the same charges. Test in Task 5.

---

### Task 0: Tile tool and the two tile files

**Files:**
- Create: `Tools/map-tiles/export_tiles.mjs`, `Tools/map-tiles/README.md`
- Create: `data/free/map_tiles.csv`, `data/fullscale/map_tiles.csv`

**Interfaces:**
- Produces: `map_tiles.csv`. First line `# cols=<n> rows=<n> wrap=1 seed=free-1`. Then a header `q,r,terrain,river,node` and one row per tile of the grid, sorted by `r` then `q`. `terrain` is one of `plains, pasture, forest, hills, mountain, coast, water`; `river` is `1` or empty; `node` is a key of `map_nodes.csv` or empty.

- [ ] **Step 1:** Write `export_tiles.mjs`: it reads `map_nodes.csv` and `map_routes.csv` of a data folder given as argument, builds the generator's input with nodes in the engine's node order (`engine/fes-sim/src/world/nodes.rs:260-264`: level, then parent index, then key; not the CSV row order), runs the existing generator through its exported entry `layoutHexMap` (`web/src/map/hex_layout.ts`; the same code is in `Tools/v44/native/mapgen/` on `origin/codex/v44-m2-cloud`) with seed `free-1`, and writes the file above. The road flag is not written. The generator is TypeScript with extensionless imports and `layout.ts` imports `../i18n`, so plain Node cannot run it: run `npm ci` in `web/` and bundle the entry with the esbuild that Vite already brings (stub the i18n import if the bundle needs it). Add no dependency to `web/package.json`. Node ids are written nowhere in the file (keys only), so the order matters only for what the generator places where.
- [ ] **Step 2:** Run it for `data/free` and `data/fullscale`. Run it twice for each and compare: the two outputs must be byte-equal.
- [ ] **Step 3:** Size report in the report file, for both maps: grid size, land tiles, tiles per terrain, places with a tile, and (by a throwaway script, hex distance only) the distance from each village to its city and to its nearest other place: least, median, most.
- [ ] **Step 4:** Commit the tool, the README (how to run, when to rerun) and the two files.

If the generator cannot be run outside the client, stop with `BLOCKED` and what is missing.

### Task 1: Loading and checking the tile file

**Files:**
- Create: `engine/fes-data/src/tiles.rs`
- Modify: `engine/fes-data/src/map.rs` (`MapDef`), `engine/fes-data/src/lib.rs`
- Test: `engine/fes-data/tests/tiles.rs`

**Interfaces:**
- Produces:
  ```rust
  pub const MAP_TILES_FILE: &str = "map_tiles.csv"; // in tiles.rs; presence is asked with `DataSource::exists` (source.rs:8)
  #[repr(u8)] pub enum TileTerrain { Plains = 0, Pasture = 1, Forest = 2, Hills = 3, Mountain = 4, Coast = 5, Water = 6 }
  pub struct TileMap {
      pub cols: i32, pub rows: i32, pub wrap: bool,
      pub terrain: Vec<TileTerrain>,   // index = r * cols + q_column
      pub river: Vec<bool>,
      pub node_key: Vec<Option<String>>, // per tile
  }
  impl TileMap {
      pub fn index(&self, q: i32, r: i32) -> Option<usize>;
      pub fn neighbours(&self, tile: usize) -> impl Iterator<Item = usize>; // six, with the wrap, inside the grid
  }
  // MapDef gains:
  pub tiles: Option<TileMap>,
  ```
  The mapping from axial `q` to a column follows the generator's grid (`gen/grid.ts`, pointy-top); state it in a doc comment with one worked example.

- [ ] **Step 1: Failing tests** in `tests/tiles.rs`, each on a small in-memory source:
  - `a_good_file_loads`: 3 x 2 grid, two nodes; `cols == 3`, `rows == 2`, terrains and node keys as written.
  - `no_file_means_no_tiles`: `MapDef::load` gives `tiles == None`.
  - one test per refusal, asserting `Err(DataError::Format(_))` and a message that names the row: unknown terrain; unknown node key; a node key twice; a city or village with no tile; a node on a `water` tile; a tile outside the grid; a coordinate twice; a missing or bad first line; fewer tiles than `cols * rows`.
  - `the_tile_file_is_part_of_the_data_hash`: `MapDef::compute_hash` differs when one terrain changes, and equals the hash without tiles when `tiles` is `None`.
  - `neighbours_wrap_east_west`: on a 4 x 3 grid the tile in column 0 has a neighbour in column 3 and none above row 0.
- [ ] **Step 2:** Run `cargo nextest run -p fes-data --all-features --test tiles -j 4`; expect the tests to fail to compile or fail.
- [ ] **Step 3:** Implement `tiles.rs` and the `MapDef` field; `MapDef::load` reads the file when the source has it.
- [ ] **Step 4:** Run the same command; expect all pass. Then load both shipped data sets in one more test, `shipped_tile_files_load`.
- [ ] **Step 5:** Commit.

### Task 2: The fifth terrain and the trail config

**Files:**
- Modify: `engine/fes-core/src/enums.rs:41` (`RouteTerrain { Road = 0, Mountain = 1, River = 2, Sea = 3, Trail = 4 }`), `engine/fes-data/src/config/reader.rs:14` (`TERRAINS`), `engine/fes-data/src/config/fields.rs:228-230` and `defaults.rs:273-285` (arrays of 4 become 5), `engine/fes-data/src/config/tiers_and_terrain.rs`, the config fixture `config_fields.json` that `engine/fes-data/tests/config.rs:44` reads, `engine/fes-data/src/map.rs` (route parsing)
- Create: `engine/fes-data/src/config/trail.rs`
- Test: `engine/fes-data/tests/config_trail.rs`

**Interfaces:**
- Produces on `SimulationConfig`:
  ```rust
  pub trail_tile_time_permille: [i32; 7], // by TileTerrain; default [250, 250, 400, 500, 1000, 250, 0]
  pub trail_tile_charge: [i32; 7],        // default [1, 1, 2, 2, 4, 1, 0]
  pub trail_river_time_permille: i32,     // 250
  pub trail_max_turns: i32,               // 3
  pub trail_max_per_place: i32,           // 4
  pub trail_min_cost_per_unit_permille: i32, // 1500
  ```
  Config keys `trail.time.<terrain>`, `trail.charge.<terrain>`, `trail.river_time`, `trail.max_turns`, `trail.max_per_place`, `trail.min_cost_per_unit`. Water has no key: it is impassable. Trail entries of the terrain arrays: extra turns 0, cost multiplier 1.0, danger twice the Mountain default.
- Range checks: times and charges >= 1 for passable terrains; `max_turns` 1..=8; `max_per_place` 0..=12 (0 switches trails off); floor permille >= 0.

- [ ] **Step 1: Failing tests:** `defaults_match_the_spec` (the values above); `keys_override_defaults`; one refusal per range check; `trail_danger_is_above_every_other_terrain` on the defaults; `map_routes_refuses_trail_as_a_terrain` (a `map_routes.csv` row with terrain `Trail` gives `DataError::Format`).
- [ ] **Step 2:** Run `cargo nextest run -p fes-data --all-features --test config_trail -j 4`; expect failure.
- [ ] **Step 3:** Implement. `cargo check --workspace --all-features --tests` must be clean: every `match` on `RouteTerrain` and every `[_; 4]` terrain array in the workspace is found by the compiler or by `grep -rn "terrain_danger\|terrain_extra_turns\|terrain_cost_multiplier\|RouteTerrain::" engine`; list each site in the report with what it now does for Trail. `is_water` stays false for Trail.
- [ ] **Step 4:** Run the test file and the existing `-p fes-data --test config`. The new keys change the config hash and the effective values, so `hash_matches_csharp` and the `effective_values` / `missing_key` tests (`tests/config.rs:35-70`) and `config/parity.rs` are touched: C# parity is no longer a goal (golden hashes paused), so update the recorded fixture values for the new keys and say so in the report; do not delete a test. The data hashes of `database.rs:88` and `:299` change too: list the tests that pin them.
- [ ] **Step 5:** Commit.

### Task 3: Computing trails

**Files:**
- Create: `engine/fes-sim/src/world/trails.rs`, `engine/fes-sim/src/world/trails/tests.rs`
- Modify: `engine/fes-sim/src/world/mod.rs` (module line)

**Interfaces:**
- Consumes: `TileMap`, the trail config, `NodeTable` (levels, continent, index by key).
- Produces:
  ```rust
  pub struct Trail { pub a: i32, pub b: i32, pub travel_turns: i32, pub cost_per_unit: i32, pub tiles: Vec<u32> } // a < b, tiles from a's tile to b's tile
  /// `direct` answers "is there a route of the map data between these two nodes, either way".
  /// `cheapest_road` is the Road-terrain route of the map data with the lowest cost per turn, as `(cost_per_unit, travel_turns)`; None when there is none.
  pub fn compute_trails(tiles: &TileMap, nodes: &NodeTable, config: &SimulationConfig,
      direct: &dyn Fn(i32, i32) -> bool, cheapest_road: Option<(i32, i32)>) -> Vec<Trail>; // sorted by (a, b)
  ```
- Rules, all from spec 5.2 to 5.4: step cost = mean of the two tiles (work in doubled units); river time added to the tile's value first; order (time, charge, lower node index); land of a place by one multi-source search; neighbours = places whose land touches; path = true cheapest between the two node tiles over passable tiles (it may cross a third place's land); then the limits in the spec's order: no direct route, same continent, `max_turns`, each end's `max_per_place` cheapest by (turns, charge, other node index) and both ends must list it. `travel_turns = max(1, ceil(time / 1000))`. `cost_per_unit = max(ceil(charge), ceil(floor_permille * road_cost * turns / (1000 * road_turns)))`, one division, rounded up once in i64; with no Road route the floor is 0.

- [ ] **Step 1: Failing tests** in `trails/tests.rs` on hand-built tile maps (a helper `grid(rows: &[&str])` where a letter is a terrain and digits mark places):
  - `two_villages_on_plains_three_tiles_apart`: three steps of 250 = time 750, so turns 1; charge 3 (above the floor of 2, so 3); `tiles.len() == 4`.
  - `water_is_never_crossed`: a lake between two places forces the longer shore path; with no shore path there is no trail.
  - `mountain_costs_more_than_going_round` and `the_wrap_joins_east_and_west`.
  - `no_trail_where_a_direct_route_exists`, `no_trail_across_continents`, `no_trail_longer_than_max_turns`.
  - `each_place_keeps_its_cheapest_and_both_ends_must_agree`: a hub with six neighbours and `max_per_place = 4`.
  - `region_nodes_are_not_trail_ends`.
  - `the_floor_makes_a_trail_dearer_than_the_cheapest_road` with the spec's numbers: road charge 1 a turn, floor 1500: one turn -> at least 2, two turns -> at least 3.
  - Review Focus 2: `the_path_may_cross_a_third_places_tile`.
  - `the_land_of_a_place_is_connected` (also in the property set below).
  - Property tests, 200 random maps of at most 8 x 6 tiles from the engine's seeded RNG: `a_trail_equals_the_brute_force_cheapest_path` (plain Dijkstra per pair as the oracle); `trails_are_the_same_on_a_second_run`; `no_place_exceeds_the_cap`; `every_tile_of_a_path_is_passable_and_adjacent_to_the_next`.
- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --lib --all-features -j 4 -E 'test(/world::trails::/)'`; expect failure.
- [ ] **Step 3:** Implement `compute_trails`.
- [ ] **Step 4:** Run again; expect pass. Add `shipped_maps_give_trails` (both data sets: at least one trail, none breaking a limit) and report for both maps: number of trails, ways out per place before and after (mean, most), trail length in tiles (least, median, most), and the time `compute_trails` took.
- [ ] **Step 5:** Commit.

### Task 4: Trails in the route table

**Files:**
- Modify: `engine/fes-sim/src/world/routes.rs` (`build_routes`), `engine/fes-sim/src/world/mod.rs:674` (register `TrailPaths`), `engine/fes-sim/src/agents/start/history.rs:109-128` (`restore_roads`), `engine/fes-sim/src/agents/start/history/effects.rs:31-39` (`NewRoad` candidates), `engine/fes-sim/src/agents/start/history/planning.rs:20`, `engine/fes-sim/src/commands/places.rs:280-345` (`BuildRoad`), `engine/fes-sim/src/agents/state_projects.rs` (highway and road sites, about 385-411), `engine/fes-sim/src/agents/defense.rs:155`, `engine/fes-sim/src/views/trip_quote.rs:54`, `engine/fes-golden/src/record_data.rs:89` (caller)
- Test: `engine/fes-sim/tests/trails_routes.rs` (add to `tests/main.rs`)

**Interfaces:**
- Consumes: `compute_trails` (Task 3).
- Produces:
  ```rust
  pub struct TrailPaths { pub first_route: usize, pub tiles: Vec<Vec<u32>> } // tiles[k] belongs to routes first_route + 2k (a->b) and first_route + 2k + 1 (b->a, same tiles reversed when read)
  impl RouteTable { pub fn is_trail(&self, route: usize) -> bool }
  pub fn build_routes(map: &MapDef, nodes: &NodeTable, config: &SimulationConfig) -> Result<(RouteTable, TrailPaths), SimError>
  ```
  The routes of the map data keep their ids; trail routes follow in the order of `compute_trails`, each as two directed routes, terrain `Trail`, `base_fee` 0, with the Trail entries of the terrain arrays applied like any terrain.

- [ ] **Step 1: Failing tests** on a small in-memory map (a handful of cities and villages with a tile for each, built by a test helper `tests/common/trails.rs`), and on `data/free` itself:
  - `data_routes_keep_their_ids_and_trails_follow`.
  - `both_directions_exist_with_equal_turns_and_charge`.
  - `a_data_set_without_tiles_has_no_trail_and_the_old_route_count`.
  - `road_distances_reach_over_a_trail`: two villages of different cities, `RoadDistances::turns` between them is the trail's turns.
  - `new_road_never_picks_a_trail`; `build_road_on_a_trail_is_refused` (the command's `RejectCode`); `state_road_sites_and_defence_skip_trails`; `history_region_adjacency_ignores_trails` (event placement on `data/free` seed 1 with and without the tile file is the same list).
  - `trip_quote_view_works_on_a_trail` (no panic; `base_weeks` equals the trail's turns).
  - Review Focus 3: `restore_roads_rebuilds_the_same_trails`: save during prehistory or right after build, load, compare the whole `RouteTable` and `TrailPaths`.
  - `road_state_covers_trail_routes_with_defaults`: unpaved, no owner; a save and load of `RoadState` round-trips.
- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --test integration --all-features -j 4 -E 'test(/trails_routes::/)'`; expect failure.
- [ ] **Step 3:** Implement. Every caller of `build_routes` takes the pair. The trip quote view reads turns from `RouteTable` for a trail (the map data has no entry for it).
- [ ] **Step 4:** Run again; expect pass. Also run the existing `road_distance`, `world_module` and `wait_on_road` test files once, since their callers changed.
- [ ] **Step 5:** Commit.

### Task 5: The back-way rules

**Files:**
- Modify: `engine/fes-sim/src/commands/travel.rs` (`quote` at 163: tariff, specialty surcharge, insurance; `trade_license_needed` / `cargo_may_leave` at about 322-335; the insurance option), `engine/fes-sim/src/agents/merchants/job_coins.rs:421` (`may_go`), and each site that charges a tariff or checks a licence row for a move along a route: `agents/merchants/job.rs`, `job_trip.rs:123` (`trip_charges`), `flow_job.rs`, `flow_requests.rs`, `aggregate.rs`, `system.rs`, `agents/intermediation/carriage/quote.rs`, `world/extras.rs`
- Test: `engine/fes-sim/tests/trails_back_way.rs` (add to `tests/main.rs`)

**Interfaces:**
- Consumes: `RouteTable::is_trail`.
- Produces: no new public type. One helper where it removes repetition: `pub fn arrival_levies_apply(routes: &RouteTable, route: usize) -> bool` (false for a trail), used by every tariff site.
- Decided here: `trade_license_needed`, `cargo_may_leave(ctx, from, to)` and `may_go` keep their signatures and find the route with `find_route` (there is one route per ordered pair, since a trail never doubles a road). Only the trade licence between nations changes (`may_go`, `cargo_may_leave`); the `license_row` uses in `job.rs:816`, `flow_job.rs:787` and `flow_requests.rs:273` are the goods licence and stay as they are. Insurance on a trail: the `Travel` command is refused in its validation with `RejectCode::Other` and the text "No insurance on a trail."; the preview `quote` shows an insurance premium of 0. Merchants: `buy_protection` (`merchants/job_trip.rs:259`) gets the route and buys no insurance on a trail.

- [ ] **Step 1: Inventory first.** `grep -rn "tolls.tariff\|\.tariff\[\|toll_rate\|specialty_surcharge\|license_row\|trade_license_needed\|insurance\|buy_protection" engine/fes-sim/src --include=*.rs`. Known tariff sites beyond the Files list: `merchants/flow_job/imports.rs:63`, `merchants/aggregate/carriage.rs:423`, `job_requests.rs:255`, `job_search.rs:424` and `:693`, `job_beyond.rs:235` (its memo is per node: the value must be taken per route of arrival and the memo key extended), `job_carry.rs:72`, `job_facility.rs:197`, `job_freight/payments.rs:222`. `world/extras.rs` and `merchants/system.rs` only hold the rates. For each hit write one line in the report: charges or checks per route (changed here), or not tied to a route (unchanged, with why). A site that prices a journey over several routes applies the rule per route of arrival (spec 5.5, last paragraph). If a site cannot know the route of arrival, stop with `BLOCKED` and the site.
- [ ] **Step 2: Failing tests:**
  - `player_pays_no_tariff_by_trail_and_pays_it_by_road`: same cargo, same destination node reached by a trail and by a road in two samples; `TripQuote.toll == 0` on the trail, `> 0` on the road.
  - `no_specialty_surcharge_by_trail`.
  - `player_without_a_licence_may_leave_by_trail_with_cargo` and `..._may_not_by_road`.
  - `insurance_on_a_trail_is_refused`: the `Travel` command with insurance on a trail is rejected with a `RejectCode` and nothing moves; guards are accepted.
  - `trail_danger_is_the_highest`: the encounter chance of the same cargo is higher on a trail than on a mountain route to the same region.
  - `merchant_without_a_licence_crosses_a_border_by_trail_only` (`may_go`), and `a_merchant_out_of_range_still_may_not_go` (the `in_range` part is unchanged).
  - `merchant_trip_charges_carry_no_tariff_on_a_trail`; `a_merchant_buys_no_insurance_on_a_trail`.
  - One test each that a trail arrival carries no tariff in flow trade (`flow_job/imports.rs`), in a request delivery (`job_requests.rs`) and in a carriage quote (`aggregate/carriage.rs`).
  - `a_trail_is_not_water`: no passage fare, no ship needed, no port needed at either end.
  - Review Focus 4: `tariff_is_skipped_on_the_trail_leg_only` (trail then road, two arrivals).
  - Review Focus 5: `a_trail_trip_survives_save_and_load` (same arrival turn, same coins).
  - Conservation: over ten weeks on a sample where merchants use a trail, total coins and total goods (with production and consumption accounted as the existing conservation tests do) are unchanged by the trips.
  - Property: on random cargos, `toll` by a trail is 0, and fee and guards equal those of the same trip on a twin sample whose route has the same turns and charge with terrain Road and the Trail danger.
- [ ] **Step 3:** Run `cargo nextest run -p fes-sim --test integration --all-features -j 4 -E 'test(/trails_back_way::/)'`; expect failure.
- [ ] **Step 4:** Implement at the sites of the inventory.
- [ ] **Step 5:** Run again; expect pass. Commit.

### Task 6: The consumer check and the map view

**Files:**
- Modify: `engine/fes-sim/src/views.rs` (the map view near 548) and its view types
- Test: `engine/fes-sim/tests/trails_consumers.rs` (add to `tests/main.rs`)

**Interfaces:**
- Produces in the map view, per route: `trail: bool`, and for a trail `tiles: Vec<[i32; 2]>` (axial `q, r` along the path). Plus one view of the tile grid for the client: `cols`, `rows`, `wrap`, and per tile `terrain`, `river`, `node` (index or -1). `MapRouteView` is `Copy` today (`views.rs:498`): drop `Copy` and fix its users. Update `web/src/sim/schema.ts:379` and the four-entry `TERRAIN_NAMES` there. `views.rs` and `world/mod.rs` are near 700 lines: put new view code in a new file `views/trails.rs`.

- [ ] **Step 1:** Go through the spec's section 7 list one consumer at a time. For each: read the code, write in the report "works unchanged", "skips trails" or "changed", with file and line and the reason. A consumer that must change and is not in Tasks 4 and 5 is changed here with one test.
- [ ] **Step 2: Failing tests:** `a_merchant_carries_goods_over_a_trail` (two villages of different cities, a price gap larger than the trail's charge, no road between them: goods arrive within the trail's turns); `the_request_board_sees_a_neighbour_over_a_trail` (within `request.reach_turns`); `ways_home_use_trails` (accepted behaviour, pinned so a change is seen); `the_map_view_lists_trails_with_their_tiles`; `the_tile_view_matches_the_file`.
- [ ] **Step 3:** Run `cargo nextest run -p fes-sim --test integration --all-features -j 4 -E 'test(/trails_consumers::/)'`; expect failure; implement; run again; expect pass.
- [ ] **Step 4:** Final report: `FOR THE CLOUD` (clippy, the default suite, neighbouring suites; recorded fixtures expected to change with the reason: route count, data hash, world hash, any merchant or price fixture on `data/free` and `data/fullscale`), and the two measurements that wait for the M3 join (merchant step time on `data/fullscale` before and after; share of trade that moves by trail and tariff income before and after). Last line `END OF REPORT`.
- [ ] **Step 5:** Commit.

## Not in this plan

Drawing trails in the client, a client that reads the tile file instead of generating (V44 adaptation after M3), being caught or fined on a trail, roads built along trails, tile contents, balancing of the placeholder values.
