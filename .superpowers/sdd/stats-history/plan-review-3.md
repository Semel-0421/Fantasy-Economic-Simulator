VERDICT: REVISE

One blocker: the golden gate, a text fix of a few lines. The four blockers and ten should-fix items of review 2 are resolved in the plan. With the gate text corrected I would approve; no fourth full review is needed. By reading only: nothing was built or run. Paths are under `engine/fes-sim/src/` at 64f948b9 unless they start with another folder.

## Blockers

**1. The golden gate cannot pass, at the base or after Task 1.** The plan demands `fes-golden check` "with the recorded fixtures unchanged after every task. If a task changes a fixture, stop and report" (plan line 24; Task 1 Step 5, line 316; Task 5, line 440; Task 8b, line 576; Task 16 Step 2, line 873).

- *The base is already red.*
  - Plain check: it compares every key of `TURN0_KEYS` with `start.save` (`engine/fes-golden/src/lib.rs:20-22,158-180`). That list holds `agents.share_income` (`lib.rs:56`), which `fixtures/runs/Default_Seed2/start.save` does not contain. The four `start.save` files hold `agents.asset_markets` version 3; the code writes and reads only 4 (`agents/securities.rs:348,359`).
  - `--steps`: it loads each step's save through `Simulation::load_with` (`replay.rs:272`). `turn_0.bin.gz` holds `asset_markets` version 2 and `stats.history` version 21; both are refused.
- *Version 25 breaks `--steps` again after any re-record at 24.* Loading reads the statistics section (`simulation.rs:287`) and refuses every other version (`stats/save.rs:226`). C13's "outside the world hash, so fixtures do not move" is true for the hash, not for saves that must load. `tests/build.rs` also loads each `start.save` and compares all its bytes.
- *No step allows a re-record.* Rule 13 needs one (`Docs/superpowers/agent-rules.md:56`); the execution plan re-records only at M2 and M3 (`2026-12-14-plan4-execution.md:56`).

A careful builder therefore stops at Task 1, and Task 8b has no usable proof that it is a pure relabel.

**Fix (replace line 24's gate and the four steps):** "Before Task 1, record the runs of the base commit into a scratch folder. After each task that names the gate, compare the world hash of every turn with that record; all must be equal. The committed fixtures are not touched. Saves and step files that hold `stats.history` 24 are re-recorded once, at the join or milestone the lead names; until then the fixture failures present at the base, and those caused only by version 25, are listed in the report." Task 16 Step 2 then runs the full gate after that re-record.

## Should fix while building

1. **Task 4, `a_scope_is_the_sum_of_its_children` (plan line 388) is false as written.** It says nation = Σ regions. `BankReserve` and `NationalCustody` sit at the nation node (`stats/account.rs:125`), and `finish_week` books a balance at its own node, then adds it to the parent (`stats/regional.rs:84-117`). `bank_own` and `demand` will differ. Write "plus the nation's own seats".
2. **Task 13, rounding contradiction (plan lines 813, 817, 822).** The view gives whole coins, rounded. The table gives raw Q16 sums. Yet one test wants each view line to "parse back to the figure in `published`" and the table to hold "the same numbers". Compare the view with the rounded figure, and the table with the raw one. Label the column "Q16 주화", as `stats/office.rs:289` does; otherwise a reader sees figures 65,536 times too large.
3. **Dividends: one payee is missing from the final list.** `state_account` returns `InternationalReserve(continent)` at a node without a nation (`agents/money_ledger.rs:62-69`), and a state enterprise pays its levy there (`agents/production/upkeep.rs:341`). By the table's catch-all row (plan line 159) that profit is only a memo. Add an unlinked `InternationalReserve` to the final payees. I did not find whether such an enterprise can exist.
4. **Task 1, unlisted tests that pin 24:** `tests/old_save.rs:111`; `stats/aggregate/merchant_ownership.rs:198,205,241`; `stats/production_accounts_tests.rs:196`; `stats/save/journal_archive.rs:524,543,563,604,626`.
5. **Task 4, validation.** `RegionalEvidence::valid_for` (`stats/regional.rs:163`) needs checks for the new fields. `overdrawn` takes the opposite sign; copying the `held` rule would refuse good saves.
6. **Task 13, privacy.** `MacroStore`'s fields are private to `macro_accounts` (plan line 797), but its wire is planned in `stats/save/series.rs`, which cannot read them. Put the wire beside the type, or use `pub(in crate::stats)`.

## Notes

**Review 2's blockers**

| # | Result | Where in the plan | Checked in the code |
|---|---|---|---|
| 1, foreign wage | Resolved | Boundary section (line 148); Task 9 text (608), Step tests (616, 622) | `post_fill` links both legs (`economy/settlement/exchange.rs:304-319`); `link_foreign` collects them by reserve account (`stats/journal.rs:369-388`). Merchant wages, tolls and tax refunds abroad use this path. The exchange fee is a separate `FxFee` record. The fold skips the world for linked legs (`stats/aggregate.rs:444-455`), so adding the paid legs in the test is right |
| 2, dividends | Resolved, except item 3 above | Boundary table (159-160); Task 9 (615); Task 10 | Posting sites: `upkeep.rs:111,314,352`; `agents/private_banks/shares.rs:638`; `agents/ventures.rs:81-85`; `scenario/script.rs:534,542`. None goes through the exchange. Short sellers' compensation is `Transfer` (`agents/share_capital/companies.rs:180,185`), so it is not counted twice |
| 3, currencies | Resolved | Task 11 Steps 1-4 | Unit arithmetic, the worked examples and the truncation bounds are right |
| 4, goods index | Resolved | Task 6 (465) | `OwnerChange` has one constructor (`stats/journal.rs:631`), its wire (`stats/save.rs:695`) and its validation (`stats/save/validation.rs:163-175`); the plan covers all three. `merchant_group` already reads three lanes |

**Review 2's ten should-fix items: all resolved in task text.**

- World figure in whole coins: Task 9.
- Reference-year bound: Task 11 Step 1.
- Zero deflator gives `None`: Task 11 Step 3.
- Scaled tolerance: Task 14 Step 1.
- Real rates absent while `published_year` is −1: Task 12 (`agents/finance.rs:122,184`).
- `i128` instead of `mul_q16`: Task 12 Step 1.
- H1 covers all cells: Task 7.
- H6 skips a zero-value quarter: Task 7.
- Blocked capacity in its own column: Task 5; needed, since wages read `output_capacity` (`upkeep.rs:131-136`).
- Exact `made_units` check: Task 5; the equality holds (`agents/production/job/output.rs:544-549`).

**Task 8b:** the three posting sites are the only merchant tolls posted as `Tax` that a search finds (`agents/merchants/job_trip.rs:179`, `flow_requests.rs:453`, `agents/intermediation/arrears.rs:124`).

**Not checked:** no test, build or golden run was made. The red base is read from the code and the bytes of the fixture files. Whether `turns.json` still matches the base was not checked, nor the Korean copy.
**Risk:** if the lead has already re-recorded fixtures on a later base, the first half of the blocker falls away; the `--steps` half stays.
