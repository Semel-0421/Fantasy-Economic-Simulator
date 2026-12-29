# Task 10 report: owners look at their method once a year

Commit `c542d9f9`, parent `8cf42a85`. `origin/rust-port` held nothing new to merge. Model: Opus.

## After the fourth review: the aid choice (merge `e6ecdc13`, commit `b7fface2`)

- **Merge.** The branch takes rust-port `61c078a2` in; the merged tree equals rust-port. Nothing of mine was missing there.
- **Repair.** `RecipeSite::run` weighs the aid on one output: what the run with the aid sells, against the unaided part of the same, as `aid_pays` does.
  The run without the aid keeps its own use and is reckoned only when it is the one returned.
- **Reading.** "The same use" includes the room: the goods that have room with the aid count on both sides of the comparison.
- **The doc comment of `sells`** says what it counts: the part made, at the share used, for each run of the capacity.

| Test | Before |
|---|---|
| `way_back::a_first_maker_is_not_refused_for_the_room_it_lacks_without_its_aid` (the review's example; the change is carried out) | failed |
| `way_back::the_two_last_methods_of_a_smith_do_not_take_turns` (tools 500, gears 100, empty shelves) | passed; fails when the gain of the week is compared (8,310 and 9,286) |
| The grid with tools planned at 100 permille, 104,976 states in each of its two tests | passed, and passes |

- **A look at the other eras, thrown away:** every pair of the four methods of a smith, thrifty and calculating, 69,984 states with prices of 0.9 to 1.1:
  no state with both ways chosen. Compared by the week, the pair of eras 3 and 4 has 1,152 for calculating owners.
- **Checks.** `eras::review`, `recipe_profit`, `investment`: 89 run, 89 passed. fmt and clippy clean. No sweep, no full suite.

## After the third review (commits `19fa0465` and `5baec83d`)

Two commits on top of `2e77f341`. The second one can be reverted alone. No approved rule or value was changed and nothing was merged.

**Result.** A test now walks 139,968 states of a smith and finds none in which the week's review chooses both the change and the way back.

| Code under the test | States with both ways chosen | Levels |
|---|---|---|
| `6140e6a3` | 6,526 | 1, 2 and 5 |
| `19fa0465` alone | 2,634 | 2 and 5 |
| both commits | 0 | |

Both states of the review are among the 6,526, and the one at level 2 is among the 2,634, so the test is in the second commit. For the first two rows
I put the test and the split of `look_at` (below) on the old code in a separate checkout, which is gone again. In all of these states the forecast has
a row for the running method only. The review's figures come from such a state too; with rows for both methods the old code had no such state either.

**For the lead: how I read four places**

1. **Room without the aid.** You named the level and the use of aids as inputs, so a smith that makes seven tenths has room for seven tenths: 104 gears
   at level 1 in place of 156.
2. **`wanted` asks the room as written**, as the order says for an expansion. Whether a new workshop uses its aid is not decided at that point.
3. **A maker of machines alone has no rest.** `gear_foundry` had its machine as its rest as well, so the new rule for a tie would have made its gears
   need room. `RecipeSite::rest_of` says there is none.
4. **The mining right limits what is sold, not only the gain.** The review credited the other method with units above the right of the mine. The limit
   is now set where the use is reckoned. This is one step past the two faults of the review; it falls under "for every workshop".

**One path: what was removed**

- `19fa0465`: `Today::sells` and `units_of` (units as written), `gain_at`, the sales inside `Terms` with `RunSales` beside `Use`, and the second way
  through `gain_by`. `RecipeSite::run` decides on the aid and returns the part made, the use and the margin. `Look::working` builds both methods with it.
- `5baec83d`: the room at level one in `lines_that_sell`, and the first output read as the rest in `used_by`. Every room is now asked by
  `has_room_for`, for a run at its level times its part.
- The aid is weighed a run, not a week, as `unit_margin` did, so the choice is the same in both looks.

**Left, because they measure something else**

| Place | Why |
|---|---|
| `Lines::aid_gain` in the week's production, requests and remote sale | It decides on this week's aid with the real grades, prices and cash |
| `production/job/output.rs` | It is what was really made |
| `plan_for` and the capacity in the forecast | They compare what the market took with full runs; the plan is a share of runs |
| `right_covers`, `yearly_capacity` | They count as written, as production does when it plans a mine's allowance |
| `MethodShares`, `has_output_room` | The worth of a trade, and the space of a store |

**The small ones.** A saved method turn below -1 and a forecast version outside 1 to 4 are refused (`19fa0465`). A recipe with several outputs whose
machine stands first is refused at load (`5baec83d`).

**What each test did before its change**

| Test | Before |
|---|---|
| `a_thrifty_smith_does_not_pay_twice` | failed: 16,184 and 6,518 |
| `what_is_made_without_the_aid_is_what_is_sold` (cooperage, thrifty and with no aid in reach, both ways) | failed |
| `a_mine_counts_what_its_right_covers` | failed with the limit taken out |
| `a_method_taken_up_after_the_save_is_refused`, `plans_of_recipes_come_back_from_a_save` (new cases) | failed |
| `a_larger_smith_finds_the_same_room_after_the_change` | failed: 147,262 and 6,303 |
| `a_larger_workshop_has_room_for_more`, `an_expansion_has_the_room_of_its_next_level` | failed |
| `a_machine_before_what_else_a_recipe_makes_is_refused` | failed |
| `a_smith_wanted_the_same_for_both_runs_for_the_tools` | written after the repair; fails with the old tie |
| `a_smith_without_its_aid_finds_room_for_fewer_gears` | written after the repair; fails without the part |
| `a_foundry_sells_the_machines_of_today` | passed; fails with the tie repaired and reading 3 left out |
| `way_back::a_change_is_not_undone_at_the_same_state`, `way_back::nor_where_no_aid_is_in_reach` | failed on `6140e6a3` and on `19fa0465` |

Eleven rules were then turned back one at a time, and each made at least one test fail. For the room without the aid none did at first, which is why
that test was added.

**The grid** (`eras/review/tests/way_back.rs`, about 3 seconds for each of its two tests)

- Three habits; levels 1, 2 and 5; aids in reach and not; tools, gears, iron, lumber and charcoal at 0.9, 1.0 and 1.1 of usual, all by all; plans of
  1000 and 500 permille for the tools and 1000 and 100 for the gears; 0, 130, 200 and 100,000 gears; the other method with makers there and without.
- It calls `Review::choices_of`, which `look_at` now goes through. Whether the owner can pay is not part of it. Missing machines count as a choice.
- It does not cover the methods of eras 3 and 4 or other types, and prices further from usual are not in it.

**Checks**

| Check | Result |
|---|---|
| `19fa0465`: `eras`, `recipe_profit`, `investment`, `method_review`, `method_change`, `methods` | 148 run, 148 passed |
| `5baec83d`: the same with `machines`, `forecast`, `era_founding`, `eras_shut`, and `eras`, `facility_eras`, `database` of fes-data | 260 run, 260 passed |
| fmt, clippy (all targets, all features), on each commit | clean |
| Full suite, a run over years | not run |

- The player's view of the methods shows other gains for a smith above level 1, as it reads `weekly_gain`. No field changed, so the client needs nothing.
- `RecipeSite::run` reckons the outputs once with the aid and once without, where it was once before. The investor calls it for every start it weighs.
  The cost was not measured.

**Files.** fes-data: `database.rs`, `tests/eras.rs`. fes-sim: `agents/recipe_profit.rs`, `agents/eras/review.rs`, `agents/investment.rs`,
`agents/orders.rs`, `agents/facilities.rs`, `testing/eras.rs`; tests in `eras/review/tests.rs`, `eras/review/tests/way_back.rs`, `recipe_profit/tests.rs`,
`investment/{aid,margin,method,right}_tests.rs`, `tests/method_review.rs`, `tests/methods.rs`.

## Proposal for N3 (commit `9ebce725`)

One commit on top of `2cfd304c`; it can be reverted alone. Spec and plan are untouched. After a revert, saves written with it (version 4 of the
forecast) can no longer be read. Whether N3 changes is still the user's to say.

**For the lead first**

1. **No loop is left at ordinary prices, but I got there by the fourth reading, not the first.** (The third review found loops at
   ordinary prices that this look did not hold: thrifty owners, level 2, and a forecast with the running method alone.) The order was to say so and stop when loops are
   left at ordinary prices. My first reading left some, and I did not stop: I changed what a gain counts three more times and looked again each
   time. The table below has all four, so the number of the last one is not the number of a single try.
2. **What is built also changes the tools, not only the gears.** A smith that runs for its gears used to count its hand tools whole while they had
   room; now they count at no more than their own plan. That is decision 10 read for each good, and it is stricter than N3's second sentence alone.
3. **An accepted test has a new set-up.** `what_lies_unsold_today_is_not_sold_by_an_older_method` had 1,000,000 hand tools on the shelf and a plan of
   1000 permille, which was the plan of the gears then and is that of the tools as well now. The plan of the full shelf is 100 permille now. Its two
   expected values are the old ones; a third case (100 permille, empty shelf: a tenth of the tools) is new. In the old set-up the tools would count
   whole. The forecast takes the shelf off the need, so I expect that state only where other markets of the same purse lack more than lies there.

**What was built**

- `RecipePlan` keeps `asked` (the machine alone) and `rest`; `plan()` is the greater. Production and the demand for the smith's inputs follow
  `plan()`. `gear_foundry` is as before. `lathe_works` e4 also makes a machine and a rest, so its plan follows the rule too.
- Founding, expansion and `is_first_maker` read `asked_plan`. So where tools are short and gears lie unsold, no smith of era 2 or later is
  founded, only one of era 1.
- The review: `Use` is the greater of the two uses, by the same rule for today's method and the other one. Without a row the machine follows rule 2 of
  the second repair and the rest reads the plan of the cell.
- `RunSales` says what a gain counts: the good it runs for whole; the other one at its own share of the runs and only while its shelf has room. With
  equal uses both count whole (changed after the third review: the machine needs room then).

**What a gain counts: do decision 10 and N3 cover the gears?** Together yes, neither alone.

- N3's second sentence alone counts the gears whole until 26 weeks of them lie unsold (156 at 6 a week), so gears nobody buys would count until then.
- Decision 10 speaks of the first output. Read for each good, it holds the gears to what their market takes. That is what is built.
- Not covered: a market that asks for gears where nobody makes them still counts as one that takes all (rule 2 of the second repair).
- Unsold gears cost more than the review says: the output wage is paid on all that is made (`job.rs`), about 2,250 a week for 6 gears at the
  usual price, and the review counts it for the sold part only. It was so for unsold tools before.

**`has_output_room`: a full shelf of gears does not stop the tools in practice.** The check does ask for room for every output, but the room is
`i32::MAX` less what lies there and is reserved (`lots/intake.rs`). At 6 gears a week that takes about 358 million weeks, at 60 a week about 36
million. So the gears pile up and their price falls. Reckoned from the code, not run; nothing changed there.

**The wide look** (thrown away again; level 1, calculating owner, every pair of methods of `gear_foundry` and `toolsmith`; a loop is a gain both ways).
The coarse grid is that of the second repair, 12,960 states. The fine one has more plans, shelves and a price of 1.1 times the usual, 205,440 states.

| What counts beside the good it runs for | Coarse: loops | all prices usual | Fine: loops | all prices usual | prices 0.9 to 1.1, charcoal usual |
|---|---|---|---|---|---|
| Before the proposal | 420 | not counted again | not run | | |
| 1. Whole while there is room; equal uses run for the machine | 1,072 | 24 | not run | | |
| 2. The same; equal uses run for both | 136 | 4 | not run | | |
| 3. The same; both only from the least plan on | 0 | 0 | 1,520 | 30 | 270 |
| **4. Built: at its own share, while there is room** | **346** | **0** | **7,600** | **0** | **0** |

- Reading 3 looks best on the coarse grid and is not: with 400 gears on the shelf e3 has no room for them and e4 has (26 weeks of 10 and of 16).
- Reading 4 has more loops in all than reading 3. I chose it because it is the one that does not count gears nobody buys, and for ordinary prices.
- All that are left are `toolsmith`, every pair of eras. With charcoal at the usual price each of them has hand tools or gears at half the usual
  price or at twice it. The grids have nothing between 0.5 and 0.9 or between 1.1 and 2, so where they begin is not known.
- With charcoal at four times the usual price 8 (coarse) and 104 (fine) have both goods within 0.9 to 1.1: e1 with e2, tools planned at 500 to 799
  permille, gears at 100. One of them: 19,949 a week there, 1,125 back.
- In 226 (coarse) and 5,584 (fine) both ways repay the works in eight years. I did not trace the far ones to a cause, and none was run in play.

**Tests.** Each rule was taken out alone and the tests run again:

| Taken out | Failed |
|---|---|
| Plan by the machine alone; by the rest alone | 4 of 42; 4 of 42 |
| Inputs by the machine alone | 1 of 42 |
| The rest left out of `plan_of` | 3 of 42 |
| The plan of a cell is that of its first output | 1 of 41 |
| Refusal of a plan of the rest outside 0 to full; reading version 3 | 1 of 41; 1 of 41 |
| Founding by the machine alone | 1 of 22 |
| Use by the greater of the two | 4 of 22 |
| The other good needs room; counts at its share | 2 of 22; 4 of 22 |

- The first run of this found a gap: with rule 1 taken out of `RecipePlan::plan` all 41 passed, as `plan_of` reckoned the greater one a second time.
  It is reckoned in one place now, and `a_toolsmith_asks_for_iron_by_what_is_wanted_more` is new for the inputs.
- Tools wanted and gears little, and the other way round: `a_toolsmith_runs_for_what_is_wanted_more`. Founding:
  `a_founder_reads_the_plan_of_the_machine_alone`. What counts: `a_smith_counts_for_the_good_that_sells_more`.
- No way back: `no_two_methods_are_each_better_than_the_other` has 24 more states at usual prices, those of the table of the second repair among them.

| Check on the committed code | Result |
|---|---|
| `eras`, `recipe_profit`, `investment`, `machines`, `forecast`, `method_review`, `method_change`, `methods`, `era_founding`, `eras_shut` | 211 run, 211 passed |
| `old_save`, `utilisation_wages`, `metals_smith`, `metals_alchemy`, `systems_finance_c` | 39 run, 39 passed |
| fmt, clippy (all targets, all features) | clean |
| Full suite, client, a run over years | not run |

## After the second review (commit `bfb05040`)

**A loop is left that the two rules do not end; it needs a decision of the lead.** Both rules are built as ordered, no number is tuned, and the
ordered test (each machine in glut and short) finds no loop. A wider look, thrown away again, found one between the two states: the forecast
plans the gears below the least plan, and still their price is at or above the usual one and the shelf has room. That is a small steady demand.

- Pair: `toolsmith` e1 with e2, e3 or e4. `gear_foundry` never.
- Why: with e1 running there is no row, so a market that asks counts as one that takes all (rule 2). With e2 running its own row says how
  little that is. The question "is it asked for" has no amount.
- Figures: level 1, calculating owner, all goods at their usual price, both shelves empty, hand tools planned in full. Gain a week there and
  back, against works of 250,000 (repaid from 601 a week on):

| Plan of the gears | Pair | There | Back |
|---|---|---|---|
| 100 permille | e1, e2 | 112,351 | 29,805 |
| 100 permille | e1, e3 | 246,951 | 16,344 |
| 100 permille | e1, e4 | 403,902 | 648 |
| 500 permille, 600 hand tools on the shelf | e1, e3 | 12,950 | 16,325 |
| 700 permille, 600 hand tools on the shelf | e1, e3 | 12,950 | 4,615 |

- Looked at: plans of 100, 500, 700, 850 and 1000 permille, prices of 0.5, 0.9, 1 and 2 times the usual, 0, 200, 600 and 1,000,000 on the
  shelf, for hand tools and gears each, charcoal at the usual price and at four times it. 420 loops, every one in the state named above; in
  416 of them both ways repay their works in eight years.
- That it lasts in play is read from the price step, not run: with demand and supply equal the price goes to the usual one, and `is_short` takes
  that as short. A shelf that stands empty because nobody asks at all is at the usual price too, so there e1 still pays for e2 once.
- A way out, not built: let such a machine count for the units its market asks for a week (`weekly_demand` and the bids) over what a run makes,
  whole from the least plan on. Both looks would then use the same amount.

**What was built**

1. `DemandForecast::plan_there`: the plan of the recipe's own row, else of the busiest row of the cell that makes the same machine. `plan_of`
   asks it first. This holds for a founding and for the first quarter of work after a change too, as both read `plan_of`.
2. `RecipeSite::is_asked_for` is the test taken out of `wanted`; `is_first_maker` says that no row stands for the machine. `Look::used_by` lets
   such a method count whole only where it is asked for, else for the units of the machine that today's method sells.
   My reading: "room" is measured for a workshop of the level it has, as `wanted` does for a founding or an expansion.
3. Saves: a plan of a row or a cell, or a use, outside 0 to full capacity is refused; so are rows by recipe that repeat or are out of order,
   and a `method_turn` after the turn of the save.

**Tests**

- `no_two_methods_are_each_better_than_the_other`: all pairs of the two kinds; short, just below the usual price, and with a full shelf, for
  each of the two goods. It asks for a gain, not for a repaid cost, so it is the stricter one. It passes without rule 1 too: in these
  states rule 2 alone ends the loop.
- `a_new_way_to_the_same_machine_finds_its_makers_plan`, added for that: gears that are asked for but planned low, `gear_foundry` e3/e4 and
  `toolsmith` e2/e3/e4. Without rule 1 e3 and e4 of the foundry are each better than the other (845,604 and 437,169 a week).
- `a_smith_takes_up_gears_only_where_they_are_asked_for`, by the look itself; `methods::a_new_maker_plans_as_the_others_of_its_machine`.
- `era_founding::gears_left_in_the_store_are_sold_and_not_built_in`: by the player and by the investor. The aid is taken out of the bakery's
  recipe for it: in the shipped data only `transmutation` e4 does not use its machine as an aid as well, so elsewhere the store keeps them.
- `method_review::a_method_taken_up_after_the_save_is_refused`; more cases in `a_plan_of_no_recipe_or_market_is_refused` and
  `plans_of_recipes_come_back_from_a_save`. `methods_come_back_from_a_save` had methods of weeks 7 and 9 in a save of week 0; it is week 9 now.

| Check | Result |
|---|---|
| The tests of these places and their neighbours: `eras`, `recipe_profit`, `investment`, `machines`, `forecast`, `method_review`, `method_change`, `methods`, `era_founding`, `eras_shut` | 208 run, 208 passed |
| Rule 1, the save checks and the order of buying and selling the gears, taken out in one build | 23 run, 5 failed, as meant |
| The investor's order alone and the plan of a cell alone, which the build above hid behind an earlier failure | 2 run, 2 failed, as meant |
| Rule 2 taken out; only `is_short`; only `has_room_for` (before the test for rule 1 was added) | 14 run, 2 failed, each time |
| Rule 1 alone; both rules | 15 run, 1 failed; 15 run, 3 failed |
| Client, full suite | not run |
| fmt, clippy (all targets, all features) | clean |

## After the review of package C (commit `8f488471`)

1. **A loss is not a price to pay for** (finding 1): the present method counts at no less than 0. The upkeep stays whole on both sides; the
   comment at `gain_at` now says why (hands saved in a full market are no gain, M2), not that an idle workshop pays it.
2. **One measure for both methods** (finding 2): the present method is used whole from `investment_min_plan` on, else at its plan; another one
   whole from there on by its own plan, else for the units of today. `Look::today` holds the recipe, its place and its use.
   This is the lead's new last sentence of decision 10; **the plan's text still has the old one**, I did not touch it. Decision 1 below ("the
   present one at its plan") is overtaken by it.
3. **A workshop that pays for itself** (finding 3): the start of its books moves with the coins. With a group as payer nothing moves.
4. **Shares of a week** (finding 4): counted before the first change of the week, if nobody asked before.
5. **The plan of a cell** (finding 5): `Makers::sells` is the plan for the first output alone where the makers run for machines; it goes to
   `plan`, the machine's own plan stays in `by_recipe`.

**One reading to confirm.** "Old quantity" in the rule of finding 2 is what a run of the present method *sells*, not all it makes. The two
differ only for a maker of machines: a smith of era 2 makes 12 hand tools beside its gears, and `unit_margin` counts them only while their
market has room. Read as "makes", the older method would count at full use for 8 hand tools that lie unsold today, though finding 5 has just
made their plan low. It follows the test the order names ("those the workshop sells today"). `what_lies_unsold_today_is_not_sold_by_an_older_method`
holds it; to undo it, count the outputs in `Today::sells`.

No repair conflicts with a rule of the design that I can see.

| Check | Result |
|---|---|
| `eras`, `investment`, `machines`, `production::seed`, `method_review`, `method_change`, `methods`, `era_founding`, `eras_shut`, `usual_prices` | 203 run, 203 passed |
| `forecast` and `old_save`, as neighbours of findings 5 and 8 | 31 run, 31 passed |
| Findings 1 to 5 and 8 taken out again in one build, `eras::review`, `eras::change`, `method_review` and the new test of `methods` | 38 run, 12 failed: every new test, nothing else |
| fmt, clippy (all targets, all features) | clean |

The new tests: `a_smaller_loss_is_no_gain` (1); `a_new_method_sells_the_units_of_today_below_the_least_plan`,
`both_methods_count_whole_from_the_least_plan_on`, `a_worse_method_is_no_gain_at_any_plan`, `what_lies_unsold_today_...` (2);
`a_workshop_that_pays_keeps_its_profit`, `a_workshop_that_pays_for_itself_had_no_bad_year` (3, the second with the tax, in week 30 and in the
week of the tax); `a_change_does_not_move_the_shares_of_its_week` (4); `methods::the_plan_of_a_cell_is_that_of_its_good` (5).
`a_full_market_gives_no_gain_from_more_of_the_same` follows the new rule. The set-up `toolsmith` moved to `testing/eras.rs`, two files use it.

The numbers under "For the balancing list" were read by the old rule and were not read again.

## What was built

- `agents/eras/review.rs`: `MethodReviewSystem` (`agents.method_review`, Finance, `LATE + 14`). It returns at once when the last era is 1.
- `agents/eras/shares.rs`: `MethodShares`, built by the first who asks in a week (`of_week`), never saved.
- `RecipeSite::after_change` (the shelf, plan and stock as they are once a workshop runs a recipe) and `gain_at`. The player's command and the
  preview of Task 8 use `after_change` too.
- `mining_rights::right_covers`: the part of a year's work of a coin metal mine that its right allows by a method.
- `TradeState.wishes`, saved in `agents.eras`. The forecast adds them to `industry` of the cell and clears them.
- `tests/common/place.rs`: the test world `Place`, moved out of `tests/method_change.rs` unchanged.

## Decisions

1. Gain a week = the new method at what decision 10 lets it sell, less the present one at its plan. A margin below nothing counts as standing
   still, so only the upkeep is left. Once an input has failed the present method counts 0.
2. The quantities of decision 10 are the sums over all grades of the good that is asked for. A method that makes a good the old one did not
   make sells nothing of it in a full market.
3. A gain of 0 or less never leads to a change, even at a cost of 0.
4. A coin metal mine without a valid right sees no gain in either method.
5. No group: calculating, and `working_cash_need` stays in the till. A group keeps `group_start_cash` of its kind. A state enterprise is
   calculating whatever its habit says. A habit not drawn yet is drawn from the seed and not stored. Groups that may start nothing and groups
   of the player do not decide.
6. Bonds are sold only if they bring all that is missing; that is worked out before the sale. Each buyer's part is rounded down, so the face is
   the smallest that brings the need. The money is reached through `offered`, `CompanyRooms::room` and `raise` alone; `offers.funds` is not read.
7. An owner asks for machines only if it would change with them (repays, habit, can pay at the price of the nearest market) and took nothing
   else that week. Only the best such method asks.
8. The shares are built only when a customary owner weighs a method that repays. A trade outside of all nations has a bucket of its own.

## Checks

| Check | Result |
|---|---|
| New and changed tests (17 in `method_review`, 9 unit tests, 21 in `method_change`) | 47 run, 47 passed |
| Rules taken out one at a time (right, failed input, thrifty without bonds, state without bonds, reserve, working cash, asking only if able to pay, wishes in the forecast) | each makes a test fail |
| fmt, clippy (all targets, all features) | clean |

`one_and_eight_workers_agree` and `a_save_between_two_reviews_goes_on_the_same` give every group coins and every market gears first. Without that no owner changes
in the sample world, and the tests would compare nothing.

## For the balancing list

In the sample world, left alone for 60 weeks with era 2 known everywhere, **no owner changed and none asked for gears** (307 looks, read once from a
debug print that is gone again):

- 112 looks found no method to weigh, for the most part because an input of the newer method was on no shelf in reach.
- 195 weighed one. In 67 of them it would have repaid, nearly all in the first weeks; later the gain is about 0.
- In none of the 67 did the owner hold the cost: 58,442 at most above its reserve, against 540,000 to 790,000. Bonds did not bring the rest.

What stopped the 67 (the same run repeated once on `c542d9f9`: again 307, 195 and 67; none weighed two methods that repay):

| Reason | Looks |
|---|---|
| No borrower: a workshop without a group | 0 |
| No borrower: a thrifty owner | 1 |
| No borrower: a state enterprise | 3 |
| Room below what is missing (in all 12 the offers were too small as well) | 12 |
| Room enough, offers of that week below what is missing | 51 |
| None of these, the rounded parts included | 0 |

| Median | Looks | Coins | Lowest to highest |
|---|---|---|---|
| Cost | 67 | 540,000 | 540,000 to 790,000 |
| The owner's coins above its reserve | 67 | -49,070 | -1,669,730 to 58,442 |
| Room | 63 with a borrower | 1,050,000 | 74 to 5,291,554 |
| Offers | 63 with a borrower | 424,679 | 233,729 to 559,508 |

So the offers of the week were too small in all 63 looks with a borrower: what was missing had a median of 624,903. The nearest look lacked
40,098. In all 67 the gears themselves were on no shelf either, so the cost is what they would cost at the price of that market, and with the
money the owner would have asked for them, not changed.

As an owner who cannot pay does not ask, no demand for gears starts either. The sample world is poor and small; the free world was not
measured. Worth a look before the values are set.

## Not done, not checked

- The full suite, by the new order. No 26 weeks comparison: the task does not claim that nothing changes, but at last era 1 the system does nothing.
- `a_house_founds_as_its_owner_may` still waits for `open_farm`.

## For later

- `RIGHT_OVER` in `review.rs` is where Package D puts the rights to a node. `newer_permille` and `value` have no caller yet (Tasks 14 and 20).
