# Stage 3 of the time-growth repair: the acceptance run

Model: Opus. Order of 12-27. Measured on 2026-12-27 at commit `577588e3`, the tree with all of stage 2. No code was changed.

**In short**

- The ten years ran through: 930 s for 520 weeks (B1: 1,360 s), worst week 17.5 s. No panic, no refused save.
- **Inside:** G1 (1.34), G3 (1.91 and 1.49), G4 (mean 0.77, worst week 0.50), G6 (1.28).
- **Over: G2, the opening weeks, 1.67 against 1.5.** The letter of the rule on living counts excuses it, because the shelf lots grew 1.91 times. Whether lots may excuse it is for you to decide; see "G2".
- **Over: G5, peak memory, 1.508 against 1.5.** That is 10 MiB, less than two runs of the same code differ. The growth of facilities (1.05) covers it by the letter, but nothing shows that the memory follows them.
- **G7: the hiring survey is over for each facility (1.61) and inside for each lot (0.88).** The other repaired systems are inside.
- Seed 2 shows no growth that seed 1 does not.
- New and not explained: the quarter's opening is refused and run a second time in 7 of 40 quarters (B1: 1). In year 10 this alone is 4.3 s.
- Auctions grow again from year 6: 280 open at the end, 152 of them at the floor.

## How it was measured

- The program of the baseline, with two additions: the seed is an argument, and the save of each year is kept. `data/fullscale`, release profile, no `testing`, `probe` on, `FES_WORKERS=1`. Save, hash, census and load check ran between the weeks, outside the timed span.
- Three runs, one after the other, nothing else running:

| Run | Tree | Seed | Weeks | First and last turn |
|---|---|---|---|---|
| Acceptance | `577588e3` | 1 | 520 | 20 to 539 |
| Reference | `633a6e8d` (stage 0) | 1 | 156 | 20 to 175 |
| Seed 2 | `577588e3` | 2 | 156 | 20 to 175 |

- The reference gives the world hashes of the baseline at the start and after years 1, 2 and 3. So it is the same world.
- **Where a figure comes from:** columns named "B1" are taken from `baseline-10y.md` and its raw files. Everything else was measured in these three runs. The container had been restarted since B1, so seconds of B1 are for information; only the reference is a fair comparison of seconds.
- **Noise:** the reference took 84, 98 and 125 s for its years, B1 85, 87 and 136 s, with the same code and the same results. Two runs of a year differ by up to 13 %, and their peak memory by up to 4 % (year 2: 1,347 and 1,402 MiB).

## The gates

| Gate | Year 2 | Year 10 | Factor | Limit | Result | B1: year 2, year 10, factor |
|---|---|---|---|---|---|---|
| G1 median ordinary week | 0.80 s | 1.06 s | 1.34 | 1.5 | inside | 0.94, 1.33, 1.41 |
| G2 median opening week | 7.51 s | 12.55 s | 1.67 | 1.5 | **over** | 9.51, 18.65, 1.96 |
| G3 95th percentile | 6.50 s | 12.44 s | 1.91 | 2 | inside | 8.76, 17.95, 2.05 |
| G3 worst week | 9.77 s | 14.56 s | 1.49 | 2 | inside | 11.10, 19.80, 1.78 |
| G5 peak memory | 1,319 MiB | 1,988 MiB | 1.508 | 1.5 | **over** | 1,402, 2,004, 1.43 |
| G6 save without the archive | 331.2 MB | 424.7 MB | 1.28 | 1.5 | inside | 343.8, 460.6, 1.34 |

| Gate | Reference, years 1 to 3 | Repaired tree, years 1 to 3 | Factor | Limit | Result |
|---|---|---|---|---|---|
| G4 mean week | 1.967 s | 1.506 s | 0.77 | 1.02 | inside |
| G4 worst week | 20.18 s (turn 156) | 9.99 s (turn 156) | 0.50 | 1.05 | inside |

B1 has no G4. The journal archive, judged apart, goes from 20.6 to 22.4 MB.

I read the rule on living counts so: a factor may reach the limit times the growth of the named count.

### G2

The four opening weeks of a year took 30.8 s in year 2 and 48.9 s in year 10. The 18.0 s more are:

| Part | Seconds more | What it follows |
|---|---:|---|
| Hiring survey | 8.5 | nearly all in the loop over the carriers' rows (`rows_loop`, 4.2 to 11.6 s); the destinations it looks at grew 3.1 times, the lots 2.2 times |
| Opening of the quarter | 5.5 | 4.3 s of it are the two second passes of year 10; without them it grows 1.20 times |
| Remote sale | 2.4 | the lots it surveys, 2.2 times |
| All others | 1.7 | |

Without the two second passes G2 would be 1.51, still just over.

Which count can excuse 1.67, 1.11 times the limit:

| Count | Year 2 | Year 10 | Growth | Covers it? |
|---|---:|---:|---:|---|
| Facilities | 12,412 | 13,016 | 1.05 | no |
| Merchants | 2,534 | 792 | 0.31 | no |
| Shelf lots, all with units | 278,840 | 533,263 | 1.91 | yes |
| Units on the shelves | 9.16 million | 14.14 million | 1.54 | yes |

**For:** principle 1 names "a lot that holds units" as its first example of a living entry, and the goods themselves grew enough. **Against:** the same principle calls a count that rises every year while facilities and merchants do not a fault. The lots do rise every year. The pairs of shelf and owner stay nearly the same (36,287 to 39,259), so an owner's shelf holds more and more old lots: 7.7 for each pair in year 2, 13.6 in year 10. They are not finished entries, but they are stock that does not sell. I would take G2 as excused for the speed work and carry the unsold stock over to the balancing.

### G5

- 1,978 MiB would be the limit; the run had 1,988. A second run could fall on either side.
- The large lists that the census measures do not grow: their buffers hold 663 MiB in year 2 and 546 MiB in year 10. In B1 they grew from 736 to 755.
- In the save the statistics grow by 109 MB, 70 of them the price evidence. It keeps ten yearly entries, so it should stop after year 10; that was not run. This is history, and the rule gives history no excuse.
- A second pass of the opening probably lifts the peak too. Year 8, the only year after year 3 without one, has a lower peak than year 7, although the memory between the weeks is higher. This is not shown.
- What holds the rest of the growth was not measured.

### G7, for each system

The count is the one the baseline names. "For each unit" is the factor of the seconds divided by the growth of the count.

| Repaired system | Seconds, year 2 → 10 | Factor | Count | Growth | For each unit | Result | B1, for each unit |
|---|---|---:|---|---:|---:|---|---:|
| Hiring survey | 12.4 → 20.9 | 1.69 | facilities | 1.05 | 1.61 | **over** | 2.27 |
| the same | | | shelf lots | 1.91 | 0.88 | inside | 0.92 |
| `agents.facility_remote_sale` | 8.1 → 10.5 | 1.29 | facilities | 1.05 | 1.23 | inside | 1.46 |
| `agents.banks` | 0.30 → 0.40 | 1.32 | NPC loans | 1.09 | 1.21 | inside | 1.11 |
| `economy.mining_rights` | 0.00 → 0.14 | – | mines with a right that ends | – | – | see below | – |

- The hiring survey is over for each facility. Only the lots excuse it, so it stands or falls with G2.
- `economy.mining_rights` took 0.34 s in the whole run, its worst week 0.03 s (B1: 26.9 s and 3.0 s). A factor on nearly nothing says nothing.
- `agents.investment`, changed by the investment of far owners, takes 0.08 s in year 2 and 0.19 s in year 10. The new steps `finish:join_lots` and `finish:mining_year` take 0.5 to 0.7 s a year and nothing.

Other parts above 1 % of the run, which stage 2 did not name:

| Part | Seconds, year 2 → 10 | Factor | Count | Growth | For each unit | B1, for each unit |
|---|---|---:|---|---:|---:|---:|
| `agents.defense` | 0.5 → 1.5 | 3.25 | not known | – | – | factor 3.79 |
| Opening of the quarter | 5.5 → 11.0 | 1.99 | groups | 1.00 | 1.99 | 1.48 |
| `agents.credit` | 3.1 → 5.9 | 1.89 | NPC loans | 1.09 | 1.73 | 0.77 |
| `economy.pricing` | 7.9 → 12.2 | 1.54 | shelf cells with owned lots, read in the year | 0.95 | 1.63 | 1.99 |
| `agents.production` | 3.7 → 5.4 | 1.46 | facilities | 1.05 | 1.39 | 1.88 |
| `agents.merchants` | 12.9 → 18.4 | 1.43 | merchants | 0.31 | 4.56 | 4.24 |
| `finish:stats` | 9.3 → 10.9 | 1.17 | journal records, counted each week | 1.04 | 1.12 | 1.25 |
| `agents.private_banks` | 1.9 → 2.1 | 1.10 | NPC loans | 1.09 | 1.01 | 0.88 |
| `finish:company_tax` | 4.2 → 3.8 | 0.91 | tax entries read | 0.68 | 1.34 | 1.47 |
| `agents.labor` | 2.1 → 1.2 | 0.59 | facilities | 1.05 | 0.56 | 0.80 |

- **`agents.credit` grows without a count now.** `credit/keep_facilities_in_cash` takes 2.4 s in year 2 and 4.8 s in year 10, while facilities and loans hardly change. In B1 it ended at 3.1 s.
- `agents.merchants` steps as many rows in year 10 as in year 2 (230,000). For each row it takes 1.42 times as long.
- `finish:stats` takes 12 % longer for each journal record in year 10 than in year 2. A part of every growth here can be the machine or a larger memory, not the system.

## The level

Seconds per week. The run took 930 s; building the world with its prehistory 107 s more.

| Year | Total s | All mean / worst | Ordinary mean / median / worst | Quarter close mean / worst | Quarter open mean / worst |
|---|---|---|---|---|---|
| 1 | 75 | 1.45 / 7.35 (turn 52) | 0.87 / 0.86 / 1.19 | 2.52 / 2.92 | 6.69 / 7.35 |
| 2 | 78 | 1.50 / 9.77 (turn 117) | 0.82 / 0.80 / 1.02 | 2.76 / 3.40 | 7.70 / 9.77 |
| 3 | 82 | 1.58 / 9.99 (turn 156) | 0.87 / 0.86 / 1.24 | 2.53 / 2.83 | 8.33 / 9.99 |
| 4 | 92 | 1.76 / 12.08 (turn 221) | 0.92 / 0.87 / 1.44 | 2.76 / 2.90 | 10.02 / 12.08 |
| 5 | 91 | 1.75 / 11.95 (turn 273) | 0.89 / 0.87 / 1.28 | 3.00 / 4.15 | 9.99 / 11.95 |
| 6 | 94 | 1.81 / 11.09 (turn 286) | 0.96 / 0.87 / 1.39 | 3.16 / 3.94 | 9.89 / 11.09 |
| 7 | 107 | 2.06 / 15.94 (turn 377) | 1.11 / 1.03 / 1.93 | 3.52 / 4.02 | 11.02 / 15.94 |
| 8 | 101 | 1.95 / 17.47 (turn 390) | 0.96 / 0.91 / 1.55 | 2.87 / 3.00 | 11.89 / 17.47 |
| 9 | 97 | 1.86 / 12.90 (turn 481) | 1.00 / 0.92 / 1.66 | 2.79 / 3.11 | 10.42 / 12.90 |
| 10 | 112 | 2.16 / 14.56 (turn 494) | 1.13 / 1.06 / 1.85 | 3.41 / 3.88 | 12.21 / 14.56 |

Seconds, peak memory and save by year:

| Year | Seconds | Reference | B1 | Peak MiB | B1 | Save MB | Without archive | B1, without archive |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 75 | 84 | 85 | 1,299 | 1,321 | 329.9 | 309.8 | 317.0 |
| 2 | 78 | 98 | 87 | 1,319 | 1,402 | 351.8 | 331.2 | 343.8 |
| 3 | 82 | 125 | 136 | 1,379 | 1,442 | 362.5 | 341.6 | 356.1 |
| 4 | 92 | – | 161 | 1,573 | 1,555 | 375.1 | 354.5 | 372.6 |
| 5 | 91 | – | 149 | 1,617 | 1,639 | 381.8 | 360.9 | 379.4 |
| 6 | 94 | – | 161 | 1,688 | 1,723 | 397.7 | 376.1 | 395.2 |
| 7 | 107 | – | 141 | 1,767 | 1,925 | 408.4 | 386.7 | 410.5 |
| 8 | 101 | – | 141 | 1,755 | 1,955 | 419.1 | 397.1 | 429.6 |
| 9 | 97 | – | 153 | 1,893 | 1,982 | 434.7 | 412.7 | 446.1 |
| 10 | 112 | – | 145 | 1,988 | 2,004 | 447.0 | 424.7 | 460.6 |

### The ten slowest parts of year 10

| Part | Year 2, s | Year 10, s | Factor | Share of year 10 | B1, year 2 | B1, year 10 |
|---|---:|---:|---:|---:|---:|---:|
| Hiring survey `queue_facility_hires` | 12.4 | 20.9 | 1.69 | 18.6 % | 15.5 | 37.3 |
| `agents.merchants` | 12.9 | 18.4 | 1.43 | 16.4 % | 13.6 | 19.1 |
| `economy.pricing` | 7.9 | 12.2 | 1.54 | 10.9 % | 9.9 | 18.5 |
| `begin:open_quarter` without the capture | 5.5 | 11.0 | 1.99 | 9.8 % | 7.5 | 11.0 |
| `finish:stats` | 9.3 | 10.9 | 1.17 | 9.7 % | 8.0 | 9.7 |
| `agents.facility_remote_sale` | 8.1 | 10.5 | 1.29 | 9.4 % | 9.4 | 14.5 |
| `agents.credit` | 3.1 | 5.9 | 1.89 | 5.2 % | 3.3 | 4.8 |
| `agents.production` | 3.7 | 5.4 | 1.46 | 4.8 % | 5.0 | 9.9 |
| `finish:company_tax` | 4.2 | 3.8 | 0.91 | 3.4 % | 3.4 | 2.3 |
| `agents.private_banks` | 1.9 | 2.1 | 1.10 | 1.9 % | 1.9 | 3.1 |

## The yearly counts

At year ends, this run / B1. All ten years are in `census.csv`.

| Count | Year 1 | Year 2 | Year 5 | Year 10 | Growth, 2 to 10 |
|---|---|---|---|---|---:|
| Groups | 5,621 / 5,621 | 5,617 / 5,624 | 5,612 / 5,614 | 5,608 / 5,611 | 1.00 |
| Facilities | 12,253 / 12,269 | 12,412 / 12,363 | 12,630 / 12,648 | 13,016 / 13,085 | 1.05 |
| Merchants | 3,252 / 3,192 | 2,534 / 2,390 | 1,277 / 1,127 | 792 / 790 | 0.31 |
| Shelf lots | 247,399 / 445,567 | 278,840 / 683,189 | 390,894 / 1,257,599 | 533,263 / 1,776,061 | 1.91 |
| Cargo lots | 4,198 / 4,540 | 3,699 / 4,101 | 3,350 / 4,319 | 3,471 / 5,170 | 0.94 |
| Open carriage contracts | 73 / 50 | 80 / 80 | 85 / 116 | 90 / 195 | 1.12 |
| Open supply terms | 117 / 115 | 188 / 155 | 37 / 26 | 69 / 21 | 0.37 |
| Unpaid debts | 6,284 / 9,692 | 17,796 / 28,449 | 21,166 / 37,644 | 10,496 / 25,683 | 0.59 |
| NPC loans | 896 / 1,287 | 906 / 1,986 | 871 / 2,807 | 986 / 3,731 | 1.09 |
| Bonds not finished | 4,943 / 4,770 | 4,955 / 4,577 | 3,820 / 4,926 | 3,488 / 4,278 | 0.70 |
| Group accounts with coins | 634 / 597 | 626 / 679 | 237 / 484 | 201 / 495 | 0.32 |

**Shelf lots.** They step up once a year, at the last of the four openings of each year of the run (turns 117, 169, 221 and so on to 533), by 18,000 to 36,000 lots, and stay nearly level between (counted at the openings, in the lots the remote sale surveys). I did not look for the cause.

**Auctions at each year end:**

| Year | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Open | 56 | 82 | 152 | 210 | 97 | 134 | 190 | 236 | 320 | 280 |
| – B1 | 470 | 1,192 | 1,718 | 2,024 | 2,272 | 2,593 | 2,811 | 2,986 | 3,111 | 3,223 |
| Due | 42 | 68 | 136 | 198 | 89 | 121 | 170 | 210 | 300 | 258 |
| **At the floor** | 0 | 0 | 11 | 40 | 8 | 20 | 46 | 62 | 128 | 152 |
| More than a year past due | 0 | 0 | 4 | 37 | 7 | 14 | 43 | 58 | 119 | 144 |
| Closed in the year | 418 | 859 | 921 | 728 | 779 | 668 | 592 | 665 | 592 | 720 |
| Refused: no cash | 12 | 357 | 6,284 | 7,819 | 8,536 | 5,196 | 7,719 | 8,686 | 13,125 | 16,225 |

A row at the floor cannot get cheaper. It waits until a family has the coins. In year 10 the lack of cash is 99.6 % of all refusals; no close is refused for a title any more.

**Finished entries that stay**, year 2 and year 10: exit rows 1,926 and 3,668, merchant estates 1,926 and 3,667 (of them open: 1,428 and 2,521), estate claims 4,820 and 17,074, yearly tax openings 802 and 2,394, membership changes 759 and 1,332. B1 had the same lists of about the same length. I tied no weekly time to them.

## Seed 2

Three years, 73, 76 and 78 s (seed 1: 75, 78 and 82 s).

| Year 3 | Seed 2 | Seed 1 |
|---|---:|---:|
| Median ordinary / opening week, s | 0.78 / 8.07 | 0.86 / 8.36 |
| Worst week, s | 9.70 (turn 143) | 9.99 (turn 156) |
| Peak memory, MiB | 1,344 | 1,379 |
| Save without the archive, MB | 338.8 | 341.6 |
| Facilities / merchants | 12,414 / 1,967 | 12,481 / 1,961 |
| Shelf lots | 319,527 | 323,429 |
| Unpaid debts / NPC loans / bonds | 22,415 / 907 / 4,163 | 25,242 / 782 / 3,929 |
| Auctions open / at the floor | 144 / 0 | 152 / 11 |

**No growth that seed 1 does not show.** The one part that grows faster is the hiring survey: 10.5 to 14.7 s from year 2 to year 3, where seed 1 goes from 12.4 to 12.8 s. It comes from the sales through outside carriers inside it (3.9 to 9.1 s). In seed 1 the survey reaches the same height in year 4 and more in year 8, so I read it as another timing, not as another growth. Two small things grow only in seed 2: the saved section `agents.share_capital` (1.37 to 1.55 MB from year 1 to 3; seed 1 stays at 1.40) and the postings of a quarter in foreign coins (228 to 271; seed 1 stays at 169 to 165).

No opening of a quarter was refused in the three years of seed 2, nor in the first three of seed 1.

## What stopped or distorted a run

- **Nothing stopped one.** All three ended with exit code 0. No panic, no refused week. The longest week was 20.2 s, in the reference. All 19 saves were loaded again and gave the same turn and hash.
- **Second passes of the opening:** at turns 221, 273, 325, 377, 481, 494 and 533 `open_quarter` was refused, restored from its checkpoint and run again (`checkpoint.restore.open_quarter_declined`). The restore takes 1.0 to 1.4 s, the second pass about as much again. B1 had one, at turn 338. The code does this when a hire or a new merchant can no longer pay at the moment of the opening (`hiring/lifecycle.rs`, `open_quarter`). Why it became more frequent was not looked at.
- **Turn 390** is the slowest week, 17.5 s. The hiring survey takes 9.2 s of it, against 6.3 and 5.3 s in the next two openings. No second pass.
- **Year 7** is slow in nearly every part; `finish:stats` takes 0.084 s for a million records there, and 0.062 to 0.076 s in the other years. That points to the machine.
- **Self-checks:** the game build has none, so none could fail. The coin gap was not checked either.

## Not run and not checked

- The five-year health run (first half of G8) and the 30-year run: not ordered.
- Every gate stands on one run. G5 is closer to its limit than two runs differ. G4 needed no repeat, since both of its figures are inside.
- More than one worker, any test, fmt, clippy: no code changed.
- What `probe` costs on this tree, and whether the hash is the same without it. The baseline showed both for its own tree.
- The causes of: the more frequent second passes, the yearly step of the shelf lots, the growth of `credit/keep_facilities_in_cash`, the growth of memory outside the counted lists, and the wider search of the hiring survey.
- The archive against its cap: its size is flat, the number of quarters in it was not counted.

## Raw files

In `stage3-acceptance/`, in the layout of `baseline-10y/`: `weeks`, `weekly-parts-ms`, `weekly-timers-ms`, `counters`, `sections`, `census`, `years`. Without a prefix they belong to the ten years; `reference-` is the stage 0 tree, `seed2-` the second seed. New: `auctions-and-lots.csv` and `seed2-auctions-and-lots.csv`, read from the saves of the year ends after the run: auctions open, due, cut, at the floor and more than a year late; lots, units, lots of facilities and of facilities held by a bank, pairs of shelf and owner, lots that would be left if equal owner, shelf, price and currency were one, and the most lots of one pair.
