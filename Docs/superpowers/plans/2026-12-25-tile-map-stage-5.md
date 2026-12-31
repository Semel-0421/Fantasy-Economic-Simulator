# Tile map, stage 5: views, free movement, planned journeys

Spec: `Docs/superpowers/specs/2026-12-25-tile-territory-and-movement-design.md` (7.4 to 7.6, 7.10, 7.11, 9). Parts 1 and 2 are built now, part 3 is a plan only. Tests stand on small maps made in the test; no test names a place, a tile or a count of the `next/` sets.

## Part 1: the map view

- `views/trails.rs`: `MapTilesView.land: Option<MapLandView>`, `MapLandView { holder, road, flow, shore }`, one entry a tile. `road` is the grade as it stands now (`TileRoads`). A set without the columns has `None`, and its JSON is the one of today.
- Works and rights: stage 4.
- Tests (`tests/tile_view.rs`): the lists equal file, holders and roads; a grade changed in play shows; a set without the columns gives today's keys.

## Part 2: free movement

Reads `TileCosts`, `Gate` and `LastRegion` of stage 3, never the config for costs.

**State** (`agents/player.rs`, `agents/walk.rs`). `PlayerState.walk: Option<Walk>` is there only on a tile without a settlement: `Walk { tile, region, fee_paid }`. In a settlement the tile and the last region follow from `node`. `is_travelling()` holds on a trip or on a walk; `node` keeps the settlement last left or passed.

- Saved in `agents.player` for sets with the tile columns only: number of tiles, tile (-1 for none), last region, `fee_paid`. Another number of tiles is refused. Other sets write today's bytes.
- `WalkWeek { way: WayCost, danger, guards }` is what this week has used. It ends inside the week's pass, so it is not saved.

**Commands** (`commands/walk.rs`).

- `WalkTiles { tiles: Vec<i32>, guards: bool }`: all steps or none. Checks in this order: tile columns, no trip under way, week not decided, each tile a land neighbour of the one before, allowance (2000 half permille a week, no carry-over), licence at a gate with `leaves >= 0` and a loaded cart, weight and size of the cart, coins for everything together.
- Money: carriage is units times the week's charge after the command less that before it, so it is rounded once a week; the base fee goes with the first road step after a settlement; guards once a week at today's price; these to the households of `node` as `Fee`. A toll is the region's rate on the value at the prices of its core town, to the nation's account as `Tax`. The specialty surcharge is due when the command ends by road in a settlement that has the specialty. An empty cart pays no carriage.
- `LeaveGoods { good, quantity }`: on a tile without a settlement only; booked like cargo lost in an encounter.
- Waiting is a week without a step.

**Closing the week** (`agents/travel.rs`, at the end of the commands phase): one roll with the week's danger if a step was made, then the arrival. A walk that ends on a settlement sets `travel_destination` and `arrival_turn` like a route of one week.

**Views** (`views/walk.rs`): `player_place(ctx) -> PlayerPlace` (settlement, tile, planned way with the week reached, rest of the allowance) and `tiles_in_reach(ctx, guards) -> Vec<TileInReach>` (tile, way, time, carriage, base fee, toll, danger, affordable).

**Events**: `PlayerWalked`, `GoodsLeft`; the week's danger uses `TripEncounter` with destination -1.

**Tests** (`tests/walk.rs`): allowance never passed and not carried over; a step at the cap needs a full week; the six gate cases of section 9; no licence refused by road and free off it; no coins refuses all and changes nothing; carriage by steps equals carriage of the whole way; base fee once; one roll a week; arrival ends the week, passing does not; on the road for every rule on a bare tile; goods left; save and load in mid-walk; two runs equal. Coins and goods are counted in each test that moves them.

## Part 3: the planned journey (plan only)

- `world/way_search.rs`: `WaySearch::three(ctx, from, to, cart) -> [PlannedWay; 3]`, cheapest, fastest, safest. A search state is the tile and the last region, because the toll depends on it; whether a road step was made is part of the state too, for the base fee. Ties go by the other two criteria in the player's order, then by the lower tile. Labels that are worse in all three sums are dropped.
- `PlannedWay { tiles, weeks, carriage, base_fee, tolls: Vec<(region, coins)>, danger, insurable, licences }`. Carriage is rounded once and weeks once for the whole way.
- `recommend(&[PlannedWay; 3], order: [Criterion; 3]) -> usize`: pure function for the rule of 7.4 with tolerances 5% of cost, whole weeks, 10 permille points of danger; two config keys (`journey.cost_tolerance`, `journey.danger_tolerance`).
- `commands/journey.rs`: `PlannedJourney { destination, way, guards, insurance }` with `way` one of the three, quoted again at the order. All tolls, carriage and the base fee at departure, no refund; one roll at departure; insurance for road from end to end only; no turning, `WaitOnRoad` with an empty cart only. A way without its licence is not offered.
- `commands/travel.rs` keeps sea and river routes and gives its loss code (`take_cargo_with`, `lose_cargo`, the claim) to a shared `commands/road_loss.rs`, which part 2 then uses instead of its own copy. `views/trip_quote.rs` returns the three ways for a place on the same continent.
- State: `travel_destination`, `arrival_turn` as today, and the tiles of the way for the view (saved).
- Tests: on random small maps each way is the best by brute force; the pass equals the tolls met one by one; planned is never slower than free; the order changes the way where it should; a missing licence hides a way; coins and goods conserved; two runs equal.
- Waits for: the lead's word to change `commands/travel.rs`, and the entries of stage 3.
