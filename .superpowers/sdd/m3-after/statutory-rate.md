# Orders W8 and W8b: statutory interest on late debts

**W8b (small debts, open carriages, commissions) is at the end.** Where it differs from the W8 part, W8b holds: wages now bear interest, and the two debts under "Not covered" are covered.

Built and measured on `348e7280` (rust-port after "Join W2"), without U and T. The two commits were then put on `claude/eager-planck-4wbhpn` after `c11154c2`; they applied without a conflict and need nothing from U or T. Design: `2026-12-26-overdue-interest-design.md`, sections 1 to 5. Model: Opus, no subagents.

## Read this first

- **Wages bear no interest in practice.** A wage debt is one debt per row and week, at most 200 coins. One week of 10 % on less than 520 coins rounds down to 0, and nothing carries the rest. In both five-year runs the interest on wages is 0. The same rounding leaves out 3 to 18 % of the late upkeep. This follows the order (each debt, the bonds' formula, no new saved field), so I did not change it. See question 1.
- **Share 0 is today's game.** With all shares at 0, all 260 week hashes are equal to a build of `348e7280`, on the flat and on the living start.

## What changed

1. **Base rate:** `base_rate` (`finance_system.rs`) gives `loan_interest_per_year`. `loan_rate` uses it too.
2. **Shares:** `config/statutory.rs`, twelve keys `statutory.<kind>_permille`, 1000 each; below 0 is refused. A key at its default stays out of the data hash. Documented in `02_Data_Formats.md`.
3. **Growth:** `grow_late_debts` (`intermediation/interest.rs`) runs once a week as the first step of the week's opening, before any collector. It covers the debt table, the tolls kept with a carriage, the custody claims (damages, penalties, storage costs) and the partners' capital debts. A debt of an earlier week grows by `BondRate::weekly` at its statutory rate, on all that is open.
4. **Nothing new is saved.** No version changed.

Payment, write-off and order of payment are untouched: they read the grown amount.

## Where I had to choose

| Place | Choice |
|---|---|
| When in the week | At the opening, not at the end of the week: the quarter's opening, the wages and the rows' own debts all collect before the end |
| First week | A debt that arose in week t grows for the first time at the opening of t+1, so a debt paid in its own week bears nothing |
| Own and employer's upkeep, own and employer's route fees | One share each for both |
| Former owner's claim after a spin-off | No key; free as agreed (design, section 3) |
| Capital debt that another debtor took over | Counts from the week it was taken over, as its age does. What had run up before goes along |
| Late company tax that is shared with the headquarters' noble | The interest joins the period that is paid last and is shared at that period's split. Without this the save check refuses the ledger |
| Agency penalty and storage costs | Their agreements record at most the agreed sum; interest paid stays out of `penalty_balance` and `reimbursement_paid`. Without this a save could be refused |
| Damages | What is paid counts as damages first, so a client is made good once the damages themselves are paid |
| Debts that name a member | The interest counts as that row's cost, as the debt does |
| Tax books | No new entry when interest runs up. Paid interest goes the way of its debt: on wages, damages and claims it counts when paid; on tolls, upkeep, fees and taxes it lowers no taxable profit, because those were deducted when they arose |
| Claim without an exchange rate | Still waits (W5), and grows while it waits |

## Not covered

These are owed but are not in the debt table, and nothing saved says since when:

- damages and delay penalties of a carriage that is still open (worked out anew at each attempt to settle);
- the unpaid commission of an agency (`commission_balance`).

## Tests

- Twelve new tests. Nine failed first because the interest was missing: a toll at the week's opening (10,019, coins unchanged), each kind at its own share, interest on interest, payment, write-off, capital debts, custody claims, the shared company tax, the agency's records.
- Two passed before and after, as they should: a debt of this week, and share 0 with the free claim. The test of the config keys was written together with the keys.
- No existing test was changed.

## Five years, small set, seed 1

The coin gap is 0 on every continent in every week of all runs. "Before" is the same build with all shares at 0. The living start includes its weeks before week 1. "Debt weeks" counts each late debt once a week.

| Kind | Flat: debt weeks before / after | Flat: interest added | Living: debt weeks before / after | Living: interest added |
|---|---|---|---|---|
| Insurance claims | 518 / 956 | 631,065 | 860 / 765 | 394,577 |
| Supply advances | 441 / 488 | 235,888 | 803 / 851 | 351,890 |
| Upkeep, employer | 44,668 / 39,570 | 95,941 | 37,142 / 32,195 | 76,175 |
| Upkeep, own | 4,014 / 4,262 | 8,020 | 3,152 / 3,635 | 6,077 |
| Company tax | 353 / 344 | 48,804 | 259 / 195 | 43,574 |
| Tolls | 511 / 437 | 19,843 | 830 / 998 | 74,672 |
| Route fees, own | 677 / 797 | 3,434 | 1,509 / 1,611 | 16,085 |
| Route fees, employer | 494 / 412 | 502 | 1 / 1 | 3 |
| Wages | 13,039 / 11,059 | 0 | 44,853 / 41,847 | 0 |
| Partners' capital | 13 / 0 | 0 | 0 / 0 | 0 |
| **All** | | **1,043,497** | | **963,053** |

Damages to shippers and consignors, tax refunds and severance tax were never late in these runs: only the tests cover them.

| Events | Flat before / after | Living before / after |
|---|---|---|
| Merchants bankrupt | 219 / 224 | 134 / 165 |
| Loans written off | 79 / 80 | 59 / 70 |
| NPC loans defaulted | 91 / 84 | 75 / 70 |
| Supply contracts broken | 4 / 11 | 18 / 19 |
| Company bonds defaulted | 26 / 29 | 21 / 23 |

The games differ from the first weeks on (flat from week 4), so with one seed these numbers do not show what the interest itself caused. How much of the interest was paid and how much written off was not measured.

## Open questions for the lead (both answered by W8b)

1. **Wages:** leave them without interest in practice, or work out the interest on the sum a debtor owes of one kind to one creditor and add it to the oldest debt? The second needs no saved field either. I would do it: otherwise the share for wages has no effect at today's wage.
2. Shall the two debts under "Not covered" bear interest? Both would need a saved week.

## Checks

- fmt, and clippy with `-D warnings`: clean.
- 1,149 tests of `fes-data`, `agents::` and the neighbouring names, and 215 integration tests (exits, coins, saves, settlement, banks, finance, tax books, consignment): all passed.
- Again on `claude/eager-planck-4wbhpn`, with U and T underneath: 1,170 tests of `fes-data`, `agents::` and the neighbouring integration tests passed; fmt and clippy clean. The five-year runs were not repeated there.
- Not run: the full default suite, golden records, benches.

---

# Order W8b

Commits after `f79fd3ad` on `claude/eager-planck-4wbhpn`: `f507364a` (point 1) and `12d458f1` (point 2). Each was cherry-picked alone on top of `e06a2d57`, on `348e7280` and on `origin/rust-port` (`a7185c1d`): no conflict. All three together also go onto `origin/rust-port`.

## Read this first

- **Nothing in the game ever collects an unpaid commission.** `commission_balance` is written at the sale and read by nobody but the save check; when the agency is cleared at a quarter's end, it is gone. The interest now runs on it as ordered, but it is never paid. A rule that collects the commission is a new rule, so I did not write one (question 1).
- **One line is left for the join.** A company's debts count the open delay penalty of its carriages; the interest on that penalty is not in it yet. On rust-port that line was rewritten by the speed repairs, so a change here would have broken the cherry-pick. In `partnership/assets.rs`, `all_claims`, replace `let due = terms.penalty - ...penalties_paid;` with:

  ```rust
  let progress = table.carriage_progress.get(id)?;
  let interest = progress.late_liability.map_or(0, |late| late.penalty_interest);
  let due = terms.penalty - progress.penalties_paid + interest;
  ```

  The open damages themselves are not counted there either, before and after this order.
- **Share 0 is still today's game:** all 260 week hashes and all event counts are equal to `c11154c2` (this branch before W8), flat and living. For this comparison the new part of the save section was left out of the hash.

## Point 1: which kinds are summed

The rule: a kind is summed when nothing else depends on which of its debts carries the interest. One sum per debtor, creditor and kind, and also per currency and per member the debt names, because a debt of a member is that member's cost. One rounding; the oldest debt takes the interest (of equal age: the first in the table).

| Kind | Summed? | Why |
|---|---|---|
| Wages, upkeep (own, employer's), route fees (own, employer's), supply advances, insurance claims, severance tax, tax refunds, tolls in the debt table, damages a merchant took over as its own debts | yes | |
| Tolls kept with a carriage | per dispatch | Their payment is booked on the dispatch |
| Company tax | no | The ledger shares it out by period |
| Custody claims (damages, penalties, storage costs) | no | Their contracts record what was paid |
| Capital debts | no | Each has its own week of takeover |
| Open carriages, commissions | no | One record per contract |

Own and employer's upkeep are two kinds of debt with one share, so they are summed apart. A wage paid is also linked to the dispatches of the week it was earned; the interest follows the oldest wage there (statistics only).

What still rounds to 0: a sum below about 515 coins at 10 %. In the runs that is 1.6 % (flat) and 0.9 % (living) of the late wages by value.

## Point 2: the two debts

**Open carriage.** New: `CarriageProgress::late_liability` (first week unpaid, interest on the damages, interest on the penalty). It is set when a settlement could not be paid in full and removed when all is paid. The interest runs at the share of damages, on what is open plus earlier interest. The delay penalty itself is worked out as before. Payment covers the damages first, then their interest, so interest never counts as damages made good. When the carrier fails, the claim takes the open rest and the interest, and the record is removed.

**Commission.** New: `AgencyTerms::commission_since`. The interest is added to `commission_balance`. Its key is `statutory.commission_permille`, default 1000: none of the twelve kinds is the same thing.

**Save.** `agents.contracts` goes from version 15 to 16. The new fields stand at the end of the section, so everything before them is unchanged. Version 15 loads; 14 and older are refused as before. In an older save an unpaid commission is late from the week of loading. An unpaid carriage gets its week from its first settlement after loading, which runs in that same week.

## What I decided myself

- The claim made from a late carriage keeps the week of closing as its date, not the first unpaid week. An older date would change the order of payment also at share 0.
- Damages whose value at the deadline is not known yet bear nothing: there is no sum.
- Amounts that cannot be paid because an exchange rate is missing do grow, as in W8.
- `missing_units` moved from `custody/freight.rs` to `CarriageTerms`, so that the interest and the claim count the same units.

## Tests

- Point 1: four new tests. Three failed first (thirty debts of 150 owe 8 more after a week; payment; write-off). The one on debts that must not be summed passed before and after.
- Point 2: seven new tests, all failed first: the open carriage with a save and load in the middle, part payment, the claim, an older save; the commission, its own share, its save and an older save.
- Changed tests: the version number in `contracts_tests.rs` and `old_save.rs`.

## Five years, small set, seed 1

"Before" is `c11154c2`, "W8" is `e06a2d57`, both with U and T underneath; so the flat numbers differ from the table above. Each run took under a minute. The coin gap is 0 in all runs.

| Interest added | Flat: W8 / W8b | Living: W8 / W8b |
|---|---|---|
| Wages | 0 / 5,987 | 0 / 18,255 |
| Upkeep, employer | 114,061 / 151,481 | 76,175 / 119,004 |
| Upkeep, own | 8,224 / 8,782 | 6,077 / 5,625 |
| Route fees (own and employer) | 3,741 / 4,855 | 16,088 / 10,620 |
| Tolls | 20,360 / 17,518 | 74,672 / 31,912 |
| Company tax | 47,493 / 44,739 | 43,574 / 8,658 |
| Supply advances | 234,696 / 96,476 | 351,890 / 405,349 |
| Insurance claims | 81,413 / 72,453 | 394,577 / 395,026 |
| Partners' capital | 0 / 0 | 0 / 237 |
| **All** | **509,988 / 402,291** | **963,053 / 994,686** |

Open carriages and commissions were never late in these runs: only the tests cover them.

| Events | Flat: before / W8 / W8b | Living: before / W8 / W8b |
|---|---|---|
| Merchants bankrupt | 212 / 207 / 218 | 134 / 165 / 137 |
| Loans written off | 80 / 73 / 79 | 59 / 70 / 62 |
| NPC loans defaulted | 91 / 90 / 92 | 75 / 70 / 58 |
| Supply contracts broken | 4 / 5 / 2 | 18 / 19 / 18 |
| Company bonds defaulted | 27 / 27 / 27 | 21 / 23 / 24 |

The games part in the first weeks, so with one seed these differences do not show an effect of the interest.

## Open question for the lead

1. Shall an unpaid commission be collected at all, for example at the next sale or as a debt of the consignor when the agency closes?

## Checks

- fmt, and clippy with `-D warnings`: clean.
- 1,195 tests of `fes-data`, `agents::` and the neighbouring integration tests passed. After that, two small changes (a simpler sum in point 1, the date of the claim); 468 tests of the modules touched passed again.
- On `origin/rust-port` with W8 and point 2: 76 tests of the two orders passed.
- Not run: the full default suite, golden records, benches.

---

# Order W8c: stopped at the merge

`origin/rust-port` (`a7185c1d`) does not merge cleanly into this branch (`a7729059`). The order says to stop when more than the texts of Chapter 2 conflicts, so the merge was aborted. Points 1 and 2 are not started: both come after the merge.

**What conflicts:** one place in one file, `engine/fes-sim/src/agents/asset_prices.rs`, in `ShareBuyers`. The Chapter 2 texts merge without a conflict.

| Side | Code |
|---|---|
| This branch (`2a6d4a05`, order U) | `transfer(world, Account::Group(self.group), payee, buyback, kind);` |
| rust-port (`03c9c216`, order U, then the repair `a0360b69`) | the same line inside `if buyback > 0 { ... }`, with the comment "A facility without a group has no account to pay from." |

**Why:** order U is on both branches, and only rust-port has the repair on top of it. These lines are the only difference between the two versions of the file.

**Proposal:** take rust-port's side. The file is then the same as on rust-port, and nothing of this branch is lost.

**Needed from the lead:** a yes to that, then the order goes on as written.
