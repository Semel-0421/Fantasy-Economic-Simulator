# Task 11 report: usual prices follow the cost of making

Commit `908b0337`, parent `b4811038`. Model: Opus.

## A question for the lead (nothing waits for it)

`wholesale_retail` (`agents/demand_forecast.rs`, line 592 at the plan's commit, 622 now) stands in the plan's table under
"keeps the base price", so it does. By the rule the table states it would belong to the other side: it does not ask how
much is wanted, it is the price at which a dealer expects to sell in a market where nobody asked last week, and the
dealer's bid is worked out from it. Once a figure is well under 1000 a dealer bids too much in such a market. At (1, 1)
there is no difference. **Shall it take the usual price?** It is one word in one line.

## What was built

- `economy/usual_prices.rs`: `usual_price`, `method_figure`, `close_year`, `at_start`. The sums over the workshops stand in
  one private type (`Costs`), which `close_year` and `at_start` share.
- `TradeState.figure` by base good (`agents.eras`, still version 1), `MarketStore.good_usual_price` by graded good, set in
  `apply_eras`. `EraSystem` closes the year at each new year but the first week of the world, before the doors.
- What the markets know of the eras moved out of `economy/markets.rs` into `economy/markets/eras.rs`: `markets.rs` has 953
  lines (995 before).
- The start price of a cell is the usual price.

## The readers

| Reader | Takes |
|---|---|
| `pricing/reprice` (pull), `production/job` and `job/crop` (wage), `requests/post` (the same wage foretold) | usual |
| `recipe_profit`: wage, investor's gate, and the royalty | usual |
| `asset_prices::weekly_earnings`, `places::add_prices`, `subsidies`, `state_projects::output_dearness` | usual |
| `contract_system::anchor_of`, `requests/town::anchor_price` | usual |
| `merchants/job_search` (rumours), `merchants/job_freight` (worth at the deadline without a market) | usual |
| `intermediation/custody/freight`, `intermediation/relocation/assets` (worth without a market) | usual |
| `layout::fill_cell` (start price) | usual |
| `pricing/consumption`, `pricing/fresh`, `demand_forecast::at_anchor` and `weekly_order`, `bid_pass`, `merchants/needs` | base |
| `demand_forecast::wholesale_retail` | base, see the question |
| `order_system::Ask::units` (goods made to order; not in the plan's table) | base: how much is ordered at a price |
| `commands/licenses`, `policy_system::add_trade` | base (S2) |
| `views::goods` | base; the client gets the usual price when it is refitted |
| `start/balances` (a worth without a market, and the wages of a season; not in the plan's table) | base until Task 12, which changes that file |

**The dispositions code** brought no reader of its own: nothing it added names a base price. It reads market prices, or one
of the readers above, `wholesale_retail` among them. The same holds for the other stream's branch at `856958aa`.

## Decisions

1. `at_start` counts each type of the start once, at level 1: the function sees the data and no world. The first new year
   then moves a later start toward the true mix by the usual step.
2. The floor holds for a start as well.
3. The royalty is counted at the usual price (R12 says so); it stood in the same line as the wage.
4. A row of the save with a figure under 1 is refused.

## Checks

| Check | Result |
|---|---|
| New tests | 16 in `tests/usual_prices.rs`, the eleven of the plan among them, and `a_market_is_short_by_the_usual_price` beside `recipe_profit` |
| Nothing changes at (1, 1): sample and free world, seed 42, parent against this commit, every section of the save | after 26 weeks and after 56 (one new year): 79 of 80 and 80 of 81 sections byte for byte equal; the one left is `agents.eras`, which has the new column |
| Neighbouring tests (markets, production, contracts, merchants, custody, investment, eras, commands) | 1,419 run, 1,418 passed; the one that failed is repaired below |
| Mutations: base price in the pull, the wage, the start price, the anchor of a town, the investor's gate; usual price in the wish of households; metals not held fixed; no weight by size | nine tests fail, each fault is seen by at least one |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |

Older tests changed:

- `a_damaged_section_of_doors_or_nodes_is_refused` spoilt the last byte of the section, which now belongs to a figure. It
  spoils a door by its place, and a figure as well.
- Tests that give a good another base price by hand now go through `testing::eras::set_base_price`, which sets the usual
  price with it: before, one column was the anchor of everything.
- `make_dear` asks a multiple of the usual price, as its name says.

Not run: the whole suite (once, after Task 12), any world of several years.

## For later tasks

- Task 12: `TradeState::at_start` already gives a later start its figures, and markets open at them. `start/balances` has
  two base prices to turn into usual ones.
- Task 14: the royalty of `Terms` is counted at the usual price; the weekly payment has to use `good_usual_price` too.
- Client: a usual price in the view of goods, to show what a good costs now against what it cost.
