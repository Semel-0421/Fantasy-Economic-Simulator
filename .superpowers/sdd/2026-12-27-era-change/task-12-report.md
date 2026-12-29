# Task 12 report: starting in a later era; free mode holds the eras

Commit `f6e74a76`, parent `9764311d`. Model: Opus.

## After the review of package C (commit `8f488471`)

- **The client's trade list** (finding 7): `Game::view` leaves out a good that `is_known` denies, unless the player's cart holds some.
  An order for a good outside the list is refused by the session as before, so such a good can no longer be asked for; one on a shelf counts as
  in trade and stays. Test beside it: `the_trade_list_leaves_out_what_nobody_knows`, fails without the change. The client's tests of `trade.rs`:
  5 run, 5 passed, its fmt clean. Its other tests and its clippy were not run. `region_tests::visit` is `pub(crate)` now, for this test.
- **Damaged saves** (finding 8): `eras::validate`, called when a whole save is loaded, refuses a figure below `era.figure_floor_permille`, one
  other than 1000 for a coin metal, a row of `by_recipe` at no cell, of no recipe or with a negative value, and a method that the type of its
  workshop does not have. It is not in `load_section`, which knows no definitions. Tests in `method_review`: `a_figure_no_year_leaves_is_refused`,
  `a_plan_of_no_recipe_or_market_is_refused`, `a_method_its_type_does_not_have_is_refused`; each fails without the check.
- **`eras_shut::a_damaged_section_of_doors_or_nodes_is_refused`** damaged a column that is empty since Task 10. It now damages the last figure,
  and a wish of 0 units is a case of its own (a wish of 1 is taken).

The other checks are in the report of Task 10.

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

| Tree | `investments` | `foreign_trade` |
|---|---|---|
| `6b12c5cd` (P1) | pass | pass |
| `e4a0ac64` (P1, P2) | pass | **fails** |
| `1477b0e1` (P1, P2, P5) | pass | **fails** |
| `bab17f5c` (this branch, everything merged) | pass | **fails** |
| `1409bd82` (review head of P3: P1, P2, P3, P5) | pass | **fails** |
| `25fcd09d` to `9764311d` (this branch before the merges) | fails | fails |

Coins below are silver, 100 to the gold. The figures come from throwaway prints and switches in a second checkout; nothing of them is in the
repository.

### `foreign_trade`: the dealers' payout (W3), join `e4a0ac64`

First seen on this branch with `25fcd09d` (on rust-port `2c1c2527`). On `e4a0ac64` the payout alone switched off: pass. The dealers' margin
alone off, or their limit on stock alone off: still fails. P5 changes nothing here.

At a sale abroad the only bidder is the one dealer of k0n1r0c1, and one unit takes all its coins. Before W3 it held what it had piled up since
the prehistory. Now it gives what is above a quarter's purchases to tax and to the households at every quarter's end (turns 12, 25, 38, 51, 64
and 77).

| | `6b12c5cd` | `1477b0e1` |
|---|---|---|
| Coins of that dealer when the player arrives (turn 67) | 2,777,109 | 81,846 |
| Bought | 7 at 54,461 = 381,227 | 5 at 56,526 = 282,630 |
| Licences (trade 30,000, jewellery 1,720,000) | 1,750,000 | 1,750,000 |
| Guards and insurance; travel, tolls in it | 110,918; 26,883 | 80,429; 19,244 |
| Sold at, one each | 1,226,204; 136,064; 181,512; 225,631; 309,142; 392,991; 472,113 | 87,507; 132,450; 177,971; 225,599; 309,142 |
| Revenue | 2,943,657 | 932,669 |
| Net profit in week 30 | 674,629 (6,746 gold) | -1,199,634 (-11,996 gold) |
| Goal 1 gold; goal 3,000 gold | week 22; week 24 | neither |

No tax on the player and no fee is in the statement. **The rule does what the plan says** (Task 4, W3; the design notes in its last list that
the size of the hoards was not measured). So the chapter or its test has to be fitted, not the code. The chapter lived on that hoard.

**Is the goal out of reach?** For a player who does what the text says (licence first, then buy, sell in k0n1r0c1): in every way tried, yes.
With other ways the first goal can be reached, the second was not. All on `1477b0e1`:

| Way | Sold | Net profit | 1 gold | 3,000 gold |
|---|---|---|---|---|
| As the test | 5 of 5 | -1,199,634 | no | no |
| Holds the goods, sells from week 19 | 5 of 5 | -165,410 | no | no |
| Holds the goods, sells from week 23 | 4 of 5 | -243,738 | no | no |
| Holds the goods, sells from week 27 | 0 of 5, refused | -2,132,303 | no | no |
| Licence first, sells in three villages of that town | 2 of 5 | -1,609,870 | no | no |
| Licence first, goes on to the village of k0n1r0c0 with the richest dealer | 0 of 5, refused | -2,154,637 | no | no |
| Buys all 8 before the licence, sells at once | 8 of 8 | 7,526 | week 26 | no |
| Buys all 8 before the licence, sells from week 19 | 6 of 8 | 284,347 | week 29 | no, 157 gold short |

"Refused" is `no_bidder` or `no_demand`; which of the two was not printed. In both cases the dealer had coins (93,941 to 126,957; 2,015,383).

Holding helps because the dealer resells each unit at a shelf price that rises every week, and pays that much for the next one. These are
eight tries, not a search for the best way.

### With P3 (`1409bd82`): the same, and the licence is dearer

`campaigns::`, 4 tests in 5 min 13 s: `first_venture`, `investments` and `missed_delivery_expires_without_reward` pass, `foreign_trade` fails.

| | `1477b0e1` | `1409bd82` | `1409bd82`, rulers' vote off |
|---|---|---|---|
| Coins of the dealer when the player arrives (turn 67) | 81,846 | 77,681 | 77,681 |
| Bought | 5, 282,630 | 5, 282,630 | 5, 282,630 |
| Licences (trade, jewellery) | 30,000; 1,720,000 | 30,000; **1,892,010** | 30,000; 1,720,000 |
| Guards and insurance; travel, tolls in it | 80,429; 19,244 | 80,429; 19,244 | 80,429; 19,244 |
| Sold | 5 | 5 | 5 |
| Revenue | 932,669 | 926,944 | 929,007 |
| Net profit in week 30 | -1,199,634 | -1,377,369 (-13,774 gold) | -1,203,296 |
| Goal 1 gold; goal 3,000 gold | neither | neither | neither |

This branch (`bab17f5c`) has the same costs, revenue and net profit as `1409bd82`.

**Why the licence costs 1,892,010.** The vote of the king of k0n1, where the player buys it, in the yearly review of turn 52 (four weeks before
the chapter begins). The licence price of that nation goes from step 0 to 1, a tenth (`policy_step`), to the coin.

| Review of k0n1, turn 52 | Influence in all | For dearer licences | Needed (a tenth) | Step |
|---|---|---|---|---|
| Owners, guilds, merchants, lobbying | 949,367,449 | -7,221,896 | 94,942,539 | 0 |
| Nobles | 0 | 0 | | |
| King, an improver, half of the others | 474,683,724 | +474,683,724 | | |
| Together | 1,424,051,173 | +467,461,828 | 142,413,809 | **1** |

- The king alone does it: with the rulers' vote switched off the price stays at 1,720,000. The toll step goes to 1 with and without the king.
- He votes up because his treasury is under its target; an improver does so by G8. **The rule does what the design says**, no fault of the code
  seen.
- It is not special to this nation. At turn 52 no treasury of the 25 is at its target. So all 14 improvers vote up, and all 5 extractors do in
  their first vote: 19 nations raise the licence price, the 6 with a matcher do not. Without the rulers' vote none raises it and one lowers it.
- No noble has a voice in that review, in any nation: none had placed anything with its state in the first year. Why not was not looked for.

For the chapter this is the smaller part: it fails by W3 without it.

### `investments`: not P2, not P5, and gone since the merge

| | Offered by households | Price | Sold of 20 |
|---|---|---|---|
| `6b12c5cd` | 264,649 | 28,074 | 12: 3 to the workshop's group, 9 to households |
| `1477b0e1` | 344,756 | 27,664 | 15: 3 and 12 |
| `bab17f5c` | 344,756 | 27,664 | 15: 3 and 12 |
| `9764311d` | 313,537 | 17,419 | **20: 5 and 15** |

Nobody else bids: first the group that owns the workshop, as far as its coins go, then the households of the nation. The test fails when all 20
are sold (`1..held`). That happened only on this branch before the merges, while it held Tasks 1 and 4 of the dispositions (later
11 too) without 2 and 3: the share cost 37% less there than now. Which rule lowered the price was not looked for, as that tree is gone. The rule of the sale is unchanged. The test has
little room: with a somewhat lower price or somewhat richer households all 20 go again.

### Time of the story tests

From the root of the repository:

```bash
cargo test --manifest-path Tools/v44/native/Cargo.toml -- campaigns:: story::
```

7 tests: 4 in `campaigns`, 3 in `story`. One run on `1477b0e1`, alone on a machine with 4 cores: 6 passed, 1 failed (`foreign_trade`).

| Part | Time |
|---|---|
| Building the tests, warm (engine and client anew, the other crates there) | 2 min 13 s |
| Building the tests, cold (the first build here, an earlier commit; not measured for this purpose) | 7 min 26 s |
| Running | 9 min 12 s |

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
a system that the test can remove. So it is the check that has to allow it, as it does for `core.clock`. The lead has settled it on the review head (`7f5e4b72`); it comes with the next merge.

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
