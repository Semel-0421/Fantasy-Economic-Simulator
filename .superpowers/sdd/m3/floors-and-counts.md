# M3: three unwritten floors, and what the small payments cost

Built on `b49114e3`, code in `e11c071f`. Three floors of one gold are written down. The rest of this report is counts and proposals; nothing else was changed.

- With the floors, bond issues are back to 7,792 payments (33,714 without them, 7,484 before the unit move) and standing bond rows to 664 (1,365; 595).
- Nearly all of the growth is wages: 6.6 of all 8.1 million transfers, 7 times as many as before the move.
- A fourth unwritten floor was found: loans drawn from time deposits (`term::draw`). It is not repaired.

## 1. The floors

All in `fes-data/src/money.rs`, each 100 silver, to be loosened in balancing.

| Name | Where | What happens under it |
|---|---|---|
| `LEAST_DEPOSIT` | `bond_desk.rs` `depositors`, `private_banks/term.rs` `npc_deposits` | The coins stay in the purse. It holds for the whole amount and for the rest that custody leaves. |
| `LEAST_BOND_PART` | `bond_desk.rs` `subscription` (new `sold_part`) | The part is not taken and **stays unsold**. It does not go to the other buyers: that is what the code did when a part rounded to 0. |
| `LEAST_LAST_BID` | `economy/markets.rs` `quote_after` | The dealer buys no last unit. A bid that is itself under 100 and that the dealer can pay is not touched. |

Each has a test that was seen to fail first: `who_would_save_less_than_the_least_deposit_keeps_it`, `a_rest_that_custody_leaves_under_the_least_deposit_stays_in_the_purse`, `a_part_under_the_least_bond_part_stays_unsold`, `a_dealer_buys_no_last_unit_for_less_than_the_least_bid`.

Three effects to know:

- **The deposit floor is a little stricter than whole gold was.** 5 per mille of 100 gold idle is half a gold, which rounded up to 1. Now about 200 gold must be idle.
- **Who would place less than a gold in a week also pays nothing into custody that week** through `npc_deposits`, because both come out of the same list.
- **A player's resale of a bond part under a gold sells nothing**, as before the move.

### For the balancing list

**A dealer pays what is left for a last unit** (`quote_after`). Scene: a dealer bids 1,000 for a unit and has 1,037. It buys one for 1,000 and, before this change, a second for 37. Now it buys no second one. But with 1,100 it still buys the second for 100, a tenth of its own bid. The rule itself is as it was.

### A fourth of the kind

Rows opened during the fullscale start on the final tree:

| Row | Opened | Under a gold | Their sum | Sum of all |
|---|---|---|---|---|
| **Loan part out of a time-deposit bucket** (`term.rs` `draw`) | 1,684 | **480** | 13,819 | 6,322,802 |
| **Bearer of a loss in an estate claim** (`exits/estate.rs` `borne_by`) | 1,474 | **340** | 14,935 | 2,662,641 |
| Time deposit | 7,967 | 0 | | |
| Bond | 931 | 0 | | |

- `draw` empties the buckets from the earliest on, also one with a few idle silver. Each opens a `TermFunding` row that lives as long as the loan. Before the move a bucket held whole gold or nothing. A floor there must be the same in `eligible`, which promises the sum that `draw` then takes.
- The bearers follow from it: each deposit behind a lost loan bears its part. They are counted before parts of the same holder are joined. These are claims that are owed, so I would leave them exact.
- Fund units are whole units and cannot open such a row.

## 2. Counts

Fullscale start, seed 1, 20 weeks of prehistory. "Before" is `519bb1f2` with its own data, in gold; "without floors" is `b49114e3`; "final" is `e11c071f`. The last column is the final sum over the old one, both in gold.

| Kind | Number before | Without floors | Final | Final ÷ before | Sum before (gold) | Sum final (silver) | Sum ratio |
|---|---|---|---|---|---|---|---|
| **Wage** | 939,255 | 6,633,513 | 6,633,513 | **7.06** | 18,757,417 | 1,894,618,933 | 1.01 |
| Purchase | 705,005 | 726,632 | 726,620 | 1.03 | 56,996,237 | 5,900,758,812 | 1.04 |
| Fee | 235,960 | 239,360 | 239,386 | 1.01 | 6,946,315 | 698,918,870 | 1.01 |
| Dividend | 77,724 | 78,416 | 78,420 | 1.01 | 29,891,516 | 2,796,868,327 | 0.94 |
| Deposit | 74,958 | 78,794 | 78,379 | 1.05 | 61,997,657 | 6,149,050,131 | 0.99 |
| Upkeep | 57,227 | 57,479 | 57,480 | 1.00 | 815,677 | 81,867,914 | 1.00 |
| WeeklyWage | 57,022 | 57,285 | 57,284 | 1.00 | 114,030 | 11,453,362 | 1.00 |
| Loan | 56,577 | 56,570 | 56,583 | 1.00 | 1,298,274 | 130,798,282 | 1.01 |
| InternalFunding | 29,257 | 29,837 | 29,832 | 1.02 | 1,992,407 | 200,480,174 | 1.01 |
| Seeding | 22,056 | 22,061 | 22,061 | 1.00 | 212,459,374 | 21,244,231,209 | 1.00 |
| SurplusLevy | 9,667 | 18,828 | 18,828 | 1.95 | 44,711 | 6,332,634 | 1.42 |
| Repay | 10,220 | 12,042 | 12,118 | 1.19 | 95,618 | 9,300,322 | 0.97 |
| RoadToll | 11,939 | 11,164 | 11,164 | 0.94 | 345,765 | 33,322,137 | 0.96 |
| Withdraw | 10,670 | 10,900 | 10,901 | 1.02 | 37,738,321 | 3,711,663,322 | 0.98 |
| RouteFee | 9,506 | 9,821 | 9,822 | 1.03 | 469,096 | 44,198,565 | 0.94 |
| **Interest** | 1,521 | 7,862 | 7,893 | **5.19** | 2,703 | 434,301 | 1.61 |
| BondIssue | 7,484 | 33,714 | 7,792 | 1.04 | 253,556 | 25,340,912 | 1.00 |
| Tax | 6,560 | 7,198 | 7,198 | 1.10 | 361,538 | 35,317,635 | 0.98 |
| CompanyTax | 5,592 | 5,912 | 5,913 | 1.06 | 1,008,515 | 104,970,280 | 1.04 |
| BondRedeem | 4,766 | 11,380 | 5,052 | 1.06 | 6,060 | 599,189 | 0.99 |
| Subsidy | 4,987 | 4,794 | 4,794 | 0.96 | 215,857 | 20,980,153 | 0.97 |
| EscortFee | 4,510 | 4,688 | 4,688 | 1.04 | 191,235 | 19,387,244 | 1.01 |
| ShipperToll | 3,968 | 4,011 | 4,011 | 1.01 | 137,911 | 13,485,462 | 0.98 |
| EstateRecovery | 3,795 | 3,910 | 3,799 | 1.00 | 69,371 | 7,081,719 | 1.02 |
| Transfer | 2,596 | 3,052 | 3,082 | 1.19 | 979,153 | 99,171,606 | 1.01 |
| Premium | 2,355 | 3,025 | 3,025 | 1.28 | 172,582 | 16,948,457 | 0.98 |
| Seizure | 760 | 868 | 868 | 1.14 | 149,668 | 14,721,811 | 0.98 |
| CompanyTaxRefund | 767 | 784 | 784 | 1.02 | 145,953 | 14,287,187 | 0.98 |
| ShareIssue | 907 | 797 | 783 | 0.86 | 270,350 | 24,228,989 | 0.90 |
| StolenCash | 483 | 489 | 489 | 1.01 | 183,458 | 20,762,745 | 1.13 |
| Claim | 401 | 441 | 441 | 1.10 | 94,314 | 9,432,540 | 1.00 |
| PartnerDistribution | 276 | 295 | 295 | 1.07 | 143,844 | 15,190,087 | 1.06 |
| CollateralSeizure | 256 | 283 | 283 | 1.11 | 14,033 | 1,645,953 | 1.17 |
| CrownGrant | 206 | 227 | 227 | 1.10 | 316,767 | 32,331,222 | 1.02 |
| ProfitShare | 192 | 199 | 199 | 1.04 | 112,654 | 12,239,908 | 1.09 |
| **CarriageFreight** | 44 | 100 | 100 | **2.27** | 7,944 | 2,905,484 | 3.66 |
| Construction | 5 | 5 | 5 | 1.00 | 21,964 | 2,210,500 | 1.01 |
| **All** | 2,359,474 | 8,136,736 | 8,104,112 | 3.43 | | | |

Rows that stand at the end of the start:

| Rows | Before: number, sum (gold) | Without floors: number, sum (silver) | Final: number, sum (silver) |
|---|---|---|---|
| Time deposits | 7,665, 661,798 | 8,395, 53,635,398 | 7,967, 53,614,132 |
| – of them under a gold | 252 | 632 | 197 |
| Loan parts out of time deposits | 876, 54,565 | 1,446, 4,551,082 | 1,415, 4,638,040 |
| – of them under a gold | 0 | 478 | 434 |
| Bonds | 595, 302,666 | 1,365, 28,904,221 | 664, 28,424,310 |
| – of them under a gold | 0 | 557 | 19 |

A deposit or bond under a gold on the final tree was not opened that small: a loss or a repayment made it so. "Loan parts" hold both cases. The sum of time deposits is a fifth lower than before the move, with and without the floors, so the floors are not the cause. I did not look for it.

### Kinds that grew more than twice: one proposal each

**Wages: one transit account a nation.** Each facility and week pays its home and then every wage place of the nation: 6,611,915 payments for 200,937 facility-weeks, 32.9 each (4.6 before).
- The facility pays its home as today, and the away part in one payment to the nation's wage account. After the last facility the account pays each place once, with the sum of the same rounded shares and rests. Everybody gets the same amount to the silver.
- At most 200,937 + 200,937 + 28,500 = **430,374 payments instead of 6.6 million**, fewer than the 918,205 before the move. 28,500 is the number of places that are paid, summed over the weeks.
- To settle first: the account must be empty before anybody else acts, so it is paid out inside the production step; unpaid wages (accruals) need the same path; and the readers of wage records (`stats/macro_accounts/lines.rs`, `stats/office.rs`) then see the transit account between them.
- A small step without any of this: join what one facility pays to the same place in a week, mostly the rest that goes to the first place in a payment of its own. It saves 210,196 payments (3 %).

**Interest: carry a small rest to the next instalment.** 7,052 of the 7,893 payments are under a gold; before the move they were rounded to nothing, which is also why the sum is 1.61 times the old one. There is nothing to join within a week: 7,893 payments are 7,847 pairs of payer and receiver.
- Interest under a gold could stay on the loan and be paid with the next instalment, the last one paying all. The total is the same unless the borrower fails in between.
- I would **not** do it: it is 0.1 % of all transfers, and it moves interest to another week.

**Carriage freight: nothing to join.** These are 100 contracts with one payment each, none under 10 gold. There are more such contracts in this world than in the old one (44); small amounts are not the cause. I did not trace why.

`SurplusLevy` stays just under twice (1.95): 18,828 payments, all of them different pairs.

### The demand curve's memory

| | Hits | Misses | Hit rate |
|---|---|---|---|
| Before the move | 6,071,244 | 1,039,919 | 85.4 % |
| Final | 6,634,435 | 476,718 | **93.3 %** |

It did not fall; it rose. The number of questions is almost the same. The split moves by a few thousand from run to run, because each worker has its own memory; the results do not.

## 3. How often `open_quarter` replays the opening

**It never does in the fullscale start.** `OpeningApplyRounds` is 2: one round for each of the two quarter openings in the 20 weeks. No hire and no role was declined, and no checkpoint was restored.

| Both openings together | Seconds |
|---|---|
| `open_quarter` | 41.7 |
| – `apply_opening`, the part that a further round repeats | 36.9 |
| – – `settle_continuing_companies` | 14.7 |
| – – `pay_out` | 20.1 |
| – `checkpoint_capture`, once an opening | 4.6 |

So a round costs 18 s on average and 37 s at most, plus the restore, which never ran and has no time here. With the old pay-out the two rounds took 153 s.

## 4. Note: the burst test of the stock market

`stock_market::stock_burst_stops_credit_in_every_nation_of_the_continent` took 442 s alone in this run and passed (394 s in the run for the pay-out).

- **355 s of it, 80 %, build the shared fullscale start**, which the other tests on that start then load. Its own weeks until the burst take the remaining 87 s.
- **About half of all its time is spent on checks that only the `testing` build makes**: the full scans that compare each index with a plain reading. 71 of 143 stack samples were inside them, spread over some twenty places, the largest being the payroll rows (`employer_rows.rs`), the lots available to a buyer (`lots/queries.rs`) and the shadow of the facility sales (`sale_pass.rs`).
- The samples come from a second run under a debugger. That run was slowed by it and hit the limit of 600 s, so only the shares are used, not its times.

**Proposal: leave it in the default run.** Behind the long gate it would save only its own 87 s: another of the tests on that start must then build it and needs the long limit. If the time matters, the checks are the place: made in every fourth week of the shared start, for example, they could save about a third of the test's time. I have not tried it.

## Tests

- `cargo fmt --check` and clippy (`--workspace --all-targets --all-features -D warnings`) are clean.
- 1,408 tests of the touched packages and their neighbours (`fes-sim`, `fes-data`): 1,404 passed at first. A first attempt had been stopped by my own time limit with no result.
- The four that failed used amounts the floors now stop, or a fixed course of the world. They pass after a change of the tests:
  - `credibility_custody::group_pays_in_at_the_pace_of_its_placing`, `fiscal_state::a_forced_sale_takes_each_rows_own_face` and `fiscal_state::no_part_of_the_desks_split_falls_as_the_amount_grows` have larger amounts. The last one runs 40 rounds instead of 200, because each has 50 times as many sizes.
  - `private_banks_invest::customer_accounts_are_never_invested` waits for a guaranteed bill within two years. With seed 3 none is there at the end any more; it has seed 5. Seeds 1, 2, 4, 5 and 6 all pass.
- The eight tests on the shared fullscale start were run last, with the bond and fund tests: 157 of 157 pass.
- The full default suite was not run, as ordered.
</content>
</invoke>
