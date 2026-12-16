# Forecast at the Output Market Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Year-3 raw price convergence reaches the spec's 80% on free-mode seeds 1-3. The quarterly demand forecast must plan each maker at the market it actually sells to, so raw gluts in market towns stop growing.

**Architecture:**
- Production sells a village's raw output at the market town (economy-flow 12.3) and reads that town cell's plan.
- The forecast maps the same makers to the village's own cell, so its cut is never read. The town cell keeps the default plan of 1.0 and its stock grows without end.
- The fix makes the forecast take each maker's output cells from the production `Lines`, which are the one source of truth for where output goes.
- The price-gap measure gains the trip's cost per unit that the spec names.
- A bounded re-measure follows.

**Tech Stack:** Rust workspace `engine/` (fes-sim, fes-golden, fes-wasm); TypeScript web app `web/`.

**Spec:** `Docs/superpowers/specs/2026-11-15-economy-flow-design.md`, sections 9 (success test) and 12.3 (village raws sell at the market town). Living-start constraints come from `Docs/superpowers/specs/2026-11-16-living-start-design.md`.

**Diagnosis:** taken by the planner on 2026-11-19 at 415dd26, free mode.

| Kind | Failing entries (seeds 1/2/3) | What it looks like |
|---|---|---|
| A | 22 / 23 / 22 | A heavy raw (ore, timber, clay, stone, livestock, fibre, grain, fish) is glutted in one city: 3k-46k units at the floor price 3. A road neighbour has none, at 12-300. |
| B | 11 / 9 / 14 | Exclusive raws (salt, saffra, solith, mirel) have no stock at either end, and their prices drift apart. |
| C | 7 / 8 / 6 | Mixed cases. |

- **Glut growth.** Seed 1 `aur_n1_r1_c2` timber produced 4,138 a quarter at plan 1000‰. Its stock grew 9k (turn 1) → 21k → 34k → 46k → 58k (year 4).
- **Village cells.** The village cells of those makers were planned at 100‰ (the forecast minimum), and nothing read them.
- **Ruled out:**
  - Household consignment: it was 0 in every glut cell.
  - `production.forecast_min_permille` 0: 97/102/96 of 140 pass, no change.
  - Merchants ×2.5: the gaps narrow (timber 45 vs 3 → 15 vs 3), but 102/96/101 pass.

## Global Constraints

- **Allowed changes:**
  - The forecast's maker mapping (Task 2).
  - The price-gap measure in `engine/fes-sim/tests/common/price_gap.rs` (Task 1).
  - The single config lever `production.forecast_min_permille` (Task 3, values 100, 50 or 0 only).
  - Scenario warm-ups (Task 2, only if a scenario golden drops below 1.3 × target).
  - Nothing else in economy rules, config or catalogue numbers.
- **Success test (spec 9, unchanged):**
  - Year-1 bankruptcies under 10%.
  - No later year above 20%.
  - Bread, clothes and hand tools traded every year.
  - Compare actual freight volume with transport demand and use any shortfall to assess the need for cart production.
  - At least 80% of year-3 (pair, good) raw price entries pass.
  - Bench worst under 500 ms (web/bench/ceiling.json).
- **Living start (spec 6):** arrival gaps above the trade band stay at or above 30% on seeds 1-3.
- **Fixtures:** re-records are approved. Re-record once per task that changes results:
  - engine: `cd engine; cargo run --release -p fes-golden -- record --fixtures fixtures --all`;
  - web: the `write_web_fixtures` test.
  - Say which fixtures changed and why.
- **Engine gates** (`RUST_TEST_THREADS=1`, `CARGO_BUILD_JOBS=4`; run long commands one at a time; Git Bash for the length script):
  - `cargo fmt --check`;
  - `cargo clippy --all-targets --all-features -- -D warnings`;
  - `cargo test --release --all-features --no-fail-fast`;
  - `cargo check -p fes-sim --target wasm32-unknown-unknown`;
  - `bash scripts/check_file_length.sh` (1,000 lines max per .rs file);
  - all seven fes-golden checks: default, `--steps`, and `--runs` for Default_Seed2, Default_Seed3, NoBills, Default_Seed1_ThirtyYears `--until 520`, and Default_Seed1_Living.
- **Web gates** (in `web/`; wasm-bindgen 0.2.100 from `.superpowers/sdd/2026-11-16-living-start/task-11b-tools/` on a process-local PATH):
  - `npm run lint`;
  - `npm run wasm`;
  - `npm run typecheck`;
  - `BROWSER_CHANNEL=chrome npx vitest run --no-file-parallelism`;
  - `BROWSER_CHANNEL=chrome npm run test:ui`;
  - `npm run build`, then `BROWSER_CHANNEL=chrome npm run capture` (capture uses dist);
  - `BROWSER_CHANNEL=chrome npm run smoke`.
- **Bench:** run last and alone: `web/bench`: `npm run wasm; node run-bench.mjs`.
- **Git:**
  - Commit by path only (`git add -- <paths>; git commit -- <paths>`); never `git add -A`.
  - Never stage `Packages/`, `ProjectSettings/`, `.serena/`, `.superpowers/`, `Docs/superpowers/plans/2026-11-11-ui-assets*`, `Docs/assets/*`, `web/public/assets/*` or `web/scripts/pixel-fit.mjs`.
  - No push. Never stash, reset or switch branches.
  - Add a Co-Authored-By trailer for the builder's model.
- **Code and text:**
  - English code.
  - Player-facing text, if any changes, in all 21 languages.

## Review Focus

1. **Player-owned facilities.** The forecast still skips them, so their plan is never written. Test `player_facilities_are_not_planned` (Task 2).
2. **No output market.** A facility whose output line has no market (cell -1) is not listed as a maker, and nothing panics. Test `facility_without_output_market_is_skipped` (Task 2).
3. **Outputs selling in different places.** A maker whose outputs sell at different markets (one at the town, one at the village) is keyed by its first output's production cell, and each output line keeps its own production cell. Test `each_output_line_keeps_its_production_cell` (Task 2). It uses a synthetic two-output recipe if the catalogue has none.
4. **Saves.** Loading a save made before the fix gives the same world as before the fix. The plan vector's shape is unchanged, and the save/load round-trip tests stay green (Task 2 gates).
5. **Turn time.** A quarter turn now builds the production `Lines` once more. Bench worst stays under 500 ms (Task 2 and Task 3 bench).

---

### Task 1: Price-gap measure counts the trip's cost per unit

The spec says transport cost includes "the trip's cost per unit, as a merchant weighs them". Merchants weigh `turns × upkeep` of the trip (`merchants/job_search.rs` `weigh_route`, `count_trip_costs`). The measure leaves this out today.

**Files:**
- Modify: `engine/fes-sim/tests/common/price_gap.rs`
- Test: create `engine/fes-sim/tests/price_gap_band.rs` (`mod common;` like the other users of `common/`).

**Interfaces:**
- Produces:
  - `pub fn allowed_gap(per_unit: f64, toll: f64, base_fee: f64, trip_upkeep: f64, lot: f64, spread: f64, dearer: f64) -> f64` in `common/price_gap.rs`. It returns `per_unit + toll + (base_fee + trip_upkeep) / lot + spread * dearer`.
  - `price_gap` calls it with `trip_upkeep = merchant_upkeep[2] as f64 * travel_turns[r] as f64`, using the same middle merchant level as `lot_of`.

- [ ] **Step 1: Write the failing test** `allowed_gap_counts_trip_upkeep_per_unit` in `engine/fes-sim/tests/price_gap_band.rs`:

```rust
assert_eq!(allowed_gap(3.0, 2.0, 50.0, 150.0, 100.0, 0.25, 40.0), 3.0 + 2.0 + 2.0 + 10.0);
assert_eq!(allowed_gap(3.0, 2.0, 50.0, 0.0, 100.0, 0.25, 40.0), 3.0 + 2.0 + 0.5 + 10.0);
```

- [ ] **Step 2:** Run `cargo test --release -p fes-sim --test price_gap_band`. It should fail because `allowed_gap` is not defined.
- [ ] **Step 3:** Implement `allowed_gap`. Use it in `price_gap`, and update the doc comment to name the trip upkeep.
- [ ] **Step 4:** Run the test; it should pass. Then run `cargo test --release -p fes-sim --test economy_health -- --nocapture` and `--test living_start -- --nocapture`. Record year-3 pass counts and arrival gaps per seed.
  - If any seed's arrival gaps drop below 30%: stop, report BLOCKED with the numbers, and commit nothing.
- [ ] **Step 5:** Update the numbers in the comments of `economy_health.rs` and `living_start.rs`. No fixture changes, since the measure is test-only. Run all engine gates.
- [ ] **Step 6:** Commit "Economy health: price gaps count the trip's upkeep".

### Task 2: The forecast plans makers where they sell

**Files:**
- Modify: `engine/fes-sim/src/agents/demand_forecast.rs`:
  - `execute`, about line 105;
  - `list_makers` / `list_maker`, about lines 230-290;
  - `add_lines`, about line 296.
- Test: create `engine/fes-sim/tests/forecast_output_market.rs`.

**Interfaces:**
- Consumes: `crate::agents::production::lines_of(ctx: &SimContext) -> Lines` and `Lines { start, cell, is_input, .. }` (`production/lines.rs`). Output lines have `is_input == 0`.
- Produces:
  - `pub(crate) fn output_cells(lines: &Lines, f: usize) -> impl Iterator<Item = i32> + '_` in `production/lines.rs`. It yields the `cell` of facility `f`'s output lines, in recipe order.
  - The forecast's makers are keyed by the first output cell (skipped when `< 0`). Their output lines are `output_cells`.
  - Fed (input and aid) lines keep `find_nearest_market`, which is what production's `cell` holds for inputs.

- [ ] **Step 1: Write the failing tests** in `forecast_output_market.rs`. Use free mode, seed 1 and `SimulationBuilder::from_data(&FileDataSource::new(free_data_dir()), 1)`.
  - `village_raw_makers_are_planned_at_the_town_they_sell_to`:
    - Pick a non-player village facility whose output cell lies in its parent city (`output_market.rs` `village_outputs` shows how).
    - After the build (prehistory and warm-up included), set that town cell's `MarketStore::stock` to 1_000_000 through `sim.world_mut()`, then step 13 turns, so one quarterly forecast runs.
    - Assert `DemandForecast.plan[town_cell] == config.forecast_min_plan.raw()`.
  - `player_facilities_are_not_planned`: build a player facility the way `agents_society.rs` and `money_commands.rs` do (`OWNER_PLAYER`), at a node where no NPC facility sells the same output. Its output cell keeps plan `Fx::ONE_RAW` after 13 turns, even with that cell's stock at 1_000_000.
  - `facility_without_output_market_is_skipped`: a facility with no output market doesn't panic. Use a recipe output no market carries, or a synthetic one through the in-memory data source pattern in `output_market.rs`. The forecast lists no maker for it.
  - `each_output_line_keeps_its_production_cell`: for a two-output recipe, the forecast's output lines equal `output_cells`. Test it through `output_cells` and a synthetic recipe if the catalogue has none.
- [ ] **Step 2:** Run `cargo test --release -p fes-sim --test forecast_output_market`. The first test should fail: the plan stays 1.0.
- [ ] **Step 3:** Change the forecast.
  - In `execute`, after the quarter check, call `let lines = super::production::lines_of(ctx);` before borrowing `ctx.world` mutably. Pass `&lines` to `list_makers`.
  - In `list_maker`, take the maker cell from `output_cells(lines, f)`, not from `find_nearest_market`.
  - In `add_lines`, give output lines their production cells.
  - Keep player and primary filters as they are.
- [ ] **Step 4:** Run the new tests; they should pass. Then run `--test output_market`, `--test systems_production`, `--test economy_health -- --nocapture` and `--test living_start -- --nocapture`. Record:
  - year-3 pass per seed and its A/B/C split (`.superpowers/sdd/2026-11-16-living-start/probe-gap.rs.txt` shows the split);
  - glut size of seed 1 `aur_n1_r1_c2` timber at years 1-3;
  - every other economy_health criterion;
  - arrival gaps.
- [ ] **Step 5:** Re-record fixtures (engine and web). Run the scenario tests.
  - If a scenario golden drops below 1.3 × target, raise that scenario's `warmup_weeks` (data/scenarios/*.ron) to the shortest value that clears it.
  - Then update the golden pins, web goldens and `web/scripts/capture.mjs` score.
  - Re-pin consignment/preview values with a comment saying better or worse.
- [ ] **Step 6:** Run all engine and web gates, then the bench alone.
- [ ] **Step 7:** Commit "Forecast: plan makers at the market they sell to".

### Task 3: Re-measure; one bounded lever; close or keep OPEN

**Files:**
- Modify: `engine/fes-sim/tests/economy_health.rs`: the `OPEN` list and its comments, about lines 270-280.
- Modify (only if Step 2 picks a new value): `data/free/config.csv` and `data/fullscale/config.csv` with `production.forecast_min_permille`.
- Modify: DEC-139 in `Docs/GDD/03_Decisions.md` (and its line in `Docs/GDD/systems/SYS_MARKETS.md`, plus a `Docs/GDD/CHANGELOG.md` entry), with the new numbers.

- [ ] **Step 1:** At Task 2's HEAD, record per seed:
  - year-3 pass and its A/B/C split;
  - later-year and year-1 bankruptcy;
  - carts;
  - arrival gaps;
  - consignment dry weeks.
- [ ] **Step 2:** Only if year-3 is under 80% on any seed and the A entries still show growing gluts, probe `production.forecast_min_permille` at 50, then 0, using a scratch copy of the data, with at most 6 full economy_health runs.
  - Adopt a value only if every other success criterion and the 30% arrival gap still hold.
  - Otherwise keep 100.
- [ ] **Step 3:** If all three seeds reach 80%, move "price gaps" from `OPEN` to the asserted criteria (`OPEN` becomes empty or is removed) and assert it.
  - Otherwise keep it OPEN with current numbers and the A/B/C split.
  - Kind B (exclusive raws with no supply in reach) goes to step 3b, as spec 9 says.
- [ ] **Step 4:** If Step 2 changed config, re-record fixtures and update the scenario pins as in Task 2 Step 5. Run all engine and web gates and the bench three times.
- [ ] **Step 5:** Commit "Economy health: year-3 price convergence after the forecast fix".

## Not in this plan

- Kind B distribution (exclusive raws with no supply in reach): step 3b.
- Merchant capacity or margin changes: the ×2.5 probe showed they narrow gaps but do not change the pass rate.
- Price runaway at cells with demand and no supply (salt 5,954 → 9,999 cap): step 3b, with kind B.
