# Town Request Grade and Start Demand Rounding Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship the two fixes the user approved after the request-board diagnosis: towns post requests for a grade that facilities can make (G), and the start solver stops losing small input demand to integer truncation (K2).

**Architecture:** Two small rule changes, each behind a focused failing test. Task 1 changes which grade cell counts as a town necessity. Task 2 changes how the start solver rounds input demand. Task 3 measures both against the base and stops for the user. Task 4 re-records the fixtures once the user accepts.

**Tech Stack:** Rust workspace in `engine/` (`fes-sim`, `fes-golden`), cargo-nextest, free data (`data/free`).

**Spec:**
- `Docs/superpowers/specs/2026-11-15-economy-flow-design.md` §6.2 (town requests) and §13.2 (output capped by the lowest input grade).
- `Docs/superpowers/specs/2026-11-16-living-start-design.md` §5.1 (sizing the base from demand).

This plan changes only the two rules named here (agent-rules rule 14).

**Evidence and decisions:** `Docs/superpowers/research/2026-12-20-request-board/`:
- reports and per-seed rows (`study-rows.tsv`)
- `README.md`, which records the user's decisions

**Review:** issue 11 (lead review of `05f2f604`). This revision answers S4, S5, S6, S8, S9 and notes N9–N12.

## Findings that start this plan

Measured on `0b94ba5` (`claude/request-board`), free data, seeds 1–3, 5 years, release build, `request_flow` study. Reports: `Docs/superpowers/research/2026-12-20-request-board/supply-and-life-report.md`, `fix-options.md`.

All table figures are **means per seed**, not pooled sums. Per-seed rows are in `study-rows.tsv`.

**G: town requests ask for a grade nobody makes.**
- `requests/town.rs::is_necessity_cell` takes the lowest grade the market carries. For salt, charcoal, clothes, shoes, pottery and produce that is Low, but every facility makes them at Mid. Low stock stays 0.
- So 91% of town requests deliver nothing, 78% of those are refused as `NoSource` from week 1, and 19.5% of all `NoSource` refusals would have been filled by a higher grade.
- Home output (`goods.csv` `home_output`) is Low but goes to households, never to market stock, so it must not count as "made".
- Production caps the output grade at the lowest input grade used (`production/job/output.rs::capped_output`). So a facility can make a lower grade than its recipe says when a lower input grade exists.
- Prototype (recipe output grade only, no input cap), mean per seed:

| | Base | G prototype |
|---|---:|---:|
| Town units offered | 12.4k | 27.8k |
| Town units delivered, per seed | 1,816 | 6,208 (×3.4) |
| Town delivered share | 14.7% | 22.3% |
| Facility units delivered | 23,459 | 22,614 (−4%) |
| Price-gap pass | 69–71% | 69.3% |
| Bankruptcies | 0% | 0% |

**K2: small input demand is truncated to zero.**
- `agents/start/demand.rs::add_inputs` adds `run * qty / RUN` (RUN = 1000) per region, so each region rounds down on its own. Barrels (1 unit per ale or pickles run) read 0 on every continent.
- `keep_makers` adds a maker only where `pass.total > 0`, so no cooperage is ever placed. This is not a lack of space: each continent has 2 eligible seat cities, and spawn never refuses a full slot.
- The engine uses integers and `Fx` only. This is truncation, not floating-point error.
- Prototypes:

| | Base | Ceil (rejected) | Largest remainder |
|---|---:|---:|---:|
| Barrels weekly demand | 0 | 24 | 4 |
| Cooperages per continent | 0 | 1 | 1 |
| Start facilities, seeds 1/2/3 | 342/332/339 | 363/363/363 (+6–9%) | 356/351/357 (+4–6%) |
| Hand-tools demand | 98 | — | ~136 |
| Salt demand | 274 | — | 298 |
| Town units delivered, per seed | 1,816 | — | 1,784 |
| Facility units delivered | 23,459 | — | 20,573 (−12%) |
| Price-gap pass | 69.3% | — | 68.5% |

- Ceil over-counts: every region rounds up, so the total grows with the number of regions.
- Largest remainder keeps each continent's total equal to the rounded sum and gives the remainder units to the regions with the largest fractions.
- **Open concern.** With largest remainder, facility units delivered fell 12%.
  - Per seed, base was 23,813 / 28,099 / 18,464 and K2 was 20,961 / 27,073 / 13,686, so seed 3 (−26%) accounts for most of the fall.
  - Task 3 decides whether this is noise or a real cost.
- K1 (add one maker per continent for every good any recipe uses) also fixes cooperages without touching the totals: facility delivered +0.4%, gap 71.2%. The user chose K2. K1 stays as the fallback if Task 3 rejects K2.

## Global Constraints

- **User decisions (2026-12-20, recorded in the research folder's `README.md`):**
  - G with the input cap only.
  - K2, with K1 as the fallback if Task 3 misses.
  - `request.loaded_takes` stays 0 as a study switch.
  - No delivered-share pass rule in `economy_health`.
  - Wait for the lane B join.
  - **Balancing comes last.** Config numbers do not change in this plan. Task 3's acceptance lines choose between rules and tune nothing. The old sweep runs again on the G tree in the final balancing pass, after all implementation.

- **Order and base (issue 11, S8).** Wait for the user's go-ahead and for the join of package B2 on lane B. Then base this work on that join, not on `0b94ba5`. Record the base commit in the first report.
  - Reasons:
    - `origin/claude/plan4b-b2-lots` rewrites `town.rs` (`scan_cells`, `scan_serial`), `post.rs` and `tests/requests_town.rs`. Task 1 changes the same scan path and test file.
    - `origin/claude/aid-redesign` touches `production/job.rs` and `job/output.rs`, and adds quality aids that raise the output grade.
  - After the aid-redesign merge, re-check that `MadeGrades` still matches how the output grade is set.
  - `start/demand.rs` (Task 2) is touched by neither branch.
- **Rules.** Only the two rules of Tasks 1 and 2 change. No config field, no save field and no number in the data changes. No save migration.
- **Determinism.** No floats, no hash-map order, no wall clock. Ties break by index (region or good) and say so in the code.
- **Golden runs.** Task 1 changes every run fixture, because towns post requests in flat runs too. Task 2 changes only living-start fixtures (`runs/Default_Seed1_Living`, `fullscale/turns.json`). Data fixtures must not change. Until Task 4, `fes-golden check` is expected to differ only in those fixtures. Any other difference is a defect. Do not record before Task 4.
  - Lane B and aid-redesign move fixtures too. Re-record once, after all three are merged.
- **Gates per task:**
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  - nextest on the modules the task lists (not the whole suite)
  - Rust files ≤ 1,000 lines
  - `fes-golden check` data set: 0 different
  - Task 4 runs the full rule-13 checks.
- `CARGO_BUILD_JOBS=2`, one heavy cargo job at a time. No benchmark.
- **Commits.** By path only, never `git add -A`, Codex trailer, no push.
- **Reports.** `.superpowers/sdd/town-grade/task-N-report.md` with a `.ko.md` copy for the user.

## Review Focus

1. The made grade includes the input cap but excludes home output. → Task 1 test `made_grade_follows_the_lowest_input_grade`.
2. A market that carries no grade at or above the made grade posts no town request for that good. It must not fall back to a grade nobody makes. → Task 1 test `market_without_a_made_grade_posts_nothing_for_it`.
3. Paying for more town requests must not break money conservation or drain house purses. → Task 1 keeps `money_is_conserved_with_open_town_requests` green, and Task 3 reports house purses.
4. Largest remainder keeps each continent's total equal to the rounded milli sum, and breaks ties by region index. → Task 2 unit tests on `largest_remainder`.
5. Facility delivered units under K2. → Task 3 acceptance line.

---

### Task 1: Towns post for the lowest grade a facility makes (G)

**Files:**
- Modify: `engine/fes-sim/src/agents/requests/town.rs` (325 lines; move `MadeGrades` to a new `requests/made_grades.rs` if `town.rs` would pass 1,000 lines)
- Test: `engine/fes-sim/tests/requests_town.rs`

**Interfaces:**
- Produces: `pub struct MadeGrades(Vec<i32>)`, indexed by base good (`good id / QualityGrade::COUNT`):
  - `pub fn of(db: &GameDatabase) -> Self`
  - `pub fn lowest(&self, base: usize) -> i32`
- `of` is a fixpoint over the recipes of `db.facilities`, starting with every base unmade (`i32::MAX`). A recipe runs once every input base is made. Its output base can be made at `min(output grade, lowest made grade of each input)`, because output is capped at the lowest input grade used. Repeat until nothing changes. The values only fall and are bounded, so the loop ends.
- Ignored on purpose: grade-up chance (it only raises output), home output (never market stock) and aids (they do not cap the grade).
- After the fixpoint, a base still at `i32::MAX` reads 0. That covers both a base no recipe outputs and a base whose recipes never become runnable. Reading 0 keeps today's rule (lowest carried grade) for goods outside production. No base stays at `MAX`, so no good loses its town request only because nobody makes it.
- `is_necessity_cell` takes `&MadeGrades`. A cell is the necessity cell when its grade is ≥ `lowest(base)` and no lower carried grade of the same base is also ≥ `lowest(base)`.
- `post_towns` builds `MadeGrades::of(db)` once per call and passes it into the scan. It must not be built per cell.

- [ ] **Step 1: Write the failing tests** in `tests/requests_town.rs`. Use free data, seed 1, as the file's other tests do.
  - `made_grade_skips_grades_nobody_makes`: `MadeGrades::of(db)` reads 1 (Mid) for salt and charcoal, and 0 for a base that has an input-free recipe at Low.
  - `made_grade_follows_the_lowest_input_grade`: clone the database. Find a recipe with exactly one input whose own makers produce only Mid, and change that input's maker to output Low. Then the first recipe's output base reads 0, and it read 1 before.
  - `no_town_request_asks_below_the_made_grade`: after 12 weeks, every town request's grade is ≥ `lowest(base)`. At least one town request exists for a base whose made grade is 1.
  - `market_without_a_made_grade_posts_nothing_for_it`: script one market to carry only the Low cell of salt. After the scan, it has no town request for salt.
- [ ] **Step 2: Run** `cargo nextest run -p fes-sim --all-features --test integration -- requests_town::`. Expect FAIL: `MadeGrades` does not exist yet.
- [ ] **Step 3: Implement** `MadeGrades` and the new `is_necessity_cell` rule.
- [ ] **Step 4: Run** `requests_town::`, `request_tally::`, `requests_loaded::` and `requests::` (whatever exists in `tests/main.rs`). Expect PASS, `money_is_conserved_with_open_town_requests` included. Run the gates.
  - `fes-golden check` (data): 0 different.
  - `fes-golden check --steps` and `--runs`: differences expected. List them in the report and do not record.
- [ ] **Step 5: Update the docs (issue 11, S4).** Rewrite "in the lowest grade its market carries" in both places to "in the lowest grade its market carries that a facility can make (the output grade is capped by the lowest input grade; home output does not count)":
  - `Docs/GDD/systems/SYS_MARKETS.md` (the town-request bullet, near line 129)
  - the doc comment of `is_necessity_cell` in `requests/town.rs`

  The economy-flow spec §6.2 has no grade sentence, so it stays as it is.
- [ ] **Step 6: Commit** `Requests: towns post for the lowest grade a facility makes` (paths only).

### Task 2: Largest-remainder rounding of start input demand (K2)

**Files:**
- Modify: `engine/fes-sim/src/agents/start/demand.rs` (791 lines; `industry`, `add_inputs`)
- Test: `engine/fes-sim/tests/start_demand.rs`, plus unit tests for the pure function (a `#[cfg(test)]` module or a sibling `demand_tests.rs`, as `lookup_tests.rs` does)

**Interfaces:**
- Produces: `fn largest_remainder(milli: &[i64]) -> Vec<i64>`, a pure function over one continent's regions for one good, in milli-units.
  - Each entry gets `v / RUN`.
  - The remaining `(sum + RUN/2) / RUN − Σ(v / RUN)` units go one each to the entries with the largest `v % RUN`. Ties go to the lower index (sort key `(-(v % RUN), index)`).
  - If that count is ≤ 0, nothing is added. Inputs are ≥ 0.
- `industry(&self, runs)` adds `run * qty` into a milli buffer per region and good. Then, for each `in_continent` group and each good, it writes `largest_remainder` of that group's values back to the regions.
- `add_inputs` is removed if nothing else uses it.
- For tests (issue 11, S9), `StartDemand` gains two read-only views under `#[cfg(feature = "testing")]`. Both are indexed `region * goods + good`:
  - `pub fn industry(&self) -> &[i64]`: the rounded industry demand of the settled pass.
  - `pub fn industry_milli(&self) -> &[i64]`: the milli sums before rounding.

  They hold the values `industry` computed in the last pass. Saves and placements do not read them.
- `keep_makers`, `count_at` and the rest of the solver are unchanged. The cooperage appears only because barrels demand is no longer 0.
- Reference prototype (measured in this plan's findings):
  ```rust
  let mut milli = vec![0i64; self.regions * self.goods];
  for (d, def) in self.defs.iter().enumerate() {
      for r in 0..self.regions {
          let run = self.input_run(d, r, runs[d * self.regions + r]);
          for &(good, qty) in &def.ins { milli[r * self.goods + good] += run * qty; }
      }
  }
  // then per continent and good: largest_remainder over the continent's regions
  ```

- [ ] **Step 1: Write the failing tests.**
  - Unit tests of `largest_remainder`:
    - `[400, 400, 400]` → `[1, 0, 0]`
    - `[1500, 500]` → `[2, 0]`
    - `[999, 1]` → `[1, 0]`
    - `[0, 0]` → `[0, 0]`
    - `[2000, 3000]` → `[2, 3]`
  - `start_demand.rs::small_input_demand_survives_rounding`: free world, seed 1, `solved()`. On every continent with an ale or pickles maker, the summed barrels demand is ≥ 1, and the placements hold one `cooperage` there.
  - `start_demand.rs::continent_input_totals_round_once`: free world, seed 1. For every continent and good, `Σ industry()[r, g] == (Σ industry_milli()[r, g] + RUN/2) / RUN` exactly, summed over the continent's regions (`regions()` gives each region's continent). Also, no region gets more than one unit above `industry_milli()[r, g] / RUN`.
- [ ] **Step 2: Run** `cargo nextest run -p fes-sim --all-features --lib start::demand` and `--test integration -- start_demand::`. Expect FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `start_demand::`, `start_spawn::`, `start_money::`, `chronicle::`, `history_events::` and the normal-profile tests of `living_start::`. Expect PASS.
  - If a `living_start` expectation fails, report it. Change it only if it is a literal tied to facility counts, and give the old and new value.
  - `solve_is_deterministic` must pass unchanged.
  - Gates as in Task 1. `fes-golden check` runs other than `Default_Seed1_Living` and `fullscale` must match the Task 1 state.
- [ ] **Step 5: Update the spec.** Add one sentence to `Docs/superpowers/specs/2026-11-16-living-start-design.md` §5.1 (and its `.ko.md`): "Input and aid demand is summed per continent in thousandths of a run and rounded once; the remainder units go to the regions with the largest fractions (ties to the lower region index)."
- [ ] **Step 6: Commit** `Start: round input demand per continent by largest remainder` (paths only).

### Task 3: Measure and stop for the user

**Files:**
- Modify: `engine/fes-sim/tests/request_flow.rs` (study output only)
- Report: `.superpowers/sdd/town-grade/task-3-report.md` and `.ko.md`. Copy the report into `Docs/superpowers/research/2026-12-20-request-board/` when it goes to the user.

- [ ] **Step 1: Extend the study (issue 11, S5).** At each year end, `request_flow` also prints the sum of noble-house purses (`fief_purse` over `NobleState`, as `tests/requests_town.rs` reads them) and the escrow held by open town requests. It also prints the number of start facilities. Add these as columns of the `STUDY` row. Commit `Tests: request flow prints house purses, town escrow and start facilities`.
  - The study test is `#[ignore]`, so the default suite does not change.
  - Run it once with `FES_STUDY_YEARS=1` to check that the columns print.
- [ ] **Step 2: Run the study (issue 11, S6).** In `engine/`, one tree at a time, each in its own worktree under the scratch folder, run:
  ```
  FES_STUDY_YEARS=5 FES_STUDY_SEEDS=1,2,3,4,5 cargo test --release -p fes-sim --all-features --test integration request_flow:: -- --ignored --nocapture
  ```
  Run it on four trees:
  - base (the base commit recorded in Task 1, with the Step 1 study patch applied)
  - G (Task 1 commit plus the Step 1 commit)
  - G+K2 (Task 2 commit plus the Step 1 commit)

  G is measured anew (issue 11, N10): the prototype figures had no input cap and must not be reused.
- [ ] **Step 3: Report a table per tree** with:
  - town and facility units offered and delivered, and the delivered share
  - the `NoSource` count
  - price-gap pass %
  - year-1 and later bankruptcies
  - house purse total and escrowed town reward at each year end
  - start facility count per seed
  - per-seed facility delivered, because seed variance was large
- [ ] **Step 4: Check acceptance.** A line that misses is reported, not fixed.
  - G vs base:
    - town delivered ≥ 2× base
    - facility delivered ≥ 90% of base
    - price-gap pass within 2 points
    - bankruptcies within the `economy_health` limits (year 1 < 10%, later < 20%)
    - house purse totals at year 5 ≥ 75% of base
  - G+K2 vs G:
    - facility delivered ≥ 95% of G, pooled over 5 seeds
    - price-gap pass within 1 point
    - start facilities ≤ +7%
- [ ] **Step 5: Stop.** Send the report to the user. If G+K2 misses, the options are:
  - keep K2 anyway
  - replace K2 with K1 (one maker per continent for every used good)
  - drop the start change

  Wait for the user's decision before Task 4.

### Task 4: Re-record the fixtures (after the user accepts Task 3)

**Files:**
- Modify: `engine/fixtures/runs/*/start.save`, `turn0.json`, `turns.json`, `runs/*/steps/*`, `engine/fixtures/fullscale/turns.json`
- `engine/fixtures/data/*` must stay unchanged.

- [ ] **Step 0: Wait** until lane B and aid-redesign are merged (Global Constraints, S8), so the fixtures are recorded once.
- [ ] **Step 1: Record** as `engine/fixtures/README.md` says: `record --all`, `--steps`, then `--runs --run` for `Default_Seed1_ThirtyYears`, `Default_Seed2`, `Default_Seed3`, `NoBills` and `Default_Seed1_Living`.
- [ ] **Step 2: Inspect.** `git status --short engine/fixtures` lists only run, step and fullscale files. If any `data/` file changed, stop: that is a defect.
- [ ] **Step 3: Run** the full rule-13 checks: `.github/workflows/engine.yml` commands, all 1,560 turns and the final hash. Expected: `all 1561 comparisons match; final hash match`. Record the wall time.
- [ ] **Step 4: Run** the pre-push gate of agent-rules §4: fmt, clippy and the whole `cargo nextest run --workspace --all-features`.
- [ ] **Step 5: Commit** `Fixtures: re-record for town request grade and start rounding`, listing the files and why. No push until Antigravity's review passes and the user approves.
