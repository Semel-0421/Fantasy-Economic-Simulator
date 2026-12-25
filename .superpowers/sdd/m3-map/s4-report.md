# Stage 4: works and rights on tiles

Branch `claude/eager-planck-4wbhpn`, on `origin/claude/m3-map` and `origin/claude/m3-waste` (`35bcd017`). Plan: `Docs/superpowers/plans/2026-12-25-tile-map-stage-4.md`. Tasks 1 to 5 are done; fmt and clippy are clean.

| Task | Commit |
|---|---|
| 1 Record of the works | `c40465c6` |
| 2 Five state projects on tiles, prices by tile | `54807b2a` |
| 3 and 4 Upkeep and decay by stretch, `BuildRoad` | `807fb4e7` |
| 4 and 5 `NewRoad`, `RoadChange` by tiles, end of the carrying | `29ba2561` (in the merge) |
| Two points of the stage 3 review | `b6d1c0cf`, `2140dbb7` |

## Two points of the stage 3 review

**1. A work outlives its route.** Nothing is carried any more: `carry_works` and `lay_works` are gone, and no work, stretch or project names a route. Tests on small maps, in which another road pushes the pair out of the table at a rebuild:

| Case | Test |
|---|---|
| (a) `BuildRoad` under way | `roads_tile_tests::a_road_under_way_is_finished_after_its_way_left_the_table` |
| (b) paved stretch with a holder | `roads_tile_tests::a_stretch_is_kept_and_wears_after_its_way_left_the_table` |
| (c) state project under way | `state_projects::tile_tests::a_project_is_finished_after_its_way_left_the_table` |

Each keeps tiles, condition, holder and week. (a) and (c) finish, in (b) the holder pays on and the stretch wears when it cannot. These tests passed at once: the works were already on tiles.

**2. Paving of a map file is never lowered silently.** I took the stretch, not the refusal by the loader. Paving that leads from no settlement to another one is a stretch under `WorkHolder::Nobody`: it is in the record, wears in the four steps of W7 and then leaves the road, with the event `RoadLost`. "Leads" is asked over borders and grades, so a road that changes nation or becomes a highway half way is kept. Neither set of `next/` has such a piece today (small map: 4 stretches, all kept; large map: no paving). Test: `works::tests::a_piece_of_paving_between_no_two_settlements_is_kept_by_nobody`.

## Review follow-ups

Review: BLOCKED on point 1. Each code point is its own commit, its test red first.

| Point | Commit | Done |
|---|---|---|
| 1. Goods without an outlet vanish | `c851bf64` | A player's week runs at the largest scale at which every unit without a market is kept, taken by the crown or stored |
| 2. The states' choice of roads | `0239c50b` | For a state a tile is due only at `paving == 0` (`RoadPlan::state_road`); `BuildRoad` and `NewRoad` keep "not whole" |
| 3. Spare bytes | `90a64c83` | Refused by `read_component` for every section, and by the three `read` functions; one test adds a byte to each section of a save |
| 4. `NewRoad` and works under way | `ba944b38` | A way with a road work begun on any of its tiles is no candidate |
| 5. A road that turns into a patch | `2119c932` | The project is dropped when its work would change |
| 6. A city's tile | `c491c7a6` | A dead end does not take a city tile that lies on a kept way |
| 7. Wages abroad | `1d04c5fe` | Confirmed: stretches without a city paid at the nearest city over the border. The nearest city of the holder's nation comes first |
| 8. `RoadLost` with `from == to` | none | No reader minds: the engine only records the event, the web declares its type and reads neither field |

To 1 (`production/job/unsold.rs`):

- Idle reason: `NoDemand` ("no room for the output, or a plan of zero"). There is no reason of its own for a full warehouse.
- The warehouse takes what has no market first; what can be sold fills the rest. Before, a line that sells could take the room of one that does not.
- The scale is set twice: before the inputs are bought, for the kindest grade the inputs could give, and again once they are known, because the grade decides which market a unit has. The state's part of an aid falls with the second cut.
- Beside a line that sells, a full warehouse leaves the scale at which the other line rounds to nothing, so such a week is very small, not idle.
- Small weeks round the inputs down, as the market's plan already does: a recipe with one unit of an input makes a part of a week without it. Not changed.
- Harvests are not asked: what finds no room stays due.
- From the re-check, `06d53eae`: the crown's purchase is planned on the wallet less the aid grant, which is paid first; before, metal the crown could then no longer pay for was lost.
- From the re-check, `9c3ba025`: with several threads, the plan of whatever puts out coin metal, not only of a mine, is read again when it is applied, because the crown's budget may have changed.

To 5: a project now says whether it paves, so `agents.development` is version 4 and older sections are refused. A road already paid for keeps its kind and tiles and finishes, laying what is still open. Nobody else can lay those tiles meanwhile: the player's order, the other states' projects and, since point 4, `NewRoad` all pass over a way that shares a tile with a begun road work.

To 6: walking the joining starts first was not enough: of two neighbouring cities the second could still lose its tile (seed 112 of the test). The dead end now leaves the tile, whatever the order.

Joining `claude/m3-map` conflicts only in `world/mod.rs`, in the lists of modules and exports: both sides stay.

## Public names

- `world::{TileWorks, Work, WorkKind, WorkHolder, WorkDuty, WorkLoss, TileGround}`. For the views: `TileWorks::iter()`, `TileWorks::at(tile)`; on a work `duty()`, `lost_when()`, `term()`, `is_stretch()` and its fields.
- `agents::road_works::RoadPlan::{road, highway}`: what is left to build on a way, with its price.
- `StateProject { kind, nation, node, to, tiles, def_index, done_turn }`.
- Keys `road.build_cost_per_tile` (5,000) and `state.highway_cost_per_tile` (16,700). They stay out of the data hash at these values.
- Sections: `world.works` 1 (new), `agents.development` 4, `world.history` 2. Each takes only its own version.

**For the data switch:** `world.works` goes into `TURN0_KEYS` together with `world.tile_roads`. That is not done here.

## Choices under section 11

- One record a work. A way through several territories has several grantors.
- A tile is in one stretch. New paving takes the tiles whose paving is not whole; they leave their old stretch.
- `road.upkeep` is due once a stretch and week. Without tiles, both directions of a way still pay.
- A stretch finished this week pays from the next one.
- Paving of the file: connected tiles of one grade in one nation, up to a city, are one stretch, kept by the nation.
- A highway keeps its grade when its paving is gone, as before.
- A state road uses the plan of the player's road: it lays where the way is open, else it paves. A highway leads only to a city, from a port or a place whose tile is highway.
- The node tags still decide what a settlement may have (`allowed`); the fitting tile comes on top.
- Land for a work: territory before crown waste, then the nearest to the settlement, then the tile number. A reserved project holds its tile.
- `NewRoad` takes any land way of the region with something left to build and is finished at once; the nation where it starts holds it.
- Paving that wears under nobody counts as whole until its first step down, so a road planned in those weeks leaves its tiles out.

## Changed in files of other sessions

| File | Change |
|---|---|
| `agents/tile_works.rs` (stage 3) | only builds the tables; `lay_works`, `carry_works` and their helpers removed |
| `world/roads.rs`, `world/mod.rs` | `RoadState::pave_from_tiles` and its call removed; no entries on tiles |
| `agents/travel_costs.rs` | asks `on_tiles()` before it reads `route_grade`, which is empty there |
| `agents/production/{job,lines}.rs`, `agents/merchants/flow_job/shares.rs` | the follow-ups in `s3c-report.md` |
| `world/entries/tests.rs` | one loop for clippy; stage 3 has since made its own version, which stands |
| `tests/tile_works.rs`, `tests/tile_state.rs` | works are begun as works, not written into `RoadState` |

## Tests removed

- `tile_works::works_follow_their_pair_into_the_new_table`: nothing is carried any more. The three tests above take its place.

## Old code kept alive by sets without tile columns

`RoadState` and `DevelopmentState.route_grade` with their saves by route; `keep_routes`, `step_road` and `pave`; the prices by week in `BuildRoad` and the state projects; `RoadGain::Route` with `restore_roads`; the refusal on a trail in `BuildRoad`; the paving factor in `travel_costs`. All of it can go once no set without tiles is left, the test samples included.

## Not checked

- The full suite, golden runs, long runs and turn times.
- The balance of the two prices by tile and of the number of projects they allow.
- Upkeep income and decay over years on the maps of `next/`.
