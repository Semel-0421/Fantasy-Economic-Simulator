# Task 12 report: starting in a later era; free mode holds the eras

Commit `f6e74a76`, parent `9764311d`. Model: Opus.

## Question for the lead: the later starts need more coins than a continent has

The start refuses a world whose opening coins and stock are worth more than `currency.coin_supply`. Read once, seed 42, without the history,
last era 4, the first continent (the check stops there):

| Start | free (supply 500 M) | fullscale (supply 5,000 M) |
|---|---|---|
| era 1, era 2 | builds | builds |
| era 3 | builds | **refused:** 3,786.5 M coins + 1,304.9 M stock, 1.8% too much |
| era 4 | **refused:** 511.5 M coins + 107.1 M stock, 24% too much | **refused:** 4,721.8 M + 1,695.2 M, 28% too much |

Dearer goods and inputs make the till of a workshop (`start.facility_cash_weeks`) and the shelves (`start.stock_weeks`) worth more, though fewer
workshops stand. I changed no value. **Nothing that is switched on is touched:** the game starts in era 1 until Task 24. Before the start menu
offers eras 3 and 4 one of these is needed: a supply per era (a column in `eras.csv`; my proposal, since it leaves the other starts alone), a
larger supply for all, or fewer weeks of coins and stock.

## What was built

- `agents/start/methods.rs`: `StartMethods`, the method of every type on every continent; a function of data and map, not saved. The sized
  start, the flat start and the boom of the history all read it.
- The demand of the sized start counts one entry per type and method, so where continents differ each method is sized by its own recipe.
- Nodes up to the start era count as finished, their goods are in trade and the figures are `at_start`: that was there since package A and
  Task 11, and is tested here for a whole start.
- `Simulation::open(source, bytes)`: a save is opened with the eras it was made with (`EraSpan::of_hash`). If none fits it is refused by `load`
  as before.
- Native: `FREE_LAST` = 4, `free_world(large, start)`, `research.csv` in the data it carries. Scenarios still hold era 1.

## Decisions

1. A type counts as making a good only if it finds a site on the continent and can get its own inputs there, or knows an older way without
   them. So a refinery without veins makes no fuel.
2. A type goes back only as far as the newest older method without the missing input. One that has none (the users of the exclusive
   specialities) stays on its newest and lives on trade, as today.
3. In both maps every continent has veins, so with the data as they are no workshop starts on an older method. The rule is tested on a map with
   the veins of one continent taken away.
4. The coins of a new workshop and of its first inputs are reckoned at the usual price instead of the base price. In era 1 they are the same.
5. The unused `GameDatabase::starting_method` is gone.
6. The plan names `session.rs`; nothing in it had to change.

## Checks

| Check | Result |
|---|---|
| New and changed engine tests with the set-up tests touched (`era_start` 4, `a_first_mill…`, `seed_tests`, `facility_basis`) | 37 run, 37 passed |
| `a_known_good_nobody_makes…`, `a_new_kind…`, `a_farm_saved…` | 3 run, 3 passed |
| The step back taken out | `a_continent_without_fuel_starts_without_it` fails |
| World of era 1 alone, 26 weeks, sample and free, against Task 9 | equal but for `agents.eras`, 8 bytes longer: the two empty columns of Task 10 |
| Native: `trade`, `story`, `slot`, `session`, `campaigns::foreign_trade` | 32 run, 31 passed, `foreign_trade` failed |
| fmt, clippy (engine, all targets, all features) | clean |


**Fuel (free, start in era 3, 13 weeks):** 42 types burn it. 24 of them had some in store after 13 weeks (20 at the start). By workshops:
50 of 199 had fuel, 45 of them enough for a week (33 of 202 and 28 at the start). No fuel and no aether stone was left on any shelf. The
data name 47 types; the other five have no workshop in this start. For the balancing list: seven aether mines and refineries do not feed
200 users.

## Tests that leaned on how the sample world moves (read, as ordered)

- `a_first_paper_mill_is_founded_by_an_ordinary_investor` (Task 8) ran the sample world for a year first. It is now
  `era_founding::a_first_mill_brings_paper_into_trade`, in the small town that sets coins, plans and shelves itself.
- `a_known_good_nobody_makes_stays_at_its_usual_price` (Task 8) assumed that nobody founds a soap works, a paper mill or a refinery within a year. It
  now asks only that some good is made by nobody, and runs 26 weeks.
- `a_farm_saved_in_the_week_of_its_change…` needed a market without gears. It now takes a farm whether gears are there or not.
- Left as they are: `one_and_eight_workers_agree` and `a_save_between_two_reviews…` set coins and gears themselves, but whether a change repays
  rests on the prices of the sample world in the first weeks.

## Two native campaigns fail

`campaigns::investments` (`campaigns.rs:318`: the households buy all the shares or none) and `campaigns::foreign_trade` (`campaigns.rs:167`: no
gold profit yet) pass on plain rust-port (`6b12c5cd`) and on `1072895f`, so this branch breaks them. Not the eras: both fail on `62344cf3`
already, the first commit of package C. The commit below it is being looked for.

## Merges after this task

- `b1d468cb`: rust-port (`6b12c5cd`). The dispositions stand as on `defb7aaa`, the era commits lie on top; no conflict. One place needed a
  decision: `agents/module.rs::register` had 81 lines once both sides met, so what is known and in trade is registered in `add_eras`. Tests of
  the places where both meet: 218 run, 216 passed, two were cut off by my time limit and passed when run again.
- `6750d0b0`: `review/dispositions-p3-head` (`d2b9e5a5`). No conflict.
- `bab17f5c`: test code only, for P3. Seven of the eight failing tests start with houses that hold no coins and pass (`without_house_coins`
  beside `without_members`, or `start.noble_purse_weeks,0`).

**The eighth fails for another reason and is not repaired:** `build::step_without_state_changing_systems_only_advances_the_clock`. That world
starts flat, nobody lends there, and houses without coins change nothing. What differs is `agents.local_rule` alone: `stable_weeks` goes from
0 to 1 in both nations. `state_loans::close_week` counts a week in which the treasury needed nobody (G12), and this runs with the week, not in
a system that the test can remove. So it is the check that has to allow it, as it does for `core.clock`; that is for the lead to decide.

## Not done, not checked

- The full suite and the other native tests, by the order on testing. No long run.
- A start in era 3 or 4 on fullscale (see the question).
- `a_house_founds_as_its_owner_may` still waits for `open_farm`.

## For later

- `subsidies::producer_of` and `dearest_good`, `state_projects`, `mining_rights.rs` and `needs_seed` still read the method of the start era.
- Client: the era of the start (Task 24); the answer "The machines for that use are not to be had here."; a change of use can cost machines on
  top of `repurpose_cost`; the usual price in views.
- Saves of a client built before this are refused, as at every change of the data files.

## The commits of package C, in order

| Task | Commits |
|---|---|
| 8 | `62344cf3`, report `b4811038` |
| 11 | `908b0337`, report `0d68016c`; `7c46f419`, report `eec0c4de`; `b40bf03a` (tests), report `108ce3d5` |
| 9 | `3b5471d1`, report `0db5db15`; `349995eb` (after the review), report `8cf42a85` |
| 10 | `c542d9f9`, report `9764311d` |
| 12 | `f6e74a76`, and this report |

Between `b4811038` and `f6e74a76` the branch holds nothing else. Below `62344cf3` lie the dispositions (P2, P5) and the town family.
