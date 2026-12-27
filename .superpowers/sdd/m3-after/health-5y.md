# Order B2: the five-year health run, checks on

**Engine run: `c2f06542`.** The branch holds it as merge `21beece5`; `engine/` and `data/` differ from it only in the test `long_run_report.rs` and its `mod` line. Measured and reported only; nothing was repaired.

## Result

1. **No self-check failed and nothing panicked** in 260 weeks of the large set, seed 1. The coin gap is 0 on every continent in every week. The save of each year reads back to the same world hash.
2. **Almost all mines of coin metal lose their right at the end of year 5.** All 457 free rights of the world start end together at turn 260. 27 were renewed ahead and 10 on the day; 420 lapsed in week 241. 4 of those bought a right in week 242; the other 416 stand without one at the end and dig nothing.
3. **Three of the situations the run was meant to cover never came up:** a move of a seat, a company closed without an heir, and a carriage with a late liability. The checks around them were not tested by this run.
4. **Run B: W8f changed nothing in the two small runs.** The events and the world hash are equal in all 260 weeks, on both starts, from W8e to `c2f06542`.

## Run A: large set, seed 1, 260 weeks

| | Y1 | Y2 | Y3 | Y4 | Y5 | Sum |
|---|--:|--:|--:|--:|--:|--:|
| `MerchantBankrupt` | 1,434 | 1,740 | 1,685 | 1,693 | 1,616 | 8,168 |
| - of these for its own debts | 1,428 | 1,737 | 1,685 | 1,692 | 1,614 | 8,156 |
| - of these for a loan | 6 | 3 | 0 | 1 | 2 | 12 |
| Dismissed employees, unpaid wage | 159 | 617 | 564 | 372 | 160 | 1,872 |
| Dismissed employees, loss | 138 | 14 | 17 | 11 | 25 | 205 |
| Dismissed for a stall, idleness, a loan or a bill | 0 | 0 | 0 | 0 | 0 | 0 |
| Companies closed, last member is the heir | 121 | 15 | 18 | 10 | 25 | 189 |
| Companies closed without an heir | 0 | 0 | 0 | 0 | 0 | 0 |
| Seat moves decided or completed | 0 | 0 | 0 | 0 | 0 | 0 |
| `LoanWrittenOff` | 624 | 567 | 547 | 642 | 670 | 3,050 |
| - coins | 4,827,150 | 4,321,589 | 4,299,076 | 5,680,352 | 5,725,048 | 24,853,215 |
| `SupplyContractBroken` | 14 | 66 | 126 | 71 | 29 | 306 |
| Replacement carriages bought | 4 | 0 | 3 | 1 | 3 | 11 |
| Replacements refused because the units were charged | 0 | 0 | 0 | 0 | 0 | 0 |
| Carriages that hold a late liability | 0 | 0 | 0 | 0 | 0 | 0 |
| `MiningRightGranted` | 0 | 0 | 0 | 27 | 14 | 41 |
| `MiningRightLapsed` | 0 | 0 | 0 | 0 | 420 | 420 |
| Mines without a right, year's end | 0 | 0 | 0 | 0 | 416 | |
| Merchant estates, year's end | 994 | 1,517 | 1,929 | 2,158 | 2,230 | |
| Companies, year's end | 143 | 146 | 140 | 145 | 136 | |
| Coin gap, every continent, every week | 0 | 0 | 0 | 0 | 0 | 0 |

Weeks 1 to 260 only; the 20 weeks of prehistory are left out. "Employees" are merchants in service. Coins are added over all currencies as they stand.

### Mines

| Week 260 | Mines | Fee | Median cash | Can pay the fee |
|---|--:|--:|--:|--:|
| Solith, with a right | 10 | 2,080,000 | 230,821 | 0 |
| Solith, without | 216 | 2,080,000 | 915,236 | 0 |
| Argen, with a right | 31 | 1,664,000 | 3,601,487 | 17 |
| Argen, without | 200 | 1,664,000 | 1,392,533 | 0 |

- **Why they lapse:** `renew_or_lapse` (`economy/mining_rights.rs`) renews ahead when a mine keeps its dividend buffer after the fee, and on the last day when it can pay the fee at all. In week 156, 84 weeks before the end, 14 of 457 mines held the fee.
- **The fee is counted on the full share, but the mines dig far less.** In the first 20 weeks of year 4 the solith mines dug 31,732 of a yearly share of 568,256 (6 %), the argen mines 43,085 of 594,490 (7 %). An even pace would be 38 %.
- **They hardly recover.** From week 240 to 260 the cash of the 416 rose by 1.5 % in all. The nearest one lacks 4,236 coins, so single mines may come back.
- The 10-year run of the game build should show the same lapse at week 241, and what it does to coinage afterwards. This run ends 19 weeks after it.

### Late debts by kind

New in the year, count / coins:

| Kind | Y1 | Y2 | Y3 | Y4 | Y5 | Standing at the end |
|---|--:|--:|--:|--:|--:|--:|
| AdvanceRefund | 6 / 640,236 | 46 / 6,951,115 | 83 / 18,899,231 | 52 / 14,763,736 | 18 / 3,397,321 | 103 / 27,832,674 |
| CarriageToll | 16 / 64,359 | 2 / 753 | 11 / 135,139 | 13 / 160,624 | 6 / 39,278 | 0 / 0 |
| Claim | 112 / 19,075,093 | 164 / 67,636,329 | 158 / 70,947,655 | 134 / 65,990,548 | 138 / 76,895,068 | 369 / 214,015,711 |
| EmployerRouteFee | 101 / 255,579 | 124 / 219,273 | 136 / 249,381 | 106 / 711,808 | 159 / 455,997 | 18 / 57,605 |
| EmployerUpkeep | 17,851 / 25,880,404 | 33,979 / 48,484,638 | 23,111 / 33,434,903 | 8,700 / 10,887,078 | 4,441 / 4,098,289 | 19,507 / 33,113,459 |
| OwnRouteFee | 8,030 / 21,554,037 | 6,216 / 15,062,467 | 5,370 / 13,634,613 | 5,573 / 16,206,566 | 6,230 / 19,365,286 | 422 / 1,244,675 |
| OwnUpkeep | 12,411 / 9,782,887 | 12,899 / 11,034,878 | 11,559 / 10,107,955 | 11,127 / 9,056,665 | 10,649 / 7,880,980 | 609 / 465,269 |
| Tax | 22 / 1,208,424 | 40 / 2,977,856 | 61 / 2,348,346 | 59 / 1,018,686 | 49 / 806,549 | 65 / 2,264,453 |
| Toll | 2,137 / 22,540,814 | 1,764 / 20,660,305 | 1,389 / 18,462,368 | 1,437 / 26,543,098 | 1,584 / 31,318,182 | 112 / 2,100,896 |
| Wage | 6,749 / 1,349,710 | 13,197 / 2,629,029 | 12,043 / 2,404,880 | 6,786 / 1,353,669 | 3,609 / 719,806 | 16,439 / 4,102,890 |

Standing at the year's end, count / coins:

| Kind | Y1 | Y2 | Y3 | Y4 | Y5 |
|---|--:|--:|--:|--:|--:|
| AdvanceRefund | 2 / 211,033 | 16 / 2,365,968 | 75 / 15,533,096 | 108 / 26,706,830 | 103 / 27,832,674 |
| CarriageToll | 0 / 0 | 0 / 0 | 0 / 0 | 2 / 26,660 | 0 / 0 |
| Claim | 76 / 14,182,813 | 177 / 62,948,879 | 247 / 107,345,410 | 310 / 157,074,888 | 369 / 214,015,711 |
| EmployerRouteFee | 17 / 50,523 | 5 / 2,515 | 3 / 4,475 | 22 / 80,743 | 18 / 57,605 |
| EmployerUpkeep | 4,693 / 6,570,120 | 15,406 / 23,287,433 | 23,742 / 38,257,480 | 23,296 / 38,475,625 | 19,507 / 33,113,459 |
| OwnRouteFee | 378 / 1,055,793 | 297 / 561,662 | 330 / 816,008 | 352 / 1,283,989 | 422 / 1,244,675 |
| OwnUpkeep | 537 / 367,719 | 461 / 313,765 | 498 / 360,148 | 526 / 370,881 | 609 / 465,269 |
| Tax | 12 / 752,091 | 38 / 3,262,701 | 67 / 3,690,200 | 64 / 3,028,216 | 65 / 2,264,453 |
| Toll | 113 / 1,003,528 | 82 / 1,074,609 | 105 / 2,074,757 | 107 / 1,788,998 | 112 / 2,100,896 |
| Wage | 3,864 / 781,442 | 11,967 / 2,513,351 | 19,797 / 4,328,335 | 19,599 / 4,540,140 | 16,439 / 4,102,890 |

- `Claim` is the only large kind that grows every year: 14.2 million after year 1, 214.0 million after year 5.
- `CarriageLiability` (damages or delay penalty of a carriage) has no row because none ever stood.
- A debt is new in the first week it stands under its parties, currency, week and row. One that passes to another debtor counts again. Interest is part of the sum.

### Checks

- **Build:** release with `testing` and `scenario`, debug assertions and overflow checks on, 3 workers. This covers the shadow compare, `assert_no_room`, the section compare of the opening checkpoint and the coin gap.
- **The counters change nothing.** The run used a copy of `c2f06542` with read-only counters (`tool.patch`). The untouched engine ran beside it with `testing`: the event hash of all 260 weeks and all 20 quarterly world hashes are equal.
- **The run is in two parts.** The container restarted at week 188. The run went on from its save of week 156. Weeks 157 to 162 were run twice by the tool and are equal; the untouched engine had reached week 188 before the restart, and those weeks are equal to the second part too. So loading the save changed nothing.
- **Wall time:** about 2 h 45 min for both parts, inside the 8 hours.
- **The weeks get slower in this build:** a plain week took 5.8 s in year 1 and 28.8 s in year 5, a quarter week 142 s and 461 s. In week 254 `agents.facility_remote_sale` alone took 142 s, against 21.6 s in week 20. The checks are on and another run shared the machine, so this is not the speed of the game. I did not look for the cause.

## Run B: small set, seed 1, 260 weeks

| | Flat, W8e | Flat, now | Living, W8e | Living, now |
|---|--:|--:|--:|--:|
| `MerchantBankrupt` | 213 | 213 | 154 | 154 |
| `LoanWrittenOff` | 74 | 74 | 64 | 64 |
| `SupplyContractBroken` | 2 | 2 | 20 | 20 |
| First week that differs from W8e | | none | | none |
| Coin gap | 0 | 0 | 0 | 0 |
| Replacements bought | | 0 | | 1 |
| Replacements refused, units already charged | | 0 | | 0 |

- Run on `00bb8d72` (W8e), `70ca7d1d` (before W8f), `dbe1f9d0` (W8f) and `c2f06542`; the four outputs are byte-equal per start.
- **The guard of W8f was never reached.** No carriage was charged damages or a penalty in either run, nor in run A. Its effect in a long run is still unmeasured; only a made-up case can show it.
- Flat start: 2 of 6 mines stand without a right at the end. Run on by 14 weeks, both lapse in week 261 with 1.52 and 1.57 million coins and stay without. The fee there was not read; it is likely the 1,664,000 of the large set. Living start: all 9 mines hold a right.

## Files

In `raw/health-5y/`:

| File | Holds |
|---|---|
| `large.csv`, `small-flat.csv`, `small-living.csv` | Every week: events by kind, late debts (count, coins, new count, new coins), counters, written-off loans (bearer, nation, coins), coin gap, hashes, milliseconds. A counter has a row only when it changed |
| `large-mines-week-156.csv`, `large-mines-week-260.csv` | Every mine: right, fee, cash, buffer, share, dug |
| `tool.patch`, `mines-tool.patch` | The counters and the reader of the mines, against `c2f06542` |

Counters named `bankruptcy/`, `dismissal/` and `written_off/` run from the world start, prehistory included. In the second part of run A, "new" debts and `note/` counters are joined to the first part at week 162.
