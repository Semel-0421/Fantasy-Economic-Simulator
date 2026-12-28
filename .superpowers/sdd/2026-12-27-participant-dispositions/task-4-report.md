# Task 4: wholesalers (W1 to W3)

Model: Opus.

## Built

- `agents/trade_books.rs`: `TradeBooks` (section `agents.trade_books`, version 1, by group: `margin_step`, `bought`, `bought_before`, `bought_coins`, `unserved`), `margin_permille`, `market_margin`, `DealerTerms` (margin and stock limit of a purchase), `close_week`.
- `markets.rs`: `dealer_margin`, `dealer_offer(retail, permille)`. The margin is rounded up and never under `LEAST_DEALER_MARGIN`.
- W1 on every path: the bids for households (`WholesaleBids::at` and the merchants' pass), the bids for facility lacks, `dealer_bid` of a seizure, the ventures' choice of cargo, the player's sale and `views::sell_offer`.
- Stock: a dealer buys for the households until its own units on the shelf reach 4 or 12 weeks of the projected sales.
- W2 and W3 at the end of a quarter, in this order.

## Repairs after the check (commit `d28e5e76`)

1. **`trade_books::close_week` stands directly before `fiscal::close_week`**, so the dealers' tax is in the week's receipts. It has to stand before `local_rule::close_week` (Task 2) too when the branches are joined: that function counts a house's share of this tax.
2. **The households are paid by `TransferKind::Dividend`**, not by the plan's `ProfitShare`. `ProfitShare` is the settling between a company and its members: `is_internal` leaves it out of the group's accounts, and `boundary_line` has no line for it. The kind carries no rule.
3. **A dealer that bought nothing in the quarter pays nothing out** (lead). Spec and plan say it in both languages (commit `59bc6cc6`).

Two new tests, both seen to fail first: `a_payout_is_in_the_week_s_receipts_and_in_the_dealer_s_account` runs the same last week of a quarter twice, once with a dealer that needs all its coins, and compares receipts, nobles' shares and the dealer's account; `an_idle_dealer_keeps_its_coins_and_buys_again`. In `the_hoard_goes_to_the_market_it_serves` and `an_indebted_dealer_pays_nothing_out` the dealer has bought units now. Tests of the touched code: 1,017 passed, 0 failed.

**For the balancing:** a dealer that buys nothing for many quarters keeps its coins, so L1 stays open for idle dealers. Watch how many there are.

## Decisions

1. **New key `wholesale.margin_max_steps` = 2**, in the code and both `config.csv`. The plan says "twice at most" and names no key, and its constraints allow no number in code.
2. **Only a wholesaler has a dealer's type.** A trading company can stand as the dealer in a facility's wholesale and has a style of 0 to 2 of another meaning. It keeps the fixed least margin and no stock limit.
3. **The stock target limits the bids for households only.** Bids for facility lacks are limited by the lack itself. A good without household sales would otherwise have a target of 0 and never be bought for a workshop. A seizure is limited by the room it had before.
4. **"Buyers went unserved"** is `WeekDemand::wanted` in any cell of the dealer's market in any week of the quarter: a wish no shelf in reach filled, or an input line short. It includes a workshop that could not have paid.
5. **"Its opening coins"** are `group_start_cash`, which is 0 for a wholesaler today. So the keep has no floor; repair 3 answers this.
6. **Who owes pays nothing out:** an open debt of the contracts, an open claim for goods in custody, or a group that may do no new business.
7. The quarter's first count has no quarter before it, so the first reaction comes after the second quarter.

## Checks

- 11 new tests before the repairs: 4 in `tests/wholesaler_types.rs`, 7 in `trade_books_tests.rs`. Every test was seen to fail on empty functions first.
- All that the plan names are there. `every_path_to_the_dealer_asks_the_same_margin` covers the player and a venture; households, the merchants' pass, facilities and seizures are in `projection_seizure_and_facility_ask_the_same_margin`, since they are not public.
- Tests of the touched code (partnership, liquidation, resale, markets, seizures, ventures, scenarios, credit, saves, build, views): 688 passed, 0 failed. fes-data whole: 187 passed.
- `cargo fmt --check` and clippy with `-D warnings` clean.

## Older tests touched

| Test | Reason |
|---|---|
| `partnership/{property_tests,week_tests,rig}.rs`, `exits/credit/tests.rs`, `exits/liquidation/tests.rs` | `dealer_offer` takes the margin; they pass 0, as the plan says |
| `markets.rs`, unit tests of the bands | the margin is an input now, drawn from 0, 20 and 80; the bound became stricter (`<= most`) |
| `scenario_money.rs`, `the_protected_price_covers_only_the_first_purchase` | set-up only: the dealer holds 20 units of the good after the opening, more than 4 weeks of sales, and no longer buys. It has no type in this test now. All that the test checks is unchanged |
| `purchase_cancel.rs`, `window_property_mixed_trades_settle_as_recorded` (commit `afbdedcf`, found by the whole suite after Task 11) | set-up only: at the end of week 13 the dealers of the test gave their market what the trades had brought them, a flow the test does not expect. They need all their coins now (`closing_window`). The journal is already closed then, so the payout cannot be read from it |

## Not checked

- The whole suite and 1 against 8 workers: see the report of Task 11.
- How large the hoards are, and how often a market counts as unserved. With decision 4 that may be nearly always in a poor place; the margin then hangs on the units bought alone. The plan names no run for it.

## For later tasks

- The repair of Task 1 (`ac3a0e6f`) is on this branch too, without its report file.
- `Elem` has `i8` and `bool` now, for columns of `native_table!`.
