# Stage 3 of the time-growth repair: the gates after the hiring survey repair

Model: Opus. Order of 12-28 (user's date). Measured on 2026-12-27 (UTC) at commit `e0fb9dc9`: the hiring survey repair (`fcae03a7`) with the three small things after its review. `rust-port` has joined the same engine code since (`56269125`).

"Before" and the figures in brackets are the run of `stage3-gates-2.md` on `58060cbf`.

**In short**

- **G7 for the hiring survey for each facility, the gate that decides: 1.43 against 1.5, inside** (1.54, over). For each shelf lot it is 0.60 (0.65).
- **The margin is small against the noise.** Parts whose work did not change moved their own factors by 3 to 18 % between the two runs. The sign speaks for the gate: in this run year 10 was measured in a slower stretch than year 2. With that taken out the factor is about 1.32.
- G1 to G6 are inside, and so are all other systems of G7.
- The ten years took 633 s for 520 weeks (820 s), worst week 7.1 s (10.8 s). About 64 s of the 187 s are the machine, not the repair.
- **The hump in the middle years is gone.** The openings of years 4 to 6 are at 0.91 to 0.98 times year 2 (1.61 to 1.68). The highest are now years 7 and 8, at 1.28 and 1.33.
- The world is the same: equal hashes at all year ends of all three runs. So auctions, lots and the three openings that ran twice are the same as before.
- Memory in the three openings that ran twice is 44 to 135 MiB higher than before. Not explained; G5 does not see it.
- G8: seed 2 shows no new growth. The five-year health run was not in this order.

## How it was measured

As before: `data/fullscale`, release profile, no `testing`, `probe` on, `FES_WORKERS=1`, one run after the other, nothing else running. The driver is unchanged.

| Run | Tree | Seed | Weeks | Turns | Seconds | Before |
|---|---|---|---|---|---:|---:|
| Ten years | `e0fb9dc9` | 1 | 520 | 20 to 539 | 633 | 820 |
| Reference | `633a6e8d` (stage 0) | 1 | 156 | 20 to 175 | 284 | 327 |
| Seed 2 | `e0fb9dc9` | 2 | 156 | 20 to 175 | 187 | 176 |

### The noise

Both ten-year runs computed the same world. All counters are equal but for those of the trips that the repair leaves out. So every part that the repair does not touch did the same work twice, and the difference is the machine.

| Year | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | All |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Untouched parts, this run / before | 0.80 | 0.90 | 0.83 | 0.92 | 0.80 | 0.70 | 1.08 | 1.09 | 0.80 | 0.98 | 0.89 |
| `finish:stats`, µs for each record | 0.055 | 0.073 | 0.067 | 0.066 | 0.064 | 0.058 | 0.082 | 0.079 | 0.058 | 0.079 | |

- "Untouched" is everything but the hiring survey, the remote sale and the opening of the quarter.
- **Seconds**: the machine was 11 % faster this time. At the speed of the run before, the ten years would have taken about 710 s.
- **Factors**: all untouched parts together grew 1.16 times from year 2 to 10 now and 1.07 times before. For a single part the two factors differ by 3 to 8 %, for `finish:stats` by 18 %.
- **One week**: the same ordinary or closing week took between 0.52 and 1.96 times as long as in the run before.
- **Years 7, 8 and 10 ran in slow stretches**, year 2 in the middle. `finish:stats` for each record says year 10 was 9 % slower than year 2. Taken out, G1 is about 1.22, G2 1.08, G3 1.06 and 1.16, the hiring survey for each facility 1.32. This is a rough gauge, not a measurement.

## The gates

| Gate | Year 2 | Year 10 | Factor | Limit | Result | Before: year 2, year 10, factor |
|---|---|---|---|---|---|---|
| G1 median ordinary week | 0.72 s | 0.95 s | 1.32 | 1.5 | inside | (0.87, 0.91, 1.04) |
| G2 median opening week | 4.07 s | 4.76 s | 1.17 | 1.5 | inside | (5.58, 6.96, 1.25) |
| G3 95th percentile | 3.73 s | 4.28 s | 1.15 | 2 | inside | (5.44, 6.55, 1.20) |
| G3 worst week | 5.55 s | 6.99 s | 1.26 | 2 | inside | (6.01, 8.12, 1.35) |
| G5 peak memory | 1,275 MiB | 1,716 MiB | 1.35 | 1.5 | inside | (1,270, 1,716, 1.35) |
| G6 save without the archive | 322.3 MB | 409.1 MB | 1.27 | 1.5 | inside | (322.3, 409.1, 1.27) |

| Gate | Reference, years 1 to 3 | This tree, years 1 to 3 | Factor | Limit | Result | Before |
|---|---|---|---|---|---|---|
| G4 mean week | 1.822 s | 1.097 s | 0.60 | 1.02 | inside | (2.096, 1.396, 0.67) |
| G4 worst week | 18.52 s (turn 156) | 5.69 s (turn 169) | 0.31 | 1.05 | inside | (27.84, 8.68, 0.31) |

G1 is higher than before though the repair does not touch ordinary weeks: that is the noise above.

### G7: time per unit

"For each unit" is the factor of the seconds divided by the growth of the count.

| Repaired system | Seconds, year 2 → 10 | Factor | Count | Growth | For each unit | Result | Before |
|---|---|---:|---|---:|---:|---|---:|
| **Hiring survey** | 2.7 → 4.1 (6.9 → 11.1) | 1.50 | facilities | 1.05 | **1.43** | **inside** | (1.54 **over**) |
| the same | | | shelf lots | 2.49 | 0.60 | inside | (0.65) |
| `agents.facility_remote_sale` | 5.5 → 6.3 (5.6 → 6.8) | 1.15 | facilities | 1.05 | 1.10 | inside | (1.16) |
| the same | | | shelf lots | 2.49 | 0.46 | inside | (0.49) |
| `agents.banks` | 0.35 → 0.40 | 1.14 | NPC loans | 1.19 | 0.96 | inside | (0.89) |
| `economy.mining_rights` | 0.00 → 0.12 | – | facilities | 1.05 | – | nearly nothing | – |
| Opening of the quarter | 3.6 → 4.5 (3.7 → 5.3) | 1.24 | groups | 1.00 | 1.24 | inside | (1.43) |
| `agents.defense` | 0.27 → 0.35 | 1.28 | groups | 1.00 | 1.28 | inside | (1.20) |
| `credit/keep_facilities_in_cash` | 2.6 → 3.8 (2.7 → 3.9) | 1.49 | facilities | 1.05 | 1.42 | inside | (1.38) |

**How sure is the 1.43?** It rests on four openings in each of the two years, in seconds:

| | First | Second | Third | Fourth |
|---|---:|---:|---:|---:|
| Year 2 | 0.52 | 0.51 | 0.81 | 0.85 |
| Year 10 | 0.76 | 1.11 | 1.46 | 0.73 |

- The third opening of year 10 (turn 520) fell in a slow stretch: the parts of that week that the repair does not touch took 2.1 s, before 1.7 s.
- From the two fastest openings of each year alone, the factor for each facility is 1.37.
- The survey does grow by more than the count of facilities. It follows the lots, at less than their pace. Lots are still added after year 10, so 1.43 is no upper bound for later years.

## The years between

Each year divided by year 2; "before" in the second line.

| Year | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Median ordinary week | 0.93 | 0.97 | 1.07 | 0.93 | **1.55** | 1.10 | 0.94 | 1.33 |
| – before | 1.13 | 0.86 | 1.14 | 1.11 | 1.13 | 0.88 | 0.95 | 1.04 |
| **Median opening week** | 0.88 | 0.94 | 0.98 | 0.91 | 1.28 | 1.33 | 0.88 | 1.17 |
| – before | 1.34 | 1.68 | 1.61 | 1.65 | 1.50 | 1.40 | 1.36 | 1.25 |
| 95th percentile | 1.02 | 0.92 | 1.04 | 0.94 | 1.17 | 1.32 | 0.90 | 1.15 |
| Worst week | 1.03 | 1.27 | 0.79 | 0.88 | 1.10 | 1.27 | 0.74 | 1.26 |
| Peak memory | 1.02 | 1.32 | 1.21 | 1.40 | 1.31 | 1.44 | 1.35 | 1.35 |
| **Hiring survey for each facility** | 1.06 | 1.09 | 1.09 | 1.03 | 1.47 | 1.41 | 1.12 | 1.43 |
| – before | 1.55 | 2.21 | 2.29 | 1.91 | 2.09 | 1.91 | 2.18 | 1.54 |

- No year would have G2 or the hiring survey over any more.
- The median ordinary week of year 7 is at 1.55. The same weeks were at 1.13 before with the same work, and `finish:stats` for each record was 13 % slower than in year 2: the machine explains at least a part. The gate compares year 10.
- Where the hump went, in seconds for the four openings of year 4 (year 2):

| | This run | Before |
|---|---:|---:|
| All of the opening weeks | 17.8 (16.5) | 35.8 (21.1) |
| Hiring survey | 3.0 (2.7) | 15.4 (6.9) |
| Opening of the quarter | 6.0 (3.6) | 7.2 (3.7) |
| Remote sale | 4.9 (5.5) | 8.2 (5.6) |

- Over the ten years the survey took 32 s (123 s) and the remote sale 53 s (75 s). Untouched parts took 0.89 of their time before.
- The destinations the survey asks are now 74,000 to 195,000 a year, before 1.1 to 4.5 million.

## The openings that ran twice

The same three of 40: turns 221, 325 and 403. The counters of the second passes and the world hashes at the year ends are equal to the run before, so its causes hold: the company tax took every coin of five private enterprises between the check and the payment. `openings-run-twice.csv` is the file of that run; I did not trace them again.

One second pass costs 1.4 to 2.2 s (1.7 to 2.4 s): the restore 0.9 to 1.2 s, the second run of the opening 0.6 to 1.0 s. The opening at turn 221 is the slowest week of the run, 7.1 s.

## Memory

| Year | Peak MiB | Before | Turn | Week |
|---|---:|---:|---:|---|
| 1 | 1,211 | 1,213 | 65 | opening |
| 2 | 1,275 | 1,270 | 117 | opening |
| 3 | 1,299 | 1,322 | 169 | opening |
| **4** | **1,688** | 1,597 | 221 | opening, ran twice |
| 5 | 1,546 | 1,544 | 272 | quarter close |
| **6** | **1,780** | 1,645 | 325 | opening, ran twice |
| 7 | 1,666 | 1,630 | 376 | quarter close |
| **8** | **1,838** | 1,794 | 403 | opening, ran twice |
| 9 | 1,720 | 1,719 | 480 | quarter close |
| 10 | 1,716 | 1,716 | 506 | quarter close |

- **The peaks of the three second passes are 91, 135 and 44 MiB higher than before.** The replays of `hiring-survey-speed.md` showed the same at turn 325.
- After many opening weeks the process also holds 100 to 175 MiB more than before, and after others the same (turns 403, 416, 429, 507, 520). What the census measures is the same, 630 MiB in year 2 and 650 in year 10. This looks like memory that the allocator has not given back, not like a list that stays. I have not proved it.
- With year 8 in place of year 10, G5 would be 1.44 (1.41), still inside.

## The level

Seconds per week. Building the world with its prehistory took 97 s more.

| Year | Total s | Before | All mean / worst | Ordinary mean / median / worst | Quarter close mean / worst | Quarter open mean / worst |
|---|---:|---:|---|---|---|---|
| 1 | 48 | 63 | 0.93 / 3.28 (turn 39) | 0.64 / 0.62 / 1.02 | 2.00 / 2.10 | 3.05 / 3.28 |
| 2 | 63 | 73 | 1.22 / 5.55 (turn 104) | 0.80 / 0.72 / 1.21 | 2.85 / 3.73 | 4.13 / 5.55 |
| 3 | 60 | 82 | 1.15 / 5.69 (turn 169) | 0.76 / 0.67 / 1.47 | 2.62 / 3.81 | 3.99 / 5.69 |
| 4 | 61 | 83 | 1.18 / 7.07 (turn 221) | 0.76 / 0.70 / 1.29 | 2.54 / 3.43 | 4.46 / 7.07 |
| 5 | 61 | 92 | 1.18 / 4.39 (turn 273) | 0.82 / 0.77 / 1.33 | 2.43 / 2.62 | 3.93 / 4.39 |
| 6 | 55 | 93 | 1.06 / 4.86 (turn 325) | 0.69 / 0.66 / 0.95 | 2.28 / 2.34 | 3.87 / 4.86 |
| 7 | 81 | 88 | 1.55 / 6.10 (turn 364) | 1.08 / 1.11 / 1.64 | 3.17 / 4.05 | 5.21 / 6.10 |
| 8 | 73 | 80 | 1.40 / 7.02 (turn 416) | 0.89 / 0.79 / 1.46 | 3.06 / 4.00 | 5.33 / 7.02 |
| 9 | 56 | 82 | 1.07 / 4.09 (turn 481) | 0.71 / 0.67 / 1.05 | 2.42 / 3.07 | 3.64 / 4.09 |
| 10 | 75 | 84 | 1.44 / 6.99 (turn 520) | 0.96 / 0.95 / 1.73 | 3.15 / 4.28 | 5.01 / 6.99 |

The ten slowest parts of year 10:

| Part | Year 2, s | Year 10, s | Factor | Share of year 10 | Before, year 10 |
|---|---:|---:|---:|---:|---:|
| `agents.merchants` | 12.6 | 16.3 | 1.29 | 21.8 % | 17.2 |
| `finish:stats` | 9.8 | 11.2 | 1.14 | 15.0 % | 10.6 |
| `economy.pricing` | 6.9 | 8.6 | 1.25 | 11.5 % | 8.8 |
| `agents.facility_remote_sale` | 5.5 | 6.3 | 1.15 | 8.4 % | 6.8 |
| `agents.credit` | 3.2 | 4.6 | 1.44 | 6.1 % | 4.7 |
| `begin:open_quarter` without the capture | 3.6 | 4.5 | 1.24 | 6.0 % | 5.3 |
| `agents.production` | 3.5 | 4.2 | 1.20 | 5.6 % | 4.4 |
| Hiring survey `queue_facility_hires` | 2.7 | 4.1 | 1.50 | 5.4 % | 11.1 |
| `finish:company_tax` | 4.4 | 3.5 | 0.79 | 4.6 % | 3.7 |
| `agents.private_banks` | 2.1 | 2.4 | 1.12 | 3.2 % | 2.4 |

## Counts that the gates do not see

All equal to the run before, since the world is the same. At each year end:

| Year | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Shelf lots | 89,901 | 123,095 | 155,264 | 184,500 | 210,505 | 234,184 | 255,557 | 274,518 | 291,684 | 306,368 |
| Merchants | 3,222 | 2,541 | 1,948 | 1,518 | 1,299 | 1,151 | 1,028 | 917 | 844 | 774 |
| Auctions open | 64 | 104 | 139 | 236 | 170 | 309 | 370 | 388 | 428 | 419 |
| Auctions at the floor | 0 | 0 | 5 | 51 | 58 | 95 | 172 | 226 | 254 | 286 |
| Auctions more than a year past due | 0 | 0 | 2 | 42 | 56 | 89 | 163 | 216 | 248 | 285 |
| `negotiation_new.calls` in the year | 2,120 | 1,559 | 1,878 | 4,959 | 3,888 | 3,028 | 7,017 | 11,363 | 23,817 | 36,298 |

The merchants still die out, the auctions nobody can pay still pile up, and `negotiation_new.calls` still grows without a timer of its own. The repair neither helps nor hurts them.

## Seed 2, three years (its half of G8)

60, 61 and 66 s (52, 61 and 63 s). No opening ran twice. The world is the same as in the run before.

| Year 3 | Seed 2 | Seed 1 |
|---|---:|---:|
| Median ordinary / opening week, s | 0.90 / 4.22 | 0.67 / 3.58 |
| Worst week, s | 4.89 (turn 143) | 5.69 (turn 169) |
| Peak memory, MiB | 1,299 | 1,299 |
| Hiring survey, years 1, 2 and 3, s | 2.8, 2.6, 2.7 | 2.2, 2.7, 2.9 |

- **No growth that seed 1 does not show.** The counts are those of the run before, where this was settled part by part. In seconds `agents.production`, `finish:company_tax` and `finish:stats` stand above seed 1 in year 3. That year was measured in a slower stretch: `finish:stats` for each record took 14 % longer than in year 3 of seed 1.
- Seed 2 took longer than before although its survey became faster. Its first year ran in a slow stretch: the remote sale of turn 65 took 3.1 s, before 1.3 s.

## What stopped or distorted a run

- Nothing stopped one. All three ended with exit code 0, without a panic. All 19 saves were loaded again and gave the same turn and hash.
- The noise is described above. The game build has no self-checks; they are the health run's part.

## Not run and not checked

- The five-year health run on the repaired code, the 30-year run, and any repair: not in this order. The new checks of testing builds have so far run only in the package's tests, in small worlds.
- A second ten-year run. Every gate stands on one run, and the one that decides has a margin of 5 %.
- Why the second passes need more memory, and whether the hiring survey stays inside after year 10.

## Raw files

In `stage3-gates-3/`, in the layout of `stage3-gates-2/`. No prefix: the ten years; `reference-`: the stage 0 tree; `seed2-`: the second seed. `openings-run-twice.csv` is the file of the run before.
