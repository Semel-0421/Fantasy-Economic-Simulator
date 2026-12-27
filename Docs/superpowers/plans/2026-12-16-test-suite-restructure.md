# Test Suite Restructure Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Cut the full Nextest run from 93 minutes to about 45 minutes (estimate) without deleting any check.

**Architecture:** Three changes remove most of the time: the facility-quote comparison checks one of 13 lot groups per week, the living-start test judges one year, and each scenario's warmed-up world is built once per run and loaded by the other tests. The long versions of reduced checks stay as `#[ignore]`d tests that a `long` Nextest profile runs. The scenario worlds are shared only after every unsaved value is accounted for.

**Tech Stack:** Rust 1.99.1, cargo-nextest 0.9.152, `std::fs::File::lock`.

**Spec:** `reports/결정론 시뮬레이션 테스트 단축.md` (D: main checkout). Cause of the slow quote test: `.superpowers/sdd/plan3/slow-quote-test-diagnosis.md` (plan3-impl worktree).

**Status:** approved by the user on 2026-12-16 (draft 4), after two reviews by Codex and one by Claude Opus 5.5 through OpenCode ("approve with changes"; all its points are in this draft). Reviews and answers: `.superpowers/sdd/test-restructure/` in the plan3-impl worktree. The user handed the work to Codex. Where this plan says "Planner", the rules in `HANDOFF.md` in that folder apply. Korean copy: `2026-12-16-test-suite-restructure.ko.md`.

## Global Constraints

- Base: branch `codex/plan3-impl` at `7107e64` (Plan 3 step 14b), which the Planner accepted (R-85). If the 14c decision tests are committed first, start from that commit. Work on a new branch `codex/test-restructure` in its own worktree. Nothing is pushed without the user's yes.
- No simulation rule, number, save format or golden fixture changes. A fixture or world-hash change is a defect in this plan's work: stop and report.
- The shipped game must not gain a way to load a scenario in progress. Snapshot code is behind the existing `testing` feature.
- Every check that leaves the full gate moves to the long gate. No test is deleted.
- The five R-6 known failures stay the only failures, with the same messages: `scenario_contract_text` ×3, `preview_fullscale::repeated_previews_with_queued_orders_change_nothing`, `scenario_s3::golden_path_sells_abroad_under_licence`.
- Each Rust file stays at or under 1,000 lines. `cargo fmt --check` passes. Clippy: 0 new against the baseline of 70.
- Build and test output goes to D:. One heavy cargo job at a time while free memory is under 3 GB; the memory ladder is 6/6 → 4/4 → 2/2 (R-81).
- Commit by path, once per task, with the trailer `Co-Authored-By: GPT-6.2-Sol <noreply@openai.com>`.
- A bug this work finds in the engine is reported to the Planner, not fixed here.

## Review Focus

1. A value is missing from the save, so every loaded world is wrong in the same way and the scenario tests still pass. Expected: the comparison with an uninterrupted world fails (Task 4, `restored_world_matches…`).
2. A cached world from older code or data is reused. Expected: never; the world belongs to one run ID, and a new run builds again (Task 4, `a_second_run_does_not_reuse_the_world`).
3. The test that builds the world is killed or panics. Expected: the next test builds it; no test hangs or reads half a file (Task 4, `an_unfinished_world_is_built_again`).
4. A quote cache error affects one lot for one week. Expected: rotation catches an ordinary lot with probability 1/13 (if lots fall evenly into the groups); the long gate always catches it (Task 1).
5. Someone changes cache or save code and runs only the quick gate. Expected: the gate rules name the long gate for those paths (Task 6).

## File Structure

| File (under `engine/`) | Responsibility |
|---|---|
| `fes-sim/src/agents/facilities/remote_sale/quotes_tests.rs` | Quote comparison of one lot; rotation and exhaustive tests |
| `fes-sim/src/agents/facilities/remote_sale/quotes_tests/selection.rs` (new) | Which lots are compared in which week |
| `fes-sim/src/agents/facilities/remote_sale/quotes_tests/faults.rs` (new) | Faults put into the cache to measure the rotation |
| `fes-sim/src/agents/intermediation/carriage/quote/inputs.rs` | `#[cfg(test)]` hooks for those faults only |
| `fes-sim/tests/living_start.rs` | One-year test; 30-year test for the long gate |
| `fes-sim/tests/save_continuation.rs` (new) | Uninterrupted world against saved and loaded copies |
| `fes-sim/src/builder.rs` | `resume` split into `warm_up` and `arrive` |
| `fes-sim/src/builder/warmed.rs` (new, `#[cfg(feature = "testing")]`) | Snapshot and restore of a warmed world. A child of `builder` can use its private fields |
| `fes-sim/src/testing.rs` | `live_values`: unsaved values of one world, for comparison with another |
| `fes-sim/tests/common/shared_world.rs` (new) | One world file per Nextest run, with a lock |
| `fes-sim/tests/scenario_play/mod.rs` | `start` (shared), `start_fresh`, and the golden drivers |
| `fes-sim/tests/scenario_restore.rs` (new) | Restored scenario against an uninterrupted one |
| `.config/nextest.toml` | Priorities, `long` profile |

---

### Task 1: Rotate the facility-quote comparison

**Files:** `quotes_tests.rs`, `quotes_tests/selection.rs`, `quotes_tests/faults.rs`, `carriage/quote/inputs.rs`, `.config/nextest.toml`.

**Interfaces — produces:**

```rust
// selection.rs
pub(super) const GROUPS: u64 = 13;
/// `fes_core::det::det_hash::mix(sequence) % GROUPS`, with `sequence = lot.fill.sequence`.
/// The number is unique in one world and stays the same for the lot's life.
pub(super) fn group_of(sequence: u64) -> u64;
/// Mode 1 starts at group 0 and mode 2 at group 6, so a week never checks the same group twice.
pub(super) fn week_group(mode: i32, week_index: i32) -> u64;
/// Lots always compared: the first 8 by sequence in each class of one mode and week.
pub(super) fn boundary_lots(ctx: &mut SimContext, lots: &[FacilityLot], inputs: &QuoteInputs,
    retail: &FacilityRetailQuotes) -> BTreeSet<u64>;

// quotes_tests.rs
/// Compares the complete candidate rows (members and order) of every market. Once per week.
fn compare_rows(ctx: &SimContext, left: Option<&QuoteInputs>, right: Option<&QuoteInputs>)
    -> Result<(), String>;
/// Compares every candidate, both selectors and agencies of one lot. Returns its service rows.
fn compare_lot(ctx: &mut SimContext, lot: FacilityLot, left: Side<'_>, right: Side<'_>)
    -> Result<usize, String>;
```

`Side` holds its own `FacilityRetailQuotes` and `Option<&QuoteInputs>`; `None` is the reference. `left` is the reference or correct side and supplies the candidate rows and load sizes. `compare_lot` runs inside `lot.with_staged`, as `compare_week` does today, and contains the same assertions in the same order, with these rules:

- If `Comparison::new` returns `None` (the owner has no currency), both sides must return `None`; the result is `Ok(0)`.
- The reference agency check keeps passing no retail memo, as today.
- New: `compare_rows`, separate from `compare_lot`, so that the fault test can score the two apart. Today a missing cached row is noticed only if it changes a price or a choice. Derive `Debug, PartialEq, Eq` for `MarketRows`.

The new files are children of the existing `#[path = "quotes_tests.rs"] mod tests`; give them a `#[path]` too, or they resolve to another folder.

**Boundary classes**, computed with the cached inputs, at most 8 lots each:

| Class | Test |
|---|---|
| No choice; `Direct`; `Outside`; `Agency`; `Wholesale` | result of `best_sale` |
| No destination | `Comparison::destinations()` is empty |
| Capacity limit | at **any** destination, a service row's `facility_carriage_room` is below the lot's units. Walk lots by sequence and stop at the eighth hit |
| Equal best | two or more direct candidates share the best gain (a helper in `selection.rs` walks the same candidates as `best_sale`) |

**Full week:** in mode 1 the test compares **every** lot in week 39, the quarter opening (measured: 17 s). The report asks for a full check in the first week after a rule or price change. In mode 2 the same week takes 293 s, so there the full check of that week stays in the long gate. This is a deviation that the user approves with the plan. The risk is limited: `QuoteInputs::new` builds the cache again for every pass (`remote_sale.rs:54,112,158`), so no value survives into the next week, and the rotation and the boundary lots still run in that week.

**Tests:**

- [ ] **Step 1: Write the selection unit tests.**

```rust
#[test]
fn thirteen_weeks_reach_every_group_once_in_each_mode() {
    for mode in [1, 2] {
        let groups: BTreeSet<_> = (0..13).map(|week| week_group(mode, week)).collect();
        assert_eq!(groups, (0..13).collect());
    }
    assert!((0..13).all(|week| week_group(1, week) != week_group(2, week)));
}

#[test]
fn consecutive_lot_numbers_spread_over_the_groups() {
    let mut counts = [0; 13];
    for sequence in 0..13_000u64 { counts[group_of(sequence) as usize] += 1; }
    assert!(counts.iter().all(|n| (850..=1_150).contains(n)), "{counts:?}");
}
```

- [ ] **Step 2: Run them.** `cargo nextest run --all-features -p fes-sim -E 'test(quotes::tests::)'` fails to compile: `week_group` not found.
- [ ] **Step 3: Implement `selection.rs` and `compare_lot`.** The two tests pass.
- [ ] **Step 4: Replace the old test with the rotation test** `cached_facility_quotes_match_in_rotation_through_a_quarter`. Keep seed 42, flat Free data, both modes and turns 39–51. Each week compare the lots of `week_group` plus `boundary_lots`. Call `compare_rows` each week. Keep the final assertion that titled loads and outside services were exercised. Also assert that the **rotation alone** (without week 39's full check and the boundary lots) compared every lot that was alive in all 13 weeks. Print per mode: lot-weeks seen and compared, different lots seen and never compared, and (facility, good) pairs never compared.
- [ ] **Step 5: Add the exhaustive tests** `every_facility_quote_matches_in_group_00` … `_12`, each `#[ignore = "long gate: all lots of one group in all 13 weeks"]`. Each runs both modes and all 13 weeks for one group. Together they compare every lot that the old test compared.
- [ ] **Step 6: Write the fault test** `rotation_catches_the_faults_that_the_full_check_catches`, `#[ignore = "long gate: fault detection of the quote rotation"]`, mode 2, 13 weeks. For each fault it compares the faulty cache with the correct cache for **all** lots; the exhaustive tests already prove the correct cache equals the reference, so the slow reference is not needed. A lot that differs would fail the full check. The fault is caught by rotation if any such lot is selected in its week.

| Fault in the cached inputs | Meaning |
|---|---|
| `active` cleared | rows lose their running commitments |
| `agencies` cleared | agency rows look free |
| `reserved` cleared | reserved weight is ignored |
| `pending` cleared | pending cargo is ignored |
| one row's `utilisation` set to its first-week value | stale use rate |
| last `service` row of one market removed | one missing candidate |
| `automated` order reversed in all markets | changed tie order. The new row-list check always sees it, so it counts as structural |

  `active`, `agencies`, `reserved`, `pending` and `utilisation` are fields of `CarriageQuoteInputs`; `utilisation` is keyed by carrier group and filled on first use, so take a group's first-week value and insert it for the same group in later weeks. Choose the group with the lowest index whose fresh value in a later week differs from the first week and whose rows are quoted in that week; fail the test if no such group exists. `service` and `automated` are in `QuoteInputs.markets`. Every fault lasts all 13 weeks. Correct cache on the left, faulty cache on the right, each with its own retail memo. `boundary_lots` reads the faulty cache, because the real test would also read the cache under test.

  Assert: each fault that changes at least one lot is caught by the rotation, and at least five of the seven change a lot. Score the row-list check and the price and choice checks separately. The two faults of the row lists (`service` row removed, `automated` reversed) are caught structurally; claim detection of changed ties only if the direct winner of a lot with equal gains also changed. Print for each fault: affected lot-weeks, affected lot-weeks that rotation selected, and the first week caught. This proves detection of lasting faults only. A fault of one lot in one week keeps the 1/13 probability; state this in the report.
- [ ] **Step 7: Handle a miss.** If rotation misses a fault, stop and report it with its affected lots. Do not weaken the assertion, and do not tune `boundary_lots` on the same faults.
- [ ] **Step 8: Measure.** Run the rotation test alone. Expected: pass, at most 600 s (it was 4,468 s; estimate 400–530 s). Run the 13 exhaustive tests first, then the fault test: its oracle is valid only if the correct cache equals the reference. Record both times (the fault test is estimated at 21–25 minutes).
- [ ] **Step 9: Add the `long` profile** (Task 6 Step 1) with these 14 tests, so that no commit leaves a check without a command that runs it. Exclude the rotation test from the `quick` profile: today that profile also runs the 4,468 s test that it replaces. Task 6 states when it runs.
- [ ] **Step 10: Commit.** `Tests: compare facility quotes in rotation, keep the full check for the long gate`.

### Task 2: Judge one year in the living-start test

**Files:** `fes-sim/tests/living_start.rs`.

**Interfaces — produces:** `fn bankruptcies(sim: &mut Simulation, years: usize) -> (Vec<i32>, usize)` (bankrupt facilities by year, facilities alive at arrival); `fn check_free_start(seeds: RangeInclusive<u64>, years: usize)` with the body of today's test.

- [ ] **Step 1:** `living_start_free_mode` calls `check_free_start(1..=3, 1)`. Every start check stays, and so does the year-1 rule: fail at 10% or more, counted from `StartMark` over the facilities alive at arrival.
- [ ] **Step 2:** Add `living_start_free_mode_thirty_years_seed_1`, `_2` and `_3`, each `#[ignore = "long gate: 30 years"]` and calling `check_free_start(n..=n, 30)`, and add them to the `long` profile. One test per seed, because a single test would take 68 minutes. They keep the OPEN message for later years above 20%.
- [ ] **Step 3: Compare.** Run both. For each seed the year-1 bankrupt count and the facilities alive must be identical in the two outputs (compare the counts, not the rounded percentage). Put them in the report.
- [ ] **Step 4: Measure.** The one-year test alone takes at most 400 s (estimate 250 s; it was 4,096 s in the suite).
- [ ] **Step 5:** Update the file's header comment: which years are run where. Commit `Tests: living start judges year one; 30 years move to the long gate`.

### Task 3: Account for every unsaved value

**Files:** `fes-sim/tests/save_continuation.rs` (new); `fes-sim/src/testing.rs`; `.superpowers/sdd/test-restructure/unsaved-state.md` and `.ko.md`.

**Interfaces — produces:** the register. Task 4 may start only when no row is open.

**Scope of the result:** a copy made between two complete turns, before any command is queued, with LOD mode 1 or 2. Mode 0 is outside it: `begin_turn` can read `LodState` at a quarter opening before the Lod phase writes it, while a load evaluates it again for the player's present position. Shipped data uses mode 1 (`config.csv:3`). Record the mode-0 difference in the register as a possible save defect for the Planner; do not fix it here.

- [ ] **Step 1: Complete the register.** One row per value that `Simulation::save` does not write: every field of `WorldState`, `SimContext`, `Simulation` and `TurnPipeline`, every service in `Services`, every field of every `System`, and every component field that its `write` skips. One row per nested field and lazy flag, not per struct. Columns: value, last writer and its phase, first reader in the next turn **including `begin_turn`, which runs before all phases**, verdict, evidence (`file:line`). Verdicts:
  - **rebuilt:** written before it is read in each turn, or rebuilt by the load path to the same value;
  - **derived:** depends only on saved values and definitions;
  - **unread:** no decision reads it (diagnostics);
  - **empty:** must be empty at the cut; the snapshot checks it;
  - **carry:** none of these. Task 4 must put it in the snapshot.

  Start from these rows, which the Planner has read. The verdicts are proposals to confirm:

| Value | Proposed verdict | What to check |
|---|---|---|
| `WorldState.opening_reserve` | **carry** | Set by `reserve_authored_opening` before scenario 1's warm-up; no save section holds it |
| `WorldState.contract_cash` | empty | Empty before `ScenarioRun::start` |
| `WorldState.exchange_budget` | rebuilt | `ExchangeBudget::take` drops a budget of another turn |
| `ScenarioRules` service | **carry** | `build` with `for_load` drops it when prehistory weeks > 0 |
| `LodState` | rebuilt in modes 1 and 2 | Constant in these modes; mode 0 is out of scope |
| `MarketFlows.multipliers` | rebuilt | `begin_turn` reads last turn's value. World events change the modifiers at Environment/DEFAULT and the fold runs at Environment/LATE, so at the end of a turn the value equals a fresh fold. Only scenario scripts add modifiers after that, and they start at arrival |
| `NodeTolls` | rebuilt | `on_loaded` of the policy system; check the readers in `begin_turn` |
| `BondOffers` | rebuilt on first use | Load marks it invalid; the next preview or command fills it |
| `RouteTable`, `RoadDistances` | derived | History events change roads; `restore_roads` applies the saved `HistoryLog` again |
| `MarketStore.good_raw` | derived | Filled from the good definitions at layout |
| `MoneyTotals` | rebuilt | Computed at quarter close; its only reader is `FinanceSystem`, directly after (`finance_system.rs:155-161`) |
| `CreditStats`, `MerchantTripStats` | unread | `preview.rs` and `lifecycle.rs` copy them; check that no decision uses them |
| `OpeningRequests`: hires, releases, roles, reservations, exits | empty | Taken by `open_quarter` |
| `OpeningRequests.outcome` | unread | Stays after each quarter opening, so the service itself exists. Today only tests read it |
| `DevelopmentState.subsidy_rate`, `subsidy_left` | rebuilt | Production writes both before it reads them |
| `AssetMarkets.burst_nation` | rebuilt | Set at quarter close before Finance reads it; check the system order |
| `CapitalizedPostings` | rebuilt | Marks belong to the turn that wrote them; its equality is always true, so no comparison shows a difference |
| `MerchantSystem` insurer and dealer cache | derived | Refreshed only when the group count changes, but it reads `groups.node`. Headquarters moves change `node`. Today only carriers and trading companies move, and the cache uses guilds and wholesalers |
| `CurveMemo` | derived | Result depends on the ratio and the parameters only |
| `ContractSystem.refused` | rebuilt | Cleared each new year before signing |
| `InvestmentSystem` lists | rebuilt | `list_by_node` clears them |
| `EventBus.turn_log` | rebuilt | Cleared by `events.begin_turn` |
| `EventBus` pending events; `CommandQueue` | empty | A load drops both |
| `EventBus` handlers | derived | Subscribed by the modules. A test that subscribes must do so on both worlds |
| `TierSchedule`; `household_core`, `nation_start`, `continent_start`, `international_bank` | derived | From config and map |

- [ ] **Step 2: Write the comparison helper.** `service_checks()` compares a live value with a fresh one in the same world. It cannot compare two worlds, so add:

```rust
// src/testing.rs: live values that the save leaves out, read directly from one world.
// LodState.detail, MarketFlows.multipliers, NodeTolls (both lists), subsidy_rate, subsidy_left,
// burst_nation, MoneyTotals, and every further "rebuilt" value of the register. Values with the
// verdict "unread" (OpeningRequests.outcome, CreditStats, MerchantTripStats) are not in the list.
pub struct LiveValue { pub name: &'static str, pub written: Written, pub values: Vec<i64> }
pub enum Written { EveryTurn, QuarterOpening, QuarterClose, YearOpening, OnDemand } // writer's time
pub fn live_values(sim: &Simulation) -> Vec<LiveValue>;

// tests/common: shared with Task 4
pub struct Difference { pub turn: i32, pub what: String } // save section key, live value or "events"
/// Compares the save sections at the cut. Then steps both worlds `weeks` times and compares, after
/// each step, the turn's events in order, every save section, and each live value whose writer has
/// run in both worlds since the cut.
pub fn same_future(original: &mut Simulation, copy: &mut Simulation, weeks: i32)
    -> Result<(), Difference>;
```

  Compare save sections, not `world_hash`: the hash leaves out the statistics section. A load starts some live values at zero until their writer runs. `MoneyTotals`, for example, is written only at a quarter close, and `FinanceSystem` reads it directly after that. Therefore a value is compared only after its writer has run. An `OnDemand` value (`BondOffers`) is compared after an explicit refresh in both worlds. Fields of a `System` cannot be read from `&Simulation`: add `fn live_values(&self) -> Vec<LiveValue> { Vec::new() }` to the `System` trait under the `testing` feature, and override it where the register has a row (`ContractSystem.refused`, `InvestmentSystem`, the merchant cache). Compare the **carry** values (`opening_reserve`, `ScenarioRules`) directly at the cut. If a register row shows a reader **before** the first writer after the cut, the verdict is **carry**, not **rebuilt**.
- [ ] **Step 3: Add the tests** on Free data, seed 1. Each test covers LOD modes 1 and 2 and sets the mode in the definitions of both worlds. Turns are absolute (the player arrives at turn 26):
  - `copies_made_in_mid_quarter_and_at_a_quarter_opening_match`: copies at turns 32 and 39, compared through turn 58. It passes the quarter openings at 39 and 52. Full gate, at most 300 s; exclude the binary from the `quick` profile.
  - `copies_made_at_four_points_match_for_a_year`, `#[ignore = "long gate: 52 weeks from four save points"]`: copies at turns 32, 45, 51 and 52, 52 weeks each. Add it to the `long` profile.
  - `the_comparison_names_the_section_of_a_moved_coin`: move one coin between two households of the copy. The result is `Err` at the cut with the household cash section.
- [ ] **Step 4: Run them.** All pass. A difference is a real save defect: report the turn, the section and the register row to the Planner, and stop Task 4. Tasks 1 and 2 keep their effect.
- [ ] **Step 5: Planner check.** The Planner reviews the register against the source before Task 4 starts.
- [ ] **Step 6: Commit** `Tests: compare saved copies with an uninterrupted world`.

### Task 4: Build each scenario world once per run

**Files:** `fes-sim/src/builder.rs`, `fes-sim/src/builder/warmed.rs`, `fes-sim/tests/common/shared_world.rs`, `fes-sim/tests/scenario_play/mod.rs`, `fes-sim/tests/scenario_restore.rs`, `fes-sim/tests/scenario_s1.rs`, `scenario_s2.rs`, `scenario_s3.rs`, `preview_fullscale.rs`, `.config/nextest.toml`.

**Interfaces — produces:**

```rust
// builder.rs
/// A world after prehistory and warm-up, before the player arrives.
pub struct WarmedSimulation { /* sim, database, seed, opening, scenario_def */ }
impl PausedSimulation {
    pub fn warm_up(self) -> Result<WarmedSimulation, SimError>;
    pub fn resume(self) -> Result<Simulation, SimError>; // self.warm_up()?.arrive()
}
impl WarmedSimulation {
    pub fn arrive(self) -> Result<Simulation, SimError>;
}

// builder/warmed.rs, feature "testing"
impl WarmedSimulation {
    pub fn snapshot(&self) -> Result<Vec<u8>, SimError>;
    pub fn restore(db: GameDatabase, map: MapDef, def: ScenarioDef, bytes: &[u8])
        -> Result<WarmedSimulation, SimError>;
    pub fn simulation(&mut self) -> &mut Simulation; // to step and compare before arrival
}

// tests/common/shared_world.rs
/// Returns the run's bytes for `key`. Builds and publishes them if no file exists yet.
pub fn shared(key: &str, build: impl FnOnce() -> Vec<u8>) -> Vec<u8>;
/// For a test that built its own world: publishes the bytes, or checks that they equal the
/// published ones.
pub fn publish(key: &str, bytes: &[u8]);
// Both call an inner function that takes the folder and a hook between closing the temporary file
// and publishing it. The tests of Step 2 use it.

// tests/scenario_play/mod.rs
pub fn start(def: ScenarioDef) -> Simulation;       // shared world
pub fn start_fresh(def: ScenarioDef) -> Simulation; // builds, publishes the snapshot, continues unsaved
/// Entry 0 is the state directly after arrival, before any command. Then one entry per week: turn,
/// every preview with its command and full `CommandPreview`, commands queued, events, (key, length,
/// `fes_save::section_hash`) of every save section, objectives, statement. Never keep the section
/// bytes: one full-scale save is 218 MB and is not compressed.
pub struct PlayedWeek { /* … */ }
/// `record: None` plays without saves and records; the golden tests of the full gate use it.
pub fn golden_s1(sim: &mut Simulation, record: Option<&mut Vec<PlayedWeek>>); // _s2, _s3
```

**Decisions:**
- **The cut.** `warm_up` ends directly after the warm-up loop of `resume` (`builder.rs`, `for _ in 0..warmup`). `arrive` is everything after it: free-mode placement, the `StartMark` write, the authored `opening`, `ScenarioRun::start`. Game and tests use the same two functions. The cuts of the shipped scenarios are turns 53 (S1), 24 (S2) and 56 (S3).
- **Snapshot content:** a version tag, the `Debug` text of the scenario definition, the turn of the cut, `opening_reserve` (`None` or `Hold` with account, currency and coins; `Account` already has a `Wire` format), every other **carry** value of the register, then `Simulation::save()`.
- **Restore order:** check tag, definition, seed and turn; `Simulation::load` with unchanged validation, without `.scenario(def)`; assign `opening_reserve` (do not call `reserve_authored_opening`, which would take the coins a second time); add the `ScenarioRules` service through the same function that `warm_up` uses, with `Opening::Off`; keep the authored opening for `arrive`. No `on_loaded` hook reads `ScenarioRules` today; the register records this.
- `snapshot` returns an error if LOD mode is 0, if an **empty** value of the register is not empty (`contract_cash`, `pending_raids`, `stored_delivery`, event and command queues, the requests in `OpeningRequests` through a new `pub(crate) fn opening_requests_pending`), or if the reserve is a `Bid`.
- A saved scenario in progress stays refused by `Simulation::load`. `preview_fullscale` tests this attempt and keeps its R-6 failure.
- **Files:** `env!("CARGO_TARGET_TMPDIR")/shared-worlds/<NEXTEST_RUN_ID>/<key>.world`. No world survives into another run, so no fingerprint of source or data is needed. Without `NEXTEST_RUN_ID` (plain `cargo test`, as in CI) `shared` uses a map in the process and no file: a process ID can come back and would find an old world.
- **Lock:** open `<key>.lock` with read and write access, without truncation; `File::lock`; check for the world file again; write a uniquely named temporary file in the same folder; close it; publish it with `std::fs::hard_link(temporary, target)` and delete the temporary name. `hard_link` fails if the target exists; a rename would replace it. Process death releases the lock. One run writes about 1 GB (four worlds of about 218 MB), so run folders older than one day are deleted, and errors of the deletion are ignored. This is cleanup only: if a folder of a running test run disappeared, the next test would find no file, create the folder again and build the world. The result stays correct.
- **Golden tests** call `start_fresh`. They always build, without waiting for the lock, so they check an uninterrupted world. They publish without the lock too, because `hard_link` is atomic. If another test published first, the golden test compares its own bytes with the file and fails on a difference. Thus a world is built at most twice per run, and every test also works alone.
- Nextest priorities: 100 for the three golden tests, `living_start_free_mode`, the quote rotation, `js_safe_integers` and `input_grades`; −50 for the other scenario tests and `preview_fullscale`. Priorities only save waiting time. Correctness does not depend on them.

**Steps:**

- [ ] **Step 1: Split `resume`.** `cargo nextest run --all-features -p fes-sim -E 'binary(=build) | binary(=prehistory) | binary(=scenario_core)'` and `fes-golden check --fixtures fixtures --runs --run Default_Seed2` pass without a fixture change. Before the commit run all golden checks of rule 13: `builder.rs` is engine code.
- [ ] **Step 2: Write the world-file tests** in `scenario_restore.rs`, with small byte strings instead of worlds:
  - `concurrent_callers_build_the_world_once`: four threads call the inner function; the build counter is 1 and all results are equal.
  - `an_unfinished_world_is_built_again`: the hook before publishing panics; the next call builds and returns complete bytes.
  - `a_killed_process_releases_the_lock`: the test starts its own binary as a child process that takes the lock and waits; it kills the child; the next call builds within 10 s.
  - `a_deleted_folder_is_built_again`: the folder is removed after the first publish; the next call builds and returns the same bytes.
  - `a_second_run_does_not_reuse_the_world`: another run folder builds again.
  - `a_different_world_is_not_published_over_the_first`: `publish` with other bytes fails and the file stays.
- [ ] **Step 3: Write the restore tests**, each `#[ignore = "long gate: full-scale scenario copies"]`:

```rust
#[test] fn restored_world_matches_for_a_year_s1()   // and _s2, _s3
// warm_up() once; copy = restore(snapshot()); same_future(original, copy, 52).

#[test] fn restored_scenario_plays_the_same_s1()    // and _s2, _s3
// arrive() on both; run the golden driver on each world separately; compare the two Vec<PlayedWeek>.

#[test] fn dropping_the_buyers_hold_is_noticed()
// Scenario 1. The restored copy holds (buyer, currency 0, 160 coins), as the original does.
// Then clear it: the coin total of currency 0 (`Account::balances`) is exactly 160 lower,
// and the played weeks differ.
```

  Each driver asks **its own world** for previews and quantities, as the player does. Do not copy a command list from one world to the other: that would hide a changed decision. The drivers contain no final assertions; these stay in the golden tests. S3 is compared to its end. Both worlds must show the R-6 result (6 of 12 units sold), so this test passes while the golden test fails as before.
- **Memory:** a restore test holds two full-scale worlds (608 MB each after the build, 1.2 GB more at the peak of the build) and two saves. Put the 7 tests into a Nextest group `restore` with `max-threads = 3`. Raise it only if the measured peak allows.
- [ ] **Step 4: Implement `warmed.rs` and `shared_world.rs`, and add the 7 tests to the `long` profile.** Each shipped snapshot must pass every check of `Simulation::load`. If one is refused, stop and report; do not loosen a check. Run the scenario 2 tests of Step 3 first: it is the cheapest world. Continue with 1 and 3 only when scenario 2 passes.
- [ ] **Step 5: Run all Step 3 tests.** All pass. A difference stops the task: report turn and section, and do not exclude the section from the comparison.
- [ ] **Step 6: Switch the scenario tests** and set the priorities. `start_fresh`: the three golden tests. `start`: the other 11 tests of `scenario_s1`–`s3` that build a world, and `preview_fullscale`. Each still gets its own `Simulation`, so no test sees another's commands.
- [ ] **Step 7: Measure.** Run `cargo nextest run --all-features -E 'binary(/scenario_s[123]/) | binary(=preview_fullscale)'`. The same tests pass and fail as before, with the same messages. Each world is built at most twice (with `--success-output final`, print `built` or `loaded`, seconds, and seconds waited for the lock). The sum of test times is at most 7,000 s (it was 12,743 s; estimate 6,000 s). Record load time and peak memory at 6 parallel.
- [ ] **Step 8: Commit** `Tests: build each scenario world once per run`.

### Task 5: Share the full-scale free world

**Files:** `fes-sim/tests/common/shared_world.rs`, `fes-sim/tests/living_start.rs`, `fes-sim/tests/input_grades.rs`.

**Interfaces — consumes:** `shared` from Task 4. **Produces:** `pub fn fullscale_arrival() -> Simulation` (seed 1, shipped data, `Simulation::save` and `load`).

- [ ] **Step 1:** `input_grades::fullscale_supply_covers_opening_balances` builds six worlds: three with changed supply and no prehistory, then the shipped seeds 1–3. Only the shipped seed 1 of the second loop is published, with `publish`. The other five builds and all assertions stay.
- [ ] **Step 2:** `fullscale_arrival` builds the world itself when no file exists, so each test also works alone. `living_start_full_scale` and the full-scale part of `vehicle_makers_are_placed` call `fullscale_arrival`. Both only read. Take `&Simulation` so that the compiler keeps it that way.
- [ ] **Step 3:** Before the switch, run `same_future` with 0 weeks on the built and the loaded world. Then compare the printed numbers of the three tests with the numbers before the change: identical, except the elapsed time that `living_start_full_scale` prints.
- [ ] **Step 4: Commit** `Tests: share the full-scale free world among tests that only read it`.

### Task 6: Three gates

**Files:** `.config/nextest.toml`, `Docs/superpowers/agent-rules.md` and `.ko.md`.

- [ ] **Step 1: The `long` profile** (created in Task 1, extended by Tasks 2–4). `[profile.long]` has `fail-fast = false` and a `default-filter` that names exactly the long-gate tests. Command: `cargo nextest run --all-features --profile long --run-ignored only`. The timing and report tests that were already ignored are not in the filter.
- [ ] **Step 2: Check the list.** `cargo nextest list --all-features --profile long --run-ignored only` shows exactly 25 tests: 13 quote groups, 1 fault test, 3 thirty-year living starts, 1 save-point test and 7 restore tests.
- [ ] **Step 3: Write the gate rules** in `agent-rules.md` §3 and §4, replacing "full suite at every step":

| Gate | When | Content |
|---|---|---|
| Quick | Every plan step, before its commit | `--profile quick`, then the tests of changed code and the tests that failed last time with `--ignore-default-filter -E '<tests>'`, because the quick profile hides some of them |
| Full | Every 5 steps, before a push, and at any step that changes `fes-core`, shared test helpers, `data/`, config or the pipeline | `cargo nextest run --all-features` |
| Long | End of a plan and before a push | `--profile long --run-ignored only` |
| Long, quote part | A step that changes a **quote** path below | the rotation test, then the long profile with `-E 'test(every_facility_quote_matches) \| test(rotation_catches_the_faults)'` |
| Long, save part | A step that changes a **save or start-up** path below | `save_continuation`, then the long profile with `-E 'binary(=save_continuation) \| binary(=scenario_restore)'` |

  Paths that need a part of the long gate:
  - **quotes:** `intermediation/carriage/`, `intermediation/agency*`, `facilities/remote_sale*`, `demand_forecast.rs`, `economy/markets/lots*`, road distances, encounter rules, and the code and data they read: carriage, agency, risk, wage, toll and price settings in `data/` and `fes-data/src/config/`;
  - **save and start-up:** `fes-save`, `simulation.rs`, `builder*`, `pipeline.rs`, `events.rs`, any `Component` `read`/`write`, `stats/save*`, `start/history.rs`, `scenario/`, a new or changed field of a `System`, a service or `WorldState`, `tests/common/`, `data/scenarios/`, map and facility data, and the settings `lod.mode`, `world.prehistory_weeks`, `world.sized_start`.

  If unsure, run the part. Golden checks keep their present rule (rule 13). Add the long gate to the pre-push gate in §4; the other commands of §4 stay. CI does not change: it runs `cargo test --all-features`, which skips ignored tests, so the long gate is a local duty and the rules say so. When a full gate fails, rerun only the failing test at the steps since the last full gate (about 3 runs for 5 steps).
- [ ] **Step 4: Compare old and new.** On the final tree run the full gate at 6 in parallel and the long gate. Every test of the 14b run is present, or the report lists its successor and shows for each old assertion where it runs now. The failures are exactly the R-6 five with the same reasons (use the comparator of Plan 3 step 14). Nextest then exits with 100; the comparator's exit code 0 is the pass.
- [ ] **Step 5: Report the times:** full gate wall time without the build (target about 45 min; above 50 min, report the slowest tests to the Planner before closing the task), quick gate, long gate and its two parts, and peak memory, all at 6 in parallel.
- [ ] **Step 6: Copilot's commit check passes. Commit** `Tests: quick, full and long gates`.

## Expected effect

Sum of test times at 6 in parallel, plus 10% idle time. All are estimates except the first row. Scenario tests spend most of their time on building the world: 85% of 216 call-stack samples, most of them from scenario 1.

| After task | Sum of test times | Ideal | With idle time |
|---|---:|---:|---:|
| now (measured) | 30,235 s | 84 min | 93 min |
| 1 | about 25,300 s | 70 min | 77 min |
| 2 | about 21,500 s | 60 min | 66 min |
| 3 (adds a check) | about 21,700 s | 60 min | 66 min |
| 4 | about 15,000 s | 42 min | 46 min |
| 5 | about 14,600 s | 41 min | 45 min |

The first draft said 42 minutes. It left out the new check of Task 3, and it took too little time for the part that each scenario test still plays by itself.

**Long gate** (estimates from the measured 14b numbers; the Planner corrects the rules of Task 6 if the measured times differ much):

| Part | Sum of test times | Wall time |
|---|---:|---:|
| Quotes: 13 groups and the fault test | about 6,100 s | about 25 min |
| Saves: restore tests (3 at a time) and save points | about 10,800 s | about 60 min |
| Living start, 30 years, three seeds | about 4,100 s | about 25 min |
| All together | about 21,000 s | about 70–80 min |

A push therefore costs about two hours for the full and the long gate together, once, instead of 93 minutes at every step.

## Not in this plan

- Merging the 30-year integer check into the golden run (about 5 minutes). It would check a different starting world. The report recommends keeping the check as it is.
- Making the economy code faster, reusing worlds between runs, and sharing worlds by a Nextest setup script.

## Decisions approved by the user (2026-12-16)

1. The 30-year living-start run moves to the long gate. The 30-year integer check stays in the full gate.
2. The three gates of Task 6 replace "full suite at every step".
3. Outside the long gate, the quote comparison is a rotation: an error of one ordinary lot in one week is caught with probability 1/13.
4. Outside the long gate, mode 2 does not compare all lots in the first week after a rule or price change, which the report asked for.
5. The long gate takes about 70–80 minutes at the end of a plan and before a push.
