# Hex trails: crossing tiles beside the road network (design)

Status: draft for the user's approval. Section 5.5 holds the user's decision of 2026-12-22 that a trail avoids tariffs and licence checks, with the later checkpoint rule for tile maps in the same section. Approach chosen by the user on 2026-12-22 ("샛길 방식"). Korean copy: `2026-12-22-hex-trails-design.ko.md`.

## 1. Intent

Today a traveller moves only along the routes listed in the map data. On both shipped maps every village has one route, to its own city; on the large map (`data/fullscale`) a city is linked only to its region. A merchant cannot go to the village drawn next to it on the hex map, and goods do not reach places that are near.

The user's request: the routes between places stay as they are and stand for the road network of that area. Besides them, the hex tiles between places can be crossed like a way of their own. Where there is no road, each tile costs by its terrain, and route finding weighs roads and tile crossings together. **[amended 2026-12-25, approved by the user]** From the tile map on, the user's decision of 2026-12-25 replaces "the routes between places stay as they are": all land routes come from the tiles (tile design, 8.1).

## 2. Goals, non-goals, anti-goals

Goals
- A place has a way to each place whose land touches its own, over the tiles between them: a **trail**.
- A trail's time and charge come from the tiles it crosses. A road is never made worse by this design.
- Merchants, carriers, the request board, remote sales and the player use trails through the route code they already have. A trail differs from a road only by the rules of section 5.5.
- The engine and the screen read the same tile map.

Non-goals (not built here)
- Standing or stopping on a tile. A traveller is at a place or on the way between two places, as today. **[amended 2026-12-25, approved by the user]** From the tile map on this is a goal for the player in free movement, who may stop on any tile; merchants still stand at places (tile design, 7.4).
- Recomputing the time or charge of existing routes from tiles. **[amended 2026-12-25, approved by the user]** From the tile map on this is a goal: all land routes come from tiles (tile design, 7.3).
- Building a road along a trail, improving a tile, tile ownership, tile contents (DEC-075 land development, `06_Design_Additions.md` section 5.1). **[amended 2026-12-25, approved by the user]** From the tile map on, building a road along a trail is a goal, and so are tile improvement and tile ownership, in a limited form: holders are fixed, and the works are the five state projects and the player's road; tile contents stay out (tile design, 7.2 and 7.7).
- Generating the map inside the engine from the seed. The engine takes tiles as input data.
- Sea or river travel over water tiles. Water is crossed only by the port routes of the map data (DEC-022).
- Screens. Drawing trails and choosing them on the map belongs to the client work after M3.
- Final numbers. Every value below is a placeholder until the final balancing pass.

Anti-goals
- A map where the number of ways out of a place grows with the number of places near it without bound: the merchant search costs roughly (ways out)^`merchants.judge_hops`.
- A second route-finding system beside `RouteTable` and `RoadDistances`.
- A trail that is cheaper and faster than the road between the same two places by accident of placeholder values, so roads lose their meaning. Section 5.4 guards this.

## 3. How it works today (what the design stands on)

- The engine has no positions. **[amended 2026-12-25, approved by the user]** From the tile map on the tiles are the truth: the engine derives the time and cost between places from tile paths, and the player moves on tiles (tile design, 7.3). `map_nodes.csv` holds key, name, level, parent, tags; `map_routes.csv` holds from, to, `travel_turns`, `cost_per_unit`, `base_fee`, terrain, paved (`engine/fes-data/src/map.rs`).
- `RouteTable` (`engine/fes-sim/src/world/routes.rs`) holds directed routes with stable ids. `RoadDistances` (`world/road_distance.rs`) is the all-pairs table within 8 turns, ordered by (turns, cost). Merchants search hop by hop over routes (`agents/merchants/job_search.rs`, `job_beyond.rs`); carriage, requests, remote sales and others use the all-pairs table. The player's `Travel` takes one direct route.
- A trip under way is stored as destination and arrival turn; charges are taken at departure. No route id is saved for the trip.
- Route ids are saved in `RoadState`, `DevelopmentState` and history `RoadChange`. Prehistory `NewRoad` adds no route: it lowers the cost and turns of an existing route of more than one turn (`agents/start/history/effects.rs:175-197`). On load `restore_roads` builds the table again with `build_routes` and replaces it (`agents/start/history.rs:109-128`).
- The hex map exists only in the client (`Tools/v44/native/mapgen/`, the same code as `web/src/map/`). It is generated at run time from the node list, the routes and a seed string, with floating-point code. A tile holds axial `q, r`, continent, nation, region, terrain (plains, pasture, forest, hills, mountain, coast, water), a road flag and a river flag. Every node of every level sits on one tile. The grid wraps east to west. Sizes: 40 x 24 = 960 tiles for `data/free`, 107 x 76 = 8,132 for `data/fullscale`.
- Routes are drawn on the map as straight lines; `travel_turns` has no tie to tile distance.

## 4. Approaches

1. **Trails (chosen).** The tile map is stored as data and read by the engine and the screen. At load the engine computes, from tile costs, one trail between each pair of places whose land touches, and adds the trails to the route table as routes of a new terrain kind. Longer journeys chain trails and roads. Existing routes, their values and every consumer of routes stay as they are. The ways out of a place grow by a small bounded number.
2. **Tiles everywhere.** Roads are recomputed from tiles too and travel is tile by tile, with stops on tiles. Most faithful, but every travel time changes and about twenty consumers of routes are rewritten.
3. **Distance table only.** No tiles in the engine; a tool writes a table of off-road distances between places. Smallest, but the engine can never react to a change on a tile (a road built, land developed).

The user chose 1. It keeps the road network as given, gives the engine the tiles for later tile rules, and bounds the search cost.

## 5. Design

### 5.1 Tile data

A new optional file `map_tiles.csv` in a data set (`data/free`, `data/fullscale`, scenarios):

| column | meaning |
|---|---|
| `q`, `r` | axial coordinates, pointy-top grid |
| `terrain` | `plains`, `pasture`, `forest`, `hills`, `mountain`, `coast`, `water` |
| `river` | 1 when a river runs through the tile, else empty |
| `node` | key of the node that sits on the tile, else empty |

One header row gives the grid: the file starts with a line `# cols=<n> rows=<n> wrap=1`. The road flag of the client's tile is not stored: it is a drawing of the routes, and roads are routes. **[amended 2026-12-25, approved by the user]** From the tile map on the file also has the columns `holder`, `road`, `flow` and `shore`, roads are stored in `road`, and `map_routes.csv` keeps only water routes; inside the tool the order turns around, so that land and terrain are made first and places are sited on them (tile design, 7.1).

- The file is written by a tool that runs the existing generator once per data set (own call: a small script beside the generator in `Tools/`, run with Node; it is not part of the engine build). The seed string is the one the client uses for a free game of either size, `free-1` (`Tools/v44/native/README.md`), recorded in the file's header line. The tool feeds the generator the nodes in the engine's own order, so node ids agree; the generator places tiles from nodes, tags and seed only (routes are painted afterwards).
- The file is checked in and is the single source. After M3 the client draws from it instead of generating (V44 adaptation; until then the client's own map and the file come from the same generator and seed).
- `fes-data` reads and validates it: every `node` key exists and appears once; every city and village has a tile; coordinates are unique and inside the grid; terrain names are known. A bad file is a `DataError`, nothing is built.
- A data set without the file loads as today and has no trails. Existing scenarios and test samples are not touched.
- The file is part of the data hash.

### 5.2 Tile costs

New config keys, by terrain, placeholders until balancing:

| terrain | time (permille of a week) | charge per unit carried |
|---|---|---|
| plains, pasture, coast | 250 | 1 |
| forest | 400 | 2 |
| hills | 500 | 2 |
| mountain | 1000 | 4 |
| water | impassable | impassable |

- `trail.river_time_permille` (placeholder 250) is added once for a tile with a river.
- A step between two neighbouring tiles costs the mean of the two tiles' values (integer math on doubled values, so no rounding inside a path). This makes a path cost the same in both directions.
- The tile a node sits on costs as its terrain like any other. The river time is added to the tile's value before the mean is taken.
- Neighbours are the six hex neighbours, with the east-west wrap of the grid. **[amended 2026-12-25, approved by the user]** From the tile map on each terrain has road values beside these open ones, and a tile with a road costs the road values; a river costs nothing on a road (tile design, 7.3).

### 5.3 Which trails exist

Ends of a trail are **places**: nodes of level City or Village. Region, Nation and Continent nodes are not trail ends (they are not markets: DEC-104, `core.absorb`); their tiles are ordinary land.

1. **Land of a place.** Every passable tile belongs to the place it is cheapest to reach from, by time then charge then lower node index (one search from all places at once).
2. **Neighbours.** Two places are neighbours when a tile of one touches a tile of the other.
3. **Trail.** For each pair of neighbours, the cheapest tile path between their two tiles, by time, then charge. It is the true cheapest path between the two tiles over passable tiles, not only the cheapest crossing of their border (a bounded search per place; at 8,132 tiles this is a load-time cost only).
4. **Limits**, in this order:
   - No trail between two places that already have a direct route in the map data, in either direction. The road is the way between them. (The engine finds "the route from A to B" as the first match, `commands/travel.rs:109`, so two routes for one pair would hide the second.) **[amended 2026-12-25, approved by the user]** From the tile map on a trail is made only where no road entry exists, and a pair of places has at most one land entry and one water entry; every lookup by a pair says which it wants (tile design, 7.3).
   - No trail between places of different continents, even where their land touches. Crossing continents stays with the port routes; a trail there would also mark ports and found ventures (`merchants/statics.rs:60`, `agents/securities.rs:151`).
   - A trail longer than `trail.max_turns` (placeholder 3) is dropped.
   - Each place then lists its `trail.max_per_place` cheapest remaining trails (placeholder 4) by (turns, charge, node index of the other end). A trail exists only when both its ends list it, so the table stays symmetric.
5. Places on land not joined by passable tiles (another island, across a sea) get no trail. Nation borders inside a continent do not stop a trail; the existing permission rules decide who may use it (5.5).

### 5.4 What a trail is in the engine

A trail is a pair of directed routes (one each way) in `RouteTable` with a new terrain kind `RouteTerrain::Trail`:

- `travel_turns` = total time of the path, divided by 1000 and rounded up, at least 1.
- `cost_per_unit` = total charge of the path, rounded up, and at least `trail.min_cost_per_unit_permille` (placeholder 1500) of the cheapest road charge per turn times the trail's turns, rounded up. The cheapest road charge per turn is taken over the routes of terrain Road in the map data, with their values as loaded, before prehistory. On both shipped maps it is 1, so a trail of one turn costs at least 2 and one of two turns at least 3. This floor is the guard of the third anti-goal: per turn, a trail never carries cheaper than the cheapest road. **[amended 2026-12-25, approved by the user]** From the tile map on the kind comes from the tiles (`Road` when every step is road, else `Trail`), and this floor becomes a check of the config: for every terrain the open time is above the road time and the open charge is at least `trail.min_cost_per_unit` times the road charge (tile design, 7.3).
- `base_fee` = 0. Nobody keeps a trail.
- The terrain arrays get a fifth entry for Trail: extra turns 0, cost multiplier 1 (the tile costs already hold the terrain), danger above every other terrain (5.5). A fifth kind touches `RouteTerrain` (`fes-core/src/enums.rs:41`), `TERRAINS` (`fes-data/src/config/reader.rs:14`), the `[_; 4]` arrays (`config/fields.rs:228-230`, `defaults.rs:273-285`) and the config fixture `fixtures/data/config_fields.json`. `map_routes.csv` must refuse `Trail` as a terrain name: trails are never written by hand.
- Trails are made inside `build_routes`, from the tiles held in the map definition (`MapDef`), so the table built at the start and the one built again on load are the same. They follow the routes of the map data, in order of (from index, to index). Routes of the data keep their ids.
- Prehistory `NewRoad` never picks a Trail route.
- The trail's tile path is kept in a table beside the routes (`TrailPaths`: per trail route, the list of tile indices) for the screen and for later tile rules. It is derived, not saved.
- Not a water route: no port is needed, no ship, no passage fare.
- Cannot be paved or upgraded: `BuildRoad` refuses a Trail route; state highway and road sites (`agents/state_projects.rs`, about lines 385-411) and the defence count (`agents/defense.rs:155`) skip them; region adjacency for history events (`start/history/planning.rs:20`) skips them so event placement does not move. Road upkeep needs no change: a trail is never paved. **[amended 2026-12-25, approved by the user]** From the tile map on `BuildRoad` no longer refuses a trail: it lays a road on the open tiles of the way (tile design, 7.7).

Because a trail is a route, `RoadDistances`, the merchant search, carriage, the request board, remote sales, the demand forecast, the player's `Travel` and `WaitOnRoad`, guards and encounters are meant to work on it with no change of their own. Tariffs, specialty tolls, licences and insurance change as section 5.5 says. Known exception: the trip quote view reads the route from the map data by index (`views/trip_quote.rs:54`) and must read the route table instead. `ways_toward` counts hops (`merchants/statics.rs:106`), so a way home may prefer one long trail to several short roads; accepted. The builder checks each consumer in the list of section 7 and records the answer.

### 5.5 A trail is a back way (user, 2026-12-22)

The user's direction for the original route-based design was that a trail should feel like smuggling when it connects neighbours with no direct route. The original Trail route had no gate or keeper.

- **No tariff and no specialty toll.** Goods that arrive at a place by a Trail route pay neither the node's tariff nor its specialty surcharge. Every other charge of arrival and departure stays.
- **No licence check.** The check of the trade licence between nations (`license_row` in `may_go`, and the same check for the player) is skipped for a Trail route. The range limits of a group (`in_range`, the anchor) stay. Continents are never crossed by a trail (5.3).
- **Most dangerous way.** The Trail entry of `terrain_danger` is above every other terrain (placeholder: twice the Mountain value).
- **No insurance.** Insurance cannot be bought for a trip over a Trail route. Guards can.
- **Dear to carry.** The charge floor of 5.4 stays.
- The player may take a trail with `Travel` like any direct route. **[Amended 2026-12-25, approved by the user]** Tile maps apply the rule by step (tile design 7.4 to 7.6). **[Building race BK4 and K6]** A checkpoint watches its own tile and the adjacent tiles in the same region. An off-road step onto a watched tile that enters a region different from the last one visited pays that region's toll. If the region is in another nation, cargo needs the trade licence of the nation being left. The last region is recorded even on an unwatched entry, and crown waste leaves that record alone. Walking farther within the same region has no additional toll. Unwatched off-road entries remain toll-free and need no licence. The checkpoint lowers danger on watched tiles by a quarter. Off-road steps still use the off-road insurance and cost rules, and a watched step alone triggers no specialty surcharge.
- NPC merchants and carriers weigh a trail by the same numbers, so trade leaks onto unwatched trails where tariffs are high. This lowers the tariff income of states and is intended.
- Not built here: being caught, fines, confiscation, patrols, a state closing a trail. A later package if wanted.

Where a journey is priced over several routes at once (carriage quotes over `AggregateRoute`, requests, remote sales), the tariff rule is applied by the route of arrival at each place where a tariff is charged today; the builder lists each such place in the section 7 check.

### 5.6 Saves and determinism

- Trails are computed with integers only, from the tile file and the config, in a fixed order. Equal data and config give equal trails on every machine.
- A save holds no trail data: trails are rebuilt at load, like the route tables. Arrays sized by the number of routes (`RoadState` and others) include the trail routes; for a Trail route their entries are the unpaved, unowned defaults. **[amended 2026-12-25, approved by the user]** From the tile map on the state of a road (condition, owner, building time) belongs to a stretch, the tiles of one work, not to a route (tile design, 7.7).
- The number of routes changes for a data set that gains a tile file, so its earlier saves and recorded fixtures no longer load or match. Fixtures are re-recorded at the M3 join as already planned; no hash is a gate (user, 2026-12-08).

## 6. What it should change, and how it is checked

Expected in play: neighbouring villages and neighbouring cities trade directly; on the large map goods cross region borders without passing a region node; prices between near places move closer.

Checks (mechanical, short; no recorded numbers as gates):
- Loader: a good file loads; each kind of bad file is refused with its error.
- Trails: both directions exist with equal turns and charge; no path crosses water; turns >= 1; no place has more than `trail.max_per_place`; no trail longer than `trail.max_turns`; no trail when the file is absent; same result on a second build.
- Property tests with the engine's seeded generator on random small tile maps: a trail's cost equals a brute-force cheapest path; the land of a place is connected; a trail's time is never above the time of any other passable path between its two tiles; both directions are equal.
- Original route-based back way (tile-map gates are covered in tile design 7.5): goods arriving by a trail pay no tariff and no specialty toll, the same goods by a road pay both; a group with no licence may cross a nation border by a trail and not by a road; insurance on a trail trip is refused; the Trail danger is the highest of the terrains.
- Consumers: a merchant on a two-village sample with only a trail between the villages carries goods over it; the player travels it; `BuildRoad` on it is refused; coins and goods are conserved over a trail trip.
- Size: the builder reports, for both shipped maps, the number of trails, the ways out per place (mean and most), the tile length of trails, and the time of the trail build at load.
- Cost: the time of the merchant step on `data/fullscale` before and after. This is a timed run, so it is taken at the M3 join with the other benches, or earlier only with the user's yes.

## 7. Consumers the builder checks one by one

Hop by hop: merchant trip search and `beyond`, most-paid-nearby, flow and aggregate trade, ways home (`merchants/statics.rs`), `port_crossers`. All-pairs: merchant requests, freight and facility jobs, `AggregateRoute`, carriage planning and contracts, agency, relocation, hiring, remote sales, request board reach, production output market, household buying up the chain, demand forecast, opening seeding. Own search: custody returns. Per route: player travel and the trip quote view, road state and upkeep, state projects, defence, ventures from intercontinental routes, history road picks, the map view, scenario raids. For each: works unchanged, must skip trails, or needs a change, with the reason.

## 8. Order and builder

- Built beside lane C after the seed fix and the merchant facility-demand fix have joined, because all three change the same baseline; the seasons baseline is measured once after them (own call).
- Builder chosen at dispatch by the situation; the opposite side reviews (user, 2026-12-21).
- Tasks in outline, for the plan: (0) the tool and the two tile files, with the size report; (1) loader and validation; (2) tile costs, land of a place, trails, limits, with the property tests; (3) Trail routes in `RouteTable` and the skips of 5.4; (4) the consumer list of section 7; (5) views: trail routes and their tile paths in the map view for the client.

## 9. Left to the builder

- The exact search for step 3 of 5.3, as long as the result is the true cheapest path and the order is fixed.
- File parsing details, error names, config key names in the style of the existing ones.
- The form of `TrailPaths` and of the map view fields.

## 10. Own calls in this draft (for the user to check)

1. Travellers do not stop on tiles; trails join places only. **[amended 2026-12-25, approved by the user]** From the tile map on the player may stop on any tile in free movement; merchants still stand at places (tile design, 7.4).
2. Water is impassable; mountains are passable at a high cost.
3. Trail ends are cities and villages, not region, nation or continent nodes.
4. A place keeps at most 4 trails and a trail is at most 3 turns (placeholders).
5. A trail has no base fee, cannot be paved, is the most dangerous kind of way (placeholder: twice a mountain route) and cannot be insured. **[amended 2026-12-25, approved by the user]** From the tile map on a road can be laid where a trail runs; open ground stays the most dangerous, danger is counted by time spent, and insurance is sold only for a planned way that is road from end to end (tile design, 7.6 and 7.7).
6. Per turn a trail never carries cheaper than 1.5 times the cheapest road (placeholder floor). **[amended 2026-12-25, approved by the user]** From the tile map on the floor is a check of the config, terrain by terrain, and no longer reads the cheapest road of the map data (tile design, 7.3).
7. The tile file is made once by a tool from the existing generator and checked in; the engine does not generate maps.
8. Built after the seed fix and the merchant fix join, beside lane C; the merchant timing is taken at the M3 join.
9. Two places that already have a road between them get no trail, and no trail crosses from one continent to another. **[amended 2026-12-25, approved by the user]** From the tile map on two places may have one land entry and one water entry, and a trail is made only where no road entry exists; it still stays inside one continent (tile design, 7.3).
