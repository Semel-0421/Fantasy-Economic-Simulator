# Task 10 report: owners look at their method once a year

Commit `c542d9f9`, parent `8cf42a85`. `origin/rust-port` held nothing new to merge. Model: Opus.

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

As an owner who cannot pay does not ask, no demand for gears starts either. The sample world is poor and small; the free world was not
measured. Worth a look before the values are set.

## Not done, not checked

- The full suite, by the new order. No 26 weeks comparison: the task does not claim that nothing changes, but at last era 1 the system does nothing.
- `a_house_founds_as_its_owner_may` still waits for `open_farm`.

## For later

- `RIGHT_OVER` in `review.rs` is where Package D puts the rights to a node. `newer_permille` and `value` have no caller yet (Tasks 14 and 20).
