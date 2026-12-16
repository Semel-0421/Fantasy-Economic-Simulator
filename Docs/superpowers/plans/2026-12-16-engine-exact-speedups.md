# Engine exact speed-ups — plan · 2026-12-16

Follows `2026-12-16-engine-probe-baseline.md`. Evidence: `Docs/superpowers/research/2026-12-16-engine-probe-baseline/README.md` (commit d4904e7). Base branch: `claude/relaxed-gates-83gt3t`.

**Updated 2026-12-17: everything after Task 2b (Tasks 3, 4, 5, "After Task 2's numbers", Order) is replaced by `2026-12-17-engine-speedup-integrated.md`. Rules 1–5 and the records of Tasks 1, 2 and 2b in this document still hold.**

Goal: cut full-scale turn time with changes that leave every result identical. No rule, number, frequency, entity count, save format or precision changes. Anything that cannot be shown identical goes to the user as a separate decision.

## Rules for every task

1. `AGENTS.md` and `Docs/superpowers/agent-rules.md` apply. Stage by path. No fixture re-recording. No test skipped or shortened.
2. A speed-up task passes only when all of these hold, on the same machine, against its own base commit:
   - **Turn-state equality** (Task 1): identical per-turn state digest for fullscale seed 1 and seed 2 (52 play weeks) and S1 seed 11 (53 start-up weeks), start-up included.
   - **Invariants** (Task 1): no violation in the same runs.
   - **Shadow check**: where the task replaces a computation, the old computation stays available under `cfg(test)` or the `testing` feature and a test asserts both agree on real full-scale inputs.
   - `fes-golden check` exactly as `.github/workflows/engine.yml`; `cargo fmt --check`; `cargo check --workspace --all-targets --all-features`; both wasm32 checks; file-length script; the focused tests of the touched module.
   - **Counters** move as the task predicts; **time**: 3 runs before and 3 after, alone on the machine, median and range reported. A change under 10 % is judged by counters, not by time.
3. One task = one commit series on its own worktree branch. Tasks that touch the same file do not run in parallel.
4. Long runs use a detached process waited on by the session (approved). Measurements never share the machine.
5. Report in English with a Korean copy for anything the user reads. State what was not verified.

## Task 1 — equality harness (no engine behaviour change)

Extend the harness `Docs/superpowers/research/2026-12-16-refactor-baseline`:
- `--digest`: after every start-up week and play week (and after the opening assignment) print `turn, sha256(save bytes), event count, sha256(events)`; one CSV per set. No probe needed; build with `--no-default-features`.
- `compare.py`: two digest CSVs → first differing turn and field, or "identical N turns".
- Invariants, checked each turn in the same run (`--invariants`), failing with turn and entity: total coins per continent conserved apart from minted amounts (reuse the checks in `tests/coin_conservation.rs`); goods: lot quantities never negative and custody totals equal table totals; journal: every posting balanced, no posting for a closed quarter; contracts: no settled contract with an open obligation; ownership: every facility, vehicle and share has exactly one owner. Reuse existing test helpers; where a helper is test-only, move it behind the `testing` feature rather than copy it. List any invariant that could not be expressed and why.
- Record the reference digests of the base commit for the three sets under `Docs/superpowers/research/2026-12-16-engine-exact-speedups/digests/`.
Done when: two runs of the base commit give identical digests (determinism shown), the invariants pass on the base commit, and a deliberate one-line fault in a scratch build is caught by both (fault not committed).

## Task 2 — finer probe rows (probe only)

Sub-timers: `agents.facility_remote_sale` (per pass), `contracts/signing_loop` (quote, negotiate, sign, per-signing bookkeeping), `merchants/wholesale_bids` (retail queue rebuild vs bid building), `open_quarter/apply_opening` (per step), `finish:operating_arrears`, `quarter_close/archive` (serialise vs compress), `economy.pricing`, `agents.production`.
Counters: checkpoint captures and restores per site (lifecycle 244, 875→889/898, succession 574→577, lifecycle 253, 264); cargo table lookups through a handle passed by the callers; aggregate-path entries in mode 1 (`MerchantFlowJob`, `CarriageMode::Aggregate`, pooled merchants) — expected 0, this is the evidence for the LOD plan.
Done when: the existing probe tests pass, residual stays under 5 %, one fullscale seed 1 profile run is added to the report with the new rows. Can run in parallel with Task 1.

## Task 3 — hire queue: stop evaluating pairs that cannot carry (Q1, Q4)

Where: `agents/facilities/remote_sale/quotes.rs` `plan_direct` (555–620) and `Comparison::direct_trip` (419–455); callers in `remote_sale.rs` (`queue_facility_hires/lot_loop`).
Fact: 83.5 M `direct_trip` calls a year, 98.9 % return for zero capacity; 43.7 s, 22 % of the year.
Change, in this order, each a separate commit with its own equality run:
1. Return before `self.load(...)` when `units <= 0`.
2. Lift whatever part of the capacity test does not depend on the destination out of the destination loop, so a row with no room is skipped once per lot instead of once per destination. First read `direct_facility_room_with_inputs` and `facility_vehicle_room` and write down which inputs each uses; if capacity depends on the destination, say so and stop at step 1 plus a per-row pre-check that is provably implied.
3. Share the destination list between lots with the same (origin, good, horizon) inside one call of the lot loop (Q4), only if step 2 leaves it above 1 % of the year.
Keep row order, destination order and every tie-break. The `compared` update and the `assigned` check must see the same sequence of non-skipped pairs.
Done when: rules 2 hold; `direct_trip.calls` falls by the predicted amount; `plan_direct.lots` and every other counter outside this loop are unchanged.

## Task 4 — wholesale bids (M1)

Where: `agents/merchants/system.rs:400` (`merchants/wholesale_bids`) and `prepare_wholesale_bids`.
Fact: 22.4 s a year, 70 % of the merchant system, a third of every ordinary week.
Depends on Task 2's split. Change only the part the split shows dominant; the review's reading is that the retail queue is recomputed per bid. Shadow check: old and new bid lists equal, in order, for every merchant on at least one ordinary week, one quarter-open week and the year-open week of fullscale seed 1.
Done when: rules 2 hold.

## Task 2b — split the hiring queue before Task 3

Task 2 showed the direct path inside `agents.facility_remote_sale` is 1.2 s against 11.1 s non-direct, so Task 3's gain is unproved. `begin:queue_facility_hires` (44.5 s, lot loop 43.7 s in `agents/facilities/remote_sale.rs:163`) calls the same `quotes::plan_direct` and was not split. Add probe rows under `queue_facility_hires/lot_loop` for staging (`with_staged`), `plan_direct` and its parts (destination loop, `Comparison::direct_trip`, load, retail and input lookups), `record_compared_load` and `queue_facility_opening_hire`, with call counters. Same rules as Task 2 (labels with `/`, no behaviour change, digest equal to the references). Task 3 starts, unchanged or re-aimed, only after these numbers are reported.

## Task 5 — opening checkpoints (Q9, approval class)

Investigation (read-only, 2026-12-16): every capture snapshots the whole world. One per quarter comes from the round loop (`lifecycle.rs:242`); about 98 % come from `release` (`lifecycle.rs:875`) and `try_closing` (`succession.rs:574`). All restores are reachable with shipped data on normal control flow; none ran in the nine measured runs.
- 5a (withdrawn 2026-12-17): Task 2 counted 0 captures at 875 over fullscale seed 1 (111 at 574, 4 at 244), so an undo record there saves nothing.
- 5b (not proposed): `succession.rs:574` carries all the cost (111 captures, about 13 s) but needs a section-subset snapshot whose touched set is unproved.
- 244 and 253/264: one capture per quarter; leave.

## Later, after Task 2's numbers

Contract signing loop (15.6 s), quarter archive (9.8 s), operating arrears (7.5 s), facility remote sale (20–30 s), payroll scans (8.7 s), opening `plan_opening` (10.3 s). Dropped as below 1 %: calendar reuse and incremental calendar (CT-3, CT-5), NPC borrower index (part of M6), quarter-close fold (OT-3).

## Out of scope

Parallelism, warmed scenario cache, LOD aggregate code removal and its mode-0/2 tests (own plan; commit 0c7b18d is held for it), test shortening (Task 6 of the test plan), fixing the five known failing tests, the stale `web/tests/fixtures`, clippy clean-up.

## Order

Task 1 and Task 2 in parallel → Task 2b → Task 3 and Task 4 in parallel (different files), each measured alone → re-measure all sets and update the baseline report.
