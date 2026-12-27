VERDICT: PASS

Reviewed by reading only (no build, no test run), on d1357c61. Paths are under `engine/fes-sim`.

## Blocker

None. I found no sequence in normal play where syncing after every step changes a result, a save or a hash, or leaves the columns out of step at a point where the game can save.

## Medium

None.

## Low

1. **`finish_turn` still dispatches with the bare call** (`src/pipeline.rs:329`, `ctx.dispatch_events()` under `finish:dispatch`). It bypasses `dispatch_phase`, but nothing can observe the gap: the sync at `src/pipeline.rs:341` runs before the turn ends, and the replay records the whole of `finish_turn` as one `clock` step. Harmless today; using `dispatch_phase` there would make the rule have no exception.

2. **The replay side of the fix has no test.** `a_turn_that_adds_a_group_beside_a_claim_replays` (`tests/credibility_custody.rs:832-847`) replays with nothing ported (`&[]`, line 845), so `execute_record` never calls `run_system` (`src/replay.rs:371-374`). The test proves the recording loop (`advance_observed` → `run_step`) and the section restore; it would still pass if `run_system` called `s.execute(ctx)` again. The sync after a dispatch is also untested, as the builder says.

3. **The `is_err()` of the no-drop test cannot tell why the load is refused** (`tests/credibility_custody.rs:828`). The test writes a claim of 500 with no coins in national custody, so `validate_custody` (`src/agents/banks.rs:252-268`) refuses on the `held` sum alone, whatever the columns' length. The assertion that pins the guard is line 826 (`BankState == before`); that one fails for the right reason if `fit_claims` shrinks without the guard.

4. **Many test helpers call `System::execute` or `ctx.dispatch_events()` directly** (for example `tests/common/credibility.rs:123`, `tests/systems_banks.rs:164-165`, `tests/pipeline.rs:170`). They bypass `run_step`; none of them saves or replays after adding a group, so no test is wrong, but such a test would not see the invariant.

## Answers to the six points

**1. Determinism.** No change.
- The columns are written only at version 7, which needs a non-zero claim (`src/agents/banks.rs:293-325`). In a world with no claim, growing them changes no byte and no version, so no hash or save moves.
- With a claim, the new row is `(0, -1)` and arrives after the adding system and not at `finish_turn`. The bytes at every point where the game can save (after `begin_turn`, after `finish_turn`) are the same as before, as both already synced.
- No reader depends on the length: `placeable`, `count_entrusted` and `set_off_claim` use `.get(g)`, `move_custody` calls `sync_claims` itself, `change_claim` grows to `group + 1`, and `claims_at` never matches `-1` (`src/economy/national_credibility.rs:118-235`, `src/agents/bank_npc.rs:237-241`, `src/agents/banks.rs:179-197`). A missing row and a `(0, -1)` row read the same.
- Open-week save: only the six goods trades are immediate (`src/turn_opening.rs:218-228`); none adds a group. Mid-turn saves do not exist.
- Workers: the sync runs on the main thread between systems and reads two lengths; 1 and 4 workers cannot differ through it.
- The early return takes no `get_mut`, so it makes no rollback copy (`src/world/rollback.rs:172-176`).

**2. Turn loops.**
- Through `run_step` / `dispatch_phase`: `advance` (`src/pipeline.rs:199-212`, used by `step`, `advance_week`, warm-up), `run_clocked` (146-165, `step_timed`, `step_clocked`), `advance_observed` (176-197, step recording), `run_system` (100-106), replay dispatch (`src/replay.rs:375`).
- Bypass, harmless: `finish:dispatch` (Low 1); `preview_queued` runs commands with `run(ctx, …)` (`src/preview.rs:187-190`) and restores both sections afterwards, with the sync in `load_section`; `apply_now` runs one immediate trade outside the pipeline, which adds no group; test helpers (Low 4).
- No other crate under `engine/` runs systems itself. There is no batched or parallel system loop.

**3. Cost.** `claims_fit` is two type-map lookups, one `count()` and two length compares: no allocation, no write. It runs once per system and once per phase, about 50 times a turn (roughly 40 systems, 9 phases), so a few microseconds a turn at most. `run_clocked` counts it inside the system's time, which is negligible.

**4. Ordering.** No hazard found.
- All readers tolerate a short column (point 1), so a system that adds a group and then reads claims in the same step is safe; the builder's note that the table can be one row ahead inside a system is correct.
- `debug_assert!(claims_fit)` stands only after a sync or a full restore (`src/pipeline.rs:263`, `342`, `src/preview.rs:199`, `src/simulation.rs:288`), never inside a system.
- `GroupTable` has no row removal; a rollback rewind restores banks and groups together. A shrink after a step still pops only `(0, -1)` rows.

**5. Tests.** The replay test fails for the right reason before the fix (recorded banks one row short, the restore of `agents.groups` grows it, hash differs); see Low 2 for its limit. The no-drop test: Low 3. The fixture correction is right: `pay_out_loan` returns `capital_part = amount + interest - term_due`, and `term_due` is 0 for a national lender (`src/agents/private_banks/lender.rs:339-363`), so `capital_part == balance`; `LoanTable::add` and `NpcLoanTable::add` already push that.

**6. Seed-founding lane.** No bypass. Groups are added at run time only in `found_facility` (`src/agents/investment.rs:877-880`, called from `InvestmentSystem`), `open_facility` (`src/agents/state_projects.rs:545-551`, from `StateProjectSystem`), `FoundCompany` (`src/commands/facility.rs:308-309`, in `core.commands`) and `form_company` (`src/agents/intermediation/hiring/succession.rs:262-263`, from `open_quarter` inside `begin_turn`, synced at `src/pipeline.rs:262`). `agents/production/seed.rs` adds no group and runs no system. `money_ledger::family_at` has no caller outside tests.

## Not checked

- Nothing was compiled or run: the builder's test counts, the "failed before the fix" claims and "no default-suite hash moved" are taken from the report.
- The recorded step files (`replay::*`, `systems_finance_a`, `fes-golden`) are red and outside the default filter, so a shift in a mid-turn record of a world with claims would not show there.
- Scenario code after the turn (`src/simulation.rs:124`) and event handlers were not read line by line; I searched them only for group additions and found none.

END OF REVIEW
