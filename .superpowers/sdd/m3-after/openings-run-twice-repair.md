# Repairs A and B of the openings that run twice

Model: Opus. Order of 12-28 (user's date). Built on `9dc9d989`: repair B in `57806d97`, repair A in `2e6b6b1c`. Measured on `data/fullscale`, seed 1, release profile, one worker, from the kept saves of the thirty-year run.

## In short

- **No opening of the replayed years runs twice any more.** The ten openings in them that ran two or three times (turns 221, 637, 689, 741, 767, 793, 1352, 1391, 1417, 1469) run once.
- **The world is the same.** Every replayed year end has the hash of the thirty-year run, with repair B alone and with both.
- **The highest memory peak of an opening falls**, in years 10 to 15, from 2,116 to 1,767 MiB with B alone, and to 1,477 MiB with both.
- A restore is still possible, for example when an employer first pays for a row that leaves a company. Repair B keeps that restore cheaper.

## Repair B: a restore puts back only the journal

`StatsRollback` (`stats/save/rollback.rs`) used to hold the journal as written bytes. A restore wrote out the whole live section, set those bytes into it and read all of it back. It now holds the journal itself and `restore` sets that copy into the world. The rest of the statistics is not touched.

| File | Change |
|---|---|
| `stats/journal.rs` | `Journal` and the four of its parts that lacked it can be cloned |
| `stats/save.rs` | `write_section` takes the journal it writes. The slicing of a written section (`JournalParts`) is gone. The form without archived periods exists only in the testing build |
| `stats/save/rollback.rs` | The new capture and restore. `restore` can no longer fail |
| `hiring/checkpoint.rs` | Follows the new signature. The size of the copy is counted only while a probe is on |
| three test files | An `unwrap` after `restore` is dropped |

Every check of the testing build stays and runs at each restore: "a rollback region changed statistics outside the journal", the comparison with the restore from the whole saved section, and the comparison in the checkpoint. After them the testing build puts the journal back once more, so both builds go on from the same state.

### State that a save leaves out

The reread also reset what the section does not hold. The copy is now the journal itself, so each of these has the value that it had at the capture. Nothing depends on a reset any more.

| Field of the journal | After the reread | After the new restore | Who reads it |
|---|---|---|---|
| `player_consignments` | empty | as at the capture | `pipeline.rs:291` empties it at the end of the turn |
| `titles` | empty | as at the capture | the weekly tax books (`tax_books/taxpayers.rs:64`), this turn's entries only |
| `relocation_cash_posted` | worked out again from the records | as at the capture | `journal/relocation.rs:52`, `save/validation.rs:72` |
| `week` | its default; found again when used | as at the capture, with the records it points into | the readers of one week's records |
| `external_inventory_costs` without a book cost, and the tax part of an inventory basis | absent, or its default | as at the capture | the inventory books |

For the first two, the reread could lose an entry noted earlier in the same turn, before the opening or before an inner closing. The new restore keeps it. In the replay this never showed in a year-end hash.

Outside the journal I found no such state: each hand-written reader of the section builds its value from all fields, and what it leaves out first it reads from the end of the section. A restore in the game build now leaves that evidence alone, and the testing build checks that no region changes it.

### Who uses it

`OpeningCheckpoint` (`hiring/checkpoint.rs`) is the only user. It is used at three places, all inside `open_quarter`:

| Place | Restores when | Why the change holds |
|---|---|---|
| the loop of `open_quarter` (`lifecycle.rs:260`) | a hire or role is declined, or an error returns | The passes post only to the journal. The next pass starts from the journal of the capture |
| an exit (`lifecycle.rs:946`), reached from ordinary and mandatory releases | the exit is not paid, or the last row must close the company instead | The region moves coins, goods and rows and posts them to the journal. The capture may lie inside the pass; the copy then holds the entries of that pass so far |
| a closing (`succession.rs:647`), reached from an exit and from the retry of an estate | the closing is blocked | The same |

No archived period changes in any of them: a quarter is archived at its close, not in the opening. The tests of all three places run the comparison with the full restore.

## Repair A: the check counts the tax

`prepare_hires` (`hiring/lifecycle.rs:566`) starts the running total of an employer at `succession::pending_tax_cost` instead of 0.

- **The figure** is `pending_assessment`: tax of the closed quarter less the advances paid, by nation and currency. Only positive dues count, so a refund is not counted as coins.
- **Own currency:** the due as it is. **Another currency:** the coins that buy it (`source_to_cover`), held to the source limit of the exchange budget, plus the fee. `Conversion::cost` (`hiring.rs`) works it out with the two helpers that `pay_from_unit_with` now uses too, so check and payment share one formula. Dues to two nations in one currency share the limit.
- **Which employers:** those of the pending quarter, whatever their kind. `settle_continuing_companies` takes its taxpayers from the same record, so an employer that is not assessed there keeps 0.
- **Unchanged:** the order of the opening, the loop and the restore. No option, no saved field, no change of the save format.
- **Known limit**, one comment line at the total: coins that reach an employer between the check and the payment do not count.

With an exchange rate above 1, the formula of the order can keep back one coin more than the payment takes, because the payment also stops at the coins that buy no more than the due. I left it as ordered: it only makes the check stricter, by about one coin for each due.

## Tests

In `hiring/rollback_tests.rs` unless named.

| Order | Test | Before the change |
|---|---|---|
| 1 | `a_hire_the_tax_leaves_no_coins_for_is_refused_in_the_first_pass`: one pass, saved world equal to an opening without that hire, in both detail modes of the simulation | failed: 2 passes |
| 2 | `a_foreign_tax_and_its_fee_are_kept_back_from_the_hire`: taken with principal, fee and price; refused with one coin less; refused without the fee; taken when the reserve is empty and the tax takes nothing | failed: 2 passes |
| 3 | `an_employer_with_the_coins_for_its_tax_and_a_hire_still_hires` | passed, as it should |
| 4 | `a_declined_hire_replays_the_opening_from_the_rollback_point`, `a_repeated_opening_settles_once` | rebuilt, see below |
| 5 | `a_restored_journal_plays_on_as_after_a_full_restore` (`stats/save/rollback.rs`): equal at once and 13 weeks on, with an archived period present | passed: it guards the change |
| more | `a_tax_refund_is_not_counted_as_the_employers_coins`; `dues_in_one_foreign_currency_cost_no_more_than_its_reserve_pays` (`hiring.rs`); `a_restore_brings_back_what_a_save_leaves_out_of_the_journal` (`stats/save/rollback.rs`) | the first is a guard; the second tests the new helper; the third failed: the titles were lost |

The tests that need exact coins let the hired row leave its annual tax window without a profit. Otherwise its annual tax, paid between the check and the payment, lowers its price. That was so before, and it can only make the check stricter than the payment.

**A real second pass exists.** The employer has coins for two hires, and a trading company's leaving row is offered to it. Both hires pass the check. The employer then pays the company for that row, and the second hire is refused at its payment. So the loop is not dead code. No test hook was added.

## Checks

| Check | Result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| `cargo nextest run --workspace --all-features` | 3,564 of 3,564 passed, 96 skipped (three threads, a replay beside it) |
| the three tests outside the default profile | 3 of 3 passed |

After the full run I made one test stricter (the refund test now also sees the refund arrive) and reworded one comment, both in `rollback_tests.rs`. Its 16 tests, format and clippy ran again on the final code; the full run did not.

`write_web_fixtures` rewrites files under `web/`. I put them back as they were and did not compare them.

## Replays

Compared with the year-end hashes of the thirty-year run. All kept saves were there.

| Replay | Openings | Run more than once | Year-end hashes |
|---|---:|---|---|
| B alone, years 10 to 15 (turns 540 to 800) | 20 | 637, 689, 741, 767, 793 (twice each) | 5 of 5 equal |
| Both, years 3 to 4 (176 to 228) | 4 | none | 1 of 1 equal |
| Both, years 10 to 15 (540 to 800) | 20 | none | 5 of 5 equal |
| Both, years 25 to 28 (1320 to 1476) | 12 | none | 3 of 3 equal |

**First turn that differs: none seen.** Repair A refuses in the first pass the hires that the second pass went without. Hashes are taken at the year ends only, not at each turn.

Peak memory of the process during the opening, in MiB. "Before" is from the diagnosis; a dash means not measured.

| Turn | Before: passes | Before | B alone: passes | B alone | Both: passes | Both |
|---:|---:|---:|---:|---:|---:|---:|
| 221 | 2 | 1,657 | – | – | 1 | 1,304 |
| 637 | 2 | 1,997 | 2 | 1,603 | 1 | 1,408 |
| 689 | 2 | 2,036 | 2 | 1,698 | 1 | 1,425 |
| 741 | 2 | 2,075 | 2 | 1,721 | 1 | 1,476 |
| 767 | 2 | 2,092 | 2 | 1,767 | 1 | 1,477 |
| 793 | 2 | 2,116 | 2 | 1,744 | 1 | 1,469 |
| 1352 | 2 | 1,940 | – | – | 1 | 1,356 |
| 1391 | 2 | 1,968 | – | – | 1 | 1,359 |
| 1417 | 2 | 1,985 | – | – | 1 | 1,370 |
| 1469 | 3 | 2,021 | – | – | 1 | 1,366 |

The other openings, all with one pass:

| Replay | Turn: peak in MiB |
|---|---|
| B alone | 546: 1,356 · 559: 1,371 · 572: 1,397 · 585: 1,401 · 598: 1,403 · 611: 1,389 · 624: 1,412 · 650: 1,496 · 663: 1,511 · 676: 1,502 · 702: 1,508 · 715: 1,532 · 728: 1,524 · 754: 1,544 · 780: 1,537 |
| Both, years 3 to 4 | 182: 1,225 · 195: 1,269 · 208: 1,289 |
| Both, years 10 to 15 | 546: 1,354 · 559: 1,378 · 572: 1,393 · 585: 1,397 · 598: 1,385 · 611: 1,417 · 624: 1,396 · 650: 1,434 · 663: 1,443 · 676: 1,433 · 702: 1,463 · 715: 1,465 · 728: 1,475 · 754: 1,475 · 780: 1,469 |
| Both, years 25 to 28 | 1326: 1,316 · 1339: 1,357 · 1365: 1,363 · 1378: 1,357 · 1404: 1,350 · 1430: 1,365 · 1443: 1,366 · 1456: 1,357 |

- In an opening with one pass the peak is at the end of that pass, with the kept copies still held. With B alone and two passes it is in the restore, where the sections of the other parts of the world are read back. The statistics no longer make it.
- After an opening that ran twice, later openings with B alone stand up to about 70 MiB higher than with both. I take this for memory that the process does not give back after the restore; I did not trace it.

## Deviations from the order

- **More than `rollback.rs` and `save.rs` changed for B**: `journal.rs` (clone) and `checkpoint.rs` (signature, probe count). The restore needs the first and calls through the second.
- **Three tests beyond the five ordered**, listed above.
- **The checks of the testing build put the journal back once more** after they reread the section. Without that, the testing build would go on from another state than the game build.

## Not checked

- The years outside the replayed ones, so the other 12 openings of the 22 that ran more than once. The trial of the diagnosis covered all 30 years with a form of repair A that is not this code.
- A foreign tax due of an employer with a hire: it never came up in the thirty years, so only the tests cover it.
- Other seeds, other data sets and more than one worker, except where the test suite uses them.
- Playing time per opening as a measure: tests ran beside the replays.
