# Seasons Core Implementation Plan (stage 1 of seasons, manor and patronage)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the world a harvest calendar, spoilage by good and fresh-first eating, so that farms grow all year and sell at harvest, perishables force preserving, and grain is priced as stock kept until the next harvest.

**Architecture:** Nine tasks, one commit each. Data and a pure calendar first; then the engine in the order goods move (grow, release, spoil, eat, price); then views, two formulas and a 3-year run. New rules live in a new `seasons/` module and `pricing/fresh.rs`; existing systems get one call each.

**Tech Stack:** Rust workspace under `engine/` (`fes-core`, `fes-data`, `fes-sim`, `fes-wasm`, `fes-forecast`), CSV data under `data/free` and `data/fullscale`.

**Spec:** `Docs/superpowers/specs/2026-12-15-seasons-manor-patronage-design.md` (Korean copy beside it). Read it first; rule ids (C1, G3, R2, F2) below are its.

## Scope (user, 2026-12-15: reduce the scope first)

The spec is built in three stages. **This plan is stage 1.** Stage 2 (the manor, M1-M10) and stage 3 (patronage, P1-P8) are drafts in `2026-12-15-manor-patronage-drafts.md`; each needs its own plan and the user's go-ahead. Nothing in the spec is dropped; what is not here is deferred.

In stage 1: C1, C2, C3 (nation and region), C4, C5, G1-G4, G6 (as a view), G8, R1-R3, R5, R7, F1-F6, and the 52-week buffer of D6.

Deferred from the seasons part of the spec, and why (finding numbers are Codex's review, `.superpowers/sdd/seasons-manor-patronage/codex-plan-review.md`):

| Deferred | Rule | Why |
|---|---|---|
| A village's own offset of ±1 week | C3 | it puts villages of one region in different harvest years (finding 24); every node uses its region's calendar |
| Seasonal home output | G7 | per-village crop state under absorbed markets (finding 5); home produce stays weekly |
| Named drought and bumper news | G5 | saved news tags and subjects (finding 23); the yield applies and the forecast view shows it |
| Spoilage on the road and in the player's cart | R2 | one unit could spoil twice a week across holders (finding 14); shelves and input stores only |
| Warehouse capacity and the 25% share | R4 | the storage charge already exists; without R6 no dealer hoards |
| Price history and the dealer's time arbitrage | R6 | undefined for goods without a season and for long projections (finding 25) |
| F11, F13, F14, F15 | 5.7 | follow their rules |

## Global Constraints

- **Base.** Built after Plan 3, Plan 4 and the aid redesign, on their accepted commit (spec section 6). Do not start before the user names that commit.
- **Names.** Every file, function and field below was read from `codex/plan3-impl` at `aa11298` (Plan 3 step 12). Task 0 re-reads them on the base; a renamed one is replaced and named in the commit body; if the behaviour it had is gone, stop and ask the Planner.
- Determinism: only `DetRandom` and `det_hash` keyed by the world seed. Integers only in `fes-sim`. No hash-map iteration order.
- **Saves.** A save made with other data is refused by its data hash (`Simulation::load_with`; `tests/old_save.rs`), and this build changes the data, so no save from before it loads and no migration is written. Every new component has a key and a version, and a save made mid-season must load and continue identically.
- Money is conserved: every new payment is a `transfer` between existing accounts or an `Accrual`. Stage 1 adds no new payment.
- Golden hashes change; equality is not a gate. Fixtures are re-recorded once, in Task 9.
- File and function limits of the refactoring standards hold; split a file before it crosses them.
- Each commit leaves the workspace compiling: `cargo check --workspace --all-targets` from `engine/`.
- Gates before each commit, from `engine/`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` for the crates touched, the unit tests of the files touched and every test file the task names. The full suite runs in Task 9.
- Commits follow `Docs/superpowers/agent-rules.md` sections 3 and 4: the co-author line, the commit-batch check by an agent that did not build the commit, commit by path only (`git commit -m "..." -- <paths>`). Never commit `Packages/` or `ProjectSettings/`. Do not push.
- Placeholder numbers are copied from the spec as written. Do not tune them.

## Where the plan departs from the spec

The user approved D1-D11 on 2026-12-15. Those that touch stage 1 (the others are in the drafts file):

| # | Spec | Engine as read | What is built |
|---|---|---|---|
| D4 | F3: one curve for the group | Demand is computed per market cell | Each good keeps its own curve at its own price; the group only moves weight between its members |
| D5 | R5: a holder offers part of its stock | All stock sits on the shelf as lots | The offer changes what the price reads as supply. Everything on the shelf can still be bought |
| D6 | M4: entry and exit read 52 weeks | A facility closes after 5 weeks of unpaid wages | A seasonal facility starts with cash to its next season's end and keeps 52 weeks of costs before it pays dividends |
| D10 | G6: a row on the region's screen | — | The engine exposes views (Task 7). Web screens belong to the pixel UI plan |
| D11 | G8: markets start as if they had run | `start.stock_weeks` seeds shelves | Only goods of R5 (grain) get the even-sale stock; other shelves start as today |

Two more follow from the scope cut: every node of a region shares one calendar (C3 without the village offset), and F6 stays a guideline with no loader check (the spec keeps produce at `base_demand` 12, a city weight of 48 against a cap near 20, and leaves the decision to the acceptance run).

**Weights.** A fresh good's `base_demand` applies in every grade a market sells (`database.rs::grade_demand` splits only the food and drink categories). The spec's F1, F5 and F6 were corrected for this on 2026-12-15: fish `base_demand` 4, group needs counted per market from the cells it carries.

## Review Focus

1. **A season that crosses the calendar new year** (southern warm produce: start 14 + 26 = 40, 30 weeks, so weeks 40 to 69): release continues through week 0 and the harvest index does not change there. Test in Task 2.
2. **A market that reprices every N turns:** spoilage runs every turn in every market, so stock that arrived in the last week of the interval loses one week, not N. Test in Task 4.
3. **A food group with a member missing:** no preserved stock on the shelf, no fresh cell in the market, `canned_food` absent before era 3. The share is defined in each case and nothing divides by zero. Test in Task 5.
4. **Home produce when fresh is dear:** a village with its own produce eats it first even when the fresh share from prices is 0, and buys that much less preserved food. Test in Task 5.
5. **A full market or warehouse at harvest:** what cannot be released stays due and is released later; nothing panics and no cost is lost. Test in Task 3.
6. **A save in the middle of a season:** loads and runs the same turns as the run that was not saved. Test in Task 3.

---

## Task 0: Re-read the anchors

**Files:** none changed.

- [ ] **Step 1:** On the base commit, confirm each anchor exists and does what is written here. Record the result in `.superpowers/sdd/seasons-manor-patronage/anchors.md` (local, not committed).

  | Anchor | What it must still do |
  |---|---|
  | `economy/pricing/reprice.rs` `step`, `Reprice::step_cell` | builds `PriceCell { stock: offered − deposits, supply: deposits, demand }` with `offered = available + sold`; `step` reads `supply + stock × stock_pressure`; calls `decay_loss`, `spoil_with_owners`, pushes `MarketSpoilage` |
  | `economy/pricing/consumption.rs` `Scratch::wish`, `consume_cell` | one wish per cell from `good_base_demand`; eats `min(home_grown, wish.met)` first |
  | `economy/pricing/mod.rs` `close_spoilage` | books spoilage with owners, loss evidence and the tax book's carrying loss |
  | `agents/production/job/output.rs` `emit_costed`, `emit`, `consign_to_market`, `plan_storage` | the only path from a run to stock; allocates `ProductionCost` with `tax_group`, `group`, joint weights and haul |
  | `agents/production/job.rs` `has_output_room`, `make_goods` | room is checked before a run; wages enter `ProductionCost` through `wages_due` |
  | `agents/production/upkeep.rs` `Upkeep::run`, `pay_dividend` | bankruptcy counter; dividends above `dividend_buffer_weeks` |
  | `economy/markets.rs` `WholesaleProjection::price_band` | linear decay `min(permille × weeks, 1000)` behind a cover |
  | `agents/intermediation/agency/offer.rs` `MarketTerms::sales` | the same decay for agency offers |
  | `agents/input_store.rs` `InputStore` | stored inputs by lot; never spoils |
  | `stats/losses.rs` `CarryingLossCause::MarketSpoilage`, `LossClass::{ProducerSpoilage, TraderSpoilage}`; `stats/save.rs` | loss kinds and their saved tags |
  | `agents/start/demand.rs`, `start/spawn.rs`, `start/balances.rs` | the living start sizes facilities from `base_demand` and seeds cash and shelves |
  | `simulation.rs` `load_with`; `world/mod.rs` `load_sections` | a different data hash or a missing section is refused |
- [ ] **Step 2:** List every reader of `market_decay_permille` and `market_decay_cover_weeks`, and where `ProductionCost` is defined and how `allocate` splits it. Task 3 and Task 4 use the list.
- [ ] **Step 3:** If an anchor's behaviour is gone, stop and ask the Planner.

---

## Task 1: Data and loaders

**Files:**
- Modify: `engine/fes-core/src/enums.rs` (`Climate`, `Hemisphere`)
- Modify: `engine/fes-data/src/map.rs`, `defs.rs`, `database.rs`, `goods_tags.rs`
- Create: `engine/fes-data/src/harvest.rs`, `engine/fes-data/src/food_groups.rs`, `engine/fes-data/src/config/seasons.rs`
- Modify: `engine/fes-data/src/config/fields.rs`, `defaults.rs`, `mod.rs`, `parity.rs`
- Modify: `data/free/` and `data/fullscale/`: `map_nodes.csv`, `goods.csv`, `events.csv`, `config.csv`; create `harvest.csv`, `food_groups.csv` in both
- Modify: `engine/fes-sim/src/economy/world_events.rs` and tests that used the two removed events
- Test: `engine/fes-data/tests/seasons_data.rs` (new), `tests/config.rs`, `tests/database.rs`

The decay keys and fields (`market.decay_permille`, `market.decay_cover_weeks`) are **not** touched here; Task 4 removes them with their readers.

**Interfaces (produces):**
- `fes_core::Climate { Warm, Temperate, Cold }`, `fes_core::Hemisphere { North, South }`.
- `MapNodeDef.climate: Option<Climate>`, `MapNodeDef.hemisphere: Option<Hemisphere>` (a blank column is `None`); both enter `compute_hash`.
- `GoodTraits.spoil_permille: i32` (column `spoil_permille`, blank = 0, 0 to 1000).
- `HarvestDef { base_good: i32, climate: Climate, start_week: i32, length_weeks: i32 }`; `GameDatabase.harvests`; `GameDatabase::harvest(base_good, climate) -> Option<&HarvestDef>`; `GameDatabase::is_seasonal(base_good) -> bool`. `start_week` 0 to 51, `length_weeks` 1 to 40.
- `FoodGroupDef { key: String, fresh: i32, preserved: Vec<i32> }` (base-good indices); `GameDatabase.food_groups`.
- Config (key → value): `households.fresh_premium_permille` 1500; `seasons.harvest_year_lead_weeks` 10; `seasons.forecast_lead_weeks` 8; `seasons.drought_permille` 880; `seasons.bumper_permille` 1130; `seasons.keep_spoil_permille` 5; `seasons.min_offer_weeks` 4.

- [ ] **Step 1: Write the failing tests** in `tests/seasons_data.rs`, each for both data sets unless it builds its own source:
  - `harvest_rows_are_the_specs`: `grain` warm (32, 8), temperate (36, 6), cold (38, 4); `produce` warm (14, 30), temperate (24, 16), cold (28, 10); nothing else is seasonal.
  - `a_harvest_row_needs_a_raw_good_and_all_three_climates`: a row for `bread`, a good with two climates, `start_week` 52, and `length_weeks` 0 and 41 each fail with a message naming `harvest.csv` and the good.
  - `spoilage_is_the_specs`: `grain` 1, `produce` 80, `meat` 150, `fish` 250, `flour` 2, every other good 0.
  - `preserved_goods_are_tagged`: exactly `pickles`, `salt_fish`, `sausage`, `cheese`, `canned_food`.
  - `food_groups_are_the_specs`: greens (`produce` | `pickles`, `canned_food`), meat (`meat` | `sausage`), fish (`fish` | `salt_fish`); at era 1 `canned_food` is not loaded and the greens group has one preserved good.
  - `a_food_group_member_must_be_a_household_necessity`, `a_good_sits_in_one_group`, `a_preserved_member_needs_the_tag`: each fails with a message naming `food_groups.csv`.
  - `fish_is_bought_by_households`: `fish` has class necessity, tag `consumer` and `base_demand` 4 in each of its four grades (16 in a city, 8 in a village with Low and Mid); `salt_fish` still sums to 20 over its grades; `produce` still has 12 in each grade.
  - `every_continent_has_a_climate_and_a_hemisphere`; `a_continent_without_one_is_rejected` (message names `map_nodes.csv` and the key).
  - `drought_and_bumper_harvest_are_gone`: `events.csv` has neither key; `mine_collapse` and `festival` remain.
- [ ] **Step 2: Run** `cargo test -p fes-data --test seasons_data`; all fail.
- [ ] **Step 3: Build the loaders** to the interfaces above. `harvest.csv` and `food_groups.csv` are optional files: missing means no seasonal good and no group, so old test sources still load.
- [ ] **Step 4: Edit both data sets.** `harvest.csv` header `good,climate,start_week,length_weeks`; `food_groups.csv` header `group,fresh,preserved` with `|` between preserved goods. `goods.csv`: the new column, the four new `preserved` tags, `fish` as above. `events.csv`: delete the two rows. `config.csv`: add the new keys, each with a one-line comment naming the spec rule.
- [ ] **Step 5: Climate and hemisphere in `map_nodes.csv`.** Columns `climate`, `hemisphere`. If the map file is written by a generator in the repository, make the generator write them from the continent's mean latitude (below 16° warm, below 32° temperate, else cold; south of the equator `south`) and regenerate. If it is hand-kept, set them on continent rows only, in key order: temperate north, warm north, cold north, temperate south, warm south, then again. Say which in the commit body.
- [ ] **Step 6: Run** `cargo test -p fes-data` and `cargo check --workspace --all-targets`; fix what read the removed event rows; commit.

---

## Task 2: The calendar

**Files:**
- Create: `engine/fes-sim/src/seasons/mod.rs`, `engine/fes-sim/src/seasons/calendar.rs`, `engine/fes-sim/src/seasons/calendar_tests.rs`
- Modify: `engine/fes-sim/src/lib.rs`, `engine/fes-sim/src/world/nodes.rs`

**Interfaces (produces):**
- `NodeTable.climate: Vec<Climate>`, `NodeTable.hemisphere: Vec<Hemisphere>`: a node's own value, else its parent's (C1). `NodeTable.calendar_place: Vec<i32>`: the node's `WorldLevel::Region` ancestor (itself if it is a region), else its nation, else itself. Every node of one calendar place has the same calendar.
- In `seasons::calendar`:
  ```rust
  pub struct Harvest { pub index: i32, pub start_turn: i32, pub length: i32, pub shift: i32, pub yield_permille: i32 }
  pub struct Calendar { /* built once per world: seed, lead weeks, per calendar place × seasonal good the base start and length */ }
  impl Calendar {
      pub fn new(seed: u64, nodes: &NodeTable, db: &GameDatabase, config: &SimulationConfig) -> Self;
      /// The harvest whose year holds `turn`. `None` when the good has no season at the node.
      pub fn harvest(&self, node: i32, base_good: i32, turn: i32) -> Option<Harvest>;
      /// 0-based week inside the season of the harvest year that holds `turn`, or `None` outside it.
      pub fn week_in_season(&self, node: i32, base_good: i32, turn: i32) -> Option<i32>;
      /// Weeks from `turn` to the first season start after `turn`. Never 0: in a season's first week it is the gap to the next.
      pub fn weeks_to_next_start(&self, node: i32, base_good: i32, turn: i32) -> Option<i32>;
      /// The last turn at or before `turn` on which a season started (may be before turn 0).
      pub fn last_start(&self, node: i32, base_good: i32, turn: i32) -> Option<i32>;
  }
  pub fn place_offset(seed: u64, nodes: &NodeTable, place: i32, length: i32) -> i32;
  pub fn released(target: i64, length: i32, weeks_done: i32) -> i64;
  ```
- Rules the signatures do not fix:
  - Base of a place and good: `start_week + 26 if south + place_offset`. Harvest year `h` begins at turn `base − lead + 52 × h`; `index = (turn − (base − lead)).div_euclid(52)`. The season of `h` starts at `base + 52 × h + shift` and lasts `length`. With `lead` 10, shift −2 to 2 and length at most 40 a season lies inside its harvest year.
  - `place_offset` (C3): the nation draws −1 to 1 and the region −2 to 2, each from `det_hash::hash(seed, 0, of("seasons.place"), node, 0)` reduced to its range, summed; for `length < 8` the sum is divided by 2 toward zero.
  - `shift` (C4): continent draw + region draw, each −1 to 1, from `DetRandom::for_key(seed, index, of("seasons.shift"), node, base_good as u32)`.
  - `yield_permille` (G4): continent factor × region factor ÷ 1000 rounded down, each factor `900 + (a + b) / 2` with `a`, `b` = `next_int(201)` from `DetRandom::for_key(seed, index, of("seasons.yield"), node, base_good as u32)`. A place that is a nation uses the nation for the region draw.
  - `released` (C5, G3): `target × Σ_{i<weeks_done} min(i + 1, length − i) ÷ Σ_{i<length} min(i + 1, length − i)`, rounded down; `released(target, length, length) = target`.

- [ ] **Step 1: Write the failing tests** in `calendar_tests.rs`:
  - `released_follows_the_triangle`: `released(100, 4, k)` for k = 0..=4 is 0, 16, 50, 83, 100; `released(72, 16, 8) = 36`; `released(7, 6, 6) = 7`.
  - `place_offsets_stay_in_range`: over a generated map, a region's offset for `length` 16 lies in −3..=3 and for `length` 4 in −1..=1.
  - `every_node_of_a_region_shares_its_calendar`: a village, its city and its region return equal `Harvest` values on every turn of two years.
  - `shift_and_yield_stay_in_range`: over 10,000 `(index, place)` pairs, shift in −2..=2 and yield in 810..=1210; the mean yield is within 5 of 1000.
  - `a_harvest_is_the_same_all_year`: for every turn of one harvest year `harvest()` returns the same value; the next turn returns `index + 1`.
  - `the_year_begins_before_the_forecast`: for every place, good and harvest, `start_turn − 8` is not before the turn the harvest year begins.
  - `a_season_that_crosses_the_new_year_keeps_its_index` (Review Focus 1): southern warm produce; `week_in_season` counts 0 to 29 without a break across week 0 and `index` is constant.
  - `a_harvest_year_that_begins_at_the_new_year`: southern temperate grain with offset 0 (base 62, year begins at week 0).
  - `south_is_half_a_year_later`: two places alike but for the hemisphere have bases 26 apart.
  - `gaps_between_starts_are_48_to_56`: `weeks_to_next_start` in a season's first week lies in 48..=56 and a week later is one less; it is never 0.
  - `a_good_without_a_row_has_no_season`.
- [ ] **Step 2: Run** `cargo test -p fes-sim seasons::`; all fail.
- [ ] **Step 3: Build** to the interfaces. `Calendar` is a service (not saved): every value is a function of the seed, the map and the turn.
- [ ] **Step 4: Run** the tests, commit.

---

## Task 3: Standing crop, release and the start

**Files:**
- Create: `engine/fes-sim/src/seasons/crops.rs` (component), `engine/fes-sim/src/seasons/crops_tests.rs`, `engine/fes-sim/src/seasons/harvest_system.rs` (system `seasons.harvest`)
- Modify: `engine/fes-sim/src/agents/production/job.rs`, `production/job/output.rs`, `production/upkeep.rs` (dividend buffer), `agents/start/balances.rs`, `agents/module.rs` (register)
- Test: `engine/fes-sim/tests/seasons_harvest.rs` (new), `tests/save_load_run.rs`

**Interfaces:**
- Consumes: `Calendar` (Task 2), `GameDatabase::is_seasonal`.
- Produces:
  ```rust
  /// `agents.standing_crops`, version 1. Rows follow the facility index.
  pub struct StandingCrops { /* per facility: growing runs, and the harvest in progress */ }
  /// One run's output held as crop: what `emit_costed` would have allocated from.
  pub struct CropRun { pub cell: i32, pub units: i32, pub cost: ProductionCost, pub tax_group: Option<i32>, pub weight: i64 }
  /// What a week's release hands back: units of a cell and the cost that goes with them.
  pub struct Due { pub cell: i32, pub units: i32, pub cost: ProductionCost, pub tax_group: Option<i32>, pub weight: i64 }
  impl StandingCrops {
      pub fn grow(&mut self, facility: usize, run: CropRun);
      pub fn growing(&self, facility: usize, cell: i32) -> i64;
      /// Fixes each cell's target as `total growing units × yield ÷ 1000` rounded down, once per cell, and empties the crop.
      pub fn begin(&mut self, facility: usize, harvest: i32, yield_permille: i32);
      /// Per cell: `released(target, length, weeks_done)` less what was taken, with its share of the stored cost.
      pub fn due(&self, facility: usize, length: i32, weeks_done: i32) -> Vec<Due>;
      /// Marks `units` of a cell as taken (at most what is due).
      pub fn take(&mut self, facility: usize, cell: i32, units: i32);
      pub fn harvest_in_progress(&self, facility: usize) -> Option<i32>;
  }
  ```
- A facility is seasonal when any output of its recipe is a seasonal good; its calendar is that good's at the facility's node.
- Cost: the whole stored cost of a cell is spread over its target units, whatever the yield. Each release takes `cost × units released so far ÷ target` less what earlier releases took, so the releases sum to the stored cost exactly. When a cell's target is 0 its stored cost is booked at `begin` as a loss of class `ProducerSpoilage` through the path market spoilage uses for an owner's units. Haul is added at release, as `emit_costed` adds it to a run's output.
- Release: the system asks the output path how many units of each `Due` it can place (market first, then the facility's warehouse room, as a run's output is placed) and takes only those. The rest stays due and is offered again every week until the next `begin`; what is still due then is booked as the loss above.

- [ ] **Step 1: Write the failing tests** in `crops_tests.rs`:
  - `the_target_is_fixed_on_the_total`: 52 runs of 1 unit at 900‰ give a target of 46, not 0.
  - `releases_sum_to_the_target_and_the_cost`: a crop of 100 units with cost 1,003 at yield 1210‰ over a 6-week season releases 121 units and 1,003 of cost in total, week by week as `released` gives.
  - `a_failed_cell_books_its_cost`: target 0 leaves nothing due and reports the whole cost as lost.
  - `what_is_not_taken_stays_due`.
- [ ] **Step 2: Write the failing tests** in `tests/seasons_harvest.rs`:
  - `a_seasonal_farm_puts_nothing_on_the_market_outside_its_season`: over the weeks before the season its market lots do not grow, its crop does, and it pays the same wages and upkeep as an unseasonal copy of itself (G1, G2).
  - `the_harvest_is_the_crop_times_the_yield`: the units released over a season sum, per cell, to `crop × yield ÷ 1000` rounded down (G3).
  - `what_grows_in_the_season_waits_for_the_next_harvest`.
  - `an_unaided_week_grows_less`: with the aid redesign's rule, a week without the aid adds less (or a lower grade) to the crop (G2).
  - `production_is_counted_in_the_week_of_release`: `production_evidence` has no output observation for the farm in a growing week and has one in a release week (G3).
  - `a_crop_is_not_stock`: a bankruptcy seizure, a bank's collateral count and the spoilage pass do not see the crop (G2).
  - `released_units_carry_their_cost`: the inventory basis of a season's lots sums to the production cost of the runs that grew them, and the facility's tax book sees the same total.
  - `a_full_market_holds_the_harvest_back` (Review Focus 5): with no room, nothing is released and nothing panics; when room opens the due units arrive with their cost.
  - `a_new_world_starts_mid_year` (G8, D11): at turn 0 each seasonal farm holds `weekly output × (0 − last_start)` weeks of crop when it is outside its season, a farm inside its season has a harvest in progress with `released(target, length, weeks done)` already taken, every grain market holds `yearly harvest of the farms that sell there × weeks_to_next_start ÷ 52`, and every seasonal farm has cash for its wages and upkeep to the end of its next season.
  - `a_seasonal_farm_keeps_a_year_of_costs` (D6): it pays no dividend while its cash is under 52 weeks of costs; an unseasonal one still uses `dividend_buffer_weeks`.
  - In `tests/save_load_run.rs`, `a_save_in_mid_season_continues_the_same` (Review Focus 6): save at a turn inside a grain season, load, run 30 turns; the world hash equals the unsaved run's.
- [ ] **Step 3: Run** them; all fail.
- [ ] **Step 4: Crop component and the production hook.** In `emit_costed` a seasonal facility's outputs become `CropRun`s; nothing is consigned or stored, `has_output_room` is not asked for them, and the wage basis counts the grown units as handed.
- [ ] **Step 5: `seasons.harvest`**, phase `Production`, order `sim_order::EARLY`: for each seasonal facility, `begin` in the first week of its season, then place what is `due` and `take` it, and record the production observation for the units placed.
- [ ] **Step 6: The start and the dividend buffer.**
- [ ] **Step 7: Run** the tests and `cargo test -p fes-sim --test systems_production --test living_start --test start_spawn --test coin_conservation`, commit.

---

## Task 4: Spoilage by good

**Files:**
- Create: `engine/fes-sim/src/seasons/spoilage.rs` (arithmetic and system `seasons.spoilage`), `engine/fes-sim/src/seasons/spoilage_tests.rs`
- Delete: `engine/fes-sim/src/economy/pricing/decay.rs`; replace `engine/fes-sim/tests/stock_decay.rs` with `tests/spoilage.rs`
- Modify: `engine/fes-sim/src/economy/pricing/reprice.rs` and `pricing/mod.rs` (the decay leaves the price pass; `close_spoilage` is called by the new system), `economy/markets.rs` (`WholesaleProjection`), `agents/intermediation/agency/offer.rs` (`MarketTerms`), `agents/input_store.rs`, `stats/losses.rs`, `stats/save.rs`
- Modify: `engine/fes-data/src/config/` (remove `market_decay.rs`, its fields, defaults and parity rows), both `config.csv`

**Interfaces (produces):**
- `pub fn spoil_week(units: i64, permille: i32, rng: &mut DetRandom) -> i64`: `units × permille ÷ 1000` rounded down, plus one more unit with a chance of the remainder in permille.
- `pub fn survival_permille(permille: i32, weeks: i32) -> i64`: 1000 multiplied `weeks` times by `(1000 − permille) ÷ 1000`, rounded down at each step. Fish: 750, 562, 421, 315 for 1 to 4 weeks.
- `InputStore::spoil(&mut self, facility: usize, good: i32, units: i64) -> Vec<InputLot>` (oldest lots first).
- `CarryingLossCause::StoreSpoilage`, with a new saved tag; existing tags keep their numbers.
- System `seasons.spoilage`, phase `Markets`, ordered after `economy.pricing`. **Every turn, in every market whatever its cadence**, for each cell whose good has `spoil_permille > 0`: `spoil_week` on the cell's physical units, keyed `DetRandom::for_key(seed, turn, of("seasons.spoil"), cell, 0)`, removed with `spoil_with_owners` and booked as the decay was. Then each facility's input store, keyed by facility and good, booked as `StoreSpoilage` against the facility. A unit is in one holder when the system runs, so it spoils at most once a week; what households bought this turn has left the shelf (R7).
- `WholesaleProjection::price_band` and `MarketTerms::sales` lose the cover and use `1000 − survival_permille(spoil, weeks)` as the loss.
- `market.decay_permille` and `market.decay_cover_weeks` are removed from data and config; a config file that still has them is an error naming `goods.csv spoil_permille`.
- Not built: spoilage of cargo and of the player's cart (deferred).

- [ ] **Step 1: Write the failing tests** in `spoilage_tests.rs` and `tests/spoilage.rs`:
  - `whole_lots_lose_the_rate`: 1000 units at 80‰ lose 80; 1000 at 250‰ lose 250.
  - `small_lots_lose_the_rate_on_average`: 5 units at 80‰ over 10,000 keys lose 0 or 1, with a mean of 0.4 ± 0.02.
  - `survival_compounds`: fish 750, 562, 421, 315; grain over 46 weeks equals the same loop written out in the test.
  - `a_good_at_zero_never_spoils`; `grain_loses_a_thousandth`.
  - `there_is_no_cover`: a market with one week of demand in fish still loses a quarter.
  - `a_slow_market_spoils_every_week` (Review Focus 2): a market that reprices every 4 turns, with 1000 fish put on its shelf on the last turn of the interval, has lost 250 one turn later, and the same stock left for 4 turns has 315 to 317 left.
  - `what_is_bought_this_week_does_not_spoil` (R7).
  - `the_input_store_spoils`: a salter's stored fish loses 250‰ a week, booked as `StoreSpoilage` against the facility; its stored salt loses nothing.
  - `goods_moved_from_shelf_to_store_spoil_once`: fish delivered to a salter's store in a turn is counted once in that turn's losses.
  - `a_crop_does_not_spoil` (G2).
  - `the_dealer_expects_the_compound_loss`: `price_band` for fish cleared in 2 weeks nets revenue on 562‰ of the units.
  - `the_seller_expects_the_loss`: `MarketTerms::sales` for fish with nothing ahead in the queue, funded sales of at least 1000 and the first clearance one week away plans 750 of 1000 units sold.
  - `the_old_decay_keys_are_rejected` (in `fes-data`).
  - `a_store_spoilage_loss_is_saved_and_loaded`: save in the turn after an input store spoiled; the loaded loss evidence equals the saved.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.** Remove the decay from `step_cell` and the config fields with every reader on Task 0's list.
- [ ] **Step 4: Run** the tests and `cargo test -p fes-data -p fes-sim --test systems_pricing --test input_store --test opening_wholesaler --test serde_roundtrip`, commit.

---

## Task 5: Fresh first

**Files:**
- Create: `engine/fes-sim/src/economy/pricing/fresh.rs`, `engine/fes-sim/src/economy/pricing/fresh_tests.rs`
- Modify: `engine/fes-sim/src/economy/pricing/consumption.rs` (`Scratch.group_mul`, `wish`), `economy/pricing/mod.rs` (`scratch`)
- Test: `engine/fes-sim/tests/fresh_first.rs` (new), `tests/requests_town.rs`, `tests/start_demand.rs`

**Interfaces (produces):**
```rust
/// F2: 1000 while `ratio ≤ 1000`, 0 from `premium`, a straight line between.
pub fn fresh_share_permille(ratio_permille: i64, premium_permille: i64) -> i64;
/// The fresh good's price over its anchor, divided by the same of the preserved goods averaged by shelf units.
/// `None` when no preserved unit is on the shelf.
pub fn price_ratio_permille(fresh: (i64, i64), preserved: &[(i64, i64, i64)]) -> Option<i64>;
/// F4: the share is at least what the household's own produce covers of the group's need.
pub fn with_home_produce(share_permille: i64, home_units: i64, need_units: i64) -> i64;
/// Multipliers (permille) for the fresh and the preserved members: `need × share ÷ fresh weight` and `need × (1000 − share) ÷ preserved weight`.
pub fn group_mul_permille(fresh_weight: i64, preserved_weight: i64, share_permille: i64) -> (i64, i64);
```
- `Scratch.group_mul: Vec<i64>` per cell, raw Fx, `Fx::ONE` for a good in no group; `wish` multiplies `weekly_base` by it.
- A base good's price ratio in a market is its grade cells' `price ÷ anchor` averaged by shelf units (the lowest grade's when the shelf is empty). A weight is the sum of the good's `base_demand` over the grade cells that market carries (four in a city, Low and Mid in a village); the need is the sum of the group's weights in that market.
- `with_home_produce(share, home, need) = max(share, min(1000, home × 1000 ÷ need))`, and `share` when `need` is 0. `home` is the households' `home_grown` of the fresh good in that market; `need` is the fresh good's weekly wish in units at share 1000.
- Cases: no preserved unit on the shelf → share 1000; no fresh cell in the market → share 0; preserved weight 0 (no preserved good loaded) → the fresh good keeps `Fx::ONE`.
- `demand_forecast::at_anchor` and the start solver keep every multiplier at `Fx::ONE`: the start is sized from the data's weights (F5). F6 has no check in code.

- [ ] **Step 1: Write the failing tests:**
  - `fresh_tests.rs`: `the_share_is_a_straight_line` (800 → 1000, 1000 → 1000, 1250 → 500, 1500 → 0, 2000 → 0); `multipliers_keep_the_need` (weights 15 and 20: share 1000 → (2333, 0); 500 → (1166, 875); 0 → (0, 1750); in each case `15 × fresh + 20 × preserved` is within 20 of 35,000); `the_ratio_weighs_preserved_goods_by_the_shelf` (fresh 12 over 10; preserved (8, 10, 30) and (11, 10, 10) → 1200 × 1000 ÷ 875 = 1371); `home_produce_lifts_the_share` (`with_home_produce(0, 30, 100) = 300`, `(500, 30, 100) = 500`, `(0, 150, 100) = 1000`, `(400, 10, 0) = 400`).
  - `tests/fresh_first.rs`: `cheap_fresh_fish_empties_the_salt_fish_wish`; `dear_fresh_fish_moves_the_wish_to_salt_fish` (fresh at 1.5 times its anchor against salt fish at its anchor); one test for each case of a missing member (Review Focus 3); `a_good_outside_the_groups_is_untouched` (bread, cheese); `home_produce_is_eaten_when_fresh_is_dear` (Review Focus 4: produce at twice its anchor, a village whose home produce covers half its greens need eats all of it and wishes for half the pickles it would without it).
  - `tests/requests_town.rs`: `a_town_does_not_ask_for_a_preserved_good_nobody_wishes_for`.
  - `tests/start_demand.rs`: `the_start_sizes_fisheries_for_fresh_and_salted_fish` (F5): at turn 0 the fisheries' weekly fish output is within 5% of the households' fish wish at anchor prices plus the salters' weekly fish input.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.** `scratch` fills `group_mul` per market from the prices, shelves and home-grown units at the start of the pass.
- [ ] **Step 4: Run** the tests and `cargo test -p fes-sim --test systems_pricing --test household_reach --test economy_health`, commit.

---

## Task 6: Kept stock is offered until the next harvest (R5)

**Files:**
- Create: `engine/fes-sim/src/seasons/offer.rs`
- Modify: `engine/fes-sim/src/economy/pricing/reprice.rs` (`step_cell`)
- Test: `engine/fes-sim/tests/seasons_offer.rs` (new)

**Interfaces (produces):**
- `pub fn kept_offer(stock: i64, weeks_to_next_start: i32, min_weeks: i32) -> i64`: `stock ÷ max(weeks_to_next_start, min_weeks)`, rounded up when `stock > 0`.
- A cell is a kept cell when its good is seasonal and its `spoil_permille` is at most `seasons.keep_spoil_permille`. In stage 1 that is grain.
- In `step_cell`, for a kept cell the price cell is built as `supply = kept_offer(offered, weeks, seasons.min_offer_weeks) × elapsed weeks of the level` and `stock = 0`, where `offered = available + sold` as today (so this period's deposits are inside it and are not counted again) and `weeks` is `Calendar::weeks_to_next_start` at the market's node. Every other cell is built as today.
- Nothing else changes: all units stay on the shelf and can be bought (D5).

- [ ] **Step 1: Write the failing tests:**
  - Unit: `kept_offer(1200, 30, 4) = 40`; `kept_offer(1200, 2, 4) = 300`; `kept_offer(10, 30, 4) = 1`; `kept_offer(0, 30, 4) = 0`.
  - `tests/seasons_offer.rs`: `a_harvest_does_not_crash_the_grain_price` (a year's grain for the market's demand consigned through `consign_owned` in one week, 46 weeks before the next start: after 4 price steps the price is above 0.8 of the anchor; with `seasons.keep_spoil_permille` set to 0 the same run falls below it); `a_market_with_a_years_grain_sits_at_its_anchor` (stock equal to demand × weeks to the next start holds the price within 5% of the anchor over 8 steps); `produce_is_priced_on_its_whole_stock`; `a_slow_market_offers_for_each_elapsed_week` (a market repricing every 4 turns reads 4 weeks of offer against 4 weeks of demand).
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.**
- [ ] **Step 4: Run** the tests and `cargo test -p fes-sim --test systems_pricing --test price_gap_band --test economy_health`, commit.

---

## Task 7: Views for the web

**Files:**
- Create: `engine/fes-sim/src/views/seasons.rs` (or beside the existing views if they are one file)
- Modify: `engine/fes-wasm/src/lib.rs`
- Test: `engine/fes-sim/tests/views_web.rs`, `tests/js_safe_integers.rs`, `engine/fes-wasm/tests/node.rs`

**Interfaces (produces):**
- `calendar_view(sim, node) -> Vec<SeasonRow { good, start_week, length, weeks_to_start, in_season }>`
- `forecast_view(sim, node) -> Vec<ForecastRow { good, shift, band, drought, bumper }>`: a row exists from `seasons.forecast_lead_weeks` before the season's start to its end (G6). `band` is `Poor` under 950‰, `Good` over 1050‰, else `Fair`; `drought` is yield under `seasons.drought_permille`, `bumper` over `seasons.bumper_permille`. Computed from the calendar; nothing is saved.
- `crop_view(sim, facility) -> Vec<CropRow { good, grade, growing, target, released }>` for the player's own facilities.

- [ ] **Step 1: Write the failing tests:** one per view against a world set up as in Task 3; `the_forecast_appears_eight_weeks_ahead_and_not_before`; `band_and_flags_at_their_edges` (949, 950, 1050, 1051; 879, 880, 1130, 1131); every number is JS-safe.
- [ ] **Step 2: Run, build, run again,** then `cargo test -p fes-wasm`, commit.

---

## Task 8: Forecast checks F10 and F16

**Files:**
- Create: `engine/fes-forecast/src/season_price.rs`
- Modify: `engine/fes-forecast/src/report.rs`, `lib.rs`
- Modify: `Docs/superpowers/specs/2026-12-12-formula-checks-design.md` and `.ko.md` (two sections after 5.14)
- Test: `engine/fes-forecast/tests/season_price.rs`

Needs the formula-check branch (`claude/formula-checks-f8`) merged into the base; if it is not, stop and ask the Planner.

**Interfaces (produces), each printed per era by `fes-forecast check` with a CSV section of its own:**
- **F10** `price_path(climate, good) -> [f64; 52]`: the price ratio to the anchor when a holder is indifferent between selling now and a week later: it rises by `storage + spoil` a week from the season's end to the next season's start, and its level is set so that the year's sales at those prices equal the harvest (demand by F1's curve). Prints the low, the high and their ratio.
- **F16** `weather() -> Weather { drought: f64, bumper: f64, drought_price: f64 }`: the shares of harvests under 880‰ and over 1130‰, exact from G4's distribution, and the isolated price in a drought year from F1's curve.

- [ ] **Step 1: Write the failing tests:** a path with storage 3‰ and spoil 1‰ over 46 lean weeks rises by `1.004^46 = 1.2016`; with spoil 80‰ and a 16-week season it rises by `1.083^36`; `weather()` equals an enumeration in the test: the frequency of each single factor over its 201 × 201 draws, then every pair of factors weighted by both frequencies with the product divided by 1000 and rounded down, which gives drought 24,819,377 and bumper 19,179,843 of 1,632,240,801 (1.52% and 1.18%).
- [ ] **Step 2: Run, build, run again.**
- [ ] **Step 3: Run** `fes-forecast check` on both data sets, paste the new sections' lines into the commit body, add the two spec sections, commit. Do not change any placeholder.

---

## Task 9: The acceptance run and the records

**Files:**
- Create: `engine/fes-sim/tests/seasons_three_years.rs`, `engine/fes-sim/src/seasons/sold_out.rs` (the counter, with unit tests)
- Modify: fixtures re-recorded by `fes-golden`; `Docs/GDD/03_Decisions.md` and the GDD pages that describe harvest, storage and food

**Interfaces (produces):**
- `pub fn longest_sold_out(weeks: &[bool]) -> usize`: the longest run of `true`.
- A staple is sold out in a market in a week when, at the end of the turn, the shelf holds no unit of any grade of it and that week's demand for it was above 0. Staples: `grain`, `flour`, `bread`, `porridge` (those of them the era loads). Markets: every market that trades; a village absorbed into a core is counted once, at its core.

- [ ] **Step 1: Write the tests.** Unit: a run of 8 passes the limit and a run of 9 fails it. `three_years_of_seasons_hold_together`, for `data/free` and `data/fullscale`, 156 turns, asserting each week: no money residual (the check of `tests/coin_conservation.rs`); no negative stock, crop or store; and at the end: `longest_sold_out` is at most 8 for every staple in every market; every seasonal farm released a harvest in each full harvest year; no seasonal farm went bankrupt in its growing weeks. Put the full-scale case in the nextest full-scale group.
- [ ] **Step 2: Run it.** A failure is a bug to fix in the task that owns the rule (name it in that fix's commit), not a number to tune. If it cannot pass without changing a placeholder, stop and bring the Planner the week, the node and the figure.
- [ ] **Step 3: Re-record the fixtures, then run the full suite** from `engine/` and the package gate on that final tree. List every changed expectation in the commit body.
- [ ] **Step 4: Decisions.** Add one decision each for: the harvest calendar and the forecast; spoilage by good and the end of `market.decay`; fresh first and the three food groups (with fish at `base_demand` 4); grain offered until the next harvest. Each names the spec, this plan, the departures that apply and what is deferred. Update the GDD pages the decisions change.
- [ ] **Step 5: Commit.** Do not push.

---

## Planner checks (not builder tasks)

- After Task 1: the climate map by continent is shown to the user before Task 2 starts.
- After Task 5: run F12 on the base's data and compare with the spec's F5 table.
- After Task 6: F10 against the grain price path of a 1-year run.
- After Task 9: the produce price over the three years is shown to the user, who decides F6 (keep produce at 12 or lower it).
- After Task 9: the spec's section 10 is rewritten with what is now known; the deferred table above and stages 2 and 3 are offered to the user.
