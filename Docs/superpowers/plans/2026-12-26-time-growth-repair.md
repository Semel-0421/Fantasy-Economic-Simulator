# Time growth repair: plan

> Stage level. Stages 0, 1 and 3 can be carried out from this document. The task list of stage 2 is written when stage 1 has produced its ranking, because the order of the repairs is taken from it.
>
> Two adversarial reviews on 12-26 (Gemini, review pull request 58): the first BLOCKED with six findings, the second PASS with three small ones. Each finding was checked against the code; the result is in the last section. **Work starts on the user's word.**

**Goal:** a week of the game costs by the size of the living world, not by its age, so that a 10-year run of the large set is practical and the balancing runs can be made.

**Approach:** join what exists; run a 10-year baseline of the game build on the joined tree; rank every part by the seconds it adds to that run; repair by kind; accept under a gate measured in one session.

**Sources:** decision log, entries of 12-25 and 12-26 (`Docs/superpowers/research/2026-12-23-decisions-and-patch-log.md`); the bench report `.superpowers/sdd/m3-after/bench-and-fixtures.md` on `claude/eager-planck-4wbhpn`; the long-run tool `engine/fes-sim/tests/long_run_report.rs` on `claude/relaxed-rubin-2zlkts`.

## Decided by the user, not open in this plan

- Speed work comes before balancing (12-26).
- An adversarial review by Gemini comes before the work; after the first round the findings are checked and a second review is asked for (12-26).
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

The long run is built with the features `testing,scenario`, runs four whole-world checks of the tool every week, uses three workers and is on the tree before `57d17208` and `ba38bc4b`. Under `testing` a reused quote is computed again to be compared, so the second repair does not even show there. More than that: under `testing` every hiring checkpoint of a quarter's opening writes the whole statistics section **with all archived quarters** and a copy of the whole world, to compare (`stats/save/rollback.rs` lines 31 to 40, `hiring/checkpoint.rs` line 38); the game build copies neither. So the checking build has a growth with age of its own, in the opening weeks above all, and no constant factor takes it out. These figures show that something grows; how much of it is in the game is **not known**, and they are not the source of the ranking.

Read in code: `JournalArchive.periods` (`engine/fes-sim/src/stats/save/journal_archive.rs`) gets one encoded period at each quarter close and no code removes one. About 46 MB a quarter in the large set.

## Principles

1. **Cost follows the living world.** A week's time, the memory of a running game and the size of a save may grow only as fast as a named count of the living world grows.
   - *Living* is an entry that can still act or be acted on: a lot that holds units, a contract that has not ended, a debt that is not paid, an account with an owner.
   - A count that rises year after year while people, facilities and merchants do not is a fault of its own: finished entries that are not cleared. It is no excuse for cost.
   - History kept for audits and statistics is not living world. It may grow on disk inside its window. It may cost nothing in a week's time, in the memory of a running game or in a save that is written often.
2. **Three numbers are kept apart:** the level of the game build, the growth with age, and the overhead of the checking builds. A figure is never quoted without the build that produced it.
3. **Order by seconds, not by ratios.** Each part is ranked by the seconds it adds to the 10-year baseline. Two lists: *growth*, the seconds above the part's own level of year 2, summed over the run; *level*, the part's flat seconds summed over the run. A part under one percent of the run is left out of both. The growth list is worked first, because growth is what stops long runs; the level list serves rule 16.

## First: finished carriages are cleared (user, 12-26)

The user's word: a fault that is seen in the code is repaired without measuring its time first, and the records are not what is urgent. So the clearing of finished carriages (K2) goes before every stage, on `claude/eager-planck-4wbhpn` on top of the two speed repairs. Its results are checked against the tree before it (every other saved section, the events, every open entry), not against golden records. The records are made again once, after the repairs, and hold up nothing before that. The same goes for any other fault that the code shows plainly; the ranking of stage 1 is for what the code does not show.

**Done (12-26, join `2a7544ec`):** ended carriages, supplies and agencies are cleared at the quarter end; the two speed repairs of stage 0a came in with it. Reviewed by Gemini on pull request 59: PASS. The records `bd478c68` and the CI steps `25d0fef8` stay on `claude/eager-planck-4wbhpn` and do not come in: they are older than this repair. They are made again once, after the repairs, and come in then. Where stage 0 below says otherwise, this holds.

## Stage 0: join what exists, in two steps

**0a, the records and the pure speed repairs:** first the tool correction `d91f7c73` and the records `bd478c68`, which were made on the merged tree before any repair and are the only reference there is (the main branch has none since `2eb307fb`); then `57d17208` (a company's shelves are read from its own cells) and `ba38bc4b` (the quotes of one shelf are shared between its lots).

- Review by the opposite side, with these questions: is the index of an owner's cells right after every path that changes who holds a lot (a sale, a succession, a bankruptcy and its liquidation, a merchant's exit, the move of a seat, a player's command); after the hiring checkpoint is restored and after a rollback; after a load?
- Then `fes-golden check` on all five recorded runs (one of them is 30 years of the small set) and the full default suite. Every hash must be equal.

**0b, repairs that change behaviour:** the bond offer list, `live_route_origins`, the repairs of the long tests (Hex trails session, not pushed yet). Reviewed apart from 0a. If a hash moves, the records are made again here and nowhere else. The CI steps `25d0fef8` come in with this step.

## Stage 1: the baseline and the ranking

No engine change except timers of the feature `probe`, which do not touch results.

**The baseline:** 10 years, large set, seed 1, on the tree of stage 0, **game build** (no `testing`), **one worker** (as rule 16 measures), no check of the tool inside the timed span.

Recorded each week:

- the wall time; the time of each system;
- apart from the systems: the turn opening, the capture of the hiring checkpoint, the hiring survey, the event dispatch of each phase, the turn end.

Recorded each year:

- the size of each saved section; peak memory;
- the living counts: groups, facilities, merchants, lots that hold units, open contracts, unpaid debts, accounts, loans, routes;
- for the contract store and the banks, the length of each list and map split into finished and open entries (`detailed_carriage`, `carriage_progress`, `aggregate_carriage`, `intermediation.debts`, `tolls`, `claims`);
- length against capacity of the largest containers.

**The health run** is separate: the build with checks on the same tree for 5 years, where bankruptcies, exits and moves of a seat happen. The 10-year run that is going on now (old tree, checks every week) counts as a health run of the old tree and as nothing else.

**Result:** the two lists of principle 3, each part with the living count it should follow.

## Stage 2: repairs by kind, in the order of the ranking

| Kind | What it is | Known candidates |
|---|---|---|
| K1 | History that sits in the world | the journal archive (memory and save; no weekly time is known to come from it in the game build) |
| K2 | Finished entries that are not cleared | first suspect: `detailed_carriage`, `carriage_progress` and `aggregate_carriage` of the contract store. A finished carriage keeps its entry with the status `Closed`, and no code that removes one was found under any of the names used. The game build walks these maps whole and skips the closed entries one by one, in places for each row it asks about: `has_open_carriage` (`contract_system/carriage_plan.rs` lines 126 to 135), `carriage/facility_direct.rs` line 129, `carriage/dispatch.rs` line 561, `carriage/market_load.rs` line 146. So this is growth with age in the game itself; how many seconds it costs is not measured. Paid debts are not a suspect: they are removed in about ten places (`debts.retain(outstanding > 0)`) |
| K3 | Work that walks the whole world once for each item | `agents.banks`, `agents.contracts` in opening weeks, `agents.labor` (as `collect_shelves` did) |
| K4 | Quotes that scale with lots times routes | `agents.facility_remote_sale`, the hiring survey `queue_facility_hires` |
| K5 | The level that came with the map | 88 routes where the old map had 54; whether the trails are the cause is not measured |

Each repair is one unit with its own review. Conditions for a unit:

- Results unchanged: `fes-golden check` equal on all five recorded runs; the world hash of the bench equal with one and with four workers.
- Every derived index, not only a reused quote, is compared with a fresh rebuild under `testing`. The owner index of `57d17208` has this comparison when its section is written; that is enough only if the section is written after every path of the list in stage 0a, which the review of 0a settles.
- A test of the way back: take the hiring checkpoint, change what the index follows, restore, compare with a fresh rebuild. The same after a load and after a player's command.
- A unit that adds a derived index also passes the 5-year health run of the large set.
- A unit that takes entries out of the save (K1, and a K2 unit that clears finished entries) cannot keep the world hash, because the save changes. For it the first condition is replaced by: over the 30-year run of the small set, every other saved section is byte-equal before and after; inside the section it changes, every open entry is equal; and the records are made again once, in that unit. The carriage maps are tied to each other and to `intermediation.carriage` by the checks of a load (`contracts.rs` lines 178 to 220), so a finished carriage leaves all of them together or none.

**K1 is decided already (found 12-26, after the reviews).** The approved statistics design (`specs/2026-12-08-statistics-office-design.md` lines 117 to 126) says: the raw journal lives only within the current quarter, is folded at its end and then dropped; saves hold the last 4 quarters of aggregates and the yearly history. The engine departs from it, so this is a plain fault and no choice for the user. Ordered 12-26 to the Seasons session. What follows is the state of the plan before that was found.

**K1 gets a short design of its own before any code.** The facts, read in code on 12-26:

- No game code reads an old period. `read_period` and `fold_archived_quarter` are called by tests and by one example (`examples/metals_report.rs`) only. No audit, restatement or fraud discovery goes back to the archive today; the statistics keep their own windows.
- `reconciliation` is kept for each turn. A load refuses a turn without its period (`journal_archive.rs` line 396), so a period and its reconciliation go together. The filing view (`views/publications.rs` line 135) asks for the turn of the statement it shows, not for old ones.
- `rollback.rs` compares sizes under `testing` only, against what is stored at that moment; a window does not break it.
- To be asked of the design documents: whether a later feature (an audit by the player, a court) is meant to read old postings.

The ways, which combine:

- (a) a window: an old period is dropped together with its reconciliation;
- (b) cold files: a closed period is handed to the host once and leaves memory; the world and the frequent save keep only its turn and hash. Nothing is lost, memory and save stay flat. The first review recommends this. Its price: the simulation has no file access today, so the border between engine and client moves; a save becomes several files; and the disk still grows by about 46 MB a quarter without a window;
- (c) a smaller period: what an audit needs, not every posting.

The lead leans to (a) with a window of some years: since nothing in the game reads an old period, cold files would store data without a reader. The choice is the user's, after the second review.

## Stage 3: acceptance

One 10-year run of the game build, large set, seed 1, one worker, on the repaired tree. In the same session and on the same machine, the first three years of the stage 0 tree are run again as the reference for the level. No second from another machine or another day is compared.

- G1, growth: the median ordinary week of year 10 is at most 1.5 times that of year 2. Year 2 is the base, because year 1 still settles after the start.
- G2: the same for the opening weeks of a quarter.
- G3, spikes: the 95th percentile and the worst week of year 10 are at most twice those of year 2.
- G4, level: the mean week of years 1 to 3 is at most 1.02 times, and the worst week at most 1.05 times, that of the stage 0 tree. If only the worst week fails, both trees run the three years twice more and the medians of the three are compared.
- G5: peak memory of year 10 is at most 1.5 times that of year 2.
- G6: the save at the end of year 10, the journal archive taken out, is at most 1.5 times that of year 2. The archive is judged apart, against the cap its design sets.
- G7, per system: for each repaired system, its time for each unit of its named living count in year 10 is at most 1.5 times that of year 2.
- A factor may be exceeded only by the factor by which the named living count grew, and only if that count is living in the sense of principle 1.
- G8: no failed check in the 5-year health run; seed 2, three years of the game build, shows no growth that seed 1 does not.

The gate is run by hand at a join, as the other long runs are; it is not part of the default suite. After it passes, the 30-year run is made once.

## Open for the user

- **The level after the growth is gone.** Rule 16 of the agent rules names a mean of 0.7 s and a worst turn of 1 s; today's level is above both after the two repairs. Whether rule 16 stands as the target is the user's.

## Risks the planner sees

- A shared quote or a derived index that goes stale changes results without a crash, and the path that breaks it may come only after years (a bankruptcy, an exit, a move). Guard: the rebuild comparison under `testing`, the test of the way back, the 5-year health run.
- Memory that is held but not used (capacity far above length, a fragmented heap) looks like growth of state. Guard: length against capacity in the yearly lines.
- A ratio gate can pass while the level is bad. Guard: G4, and the level list.
- One seed can flatter a repair. Guard: the spot check with seed 2.
- Joining repairs that change behaviour together with pure speed repairs hides which one moved a hash. Guard: stage 0 in two steps.

## The adversarial reviews, checked against the code

### First round

Reviewer: Gemini, on review pull request 58, 12-26. Verdict: BLOCKED. The lead checked each finding in the code of `rust-port` (`9cffbdd0`) and changed the plan.

| Finding | Checked | Change |
|---|---|---|
| F1: the ranking would come from a checking build on the old tree, corrected by one factor from a 3-year run | **Right, and stronger than said.** Under `testing` each checkpoint of an opening copies the whole archive and the whole world, so the checking build grows with age by itself | stage 1 is a 10-year baseline of the game build on the joined tree, one worker, the turn's parts timed apart; the running run is a health run only |
| F2: medians hide spikes; no check of the level; finished entries pass as growth of the world; year 1 as the base; one seed; no worker count | **Right.** `agents.contracts` jumps from under 0.2 s to 60 to 75 s in single openings | G3, G4, G7; year 2 as the base; one worker; seed 2; "living" defined in principle 1 |
| F3: dropping old quarters destroys audits, restatements and fraud history; cold files instead | **Half right.** The tie between a period and its reconciliation is real, and so is the size (40 quarters are 1.8 GB). The destruction is not: no game code reads an old period, and the size check in `rollback.rs` holds with a window | the facts are in K1; three ways with their price; the lead leans to a window; the user chooses |
| F4: the checks of a unit miss late paths, the checkpoint and command paths, and changes behind the K1 exemption | **Mostly right.** The runs are not all short: one is 30 years, four are 5 years, all of the small set. The owner index already has a comparison under `testing`. The way back after a checkpoint and the large set are not covered | rebuild comparison for every index, the test of the way back, the 5-year health run of the large set, byte equality of the other sections for K1 |
| F5: ranking by ratio puts small parts first and flat cost last; the principle lacks the cold archive and the finished entries | **Right** | principle 3 ranks by seconds in two lists with a floor; principle 1 extended |
| F6: finished debts, tolls and claims pile up; capacity and heap; the checkpoint grows with the save; the join mixes behaviour and speed; one seed | **Mixed.** Debts are cleared in about ten places. The checkpoint of the game build leaves the archive out and copies a section only when it is first written. The three carriage maps are the better suspect: no removal was found. The rest is right | carriage maps in K2 and in the yearly counts; the checkpoint timed apart; stage 0 in two steps |

### Second round

Verdict: PASS. F1 to F6 closed; the lead's disagreement on F3, F4 and F6 accepted. Three small findings, all right, all taken in:

| Finding | Checked | Change |
|---|---|---|
| F7: clearing finished carriages changes the section `agents.contracts` and with it the world hash, so a K2 unit could never pass "results unchanged" | Right: the three maps are written to the save (`contracts.rs` lines 145 to 147) | the condition for units that change the save |
| F8: with a window above three years the archive alone makes G6 fail | Right | G6 without the archive |
| F9: the worst week of a run moves by some percent on the same machine | Plausible, not measured | G4 with a small margin and a repeat |

Not seen by the reviewer: the branches outside the diff, the Hex trails repairs, any run.

### The lead's own check of the second round

The verdict stands. Both rounds missed one fault of the plan: stage 0a asked for `fes-golden check` while the records came in with 0b, so 0a could not have been carried out. Corrected. The owner index of `57d17208` was read at every place that adds, empties or retitles a lot and at the load: no place is missing. That is a reading, not the review of 0a.
