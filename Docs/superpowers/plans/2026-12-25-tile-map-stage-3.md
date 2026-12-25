# Tile map, stage 3: tables, gates, the switch

Design: `Docs/superpowers/specs/2026-12-25-tile-territory-and-movement-design.md` (7.3, 7.5, 7.6, 7.8, section 9 "Tables", "Gate", "Size and time", section 10 notes). Everything below exists only for a set with the new tile columns; a set without them works as today. Paths are under `engine/`.

## Signatures for stages 4 and 5

```rust
// fes-sim/src/world/tiles.rs (pushed)
pub struct TileRoad { pub grade: RoadGrade, pub paving: u8 }   // paving: quarters left, 0 to 4
impl TileRoads {                                               // component `world.tile_roads`
    pub fn grade(&self, tile: usize) -> RoadGrade;
    pub fn road(&self, tile: usize) -> TileRoad;
    pub fn set_grade(&mut self, tile: usize, grade: RoadGrade);  // paving and highway start whole
    pub fn set_paving(&mut self, tile: usize, quarters: u8);     // decay or repair of a paved tile
    pub fn is_changed(&self) -> bool;                            // the tables do not count this yet
    pub fn counted(&self) -> Vec<TileRoad>;                      // the roads the tables were built from
}

// fes-sim/src/world/tile_costs.rs: a service, built with the entries and with the same roads
pub struct TileCost {
    pub time: i32,      // permille of a week
    pub charge: i32,    // thousandths of a silver a unit, paving and highway taken off
    pub danger: i64,    // raw Fx a week, the region's factor and the paving in it, the army not
    pub road: bool,
}
#[derive(Default, Add, AddAssign, Ord)]                         // ordered by time, then charge
pub struct WayCost { /* doubled whole numbers, private */ }
impl WayCost {
    pub fn half_permille(&self) -> i64;  // time in half permille: 2000 are a week
    pub fn weeks(&self) -> i32;          // rounded up, at least 1
    pub fn charge(&self) -> i64;         // silver a unit, rounded up once, at least 1
    pub fn danger(&self) -> Fx;
}
impl TileCosts {
    pub fn tile(&self, tile: usize) -> Option<TileCost>;             // None on water
    pub fn step(&self, from: usize, to: usize) -> Option<WayCost>;   // two neighbours; a week at most
    pub fn is_road(&self, from: usize, to: usize) -> bool;           // both tiles have a road
    pub fn way(&self, tiles: &[u32]) -> Option<WayCost>;             // the sum of the steps
}

// fes-sim/src/world/gates.rs: who asks for a toll or a licence on the way
pub struct Gate {
    pub region: i32,       // node of the region entered: its toll is due
    pub leaves: i32,       // nation node left by road, whose licence is needed; -1 inside one nation
}
pub struct LastRegion(pub i32);                                  // region node, -1 before any
impl LastRegion {
    /// Moves on to `tile`; a gate when it lies in another region and the step is by road.
    pub fn step(&mut self, nodes: &NodeTable, holders: &TileHolders, tile: usize, road: bool) -> Option<Gate>;
}

// fes-sim/src/world/entries.rs
pub struct LandEntry {
    pub from: i32,
    pub to: i32,
    pub weeks: i32,
    pub charge: i32,           // silver a unit
    pub base_fee: i32,         // `road.base_fee` when a step is by road, else 0
    pub road: bool,            // road from end to end: `RouteTerrain::Road`, else `Trail`
    pub danger: Fx,
    pub tiles: Vec<u32>,       // from the tile of `from` to the tile of `to`
    pub gates: Vec<Gate>,      // in the order of the way, from the region of `from`
}
pub struct LandEntries;        // held by the route table: `RouteTable::land`, `RouteTable::entry(route)`
impl LandEntries {
    pub fn of(&self, route: usize) -> Option<&LandEntry>;   // None for a water route
}
```

A player's movement reads `TileCosts` and `TileHolders`, never the config: then a step and an entry cost the same. A tile changed this week counts from the next build of the tables on.

## Choices

- **Costs.** A tile's charge in thousandths: road charge x 1000, less `road.cost_reduction_permille` x quarters / 4, less `state.highway_bonus_permille` for a highway whatever its paving. The cap of a step scales its danger with its time.
- **Route ids.** Water routes first, in the order of the file, then the land entries by pair of nodes, both ways next to each other. Ids of land entries change with a new build, so `RoadState`, `route_grade` and `StateProject.route`, which are saved by route, are carried over by pair of ends. Stage 4 turns them into stretches and tiles; then the carrying goes.
- **Paving until stage 4.** `RoadState` stays the condition per entry. When an entry is finished, changes its quarter or is lost, the tiles of its path take the best quarter of all paved entries over them; with none left a paved tile goes back to `Road` (W7) and a highway keeps its grade. An entry that is paved from end to end in the file starts whole, kept by the nation of its start, as paved routes do today. `NewRoad` paves the tiles of a road entry.
- **New build.** One system in the Finance phase after `agents.roads`, only for these sets: if the roads are marked as changed, it builds costs, entries, dangers and the all-pairs table in full. At load the same tables are built from the roads they were built from before saving.
- **All-pairs table.** For each pair the best (charge, danger) for each number of weeks up to 8 is kept where it is better than for fewer weeks. The table states the last of them. `next_hop` takes the weeks that are left, since the cheapest way of 8 weeks from A over B need not go on as B's own cheapest way of 8 weeks.
- **Vehicle and paving factors.** `merchants.vehicleN.capacity_permille` 1 to 1,000,000 (it divides), `cost_permille` and `danger_permille` 0 to 1,000,000; `road.cost_reduction_permille`, `road.danger_reduction_permille` and `state.highway_bonus_permille` 0 to 1000: a share taken off is never more than the whole.

## Tasks (test first, one commit each)

**A.**
1. Config keys `road.time.*`, `road.charge.*`, `road.base_fee`, the check of open ground against road, the bounds. `tile_costs.rs`, `gates.rs`. Tests `fes-data/tests/config_road.rs`, `fes-sim/tests/tile_costs.rs`.
2. `entries.rs`: road, open and water entries, the fixed land; `RouteTable` from them. Test `fes-sim/tests/tile_entries.rs` on random small maps against brute force. Then `s3-ways-out.md`.
3. `road_distance.rs`: cheapest within 8 weeks, `next_hop`. Brute force again.
4. Land or water in every lookup by pair (W24).
5. New build after works, paving on tiles, load.

**B.** Merge `origin/claude/eager-planck-4wbhpn` first.
6. Tolls by the list of gates, for the player and at every place of the table in 7.5. Licence by road only.
7. Danger by time from the entries.

**C.** Merge `origin/claude/eager-planck-4wbhpn` (new map files) and `origin/claude/relaxed-rubin-2zlkts`.
8. The files of `next/` take the place of the old ones; scenarios; tests moved or removed; `tag-fullscale.mjs`; `TURN0_KEYS`.
9. Counts, the full default suite once, `s3-report.md`.

**Review follow-ups** (checks of `shore`, of saved roads and the section version, two continents in the road web test) go with task 1.
