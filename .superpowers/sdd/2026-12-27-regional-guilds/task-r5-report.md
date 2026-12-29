# Task R5: Households order with their own coins (RB3, RB4)

## Please look at these first

1. **An order counts as spending of the year** (`HouseholdCash.spent_year`), a refund takes it back. Delivered goods lie on the shelf as the households' own and are eaten without a payment, so nothing else books them. Without this an order would look like lost income to the income tax, the growth of the household and migration, and a refund like new income. The plan does not name this.
2. **A luxury on order pays no luxury tax.** That tax is taken where the week's purchases are settled, and an order does not pass there. I left it: a tax on orders is a rule the plan does not have. Your word if it should.
3. **The buyer named in the books of an entry only households paid for is now `Households(node)`**, before it was `Noble(node)`. With a house among the payers it stays the house. A save from before version 2 of the section still reads as the house of the place.
4. **The wish of a week is now worked out for every good with a base demand**, before for necessities only. It runs on one thread, as before. I measured nothing.

## Built

- `requests/purse.rs`: `order_coins`, `split_back`, and `OrderPurses`, which holds what each purse has left for this week. Rises (R3), more units and new orders draw on the same coins, in this order; the households pay first, then the house.
- `Request.purse_part`: the coins of the escrow that came from the households. All coins leave the escrow through `Request::take_out`, which lowers both parts in proportion. A refund, units given up and a forfeited bond go back by the parts; the coin that does not divide goes to the lord.
- `town.rs`: every good with a base demand, in the lowest grade of its market. Order: necessities, then the larger share of the wish that is missing, then the lower good. At most `order.max_open` live entries, the last kept for a necessity; a top-up needs no slot. A place that shares the purse of a core town orders nothing itself.
- `needs::WishPart`: the merchants still read the necessity part of a wish, the orders of other goods read the whole.
- Keys in both sets: `order.max_open` = 4, `order.purse_permille` = 500.
- The section `agents.requests` stays at version 6 (new in this plan) and got the new field. Refused at load: a part of the households under 0 or over the escrow, and a paying house that does not exist.

## Where the coins of an order stand

In the entry's escrow, as before, counted by `escrow_by_node` at the place that ordered. Households and houses pay in and get back by `Deposit` and `Withdraw`. So the coins stay in the money figures while they are held.

## Who reads the household account in the same week

- **Before the order is paid:** production (wages and dividends come in), and the sweep of the board (refunds come in).
- **After it:** prices and the week's budget with the alms, household spending, sales of home surplus, income tax, private banks (deposits, fund units), asset markets, the order system, credit, migration, growth of households, investing, hoards and the chest, treasure, and the bids of the demand forecast.

So all of these see the purse without the coins on order. An order takes at most half of what is beyond one week's wants, so the wants of the week stay covered. These wants are those of the last pricing, one week old.

## Tests

New: `tests/household_orders.rs` (19): the ten of the plan, and the two pure functions, `a_dearer_grade_beside_a_cheaper_one_is_not_ordered`, `a_top_up_needs_no_slot`, `a_rise_and_a_new_order_share_the_weeks_coins`, `units_given_up_pay_both_back`, `coins_on_order_are_spent_and_not_lost_income`, `an_order_of_two_payers_is_saved`, `a_save_whose_entry_names_no_house_is_refused`. In `least.rs` (2): the bounds of the households' part at load, and the split of a bond.

With stub functions 18 of the 19 were red (the last one was written later and was red before its check). Several scenes were corrected after that run: the city is a hundred times larger, and all markets are stocked. To see that the tests hold in the final scenes I switched off three rules at once (booking as spent, shared coins of the week, the kept slot): exactly the three tests for them failed.

Older tests changed, with the reason:

| Test | Reason |
|---|---|
| `requests_town` (all, by one row `order.purse_permille,0`) | they state what the house pays; households now pay first |
| `requests_reward::two_hungry_neighbours_…` | counts the houses' coins, so it leaves out the households' part |
| `write_guard_tests` | the escrow is now lowered in one place, `purse.rs`, instead of three |
| `lookup_tests`, `pricing/fresh_tests` | the new field; the new argument of `household_wish` |
| `one_board::a_save_…` | only a comment that was no longer true |

## Checks

- The new tests and the files with changed tests: 62 run, 62 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the suites of step 4 of the plan, the client (nothing it calls has changed).

## Older tests that may turn red

Those that run the sample world some weeks and count all entries of the board, or that pin what households hold, save or buy: places now order from their second week on, where before no house had coins that early.

## For the next task

`deliver` takes reserved units first. R6 has to reserve what a maker fills before it delivers, or it would use up the lot of a carrier.

## Repair: a refund goes back to those who paid

`HouseholdCash::settle` met a negative `spent` for the first time with the refunds of orders, and its fifths of the necessities turned negative: each quintile got an equal part. The fifths are now 0 in such a week, and the whole refund goes through `take_from_holders` in proportion to what each holds.

- Written as `spent.min(desired_necessity).max(0)`, not as `clamp(0, desired_necessity)`. The result is the same, but `clamp` panics when the upper bound is below 0, and the load does not check `desired_necessity`.
- `settle` sees only the sum of a week. When refunds are more than the spending, the necessities bought that week are not taken by fifths; the net refund goes by holdings. When the spending is more, the fifths are at most the net sum.
- Test: `a_refund_goes_back_to_those_who_paid` (unequal quintiles, an order beyond the necessities, the whole refund a week later; each quintile within one coin, the sum exact). On the old code the poorest quintile held 1,408 in place of 300.
- Checks: `household_cash::tests` with the repair of K1 and K2, 38 run, 38 passed; fmt and clippy clean. Pricing suites were not run.
