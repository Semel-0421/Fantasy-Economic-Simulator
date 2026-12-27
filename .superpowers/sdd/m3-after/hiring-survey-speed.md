# The hiring survey: less time, less growth, the same world

Model: Opus. Order of 12-27 ("the hiring survey"), item 1. Branch on top of `rust-port` `464d1f86`.

**In short**

- The survey takes about a quarter of its time: 0.7 to 1.0 s for each opening instead of 2.5 to 4.2 s (mean of a year).
- The growth is nearly gone. The mean of year 10 is 0.8 to 0.9 s, that of year 4 is 0.7 to 0.9 s.
- The world hash is equal after each of the 260 weeks replayed (years 4, 5, 6, 8 and 10).
- Nothing changes who is hired or at what price, so there is no choice to report.
- The two causes named in `stage3-findings.md` (tax regime, tolls) are not built: after the change they are too small to matter.

## The cause

The survey asked every destination a road reaches, for each row and for the outside carriers. Nearly all of these markets cannot sell the load before the quarter ends, because the stock on their shelves takes every clearing until then. Such a trip brings in nothing and still costs freight, so it never beats leaving the goods at home.

In a sample of turn 286 this was so for 10,402 of 10,472 trips of rows and for 1,301 of 1,329 offers of outside carriers. None of them ever gained. Stock on the shelves grows with the years, so the wasted part grew too.

## What changed

- `Comparison::outlets` (`remote_sale/quotes.rs`) lists the destinations where some of a load can still sell in time. The rows (`row_loads`), the outside carriers (`service_rooms`, `outside_sales`) and the sale pass (`direct_sales`) ask only these.
- The test is exact, not an estimate: `MarketTerms::sells` (`agency/offer.rs`) uses the same first clearing as the sale itself (`first_clearing`, taken out of `sales`).
- The list is kept for each origin and good, and forgotten after a sale like the other kept answers.
- **Exception:** if goods left at home can lose money (storage rent, or tax and commission above the whole price), a trip that sells nothing could still be the smaller loss. Such a lot asks every destination as before. Neither data set charges this rent, so the case does not occur today. **If the rent is ever switched on, those lots lose the saving.**
- The order of the destinations is kept, so ties fall as before.
- No saved field, no save version and no data key changed.

**The sale pass changed too**, because it shares this code. It was not named in the order. Its destinations fall from 14.9 million to 0.2 million over the replays.

## Same world

Replays from the yearly saves of the ten-year run, `FES_WORKERS=1`.

| Save | Turns | Weeks | Hashes that differ |
|---|---|---:|---:|
| Year 3 | 176 to 279 | 104 | 0 |
| Year 5 | 280 to 331 | 52 | 0 |
| Year 7 | 384 to 435 | 52 | 0 |
| Year 9 | 488 to 539 | 52 | 0 |

## Seconds and destinations

Mean of the four openings of a year. Two runs before and two after; both are given, because this container's speed varies by up to a half between runs of the same program. In the second pair nothing else was running. Every opening is in `hiring-survey-speed/openings.csv`.

| Year | Survey before, s | After, s | `rows_loop` before, s | After, s | Destinations before | After |
|---|---|---|---|---|---:|---:|
| 4 | 3.2 / 3.1 | 0.7 / 0.9 | 1.0 / 1.1 | 0.11 / 0.15 | 611,772 | 20,616 |
| 5 | 4.2 / 3.5 | 0.8 / 0.9 | 2.0 / 1.6 | 0.17 / 0.21 | 980,362 | 38,446 |
| 6 | 2.5 / 3.6 | 0.9 / 1.0 | 1.1 / 1.6 | 0.21 / 0.21 | 917,694 | 36,993 |
| 8 | 2.5 / 3.2 | 0.7 / 1.0 | 1.4 / 1.7 | 0.17 / 0.24 | 965,521 | 48,727 |
| 10 | 3.0 / 2.7 | 0.9 / 0.8 | 1.4 / 1.3 | 0.19 / 0.18 | 798,792 | 36,578 |

- All 20 openings together: survey 61.7 / 64.2 s before, 15.9 / 18.4 s after. The whole openings (`turn/opening`): 97.9 / 99.7 s before, 50.7 / 58.9 s after. The sale loop: 43.3 / 35.9 s before, 27.1 / 31.1 s after.
- **Ordinary weeks do not change**; the survey runs only at openings.

**Memory.** The peak of a week is the same except at the three openings that ran twice (221, 325, 403). There two runs of the old program already differ by up to 146 MiB (1,673 and 1,819 at 403). The new program gave the upper value each time; at 325 that is 1,766 MiB against 1,627 in both old runs. I did not look for the reason. These second passes are the open company tax point.

## What is left in the survey

Profile of turns 286 and 494 after the change (about 135 samples each, so the shares are rough):

| Part | Share |
|---|---|
| Finding the outlets, most of it the forecast of each market's queue, asked once for each market and good | 43 to 44 % |
| Outside carriers' returns | 11 to 17 % |
| Rows' load tables | 12 to 14 % |
| Tolls of a way, risk of a way | about 1 % each |
| Tax regime of the owner | not seen in a sample |

- **Tax regime and tolls:** they were 11 % and 9 % of `rows_loop` because they were asked for every load. With 4 % of the loads left, keeping them would save at most a few hundredths of a second for each opening.
- **Dropped after measuring:** one table for all rows with the same vehicle and costs. It would have spared only 3 to 8 % of the tables.

## Tests

- New: `a_market_sells_what_reaches_a_clearing_ahead_of_the_shelf_stock` (the test agrees with the sale itself), `a_market_that_sells_nothing_in_time_changes_no_comparison`, `a_lot_that_pays_rent_at_home_asks_every_destination`. The first two failed against stubs before the change. The third failed there only because its world had no market operator, so no lot paid rent; it has operators now and passes.
- In testing builds each comparison still searches every destination and must find the same gaining trip. For the outside carriers it is checked that no destination left out gains anything.
- `cargo fmt` and clippy (`fes-sim`, all targets and features, `-D warnings`): clean.
- `cargo nextest run -p fes-sim --all-features`: 3,339 passed, 0 failed.
- Of the three tests the default profile leaves out, `scenario_s2::workshop_row_is_the_toolsmith_in_its_town` (460 s) and the ten-year coinage test (43 s) were run with `--profile long`: both passed. `write_web_fixtures` was not run, because it rewrites files under `web/`.

## Not checked

- Years 7 and 9, and other seeds, were not replayed. The tests above run on other worlds.
- `FES_WORKERS` above 1 was not timed.
- The other tests of the long profile and the other packages' tests were not run.

## After the review (12-28, user's date)

The review's blocker (F1) does not hold, as the lead found: `RowScreen` keeps the room toward every destination and never reads what `direct_row` returns. Three small things were ordered. None of them changes what the game build computes.

- **The horizon is part of `OutletKey`**, which is now a struct with named fields. The other answers kept in `QuoteScratch` (the shelf's quotes) still have no horizon in their keys. One scratch must therefore still serve one horizon only, as it does today. Testing builds stop on a stale answer.
- **The sale pass has its own check in testing builds**, `assert_direct_gains_nothing_elsewhere`: no direct trip on an employed row toward a destination that is no outlet gains the lot anything.
- **New tests:**
  - `a_shorter_horizon_has_its_own_outlets`. It failed before the key had the horizon.
  - `a_lot_that_pays_rent_and_one_that_does_not_share_what_an_evaluator_keeps`: two lots on one shelf, compared in both orders with one scratch and one `RowScreen`; each comes out as it does alone. Only pairs count in which some row has room for the paying lot but toward no outlet of the other. The second lot is a real lot of the shelf that the test hands to the market operator, because no facility of an operator stands in the test world.
  - `a_market_that_sells_nothing_in_time_changes_no_comparison` now also compares the sale pass's best sale.

**Faults put in on purpose, to see the checks work:**

| Fault | Caught by |
|---|---|
| `OutletKey` without `all` | the test with the two lots |
| `RowScreen` keeps only the room toward outlets (the fault F1 supposed) | the test with the two lots, and three others |
| The new check of the sale pass is handed the outlets too | 14 tests, at the first trip that gains |
| Markets that sell in the last three weeks are left out as well | the comparison with every destination, not the new check: in the small test worlds no sale pass had a gaining trip there |

**What was run**

- Replays of the four saves again: 260 weeks, no hash differs.
- `cargo fmt` and clippy (`fes-sim`, all targets and features, `-D warnings`): clean.
- `cargo nextest run -p fes-sim --all-features`: 3,341 passed, 0 failed.
- `scenario_s2::workshop_row_is_the_toolsmith_in_its_town` and the ten-year coinage test: passed. `write_web_fixtures` was not run.

Files in `hiring-survey-speed/`: `weeks.csv` (hash, milliseconds and peak of each week), `openings.csv` (seconds and destinations of each opening). `before_1` and `after_1` are the first pair of runs, `before_2` and `after_2` the second.
