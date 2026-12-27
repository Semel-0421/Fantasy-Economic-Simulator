# M3: three unwritten floors, and what the small payments cost

Built on `b49114e3`, code in `e11c071f`. Three floors of one gold are written down. The rest of this report is counts and proposals; nothing else was changed.

- With the floors, bond issues are back to 7,792 payments (33,714 without them, 7,484 before the unit move) and standing bond rows to 664 (1,365; 595).
- Nearly all of the growth is wages: 6.6 of all 8.1 million transfers, 7 times as many as before the move.
- A fourth unwritten floor was found: loans drawn from time deposits (`term::draw`). It is written down since `a2ea640a` (section 6).
- Three sums differ from before the move (time deposits, `SurplusLevy`, `CarriageFreight`). **No amount was missed** (section 5).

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

A deposit or bond under a gold on the final tree was not opened that small: a loss or a repayment made it so. "Loan parts" hold both cases. The sum of time deposits is a fifth lower than before the move, with and without the floors, so the floors are not the cause. Section 5 has the cause.

### Kinds that grew more than twice: one proposal each

**Wages: one transit account a nation.** Each facility and week pays its home and then every wage place of the nation: 6,611,915 payments for 200,937 facility-weeks, 32.9 each (4.6 before).
- The facility pays its home as today, and the away part in one payment to the nation's wage account. After the last facility the account pays each place once, with the sum of the same rounded shares and rests. Everybody gets the same amount to the silver.
- At most 200,937 + 200,937 + 28,500 = **430,374 payments instead of 6.6 million**, fewer than the 918,205 before the move. 28,500 is the number of places that are paid, summed over the weeks.
- To settle first: the account must be empty before anybody else acts, so it is paid out inside the production step; unpaid wages (accruals) need the same path; and the readers of wage records (`stats/macro_accounts/lines.rs`, `stats/office.rs`) then see the transit account between them.
- A small step without any of this: join what one facility pays to the same place in a week, mostly the rest that goes to the first place in a payment of its own. It saves 210,196 payments (3 %).

**Interest: carry a small rest to the next instalment.** 7,052 of the 7,893 payments are under a gold; before the move they were rounded to nothing, which is also why the sum is 1.61 times the old one. There is nothing to join within a week: 7,893 payments are 7,847 pairs of payer and receiver.
- Interest under a gold could stay on the loan and be paid with the next instalment, the last one paying all. The total is the same unless the borrower fails in between.
- I would **not** do it: it is 0.1 % of all transfers, and it moves interest to another week.

**Carriage freight: nothing to join.** These are 100 contracts with one payment each, none under 10 gold. There are more such contracts in this world than in the old one (44); section 5 has the cause.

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

## 5. Three sums that differ from before the move

**No missed unit was found, so nothing was changed.** Two of the three come from roundings to whole gold that no longer happen; the third has no direction.

| | Seed 1: before, now | Seed 2 | Seed 3 | Answer |
|---|---|---|---|---|
| Time deposits (gold) | 661,798, 536,141 | 644,517, 519,430 | 653,985, 531,068 | One-sided. Two roundings, below. |
| `CarriageFreight` (contracts) | 44, 100 | 37, 93 | 78, 169 | One-sided. The wage rounding, for the first quarter opening. |
| `SurplusLevy` (gold) | 44,711, 63,326 | 59,734, 57,393 | 59,846, 49,425 | Not one-sided: the course of the world. |

### How it was tested

1. **Today's engine and data with 1 gold counted as 1** instead of 100 (`SILVER_PER_GOLD`, the moved defaults and data rows divided by 100; seed 1). Every weekly count and sum of payments and holdings is **identical** to the engine before the move, in all 20 weeks. So the size of the unit is the only cause; no rule was changed by accident.
2. **The same with 1 gold counted as 1,000.** Time deposits come to 536,030 gold, against 536,141 at 100. A large amount left in gold would be ten times too small there and would show.
3. An amount of 1 that was not moved would pass both. So **the old rounding to whole gold was put back one place at a time**, in a scratch copy at 100.
4. All settings that the move left alone were read once more. None is an amount of money.

| Time deposits at the end (gold) | Seed 1 | Seed 2 | Seed 3 |
|---|---|---|---|
| Before the move | 661,798 | 644,517 | 653,985 |
| Now | 536,141 | 519,430 | 531,068 |
| Now, prices move in whole gold | 598,045 | not run | not run |
| Now, away wage split in whole gold | 626,708 | 610,056 | 617,129 |
| Now, both | **689,100** | **671,479** | **684,415** |

Whole gold for the dealers' bids, the freight quotes, the rewards of requests, the levy and the dividends was tried too: each alone leaves the deposits between 534,000 and 537,000.

### Cause 1: the away wage reached few places

A facility splits the away part of its wage over all wage places of the nation, rounds each share down, and gives the rest to the nation's first place (`upkeep.rs` `settle_wages`). In whole gold most shares were nothing, so the first place got most of the money.

- In week 0 the 50 best paid of 1,500 places got 423,137 of 1,278,939 gold before the move, and get 248,113 of 1,281,807 now.
- Households save only what they hold over 26 weeks of spending. The same money in few places leaves more over that line: 734,162 gold in week 8 before, 375,854 now.
- **It also decides the freight.** Contracts signed at the first opening (week 0) are 20, 34 and 40 before (seeds 1 to 3), 52, 70 and 70 now, and 12, 34 and 36 with the old split put back. My reading: more places now have coins to buy with, so more loads are worth sending. I tested the switch, not that step.
- The opening in week 13 signs 16, 1 and 31 before and 39, 15 and 89 now. No rounding restores it: with the old split it is 65, 44 and 58, with both roundings 50, 30 and 10. I count it as the course of the world. Over both openings the difference is no longer one-sided once both roundings are back (66, 68 and 43 contracts paid).

The split now does what its rule says. The old one was the error, about 175,000 gold a week in the wrong places.

### Cause 2: cheap goods could not move their price

A price step under half a gold was no step. In week 5, 80 % of the cells of goods with a base price of 4 to 9 gold kept their price from the week before; now 47 %. For 10 to 39 gold it was 28 %, now 20 %.

- Goods of 10 to 39 gold are 4 to 6 % dearer now from week 7 on. The facilities pay 5 % more for each other's goods (32.1 to 33.6 million gold), keep more for 26 weeks of costs, and pay out less: 19.5 to 18.3 million gold. That money is missing at the companies and houses that would save it.
- With whole-gold steps the purchases are back at 32.0 million and the pay-out at 19.1 million.
- `LEAST_PRICE_PULL` holds the weekly pull at one gold, as before the move.

### `SurplusLevy`

The sum is higher on one seed and lower on two, and on seed 1 it runs from 47,607 to 76,588 with the different roundings put back. It is lower than before in most of the weeks 0 to 9 and higher from week 14 on. The bound in the order holds for the same merchants with the same purses; here other merchants have a surplus. The number of payments doubles on every seed (9,667 to 18,828; 9,805 to 19,314; 11,313 to 20,651): `pay_pooled_wages` splits it over the places as above.

### For the balancing list

The figures that were set by looking at the old world (deposits, pay-outs, freight) were set on these two roundings.

## 6. The fourth floor

`LEAST_TERM_LOAN_PART` in `money.rs`, code in `a2ea640a`.

- `eligible` now takes the amount of the loan. It and `draw` read the same list of parts (`loan_parts`), so what one promises the other takes.
- A bucket with less than a gold idle is passed over, and a last part under a gold is not taken. That rest, 99 silver at most, comes from the bank's own coins.
- **A new case, not in the order:** a bank without a gold of its own can lack that rest, and `pay_out_loan` would then stop the program. Such a bank now makes no loan of that amount (`has_the_rest`, asked in `cheapest` and by the player's `TakeLoan`). The rest may come out of the coins the bank keeps as its liquidity floor.
- The loan view can still show the player a room that such a bank refuses. It needs a bank with less than 99 silver, so I left it.

Tests, the first two seen to fail on the old behaviour: `a_loan_takes_nothing_or_a_gold_from_a_bucket_and_what_was_promised` (500 rounds of random buckets and amounts), `the_rest_under_a_gold_comes_from_the_banks_own_coins_or_there_is_no_loan`, `a_bank_without_the_rest_of_a_loan_refuses_the_player`. Three older tests lent 7, 10 and 99 silver out of a bucket and have larger amounts.

In the 20-week start the three sums do not move with it (time deposits 536,156, 519,413 and 531,013 gold).

## 7. What the facilities' wages cost

Fullscale start, seed 1, release build without the `testing` checks, two runs alone on the machine.

| | |
|---|---|
| Wage payments (`settle_wages`) | 0.22 and 0.28 s |
| All 20 weeks | 41.8 and 50.1 s |
| **Share of the time** | **0.5 to 0.6 %** |
| Their records | 6,611,915 of 8,104,112 |
| **Share of the journal** | **81.6 %**, 32 bytes a record, 212 of 259 MB |

With the old split put back (916,109 wage records, 2,382,690 in all) the 20 weeks took 42.2 s, inside the spread of the two runs. So the records cost memory, and no time that I can measure. A transit account would save up to about 200 MB over the start.

## Tests for sections 5 to 7

- `cargo fmt --check` and clippy are clean, with the same flags as above.
- 1,411 tests of the touched packages and their neighbours: all pass. The eight on the shared fullscale start and the full suite were not run.
