# Long runs after the M3 merge

Tree `2767a2f6` (`origin/rust-port` after the M3 merge) plus one test file, `engine/fes-sim/tests/long_run_report.rs`
(`0a79dcfd`, `cd3f6d11`). No engine file is changed. Branch: `claude/relaxed-rubin-2zlkts` (this environment refuses
`claude/m3-after-runs`). Machine: 4 cores, Xeon 2.3 GHz, 15 GB. Week w of a run is turn 20 + w on the large set
(20 weeks of history run before the start) and turn w on the free set.

## Result

1. The large set, seed 1, ran 10 years (week 520) and was then stopped by order. No failed check, no coin made or lost.
2. **Fault, week 241**: the untouched engine stops with a panic in the bond offer list. Two runs, same week, same line.
3. **Fault, turn 260 (week 240)**: nearly every solith and argen mine loses its mining right on the same day and never
   digs again. Large set: 435 of 457 mines. Free set: all mines, all three seeds, both continents.
4. The times per week of the 10-year run are **not the game's speed**. The feature `testing`, which the study needs,
   makes the engine check its shortcuts against full searches. A plain build is about 6 to 8 times faster in year 11.
5. Trade, travel, population, roads and state works go on for the 10 years. The rest of the list below is balance.

## Runs

| run | build | workers | reached | wall | end |
|---|---|---|---|---|---|
| A: large, seed 1 | release (LTO), `testing,scenario` | 3 | week 240 | 10,128 s | panic in week 241 |
| B: large, seed 1 | A with overflow checks and debug assertions, no LTO | 1 | week 240 | 14,745 s | the same panic |
| C: large, seed 1, with the way around | as A | 3 | week 520 | 29,316 s | stopped by order after year 10 |
| D: large, seed 1, time only | release, no LTO, `probe` only | 3 | week 208 | 968 s of weeks | end of the measurement |
| `finance_report`, `coinage_report`, `metals_report` on `data/free`, seeds 1 to 3, 30 years | release | 1 | year 30 | 268, 274, 279 s | exit 0 |

- A and B print the same lines (all but the times) to week 240; C prints the same as A to week 240. So one or three
  workers and the two builds give the same world. B also shows no overflow and no failed debug assertion before the panic.
- C's save at week 520 (1.29 GB) loads and has the same world hash.
- A and B ran beside each other, and C beside B until about week 130, so their times are not from an idle machine.

Not run: the large set beyond year 10; seeds 2 and 3 (one 30-year run takes far more than an hour); a 10-year run with
debug assertions past week 240 (B ended there); the three examples on the large set.

```bash
cd engine
FES_WORKERS=3 LONG_RUN=fullscale,1,30 LONG_RUN_SAVE=/tmp/year.save cargo test --release -p fes-sim \
    --features testing,scenario --test integration long_run_report:: -- --ignored --nocapture
cargo run --release -p fes-sim --example metals_report -- --data ../data/free --seeds 1,2,3 --years 30
```

### What the tool does about week 241

`renew_offers` puts an empty `BondOffers` in place of the old one before every week, from week 1 on. The offers are
an unsaved cache that the engine fills anew in each turn, so only its length differs: it is cut to the number of groups plus 64
each week and not only when it is full. The results are the same as the game's to week 240 (all printed lines, runs A and C). From
week 241 on there is no game to compare with, because the game stops there. The way around hides the fault only while
no more than 64 groups are founded in one week; it is no repair.

## Technical faults

### 1. Panic in week 241

```
panicked at fes-sim/src/agents/bond_desk.rs:155:45: index out of bounds: the len is 8957 but the index is 8957
```

`offered_as` ← `Investor::invest` ← `InvestmentSystem::execute`. `offers_of` makes the list with 64 places to spare and
makes it anew only when the groups no longer fit (`bond_desk.rs:39`). A group that is founded later in the week in which the list is
just full has no place in it, and the next question for its nation's offers reads past the end. It comes sooner or
later in every long game. Smallest repair: a group without a place offers nothing (leave it out in `bond_buyers`).
Being repaired on the Hex trails branch.

### 2. Mining rights lapse for good at turn 260

- Every start mine has a free right for `mining_right_years` = 5 years, so all end on turn 260. `renew_or_lapse`
  (`economy/mining_rights.rs`) asks for the renewal only in the week the right ends, and the fee of a whole five years is
  due at once.
- Free set, seed 1: the fee is 2,080,000 (solith) or 1,664,000 (argen). The nine mines hold 42,299 to 196,864 a week before.
  Seven of the nine did hold enough at some time in weeks 214 to 222, inside the last year, when the player may already
  renew; the money was gone by turn 260.
- A mine without a right digs nothing, earns nothing and falls to 20,000 coins, so it cannot buy one again. At the
  new year the quota of its nation becomes 0.
- Large set, quarter of week 247: 435 `MiningRightLapsed`, 22 `MiningRightGranted`. All 226 solith mines lapsed; the 22 that go on are
  argen mines at 5 nodes, and they renewed again at turn 520. At turn 540 none of the 435 can pay.
- What follows on the free set: no metal dug from year 5, bullion 0 from year 6, and the coin supply stands still for
  years in 5 of 6 continents while the path target goes on (gap 0 to about 500 million by year 30). On the large set the supply of
  continent 0 grows 3.0 % a year to year 5, 1.8 % in year 6 and 0.0 % from year 7.
- Smallest repair, for a decision: let an NPC mine renew in any week of its last year in which it can pay (the rule the
  player has; the grant already adds the term to the old end). Two of the nine free-set mines would still lapse, so the fee also
  needs a yearly or weekly part, or the mine must keep the fee back from its dividend. The plan asks for "renews in the week its right would
  end", so the code follows the plan and the plan has the gap.

### 3. The feature `testing` is unfit for measuring time

The same save (turn 540), three workers:

| | plain build | with `testing` |
|---|---|---|
| ordinary week | 5.6 to 9.2 s | 35 to 44 s |
| quarter's opening week (turn 546) | 63 s | 530 s |
| largest part, ordinary week | merchants 2.5 s, wages 1.4 to 2.6 s | `bank/auctions` 21 to 30 s |
| largest part, opening week | `begin:queue_facility_hires` 25 s, `begin:open_quarter` 24 s, `agents.facility_remote_sale` 9 s | `begin:queue_facility_hires` 335 s, `agents.facility_remote_sale` 122 s |

The difference is the search again in full (for example `PendingTitles::scan` for every facility). That none of these comparisons
failed in 520 weeks is a good sign for the shortcuts. The next long run should take its times from a plain build:
years 1 to 4 took 968 s there against 6,638 s, so a 30-year run is a matter of hours. Growth stays, but it is slow: see run D below.
The results of run D were not compared with those of run C.

## Time of a week

Run C (`testing`, seconds). An opening week is the first of a quarter (`turn % 13 = 0` when it begins); a closing week is the one before it.

| year | ordinary week, mean | median | longest | closing weeks | opening weeks | whole year |
|---|---|---|---|---|---|---|
| 1 | 5.1 | 4.9 | 7.8 | 13, 10, 12, 14 | 124, 215, 171, 110 | 894 |
| 2 | 10.4 | 10.2 | 18.4 | 17, 18, 17, 19 | 151, 138, 230, 227 | 1,276 |
| 3 | 17.3 | 15.6 | 31.7 | 19, 22, 29, 29 | 194, 226, 354, 326 | 1,959 |
| 4 | 20.7 | 20.0 | 27.9 | 28, 36, 32, 28 | 311, 400, 395, 370 | 2,509 |
| 5 | 27.6 | 27.1 | 36.4 | 30, 31, 40, 40 | 421, 432, 404, 429 | 3,038 |
| 6 | 30.0 | 30.7 | 34.8 | 39, 37, 41, 45 | 547, 474, 552, 475 | 3,531 |
| 7 | 32.6 | 32.2 | 42.3 | 38, 33, 41, 45 | 475, 492, 781, 524 | 3,864 |
| 8 | 34.6 | 35.5 | 47.2 | 57, 46, 46, 32 | 498, 1009, 508, 562 | 4,280 |
| 9 | 33.2 | 32.8 | 44.6 | 37, 46, 31, 45 | 498, 400, 508, 698 | 3,724 |
| 10 | 35.1 | 33.8 | 49.7 | 43, 33, 40, 49 | 490, 659, 457, 594 | 3,908 |

Slowest systems in C, milliseconds (`T` lines; steps before the first system are not in them, see the table above):

| week | whole | slowest |
|---|---|---|
| 6, closing | 12,945 | labor 1,620, merchants 1,275, pricing 332 |
| 7, opening | 123,763 | facility_remote_sale 18,757, merchants 1,383, labor 579 |
| 33, opening | 171,408 | contracts 75,064, facility_remote_sale 26,136, merchants 1,205 |
| 240, closing | 40,271 | banks 12,329, labor 6,822, merchants 5,017 |
| 241, opening | 403,551 | facility_remote_sale 115,931, contracts 19,308, banks 15,813 |
| 384, opening | 1,009,000 | the slowest week of the run |
| 513, closing | 48,959 | banks 25,314, merchants 6,210, labor 4,288 |
| 514, opening | 593,741 | facility_remote_sale 126,423, banks 23,403, merchants 5,940 |

Run D, the plain build from the start (seconds):

| year | ordinary week, mean | median | longest | closing weeks | opening weeks | whole year |
|---|---|---|---|---|---|---|
| 1 | 2.2 | 2.0 | 4.2 | 3, 3, 3, 4 | 10, 13, 11, 15 | 157 |
| 2 | 2.8 | 2.7 | 5.1 | 5, 4, 4, 4 | 18, 20, 24, 30 | 232 |
| 3 | 3.1 | 2.9 | 6.7 | 4, 5, 5, 4 | 26, 26, 41, 32 | 281 |
| 4 | 3.3 | 3.1 | 5.6 | 4, 4, 5, 6 | 30, 36, 33, 36 | 298 |

The world with its 20 weeks of history was built in 111 s (236 s in run C).

## Memory and saves

Peak memory of the process (`#` lines, kB there) and the largest sections of the yearly save (`B` lines, bytes there):

| year | peak memory, GB | `stats.history`, MB | `economy.markets`, MB | `agents.contracts`, MB |
|---|---|---|---|---|
| 1 | 3.3 | 268 | 34 | 89 |
| 2 | 3.6 | 369 | 48 | 78 |
| 3 | 3.8 | 462 | 60 | 70 |
| 4 | 4.2 | 558 | 70 | 62 |
| 5 | 4.4 | 649 | 78 | 49 |
| 6 | 4.9 | 744 | 85 | 43 |
| 7 | 5.3 | 839 | 90 | 41 |
| 8 | 5.7 | 934 | 95 | 40 |
| 9 | 6.1 | 1030 | 99 | 39 |
| 10 | 6.6 | 1126 | 102 | 38 |

- `stats.history` grows by about 95 MB a year without an end: 87 % of the save at year 10, about 3 GB at year 30 if it goes on so.
- `agents.contracts` shrinks from 88.6 to 38.4 MB; `economy.markets` grows ever more slowly.
- The peak holds the bytes of a save beside the running world, and at year 10 also the world read back, so it is above
  what a game needs.

## Checks, large set, every year

| check | how often | failures in years 1 to 10 |
|---|---|---|
| coins conserved, ledger = supply, hoards, full reserve | every week | 0 |
| supply accounts, metal identity | every quarter | 0 |
| physical balance of goods | every year | 0 |
| coins of a continent minus its supply | every quarter, 205 rows | 0 in every row |
| save and load, same hash | year 10 | same |

## Health of the economy, large set

Five continents, 25 nations, 300 markets each. Continent 0 / 1 / 2 / 3 / 4 where five numbers stand.

| | start | year 1 | year 5 | year 10 |
|---|---|---|---|---|
| people, thousand | 6,991 each | 6,969 to 6,973 | 7,068 to 7,112 | 7,269 to 7,350 |
| necessity met, % of wanted, year so far | – | 38 to 47 | 80 to 92 | 80 to 87 |
| merchants | 887 to 896 | 887 to 896 | 889 to 900 | 886 to 901 |
| merchants' coins, million | 107 to 122 | 146 to 204 | 94 to 115 | 66 to 108 |
| merchants on the road, mean of the quarter | – | 275 to 325 | 293 to 349 | 269 to 359 |
| staple shelves sold out, of about 795 | – | 213 to 241 | 200 to 220 | 202 to 236 |
| markets with nothing on the shelf | 0 | 0 | 0 | 0 |
| facilities open | 2,316 to 2,450 | 2,370 to 2,519 | 2,447 to 2,611 | 2,537 to 2,716 |
| of them without a coin | 0 to 1 | 22 to 79 | 119 to 179 | 174 to 239 |
| price over base price, all goods | 0.90 to 0.92 | 1.11 to 1.14 | 1.09 to 1.25 | 0.99 to 1.28 |
| the same, staples | 1.13 to 1.20 | 1.94 to 2.08 | 1.93 to 2.23 | 1.67 to 2.16 |

| whole world, per year | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|
| facilities sold, million units | 5.95 | 4.30 | 3.74 | 3.87 | 4.09 | 4.16 | 4.20 | 4.31 | 4.36 | 4.43 |
| merchants sold, thousand units | 435 | 207 | 102 | 92 | 109 | 110 | 111 | 112 | 123 | 114 |
| merchants bankrupt | 1,396 | 1,630 | 1,557 | 1,474 | 1,526 | 1,528 | 1,660 | 1,760 | 1,780 | 1,687 |
| facilities founded | 343 | 89 | 75 | 57 | 78 | 55 | 47 | 31 | 31 | 30 |
| bonds in default | 66 | 248 | 243 | 212 | 201 | 225 | 251 | 255 | 270 | 258 |
| loans written off | 612 | 535 | 521 | 562 | 622 | 645 | 742 | 829 | 908 | 981 |
| fund payouts cut short | 0 | 2 | 4 | 8 | 32 | 50 | 46 | 50 | 103 | 141 |
| state works finished | 0 | 0 | 8 | 25 | 37 | 43 | 42 | 41 | 39 | 37 |
| paved tiles at the year's end | 13 | 13 | 13 | 44 | 113 | 197 | 249 | 305 | 372 | 430 |

- Population grows by about 4 to 5 % in 10 years. No market is ever empty and no price runs away; the dearest goods stand at about 5.5 times
  the base price from year 1 on and stay there.
- Roads and works: first works in year 3; at year 10 88 farmlands, 32 harbours, 47 mines, 104 pavings, 2 highways done.
  Road tiles and paved tiles together stay 2,362, so no road is lost and only one new road is begun in 10 years.
- The column `cheap` (price at a tenth of the base or less) falls from about 440 to 25 in week 195 on continents 0, 3 and 4. At
  year 10 the counted goods all stand at one same share of their base (for example 8.6 % on continent 1), so I read this as the
  price floor that moves with the coin past my fixed limit of 10 %, not as an event. Not traced further.

## Balance, not a fault

- **States in debt.** 9 of 25 nations owe 252 million at year 10 (0.12 million at the start). Eight carry nearly all of it: 5, 6, 9, 11, 12, 19, 21,
  23. They debase one after another from year 3 (nations 9 and 12 first); at year 10 their credibility is
  400 to 680 and their fineness 500 to 800, while the other 17 stand at 1050 and 1000. No nation is in a debt hold. Fiscal credit
  falls by 125 or more in each of years 1 and 2 for all 25 nations, although most owe nothing.
- **Trade shrinks early.** Merchants sell a quarter of the first year's units from year 3 on; the number on the road does not fall.
- **1,400 to 1,800 merchants go bankrupt a year** with about 4,450 at work.
- **Requests**: 85 to 98 % of the posted ones run out unfilled each year.
- **Staples** stay at about twice the base price, and a quarter of the staple shelves are sold out each week.
- **Few new facilities**: 343 founded in year 1, 30 a year from year 8.

Free set, 30 years, six continents (three seeds):

- Real output falls 22 to 29 % in year 1 and is at 41 to 55 % of year 0 in year 30.
- Necessity met is about 58 to 60 % in year 0 and 83 to 142 % of the need after that.
- The capital of the private banks falls from about 49 to between 30 and 33 million in five years (25 to 46 million after that); the national banks'
  grows 2.4 to 4.6 times in 30 years.
- Smiths buy almost no metal from year 3 on (jewellery and plate bought: 0 from year 3).
- Continent 1 of seed 2 debases and mints on through the metal gap: its price index falls from 1.17 to 0.61.

## Raw outputs (`raw/`)

`full-s1-10-years.txt` (run C), `plain-build-4-years.txt` (run D), `full-s1-stopped-week-241.txt` (run A), `week-241-panic.txt`, the three example reports,
`probe-year-11-*.txt` (time of each step, milliseconds), `full-mining-rights-turn-540.csv`,
`free-s1-mining-rights-turns-208-262.csv`. The line formats stand at the head of `long_run_report.rs`: `W` and `T` in
milliseconds, `B` and `L` in bytes, `#` memory in kB, `C`, `N` and `S` in whole coins and units.
