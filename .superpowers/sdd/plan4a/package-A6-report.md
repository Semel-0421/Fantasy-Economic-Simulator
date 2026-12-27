# Package A6 report: private banks view, bridge and measurement

Brief: GitHub issue 10. Branch `claude/plan4a-a6`, from `origin/claude/plan4a-impl` at `f814cf83`.
Built in one cloud session on 2026-12-20. No pull request and no merge were made.

## Commits

| Commit | What |
|---|---|
| `2524d82` | 4a Task 11 and the `privateBanks` bridge (engine part) |
| `6a76880` | Task 12 Steps 1, 1a and 2: the long file, the unpriced inventory tests, three events, the report's columns |
| `da76c21` | Task 12 Step 2: `measurement.md` and `measurement.ko.md`; doc comments of the view |
| `0cf208e` | Task 12 Step 5: DEC-145 and the documents |
| this commit | this report |

## What was built

**Task 11 (tests first; red: 20 compile errors against the missing view and fields).**
- `views::private_banks` fills every field of the A2 skeleton. Tests: `tests/private_banks_views.rs` (10) and `old_save::a_version_2_private_banks_section_loads`.
- `agents.private_banks` version 3: each bank's latest change of share count, its last dividend, and the player's part of it. A version 2 section loads with these empty.
- `agents.finance` version 3: the published figures per lender and per nation (loans by lender, time deposits, fund value, bank capital). A version 2 section loads with them at 0.
- Five evidence tables: time deposits, fund units, custody deposits, loans by lender, guarantees.

**The bridge (engine part).** `web/src/sim/types.ts` has the `privateBanks` schema and four new `statement` fields; `tests/web_fixtures.rs` writes `web/tests/fixtures/privateBanks.json`. No screen was built.

**Task 12 Step 1.** `tests/private_banks_long.rs`: the shipped free world on seeds 1, 2 and 3 for thirty years, with `assert_full_reserve`, `assert_conserved` and `assert_shares_identity` after every turn. The three tests are ignored and listed in `[profile.long]`; a one-quarter form runs with every test run.

**Task 12 Step 1a.** `tests/unpriced_inventory_finance.rs`, seed 1, four tests on a lot with a tax cost and no book cost: pledged at min(intake price, market price); pledged then released with its costs unchanged; seized and sold with the sale booked and no book cost for the seller; the view and the statement equal with a priced and an unpriced lot. All four passed as written, so no engine code changed for this step and there was no red run.

**Task 12 Step 2.** Three events, tests first (`tests/private_banks_events.rs`, 7 tests; red: unresolved types), none from new saved state:
- `BankRecapitalised`, published by `Desk::recapitalise`.
- `LoanWrittenOff`, read from the week's journal in a new step of `finish_turn` (`finish:write_offs`): one event a bearer and bank a week.
- `FundRedemptionShort`: one for the player's redemption, one a fund and week for the households'.
- `examples/finance_report.rs` prints 25 columns and a table of share-count changes a seed.
- `.superpowers/sdd/plan4a/measurement.md` and `measurement.ko.md`.

**Task 12 Step 3 (user gate).** The measurement proposes no change of a [Draft] value. Its last section names four points for the lead to take to the user; they were posted on the issue. Nothing was applied.

**Task 12 Step 5.** `Docs/GDD/03_Decisions.md`: DEC-145 written; DEC-129, DEC-131 and DEC-133 amended. `Docs/GDD/systems/SYS_BANKING.md`: the rules of the private banks, and the replaced rules marked. `Docs/GDD/02_Data_Formats.md`: the new keys, the removed keys, saved sections, events, commands and views. `Docs/GDD/CHANGELOG.md`: one entry.

**Not in this package** (by the brief): Step 4's `fes-golden record`, Step 6, the full regression suite, the bench, the screens.

## Checks, on the last code commit

| Check | Result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| Package gate filter plus `bond_evidence`, `office`, `consignment_bills` | `519 tests run: 511 passed, 8 failed`; the six unit tests of `bond_evidence` and `office`, run apart: `6 tests run: 6 passed` (together the 525 of the earlier runs) |
| The 8 failures | all `replay::`; the same 8 fail on the base commit (`490 tests run: 482 passed, 8 failed`). Their fixtures are Git LFS pointers in this session |
| Long gate, run 1 (tree before the three events) | `3 tests run: 3 passed`: seed 2 1357 s, seed 1 1445 s, seed 3 1516 s |
| Long gate, run 2 (`6a76880`) | `3 tests run: 3 passed (3 slow)`: seed 2 1255 s, seed 1 1331 s, seed 3 1406 s |
| `finance_report`, seeds 1, 2, 3, 30 years, release | finished, 27 min 52 s; the baseline rerun on `origin/claude/plan4-base` gave the rows of the lead's `baseline.md` |
| Web `npm run lint`, `npm run typecheck` | clean |
| Web `npm test` | `338 passed, 3 failed` and 2 files that do not load, run while the long gate was running. Two of the three and both files are the image tests below. The third, `tests/labels.test.ts` (a 4 ms timing test), failed under that load and passed when run again idle: `4 passed` |

Web tests **not run** in this session, because the image files they read are Git LFS pointers here (`Invalid PNG signature`): `tests/hex_patterns.test.ts`, `tests/hex_raster.test.ts` (the files do not load), one test of `tests/check-assets.test.mjs` and one of `tests/draw-frame.test.mjs`. `tests/types.test.ts`, which checks the bridge, passes (4 of 4).

No long run failed an invariant. No saved section other than `agents.private_banks` and `agents.finance` changed. No rule and no approved number changed. No wasm leftover was met.

## Re-recorded fixtures

| File | Reason |
|---|---|
| `engine/fixtures/runs/{Default_Seed1_ThirtyYears,Default_Seed2,Default_Seed3,NoBills}/start.save` and `turn0.json` | `agents.private_banks` and `agents.finance` went to version 3; no other section's hash moved. Recorded with a temporary test, which was removed |
| `web/tests/fixtures/statement.json` | four new fields |
| `web/tests/fixtures/privateBanks.json` | new |
| `web/tests/fixtures/events.json` | samples of the three new events |

## Own choices and differences from the plan

Task 11 (the lead's answer on the issue accepts 1, 2, 3, 5 and 6, and 4 for now):
1. `agents.finance` also goes to version 3, because a year's published figures must stay what they were at publication.
2. `BankHere.pay_bank` is `Option<i32>`, as the plan writes it; the A2 skeleton had `i32`.
3. Published time deposits, fund value and bank capital are per nation (its two banks together); loans are per lender. Stated in the view's doc comments.
4. **The flow columns of the five new evidence tables are 0 by construction.** The tables give opening and closing balances only, because these balances have no recorded flows. A 0 there does not mean that nothing moved.
5. `loan_room` counts the time deposits that outlast the loan asked for, so it may be above `lendable`; it is never above the credit limit. Stated in the view's doc comments.
6. `share_event` shows a change of the last 52 weeks; `last_dividend` is the saved amount a share times the shares now outstanding.
7. The quarterly record is taken during the finance phase, before the turn's last steps. In the test nation 0's recorded bank capital was 438,658 and the view after the same turn 434,885: 3,773 coins (0.9%) apart. Time deposits and fund value were equal. Nothing was changed for it; the test checks the sign only.

Task 12:
8. `LoanWrittenOff` is read from the journal at the end of the turn, not published where a loss is booked, because those places have no event bus. It therefore also counts a bank's written-off bill and margin debt a call could not take back.
9. The households' `FundRedemptionShort` is summed to one event a fund and week.
10. `consignment_bills::scene_with` now calls a new `scene_seeded(extra, price, seed)`, and `Scene.buyer` is `pub(crate)`, so Step 1a reuses the scene; that file's own tests are unchanged.
11. The unpriced tests compare `continent_money` before and after instead of calling `assert_conserved`, because the scene sets balances by hand.
12. `finish:write_offs` is a new timed step before `finish:bond_evidence`.
13. Documents: the amended decisions keep their text and gain an "Amended 2026-12-20 (DEC-145)" line. DEC-145 is placed between DEC-151 and DEC-144. It says of rule N8 what the code does: the postal bank's new shares go half to the treasury and half to the funds (P3b).

## Measurement in short

Full text: `measurement.md`.
- No bank was recapitalised and no bank's share count changed on any seed in 30 years; rule B2 has run only in unit tests.
- Private banks' loans stay under 8,000 coins a continent beside 0.16M to 0.5M of time deposits.
- Every write-off was margin debt borne by a bank's capital: 9,273 to 103,419 a continent over 30 years (73,642 in one year on seed 3, continent 0). None for the national banks, none for depositors.
- On five of six continents the funds could not pay the households' redemptions in full, in 7 to 12 of the 30 years; on four of them they paid 5% to 22% of the units asked. Venture shares are 0.3% to 2.4% of fund value at the end and do not move for 20 years or more on five continents (item 9 of the lead's A5 review).
- Margin debt at the end is 70,000 to 380,000 a continent against 0.5M to 2.2M in the baseline.

## Open for the lead

- The four points of the user gate (unpaid redemptions, the small private loan book, capital that never nears the floor, the one large margin loss).
- Choice 7 above, if the record and the view should agree to the coin.
- `Docs/GDD/02_Data_Formats.md` lists `agents.bill_room` version 3 and `agents.merchants` version 9 as changed since the base; they changed in A3 and A4, and the document gives the version only.
