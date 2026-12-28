# Stage 3 of the time-growth repair: the gates on the repaired state

Model: Opus. Order of 12-28 (user's date). Measured on 2026-12-27 (UTC) at commit `58060cbf`, code as of `5df91d7b`. No code was changed.

"Before" is the acceptance run on `577588e3` (`stage3-acceptance.md`). Five engine changes lie between: the liens (`67cc7119`), the bond scans (`e8105c83`), the hiring check (`89c85dea`), the lot join (`fd24794d`), and the investment of a town's family beside a richer investor (`6ed02d75`).

**In short**

- The ten years ran through: 820 s for 520 weeks (before: 930 s), worst week 10.8 s (before: 17.5 s). No panic, no refused save.
- **G1 to G6 are inside.** The two that were over are inside now: G2 1.67 → 1.25, G5 1.508 → 1.35.
- **G7: one system is over, the hiring survey for each facility, 1.54 against 1.5** (before 1.61). For each shelf lot it is 0.65. All other repaired systems are inside.
- **Year 10 is not the slowest year.** The gates compare year 2 with year 10 only. The opening weeks of years 4 to 6 are at 1.61 to 1.68 times year 2, and fall after that. A gate on the worst year would have G2 over. See "The years between".
- Three openings ran twice (before: seven), all because of the company tax.
- Seed 2, three years: no growth that seed 1 does not show.
- Worse than before: auctions. 419 are open after year 10 and 286 of them at the floor (before: 280 and 152).
- G8 is passed: seed 2 below, and the five-year health run without a failed check in `health-5y-2.md` (made after this run).

## How it was measured

- The same as before: `data/fullscale`, release profile, no `testing`, `probe` on, `FES_WORKERS=1`, one run after the other, nothing else running. The one change to the driver: it also writes the memory peak after each week, outside the timed span.

| Run | Tree | Seed | Weeks | Turns | Seconds |
|---|---|---|---|---|---:|
| Ten years | `58060cbf` | 1 | 520 | 20 to 539 | 820 |
| Reference | `633a6e8d` (stage 0) | 1 | 156 | 20 to 175 | 327 |
| Seed 2 | `58060cbf` | 2 | 156 | 20 to 175 | 176 |

- The reference gives the same world hashes as before, at the start and after years 1, 2 and 3.
- **Seconds of "before" are for information**: the container was restarted since. The same reference took 307 s then and 327 s now, so this machine was not faster today.
- **Noise inside the run:** `finish:stats` does the same work for each journal record in every year, yet took from 0.066 to 0.085 s for a million. Year 2 stands at 0.082, year 10 at 0.075: year 2 was measured in a slow stretch, which makes the factors look about 9 % better than they are. Taken out, G1 would be about 1.13, G2 1.36, G3 1.31 and 1.47, and the hiring survey for each facility 1.68: the same results. **Two parts of G7 would stand at the limit or over it:** the opening of the quarter 1.56 for each group and `credit/keep_facilities_in_cash` 1.50 for each facility. This is a rough gauge, not a measurement.

## The gates

| Gate | Year 2 | Year 10 | Factor | Limit | Result | Before: year 2, year 10, factor |
|---|---|---|---|---|---|---|
| G1 median ordinary week | 0.87 s | 0.91 s | 1.04 | 1.5 | inside | 0.80, 1.06, 1.34 |
| G2 median opening week | 5.58 s | 6.96 s | 1.25 | 1.5 | inside | 7.51, 12.55, 1.67 **over** |
| G3 95th percentile | 5.44 s | 6.55 s | 1.20 | 2 | inside | 6.50, 12.44, 1.91 |
| G3 worst week | 6.01 s | 8.12 s | 1.35 | 2 | inside | 9.77, 14.56, 1.49 |
| G5 peak memory | 1,270 MiB | 1,716 MiB | 1.35 | 1.5 | inside | 1,319, 1,988, 1.508 **over** |
| G6 save without the archive | 322.3 MB | 409.1 MB | 1.27 | 1.5 | inside | 331.2, 424.7, 1.28 |

| Gate | Reference, years 1 to 3 | This tree, years 1 to 3 | Factor | Limit | Result | Before |
|---|---|---|---|---|---|---|
| G4 mean week | 2.096 s | 1.396 s | 0.67 | 1.02 | inside | 1.967, 1.506, 0.77 |
| G4 worst week | 27.84 s (turn 156) | 8.68 s (turn 169) | 0.31 | 1.05 | inside | 20.18, 9.99, 0.50 |

G4 needed no repeat, since both figures are inside. The journal archive, judged apart, goes from 20.3 to 22.0 MB.

### G7: time per unit

The count is the one named before. "For each unit" is the factor of the seconds divided by the growth of the count.

| Repaired system | Seconds, year 2 → 10 | Factor | Count | Growth | For each unit | Result | Before, for each unit |
|---|---|---:|---|---:|---:|---|---:|
| Hiring survey | 6.9 → 11.1 | 1.62 | facilities | 1.05 | 1.54 | **over** | 1.61 **over** |
| the same | | | shelf lots | 2.49 | 0.65 | inside | 0.88 |
| `agents.facility_remote_sale` | 5.6 → 6.8 | 1.22 | facilities | 1.05 | 1.16 | inside | 1.23 |
| `agents.banks` | 0.37 → 0.40 | 1.07 | NPC loans | 1.19 | 0.89 | inside | 1.21 |
| `economy.mining_rights` | 0.00 → 0.11 | – | facilities | 1.05 | – | see below | – |
| Opening of the quarter | 3.7 → 5.3 | 1.43 | groups | 1.00 | 1.43 | inside | 1.99 |
| `agents.defense` | 0.30 → 0.36 | 1.20 | groups | 1.00 | 1.20 | inside | 3.25 |
| `credit/keep_facilities_in_cash` | 2.7 → 3.9 | 1.45 | facilities | 1.05 | 1.38 | inside | 1.94 |

- The baseline names no count for `agents.defense`. Groups do not grow, so they are the strictest choice.
- `economy.mining_rights` took 0.3 s in the whole run. A factor on nearly nothing says nothing.
- `finish:join_lots`, where the lot join lives, takes 0.38 to 0.54 s a year.

Other parts, year 2 → 10: `agents.credit` 3.4 → 4.7 s, for each NPC loan 1.17 (before 1.73); `economy.pricing` 7.5 → 8.8 s, for each cell read 1.24 (1.63); `agents.production` 3.7 → 4.4 s, for each facility 1.11 (1.39); `agents.merchants` 14.3 → 17.2 s, for each row stepped 1.19 (1.42), for each merchant 3.93 (4.56); `finish:stats` 11.0 → 10.6 s, for each record 0.92 (1.12).

## The years between

Each year divided by year 2. This is not a gate; it is what the gates do not see.

| Year | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Median ordinary week | 1.13 | 0.86 | 1.14 | 1.11 | 1.13 | 0.88 | 0.95 | 1.04 |
| **Median opening week** | 1.34 | **1.68** | **1.61** | **1.65** | 1.50 | 1.40 | 1.36 | 1.25 |
| – before | 1.11 | 1.29 | 1.34 | 1.32 | 1.31 | 1.51 | 1.37 | 1.67 |
| 95th percentile | 1.23 | 1.67 | 1.54 | 1.47 | 1.50 | 1.43 | 1.35 | 1.20 |
| Worst week | 1.44 | 1.80 | 1.67 | 1.79 | 1.72 | 1.54 | 1.58 | 1.35 |
| Peak memory | 1.04 | 1.26 | 1.22 | 1.30 | 1.28 | 1.41 | 1.35 | 1.35 |
| **Hiring survey for each facility** | 1.55 | **2.21** | **2.29** | 1.91 | 2.09 | 1.91 | 2.18 | 1.54 |

- In seconds the median opening week is not slower than before in any year (year 4: 9.4 against 9.7 s, year 6: 9.2 against 9.9 s, year 10: 7.0 against 12.6 s). The factor is higher because year 2 itself became 1.9 s faster.
- The four openings of year 4 took 35.8 s, those of year 2 21.1 s. 8.5 s of the difference are the hiring survey, 3.5 s the opening of the quarter (one second pass is in it), 2.6 s the remote sale.
- The survey takes 15 to 16 s in years 4, 5 and 9 and 11.1 s in year 10. It looked at 3.7 to 4.5 million destinations in years 5 to 9 and at 3.2 million in year 10. Why year 10 has fewer was not looked at, so I would not take 1.54 as a figure that holds after year 10.

## The openings that ran twice

Three of 40, at turns 221, 325 and 403 (before: 221, 273, 325, 377, 481, 494 and 533). None in years 9 and 10.

| Turn | Year | Employer | Hires payable, all employers | Refused hire, price | Its coins at the check | After the company tax | Why |
|---|---|---|---:|---|---:|---:|---|
| 221 | 4 | 2877 | 10 | row 194, 10,000 | 79,321 | 0 | company tax |
| 325 | 6 | 2438 | 17 | row 544, 50,000 | 100,000 | 0 | company tax |
| 325 | 6 | 2893 | 17 | row 187, 10,000 | 100,000 | 0 | company tax |
| 325 | 6 | 3369 | 17 | row 3605, 10,000 | 100,000 | 0 | company tax |
| 403 | 8 | 3053 | 14 | row 1230, 10,000 | 39,520 | 0 | company tax |

- All five are private enterprises (kind 3) with one hire each. The tax is taken after the check and before the payment, and it took every coin. This is the case left open in `stage3-findings.md`, point 1.
- **No hire was counted twice any more**: the repair of the check works in this world too.
- One second pass costs 1.7 to 2.4 s: the restore 0.9 to 1.3 s and the second run of the opening 0.8 to 1.1 s.
- Found by replaying from the saves of years 3, 5 and 7 with print lines in a copy outside the repository. The replays end years 4, 6 and 8 with the world hashes of the run.

## Memory

The peak of a year, and the week in which it was reached.

| Year | Peak MiB | Turn | Week | Before |
|---|---:|---:|---|---:|
| 1 | 1,213 | 65 | opening | 1,299 |
| 2 | 1,270 | 117 | opening | 1,319 |
| 3 | 1,322 | 169 | opening | 1,379 |
| 4 | 1,597 | 221 | opening, ran twice | 1,573 |
| 5 | 1,544 | 273 | opening | 1,617 |
| 6 | 1,645 | 325 | opening, ran twice | 1,688 |
| 7 | 1,630 | 376 | quarter close | 1,767 |
| **8** | **1,794** | **403** | **opening, ran twice** | 1,755 |
| 9 | 1,719 | 480 | quarter close | 1,893 |
| 10 | 1,716 | 506 | quarter close | 1,988 |

- The highest peak of the run is at turn 403, in a second pass; it stands 166 MiB above the highest point of that year before it. In years 4 and 6 the second pass also set the peak.
- **G5 is inside partly because year 10 had no second pass.** With year 8 in its place it would be 1.41, still inside.
- The large lists that the census measures hold 630 MiB in year 2 and 650 MiB in year 10.
- In the save the statistics grow by 110 MB from year 2 to year 10, 70 of them the price evidence, as before.

## The lots on the shelves

At the end of each year, from the saves.

| Year | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Lots | 63,581 | 89,901 | 123,095 | 155,264 | 184,500 | 210,505 | 234,184 | 255,557 | 274,518 | 291,684 | 306,368 |
| – before | 184,844 | 247,399 | 278,840 | 323,429 | 354,185 | 390,894 | 430,192 | 465,764 | 496,929 | 516,958 | 533,263 |
| Added in the year | – | 26,320 | 33,194 | 32,169 | 29,236 | 26,005 | 23,679 | 21,373 | 18,961 | 17,166 | 14,684 |
| Units, million | 6.1 | 8.4 | 9.1 | 9.9 | 10.6 | 11.3 | 11.9 | 12.5 | 13.1 | 13.6 | 14.1 |
| Lots for each pair of shelf and owner | 1.4 | 2.4 | 3.4 | 4.2 | 5.0 | 5.6 | 6.2 | 6.7 | 7.1 | 7.5 | 7.8 |

- 43 % fewer lots after year 10 than before, with the same units (14.10 against 14.14 million).
- **The growth factor from year 2 to 10 is higher, 2.49 against 1.91**, because the early years start much lower. The number added falls every year from year 2 on, but it is not zero after year 10.
- The yearly step at the last opening of each year is gone.

## The level

Seconds per week. Building the world with its prehistory took 102 s more.

| Year | Total s | Before | All mean / worst | Ordinary mean / median / worst | Quarter close mean / worst | Quarter open mean / worst |
|---|---:|---:|---|---|---|---|
| 1 | 63 | 75 | 1.21 / 5.81 (turn 39) | 0.78 / 0.76 / 1.07 | 2.64 / 3.25 | 4.57 / 5.81 |
| 2 | 73 | 78 | 1.41 / 6.01 (turn 104) | 0.89 / 0.87 / 1.20 | 3.21 / 3.57 | 5.28 / 6.01 |
| 3 | 82 | 82 | 1.57 / 8.68 (turn 169) | 0.95 / 0.99 / 1.30 | 2.82 / 3.82 | 7.14 / 8.68 |
| 4 | 83 | 92 | 1.59 / 10.84 (turn 195) | 0.82 / 0.75 / 1.24 | 2.61 / 2.99 | 8.96 / 10.84 |
| 5 | 92 | 91 | 1.77 / 10.01 (turn 247) | 1.00 / 1.00 / 1.59 | 3.33 / 3.77 | 8.75 / 10.01 |
| 6 | 93 | 94 | 1.80 / 10.75 (turn 325) | 0.98 / 0.97 / 1.52 | 3.40 / 3.76 | 9.23 / 10.75 |
| 7 | 88 | 107 | 1.69 / 10.34 (turn 364) | 0.95 / 0.99 / 1.58 | 3.19 / 4.20 | 8.29 / 10.34 |
| 8 | 80 | 101 | 1.53 / 9.23 (turn 403) | 0.83 / 0.77 / 1.21 | 2.58 / 2.93 | 8.12 / 9.23 |
| 9 | 82 | 97 | 1.58 / 9.51 (turn 468) | 0.91 / 0.83 / 1.28 | 2.77 / 3.27 | 7.74 / 9.51 |
| 10 | 84 | 112 | 1.62 / 8.12 (turn 533) | 0.98 / 0.91 / 1.38 | 3.20 / 3.99 | 7.13 / 8.12 |

The ten slowest parts of year 10:

| Part | Year 2, s | Year 10, s | Factor | Share of year 10 | Before, year 10 |
|---|---:|---:|---:|---:|---:|
| `agents.merchants` | 14.3 | 17.2 | 1.20 | 20.3 % | 18.4 |
| Hiring survey `queue_facility_hires` | 6.9 | 11.1 | 1.62 | 13.2 % | 20.9 |
| `finish:stats` | 11.0 | 10.6 | 0.96 | 12.6 % | 10.9 |
| `economy.pricing` | 7.5 | 8.8 | 1.17 | 10.4 % | 12.2 |
| `agents.facility_remote_sale` | 5.6 | 6.8 | 1.22 | 8.1 % | 10.5 |
| `begin:open_quarter` without the capture | 3.7 | 5.3 | 1.43 | 6.3 % | 11.0 |
| `agents.credit` | 3.4 | 4.7 | 1.39 | 5.6 % | 5.9 |
| `agents.production` | 3.7 | 4.4 | 1.16 | 5.2 % | 5.4 |
| `finish:company_tax` | 4.8 | 3.7 | 0.76 | 4.3 % | 3.8 |
| `agents.private_banks` | 2.3 | 2.4 | 1.05 | 2.8 % | 2.1 |

## The yearly counts

At year ends, this run / before. All years are in `census.csv`.

| Count | Year 1 | Year 2 | Year 5 | Year 10 | Growth, 2 to 10 |
|---|---|---|---|---|---:|
| Groups | 5,623 / 5,621 | 5,619 / 5,617 | 5,613 / 5,612 | 5,614 / 5,608 | 1.00 |
| Facilities | 12,273 / 12,253 | 12,423 / 12,412 | 12,643 / 12,630 | 13,036 / 13,016 | 1.05 |
| Merchants | 3,222 / 3,252 | 2,541 / 2,534 | 1,299 / 1,277 | 774 / 792 | 0.30 |
| Cargo lots | 2,498 / 4,198 | 2,456 / 3,699 | 2,734 / 3,350 | 2,640 / 3,471 | 1.07 |
| Unpaid debts | 5,828 / 6,284 | 17,354 / 17,796 | 18,987 / 21,166 | 10,721 / 10,496 | 0.62 |
| NPC loans | 990 / 896 | 985 / 906 | 1,015 / 871 | 1,177 / 986 | 1.19 |
| Bonds not finished | 5,240 / 4,943 | 5,087 / 4,955 | 3,725 / 3,820 | 3,825 / 3,488 | 0.75 |

**Auctions at each year end:**

| Year | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Open | 64 | 104 | 139 | 236 | 170 | 309 | 370 | 388 | 428 | 419 |
| – before | 56 | 82 | 152 | 210 | 97 | 134 | 190 | 236 | 320 | 280 |
| At the floor | 0 | 0 | 5 | 51 | 58 | 95 | 172 | 226 | 254 | 286 |
| – before | 0 | 0 | 11 | 40 | 8 | 20 | 46 | 62 | 128 | 152 |
| More than a year past due | 0 | 0 | 2 | 42 | 56 | 89 | 163 | 216 | 248 | 285 |
| Closed in the year | 480 | 1,005 | 1,007 | 897 | 937 | 770 | 751 | 674 | 701 | 751 |
| Refused: no cash | 30 | 801 | 6,697 | 9,819 | 11,811 | 10,604 | 18,234 | 18,776 | 19,615 | 23,505 |

The auctions that nobody can pay pile up faster than before. They cost little time (`agents.banks`, 0.4 s in year 10). Which of the changes since `577588e3` did it was not looked at; it belongs to the balancing.

One counter grows without a cost I can see: `negotiation_new.calls`, 1,559 in year 2 and 36,298 in year 10 (before: 4,801 and 11,761). It has no timer of its own.

## Seed 2, three years (second half of G8)

52, 61 and 63 s (seed 1: 63, 73 and 82 s). No opening ran twice.

| Year 3 | Seed 2 | Seed 1 |
|---|---:|---:|
| Median ordinary / opening week, s | 0.68 / 5.88 | 0.99 / 7.46 |
| Worst week, s | 6.32 (turn 156) | 8.68 (turn 169) |
| Peak memory, MiB | 1,307 | 1,322 |
| Save without the archive, MB | 333.4 | 332.9 |
| Facilities / merchants | 12,379 / 1,987 | 12,496 / 1,948 |
| Shelf lots | 152,703 | 155,264 |
| Unpaid debts / NPC loans / bonds | 20,794 / 840 / 3,904 | 24,896 / 924 / 3,806 |
| Auctions open / at the floor | 105 / 2 | 139 / 5 |

**No growth that seed 1 does not show.** Every part above 1 s that grows in seed 2 from year 1 to 3 grows as fast or faster in seed 1, but for the opening of the quarter (2.4 → 3.4 s against 3.3 → 3.9 s), `finish:stats` (7.4 → 9.0 s against 9.2 → 9.8 s) and, by little, `finish:company_tax` (3.5 → 3.7 s against 4.3 → 4.4 s); all three stay below seed 1 in seconds. Two small counts rise only in seed 2 within these years: the calls of `negotiation_new` (5,646 to 15,396) and the postings in foreign coins (165 to 253). Seed 1 reaches both levels later, from year 9 and year 4.

## What stopped or distorted a run

- Nothing stopped one. All three ended with exit code 0. All 19 saves were loaded again and gave the same turn and hash.
- The reference's worst week was 27.8 s, before 20.2 s, with the same code and the same world. That is the machine; G4 would be inside with the older figure as well.
- The game build has no self-checks, so none could fail here. They are the health run's part.

## Not run and not checked

- The 30-year run: it needs the user's yes.
- Every gate stands on one run.
- Why the openings of years 4 to 6 are the slowest, why the hiring survey sees fewer destinations in year 10, and why more auctions stay unsold.
- Whether the hiring survey stays inside after year 10.
- More than one worker, any test, fmt, clippy: no code changed.

## Raw files

In `stage3-gates-2/`, in the layout of `stage3-acceptance/`. No prefix: the ten years; `reference-`: the stage 0 tree; `seed2-`: the second seed. `weeks.csv` and `seed2-weeks.csv` have a new last column, `year_peak_kb`, the highest memory of the year so far. New: `openings-run-twice.csv`.
