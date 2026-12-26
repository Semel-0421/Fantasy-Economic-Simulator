# Order W8: statutory interest on late debts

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

## Open questions for the lead

1. **Wages:** leave them without interest in practice, or work out the interest on the sum a debtor owes of one kind to one creditor and add it to the oldest debt? The second needs no saved field either. I would do it: otherwise the share for wages has no effect at today's wage.
2. Shall the two debts under "Not covered" bear interest? Both would need a saved week.

## Checks

- fmt, and clippy with `-D warnings`: clean.
- 1,149 tests of `fes-data`, `agents::` and the neighbouring names, and 215 integration tests (exits, coins, saves, settlement, banks, finance, tax books, consignment): all passed.
- Again on `claude/eager-planck-4wbhpn`, with U and T underneath: 1,170 tests of `fes-data`, `agents::` and the neighbouring integration tests passed; fmt and clippy clean. The five-year runs were not repeated there.
- Not run: the full default suite, golden records, benches.
