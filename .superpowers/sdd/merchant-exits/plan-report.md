# Merchant exits: report on the implementation plan

Plan: `Docs/superpowers/plans/2026-12-23-merchant-exits.md` and `.ko.md`. Branch `claude/merchant-exits-plan`, cut from `origin/claude/merchant-exits-design`, with `origin/claude/plan4a-impl` merged at `d864b8a`. Documents only.

## Step 0

The model script passes. It departs from the design in 14 places; they are in the plan's appendix. Faults of the design text itself, and readings that need the lead, are at the top of the plan (F1 to F16). All are answered (last two sections). F15 and F16 matter most: the design does not say who bears what a leaver owes beyond what it holds, nor what becomes of the V50 set-off when the last partner has no price to pay.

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
- F15 was open at that point; see the next section.
- Task 8 has a new Step 4 for the readers that rank or forecast.
- These edits were not reviewed, as the lead asked.

## F15, decided by the user (2026-12-23)

What a leaver owes beyond what it holds is its own debt to the company.

- **Design:** section 16 (amendment) and example 17, with pointers in 5.3, 5.8, 6.1, 6.4 and 11, in both languages. Section 5.3 said that money others owe the company counts in E only when paid; this claim is now the one exception.
- **Record:** the existing `CapitalDebt` with the row as debtor and the company as creditor, no new kind. It holds any two accounts, a taken-over capital debt has a merchant debtor already, and its validator is new code of Task 2. Rank, age, collection and write-off then need no second path.
- **Plan:** Decisions, F15, Task 2 (`CompanyFigures.claims`), Task 14 (`owe_shortfall`, four tests), Task 15 (the claim passes at the closure, one test), Task 17 (property 16), appendix with the script's new line numbers.
- **Model script:** the rule `deficit`, removable, with the checks "a leaver cannot shed a deficit by leaving" and "a deficit written off is a loss of the company then, once"; example 17 in four variants.

Two points for the lead:

- **An open claim counts at face in the limit on an old capital debt (F4).** This follows from "an asset of the closing company". A successor can therefore owe the former partner for a claim that later fails. The other choice is to leave the claim out of that limit.
- **The case is rare in the random sequences:** 33 of 6000 have such an exit and 9 its write-off. The removed rule is detected at seed 159. The Rust property test runs far fewer sequences, so the tests of Task 14 carry the proof.

These edits were not reviewed. No Rust test was compiled or run. Output of `python3 Docs/superpowers/specs/2026-12-23-merchant-exits-model.py` (exit status 0):

```text
worked examples: 19 recomputed, every stated sum holds
section 9: 20 states, 13 start weeks each, all left in time
random sequences: 6000 of 40 steps, seeds 0 to 5999
  ok in  5990 sequences: K* lies between 0 and K
  ok in   433 sequences: a bankrupt pays with its last coin before a debt ends
  ok in  6000 sequences: a call changes neither P nor E - sum of S
  ok in   591 sequences: a capital debt paid leaves E as it was
  ok in   700 sequences: a closed company leaves nothing behind
  ok in  5990 sequences: a company always has a partner
  ok in  2207 sequences: a debt stays open only when no coin is left
  ok in     9 sequences: a deficit written off is a loss of the company then, once
  ok in  2693 sequences: a delivered vehicle is no loss of the row
  ok in    33 sequences: a leaver cannot shed a deficit by leaving
  ok in  4399 sequences: a leaver gets C + K* and nothing twice
  ok in  4040 sequences: a leaver takes nothing from those who stay
  ok in  5943 sequences: a member below W is topped up while there are coins and room
  ok in  2806 sequences: a payout changes the form of what a partner owns, not the sum
  ok in   203 sequences: a retained company pays first, and goods and debts pass together
  ok in  5948 sequences: a settlement gives a row its working share and nothing else
  ok in    48 sequences: a successor loses nothing to a debt older than its takeover
  ok in  4329 sequences: coins + F = A + K + D after a positive profit
  ok in  6000 sequences: coins are conserved
  ok in  6000 sequences: every debt is paid, open or written off, once
  ok in  6000 sequences: no balance and no saved figure below zero
  ok in  5838 sequences: no distributable coins above the sum of stakes after an opening
  ok in  5838 sequences: no open F beside payable coins after an opening
  ok in  5838 sequences: no open capital debt beside distributable coins after an opening
  ok in  4542 sequences: no payment out of deposits, tax due or wages
  ok in  2832 sequences: own money paid to a member stays its own
  ok in  5943 sequences: the levy takes own capital only
  ok in  5990 sequences: the parts C add up to E
  ok in  5796 sequences: who paid a call bears no larger part of a deficit
events in those sequences:
   5415 aside
    433 bankruptcy of a former member
     78 capital debt older than a takeover at closure
      2 claim of a leaver set off
    286 closure with a deficit
    439 closure without a deficit
    552 company retained
   5398 cost
   5367 debt
      9 deficit of a former partner written off
   5388 deposit
   2537 deposit refunded
    237 dismissal at the limit
     33 former partner owes its deficit
   5375 freight
   5392 loan
   4314 member leaves with a stake
   1504 member leaves without a stake
   5948 opening
   5942 outside
    904 paid hire
   5427 prices
    203 retained company closes
   5997 trade
   5409 vehicle
    507 vehicle above A
   5994 week
one rule removed at a time, the checks must fail:
  fails as it must (seed 6, own money paid to a member stays its own): N1: the loss carried when a payout lands
  fails as it must (seed 166, a leaver gets C + K* and nothing twice): N2: F ends when a member without a stake leaves
  fails as it must (seed 0, no payment out of deposits, tax due or wages): N3: deposits and tax due are not paid out
  fails as it must (seed 22, a successor loses nothing to a debt older than its takeover): T2: an old capital debt counts at most at what the property brings
  fails as it must (seed 15, no open F beside payable coins after an opening): T3: rows pay in before the company pays out
  fails as it must (seed 6, no distributable coins above the sum of stakes after an opening): the payout counts what rows lack to W after it
  fails as it must (seed 1595, a leaver cannot shed a deficit by leaving): a tagged debt that a leaver takes over raises A
  fails as it must (seed 7, a debt stays open only when no coin is left): M1: a call reaches unshared coins
  fails as it must (seed 27, who paid a call bears no larger part of a deficit): M3: a deficit is shared by S0
  fails as it must (seed 159, a leaver cannot shed a deficit by leaving): F15: what a leaver owes beyond what it holds is its own debt
```
