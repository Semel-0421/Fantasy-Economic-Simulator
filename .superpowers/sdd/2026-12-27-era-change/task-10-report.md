# Task 10 report: owners look at their method once a year

Commit `c542d9f9`, parent `8cf42a85`. `origin/rust-port` held nothing new to merge. Model: Opus.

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
