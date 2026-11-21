# Market Stock Decay Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Year-3 raw price convergence reaches the spec's 80% on free-mode seeds 1-3. Unsold raw stock above a few weeks of demand shrinks a little each week (storage loss), so raw gluts in market towns drain.

**Architecture:**
- Raw gluts of 4-10k units still sit at the floor price 3 next to cities with none. They stay at 3.7-7.3k units even with production planned to 0, so nothing drains them.
- Each due market cell, after its price step, loses a share of the raw stock that is above `cover` (weeks of its own weekly demand). Stock at or below cover is never touched.
- The loss goes through the existing `MarketStore::spoil` (proportional consigned rule, no coins paid). It is already written and tested in `tests/consignment.rs`, but nothing calls it yet. Nothing new is saved.
- The user chose this over merchants carrying more (the x2.5 probe did not change the pass rate) and over producers closing.

**Tech Stack:** Rust workspace `engine/` (fes-data, fes-sim, fes-golden, fes-wasm); TypeScript web app `web/`.

**Spec:** `Docs/superpowers/specs/2026-11-15-economy-flow-design.md`, section 9 (success test). Living-start constraints: `Docs/superpowers/specs/2026-11-16-living-start-design.md`.

**Diagnosis:** planner, 2026-11-22, HEAD 8c5afee, free mode. Notes: `.superpowers/sdd/2026-11-16-living-start/year3-gap-cause.md`, `.superpowers/sdd/2026-11-19-forecast-output-market/task-3-report.md`.

| Kind | Failing entries (seeds 1/2/3) | What it looks like |
|---|---|---|
| A | 17 / 18 / 23 | One city holds 4-10k units of a heavy raw (timber, ore, clay, stone, fibre, livestock, grain, fish) at the floor price 3; a road neighbour has none. |
| B | 11 / 12 / 14 | Exclusive raws with no stock anywhere. Out of scope (step 3b). |
| C | 15 / 11 / 10 | Mixed cases. |

- Year-3 pass now: 97 / 99 / 93 of 140 (target 112).
- Other criteria now (must keep holding):
  - later-year bankruptcy worst 0.6 / 1.2 / 0.9% (limit 20%);
  - year-1 0 / 0 / 0% (limit 10%);
  - carts at year 5: 577 / 597 / 350;
  - arrival gaps 41.4 / 40.7 / 37.1% (at least 30%);
  - consignment dry weeks [(32,1),(687,1),(719,1)].

**Rulings:**

| Question | Ruling |
|---|---|
| Which stock decays | Raw-stage goods only (`GoodStage::Raw`). Only the part above `cover = weekly_demand * market.decay_cover_weeks`. Stock at or below cover is untouched. |
| Rate and cover | New keys `market.decay_permille` (code default 0, range 0-1000) and `market.decay_cover_weeks` (code default 8, range >= 0). The shipped rate comes from Task 2. |
| Where it runs | Inside `Reprice::step_cell` (`economy/pricing/reprice.rs`) after the price step, so it runs once per due cell on that cell's own cadence. Loss = `excess * permille * elapsed_turns / 1000`, capped at the excess. i64 integer math, no RNG. |
| Consigned units | The existing `MarketStore::spoil` rule: the consigned share of a loss is `floor(loss * consigned / pool)`. They are lost unpaid, and `consigned_owed` (coins for units already sold) is untouched. The consigned cap (`request.store_weeks` = 4) is below the cover (8), so consigned units are lost only when the whole pool is above cover. |
| Money | No coins move. Traders lose goods only. `coin_conservation` stays green. |
| Save | No new saved state. `MarketStore` stays version 4. The new keys are config, not saved. |
| Performance | One comparison per due cell, in the pass that already visits every cell. The raw flag is a static `Vec<u8>` per good, filled in `layout.rs`. |

## Global Constraints

- **Allowed changes:**
  - The decay step and its two config keys (Task 1).
  - The shipped values of the two keys in `data/free/config.csv` and `data/fullscale/config.csv` (Task 3 only).
  - The `OPEN` list and comments of `economy_health.rs` and `living_start.rs`.
  - Scenario warm-ups (only if a scenario golden drops below 1.3 x target).
  - Nothing else in economy rules, config or catalogue numbers.
- **Success test (spec 9, unchanged):**
  - Year-1 bankruptcies under 10%.
  - No later year above 20%.
  - Bread, clothes and hand tools traded every year.
  - The cart chain produces.
  - At least 80% of year-3 (pair, good) raw price entries pass.
  - Bench worst under 500 ms (web/bench/ceiling.json).
- **Living start (spec 6):** arrival gaps above the trade band stay at or above 30% on seeds 1-3.
- **Fixtures:** re-records are approved. Re-record once per task that changes results (only Task 3 does):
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
- **Bench:** run last and alone: `web/bench`: `npm run wasm; node run-bench.mjs`. The host is slower now, so compare to a same-host back-to-back baseline: run the bench at HEAD 8c5afee first, then with the change, three runs each (a6bc513-era code measured 534-581 ms worst). Report both numbers against 500 ms. Pass if the change adds no more than 3% over the baseline.
- **Git:**
  - Commit by path only (`git add -- <paths>; git commit -- <paths>`); never `git add -A`.
  - Never stage `Packages/`, `ProjectSettings/`, `.serena/`, `.superpowers/`, `Docs/superpowers/plans/2026-11-11-ui-assets*`, `Docs/assets/*`, `web/public/assets/*` or `web/scripts/pixel-fit.mjs`.
  - No push. Never stash, reset or switch branches.
  - Add a Co-Authored-By trailer for the builder's model.
- **Code and text:**
  - English code.
  - Player-facing text, if any changes, in all 21 languages.

## Review Focus

1. **Consigned units.** A decay with a consigned share loses it by `MarketStore::spoil`'s proportional rule, never pays coins, and never leaves `consigned > stock + supply`. Test `decay_takes_consigned_in_proportion` (Task 1).
2. **Normal stock is safe.** Stock at or below cover, non-raw goods, and a zero rate change nothing (equal `MarketStore`). Tests `stock_at_or_below_cover_is_untouched`, `non_raw_stock_is_untouched`, `zero_rate_changes_nothing` (Task 1).
3. **Cadence.** A slow-level market (period > 1) loses `elapsed_turns` weeks' worth in its one step, not one week's. Test `loss_scales_with_elapsed_turns` (Task 1).
4. **Money and saves.** No coin moves (`coin_conservation` and `money_is_conserved_with_consignment` stay green) and no saved field is added: the save/load round trip and `old_save` stay green (Task 1 gates).
5. **Side effects of the shipped rate.** Facility inputs bought from raw stock, the grain and fish necessity supply, and every other success criterion hold at the adopted rate. The rate is adopted only on measured numbers (Tasks 2 and 3), and the bench worst is compared to the same-host baseline.

---

### Task 1: Decay mechanism, config keys, rate 0

**Files:**
- Create: `engine/fes-data/src/config/market_decay.rs` (reader, about 25 lines).
- Modify: `engine/fes-data/src/config/mod.rs` (add `mod market_decay;` and `market_decay::apply(self, r)?;` after `request::apply`), `fields.rs` (`market_decay_permille: i32`, `market_decay_cover_weeks: i32`), `defaults.rs` (0 and 8).
- Modify: `engine/fes-sim/src/economy/markets.rs` (`good_raw: Vec<u8>`, static, not saved, `new` fills 0) and `layout.rs` `fill_goods` (`store.good_raw[g] = u8::from(good.stage == GoodStage::Raw)`).
- Create: `engine/fes-sim/src/economy/pricing/decay.rs`; add `pub mod decay;` to `pricing/mod.rs`.
- Modify: `engine/fes-sim/src/economy/pricing/reprice.rs` (`PriceParams` gains `decay_permille: i32` and `decay_cover_weeks: i32`; `step_cell` calls the decay).
- Modify: `data/free/config.csv`, `data/fullscale/config.csv`: after `request.start_store_weeks` add a comment line (`# Storage loss: ...`), `market.decay_permille,0` and `market.decay_cover_weeks,8`.
- Test: create `engine/fes-sim/tests/stock_decay.rs` (`mod common;` like `consignment.rs`).

**Interfaces:**
- Produces:
  - `pub fn decay_loss(stock: i64, weekly_demand: i64, cover_weeks: i64, permille: i64, elapsed_turns: i64) -> i64` in `pricing/decay.rs`. It returns `min(excess, excess * permille * elapsed_turns / 1000)` with `excess = max(stock - weekly_demand * cover_weeks, 0)`, and 0 when `permille <= 0`.
  - In `step_cell`, after the cell values are written back and before the `consigned` clamp: if `m.good_raw[m.cell_good[c] as usize] == 1` and `decay_permille > 0`, call `m.spoil(c, decay_loss(i64::from(m.stock[c]), i64::from(m.weekly_demand[c]), cover, permille, i64::from(elapsed)))`. `weekly_demand[c]` is the one set earlier in the same function.
  - Config: `market.decay_permille` via `r.int`, rejected outside 0..=1000; `market.decay_cover_weeks` rejected below 0. Both with `bad("config.csv: ...")`.

- [ ] **Step 1: Write the failing tests** in `stock_decay.rs`. Unit tests on `decay_loss`:
  - `stock_at_or_below_cover_is_untouched`: `decay_loss(800, 100, 8, 100, 1) == 0` and `decay_loss(700, 100, 8, 100, 1) == 0`.
  - `stock_above_cover_decays_by_the_rate`: `decay_loss(1800, 100, 8, 100, 1) == 100` (excess 1000 x 100 / 1000).
  - `loss_scales_with_elapsed_turns`: `decay_loss(1800, 100, 8, 100, 4) == 400`; capped at the excess: `decay_loss(1000, 100, 8, 500, 4) == 200`.
  - `zero_rate_loses_nothing`: `decay_loss(10_000, 0, 8, 0, 3) == 0`.
  - `zero_demand_has_no_cover`: `decay_loss(500, 0, 8, 100, 1) == 50`.
  - Sim tests (`build_sample`, a village cell as in `consignment.rs`; set the two config fields the way other tests change config, or build from a scratch copy of the data with the keys set, following `output_market.rs`):
    - `raw_stock_above_cover_shrinks_in_a_step`: pick a raw cell, set `stock = 10_000`, `weekly_demand = 0`, run `PricingSystem` on a due turn. Assert the stock fell by about the rate and `consigned_owed` is unchanged.
    - `non_raw_stock_is_untouched`: the same with a product good; decay does not touch it.
    - `decay_takes_consigned_in_proportion`: stock 1000, consigned 400. Consigned falls by `floor(loss * 400 / 1000)`, and stays within 0..=stock.
    - `zero_rate_changes_nothing`: with permille 0 a step leaves `MarketStore` equal to an identical run on a clone.
    - `decay_moves_no_coins`: `assert_conserved` over 10 turns at permille 100.
- [ ] **Step 2:** Run `cargo test --release -p fes-sim --test stock_decay`. It should fail: `decay_loss` and the config fields are not defined.
- [ ] **Step 3:** Implement the config reader, fields and defaults; `good_raw`; `decay_loss`; the `step_cell` call. Keep `reprice.rs` and every other file under 1,000 lines.
- [ ] **Step 4:** Run the new tests; they pass. With the shipped CSV rate 0 nothing changes, so existing tests and golden hashes stay. Run `--test consignment`, `--test coin_conservation`, `--test old_save`, `--test save_load_run` and `--test economy_health -- --nocapture`. Year-3 pass must stay 97 / 99 / 93.
- [ ] **Step 5:** Run all engine gates. No fixture re-record (the shipped rate is 0). If a golden hash changes, stop: a zero rate must change nothing.
- [ ] **Step 6:** Commit "Market stock decay: mechanism and config, rate 0".

### Task 2: Bounded rate probe

No files are committed in this task unless it fails to find a rate (Step 3).

- [ ] **Step 1:** Make the probe edit in `data/free/config.csv` locally (or on a scratch copy of `data/free` in the scratchpad if `free_data_dir()` can point there). Run `cargo test --release -p fes-sim --test economy_health -- --nocapture` for each value.
- [ ] **Step 2:** At most 6 economy_health runs: 50, 100 and 200 permille first. If none reaches 80% (112 of 140) on all three seeds, use up to 3 more runs between the best two or above 200, never above 500. Record per run and seed:
  - year-3 pass and the A/B/C split;
  - later-year and year-1 bankruptcy, carts, consignment dry weeks;
  - arrival gaps (`--test living_start`, only for the best candidate);
  - the largest raw glut left (units and city) and the household necessity-met share of grain and fish.
- [ ] **Step 3:** Pick the smallest rate with year-3 >= 80% on seeds 1-3 where every other criterion holds (30% arrival gap, bread, clothes and hand tools traded, cart chain included).
  - If no run qualifies: adopt nothing and skip Task 3. Keep `price gaps` OPEN, write the numbers (rate, pass per seed, A/B/C, other criteria) into the `economy_health.rs` comment, restore the data files, and commit that comment alone as "Economy health: stock decay probe, price gaps stay OPEN".
- [ ] **Step 4:** Restore any local data edits (`git checkout -- data/free/config.csv`); `git status` shows only intended files.

### Task 3: Adopt the rate, re-record, close the criterion

Run only if Task 2 found a qualifying rate.

**Files:**
- Modify: `data/free/config.csv` and `data/fullscale/config.csv` (`market.decay_permille` = the Task 2 value; `market.decay_cover_weeks` stays 8 unless Task 2 changed it).
- Modify: `engine/fes-sim/tests/economy_health.rs` (`OPEN` list and comments), `engine/fes-sim/tests/living_start.rs` (numbers in comments).
- Modify: `Docs/GDD/03_Decisions.md` (new DEC-140: market stock decay), the matching line in `Docs/GDD/systems/SYS_MARKETS.md`, and a `Docs/GDD/CHANGELOG.md` entry with the new numbers.
- Modify: re-recorded fixtures, scenario pins, web goldens and the `web/scripts/capture.mjs` score.

- [ ] **Step 1:** Set the rate in both CSVs. Run `economy_health` and `living_start`; the numbers must match Task 2's winning run.
- [ ] **Step 2:** Move `price gaps` from `OPEN` to the asserted criteria (`OPEN` becomes empty or is removed) and assert year-3 >= 80%. Update the comments with the numbers and the A/B/C split; kind B stays with step 3b.
- [ ] **Step 3:** Re-record fixtures (engine and web) once. Run the scenario tests.
  - If a scenario golden drops below 1.3 x target, raise that scenario's `warmup_weeks` (data/scenarios/*.ron) to the shortest value that clears it.
  - Then update the golden pins, web goldens and the `web/scripts/capture.mjs` score.
  - Re-pin consignment/preview values with a comment saying better or worse.
  - Say which fixtures changed and why.
- [ ] **Step 4:** Run all engine and web gates, then the bench alone: same-host baseline at 8c5afee first, then with the change, three runs each. Report the worst per run against 500 ms.
- [ ] **Step 5:** Commit "Market stock decay: raw gluts drain, year-3 price convergence".

## Not in this plan

- Kind B distribution (exclusive raws with no supply in reach): step 3b.
- Merchants carrying more and producers closing: the user chose against them.
- Decay of materials, products or player-owned stock.
- Price runaway at cells with demand and no supply: step 3b.
