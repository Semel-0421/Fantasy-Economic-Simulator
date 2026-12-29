# Task 10 report: owners look at their method once a year

Commit `c542d9f9`, parent `8cf42a85`. `origin/rust-port` held nothing new to merge. Model: Opus.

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
