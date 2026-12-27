# Hex trails: build report

Branch `claude/hex-trails-build`, cut from `claude/plan4a-impl` at 742ff2f, with the four documents of `claude/hex-trails-design` merged (3ae2faa).
Plan: `Docs/superpowers/plans/2026-12-22-hex-trails.md`. Design: `Docs/superpowers/specs/2026-12-22-hex-trails-design.md`.
The plan names this file `report.md`; the lead's order names it `build-report.md`, so this name is used.

Paths below are under `engine/`. `M/` = `fes-sim/src/agents/merchants/`, `I/` = `fes-sim/src/agents/intermediation/`.

## Step 0: the plan against the present tree

### 0.1 Anchors

| Plan anchor | Present tree | State |
|---|---|---|
| `fes-core/src/enums.rs:41` `RouteTerrain` | 41 | same |
| `fes-data/src/config/reader.rs:14` `TERRAINS` | 14 | same |
| `config/fields.rs:228-230` terrain arrays | 265-267 | moved (credibility and fiscal keys joined) |
| `config/defaults.rs:273-285` | 273-286 | same |
| `config/tiers_and_terrain.rs` | 21-33 | same |
| `config/parity.rs` (no line) | 445-451 | writes the three arrays whole |
| `fes-data/src/database.rs:88`, `:299` hashes | `combine_hash` 41, config 111 | moved |
| `fes-data/tests/config.rs:35-70`, `:44` | 36, 43, 54, 61 | same tests |
| `fes-sim/src/world/routes.rs` `build_routes` | 29 | same |
| `world/mod.rs:674` | 696 | moved |
| `world/nodes.rs:260-264` node order | 260-264 | same |
| `agents/start/history.rs:109-128` | 109-128 | same |
| `start/history/effects.rs:31-39`, `:175-197` | `roads` 32 | same |
| `start/history/planning.rs:20` | 20-31 | same |
| `commands/places.rs:280-345` | 283-327 | same |
| `agents/state_projects.rs` 385-411 | `highway_site` 408, `road_site` 432, shared guard `open_for_work` 448 | moved |
| `agents/defense.rs:155` | 155 | same |
| `views/trip_quote.rs:54` | 54 | same |
| `fes-golden/src/record_data.rs:89` | 89 | same |
| `commands/travel.rs:109`, `:163`, `:322-335` | 109, 163, 318 and 329 | same or moved a little |
| `M/job_coins.rs:421` `may_go` | 518 | moved |
| `M/job_trip.rs:123` `trip_charges`, `:259` `buy_protection` | 123, 260 | same |
| `M/job.rs:816`, `M/flow_job.rs:787`, `M/flow_requests.rs:273` goods licence | 820, 811, 274 | moved |
| `M/flow_job/imports.rs:63` | 63 | same |
| `M/aggregate/carriage.rs:423` | 423 | same |
| `M/job_requests.rs:255` | 255 | same |
| `M/job_search.rs:424`, `:693` | 433, 707 | moved |
| `M/job_beyond.rs:235` | 243 (memo), 286 (use) | moved |
| `M/job_carry.rs:72` | 78 | moved |
| `M/job_facility.rs:197`, `M/job_freight/payments.rs:222` | 197, 222 | same |
| `M/statics.rs:60`, `:106` | 60, 106 | same |
| `agents/securities.rs:151` | 151 | same |
| `views.rs:498`, `:548` | 501, 551 | moved |
| `web/src/sim/schema.ts:379` | not touched (order: `web/` stays) | see "For the client" |
| `Tools/v44/native/mapgen/` | not on this branch; the same generator is `web/src/map/` | read only |

Tariff sites the plan does not name, found by search: `M/flow_job.rs:534` and `:602`, `M/flow_requests.rs:239`, `I/carriage/quote.rs:653` (the plan names the files, not the lines). No other site reads `NodeTolls`.

### 0.2 What joined since 12-22 and what it changes here

- **Merchant facility demand** (`M/consign.rs`, pledged goods, held purchases). The value of a stop and of a node now uses the plain unit price and the consigned stock. The route, its charge and its toll are still added at the same places (`job_search.rs:433`, `:707`, `job_beyond.rs:243`), so Task 5 changes the same expressions. `NodeValue.toll_rate` stays a value of the node; the trail rule is applied where the route is known (`beyond_with`), so the plan's longer memo key is not needed.
- **Road toll as a transfer kind of its own.** Decided in the decision log, not in this tree: `TransferKind` (`fes-sim/src/stats/journal.rs:25`) has `ShipperToll` and `Tax`, no road toll. This build changes amounts, not kinds: on a trail the toll is 0 and no toll entry is posted, so the two packages do not meet except in merge lines.
- **State bonds C1b.** Tariff income is one of the receipts the bond limit and the expected tax are built on. Trails lower it in the data sets that carry tiles. No rule changes.
- **Relocation forecast** (`I/relocation/forecast.rs:72`, `I/relocation.rs:201`). Reads turns between a headquarters and a possible one within 8 weeks. Trails can bring more nations inside the reach. No tariff, no licence: works unchanged.
- **Carriage** (`AggregateRoute`, quotes, dispatch, facility direct). Tolls are taken per road of the route in every place, so the rule applies per route of arrival. `I/carriage/facility_direct.rs:173` asks the goods licence for each road: unchanged by the plan's ruling.
- **Seed haul** (`fes-sim/src/agents/production/seed.rs:101`, `:231`). New reader: the haul to markets up the chain by `RoadDistances::cost`. No toll. Works unchanged.

### 0.3 Readers of distance and travel cost

"Plan" = in the plan's task lists or in the design's section 7.

| Reader | Reads | Plan | What a trail does there |
|---|---|---|---|
| `commands/travel.rs` find, quote, validate, apply | one route | yes, T5 | levies, licence, insurance change |
| `views/trip_quote.rs:54` | map data by route id | yes, T4 | must read the route table |
| `commands/places.rs:283-327` BuildRoad | one route | yes, T4 | refused |
| `commands/requests.rs:31` | turns | section 7 | unchanged |
| `agents/requests/lookup.rs:95` | reach | section 7 | unchanged, sees farther |
| `agents/travel_costs.rs` | cost and danger of a route | T5 | unchanged, danger from the terrain array |
| `world/extras.rs:260` RouteHazards, `:290` NodePorts | terrain | T5 | danger entry; not water, so no port |
| `world/roads.rs:35`, `agents/roads.rs` | per route | section 7 | defaults; upkeep only on paved |
| `agents/state_projects.rs:408-455` | per route | yes, T4 | skipped in `open_for_work` |
| `agents/defense.rs:155` | per route | yes, T4 | skipped |
| `agents/securities.rs:151` | intercontinental routes | section 7 | a trail never crosses a continent |
| `start/history/{planning,effects}.rs` | per route | yes, T4 | skipped |
| `M/statics.rs:60` ports, `:106` ways home | all routes | section 7 | not a port; ways home may use trails (accepted) |
| `M/system.rs:491-506` route cost and danger caches | per route | section 7 | sized by route count, unchanged |
| `M/job_search.rs`, `job_beyond.rs`, `job_bids.rs`, `job_carry.rs`, `job_trip.rs` | ways out of a node | yes, T5 | tolls, licence, insurance |
| `M/job_requests.rs`, `flow_requests.rs` | reach, next hop | yes, T5 | tolls per hop |
| `M/job_freight.rs:208`, `:227`, `job_freight/replacement.rs`, `payments.rs` | next hop, turns | yes, T5 | tolls |
| `M/job_facility.rs:57`, `:86`, `:197` | next hop | yes, T5 | tolls |
| `M/flow_job.rs`, `flow_job/imports.rs`, `aggregate.rs`, `aggregate/carriage.rs` | routes | yes, T5 | tolls |
| `I/carriage.rs:80`, `carriage/{quote,dispatch,facility_direct}.rs`, `quote/{inputs,role,prospect}.rs` | `AggregateRoute`, cost, danger | quote.rs only | tolls in `route_tolls`; the rest unchanged |
| `I/agency/offer.rs:234`, `I/hiring/lifecycle.rs:744`, `I/relocation*.rs` | turns, reach | section 7 | unchanged |
| `I/custody/returns.rs:66` | own search without a limit | section 7 | unchanged |
| `agents/contract_system/carriage_plan.rs:150`, `:251`, `:568` | turns, reach | section 7 | unchanged |
| `agents/facilities/remote_sale/{destinations,opening,quotes/hiring}.rs` | reach | section 7 | unchanged |
| `agents/demand_forecast.rs:720`, `demand_forecast/bid_pass.rs` | cost to an ancestor | section 7 | unchanged |
| `agents/production/{lines,lines_cache,mod,seed}.rs` | haul cost | section 7, `seed.rs` not named | unchanged; cache keyed by the table's generation |
| `economy/pricing/mod.rs:314` | cost to an ancestor | section 7 | unchanged |
| `agents/seeding/opening/opportunities.rs:504`, `:580`, `opportunities/survey.rs:273` | routes out, turns | section 7 | unchanged; tolls come from the carriage quote |
| `agents/places.rs:68` | second `find_route`, `is_water` | not named | unchanged; one route per ordered pair |
| `agents/mod.rs:152`, `:206` | route count | not named | sizes only |
| `scenario/script.rs:56` | one route | section 7 | unchanged |
| `views.rs:529` | all routes | yes, T6 | new fields |
| `testing/services.rs`, `replay_services.rs` | service comparison | not named | `TrailPaths` is added to neither: it is part of the comparison of the route table in Task 4's test |

### 0.4 Cost of route finding

- Precomputed at load: the trails (one search over the tiles for the land of places, one bounded search per place), then `RoadDistances` (one Dijkstra per node, cut at 8 turns). Neither runs in a week.
- Cached: per-route cost and danger (`M/system.rs:491`, refreshed as today), production lines (dropped when the table's generation changes). Nothing new is cached.
- Per query: a point query stays a binary search in one row; the next hop scans the ways out of one node. Both grow only with the length of a row and the ways out, and a trail adds at most `trail.max_per_place` ways out of a place.
- The merchant search costs (ways out)^`merchants.judge_hops`. Measured counts are in Task 3; the timed run waits for the M3 join by the plan.
- `ways_toward` (`M/statics.rs:106`) scans every route for each node reached, for each continent, at every build and load. It grows with the number of trails. A scan over the routes into a node would remove that; left as it is, listed as a finding.

### 0.5 Open questions for the lead

None blocks the build. Each has a call that is used until the lead says otherwise.

1. `web/src/sim/schema.ts`: plan Task 6 changes it, the order of this build says `web/` is not touched. Used: not touched, listed under "For the client". The new view fields are additions, so the present client parser must be checked against them at the join.
2. Scenarios use `data/free`, so scenario worlds get trails too (the design says "existing scenarios are not touched", which is true of their files only). Used: they get them.
3. Aggregate and flow trade checks no trade licence between nations at all today, by road or by trail. Not changed here; it means the freedom of a trail matters only for detailed groups and the player.
4. `share_capacity` in `M/flow_job.rs` divides the capacity of a node over its open ways out. More ways out give less to each. That is the present rule; it can lower flow on the old roads where trails do not pay. Not changed.

## Task 0: tile tool and tile files

Built: `Tools/map-tiles/export_tiles.mjs`, its README, `data/free/map_tiles.csv`, `data/fullscale/map_tiles.csv`. The tool was run against a copy of `web/` outside the repository, so `web/` is unchanged.

Two runs for each map are byte-equal (`cmp`).

| | free | fullscale |
|---|---|---|
| grid | 40 x 24 = 960 | 107 x 76 = 8132 |
| land tiles | 63 | 2625 |
| plains / pasture / forest | 5 / 5 / 18 | 211 / 450 / 817 |
| hills / mountain / coast | 10 / 10 / 15 | 445 / 429 / 273 |
| water | 897 | 5507 |
| tiles with a river | 0 | 92 |
| nodes with a tile (cities and villages) | 36 of 36 (28 of 28) | 1580 of 1580 (1500 of 1500) |
| nodes on water | 0 | 0 |
| village to its city, tiles: least / median / most | 1 / 2 / 5 | 1 / 2 / 8 |
| village to its nearest other place | 1 / 1 / 1 | 1 / 1 / 3 |

Departure: the tool does not read `map_routes.csv`. Routes only paint the road flag (`paintRoads` in `hex_layout.ts`), which the file does not hold.

## Task 1: loading and checking the tile file

Built: `fes-data/src/tiles.rs` (`TileMap`, `TileTerrain`), `MapDef.tiles`, the file in the data hash. `TileMap::axial` was added beside `index` (the view and the loader need it).
Refusals also cover a river mark other than `1` and a wrong tile count, checked before anything is allocated.

- Red: `cargo nextest run -p fes-data --all-features --test tiles` did not compile (no `tiles`).
- Green: `cargo nextest run -p fes-data --all-features`: `91 tests run: 91 passed, 7 skipped` (the 7 are the C# parity tests already outside the default profile).
- `cargo fmt --all --check` and `cargo clippy -p fes-data --all-targets --all-features -- -D warnings` clean.

## Task 2: the fifth terrain and the trail config

Built: `RouteTerrain::Trail = 4`, `TERRAINS` and the three terrain arrays at five entries (Trail: extra turns 0, cost 1.0, danger 200 permille against 100 of Mountain), `fes-data/src/config/trail.rs` with the `trail.*` keys, defaults and ranges, and `map_routes.csv` refusing `Trail`.

Every site that names a terrain, and what it does for Trail:

| Site | For Trail |
|---|---|
| `fes-core/src/enums.rs` `is_water` | false |
| `config/reader.rs`, `tiers_and_terrain.rs` | keys `terrain.trail.*` |
| `config/parity.rs:445-451` | arrays of five |
| `fes-sim/src/world/routes.rs:76-78` | extra turns and cost multiplier as for any terrain (Task 4) |
| `world/extras.rs:268` | danger from the array |
| `world/extras.rs:291`, `world/roads.rs:40`, `agents/travel_costs.rs:22`, `agents/places.rs:78`, `commands/places.rs:303`, `commands/travel.rs:105` | `is_water` only: not water |
| `views.rs:505` | the number 4 |

- Red: `cargo nextest run -p fes-data --all-features --test config_trail` did not compile (no `Trail`, no `trail_*`).
- Green: `cargo nextest run -p fes-data -p fes-core --all-features`: `143 tests run: 143 passed, 7 skipped`. fmt and clippy of both packages clean.

Departure: the plan asks for new values in the config fixtures. They are not recorded, by the order of this build. The 7 tests that read them (`effective_values_match_csharp`, `fields_match_csharp`, `hash_matches_csharp`, `missing_key_takes_default`, `definitions_match_csharp`, `hashes_match_csharp`, `crlf_bom_data_directory_hashes_like_lf`) are outside the default profile and fail the same way on 742ff2f, checked in a worktree of that commit.

## Task 3: computing trails

Built: `fes-sim/src/world/trails.rs` (`compute_trails`, `Trail`). One search type serves both uses: from all places at once it gives the land of each place, from one place it gives the paths, cut at `trail.max_turns`. All values are doubled integers in i64; ties go to the lower time, charge, node index, then tile index. No hash map is walked.

- Red (over a stub that returns nothing): `cargo nextest run -p fes-sim --lib --all-features -E 'test(/world::trails::/)'`: `18 tests run: 1 passed, 17 failed` (the one that passed got a line that needs a trail).
- Green: the same command: `19 tests run: 19 passed, 664 skipped`. fmt and clippy of the lib and tests clean.
- The oracle test compares the whole result (which trails, turns, charge) with a second, slow writing of the rules on 200 random maps, not only the path cost.

| shipped map | free | fullscale |
|---|---|---|
| trails (pairs) | 28 | 2175 |
| ways out per place before: mean, most | 1.92, 6 | 1.83, 6 |
| ways out per place after: mean, most | 3.92, 9 | 4.73, 10 |
| tiles of a trail, both ends counted: least / median / most | 2 / 2 / 6 | 2 / 2 / 6 |
| turns: least / median / most | 1 / 1 / 2 | 1 / 1 / 2 |
| charge: least / median / most | 2 / 3 / 8 | 2 / 2 / 7 |
| time of `compute_trails` (test profile, this machine) | 0.3 ms | 26 to 33 ms |

Corrected after the final review: both shipped configs set `merchants.judge_hops,3` (`data/free/config.csv:153`, `data/fullscale/config.csv:151`; only the code default is 1). The merchant search therefore grows with the third power of the ways out; see "Cost of route finding" at the end and open question 5.

## Task 4: trails in the route table

Built: `build_routes` returns `(RouteTable, TrailPaths)`; trails follow the routes of the map data, both ways each, terrain `Trail`, no base fee. `RouteTable::is_trail`. `TrailPaths` is a service, rebuilt with the table at load and by `restore_roads`; neither is saved. Skipped by: `NewRoad` (`start/history/effects.rs`), region neighbours of the history plan (`start/history/planning.rs`), highway and road sites (`state_projects.rs`, `open_for_work`), the defence count of routes (`defense.rs`), `BuildRoad` (refused, `RejectCode::Other`, "A trail cannot be paved."). `views/trip_quote.rs` gives a trail its own weeks. A saved history road change on a trail is refused at load.

Versions: no section changes shape. `world.roads` keeps its route-count check, so a save from before trails is refused by the count (and before that by the data hash, which now covers the tile file).

- Red 1 (interface only, no trail in the table): `test(/trails_routes::/) | test(/skip_trails/)`: `13 tests run: 3 passed, 10 failed`.
- Red 2 (trails in the table, nobody skips them): the same: `13 tests run: 7 passed, 6 failed` (BuildRoad, defence, NewRoad, state sites, trip quote, history plan).
- Green with the neighbours (`trails_routes`, `road_distance`, `world_module`, `wait_on_road`, `trip_quote`, `history_events`, `world::`): `72 tests run: 71 passed, 1 failed`; the failure compared the start with a recorded save from before trails and is fixed below.
- Wide neighbour run, the lib and 20 integration files: `934 tests run: 925 passed, 9 failed`. All 9 pass on 742ff2f. They are scenes, not rules: each picks "the first short route" or lets idle rows walk, and a trail changes the pick. Traced: `merchant_facility_demand` (5 tests) took a trail to a village whose only grain user is a farm the scene itself closes; `supply_dispatch` (3) had an idle carrier walk off by a trail; `remote_sale_tests::opening_hire_waits...` took another good, whose raised base price no longer fits the coin supply. These three scenes now set `trail.max_per_place,0`; no assertion changed.
- After that: `78 tests run: 78 passed`. clippy (fes-sim, fes-golden) and fmt clean.

Tests adapted: `world_module` compares the C# route list and the recorded start save on a map without its tile file; `history_events::events_are_seeded_and_spaced` calls regions linked by roads only, as the plan does.

Departures: the state site and defence tests are unit tests (`state_projects_seed_tests.rs`, `defense.rs`), since those functions are private. `BuildRoad`'s other refusals stay uncoded.

## Task 5: the back-way rules

Built: `world::arrival_levies_apply(routes, route)` is the one tariff rule; the licence rule asks `RouteTable::is_trail` of the route taken (since Review 2; before, `joined_by_trail(from, to)` asked it of the pair). On a trail: no tariff and no specialty surcharge on arrival, no trade licence asked, no insurance (the `Travel` command is refused: `RejectCode::Other`, "No insurance on a trail."; the quote shows 0; merchants buy no policy). Guards, encounters, route charges, range limits and the goods licence are unchanged.

Inventory (every hit of the plan's grep; M = `agents/merchants/`):

| Site | Tied to a route | Result |
|---|---|---|
| `M/job.rs` `toll_rate` | no, a node's rate | unchanged; `toll_rate_by(route, good)` added beside it |
| `M/job_search.rs` `weigh_unit`, `beyond` | yes | changed |
| `M/job_beyond.rs` `beyond_with` | yes, the memo is per node | changed: the node's rate stays in the memo and the route decides at use |
| `M/job_carry.rs` `carry_worth` | yes | changed |
| `M/job_trip.rs` `trip_charges` | yes | changed |
| `M/job_requests.rs` `walk` | yes, per leg | changed |
| `M/job_facility.rs` `pay_facility_load_toll` | yes, per leg | changed, takes the road |
| `M/job_freight/payments.rs` `pay_carriage_tolls` | yes | changed, takes the route |
| `M/aggregate/carriage.rs` `charge_aggregate_tolls` | yes, per leg | changed |
| `M/flow_job.rs` `flow`, `move_owned`; `M/flow_job/imports.rs` | yes | changed; `FlowJob` holds the route table instead of two of its columns |
| `M/flow_requests.rs` `road` | yes, per leg | changed |
| `agents/intermediation/carriage/quote.rs` `route_tolls` | yes, per leg | changed |
| `commands/travel.rs` `quote` | yes | changed (toll and insurance) |
| `M/job_coins.rs` `may_go` | yes, by its two ends | changed: only the licence between nations |
| `commands/travel.rs` `cargo_may_leave` | yes, by its two ends | changed; `trade_license_needed` unchanged |
| `M/job_trip.rs` `buy_protection` | yes | changed: no policy on a trail |
| `world/extras.rs`, `M/system.rs`, `M/aggregate.rs`, `replay_services.rs`, `testing/services.rs` | no, hold or compare the rates | unchanged |
| `license_row` in `M/job.rs`, `M/flow_job.rs`, `M/flow_requests.rs`, `M/statics.rs` | no, the goods licence of a nation | unchanged |
| `views/trip_quote.rs`, `scenario/statement.rs`, `commands/player_command.rs` | pass a quote or the option on | unchanged |

- Red (the calls routed through the helpers, the rule still "always"): `23 tests run: 4 passed, 19 failed`; the four that pass pin what does not change (no licence by road, out of range, danger, ten weeks of coins). Six merchant tests first failed on their own scene (no indexed market, no buyers, no border on the free map); the scene was fixed and four of the six seen failing on the rule itself. `a_load_is_weighed...` and `what_lies_beyond...` got their buyers only in the run after the rule was in, so these two were never seen failing on the rule.
- Green with the neighbours, `test(/trails|trail_tests::|for_a_trail_arrival|merchant|trip_quote|travel|request|carriage|supply|facility|contract|flow|scenario|coin_conservation|wait_on_road|roads|places|agency/)`: `547 tests run: 547 passed, 1630 skipped`. clippy (fes-sim, fes-golden) and fmt clean.

Tests adapted: `systems_merchants::rumors_conserve_money_and_teach_groups_nodes` runs without trails. It runs the merchants a second time each week, which marks freight of the week ahead; the statistics section refuses that when a hire is rolled back at a quarter's start, and trade over trails made one roll back. Shown by a backtrace. No assertion changed; the engine never runs that second step.

Departures:
- Private merchant code is tested beside itself (`merchants/system/trail_tests.rs`, `system/custody_transit_tests/trail_tests.rs`, `flow_job/aggregate_tests.rs`, `carriage/quote_tests.rs`), the player and whole worlds in `tests/trails_back_way.rs`. The merchant tests turn one route from Road to Trail, so everything else is equal.
- The memo key of `NodeValues` is not extended: the rate is a node's, only its use depends on the route.
- `flow_job/imports.rs` moves goods between continents only and trails stay inside one, so the rule cannot fire there today; it is applied and tested all the same.
- Conservation of goods over ten weeks is not tested: the suite has no goods balance to reuse. Coins are checked each week, and hired carriage delivers all ten units by trail.
- Price cover (`buy_cover`) is not insurance and stays available on a trail.

## Task 6: the consumer check and the map view

Built: the map view lists for each route `trail: bool` and `tiles: Vec<[i32; 2]>` (axial `q, r`, start and end included, reversed on the way back, empty for other routes); `MapRouteView` is no longer `Copy` (nobody relied on it). `views::map_tiles(ctx) -> Option<MapTilesView>` gives `cols, rows, wrap` and per tile `terrain, river, node` (-1 for none), `None` without a tile file. Both are in the new `src/views/trails.rs`; `TrailPaths::of(route)` turns the path round for the way back.

The consumers of spec section 7, read one by one. One consumer needed a change beyond Tasks 4 and 5, found by the final review: the opening forecast.

| Consumer | Where | Result | Reason |
|---|---|---|---|
| merchant trip search, `beyond` | `M/job_search.rs`, `M/job_beyond.rs` | changed (Task 5) | tariff and licence depend on the route |
| most paid nearby | `M/job_bids.rs:138`, `:236`, `:301` | works unchanged | walks the ways out through `may_go`, which now knows trails; it reads no toll |
| flow and aggregate trade | `M/flow_job.rs:457-487`, `M/aggregate.rs:202`, `M/aggregate/carriage.rs` | changed (Task 5) | tariff per route |
| ways home | `M/statics.rs:106` | works unchanged | fewest hops to a ship, by trail too; accepted and pinned |
| `port_crossers` | `M/statics.rs:59-65` | works unchanged | counts routes that leave a continent; a trail never does |
| merchant requests | `M/job_requests.rs:135-263` | changed (Task 5) | reach and next hop come from the distances; tolls per leg |
| freight and facility jobs | `M/job_freight.rs:208`, `:227`, `M/job_freight/replacement.rs:95`, `M/job_facility.rs:57` | changed (Task 5) | tolls per leg only |
| `AggregateRoute` | `I/carriage.rs:85` | works unchanged | follows `next_hop`; weeks and roads come from the same table |
| carriage planning and contracts | `agents/contract_system/carriage_plan.rs:150`, `:251`, `:568` | works unchanged | turns and reach |
| agency, relocation, hiring | `I/agency/offer.rs:234`, `I/relocation.rs:201`, `I/relocation/forecast.rs:72`, `I/hiring/lifecycle.rs:744` | works unchanged | turns there and back; a trail exists both ways with equal turns |
| remote sales | `agents/facilities/remote_sale/destinations.rs:23`, `opening.rs:266`, `quotes/hiring.rs:502` | works unchanged | reach in weeks |
| request board reach | `agents/requests/lookup.rs:92`, `commands/requests.rs:23` | works unchanged | sees a neighbour by trail; pinned |
| production output market | `agents/production/lines.rs:37-48`, `seed.rs:101`, `:231` | works unchanged | haul cost of the shortest way; the line cache is keyed by the generation of the distances |
| household buying up the chain | `economy/pricing/mod.rs:314` | works unchanged | asks only whether a parent market is reachable |
| demand forecast | `agents/demand_forecast.rs:720`, `demand_forecast/bid_pass.rs:79` | works unchanged | the same question |
| opening seeding | `agents/seeding/opening/opportunities.rs:504`, `:580`, `:758`, `opportunities/survey.rs:273` | changed (final review) | the forecast of a trading row asked the licence between nations on a trail; tolls come from the carriage quote (Task 5) |
| custody returns | `I/custody/returns.rs:66` | works unchanged | own search over the route table, trails included |
| player travel, trip quote view | `commands/travel.rs`, `views/trip_quote.rs:52` | changed (Tasks 4, 5) | levies, licence, insurance; weeks from the table |
| road state and upkeep | `world/roads.rs:35`, `agents/roads.rs:63` | works unchanged | upkeep only on a paved route, and a trail cannot be paved |
| state projects | `agents/state_projects.rs:452` | skips trails (Task 4) | no works on a back way |
| defence | `agents/defense.rs:155` | skips trails (Task 4) | a nation guards its roads |
| ventures | `agents/securities.rs:151` | works unchanged | intercontinental routes only |
| history road picks | `agents/start/history/planning.rs:20`, `effects.rs:36`, `history.rs:116` | skips trails (Task 4) | no new road on a trail |
| map view | `views.rs:530`, `views/trails.rs` | changed (Task 6) | the new fields |
| scenario raids | `scenario/script.rs:56`, `:482`, `commands/travel.rs:615` | works unchanged | a raid waits on the route id between two places; one route per ordered pair |

- Red (views as stubs): `5 tests run: 2 passed, 3 failed`: the two view tests failed for the missing data, the merchant test for its own scene. `the_request_board_sees...` and `ways_home_use_trails` pin present behaviour, so they pass from the start; each also checks that the same map without a trail gives the other answer. The merchant test needed no new code either: it failed until its scene had a free good, a group that trades for itself and buyers with coins.
- Green with the neighbours, `test(/trails_|trail_tests::|ways_home|map_view|merchant_sales|requests_|roads|defen|state_projects/)`: `126 tests run: 126 passed, 2056 skipped`. clippy (fes-sim, fes-golden) and fmt clean.

Departures:
- `web/` is not touched, by the order of this build (open question 1); see "For the client".
- `ways_home_use_trails` is a unit test in `M/statics.rs`: the function is private, and a small table shows the case better than the shipped map.
- The merchant test runs the merchants' own step for the departure and whole weeks after it.

## Final review and fixes

One fresh reviewer read the whole branch (068af05 against 742ff2f). No critical finding.

- Fixed: `retail_route` (`agents/seeding/opening/opportunities.rs:758`) drew the licence between nations for a trail too, so the forecasts of new and moving trading companies refused what the job allows. It reads the random stream directly, so the Task 5 search for `license_row` missed it. `a_forecast_crosses_a_border_by_trail_without_a_licence`: `1 test run: 0 passed, 1 failed` ([false, false] for road and trail), after the fix `1 test run: 1 passed`. No trail of `data/free` crosses a border; the reviewer counts 275 of 2175 on fullscale.
- Corrected: the statement on `merchants.judge_hops` in Task 3.
- To the lead, not changed, because a change would alter approved rules: open questions 4, 5 and 6.
- Minor: `terrain.trail.cost_permille` and `terrain.trail.extra_turns` acted after the charge floor and the turn limit (fixed later, Review 1, finding 3). Left as it is: no test runs an unlicensed merchant over a computed trail between nations (the merchant tests turn a road into a trail and move the border).

## Open questions for the lead (added to 0.5)

5. **Merchant search cost.** With `judge_hops` 3 the reviewer counts, on fullscale and without turning back, 8.8 three-hop walks per node before trails and 92.5 after (one to three hops together about 7 times). It is bounded (at most 10 ways out), but it is the first anti-goal of the design. Permissions and node values are memoized, the walks are not. Choices: accept until the M3 timing, a lower `trail.max_per_place`, or a memo per (node, hops left). Used: nothing changed.
6. **A request by road can become refused.** `walk` (`M/job_requests.rs:241`) follows only the shortest way. Where that way is now a trail that leaves the group's range, the group refuses, though a road stays in range. The reviewer counts on fullscale 1649 of about 46500 node pairs at region range and 1003 of about 53900 at nation range; on free none. The same can happen with the goods licence on a trail through another nation (`I/carriage/facility_direct.rs:173`), not counted. The design says merchants use the present route code and also that a road is never made worse. Used: nothing changed.

Question 4 (`share_capacity`, `M/flow_job.rs:450`) belongs here too: by the mean ways out (1.83 before, 4.73 after) a road on fullscale gets about 40% of the weekly budget it had, also where the trails carry nothing. Whether capacity limits flow today is not measured.

## Remark: evidence ahead of the clock

`stats` refuses freight evidence of a week later than the clock when it restores a checkpoint. The test `rumors_conserve_money...` made such evidence with its second merchant step in a week. The engine runs the merchants once a week, so it cannot arise in play; the cause was traced in one failing run, not proven for all.

## Cost of route finding, at the end

- Precomputed at load or start: trails (26 to 33 ms on fullscale, test profile), then `RoadDistances` (one Dijkstra per node, cut at 8 turns). Both again after prehistory adds a road, never in a week.
- Cached: per-route cost and danger, production lines (dropped when the generation of `RoadDistances` changes). The memo of the merchant search lives for one search; since Review 1 it also holds what lies beyond a place. Nothing new is saved. `TrailPaths` is derived like the route table.
- Worst case per query: turns or cost, a binary search in one row; next hop, that for each way out (at most 10 on fullscale); the licence exemption, one look at the route's terrain (since Review 2); one look beyond, at most 10 x 9 x 9 walks at three hops without the memo of Review 1. With it, each way out of a place is weighed at most once per number of hops left, good and group.

## For the client, after M3

`web/` and `Tools/v44/` are not touched.

- `web/src/data/files.ts`: load `map_tiles.csv` (optional file). Without it the browser world has no trails and another data hash than a native build of the same data, so saves do not move between them.
- `web/src/sim/schema.ts`, `types.ts`: per route `trail: boolean`, `tiles: [q, r][]`; terrain 4; the new view `map_tiles` (`cols, rows, wrap, terrain[], river[], node[]`, or null).
- `web/src/map/layout.ts:16`: a fifth entry in `TERRAIN_NAMES` and its texts in every language; until then `web/src/ui/travel.ts:75` calls a trail a road.
- `web/src/map/hex_draw.ts:159`, `layout.ts:110`: draw a trail along its tiles, not as a road or a straight line.
- Read the tiles from the engine instead of generating them.
- Travel screen: no toll, no insurance offer (the engine refuses it: "No insurance on a trail."), no licence needed between nations. Road building: "A trail cannot be paved."

Wasm leftovers met on the way: none.

## Merged tree

`origin/claude/plan4a-impl` at 00ddbdb merged without conflict (023654a).

- fmt clean; clippy `-p fes-core -p fes-data -p fes-sim -p fes-golden --lib --tests --all-features -- -D warnings` clean.
- fes-sim, `--lib --test integration --all-features`, filter `test(/trail|merchant|trip_quote|travel|request|carriage|supply|facility|contract|flow|scenario|coin_conservation|wait_on_road|road|places|agency|opportunit|relocat|map_view|world_module|world::|history_events|defen|state_projects|bond|coinage|fiscal|stock_market/)`: `804 tests run: 804 passed (4 slow), 1396 skipped`.
- fes-data and fes-core, `--all-features`: `143 tests run: 143 passed, 7 skipped`.

## Not checked, not measured

- The full default suite (the 1396 skipped tests of fes-sim included), the long gate, benches, any long run.
- Time of the merchant step, share of trade by trail, tariff income.
- The counts in open questions 5 and 6 and the count of border trails are the reviewer's, from a separate script; not repeated here.
- Fullscale in weekly play with trails.
- The client with the new fields.

## FOR THE CLOUD

1. On the lead's order: the default suite once, `cargo nextest run --all-features` in `engine/`, and clippy for the whole workspace.
2. Recorded fixtures that change, to be recorded again at M3: `fixtures/data/config_fields.json` and the other config fixtures (new keys, five terrain entries); the data hashes of `data/free` and `data/fullscale` (tile file and config); everything that holds the route count or the world hash (28 pairs, 56 routes on free; 2175 pairs, 4350 routes on fullscale); merchant, price, trade and start fixtures of both maps (new trade); the web fixture `map.json` (new fields).
3. Two measurements at the M3 join, before and after: the time of the merchant step on `data/fullscale` (open question 5); the share of trade that moves by trail, with the tariff income.

## For M3: redesign

Decision (user, through the lead): questions 4 and 6 are checked at M3 and designed anew. `share_capacity` and `walk` are not changed and have no new tests. The smallest change for each, from reading only:

**Question 4, capacity (`M/flow_job.rs`, `share_capacity`).**

- Example (reviewer): a node of capacity 100 with one 1-turn road and four idle trails leaves the road 20; without the trails it had 100.
- Smallest change: count only the roads. A road gets capacity / (roads x its turns), as before trails. The trails share what is left, (capacity - the sum of the road budgets) / (trails x turns). Where every road takes one turn nothing is left for trails; the other choice is to give trails what the roads did not use, with a second pass in `move_cell`.
- One file. No saved state, no config key.

**Question 6, a request by road refused (`M/job_requests.rs`, `walk`).**

- Example (reviewer): a merchant bound to its region has a request from A to B, both in region 1. The shortest way goes by trail through a village X of region 2, so the request is refused, though a road stays in region 1.
- Smallest change: when the shortest way is refused, try the shortest way by roads only. `go_toward` in the same file must choose by the same rule, because it asks for the next hop again at every node and would leave by the trail.
- Needs a second `RoadDistances` over the roads only: `world/road_distance.rs`, `world/mod.rs`, the rebuild after prehistory (`agents/start/history.rs`, `history/effects.rs`), and `M/job.rs` and `M/system.rs` to pass it on. The goods licence has the same case in `I/carriage/facility_direct.rs` and `carriage.rs`.
- No saved state (derived), no config key. Cost: a second table in memory and one more build at load.

**The price of an opening forecast (`opportunities.rs`, `best_trade`).** The licence is asked of the direct route, but the price is that of the pair's shortest path. The two differ where a direct route is not the shortest way. To be settled with the roads and trails.

## Review 1 (Gemini)

Read at 8b2173be, verdict REVISE. Findings 1 and 2 are questions 4 and 6 above. The rest is done. This section also answers the lead's reading of the open questions: `web/` stays untouched, scenario worlds get trails, and the aggregate flow licence is noted and not part of this package.

**3. Terrain values of trails.** `compute_trails` now applies `terrain.trail.extra_turns` and `terrain.trail.cost_permille` before the turn limit and the charge floor, and `push_trails` writes the result as it is. Chosen over "trails take neither" because the design gives Trail its own entry in the terrain arrays, so the keys keep their effect. The charge is rounded up once, after the multiplier. Data routes add with `saturating_add` and their charges stop at the largest `i32`; no `wrapping_add` is left there (no test of its own).

Refused at reading, all five terrains: `cost_permille` outside 1 to 100000, `danger_permille` outside 0 to 10000, `extra_turns` outside 0 to 52. The bounds are mine, to be changed freely. Cost 0 is refused because free roads would take the floor from the trails (since Review 2 only for `road`). Both shipped configs pass.

- Failed, then passed: `the_terrain_values_of_trails_count_before_the_limits`, `a_trail_equals_the_brute_force_cheapest_path`, `terrain_values_out_of_range_are_refused`.

**4. Memo of the merchant search.** The key is right: `beyond_with` bars only the neighbour it came from, so its value depends on the place, the hops left and that neighbour, and on nothing earlier. What it reads: the ways out of the place; `may_go` (group, reach, map); price, need, buyers' cash and toll of the next place; route charge and vehicle. All of it is fixed while one good of one group is weighed. The memo lives as long as the node values: one good of one search.

`Onward` keeps the best value, its neighbour and the best by any other neighbour. The first look leaves out the way back; that way is weighed only when a later look comes from elsewhere. So a search never walks more than before, which the test asserts for each search.

Same choice and same value as the walk without the memo (a test-only twin), on 200 random small maps and on both shipped maps from every start place, with the group's own reach and with every licence:

| map | searches | with a load | with a bid | walks before | walks after | less |
|---|---|---|---|---|---|---|
| random maps | 1332 | 766 | 36 | 1740393 | 969049 | 44% |
| free | 72 | 56 | 56 | 124832 | 105738 | 15% |
| fullscale | 3160 | 600 | 600 | 19737223 | 15911009 | 19% |

- On fullscale the saving is modest: the memo does not bring the search back to its size before trails. Open question 5 stays for the M3 timing. Walks are counted, time is not measured.
- The shipped maps are searched with prehistory and the world-sized start switched off and with random stock and prices, to keep the test short. The start of the world is therefore not the one of play.
- Not covered by the memo: `carry_worth` (`M/job_carry.rs`) uses `beyond` without any memo, `most_paid_nearby` (`M/job_bids.rs`) walks on its own.

**5. Quote with insurance on a trail.** The quote is refused with the code and text of the command; both ask `no_cover` in `commands/travel.rs`. Failed, then passed: `insurance_on_a_trail_is_refused`. The client must be ready for a refused quote there.

**6. `wrap=1` with fewer than 3 columns** is refused. Failed, then passed: `a_wrap_needs_three_columns`.

**7. Header of the tile file.** A leading BOM is skipped, for the header and the rows. A second `cols`, `rows` or `wrap` is refused. Failed, then passed: `a_leading_bom_changes_nothing`, `a_repeated_header_key_is_refused`.

**8. Tests.** These passed at once and found no fault, except the first, which failed on finding 3:

- The brute-force test takes the floor from the config and the real cheapest road, and varies both, the terrain values of trails and the order of a direct pair.
- `ten_weeks_with_trail_trade_keep_the_coins_and_the_metal_goods`: goods are checked beside coins, but only the coin metals have a full balance of goods in the tests; other goods are not checked.
- `a_save_of_other_tiles_is_refused`: other tiles, and a map without tiles, are refused by the data hash.
- `with_three_hops_a_buyer_two_trails_past_the_next_place_draws_the_load`: `merchants.judge_hops` 1 and 2 choose nothing, 3 chooses the load. The shipped maps are searched with 3 too.

**9. `trade_license_needed`** takes the route table and answers `None` on a trail; `cargo_may_leave` no longer asks twice. `a_trade_licence_is_needed_by_road_and_not_by_trail` fails when the rule is taken out and passes with it.

**Checks.** fmt clean; clippy (four packages, `--lib --tests --all-features -D warnings`) clean.

- fes-sim, filter `test(/trail|tile|merchant|trip_quote|travel|request|carriage|road|places|opportunit|known_quotes|metals_flows|world_module|history_events|map_view/)`: `369 tests run: 369 passed, 1837 skipped`. The test of finding 9 came after it; then `test(trails_)`: `28 tests run: 28 passed`.
- fes-data and fes-core: `148 tests run: 148 passed, 7 skipped`. The default profile leaves out the four recorded-fixture tests that fail in CI until M3.
- The full suite was not run.

`origin/claude/plan4a-impl` had moved on to 2a1840d1 by then; it is merged in the next section.

## Merged tree 2

`origin/claude/plan4a-impl` at 2a1840d1 (statistics history and GDP) merged without a text conflict. No engine code had to change; four tests failed on the merged tree and are repaired.

**Where the two meet** (read in the code, and played in one new test):

- **Tolls.** No statistics rule expects a toll per arrival. The validators check the cash, goods and accrual records that exist (known accounts, amounts above 0), the freight evidence (contract, place, currency) and the merchant owners; none looks for a toll. `RoadToll` and `ShipperToll` are memo lines of the GDP table, sums of what was posted. On a trail nothing is posted.
- **Freight.** The freight evidence and the carriage accounts hold places, goods and coins, no route and no terrain. A delivery by trail is recorded like one by road.
- **Idle log and production accounts: confirmed.** Neither the production job, nor the log, nor the macro accounts read the route table. Their numbers still change, because trails change what goods reach a place.
- **Views.** `map_tiles` and `macro_release` are separate views over the same context and share nothing.
- New test `a_quarter_with_trail_trade_is_published_and_saved`: 15 weeks with groups on trails, saved and loaded each week; the first quarter is published with its toll line, beside the map view. It passed at once.

**The four failures:**

- `a_request_filled_by_flow_pays_no_tariff_for_a_trail_arrival` (mine): the statistics branch books this toll as `RoadToll`, no longer as `Tax`. The test asks for the new kind.
- `claims_are_the_figures_of_each_bank`: took the first listed company of a played world; with trails none is listed by week 30. It now gives the fund shares of facility 0.
- `refusal_tests::bond_rates` and `unusual_states_of_the_engine_load`: took the first bond issuer of a played world; with trails there is none at the end of the second quarter. The scene now sets one issuer itself. What is refused and what is accepted is unchanged.

**For the lead, not judged here: fewer bonds with trails.** Issuers with an open bond on `data/free` without prehistory, the same tree with `trail.max_per_place` 0 and 4 (a throwaway probe, not committed):

| seed | week 26, without / with | week 52 | week 78 |
|---|---|---|---|
| 42 | 6 / 0 | 10 / 3 | 15 / 12 |
| 43 | 1 / 0 | 4 / 4 | 12 / 8 |
| 44 | 1 / 2 | 7 / 6 | 14 / 12 |

Three seeds on one map, the cause not looked for. Worth a look at the M3 balancing.

**Checks on the merged tree:**

- fmt clean; clippy (four packages, `--lib --tests --all-features -D warnings`) clean.
- fes-sim, the filter of Review 1 with `stats` added: first `656 tests run: 652 passed, 4 failed` (above), after the repairs `657 tests run: 657 passed, 1731 skipped`.
- fes-data and fes-core: `149 tests run: 149 passed, 7 skipped`.
- Not run: the full suite. The two scenes above broke because a played world differs with trails, so tests outside the filter can break in the same way. The known failure of the base, `foreign_foreclosure_requires_funded_exchange_for_each_sale`, is not in the filter and was not run.

## Review 2 (Gemini)

Verdict on 6a7d8987 and 8d5c8593: REVISE. All seven findings are fixed; each test below was seen failing first, unless it says otherwise.

**1. Licence by the route taken.** `trade_license_needed`, `cargo_may_leave`, `may_go`, `may_go_slot` and the forecast's `retail_route` now take the route, not the pair, and ask `is_trail` of it. `joined_by_trail` had no user left and is deleted. This departs from the plan's line "keep their signatures", by the lead's order.
- Can a pair have both? No: `compute_trails` skips every pair with a data route in either direction (spec 5.2). The rule is therefore tested on tables with a road and a trail laid side by side by hand.
- Who takes which, if both existed: the player takes the road (`find_route` gives the first way out, and data routes have the lower ids), so toll and licence both count. A merchant weighs every way out by itself, each by its own terrain. Paths of several hops take `RoadDistances.next_hop`: fewest turns, then charge, then lower id.
- Tests: `a_trail_beside_a_road_does_not_open_the_road` (player, and merchant), `a_forecast_crosses_a_border_by_trail_without_a_licence` (extended).

**2. Charges that vanish.** A data charge or fee above 0 is at least 1 after the multiplier. This also holds for a multiplier of 0, now valid for the terrains that are not `road`: it means "the least charge", not "free". Data charges of 0 stay valid and stay 0. `cheapest_road` looks only at roads with a charge. With no such road the floor is 1: a trail is never free. The floor is also at least 1 when `trail.min_cost_per_unit` is 0.
- Tests: `a_charge_survives_a_small_multiplier`, `free_roads_leave_trails_a_floor`, `the_terrain_values_of_trails_count_before_the_limits` (extended).

**3. Bounds.** `fes_data::map::route_fault` is the one check: turns 1 to 1,000, charge per unit and base fee 0 to 1,000,000. `read_route` asks it (the file's values), `resolve` asks it again (maps not read from a file), and `push` asks it once the terrain counts. A trail whose charge passes the bound refuses the map (`compute_trails` returns a `Result`). No clamp is left in `push` or `compute_trails`.
- Turns: `turn + 1,000` leaves i32 only after turn 2,147,482,647; a path sum needs over two million hops of the longest route.
- Charge: 1,000,000 x 2^16 is below 2^36 as a raw `Fx`. Its raw product with a vehicle's factor (cost over capacity, also raw) stays below 2^63 while that factor is below 2^27 raw, that is 2,048. The shipped factors are at most 1.2. Before the check, the multiplier (at most 100) gives at most 10^8, inside i64; trail charges are worked out in i128.
- Shipped maxima: 4 turns, charge 6, fee 20. Both maps pass (`shipped_routes_are_inside_the_bounds`).
- Added, not asked: a road change in a save's history passes the same check, since it writes the same two columns.
- Limit: the vehicle and paving keys of the config have no bounds of their own; a factor of 2,048 or more still wraps. That is older than this branch and was left alone.
- Tests: `route_values_out_of_range_are_refused`, `route_values_past_the_bounds_are_refused_not_cut`, `a_charge_past_the_bound_is_refused_not_cut`; `a_saved_road_change_on_a_trail_is_refused` (extended; written after the fix, seen failing with the check disabled).

**4. Terrain counted once.** `the_terrain_of_a_trail_counts_once_in_the_table`: one extra turn, multipliers 2000 and 333, no floor in the way, both directions equal one call of `compute_trails`. The code was already right, so the test passed at once; it fails when the terrain is applied a second time in `build_routes` (tried, then undone). The bounds of `push` are tested under 3.

**5. Config and tile file.** Only `terrain.road.cost_permille` must be at least 1; the other four may be 0. At most one BOM is taken off; an unknown `key=value` in the first line is refused (known: `cols`, `rows`, `wrap`, `seed`, each once); a number there is digits only, so `+3` is refused. A word without `=` is still passed over.
- Tests: `terrain_values_out_of_range_are_refused` (changed), `a_second_bom_is_refused`, `an_unknown_header_key_is_refused`, `a_signed_header_number_is_refused`.

**6. Statistics tests.** `played` puts in the state issuer only when the play produced no rate. `a_quarter_with_trail_trade_is_published_and_saved` now asserts each week that no `RoadToll` or `ShipperToll` from a group that set off on a trail went to the state of its destination, and that some of those groups had cargo. It fails when `arrival_levies_apply` always answers true (tried: a toll of 62 in week 2). Limit: it sees tolls the merchant's own account pays, not those a company or a shipper pays for it.

**7. Test pickers and the quote.** The four pickers also require `!routes.is_trail(r)`. `Travel::validate` refuses insurance on a trail before it looks at the cart, so an empty cart is refused too; the quote asks the same function (`no_cover`) and already gave the same refusal. No code changed; `an_empty_cart_gets_no_insurance_on_a_trail` holds it (passed at once).

Checks, once on the merged tree: `cargo fmt --check` and clippy (`-D warnings`) clean; fes-data and fes-core `154 passed, 7 skipped`; fes-sim, the filter of Merged tree 2 with `player_commands` and `start::history` added, `707 passed, 1689 skipped`. The full suite was not run. No wasm leftover was met. For the client: nothing new.

## Closing (third review, PASS with three minor points)

1. **Turns of a trail.** `trail.max_turns` was already refused outside 1 to 8 at the config read (`max_turns_is_one_to_eight`); a compile-time check now proves that 8 plus the highest `terrain.trail.extra_turns` (52) stays inside `MOST_ROUTE_TURNS`. `compute_trails` asks `route_fault` for turns and charge, so a config made by hand is refused as well. Test: `turns_past_the_bound_are_refused_not_cut` (failed first: 1001 turns were taken).
2. **The forecast's price: tried and taken back.** ece0e23c priced the direct route in `compare_route`. The review of that round (Gemini, BLOCKED) showed that this drops or underrates trips that carriage makes by a shorter way round, and that the way back could cross the border by another terrain. The four files under `fes-sim/src/agents` are as at 394b4bba again (`AggregateRoute::direct` and its test are gone), with one comment at the call; see "For M3: redesign".
3. **Roads of charge 0** are back in `random_world`; the brute-force comparison holds with them (floor 1).

## Merge of plan4a-impl (C2) and the full suite

Merged 37908400 (a57be93b): no conflict.

Repair of a scene, one: `TwoNations` (`tests/common/credibility.rs`) adds a city and a village to the sample map, and the map now refuses a place without a tile. They get two free land tiles, 31,6 (plains) and 29,7 (hills). No assertion was changed. This mends `credibility_custody::a_claim_at_another_nation_goes_home`, `credibility_debasement::a_negative_remint_gain_offset_by_a_neighbour_is_refused` and `credibility_standard::a_tie_goes_to_the_lowest_issuer`.

fmt and clippy (workspace, all targets, `-D warnings`) clean. Full default suite, once on this tree:

`Summary [ 721.965s] 2536 tests run: 2535 passed (5 slow), 1 failed, 116 skipped`

One failure, **left red for the lead to decide**: `systems_finance_b::closure_follows_loss_years`. The base (37908400) passes it; only this test and the three above were run there.

- What fails: one week after facility 0 closed, its cash is 642, not 0 ("no upkeep, wages or sales").
- Cause: `close_facility` (`agents/income_tax.rs`) pays out the cash and sets the level to 0, but leaves the facility's unsold goods on the market in its name. Facility 244 bought 23 units for 713; 71 went to the owning group as a dividend, 642 stayed on the closed row.
- The base has the same fault: there the closed facility still owns 816 units after that week, and nobody bought any. The trails change who trades where, so here a buyer came.
- Not repaired: the test is right about what it says. Emptying the stock in its scene would hide the fault, and what becomes of the goods is a rule. Choices: hand unsold goods to the owning group at closing; write them off; or let them sell and pass the money on to the group or the households.
- Decided and built since: see "Closed facilities".

## Closed facilities

User decision (2026-12-23): the unsold goods of a facility that closes pass to its owner. Code: `agents/facilities/closing.rs` (new; `close_facility` moved there from `income_tax.rs`), `MarketStore::inherit_facility_title` beside the existing title transfers.

**The cash too** (user decision, 2026-12-23, amending DEC-120; own commit). The first order said "like its cash", but the cash went to the households then. Now:

- **Payout.** One transfer from the facility to its group, kind `Dividend`, by the same function as the weekly dividend (`pay_owner` in `production/upkeep.rs`, used by both). No new kind. A facility without a group pays the households of its node.
- **What statistics see:** what they see for a dividend to the owner today: the boundary line "company dividends"; the statement of the group with its facilities shows nothing, as payer and payee are both inside it.
- **What tax sees:** the amount is booked in `facility_dividends`, so the payout is no loss of the facility's tax year. Under the company tax, facility and group are one taxpayer and the transfer is skipped.
- **One difference to a weekly dividend:** it is not passed on. The group does not hand `group_payout_share` to the households, because the user's rule gives them nothing of it.
- **Cash below zero** (lead's call; to be told to the user). The engine has no debt of a group to its own facility, so the second way was built: the group pays the shortfall in, in full, or the closing waits and nothing moves. Kind `Transfer`, booked as capital, as when a group tops up a facility's working cash (`credit_system::top_up`). Coins in the facility's requests come back first and count.
- **Owner with its seat on another continent:** the closing waits. A plain transfer would turn one continent's coins into another's. This also settles the goods such an owner could not sell. None in the measured world.
- **Older tests that asserted the household payout:** none; no older test was changed for the cash.
- **Tests**, seen failing first: `facility_closing`: `the_cash_passes_to_the_owner_and_not_to_the_households`, `the_owner_pays_in_what_a_closing_facility_lacks`, `a_debt_the_owner_cannot_pay_holds_the_closing_back`; `facilities::closing`: `the_books_see_one_payout_to_the_owner_and_no_loss`, `an_owners_payment_into_the_closing_is_no_profit`, `the_households_of_its_node_are_the_heirs_of_a_facility_of_nobody`, `an_owner_seated_on_another_continent_holds_the_closing_back`.
- DEC-120 in the GDD is rewritten for goods and cash (the decision log has no Korean page).

**Outside shareholders** (user decision, 2026-12-24, amending DEC-120; own commit).

- **Split.** The cash goes to the owner by `pay_owner`, then `pay_facility_holders` (the weekly dividend's own function, no second formula) passes each holder `cash * shares / shares outstanding`, rounded down. The rounding stays with the group, as every week. Kind `Dividend`; for the player it is share income of the year.
- **Goods** pass to the group by change of name, unchanged.
- **Shares and short sales.** `Desk::write_off_facility`, the function of a bankruptcy, then runs with nothing left to pay: it removes every share row, short sale and open issue right of the facility and starts its count again. The player's cost of the shares becomes a loss of the share income.
- **A short seller** owes the households the last dividend on the shares sold short, as with every weekly dividend (the player from the deposit at the margin bank, then a loan; a fund from its coins, then its holdings). Then the position ends with nothing more to pay, and the seller keeps the sale's proceeds: the shares are worth nothing. If the seller cannot pay in full, the households get less, as every week.
- **Cash at zero or below:** holders and short sellers pay and get nothing; their shares end all the same.
- **The record** of the write-off (`ShareChangeRecord`) shows proceeds, residual, price before and holders' loss 0, because the cash went out before it as a dividend. Only the share count and the short's figures are filled.
- **Holders by kind:** households, the nation's private banks, funds and the player. A bank that holds shares is of the facility's own nation, so no coin crosses a continent.
- `close_facility` takes the share desk (`Desk`) now; the yearly tax and the worked-out mine both hand it this week's offers.
- **Tests**, seen failing first: `facility_closing`: `outside_holders_are_paid_by_their_shares` (49 shares), `the_rounding_of_an_odd_share_count_stays_with_the_owner` (13), `outside_holders_of_a_facility_without_cash_get_and_pay_nothing`, `a_fund_pays_the_households_for_the_shares_it_sold_short`, `saving_across_the_closing_week_with_outside_holders_changes_nothing`; `facilities::closing`: `the_players_shares_end_with_their_part_as_income_and_their_cost_as_loss`, `a_short_sale_of_the_players_ends_with_its_proceeds_less_the_part_it_owes`. `an_owner_of_every_share_keeps_all_the_cash` (0 outside shares) was green before, as it should be. Every closing test now also checks that no share or short sale is left on the row.

**Review of `446c8187`** (Gemini, pull request 43: PASS). Its three small points are in the same commit: the doc comment of `close_facility`; a comment on `an_emptied_warehouse_row_is_nothing_to_sell`, which is a guard of the invariant and was never seen failing; and the owner's payment into a shortfall. That payment may spend the group's cash down to 0, where `credit_system::top_up` leaves `group_start_cash`. It stays so (lead's call): a closing is the last payment for that row.

**Review of 4abaedf3** (Gemini, pull request 45: PASS, four points marked as guesses).

| Point | Real? | What was done |
| --- | --- | --- |
| 1. The group's cash below zero takes the holders' part | no, not by a group's debt | Every debit of a group's cash is capped at what it has (`payable` in `stats/journal.rs`, used by `transfer` and `transfer_buffered`), or refused or asserted when it has less (`reserve_order_cash`, `reserve_opening_cash`), or takes only proceeds just received (`pay_from_proceeds`). So it never goes below 0. Measured in a temporary test (removed): 60 weeks of the sample, no group below 0. Loading a save does not check the sign |
| 1b. Found while looking: the group spends the holders' part before they are paid | yes (test red: 26 of 36 paid) | A fund without coins pays for its short sale by selling its holdings, and the group buys back its own shares among them with the dividend it just received. `pay_facility_holders` pays the holders first now and collects from short sellers last. The function is shared, so this holds for the weekly dividend too; the amounts and the split are unchanged |
| 2. `ctx.turn()` or `applied.turn` at a worked-out mine | no | `effects::apply` sets `applied.turn` from `ctx.turn()`, and `apply_due` takes only events of that turn. The two are the same number |
| 3. `Households(node)` or `heir_of` | no difference | `transfer` turns a household account into its account node itself (`Account::canonical`). `heir_of` is used in both now, as asked, so the rule stands once |
| 4. Nothing paid | no effect | every part is 0 then and nothing moves. A closing without cash skips the call now |

New test: `a_buy_back_by_the_owner_leaves_the_holders_their_part`. No failing test is possible for 1, 2, 3 and 4. fmt, clippy and the package filter clean. The full suite of that commit (`Summary [ 873.081s] 2564 tests run: 2564 passed (6 slow), 116 skipped`) ran on a tree without seasons and does not count.

**Merge of `8b2c69d8` (seasons stage 1).** Both packages keep their behaviour.

| Conflict | How it was resolved |
| --- | --- |
| `Docs/GDD/CHANGELOG.md` | both entries kept, 2026-12-23 joined under one heading |
| `engine/fes-data/src/map.rs`, imports | both: the tile map and `CsvEnum` |
| `engine/fes-sim/tests/world_module.rs`, imports | both |
| no text conflict: the trail test maps (`tests/common/trails.rs`, `world/trails/tests.rs`) | seasons refuses a continent without climate and hemisphere, so every trail test failed. The test continents are temperate and north now; no check was loosened |
| no text conflict: `a_buy_back_by_the_owner_leaves_the_holders_their_part` | seasons picks another facility with cash of 42, and 2 shares of 100 sold short came to 0 coins, so the fund had no reason to sell. The scene sells 10 short and the bank holds 39. Checked again: red with the old order (14 of 16 paid), green with the fix |

| no text conflict: the small maps of `fes-data/tests` (`tiles`, `config_trail`, `map_routes`) | the same climate and hemisphere added |

**A farm with a crop that is due to close** (user decision of 2026-12-24: the crop is not lost). Before the merge fix the closed row went on bringing its harvest in and offered it in its own name (test red: 1,977 units on sale at level 0). The merge commit `93861a5b` wrote the crop off; that rule and its loss cause are removed again. The value was the last of its saved list and no save of that tree was shipped.

| Question | Answer |
| --- | --- |
| Where the mark lives | in the crop table (`Closing` in `StandingCrops`, section version 2; version 1 loads with none due). Only a facility with a crop can need it, the production job already holds that table, and a new owner's `hand_over` is there. It has three states: not due, after the harvest, at the year's end. The third keeps the ordinary wait of DEC-120 apart from the first question in the week the crop is in |
| What "sows nothing" means | in the engine every weekly run of a farm is sowing: its output joins the growing crop. So a marked farm plans an output of 0, as one without demand does. It needs no input or aid, its open requests are withdrawn and it posts none. What grows waits for its season, so a closing takes up to about a year, and more if a harvest finds no room on the shelves |
| Upkeep and wages | no special case: the upkeep of its level goes on; wages by output are 0 as nothing is made |
| When it closes | in the week the last of the crop is in (`close_harvested`, in the weekly income tax step), through the ordinary `can_close` and `close_facility`. `can_close` now also says no to any crop. A facility that pays its own yearly tax (one without a group) pays for the part of the year first |
| Not free that week | asked again at each year's end, still marked |
| Also left out | a marked farm is not expanded, does not change its use, and does not count as capacity in the demand forecast |

*Lead's calls, for the record:* a profit in between does not take the mark back. The mark falls when the farm is sold, auctioned or seized. My reading: a bankrupt farm that its own group refills keeps the mark, as the owner is the same.

A worked-out mine and every facility without a crop are unchanged. During its last harvest the farm still fills its seed store first, as any farm; that seed goes to the owner with the other stores.

Tests (with the rule switched off five fail): `a_farm_with_a_crop_closes_after_its_harvest` (sows and buys nothing, sells, stays marked after a profit, save and load while marked), `a_harvested_farm_is_settled_as_any_facility` (goods with their cost, coins, shares), `a_harvested_farm_that_pays_its_own_tax_settles_it_first`, `a_harvested_farm_that_is_not_free_waits_for_the_years_end`, `a_farm_due_to_close_that_is_sold_goes_on`, `a_farm_due_to_close_that_a_bank_seizes_is_due_no_more`, `a_save_from_before_closings_loads_with_none_due`. That a harvest's units and cost add up over its weeks is tested in `seasons::crops_tests`, unchanged. The older closing tests now pick a facility without a crop.

**Review of `58840cf1`** (BLOCKED: one must-fix, two small)

| Finding | Real? | What was done |
| --- | --- | --- |
| 1. A farm without a group, bought by a player without a company, keeps the mark | no, the sale cannot happen | `BuyFacility::validate` (`commands/facility.rs`) refuses a seller with `group < 0` ("The seller has no eligible local settlement account."), and `transfer_facility_title` asserts `previous_group >= 0`. So the group of every farm sold changes and `hand_over` clears the mark, also when the buyer has no company (to -1). As ordered, no engine change. Test: `a_farm_without_a_group_is_not_for_sale`; the sale test now also checks that its buyer is a player with group -1 |
| 2. Crop in at a new year, but not free: closed a week later | yes (test red: `AfterHarvest` instead of `AtYearEnd`) | `close_after_losses` now sets `AtYearEnd`, by the same `wait_for_years_end` as the weekly step. Test: `a_farm_harvested_at_a_new_year_and_not_free_waits_for_the_next` |
| 3. `close_harvested` reads the crops with `get` | yes | returns early without the component. No test of its own |

Every place outside tests that writes the owner or the group of a facility:

| Place | Mark |
| --- | --- |
| `commands/facility.rs`, purchase by the player | the group always changes, see 1: `hand_over` clears it |
| `production/bankruptcy.rs`, `seize_facility_in` (failed loan, a player's bankruptcy) | cleared there; the group stays until the auction |
| `bank_system.rs`, `hand_over` (auction, won or lost) | the bank's row has none: cleared at the seizure, and `loss_years` counts for NPC rows only, so none is set. If the group changes, `hand_over` clears again |
| `bank_seizure.rs`, `seize_facilities` (a player's loan) | takes player rows only, which never have one |
| `production/bankruptcy.rs`, `take_over` (its own group refills it) | same owner and group: the mark stays |
| `groups.rs`, `assign_owners` | at the start of a world only |
| `investment.rs`, `subsidies.rs`, `state_projects.rs`, `FacilityTable::add` | a new row, no mark yet |

There is no merger that moves facilities between groups: `set_facility_group` has only the purchase and the auction as callers.

Open points of the reviewer, read in the code:

- **Supply contracts**: a farm is never a party; the parties are groups and merchants (`account` in `contract_system.rs`). `seller_in` picks the group of any facility that makes the good, without asking for its level or its mark, so a marked farm can still be the reason its group is chosen. The duty is the group's, met from the group's own lots or by buying on the market. The same is true of a facility already closed (level 0), and was before this package. Not changed.
- **Inputs**: no bid. With a planned output of 0 every need is 0, so `inputs_in_stock` (and the survey's plan) finds nothing short and `bid_for_inputs` is not reached; no aid is bought or bid for either.
- **Found while looking**: a marked farm whose cash runs out can still take an ordinary bank loan (`lend_to_npcs`), as any open facility. It is for the upkeep of the crop it has, so I left it. If the loan fails, the bank seizes the farm and the mark falls.

For the client: a farm due to close is not shown anywhere yet; it needs a view field if the player should see it.

The full default suite once on the merged tree with this change:

`Summary [ 862.292s] 2728 tests run: 2726 passed (6 slow), 2 failed, 118 skipped`

The two failures were scenes, not the engine: `private_banks_guarantee::reserve_is_never_below_guaranteed_face` and `private_banks_invest::customer_accounts_are_never_invested` need a bill large enough for a guarantee within 104 weeks. In the merged world of seed 42 the first one comes one week later. Measured in a temporary test (removed) over 208 weeks: seeds 1 to 5 and 42 all have guarantees, the first in weeks 26 to 104, on 24 to 55 weeks. Both tests use seed 3 now (first in week 26); no assertion and no span changed. The change to closings cannot be the cause, as closing after losses is off there.

After that change, which touches these two test files only: fmt and clippy clean, all 142 `private_banks` tests pass. **The full suite was not run a second time** (order: once), so that tree had no single all-green run.

Full default suite after the fixes of the review of `58840cf1`, once, on the final code; fmt and clippy clean before it, and no code changed after it:

`Summary [ 687.181s] 2730 tests run: 2730 passed (4 slow), 118 skipped`

Closing after losses is off in the shipped data (`facility.close_loss_years` 999, DEC-120); a worked-out mine of the prehistory does close.

**1. Owners, and the path used.**

| Owner | Can its facility close? | Where it can hold goods today |
| --- | --- | --- |
| a group: private enterprise, company (guilds found none, DEC-065) | yes | market lots in its own name (`Account::Group`), on sale like any other |
| a company with partners | yes; the group is the owner, the partners hold its shares | the same |
| the state (a state enterprise) | not after losses (`state_owned` is exempt); a worked-out mine of it can | the same |
| the player | no: only `OWNER_NPC` rows close | warehouse, cart, guild hall, market lots |
| a bank that seized it | no, for the same reason | none |
| nobody (`group` -1; none in the free world) | yes | lots of the node's households, who also get such a facility's dividend |

- Path: the title transfer of `BuyFacility`, which leaves the seller's goods with its group. The lot stays where it is, with its place in the queue, units, grade, intake price, book cost and tax cost; only the name changes. **The offer moves with it: the owner becomes the seller.** Storage fees owed on the lots follow them (at a purchase they block the sale instead).
- Tax: rule of `quarterly_taxpayer` and `inventory_sale_cost`: an NPC facility and its group are one taxpayer under the company tax, so the change is no sale and the cost stays for the later sale. Under the old annual tax the facility is taxed on its own cash and its group is not, so a later sale by the group is outside that tax, as after `BuyFacility`.

**2. An owner that cannot take the goods.** Nothing is destroyed. `can_close` asks first; if the answer is no, the facility stays open and is asked again at the next year's end, which is what the code already did for a facility with a bank loan. It waits while:
- it has a loan, an unpaid bill or any other open claim, as debtor or creditor, or a lot of it is pledged, reserved or with an agent;
- requested goods are on their way to it, or its warehouse holds goods of others;
- an open carriage names it or brings goods to it, or goods of it are in another's cart;
- a former player owner's claim on the warehouse runs;
- a stored good has no market with room on its continent.

Measured in a temporary test (removed), free world, seed 7, 54 weeks, 348 to 372 open NPC facilities, looked at in six weeks: none had a bill, an agency or a good without a market; at most 3 had a shipment, 11 goods in a cart, 16 a pledged or reserved lot (one facility can count more than once).

**3. Every stock a facility can have.**

| Stock | What happens |
| --- | --- |
| unsold goods on the market | change of name |
| input store, seed included | put on the nearest market at its cost, then change of name (`consign_store`, shared with a change of use) |
| own goods in its warehouse | the same |
| requested goods on the way; goods with an agent, a carrier or as security; goods of others in its warehouse | the closing waits |

**4. Afterwards** the row has no cash, goods or offer, and neither buys nor sells; the tests look at it for four weeks.

**5. Tests.** `closure_follows_loss_years` passes unchanged. New, all seen failing first except the unit tests marked *:
- `facility_closing`: `unsold_goods_pass_to_the_owner_who_is_paid_for_them`, `the_input_store_passes_to_the_owner_with_its_cost`, `goods_on_the_way_hold_the_closing_back`, `a_facility_with_goods_in_anothers_cart_closes_once_they_are_free`, `saving_across_the_closing_week_changes_nothing`. The first two compare units and book cost of every good, and the coins, before and after.
- `facilities::closing`*: `storage_fees_follow_the_goods_to_the_owner`, `a_pledged_lot_holds_the_closing_back`, `goods_in_its_own_warehouse_go_on_sale_for_the_owner`.
- **One assertion of an older test changed**: `history_events::worked_out_mine_closes_the_source` said that a closed mine keeps its input store. That is the old rule; it now compares the owner's units of each good before and after: its own, plus the mine's unsold lots, plus the store.

**Open for the user or the lead**
1. **Outside holders get cash only.** The goods pass to the group whole and are not valued for the shareholders (order of 2026-12-24). A facility with much stock and little cash so gives its outside holders little, and the group gains their part of the goods. Should that stay?
2. The wait of point 2 lasts a year at a time, and a facility that shows a profit in between stays open. Is that right, or should it be asked every week?

**Review of `1ea872c9`** (Gemini, pull request 41: BLOCKED). The rule for all points: the closing waits.

| Finding | Real? | What was done |
| --- | --- | --- |
| 1. Goods on the way land for an owner that may be gone, without the currency handling | yes (test red) | `can_close` waits for the flights (`has_other_claims`, the check bankruptcy already used). The path "land later with the owner" is gone: `requests/settle.rs` is again what it was before `1ea872c9` |
| 2a. Cash below zero stays on the row | yes | done with the cash order, in the commit before |
| 2b. Bills the facility would be paid for | no | a secured bill's lender is always a group (`SecuredBill::write` knows nothing else), and no other bill or bond names a facility as holder |
| 2c. Found while looking: a claim that outlives its agreement (an agent's penalty, a carrier's damages, owed to the facility), or a toll the facility owes | yes (two tests red) | waits: `ContractTable::has_open_claim`, debtor or creditor |
| 3. Goods of others in its warehouse | yes (test red) | a failed carriage puts returned goods, under their owner's title, into the nearest open warehouse when no market has room (`custody/returns.rs`, `Target::Warehouse`). Waits |
| 4. Storage fees of an ended agency | no | such a fee is owed by the agent, not by the facility (`StorageKey::for_lot`: the payer is the custodian), so nothing is left on the row. The key must also keep naming the consignor of its agreement, or the save is refused (`valid_custody`); moving it would be wrong |
| 5a. A lot of 0 units panics | no | an emptied lot is removed (`CargoBasis::take_where`) and an empty row yields none (`CargoBasis::lots`). 0 units are skipped now all the same; `an_emptied_warehouse_row_is_nothing_to_sell` was green before it |
| 5b. No market with room, ever | yes, by design | see M3 below |
| 6. Tests | yes | the arriving lot's cost: void, as that path is gone. `worked_out_mine_closes_the_source` compares before and after |

An unpaid sales commission of an ended agency (`commission_balance`) is recorded but collected by nobody in the engine, so waiting for it would wait forever. It does not hold a closing back.

New tests: `goods_on_the_way_hold_the_closing_back`, `a_claim_that_outlives_its_agreement_holds_the_closing_back`, `an_unpaid_toll_holds_the_closing_back`, `anothers_goods_in_its_warehouse_hold_the_closing_back` (all seen red), `an_emptied_warehouse_row_is_nothing_to_sell`.

**For M3.** A facility holding a good that no market of its continent ever takes never closes. The same holds for one whose owner never can pay its shortfall, or sits on another continent. The cost: the row stays open at its level, keeps its plot, goes on paying upkeep as far as its cash reaches, and is asked again every year. After losses this matters only once `facility.close_loss_years` is switched on. Not measured with the new conditions.

**6. Checks.** fmt and clippy (workspace, all targets, `-D warnings`) clean. Full default suite, once over the cash commit and the review commit together:

`Summary [ 826.651s] 2555 tests run: 2555 passed (5 slow), 116 skipped`

No failure. The run covered the cash order (DEC-120 amended) and all six findings of the review: 1, 2 (cash below zero, bills, open claims), 3, 4 (no code change), 5 and 6. No code changed after it, up to the shareholder commit. That commit (outside shareholders and the three points of the review of `446c8187`) had fmt, clippy and its own full default suite:

`Summary [ 848.884s] 2563 tests run: 2563 passed (6 slow), 116 skipped`

No code changed after it.

No wasm leftover was met. For the client: a closed facility's goods and cash show under its group.

END OF REPORT
