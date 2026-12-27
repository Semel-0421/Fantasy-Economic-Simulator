# Thirty years on the large set

Model: Opus. Order of 12-28 (user's date). Measured on 2026-12-27 (UTC) on the engine code of `e0fb9dc9`, which is that of `rust-port` at `b1e6335f`. One run, seed 1, 1,560 weeks, turns 20 to 1,579.

## In short

- **It ran through.** Exit code 0, no panic, no refused save.
- The thirty years took 2,156 s: 693, 741 and 722 s for the three decades. The slowest week took 10.1 s (turn 637, year 12).
- Peak memory 2,148 MiB (year 16, turn 845). Save with the archive 431, 422 and 429 MB at years 10, 20 and 30.
- **A week does not get slower after year 10.** At years 20 and 30 the median weeks, the 95th percentile, the worst week and the save are within the limits set for year 10.
- **Two figures would be over at both years 20 and 30**: the peak memory (1.63 and 1.65 against 1.5) and the opening of the quarter for each group (2.03 and 2.28 against 1.5). Openings that run twice raise both.
- Those openings are more frequent: 3 in the first decade, 10 in the second, 9 in the third. All eight weeks above 8 s are among them.
- **The second measurement of the 1.43 gave 1.07.** With the faster of the two measurements of each opening it is 1.30. The gate holds.
- The shelf lots never stop growing: 306,368 after year 10, 519,829 after year 30. The auctions pile up only until year 9 and then clear: 428 at the most, 22 after year 30.
- Years 1 to 10 gave the same world as the ten-year run.

## How it was measured

As in `stage3-gates-3.md`: `data/fullscale`, release profile, no `testing`, `probe` on, `FES_WORKERS=1`, nothing else running. Building the world with its prehistory took 92 s more.

- One change to the driver, outside the timed span: it deletes saves. Those of every fifth year and the newest stay. Every one of the 31 year ends was saved, loaded again in a second process and gave the same turn and hash before its save was deleted.
- **The noise is as large as before.** Years 1 to 10 are the same work as in the ten-year run on the same code. One week took between 0.64 and 1.81 times as long as there (5th to 95th percentile), at the median 1.10 times.
- **Year 2 was measured in a fast stretch.** `finish:stats` for each record, the gauge of the machine, stands at 1.19 times year 2 on average over years 3 to 30. So the factors below look larger than they are, by about that much. The gauge of each year is in the last column of the table; dividing by it is a rough correction, not a measurement.

## Years 2 and 10 beside the two ten-year runs

"Second run" is `stage3-gates-3.md`, the same code. "First run" is `stage3-gates-2.md`, before the hiring survey repair. Seconds are year 2 → 10.

| Gate | This run | Factor | Second run | First run | Limit | Result |
|---|---|---:|---:|---:|---:|---|
| G1 median ordinary week | 0.74 → 0.77 s | 1.05 | 1.32 | 1.04 | 1.5 | inside |
| G2 median opening week | 4.38 → 4.02 s | 0.92 | 1.17 | 1.25 | 1.5 | inside |
| G3 95th percentile | 4.17 → 3.99 s | 0.96 | 1.15 | 1.20 | 2 | inside |
| G3 worst week | 4.84 → 6.08 s | 1.26 | 1.26 | 1.35 | 2 | inside |
| G5 peak memory | 1,276 → 1,717 MiB | 1.35 | 1.35 | 1.35 | 1.5 | inside |
| G6 save without the archive | 322.3 → 409.1 MB | 1.27 | 1.27 | 1.27 | 1.5 | inside |

G4 needs the reference tree, which was not in this order.

G7, time for each unit, year 10 over year 2. **"Faster of two"** takes for each week the faster of this run and the second run: the same work measured twice, so the slower one holds more noise.

| Repaired system | Count | Seconds, this run | This run | Second run | First run | Faster of two | Result |
|---|---|---|---:|---:|---:|---:|---|
| **Hiring survey** | facilities | 3.1 → 3.4 | **1.07** | 1.43 | 1.54 | **1.30** | inside |
| the same | shelf lots | | 0.45 | 0.60 | 0.65 | 0.55 | inside |
| `agents.facility_remote_sale` | facilities | 5.4 → 5.7 | 1.00 | 1.10 | 1.16 | 0.95 | inside |
| the same | shelf lots | | 0.42 | 0.46 | 0.49 | 0.40 | inside |
| `agents.banks` | NPC loans | 0.32 → 0.33 | 0.88 | 0.96 | 0.89 | 0.84 | inside |
| `economy.mining_rights` | facilities | 0.00 → 0.10 | – | – | – | – | nearly nothing |
| Opening of the quarter | groups | 3.7 → 4.2 | 1.13 | 1.24 | 1.43 | 1.19 | inside |
| `agents.defense` | groups | 0.29 → 0.33 | 1.15 | 1.28 | 1.20 | 1.14 | inside |
| `credit/keep_facilities_in_cash` | facilities | 2.3 → 3.3 | 1.36 | 1.42 | 1.38 | 1.30 | inside |

The hiring survey, in seconds for each of the four openings:

| | Year 2 | Year 10 |
|---|---|---|
| This run | 0.93, 0.89, 0.65, 0.59 | 1.03, 0.82, 0.79, 0.79 |
| Second run | 0.52, 0.51, 0.81, 0.85 | 0.76, 1.11, 1.46, 0.73 |
| Faster of two | 0.52, 0.51, 0.65, 0.59 | 0.76, 0.82, 0.79, 0.73 |

- `finish:stats` for each record grew 1.10 times from year 2 to 10 in this run and 1.09 in the second. With that taken out the hiring survey is at 0.98 and 1.32.
- A single run can thus be off by 0.2 or more either way. 1.30 is the best figure I have.

## Every year against year 2

Bold: over the limit that stage 3 set for year 10 (1.5; 2 for the 95th percentile and the worst week). For all other years this is information, not a gate. "Twice" is the number of openings that ran twice, "machine" the gauge.

| Year | Total s | Ordinary week, median | Opening week, median | 95th percentile | Worst week | Peak memory | Save | Hiring survey, facility | Hiring survey, shelf lot | Twice | Machine |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 53 | 0.91 | 0.79 | 0.82 | 0.74 | 0.95 | 0.92 | 0.83 | 1.13 | – | 0.93 |
| 2 | 61 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | – | 1.00 |
| 3 | 61 | 0.95 | 1.04 | 1.06 | 1.04 | 1.02 | 1.03 | 1.22 | 0.97 | – | 1.07 |
| 4 | 80 | 1.35 | 1.31 | 1.32 | 1.49 | 1.31 | 1.07 | 1.46 | 0.98 | 1 | 1.32 |
| 5 | 76 | 1.04 | 1.49 | 1.52 | 1.40 | 1.19 | 1.09 | **1.58** | 0.94 | – | 1.23 |
| 6 | 79 | 1.18 | 1.27 | 1.18 | 1.56 | 1.40 | 1.13 | **1.54** | 0.83 | 1 | 1.26 |
| 7 | 72 | 1.08 | 1.27 | 1.26 | 1.37 | 1.28 | 1.16 | 1.41 | 0.70 | – | 1.24 |
| 8 | 73 | 1.08 | 1.36 | 1.35 | 1.57 | 1.45 | 1.19 | 1.44 | 0.67 | 1 | 1.15 |
| 9 | 72 | 1.12 | 1.12 | 1.02 | 1.29 | 1.35 | 1.24 | 1.47 | 0.65 | – | 1.12 |
| 10 | 67 | 1.05 | 0.92 | 0.96 | 1.26 | 1.35 | 1.27 | 1.07 | 0.45 | – | 1.10 |
| 11 | 60 | 1.05 | 0.92 | 0.95 | 0.86 | 1.35 | 1.27 | 1.07 | 0.43 | – | 0.99 |
| 12 | 69 | 1.02 | 0.94 | 0.95 | **2.10** | **1.61** | 1.29 | 1.31 | 0.52 | 1 | 1.01 |
| 13 | 67 | 1.01 | 1.05 | 0.99 | 1.30 | **1.62** | 1.31 | 1.15 | 0.44 | 1 | 1.12 |
| 14 | 92 | **1.55** | **1.59** | 1.61 | 1.68 | **1.66** | 1.30 | **1.73** | 0.64 | 1 | 1.38 |
| 15 | 74 | 1.08 | 1.28 | 1.27 | 1.45 | **1.67** | 1.30 | 1.41 | 0.51 | 2 | 1.10 |
| 16 | 82 | 1.29 | **1.51** | 1.44 | 1.57 | **1.68** | 1.31 | 1.41 | 0.50 | 1 | 1.40 |
| 17 | 81 | 1.38 | 1.31 | 1.34 | 1.47 | **1.66** | 1.30 | 1.24 | 0.43 | 2 | 1.23 |
| 18 | 73 | 1.13 | 1.19 | 1.20 | 1.20 | **1.52** | 1.28 | 1.47 | 0.50 | – | 1.19 |
| 19 | 74 | 1.12 | 1.16 | 1.14 | 1.34 | **1.52** | 1.27 | 1.34 | 0.44 | – | 1.22 |
| 20 | 70 | 1.06 | 1.16 | 1.14 | 1.69 | **1.63** | 1.24 | 1.20 | 0.39 | 2 | 1.11 |
| 21 | 63 | 1.06 | 1.05 | 1.06 | 1.04 | 1.47 | 1.25 | 1.16 | 0.37 | – | 1.09 |
| 22 | 68 | 1.09 | 1.07 | 1.10 | 1.07 | 1.47 | 1.25 | 1.21 | 0.38 | – | 1.20 |
| 23 | 63 | 1.05 | 1.02 | 1.04 | 1.22 | **1.61** | 1.24 | 1.07 | 0.33 | 1 | 1.10 |
| 24 | 64 | 1.07 | 1.09 | 1.12 | 1.04 | 1.46 | 1.25 | 1.11 | 0.33 | – | 1.10 |
| 25 | 82 | 1.14 | 1.39 | 1.07 | 1.95 | **1.62** | 1.25 | 1.45 | 0.43 | 2 | 1.30 |
| 26 | 79 | 1.18 | 1.35 | 1.29 | **2.09** | **1.64** | 1.25 | **1.54** | 0.45 | 1 | 1.32 |
| 27 | 77 | 1.14 | **1.60** | 1.54 | 1.71 | **1.63** | 1.26 | 1.42 | 0.41 | 2 | 1.24 |
| 28 | 77 | 1.17 | 1.37 | 1.06 | 2.00 | **1.63** | 1.26 | 1.37 | 0.39 | 1 | 1.20 |
| 29 | 75 | 1.18 | 1.32 | 1.18 | 1.40 | 1.43 | 1.26 | 1.37 | 0.39 | – | 1.22 |
| 30 | 75 | 1.13 | 1.31 | 1.12 | 1.83 | **1.65** | 1.27 | 1.23 | 0.34 | 2 | 1.25 |

Year 2 itself: 0.74 s, 4.38 s, 4.17 s, 4.84 s, 1,276 MiB, 322.3 MB, 0.25 ms for each facility, 25 µs for each lot.

**At years 20 and 30, by the limits of year 10:**

| | Year 20 | Year 30 | Limit | |
|---|---:|---:|---:|---|
| Median ordinary week | 0.78 s, 1.06 | 0.83 s, 1.13 | 1.5 | inside |
| Median opening week | 5.08 s, 1.16 | 5.74 s, 1.31 | 1.5 | inside |
| 95th percentile | 4.76 s, 1.14 | 4.66 s, 1.12 | 2 | inside |
| Worst week | 8.18 s, 1.69 | 8.85 s, 1.83 | 2 | inside |
| **Peak memory** | 2,081 MiB, 1.63 | 2,107 MiB, 1.65 | 1.5 | **over** |
| Save without the archive | 400.6 MB, 1.24 | 407.8 MB, 1.27 | 1.5 | inside |
| Hiring survey, each facility | 1.20 | 1.23 | 1.5 | inside |
| **Opening of the quarter, each group** | 2.03 | 2.28 | 1.5 | **over** |
| – without the second passes | 1.04 | 1.21 | 1.5 | inside |
| `agents.facility_remote_sale`, each facility | 1.04 | 1.10 | 1.5 | inside |
| `agents.banks`, each NPC loan | 1.17 | 1.17 | 1.5 | inside |
| `agents.defense`, each group | 1.22 | 1.29 | 1.5 | inside |
| `credit/keep_facilities_in_cash`, each facility | 1.20 | 1.08 | 1.5 | inside |

- **Memory** passes 1.5 in every year from 12 on but 21, 22, 24 and 29. In the years without a second pass it stays between 1.43 and 1.52, and it does not rise with time.
- **The worst week** is over 2 in years 12 and 26 and at the limit in year 28, each time an opening that ran twice.
- **The median opening week** is over in years 14, 16 and 27, the median ordinary week in year 14. Divided by the gauge they are at 1.15, 1.08, 1.29 and 1.12.
- The hiring survey is over in years 5, 6, 14 and 26. Divided by the gauge, no year is above 1.31.

## What grows from year 10 to 30

The five parts with the largest growth in seconds, and the hiring survey. The machine gauge is 1.14 times higher in year 30 than in year 10, so a factor of 1.14 is no growth.

| Part | Year 10, s | Year 30, s | Factor | Mean of years 28–30 over 9–11 | Count it follows | Count, year 10 → 30 | Time for each unit |
|---|---:|---:|---:|---:|---|---|---|
| `begin:open_quarter` without the capture | 4.2 | 8.5 | 2.01 | 1.83 | second passes | 0 → 2 | about 2.0 s for each |
| – without the second passes | 4.2 | 4.5 | 1.06 | | groups | 5,614 → 5,607 | 0.75 → 0.80 ms |
| `economy.pricing` | 7.8 | 9.3 | 1.20 | 1.23 | shelf lots read, millions | 32.9 → 54.8 | 0.24 → 0.17 µs |
| `agents.labor` | 1.3 | 2.8 | 2.10 | 1.94 | see below | | |
| `agents.facility_remote_sale` | 5.7 | 7.0 | 1.23 | 1.31 | lots surveyed, millions | 1.08 → 1.82 | 5.3 → 3.9 µs |
| `agents.production` | 3.8 | 4.9 | 1.27 | 1.27 | facilities | 13,036 → 14,555 | 0.29 → 0.33 ms |
| Hiring survey | 3.4 | 4.4 | 1.28 | 1.22 | lots surveyed, millions | 1.04 → 1.77 | 3.3 → 2.5 µs |

- **`agents.labor`**: all of the growth is in `payroll/run_payroll`. It was at 2.4 s in year 2, fell to 1.1 s by year 13 and rose again. No count of the run follows it well. The nearest is the number of groups with money in custody (165 → 462; correlation 0.79 over the thirty years), which gives 8.1 → 6.1 ms for each. That is a likeness, not a cause I have shown.
- `agents.merchants`, the largest part, does not grow: 15.1 and 14.5 s.

**Collections of the census, year 10 → 30.** Bytes are the room a list holds; the census gives them for some lists only.

| Collection | Entries | Factor | MiB |
|---|---|---:|---|
| `markets.shelf_lots` | 306,368 → 519,829 | 1.70 | 53.9 → 84.6 |
| `banks.bonds` | 3,832 → 6,707 | 1.75 | not given |
| `contracts.estate_claims` | 16,382 → 18,089 | 1.10 | not given |
| `contracts.membership_changes` | 1,352 → 2,961 | 2.19 | not given |
| `living.facilities` | 13,039 → 14,558 | 1.12 | not given |
| `journal.foreign` | 359 → 1,343 | 3.74 | 0.1 → 0.1 |
| `contracts.membership_rows` | 850 → 1,602 | 1.88 | not given |

- The shelf lots are the only list that takes visibly more memory. In the save, `economy.markets` goes from 24.0 to 37.1 MB and `agents.contracts` from 60.5 to 66.8 MB. The statistics shrink, so the whole save stays the same.
- All lists with known bytes hold 650 MiB after year 10 and 540 after year 30. The difference is the room of `journal.records`: 256 MiB, but 128 in the years with a second pass.

## The counts the gates do not see

At the year ends; the calls are those within the year.

| Year | 5 | 10 | 15 | 20 | 25 | 30 |
|---|---:|---:|---:|---:|---:|---:|
| Shelf lots | 210,505 | 306,368 | 366,475 | 420,711 | 472,308 | 519,829 |
| Units on the shelves, millions | 11.3 | 14.1 | 16.7 | 19.2 | 21.5 | 23.8 |
| Lots for each pair of shelf and owner | 5.6 | 7.8 | 9.1 | 10.3 | 11.5 | 12.6 |
| Merchants | 1,299 | 774 | 632 | 588 | 566 | 558 |
| Groups | 5,613 | 5,614 | 5,614 | 5,612 | 5,611 | 5,607 |
| Facilities | 12,643 | 13,036 | 13,397 | 13,726 | 14,126 | 14,555 |
| Auctions open | 170 | 419 | 102 | 59 | 17 | 22 |
| Auctions at the floor | 58 | 286 | 19 | 0 | 0 | 0 |
| Auctions more than a year past due | 56 | 285 | 19 | 0 | 0 | 0 |
| `negotiation_new.calls` | 3,888 | 36,298 | 15,237 | 6,071 | 19,956 | 16,423 |
| NPC loans | 1,015 | 1,177 | 857 | 795 | 685 | 603 |
| Bonds not finished | 3,725 | 3,825 | 4,103 | 4,738 | 6,264 | 6,703 |
| Unpaid debts | 18,987 | 10,721 | 8,539 | 7,512 | 7,704 | 8,119 |

- **Shelf lots**: 14,684 were added in year 10, 9,128 in year 25 and 9,878 in year 30. The number added has not fallen since year 25. The units grow as fast as the lots.
- **Auctions** are at their highest after year 9 (428). The refusals for want of cash fall from 23,505 in year 10 to 300 in year 30. Why was not looked at.
- **Merchants** level off: 8 fewer in the last five years, none in the last two.
- `negotiation_new.calls` has no trend after year 10. It swings between 6,071 and 28,533 a year.

## The openings that ran twice

22 of 120: 3, 10 and 9 in the three decades. The first three are those of the ten-year run. Memory in MiB: held after the week before, the peak of the year with this week, held after it.

| Turn | Year | Week, s | Restore, s | Second run, s | Before | Peak | After |
|---|---|---:|---:|---:|---:|---:|---:|
| 221 | 4 | 7.2 | 1.4 | 1.1 | 1,182 | 1,674 | 1,066 |
| 325 | 6 | 7.5 | 1.3 | 1.1 | 1,367 | 1,782 | 1,166 |
| 403 | 8 | 7.6 | 1.3 | 1.0 | 1,476 | 1,850 | 1,252 |
| 637 | 12 | 10.1 | 1.6 | 1.1 | 1,563 | 2,058 | 1,410 |
| 689 | 13 | 5.1 | 0.9 | 0.5 | 1,733 | 2,069 | 1,442 |
| 741 | 14 | 8.2 | 1.3 | 0.9 | 1,763 | 2,118 | 1,460 |
| 767 | 15 | 7.0 | 1.3 | 0.7 | 1,765 | 2,124 | 1,471 |
| 793 | 15 | 5.9 | 1.0 | 0.6 | 1,776 | 2,124 | 1,470 |
| 845 | 16 | 7.2 | 1.3 | 0.8 | 1,775 | 2,148 | 1,496 |
| 858 | 17 | 5.5 | 1.0 | 0.6 | 1,793 | 2,122 | 1,495 |
| 897 | 17 | 5.6 | 1.0 | 0.6 | 1,794 | 2,122 | 1,495 |
| 1027 | 20 | 5.4 | 0.9 | 0.5 | 1,779 | 2,080 | 1,481 |
| 1053 | 20 | 8.2 | 1.3 | 0.9 | 1,748 | 2,080 | 1,471 |
| 1209 | 23 | 5.9 | 1.1 | 0.7 | 1,736 | 2,047 | 1,476 |
| 1300 | 25 | 9.4 | 1.6 | 0.9 | 1,728 | 2,055 | 1,475 |
| 1313 | 25 | 7.7 | 1.1 | 0.8 | 1,733 | 2,070 | 1,484 |
| 1352 | 26 | 10.1 | 1.4 | 0.8 | 1,730 | 2,089 | 1,434 |
| 1391 | 27 | 8.3 | 1.2 | 0.8 | 1,684 | 2,073 | 1,494 |
| 1417 | 27 | 6.4 | 1.1 | 0.7 | 1,751 | 2,073 | 1,440 |
| 1469 | 28 | 9.7 | 2.8 | 1.2 | 1,690 | 2,085 | 1,441 |
| 1560 | 30 | 6.8 | 1.1 | 0.8 | 1,684 | 2,071 | 1,498 |
| 1573 | 30 | 8.8 | 1.3 | 0.9 | 1,753 | 2,107 | 1,520 |

- The timer holds both runs of the opening together; "second run" is half of it.
- **Cost**: 1.4 to 4.0 s for each, 7, 19 and 20 s for the three decades, 2 % of the whole.
- **Memory**: such a week lifts the peak of its year to 2,047 to 2,148 MiB from year 12 on, for the first such week of a year 160 to 340 MiB above where it stood. The process holds 150 to 310 MiB less afterwards than before it. There is no growth from year 12 to 30.
- The slowest week (turn 637) is 6.1 s above the openings around it. The opening of the quarter explains 3.1 s, the remote sale 1.5 s and the hiring survey 0.7 s; the last two do not run twice, so noise is in it.
- Why the openings after year 10 were refused was not traced. For the first three it was the company tax (`stage3-gates-2.md`).

## The world against the ten-year run

The hashes at the start and after each of years 1 to 10 are equal to those of both ten-year runs. All hashes are in `stage3-30y/years.csv`; after year 20 it is 1985446320028752832, after year 30 3795526560694985131.

## What stopped or distorted the run

- Nothing stopped it.
- The noise is described above. The slowest stretches were in years 4, 14, 16, 25 and 26 (gauge 1.30 and above).
- **The game build does not check for overflow.** An addition that passed its limit would have wrapped without a message. That the run ended and all saves were accepted does not show that none did.

## Not run and not checked

- A reference tree, a second seed, the five-year health run and any repair: not in this order.
- The rules' own checks (`testing`): off in this build.
- Why payroll grows again after year 13, why the auctions clear after year 9, why more openings are refused after year 10, and why the shelf lots keep growing.
- The thirty years stand on one run.

## Raw files

In `stage3-30y/`, in the layout of `stage3-gates-3/`, with these differences: `counters` is split into three files of ten years for the size limit; `auctions-and-lots.csv` has every fifth year from 5 on; `openings-run-twice.csv` holds turns, cost and memory, not causes.
