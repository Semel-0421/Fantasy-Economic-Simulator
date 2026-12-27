# B1: the ten-year baseline (Stage 1 of the time-growth repair)

Measured on 2026-12-27 at commit `633a6e8d`: the engine of `c2f06542` (join `6cc87019`) plus timers and counters under the feature `probe`. Nothing was repaired.

**In short**

- The run finished: 520 playable weeks in 1,360 s (mean 2.62 s), worst week 25.65 s. No panic, no refused save, no week near ten minutes.
- The cost steps up in year 3 (87 s to 136 s) and then stays between 141 and 161 s a year. It did not keep climbing in this run, though the lots were still rising at its end.
- Groups and facilities are flat and merchants fall, but shelf lots rise 2.6 times from the end of year 2 to the end of year 10. The parts that grow most all read the lots.
- Every deposit makes a new shelf lot and lots of one owner in one shop are never joined. That is the largest thing in this report (section 4).

## How it was measured

- Large set (`data/fullscale`), seed 1, turns 20 to 539 after the prehistory, game build: release profile, no `testing`, `probe` on, `FES_WORKERS=1`. A cloud container with 4 cores and 15 GB.
- The save, the hash, the census and the load check ran between weeks, outside the timed span.
- **Result check:** the world hash after the first year is `17482285775750716529` both with and without `probe`.
- **Noise:** the first year took 96 s without `probe` and 85 s with it, so two runs differ by about 11 % and the cost of `probe` is below that. The archive compression, which is nearly the same work every quarter, took 17.6 to 20.8 s a year. Read differences under about 10 % as noise.
- One worker still leaves the archive compression on its own thread (195 s in all). It is not in the week times except where a week waits for it.
- Quarter open is `turn % 13 == 0`, quarter close `turn % 13 == 12`. Each year has 44 ordinary weeks, 4 closes and 4 opens. Years end in mid-quarter.
- Not run: any test, seed 2, the small set, more than one worker. `cargo fmt` and `clippy` over the workspace with all features are clean.

## 1. The level

Seconds per week. The whole run is 1,360 s; building the world with its prehistory took 98.5 s more.

| Year | Total s | All mean / worst | Ordinary mean / median / worst | Quarter close mean / worst | Quarter open mean / worst |
|---|---|---|---|---|---|
| 1 | 85 | 1.64 / 9.29 (turn 39) | 0.96 / 0.90 / 1.41 | 2.61 / 3.46 | 8.18 / 9.29 |
| 2 | 87 | 1.68 / 11.10 (turn 104) | 0.91 / 0.94 / 1.13 | 2.55 / 2.90 | 9.31 / 11.10 |
| 3 | 136 | 2.61 / 25.65 (turn 156) | 1.25 / 1.17 / 2.25 | 3.59 / 4.36 | 16.65 / 25.65 |
| 4 | 161 | 3.11 / 19.81 (turn 221) | 1.74 / 1.40 / 4.25 | 3.45 / 4.59 | 17.75 / 19.81 |
| 5 | 149 | 2.87 / 20.27 (turn 260) | 1.53 / 1.55 / 2.57 | 3.50 / 4.44 | 16.96 / 20.27 |
| 6 | 161 | 3.09 / 22.17 (turn 299) | 1.58 / 1.60 / 2.83 | 3.86 / 4.61 | 18.97 / 22.17 |
| 7 | 141 | 2.72 / 20.26 (turn 338) | 1.33 / 1.27 / 1.98 | 3.22 / 3.57 | 17.50 / 20.26 |
| 8 | 141 | 2.70 / 19.87 (turn 429) | 1.33 / 1.26 / 2.18 | 3.19 / 3.49 | 17.31 / 19.87 |
| 9 | 153 | 2.94 / 20.26 (turn 468) | 1.52 / 1.37 / 3.26 | 3.22 / 3.32 | 18.26 / 20.26 |
| 10 | 145 | 2.79 / 19.80 (turn 494) | 1.38 / 1.33 / 2.00 | 3.29 / 3.61 | 17.76 / 19.80 |

The 40 opening weeks are 47 % of the run (635 s). The hiring survey and the remote sale run only in them.

The parts the order names, seconds a year:

| Part | Year 2 | Year 10 | Run |
|---|---|---|---|
| Turn opening, whole | 25.0 | 52.2 | 443.1 |
| of it: hiring survey (`queue_facility_hires`) | 15.5 | 37.3 | 304.1 |
| of it: checkpoint capture | 0.7 | 0.7 | 7.2 |
| Event dispatch, all phases together | 0.0 | 0.0 | under 0.1 |
| Turn end, whole | 12.6 | 13.2 | 142.3 |

## 2. The two lists

Growth is the sum over years 3 to 10 of the seconds above the part's own year 2. Level is the year-2 seconds times ten. The two do not add up to the run exactly, because year 1 is not year 2. Parts under 1 % of the run (13.6 s) are left out. The parts do not overlap, and with the small ones they add up to the whole week.

The whole run: growth 488 s, level 874 s. The named parts hold 467 s of the growth.

Counts used below, as the factor from year 2 to year 10: groups 1.0, facilities 1.06, merchants 0.33 (year ends); shelf lots visited in a year 3.07; open NPC loans 1.88; auctions 2.7.

### Growth, by seconds

| Part | Growth s | Year 2 → 10, s | Factor | Count it should follow | Does it? |
|---|---|---|---|---|---|
| Hiring survey `queue_facility_hires` | 151.4 | 15.5 → 37.3 | 2.4 | facilities, merchants | No. It follows the lots (3.2) and destinations (4.5) it examines |
| `economy.pricing` | 64.0 | 9.9 → 18.5 | 1.9 | shop shelves in use (0.95) | No. Lots read on shelves 3.0 |
| `agents.facility_remote_sale` | 59.5 | 9.4 → 14.5 | 1.5 | facilities | No. Lots surveyed 3.2 |
| `agents.merchants` | 44.6 | 13.6 → 19.1 | 1.4 | merchants | No, they fall to a third |
| `begin:open_quarter` without the capture | 34.6 | 7.5 → 11.0 | 1.5 | merchants, groups | No |
| `agents.production` | 34.1 | 5.0 → 9.9 | 2.0 | facilities | No |
| `economy.mining_rights` | 26.8 | 0.0 → 0.0 | – | mines with a right that ends | A spike, not growth; see section 5 |
| `finish:stats` | 15.9 | 8.0 → 9.7 | 1.2 | journal records of a quarter (0.97) | Nearly; partly noise |
| `agents.credit` | 14.7 | 3.3 → 4.8 | 1.5 | groups, open loans | Within the growth of the loans |
| `agents.defense` | 9.4 | 0.7 → 2.6 | 3.7 | not known | It swings from year to year (0.8 to 3.1) |
| `agents.private_banks` | 7.6 | 1.9 → 3.1 | 1.6 | open loans | Yes |
| `agents.banks` | 6.3 | 0.9 → 1.8 | 2.0 | open auctions and loans | It follows auctions that never close (section 4) |
| `agents.labor` | 2.3 | 2.5 → 2.1 | 0.8 | facilities | Yes |
| `finish:company_tax` | −4.1 | 3.4 → 2.3 | 0.7 | open tax entries (0.47) | Yes |

Inside the hiring survey nearly all the growth is `lot_loop/plan_direct`. In year 10 the counter names 5.08 billion direct trips, and 99 % of them have no capacity (5.03 billion); year 2 names 1.12 billion. **Correction (order S2-A):** the trips without capacity were counted, not made: the code already skipped such rows and only added them to the counter. About 0.05 billion were worked out in year 10. See `stage2-a.md`, part 3.

### Level, by seconds

| Part | Level s | Run s | Share of the run |
|---|---|---|---|
| Hiring survey `queue_facility_hires` | 155.3 | 304.1 | 22.4 % |
| `agents.merchants` | 136.5 | 183.2 | 13.5 % |
| `economy.pricing` | 98.6 | 163.6 | 12.0 % |
| `agents.facility_remote_sale` | 94.0 | 153.1 | 11.3 % |
| `finish:stats` | 80.5 | 96.8 | 7.1 % |
| `begin:open_quarter` without the capture | 74.7 | 108.0 | 7.9 % |
| `agents.production` | 49.5 | 82.7 | 6.1 % |
| `finish:company_tax` | 33.7 | 30.6 | 2.3 % |
| `agents.credit` | 33.3 | 47.0 | 3.5 % |
| `agents.labor` | 25.0 | 28.8 | 2.1 % |
| `agents.private_banks` | 18.9 | 25.7 | 1.9 % |
| `agents.banks` | 8.8 | 14.9 | 1.1 % |
| `agents.defense` | 6.9 | 16.3 | 1.2 % |
| `economy.mining_rights` | 0.0 | 26.9 | 2.0 % |

`agents.contracts`, a suspect of K3, is no longer one: 3.3 s in the whole run.

## 3. The gates of Stage 3, for information

| Gate | Year 2 | Year 10 | Factor | Limit | Value |
|---|---|---|---|---|---|
| G1 median ordinary week | 0.94 s | 1.33 s | 1.41 | 1.5 | inside |
| G2 median opening week | 9.51 s | 18.65 s | 1.96 | 1.5 | **over** |
| G3 95th percentile of all weeks | 8.76 s | 17.95 s | 2.05 | 2 | **just over** |
| G3 worst week | 11.10 s | 19.80 s | 1.78 | 2 | inside |
| G5 peak memory | 1,402 MiB | 2,004 MiB | 1.43 | 1.5 | inside, close |
| G6 save without the journal archive | 343.8 MB | 460.6 MB | 1.34 | 1.5 | inside |

The 95th percentile is the third longest of the 52 weeks, so it is always an opening week. Only the shelf lots grew enough to excuse G2, and most of their growth is splitting, not goods (section 4).

## 4. Counts that rise while groups, facilities and merchants do not

Living counts at year ends:

| Count | Year 1 | Year 2 | Year 5 | Year 10 |
|---|---|---|---|---|
| Groups | 5,621 | 5,624 | 5,614 | 5,611 |
| Facilities | 12,269 | 12,363 | 12,648 | 13,085 |
| Merchants | 3,192 | 2,390 | 1,127 | 790 |
| Shelf lots | 445,567 | 683,189 | 1,257,599 | 1,776,061 |
| Cargo lots | 4,540 | 4,101 | 4,319 | 5,170 |
| Open carriage contracts | 50 | 80 | 116 | 195 |
| Open supply terms | 115 | 155 | 26 | 21 |
| Unpaid debts | 9,692 | 28,449 | 37,644 | 25,683 |
| NPC loans | 1,287 | 1,986 | 2,807 | 3,731 |
| Bonds not finished | 4,770 | 4,577 | 4,926 | 4,278 |
| Group accounts with coins | 597 | 679 | 484 | 495 |
| Route-table rows / trails | 10,362 / 644 | same | same | same |

**Shelf lots (`MarketStore`, the lot book).** The last saves of years 1 and 10 were read once more after the run:

| | Year 1 | Year 10 |
|---|---|---|
| Lots | 445,567 | 1,776,061 |
| Units in them | 8.42 million | 13.90 million |
| Units per lot | 18.9 | 7.8 |
| Pairs of shop shelf and owner | 36,952 | 38,700 |
| Lots owned by facilities | 407,530 | 1,728,119 |
| Lots that would be left if equal owner, shelf, intake price and currency were one | 219,683 | 212,569 |
| Most lots of one pair | 200 | 555 |

- `LotBook::insert` (`economy/markets/lots.rs:905`) pushes a new entry for every deposit and nothing joins it to an older one. So a facility that delivers each week to a shelf that does not sell out adds a lot a week.
- The lots are open entries that hold units, not finished ones. The goods grew 1.65 times and the lots 4 times.
- Lots carry their own cost and tax basis and are sold in order of arrival. Whether they may be joined is a decision about results, not made here. The last row but one only counts equal price and currency; it does not compare the basis.
- Unsold stock of facilities rises from 7.9 to 13.4 million units. That is a question about the economy, not about speed.

**Finished or dead entries that stay:**

| List | Year 2 | Year 10 | What stays |
|---|---|---|---|
| `banks.auctions` (`agents.auctions`) | 1,192 | 3,223 | Auctions past their closing turn. Over 99 % of the rows visited in year 10 are due, and 96 % of those fail each week because a title is pending; 5 closed in the year |
| `contracts.exit_rows` | 2,070 | 3,670 | One row for each merchant that left |
| `contracts.merchant_estates` | 2,067 (550 finished) | 3,668 (1,463 finished) | Estates, finished ones too |
| `contracts.estate_claims` | 5,280 | 14,938 | Claims inside those estates |
| Group rows | 7,827 (2,203 closed) | 9,548 (3,937 closed) | Closed groups; `banks.group_custody` has a row for each |
| `contracts.annual_openings` | 926 | 2,395 | One entry for each merchant that went to yearly tax |
| `contracts.membership_changes` | 764 | 1,182 | A history |
| `contracts.stake_forms`, `membership_rows`, `regime_boundaries` | 282, 553, 1,214 | 402, 758, 1,347 | Small |

Apart from the auctions, no weekly time was tied to these lists. `banks.npc_loans` also rises every year, but its loans are open.

**Lists that do clear:** `detailed_carriage`, `carriage_progress` and the escrows hold at most 2 finished entries after any of the 40 quarter closes; `aggregate_carriage` and `claims` were empty at all of them and `tolls` never held more than 3, all open. `intermediation.debts` holds only unpaid debts. The repair of K2 holds.

**In the save:** of the 118 MB growth from year 2 to year 10, `stats.history/price_evidence` is 69.9 MB (81.1 to 151.0), `economy.markets` 55.8 MB (48.1 to 104.0) and `stats.history/history` 17.4 MB (14.2 to 31.7), while `agents.contracts` falls 39.6 MB (78.8 to 39.2). The first and third grow by a fixed amount a year and are held to ten yearly entries (`YEAR_HISTORY`), so they should stop after year 10; that was not run. The journal archive is flat at 20.4 to 21.6 MB.

**Length against capacity at the end of year 10:**

| Container | Length | Capacity | Bytes held | Bytes used |
|---|---|---|---|---|
| Shelf lots | 1,776,061 | 2,737,604 | 307 MB | 199 MB |
| `journal.records` (mid-quarter) | 2,785,404 | 8,388,608 | 268 MB | 89 MB |
| `company_tax.accruals` | 716,511 | 2,097,152 | 168 MB | 57 MB |
| `journal.accruals` | 343,509 | 1,048,576 | 34 MB | 11 MB |
| `journal.goods` | 112,275 | 262,144 | 10 MB | 4 MB |
| `contracts.debts` buffer | 25,683 | 65,536 | 3 MB | 1 MB |

The journal lists are emptied at each quarter close and keep their buffers.

## 5. What stopped or distorted the run

- Nothing stopped it. The last line is `done after 1498 s`. All 11 saves were loaded again and gave the same turn and hash.
- **Turn 338 (year 7):** the quarter opening was refused once and run again from the checkpoint (`checkpoint.restore.open_quarter_declined` 1; restore 1.2 s, week 20.3 s). It is the only one of the run. Peak memory steps up in that year (1,723 to 1,925 MiB) and never comes back; that the restore is the cause is likely, not shown.
- **Mining rights:** `economy.mining_rights` takes up to 3.0 s a week from turn 211, fades out in year 5 and comes back for some weeks from turn 468. In the other years it takes nothing. 24.8 of its 26.9 s are `lines_of`: `can_spare_fee` (`economy/mining_rights.rs:688`) builds the whole table of production lines again for each mine that asks, in the last year of its right. It makes the slowest ordinary weeks of the run (4.25 s at turn 212).
- **Turn 156:** the slowest week, 25.65 s. The hiring survey takes 13.0 s and the remote sale 8.2 s, both more than twice the opening before (6.0 and 3.4 s), with only 8 % more lots. Not explained; a slow moment of the machine is possible.
- Merchants fall from 4,099 at the start to 790. The times of merchant parts are those of a world that loses its merchants.

## Raw rows

In `baseline-10y/`, each under 5 MB:

| File | Holds |
|---|---|
| `weeks.csv` | Each week: kind, wall time, processor time, memory |
| `weekly-parts-ms.csv` | Each week: opening, capture, restore, turn end, then every part side by side. `turn/opening` contains the `begin:` columns, `turn/end` the `finish:` columns |
| `weekly-timers-ms.csv` | Each week: the timers inside the parts. They overlap; do not add them up |
| `counters.csv` | Each week: the counters of `probe` |
| `sections.csv` | Each year end: bytes of each saved section and of the parts of `stats.history` |
| `census.csv` | Each year end and quarter end: length, open entries, capacity, bytes of an entry |
| `years.csv` | Each year: peak memory, save size, world hash, load check |
| `weeks-year1-without-probe.csv` | The first year without `probe` |

Year 0 is the state before the first playable week.
