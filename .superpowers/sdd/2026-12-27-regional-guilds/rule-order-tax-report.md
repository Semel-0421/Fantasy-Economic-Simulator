# Decided rule 2: the luxury tax on orders (belongs to R5, package C)

## Please look at these first

1. **The seller's books show the rest, at the shop they show the whole.** You asked that the seller's books show what they received, so the goods record of an order carries the reward less the tax. A shop sale records the price with the tax in it, and the company tax counts that. An ordered sale is therefore taxed on what came in, a shop sale on a tenth more. I followed your words and did not touch the shop.
2. **`RequestView.reward` is the reward before tax**, and so is the table of the player. The player who takes an order for a luxury gets a tenth less than the board says. A line for it belongs to the client.
3. **A house's part can never be taxed today.** A lord adds only for necessities, which pay none. The rule stands in the code and has a test.

## Built

No key, no saved field, no new number.

- `purses_systems.rs::luxury_tax(services, node, spent, necessity) -> (due, receiver)`: the one computation. `settle_spending` and the orders call it; the literal pair of rate and `state_account` in `settle_spending` is gone.
- `requests/purse.rs`: `Request::luxury_tax(world, services, coins)` takes the households' part of the coins by the same split as every payment out of the account (`parts_of`, shared with `take_out`), nothing for a necessity.
- A workshop's order has no households' part, so it pays none.

**Where orders pay (five places, one function):**

| Way | Place | How |
|---|---|---|
| A maker's output | `requests/makers.rs::sell` | `settle::pay_seller` |
| The player | `requests/player.rs::deliver_player_lot` (now takes `services`) | `settle::pay_seller` |
| A merchant's or carrier's lot | `merchants/job_requests.rs::deliver_lot` | `DetailedJob::pay_seller` |
| A maker's own load that arrives | `merchants/job_orders.rs::receive_part` | `DetailedJob::pay_seller` |
| Flows of places without detail | `merchants/flow_requests.rs::take_goods` | once a flow, before tolls, wage and carrier |

There are two `pay_seller` because the detailed job holds no world: it gets the tax as a closure (`OrderTax`), like the guild of a facility. A maker that fills its own order sells nothing and pays none, as before.

**Who weighs an order:**

- Flows do (`source_at`, `quantity`, `freight_margin`): the reward is now counted after the tax. They must, since the source gets its full price and the tax comes out of the margin.
- Merchants weigh a lot of the board against a trip (`job_requests.rs`, rough profit and `weigh_source`). The shop side of that comparison does not count the luxury tax, so both sides are before tax; left alone.
- `economy/markets.rs`, `intermediation/agency/offer.rs` and `demand_forecast/bid_pass.rs` count the tax of the shop, and none of them weighs an order.
- Makers fill orders before the shelf without weighing.

**Statistics:** `macro_accounts/lines.rs` puts a tax out of an order's account on the line of the households (it stood on "other").

## Tests

New: `requests/tax_tests.rs` (4): the same spending in the shop and by order sends the same tax to the same purse; a necessity pays none; what a house added is not taxed; an order that ends unfilled gives all back and pays none. `tests/order_tax.rs` (4): a merchant, a flow, a flow that leaves an order the tax makes worthless, the player; each with coins counted every week. `makers_answer::the_makers_get_the_rest_when_the_luxury_tax_is_paid`.

Before the rule 7 of these 9 failed. The two others (a necessity, an unfilled order) held already and must go on holding.

Older tests changed:

| Test | Why |
|---|---|
| `custody_transit_tests/order_tests.rs` (2 expectations) | the town's order for a luxury paid the maker 50; now 45, and 5 to the state |
| `makers_answer.rs` (helper `sold`) | counts what the order paid, the tax included; the values stay |
| `requests_reward.rs` (helper), `carriage_tests.rs`, `detailed_freight_tests.rs` | follow the changed signatures |

## Checks

- `order_tax`, `makers_answer`, `tax_tests`, `order_tests`, `requests_reward`, `requests_player`, `requests_merchants`, `requests_aggregate`, `household_orders`: 84 run, 83 passed; the one that failed counted other sales of the same seller, was corrected and passed with its file (4 run, 4 passed).
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: anything else.

## Older tests that may turn red

`requests_town`, and tests that count what an order for a luxury pays its seller or what the state takes in.

## For the next task

R10 cuts the due inside `luxury_tax` with `collected_at`: one line for both ways. It then needs the world as an argument.
