# Time growth repair: plan

> Stage level. Stages 0, 1 and 3 can be carried out from this document. The task list of stage 2 is written when stage 1 has produced its table, because the order of the repairs is taken from that table.

**Goal:** a week of the game costs by the size of the living world, not by its age, so that a 10-year run of the large set is practical and the balancing runs can be made.

**Approach:** measure the growth per year inside one run of the game build, rank systems and saved sections by growth, repair by kind, accept under ratios taken inside one run.

**Sources:** decision log, entries of 12-25 and 12-26 (`Docs/superpowers/research/2026-12-23-decisions-and-patch-log.md`); the bench report `.superpowers/sdd/m3-after/bench-and-fixtures.md` on `claude/eager-planck-4wbhpn`; the long-run tool `engine/fes-sim/tests/long_run_report.rs` on `claude/relaxed-rubin-2zlkts`.

## Decided by the user, not open in this plan

- Speed work comes before balancing (12-26).
- The 30-year run is cut at 10 years and is made again once, after the repairs are joined (12-25).
- Tests are gates for technical faults and are checked mechanically. No gate pins recorded numbers of the economy (12-22).
- Results stay deterministic: fixed point, fixed order, no float, equal with one and with several workers.
- No rule and no value of an approved plan changes in this work. A repair that needs one stops and goes to the user.
- Builders are Claude sessions on Opus or cheaper. The opposite side reviews each unit.

## Evidence

Large set ("fullscale"), seed 1.

| What | Figures | Where from |
|---|---|---|
| Level, game build, one worker, 52 weeks, `2767a2f6` | mean 4.77 s, worst 25.7 s | bench report |
| The same after `57d17208` and `ba38bc4b` | mean 1.84 s, worst 10.5 s; ordinary week 1.08 s, quarter close 2.6 s, quarter opening 9.4 s | bench report |
| Last recorded level, 12-18 | mean 0.72 s (another program and container) | bench report |
| Ordinary week, long run | 12.9 s (week 6), 18.9 s (week 97), 34.7 s (week 234), 38.9 s (week 266) | long-run tool, `W` lines |
| Opening week of a quarter, long run | 110 s to 260 s in years 1 and 2 | `W` lines |
| `agents.banks` | 0.06 s (week 6) to 1.95 s (week 97) | `T` lines |
| `agents.labor` | 1.6 s to 3.5 s, same weeks | `T` lines |
| `agents.facility_remote_sale`, opening weeks | 18.8 s (week 7), 26.7 s (20), 28.4 s (46), 51.9 s (85), 88.2 s (98) | `T` lines |
| `agents.contracts`, opening weeks | 75 s (week 33), 60.6 s (week 85), under 0.2 s in the others | `T` lines |
| Saved sections at week 104 | `stats.history` 369 MB, `agents.contracts` 78 MB, `economy.markets` 48 MB | `B` lines |
| Peak memory | 3.19 GB (week 52), 3.51 (104), 3.70 (156), 4.09 (208), 4.35 (260) | tool |

The long run is built with the features `testing,scenario`, runs four whole-world checks of the tool every week, uses three workers and is on the tree before `57d17208` and `ba38bc4b`. Its seconds are therefore not the game's: in the bench the build with `testing` had a mean of 17.7 s where the game build had 4.8 s. The listed systems add up to about half of an ordinary week of the long run; the other half is outside the systems (turn opening, event dispatch, turn end, the feature's self-checks, the tool's checks) and is not split yet.

Read in code: `JournalArchive.periods` (`engine/fes-sim/src/stats/save/journal_archive.rs`) gets one encoded period at each quarter close and no code removes one. About 46 MB a quarter in the large set.

## Principles

1. **Cost follows the living world.** A week's time and the size of a save may grow only as fast as a named count of the living world grows (groups, facilities, merchants, lots, open contracts, accounts, routes). Growth with the mere age of the world is a fault.
2. **Three numbers are kept apart:** the level of the game build, the growth with age, and the overhead of the checking builds. A figure is never quoted without saying which build produced it.
3. **Order by growth.** Repairs are ordered by growth per year, not by seconds today. A part that is slow but flat is a matter of the level and comes after the parts that grow.

## Stage 0: join what exists

- Speed repairs `57d17208` (a company's shelves are read from its own cells) and `ba38bc4b` (the quotes of one shelf are shared between its lots).
- The bond offer list repair and the refresh of `live_route_origins` (Hex trails session, not pushed yet), with the repairs of the long tests.
- The golden records made again on the merged tree (`bd478c68`) and the tool correction `d91f7c73`.
- Check: an independent review of each unit, then the full default suite once on the joined tree. The records are made again only if a world hash moved.

## Stage 1: the growth table (no engine change)

From the 10-year run that is going on now (cut at week 520), per year: an ordinary week, an opening week, the time of each system, the size of each saved section, peak memory.

Added to the tool for the next run:

- the time outside the systems, split into turn opening, event dispatch, turn end and the tool's own checks;
- the counts of the living world each year: groups, facilities, merchants, lots, open contracts, bank accounts and loans, routes;
- one 3-year run of the game build (no `testing`; the tool's checks once a quarter) on the joined tree, to get the overhead factor of the checking build.

Result: one table that ranks every system and every saved section by year N over year 1, with the living count each of them should follow. A part whose growth is faster than its count is a repair of stage 2.

## Stage 2: repairs by kind, in the order of the table

| Kind | What it is | Known candidates |
|---|---|---|
| K1 | State that piles up | the journal archive; whatever else the `B` lines show growing without a living count |
| K2 | Work that walks the whole world once for each item | `agents.banks`, `agents.contracts` in opening weeks, `agents.labor` (as `collect_shelves` did) |
| K3 | Quotes that scale with lots times routes | `agents.facility_remote_sale`, the hiring survey `queue_facility_hires` |
| K4 | The level that came with the map | 88 routes where the old map had 54; whether the trails are the cause is not measured |

Each repair is one unit with its own review. Conditions for a unit:

- Results unchanged: the world hash of the five recorded runs and of the bench is equal before and after, with one and with four workers. The exception is the retention of K1, which changes the save and needs a new save version and new records.
- An index that is derived and not saved is rebuilt at load. Check: save, load and play on equals playing on, with the stale checks of the feature `testing`.
- A value that is reused (a memo) is compared with a fresh one under the feature `testing`, as `ba38bc4b` does.

## Stage 3: acceptance

One 10-year run of the game build, large set, seed 1, on the repaired tree. All ratios are taken inside this one run on one machine, so no recorded second is pinned.

- G1: the median ordinary week of year 10 is at most 1.5 times that of year 1.
- G2: the median opening week of year 10 is at most 1.5 times that of year 1.
- G3: peak memory in year 10 is at most 1.5 times that of year 1.
- G4: the save at the end of year 10 is at most twice the save at the end of year 1, the retained window of K1 apart.
- A factor may be exceeded only by the factor by which a named living count grew in the same run.
- G5: no failed check in the companion run with checks.

The gate is run by hand at a join, as the other long runs are; it is not part of the default suite. After it passes, the 30-year run is made once.

## Open for the user

- **Retention of the transaction detail of a quarter** in the journal archive. The statistics design of 12-08 asks for at least 10 years of yearly history of the aggregates and leaves the length to the builder; it is silent on the detail. Asked with the 10-year report and with the list of what reads an old period.
- **The level after the growth is gone.** Rule 16 of the agent rules names a mean of 0.7 s and a worst turn of 1 s; today's level is above both after the two repairs. Whether rule 16 stands as the target is the user's.

## Risks the planner sees

- A shared quote or a derived index that goes stale changes results without a crash. Guard: the comparisons under `testing`, and the hash checks of each unit.
- A derived index that is not saved can differ after a load. Guard: the save, load, play-on check.
- Dropping old quarters from the archive can break an audit, a fraud discovery or the reading of an old save. Not looked at yet.
- A ratio gate can pass while the level is bad. The level is tracked apart (principle 2).
- The long-run figures come from a checking build on the tree before two repairs; a part may look like growth that is only the cost of a check. Stage 1 splits this before any repair is ordered.
