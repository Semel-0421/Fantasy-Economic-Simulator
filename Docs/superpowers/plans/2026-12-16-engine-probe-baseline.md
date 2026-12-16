# Plan: merged-tree validation, engine probe layer, bond-preview fix, LOD fixed to mode 1

Status: approved by the user 2026-12-16 (Tasks 1-3 "full approval"; Task 4 "C# parity is dropped, fix it for this engine"; Task 5 "exclude LOD mode completely", then "exclude mode 2 too, fix to mode 1"). Korean copy: `.ko.md`.
Base: `codex/refactor-review` engine tree 182f0ba. Builder: Codex (gpt-6.1-sol, high effort).
Goal: a trusted baseline on the merged tree and a per-step breakdown of the time now outside system timers. No behaviour change.

## Rules for every task
- Game rules, numbers, save format, event order unchanged. Probe code is behind cargo feature `probe` (off by default) and must not read or write simulation state or RNG.
- Golden hashes are not an acceptance criterion of this plan. The release gate (agent-rules §13) stays as is and is run separately.
- Every log starts with `git rev-parse HEAD` and the full command line, and ends with the exit code.
- Never add or chain figures across seeds or run conditions.

## Task 1 — validate the merged tree (no code change)
Run on 182f0ba, record logs under `.superpowers/sdd/engine-probe/logs/`:
1. `cargo check --workspace --all-targets --all-features`; `cargo check -p fes-sim --target wasm32-unknown-unknown`; `cargo fmt --check`.
2. Full nextest default profile (-j 6) + the Plan 3 comparer. Expected: the same 5 known failures, nothing new. A new failure stops the plan.
3. Long profile, ignored tests: `every_facility_quote_matches_in_group_00..12`, `rotation_catches_the_faults`, `scenario_restore` (7), `living_start` 30-year (3 seeds), `save_continuation` year test.
4. `cargo clippy --all-targets --all-features --cap-lints warn` on 182f0ba and on 7107e64; diff by file+lint+message; list only the new ones.
Done when: all four logs exist with commit ids; report lists new failures/new lints or states none.

## Task 2 — probe layer (feature `probe`)
Files: `engine/fes-sim/Cargo.toml`, `src/pipeline.rs`, new `src/probe.rs`, call sites listed below.
1. `advance_clocked` passes its caller clock into `begin_turn` and `finish_turn`; each step pushes a labelled row. Without the feature the functions compile to today's code.
   - begin: `queue_facility_hires`, `relocation::advance_at_opening`, `prepare_opening_company_tax_periods`, `refresh_sale_currencies` (both calls), `bond_evidence::begin`, `open_quarter`, `prepare_company_tax_periods`, `relocation::dispatch`.
   - finish: consignments, `bond_evidence::close`, `accrue_storage`, `agency::finish_week`, `settle_weekly_company_tax`, `collect_operating_arrears`, `stats::finish_turn`, final dispatch, `news::finish_week`, `utilisation::finish_quarter`.
2. Sub-timers: inside `open_quarter` (checkpoint capture count/bytes/time, restore count/time, `apply_opening` rounds, entrant candidates), `queue_facility_hires` (stock, inputs, lot loop), `ContractSystem::execute` (run_week, first calendar, signing loop, per-signing calendar rebuild), `MerchantSystem::run_job` (prepare_routes, refresh_needs, prepare_wholesale_bids, execute), `run_payroll`, `BankSystem::run` stages, `stats::finish_turn` quarter close (archive encode, fold, statements).
3. Counters (u64, enum-indexed, per turn): lots / candidate rows / destinations in `plan_direct`; `direct_trip` calls and zero-capacity returns; `licensed_for_load` calls; `Negotiation::new` calls; `prospective_cost` calls and distinct keys; `group_utilisation` calls; `CompanyCalendar::rebuild` calls by caller; `fund_group_cash` full scans; `payable_without_reserve_limit` scans; `carriage_progress.len()`; `CargoTable` find/quantity_of calls and rows visited; `NpcLoanTable::find` calls; journal lane lengths; table sizes (agents, facilities, groups, cargo rows, contracts, lots, loans).
4. Test first: a unit test that a `probe` build and a default build of the free world produce byte-equal saves and equal event sequences after 30 turns (covers a quarter open).
Done when: test passes; residual (turn total − all rows) < 5 % on every turn; wasm32 check passes with and without the feature; default-feature binary size and `cargo test` unchanged.

## Task 3 — measurement
Harness: extend `Docs/superpowers/research/2026-12-16-refactor-baseline/src/main.rs` (keep `outside_timers` as the residual).
- Runs: fullscale seed 1, 52 play weeks; S1 seed 11, 53 start-up weeks; one extra fullscale seed. 3 runs each, background load recorded, native release (LTO, cgu 1). WASM: one run each of seed 1 and S1 with the caller clock.
- Start-up split: `assign_opening` steps (evaluate_lod, plan_opening, hires, opening_roles, funding), prehistory weeks with system timers.
- Output: raw CSV, summary script, report (EN + KO) with median and range per row, counts beside times, and the turn classes kept separate (ordinary, quarter open, quarter close, year open, year close).
Done when: every candidate in the review's table has a measured share and a call count, or is marked "below 1 % — drop".

## Task 4 — a bond preview must not change the turn (behaviour fix, user decision)
Problem (code analysis, not yet reproduced): `Simulation::preview` runs `cmd.prepare` on the live context (`simulation.rs:82-85`); for bond commands that fills `BondOffers` for turn T (`commands/bonds.rs:196-199`) from the pre-turn world. The credit system's asks in turn T then hit the early return in `offers_of` (`bond_desk.rs:25-27`) and reuse those offers instead of building them from Finance-phase cash; the cache is only reset at `credit_system.rs:122`. `preview_queued` calls `prepare` too (`preview.rs:168`).
1. Failing test first: world A = preview a bond command at turn T, then step; world B = step only. Assert equal saves and events. Record whether it fails and how large the difference is (offers, bonds sold, cash).
2. Fix so that a preview leaves no trace: the offers a preview computes are not kept for the turn (restore the previous `BondOffers` after `preview`/`preview_queued`, or build them into a scratch copy). The Commands-phase `prepare` of a really queued command keeps today's behaviour. C# parity of the preview refresh is no longer required (user decision); update the doc comment at `simulation.rs:79-81`.
3. Check the fixtures: golden runs issue no previews, so `fes-golden check` is expected to stay equal; if it does not, stop and report (no re-record without a plan step).
Done when: the new test passes, `fes-golden check` is unchanged, the task-3 register row for `BondOffers` in `unsaved-state.md` is updated.

## Task 5 — LOD is fixed to mode 1 (user decision)
User decisions 2026-12-16: "exclude LOD mode completely", then "exclude mode 2 as well and fix to mode 1". Only mode 1 (every node detailed) is supported; shipped data already uses it.
1. Loading a config with `lod.mode` other than 1 is refused with a clear error (`fes-data` config load), with a failing test first. Tests that set mode 0 or 2 on purpose are listed in the report with a proposed fate (rewrite for mode 1, or delete with the feature) before any is changed.
2. Evidence step, no code change: show whether the aggregate paths do anything in mode 1 — `pool_idle_groups` and `run_flow` (`merchants/system.rs:95-102`, `merchants/aggregate.rs`), `CarriageMode::Aggregate` (`intermediation/carriage/quote.rs:60-66`), aggregate carriage (`merchants/aggregate/carriage.rs`), `merchant_generation.rs:111-112`. Use probe counters on fullscale seed 1 and the free world: calls, rows pooled, units moved, money moved. Existing saves may hold aggregate-carriage rows; report whether any shipped fixture or save does.
3. Do not delete the aggregate or focus-LOD code in this task. Removal is a separate plan written after step 2, because it touches save sections and old-save compatibility.
4. Docs: modes 0 and 2 are unsupported; save continuity, restore equivalence and every refactoring equivalence check cover mode 1 only.
Done when: the refusal test passes, shipped data and fixtures still load, `fes-golden check` is unchanged, the report holds the mode-0/2 test list and the step 2 counts.

## Out of scope
Any optimisation, cache, index, parallelism, scenario warm cache, Task 6 of the test-suite plan, fixture re-recording.

## Order and dispatch
Task 1 first (it may stop the plan). Tasks 2-3 on a branch from 182f0ba. Tasks 4 and 5 are independent of 2-3 and each get their own commit; run Task 3 measurements on the tree that includes 4 and 5 only if their tests show no change in the measured runs, otherwise measure before them. Orca was not available in the Planner's cloud session, so the user starts Codex with this file.

## Follow-up (separate plan after Task 3)
Shadow/invariant harness (old scan == new index; per-currency money conservation incl. escrows; payments == settlements; goods conservation; contract table equality; event and save-section equality), then the exact small changes ranked by Task 3.
