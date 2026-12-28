# Task 4: wholesalers (W1 to W3)

Model: Opus.

## Built

- `agents/trade_books.rs`: `TradeBooks` (section `agents.trade_books`, version 1, by group: `margin_step`, `bought`, `bought_before`, `bought_coins`, `unserved`), `margin_permille`, `market_margin`, `DealerTerms` (margin and stock limit of a purchase), `close_week`.
- `markets.rs`: `dealer_margin`, `dealer_offer(retail, permille)`. The margin is rounded up and never under `LEAST_DEALER_MARGIN`.
- W1 on every path: the bids for households (`WholesaleBids::at` and the merchants' pass), the bids for facility lacks, `dealer_bid` of a seizure, the ventures' choice of cargo, the player's sale and `views::sell_offer`.
- Stock: a dealer buys for the households until its own units on the shelf reach 4 or 12 weeks of the projected sales.
- W2 and W3 at the end of a quarter, in this order.

## For the lead: one line of the pipeline

`close_week` stands behind `fiscal::close_week`, as ordered. There **the company tax of W3 enters no week of the national books**: `fiscal::week_receipts` reads the records of the running week only, and it has read them before the dealers pay. The coins reach the treasury, but they are missing in `receipts_year` and so in the expected tax and the bond limit.

Proposal: `trade_books::close_week` directly BEFORE `fiscal::close_week`. All goods records of the week exist by then. It also has to stand before `local_rule::close_week` (Task 2), or a house's share of this tax is missing in its income. It is a move of one line; nothing in Task 4 depends on the present place. I did not move it, because the order names the place.

## Decisions

1. **New key `wholesale.margin_max_steps` = 2**, in the code and both `config.csv`. The plan says "twice at most" and names no key, and its constraints allow no number in code.
2. **Only a wholesaler has a dealer's type.** A trading company can stand as the dealer in a facility's wholesale and has a style of 0 to 2 of another meaning. It keeps the fixed least margin and no stock limit.
3. **The stock target limits the bids for households only.** Bids for facility lacks are limited by the lack itself. A good without household sales would otherwise have a target of 0 and never be bought for a workshop. A seizure is limited by the room it had before.
4. **"Buyers went unserved"** is `WeekDemand::wanted` in any cell of the dealer's market in any week of the quarter: a wish no shelf in reach filled, or an input line short. It includes a workshop that could not have paid.
5. **"Its opening coins"** are `group_start_cash`, which is 0 for a wholesaler today. So the keep has no floor: a dealer that bought nothing for a quarter pays all its coins out.
6. **Who owes pays nothing out:** an open debt of the contracts, an open claim for goods in custody, or a group that may do no new business.
7. The quarter's first count has no quarter before it, so the first reaction comes after the second quarter.

## Checks

- 11 new tests: 4 in `tests/wholesaler_types.rs`, 7 in `trade_books_tests.rs`. Every test was seen to fail on empty functions first.
- All that the plan names are there. `every_path_to_the_dealer_asks_the_same_margin` covers the player and a venture; households, the merchants' pass, facilities and seizures are in `projection_seizure_and_facility_ask_the_same_margin`, since they are not public.
- Tests of the touched code (partnership, liquidation, resale, markets, seizures, ventures, scenarios, credit, saves, build, views): 688 passed, 0 failed. fes-data whole: 187 passed.
- `cargo fmt --check` and clippy with `-D warnings` clean.

## Older tests touched

| Test | Reason |
|---|---|
| `partnership/{property_tests,week_tests,rig}.rs`, `exits/credit/tests.rs`, `exits/liquidation/tests.rs` | `dealer_offer` takes the margin; they pass 0, as the plan says |
| `markets.rs`, unit tests of the bands | the margin is an input now, drawn from 0, 20 and 80; the bound became stricter (`<= most`) |
| `scenario_money.rs`, `the_protected_price_covers_only_the_first_purchase` | set-up only: the dealer holds 20 units of the good after the opening, more than 4 weeks of sales, and no longer buys. It has no type in this test now. All that the test checks is unchanged |

## Not checked

- The whole suite and 1 against 8 workers: after Task 11.
- How large the hoards are, and how often a market counts as unserved. With decision 4 that may be nearly always in a poor place; the margin then hangs on the units bought alone. The plan names no run for it.

## For later tasks

- The repair of Task 1 (`ac3a0e6f`) is on this branch too, without its report file.
- `stats/aggregate.rs` counts `ProfitShare` as internal, so the flow accounts of the groups leave W3's payment out, as they do for the partners' shares.
- `Elem` has `i8` and `bool` now, for columns of `native_table!`.
