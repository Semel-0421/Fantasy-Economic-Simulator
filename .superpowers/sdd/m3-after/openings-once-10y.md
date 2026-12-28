# Ten years on the large set with the repairs of the openings that run twice

Model: Opus. Order of 12-28 (user's date). Measured on 2026-12-28 (UTC) at `b32ac513`: the engine of `stage3-gates-3.md` (`e0fb9dc9`) with the repairs A and B and nothing else. One run, seed 1, 520 weeks, turns 20 to 539. No code was changed.

"Before" and the figures in brackets are the ten-year run of `stage3-gates-3.md`. "30-year run" is the first ten years of `stage3-30y.md`, the same code as "before".

## In short

- **No opening ran more than once**: 0 of 40, before 3 (turns 221, 325, 403).
- **The world is the same.** All year-end hashes are equal.
- **Peak memory in year 10: 1,537 MiB, 1.21 times year 2** (1,716 MiB, 1.35). The highest year is now year 10; before it was year 8 with 1,838 MiB.
- G1 to G7 are all inside. The ten years took 584 s (633 s), the worst week 5.5 s (7.1 s).
- Years without a second pass need less memory too, by about 200 MiB: the process used to keep memory after each restore.
- **The check of hires did not get slower, and the kept copy of the journal shows no cost in memory.**
- Closest to its limit is `credit/keep_facilities_in_cash`: 1.46 against 1.5 (1.42). The repairs do not touch it.
- The two figures that were over their limits lay at years 20 and 30. This run does not reach them.

## How it was measured

As before: `data/fullscale`, release profile, no `testing`, `probe` on, `FES_WORKERS=1`, nothing else running. The driver is unchanged; only the paths to the engine in its `Cargo.toml` point to the new tree. Building the world with its prehistory took 85 s more.

### The noise

All three runs computed the same world, so every part the repairs do not touch did the same work three times.

| Year | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | All |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Untouched parts, now / before | 1.03 | 0.86 | 0.92 | 0.99 | 0.93 | 1.13 | 0.75 | 0.87 | 1.12 | 0.84 | 0.93 |
| Untouched parts, now / 30-year run | 0.94 | 0.89 | 0.90 | 0.77 | 0.77 | 0.80 | 0.86 | 0.89 | 0.87 | 0.94 | 0.86 |
| `finish:stats`, µs for each record, now | 0.056 | 0.058 | 0.059 | 0.063 | 0.060 | 0.063 | 0.062 | 0.062 | 0.061 | 0.061 | |
| – before | 0.055 | 0.073 | 0.067 | 0.066 | 0.064 | 0.058 | 0.082 | 0.079 | 0.058 | 0.079 | |

- "Untouched" is everything but the opening of the quarter and its capture.
- The machine was 7 % faster than before and 14 % faster than in the 30-year run. Of the 49 s saved against before, about 43 s are the untouched parts.
- **This was the steadiest of the three runs.** `finish:stats` for each record took 1.05 times as long in year 10 as in year 2 (1.09).
- One ordinary or closing week took between 0.49 and 1.48 times as long as before, at the median 1.02 times.

## 1. The gates

| Gate | Year 2 | Year 10 | Factor | Limit | Result | Before: year 2, year 10, factor |
|---|---|---|---|---|---|---|
| G1 median ordinary week | 0.69 s | 0.80 s | 1.15 | 1.5 | inside | (0.72, 0.95, 1.32) |
| G2 median opening week | 3.64 s | 4.31 s | 1.18 | 1.5 | inside | (4.07, 4.76, 1.17) |
| G3 95th percentile | 3.49 s | 4.27 s | 1.22 | 2 | inside | (3.73, 4.28, 1.15) |
| G3 worst week | 3.83 s | 4.37 s | 1.14 | 2 | inside | (5.55, 6.99, 1.26) |
| **G5 peak memory** | 1,274 MiB | 1,537 MiB | **1.21** | 1.5 | inside | (1,275, 1,716, 1.35) |
| G6 save without the archive | 322.3 MB | 409.1 MB | 1.27 | 1.5 | inside | (322.3, 409.1, 1.27) |

| Gate | Reference, years 1 to 3 | This tree, years 1 to 3 | Factor | Limit | Result | Before |
|---|---|---|---|---|---|---|
| G4 mean week | 1.822 s | 1.015 s | 0.56 | 1.02 | inside | (1.822, 1.097, 0.60) |
| G4 worst week | 18.52 s (turn 156) | 3.90 s (turn 156) | 0.21 | 1.05 | inside | (18.52, 5.69, 0.31) |

The reference of G4 is `stage3-gates-3/reference-*`. **It was measured on another day** (2026-12-27), so the machine's speed is part of these two factors.

### G7: time per unit

| Repaired system | Seconds, year 2 → 10 | Factor | Count | Growth | For each unit | Result | Before |
|---|---|---:|---|---:|---:|---|---:|
| **Hiring survey** | 2.3 → 3.4 (2.7 → 4.1) | 1.49 | facilities | 1.05 | **1.42** | inside | (1.43) |
| the same | | | shelf lots | 2.49 | 0.60 | inside | (0.60) |
| `agents.facility_remote_sale` | 4.9 → 5.3 (5.5 → 6.3) | 1.06 | facilities | 1.05 | 1.01 | inside | (1.10) |
| the same | | | shelf lots | 2.49 | 0.43 | inside | (0.46) |
| `agents.banks` | 0.28 → 0.32 (0.35 → 0.40) | 1.14 | NPC loans | 1.19 | 0.95 | inside | (0.96) |
| `economy.mining_rights` | 0.00 → 0.10 (0.00 → 0.12) | – | facilities | 1.05 | – | nearly nothing | – |
| Opening of the quarter | 3.1 → 3.9 (3.6 → 4.5) | 1.24 | groups | 1.00 | 1.24 | inside | (1.24) |
| `agents.defense` | 0.25 → 0.33 (0.27 → 0.35) | 1.33 | groups | 1.00 | 1.33 | inside | (1.28) |
| **`credit/keep_facilities_in_cash`** | 2.0 → 3.0 (2.6 → 3.8) | 1.54 | facilities | 1.05 | **1.46** | inside | (1.42) |

The same work has now been measured three times. Taking the fastest of the three runs for each week leaves the least noise:

| For each unit, year 10 over year 2 | This run | Before | 30-year run | Fastest of three |
|---|---:|---:|---:|---:|
| Hiring survey, facilities | 1.42 | 1.43 | 1.07 | **1.32** |
| `credit/keep_facilities_in_cash`, facilities | 1.46 | 1.42 | 1.36 | **1.47** |
| Opening of the quarter, groups | 1.24 | 1.24 | 1.13 | 1.19 |
| `agents.defense`, groups | 1.33 | 1.28 | 1.15 | 1.27 |
| `agents.facility_remote_sale`, facilities | 1.01 | 1.10 | 1.00 | 1.05 |
| `agents.banks`, NPC loans | 0.95 | 0.96 | 0.88 | 0.91 |

`keep_facilities_in_cash` thus stands close to its limit by its own growth, not by chance. In the fastest of three it stays level from year 7 on (1.48, 1.49, 1.48, 1.47), and the 30-year run had 1.20 and 1.08 at years 20 and 30.

## 2. The openings of the quarter

**None of the 40 ran more than once**, so there is nothing to trace. `openings-once-10y/openings-run-twice.csv` holds only its header.

| | Turn 221 | Turn 325 | Turn 403 |
|---|---:|---:|---:|
| Passes, now (before) | 1 (2) | 1 (2) | 1 (2) |
| Whole week, s: now | 3.80 | 3.85 | 4.25 |
| – before / 30-year run | 7.07 / 7.21 | 4.86 / 7.54 | 4.92 / 7.59 |
| Opening of the quarter with its captures, s: now | 1.12 | 1.09 | 1.15 |
| – before / 30-year run | 3.51 / 3.99 | 2.31 / 3.91 | 2.24 / 3.88 |
| – of this the restore, before / 30-year run | 1.23 / 1.43 | 0.91 / 1.30 | 0.87 / 1.31 |
| Peak memory, MiB: now | **1,349** | at most 1,391 | at most 1,470 |
| – before / 30-year run | 1,688 / 1,674 | 1,780 / 1,782 | 1,838 / 1,851 |

- The driver reads the highest memory since the start of the year. At turn 221 the opening raised it, so 1,349 is its own peak. At 325 and 403 it did not: the figure is an upper bound, and **the exact peak of these two is not measured**.
- For comparison: the replays of the repair gave 1,304 MiB at turn 221. They start from a save, so their process is smaller.
- All counters of all weeks are equal to the run before but at these three turns, where the work of the second pass is missing.

## 3. Memory and the opening, year by year

Peak memory in MiB, and against year 2:

| Year | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Now** | 1,217 | 1,274 | 1,304 | 1,349 | 1,364 | 1,391 | 1,432 | 1,477 | 1,503 | 1,537 |
| Before | 1,211 | 1,275 | 1,299 | 1,688 | 1,546 | 1,780 | 1,666 | 1,838 | 1,720 | 1,716 |
| 30-year run | 1,216 | 1,276 | 1,304 | 1,674 | 1,521 | 1,782 | 1,634 | 1,851 | 1,720 | 1,717 |
| **Now, against year 2** | 0.96 | 1.00 | 1.02 | 1.06 | 1.07 | 1.09 | 1.12 | 1.16 | 1.18 | **1.21** |
| Before | 0.95 | 1.00 | 1.02 | 1.32 | 1.21 | 1.40 | 1.31 | 1.44 | 1.35 | 1.35 |
| 30-year run | 0.95 | 1.00 | 1.02 | 1.31 | 1.19 | 1.40 | 1.28 | 1.45 | 1.35 | 1.35 |

The peak falls in an opening in years 1 to 5 (turns 65, 117, 169, 221, 273) and in the last quarter close from year 6 on (324, 376, 428, 480, 532).

**Years without a second pass are lower too**, by 179 to 234 MiB in years 5, 7, 9 and 10. Memory of the process at the year end, MiB:

| Year | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Now | 936 | 989 | 1,029 | 1,063 | 1,097 | 1,141 | 1,168 | 1,206 | 1,237 | 1,266 |
| Before | 930 | 989 | 1,024 | 1,194 | 1,277 | 1,298 | 1,363 | 1,439 | 1,417 | 1,444 |
| 30-year run | 935 | 990 | 1,030 | 1,159 | 1,242 | 1,265 | 1,331 | 1,442 | 1,418 | 1,443 |

The three runs go together until the first restore at turn 221. From there the old runs hold 96 to 236 MiB more, though their lists have no more room (section 5). So this was memory that the process kept after a restore. I conclude it from the comparison; I did not trace the allocator. It may also be the memory that `stage3-gates-3.md` could not explain; that is not shown.

Opening of the quarter for each group, without the captures:

| Year | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Seconds, now | 2.7 | 3.1 | 3.4 | 4.1 | 3.5 | 4.2 | 3.6 | 3.8 | 3.8 | 3.9 |
| Seconds, before | 2.5 | 3.6 | 3.9 | 6.0 | 3.7 | 4.5 | 4.5 | 5.7 | 3.3 | 4.5 |
| Seconds, 30-year run | 2.7 | 3.7 | 3.8 | 8.3 | 6.3 | 7.5 | 5.2 | 7.2 | 4.7 | 4.2 |
| **For each group, now, against year 2** | 0.85 | 1.00 | 1.07 | 1.31 | 1.13 | 1.34 | 1.15 | 1.23 | 1.20 | **1.24** |
| Before | 0.68 | 1.00 | 1.07 | **1.65** | 1.01 | 1.25 | 1.22 | **1.57** | 0.89 | 1.24 |
| 30-year run | 0.74 | 1.00 | 1.03 | **2.23** | **1.70** | **2.00** | 1.39 | **1.93** | 1.27 | 1.13 |

Bold in the lines of the years: over 1.5. No year is over it now.

## 4. The world

| Year end | Hash | Equal |
|---|---|---|
| 0 | 13642223095274752054 | yes |
| 1 | 1433451817622945732 | yes |
| 2 | 12027270582277286584 | yes |
| 3 | 9630434508771905457 | yes |
| 4 | 17497887933246046172 | yes |
| 5 | 17601908640859441951 | yes |
| 6 | 13671497135609906576 | yes |
| 7 | 10081131319320353814 | yes |
| 8 | 6436961609877573059 | yes |
| 9 | 4439838751803486095 | yes |
| 10 | 13637332103378478879 | yes |

**No first turn that differs.** Hashes are taken at the year ends only. All 11 saves were loaded again and gave the same turn and hash. The size of every section of every save and the counts of auctions and lots, read from the new saves, are equal as well.

## 5. What moved the other way

### The two questions of the order

**Did the check of hires get slower? No.** `open_quarter/prepare_hires`, the 37 openings that never ran twice:

| | Now | Before | 30-year run |
|---|---:|---:|---:|
| Sum, s | 0.276 | 0.295 | 0.321 |
| Median of one opening, ms | 7.9 | 8.1 | 8.2 |

Against the untouched parts of the same weeks it stands at 0.98 of before and 1.06 of the 30-year run. The two old runs, with one code, differ by 1.08 in the same measure.

**Does the kept copy of the journal cost memory? Nothing that can be seen.** Clean openings for this are those before turn 221, where no run had restored yet. In 11 of them the opening set the year's peak in all three runs:

| Difference of the peak, MiB | Mean | Median | Range |
|---|---:|---:|---|
| Now less before | +2.3 | +1.7 | −4.6 to +9.4 |
| Now less the 30-year run | +0.6 | −0.5 | −4.5 to +15.9 |
| Before less the 30-year run (one code) | −1.7 | −1.3 | −5.2 to +6.5 |

- The journal is nearly empty at an opening. The copies of all captures of one opening hold 8 to 78 KB as a save writes them; 363 and 971 KB in the first two openings (turns 26 and 39), with 41 and 77 closings. The old point copied the same bytes. The size of the new copy in memory is not measured.
- From turn 221 on every opening is lower than before, for the reason in section 3.

### Everything that is worse than before

| Figure | Now | Before | 30-year run | Beyond the noise? |
|---|---:|---:|---:|---|
| G2, factor | 1.18 | 1.17 | 0.92 | no; both years are faster in seconds |
| G3 95th percentile, factor | 1.22 | 1.15 | 0.96 | no; both years are faster in seconds |
| `agents.defense` for each group | 1.33 | 1.28 | 1.15 | no |
| `keep_facilities_in_cash` for each facility | 1.46 | 1.42 | 1.36 | no; in seconds 9 % faster than before against the untouched parts |
| Total of years 1, 6 and 9, s | 50, 61, 62 | 48, 55, 56 | 53, 79, 72 | no; the untouched parts of these years took 1.03, 1.13 and 1.12 times as long |
| Slowest week of year 6, s | 5.50 (turn 286) | 4.86 | 7.54 | no; the untouched parts of that week took 4.0 s, before 2.6 s |
| Hiring survey for each facility, years 3, 4, 5, 6, 9 | 1.30, 1.32, 1.28, **1.64**, **1.58** | 1.06, 1.09, 1.09, 1.03, 1.12 | 1.22, 1.46, 1.58, 1.54, 1.47 | no; see below |
| Opening of the quarter for each group, years 5, 6, 9 | 1.13, 1.34, 1.20 | 1.01, 1.25, 0.89 | 1.70, 2.00, 1.27 | no |
| Peak memory of years 1 and 3, MiB | 1,217, 1,304 | 1,211, 1,299 | 1,216, 1,304 | no; equal to the 30-year run |
| Room of the lists at the year end, MiB, year 10 | 660 | 650 | 650 | **yes**, see below |
| `finish:join_lots`, `begin:refresh_sale_currencies`, ten years, s | 4.2, 3.6 | 4.0, 3.4 | 4.4, 3.9 | **perhaps**, see below |

- **The hiring survey** took 31.5 s over the ten years (31.9 s; 40.7 s). Its factors in the middle years look high because year 2 was fast in this run: 2.3 s (2.7 s; 3.1 s). In the fastest of three no year is above 1.35.
- **Parts inside the opening**, the 37 openings, against the untouched parts of the same weeks. The last column is what one code gives when it is measured twice:

| Part | Now / before | Now / 30-year run | Before / 30-year run |
|---|---:|---:|---:|
| Capture of the rollback points | 1.05 | 1.08 | 1.03 |
| `apply_exits` | 1.11 | 0.93 | 0.84 |
| `complete_hires` | 1.15 | 0.94 | 0.82 |
| `pay_out` | 0.97 | 0.96 | 0.99 |
| `settle_continuing_companies` | 1.02 | 1.01 | 1.00 |

- `apply_exits` and `complete_hires` are slower than before but faster than in the 30-year run: noise. **The capture is 5 and 8 % slower against both.** That is little more than the two old runs differ by, and 0.4 s in ten years. I cannot tell it from noise.

### What the noise cannot explain

- **The lists have more room**: 9 to 10 MiB at the year ends from year 5 on, but for year 6. At the ends of years 4 and 6 it is 146 MiB (640 against 494, 648 against 502), nearly all of it in the lists of the journal. A restore used to read the statistics and other sections back, and the lists it rebuilt had just the room they needed. Without a restore they keep the room they once grew to. Entries are the same. It does not show in the process, which is smaller at every one of these year ends.
- **Two parts that walk all shelf lots may have lost a little.** Against the untouched parts, before and after the turn of the first restore:

| | Turns 20–220: against before, 30-year run | Turns 404–539 |
|---|---|---|
| `finish:join_lots` | 1.07, 1.03 | 1.17, 1.10 |
| `begin:refresh_sale_currencies` | 1.10, 1.02 | 1.20, 1.09 |

  A restore also rebuilt the shelf lots in one piece, which may have made them faster to walk. That is a guess. It would be about 0.1 s a year for both together.

No gate, no count and no memory figure of the process got worse beyond the noise.

## 6. What ten years cannot show

- **The two figures over the limits lay at years 20 and 30**: peak memory at 1.63 and 1.65, the opening of the quarter for each group at 2.03 and 2.28, both against 1.5. This run ends at year 10, where neither was over. That the repairs bring them inside is likely, not shown.
- What speaks for it: without the second passes the opening stood at 1.04 and 1.21 in the 30-year run itself. The trial of the diagnosis covered all thirty years in replays without a second pass and had its highest peak at 1,508 MiB. But that was another form of repair A, and each replay started from a save, in a fresh process.
- **Of the 12 openings outside the replayed stretches this run covers two: 325 and 403.** Both run once now. Ten remain that the final code has not seen: 845, 858, 897, 1027, 1053, 1209, 1300, 1313, 1560 and 1573.
- Openings that never ran twice could do so in later years for another reason. `openings-run-twice-repair.md` names one: an employer that first pays for a row that leaves a company. It did not happen in these ten years.
- Peak memory still rises by 16 to 45 MiB a year, now in the last quarter close and not in the opening. Ten years do not show where that ends.

## 7. What distorted the run, and what is not checked

- Nothing stopped the run: exit code 0, no panic. While it ran I read a few small text files; nothing else was running.
- The noise is described above. One run, one seed.
- The peak memory of the openings 325 and 403 is only bounded from above.
- The hashes are those of the year ends. Between them only the counters and the timers were compared.
- The game build has no self-checks and does not check for overflow. The checks of testing builds ran in the package's tests, not here.
- Not run, as ordered: years after the tenth, seed 2, the reference tree, the health run.

## The level

Seconds per week.

| Year | Total s | Before | All mean / worst | Ordinary mean / median / worst | Quarter close mean / worst | Quarter open mean / worst |
|---|---:|---:|---|---|---|---|
| 1 | 50 | 48 | 0.95 / 3.45 (turn 39) | 0.64 / 0.64 / 0.72 | 2.04 / 2.25 | 3.29 / 3.45 |
| 2 | 54 | 63 | 1.04 / 3.83 (turn 104) | 0.70 / 0.69 / 0.98 | 2.30 / 2.47 | 3.59 / 3.83 |
| 3 | 55 | 60 | 1.05 / 3.90 (turn 156) | 0.69 / 0.68 / 0.95 | 2.36 / 2.43 | 3.71 / 3.90 |
| 4 | 59 | 61 | 1.14 / 4.58 (turn 182) | 0.74 / 0.72 / 1.04 | 2.53 / 3.07 | 4.13 / 4.58 |
| 5 | 57 | 61 | 1.09 / 4.27 (turn 260) | 0.74 / 0.71 / 0.99 | 2.32 / 2.46 | 3.81 / 4.27 |
| 6 | 61 | 55 | 1.18 / 5.50 (turn 286) | 0.77 / 0.75 / 1.21 | 2.48 / 2.54 | 4.44 / 5.50 |
| 7 | 61 | 81 | 1.17 / 4.32 (turn 364) | 0.78 / 0.76 / 1.02 | 2.48 / 2.58 | 4.14 / 4.32 |
| 8 | 62 | 73 | 1.20 / 4.77 (turn 416) | 0.80 / 0.79 / 1.06 | 2.48 / 2.53 | 4.28 / 4.77 |
| 9 | 62 | 56 | 1.20 / 4.64 (turn 468) | 0.81 / 0.81 / 1.06 | 2.50 / 2.59 | 4.18 / 4.64 |
| 10 | 63 | 75 | 1.21 / 4.37 (turn 507) | 0.81 / 0.80 / 1.08 | 2.49 / 2.59 | 4.25 / 4.37 |

The ten slowest parts of year 10:

| Part | Year 2, s | Year 10, s | Factor | Share of year 10 | Before, year 10 |
|---|---:|---:|---:|---:|---:|
| `agents.merchants` | 11.2 | 14.2 | 1.27 | 22.6 % | 16.3 |
| `finish:stats` | 7.9 | 8.7 | 1.10 | 13.8 % | 11.2 |
| `economy.pricing` | 6.0 | 7.3 | 1.22 | 11.7 % | 8.6 |
| `agents.facility_remote_sale` | 4.9 | 5.3 | 1.06 | 8.4 % | 6.3 |
| `begin:open_quarter` without the capture | 3.1 | 3.9 | 1.24 | 6.2 % | 4.5 |
| `agents.credit` | 2.5 | 3.7 | 1.48 | 5.9 % | 4.6 |
| `agents.production` | 3.0 | 3.6 | 1.17 | 5.7 % | 4.2 |
| Hiring survey `queue_facility_hires` | 2.3 | 3.4 | 1.49 | 5.5 % | 4.1 |
| `finish:company_tax` | 3.8 | 2.9 | 0.76 | 4.6 % | 3.5 |
| `agents.private_banks` | 1.7 | 1.9 | 1.09 | 3.0 % | 2.4 |

## Raw files

In `openings-once-10y/`, in the layout and with the names of `stage3-gates-3/`, the ten years only. The column `open_quarter/checkpoint_restore` of `weekly-parts-ms.csv` is empty: no restore took place. `sections.csv` and `auctions-and-lots.csv` were made anew and are byte for byte those of the run before.
