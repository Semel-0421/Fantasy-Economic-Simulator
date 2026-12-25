# Tile map, stage 4: works and rights on tiles

Design: `Docs/superpowers/specs/2026-12-25-tile-territory-and-movement-design.md` (7.7; 7.3 on paving; 7.10; "Works" in section 9). Paths are under `engine/fes-sim/`. All of it holds only for a set with the new tile columns; a set without them works as today.

## Files and public names

```rust
// src/world/works.rs, component `world.works`, version 1, only where the tiles hold the roads
pub enum WorkKind { Farmland, Mine, Harbour, Road, Paving, Highway }
pub enum WorkHolder { Nation(i32), Player, Nobody }
pub enum WorkDuty { None, Upkeep }
pub enum WorkLoss { Never, PavingGone }
pub struct Work {
    pub kind: WorkKind,
    pub tiles: Vec<u32>,
    pub granted_by: Vec<i32>,  // the holders of its tiles: regions, or the nation on waste
    pub holder: WorkHolder,
    pub from: i32, pub to: i32, // its places; one place for a work on land
    pub finished_by: i32,       // week
    pub finished: bool,
    pub condition: i32,         // permille, for paving and highway
}
impl Work { pub fn duty(&self); pub fn lost_when(&self); pub fn term(&self) -> Option<i32>; }
impl TileWorks {
    pub fn iter(&self) -> impl Iterator<Item = &Work>;
    pub fn at(&self, tile: usize) -> impl Iterator<Item = &Work>;   // the read for the views
}

// src/agents/road_works.rs: what can be done on a way, its begin and its end
pub struct RoadPlan { pub kind: WorkKind, pub tiles: Vec<u32>, pub price: i64 }
```

`StateProject` names its places (`node`, `to`) and its `tiles`, no route. `RoadState` holds the routes of a set without tiles, the highways among them (from `DevelopmentState.route_grade`), and has no entry in a set on tiles.

## Tasks (test first, one commit each)

1. **Record.** `works.rs`, its section with a validator, the check against roads, holders and levels after a load. The paving of the file becomes stretches. Tests `src/world/works/tests.rs`.
2. **Farmland, mine, harbour** on tiles in `state_projects.rs`: fitting tile, territory before waste, level from the works. Tests `src/agents/state_projects/tile_tests.rs` on small maps built in the test.
3. **Stretches.** Upkeep, decay, loss in `roads.rs`; state road and highway by tile; keys `road.build_cost_per_tile`, `state.highway_cost_per_tile`.
4. **`BuildRoad` and `NewRoad`** through `RoadPlan`.
5. **Saves.** No route in a saved record; versions; then the carrying by pair of ends of stage 3 goes, once it is there.

## Choices

- One record a work. A way through several territories has several grantors.
- A tile belongs to one stretch. A new paving takes only tiles without whole paving; they leave the stretch they were in.
- `road.upkeep` is due once a stretch and week, where a route paid it.
- Paving of the file: connected paved tiles between two cities are one stretch, kept by the nation that holds them.
- Paving of the file that joins no two settlements is a stretch nobody keeps: it wears by W7 (review of stage 3).
- A finished highway keeps its grade when its paving is gone, as today.
