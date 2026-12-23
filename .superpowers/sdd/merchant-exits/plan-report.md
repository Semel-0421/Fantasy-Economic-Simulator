# Merchant exits: report on the implementation plan

Plan: `Docs/superpowers/plans/2026-12-23-merchant-exits.md` and `.ko.md`. Branch `claude/merchant-exits-plan`, cut from `origin/claude/merchant-exits-design`, with `origin/claude/plan4a-impl` merged at `d864b8a`. Documents only.

## Step 0

The model script passes. It departs from the design in 14 places; they are in the plan's appendix. Faults of the design text itself, and readings that need the lead, are at the top of the plan (F1 to F16). The lead has answered all but F15 (last section). F15 and F16 matter most: the design does not say who bears what a leaver owes beyond what it holds, nor what becomes of the V50 set-off when the last partner has no price to pay.

## Review

Two fresh Opus reviewers without history read the first full draft (`bb7fe17`): one against the design, one against the code.

### Against the design: 5 must fix, 10 should fix, 6 minor

| Finding | Done |
|---|---|
| Restart wait counted from the latest bankruptcy, not the earlier one | Fixed in Task 6; the test now expects week 62, and a third at week 100 restarts at once |
| Real accounts existed three tasks before the draw could book them | The call is now Task 9, before stakes at entry (Task 10); later tasks renumbered |
| Price of a leaver divided by 0 | New fault F15; the reading and a test are in Task 14 |
| Stall mark fell one week late | Marks read `plan_top_ups`; the order of section 8 stays |
| Splitting a lot rounded up and lost the excess | Rounds down; the rest goes to set-off and takeover (F8) |
| Retained company paid tax before clients, and could stay open because a group is poor | Weekly ranked payment; no price is asked at the closure (F5, F16) |
| Payments of tagged debts not connected | Rows in the table of Task 8; damages and penalties included |
| Search for the payout B not exact | The payout repeats until the search finds nothing, as in the script |
| Dormancy ended on any transfer; waits counted as idle; tasks used later items; debts left after an old-style bankruptcy; limit of an old capital debt ambiguous | Fixed in Tasks 6, 13, 2 to 4, 3, 15 |
| Tests of section 11 missing | Added: own capital in lots, a capital debt written off, an estate through a load, Part C for a player-owned row, a generation change |
| Minor points | Fixed |

### Against the code: 7 must fix, 7 should fix, 4 minor

| Finding | Done |
|---|---|
| Payment passes take the debts out of the table, so D reads 0 | Every figure and the call take the detached debts (`taken`); test in Task 9 |
| Shipper tolls in `carriage_progress` never collected | `own_debts` reads both stores; test in Task 3 |
| A declined release kept the settlement | Checkpoint also with a named receiver; test in Task 14 |
| Client goods in an estate fail the load checks | Holder of record decided, both validators named; test in Task 6 |
| A lien can cover parts of several lots | `Vec<Lien>` with units |
| Tests missing from the table for Tasks 3 and 5 | Added; `insolvency_tests.rs:192` corrected |
| `boundary_line` instead of `MoneyClass` and `Lane`; receipts inside jobs; inputs of `move_coins`; save ladder; moving part of a lot; split of `custody::close`; line numbers; name clash with `close_week` | Fixed |

### Not followed as proposed

- The script-only departures F3, F6, F7, F13 and F14 stay in the fault list, because the task asks for every difference there. The plan now says that the text is clear and is followed.
- The readers of company or row coins that rank or forecast (`relocation/forecast.rs`, `contract_system/signing.rs`, `opportunities.rs`) are marked "unchanged", not adapted. Only `relocation.rs:225-233` was read again for this. A forecast may therefore count coins of a member without a stake that the company can no longer call; Step 4 of Task 8 has the builder check each reader.

## Known limits

- The repeated payout pays all that the search finds, but it was not proved to reach the largest B of 5.7 in every case. The script has the same property.
- The plan is about 1.4 times the length of the design.

## Not checked

- No engine code was built and no engine test was run. Interfaces were checked by reading signatures only.
- The fixes after the review were not reviewed again, nor were the numbers of the tests added by them recomputed by a second reader.
- The broken-test table was searched fully by the reviewer for Tasks 3, 5 and 15 only. Which tests of `consignment_bills.rs` break in Task 7 is left to the builder.
- Line numbers after the two builds in flight join: Task 0.
- `rework-3.md` was re-read only in part and the three design reviews were read mainly for the tests they name.
- The Korean copy was compared with the English one by machine (code blocks, code names, tables, steps), not by a second reader.

## CI

The `engine` check of the draft pull request is red. Four tests of `fes-data/tests/config.rs` compare the config with recorded C# fixtures that no longer match. The same four fail on `claude/merchant-facility-demand` and `claude/stats-history-build`. This branch changes documents only.

## The lead's answers (2026-12-23), applied after the review

- Confirmed: F1, F2, F4, F5, F8, F9, F10, F11, F16. For F3, F6, F7, F13 and F14 the text is followed.
- **F12: no migration.** `complete_migration`, its two tests and `unmigrated` are gone from Task 2. A contracts section below 14 is refused with the version error; one new test in `tests/old_save.rs` asserts it. Consequences found in the code: `read` loses its branches for older layouts, `legacy_fixture` goes, and five existing tests that read versions 3, 4, 6, 10 and 12 are new rows of the broken-test table. `pending_legacy_close` stays, although no old section can set it any more; removing it is not part of this package.
- **F15 is open** and waits for the user. The reading stays in the text; the test in Task 14 is marked "waits for F15".
- Task 8 has a new Step 4 for the readers that rank or forecast.
- These edits were not reviewed, as the lead asked.
