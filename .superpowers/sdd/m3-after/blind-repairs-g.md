# Blind review repairs, order G: the investor asks the market a new facility would sell at

Branch `claude/blind-repairs-f`, with `origin/rust-port` `65e9879c` merged in. Model: Opus, no subagents. Paths under `engine/fes-sim/src/`.

**Result.** The fault is true and repaired (`c66c5369`). Results change from the first investor run on. Over five years the flat start founds 34 facilities instead of 25, the living start 58 as before.

## The repair

- `agents/investment.rs`, `wanted`: for each output the plan, the price and the stock are read at `OutputMarkets::find(node, good)`, the function the production lines use. The plan is still that of the first output only. No market in reach means not wanted.
- What each node uses (`GoodsUsed` in `agents/production/lines.rs`, before `facility_uses`) is built once per investment run. After a founding or a change of use, only that node is read again: a new user of the good at a village moves the market for the next project of the same run.

## Inputs: not changed

A facility buys at its own node and every ancestor market in reach. `wanted` (the input loop) and `price_of` read the nearest market that carries the good. That is the facility's first source for the grade, unless the nearest market is out of reach. In the five years the two were the same cell for every site asked, so nothing is repaired.

## Five years, small set, seed 1

"Before" is the same build with the old answer used. A site is one (year, village, type) asked; both rules were asked in the same state.

| | Flat, before | Flat, after | Living, before | Living, after |
|---|---|---|---|---|
| Founded | 25 | 34 | 58 | 58 |
| - primary / secondary / tertiary | 4 / 10 / 11 | 15 / 5 / 14 | 0 / 7 / 51 | 2 / 9 / 47 |
| Expanded | 2 | 2 | 8 | 5 |
| Changed use | 0 | 0 | 1 | 0 |
| Sites asked | 3196 | 3226 | 3512 | 3520 |
| Sites whose selling market is another cell | 268 | 269 | 295 | 297 |
| Answer no, now yes | 18 | 9 | 5 | 1 |
| Answer yes, now no | 2 | 2 | 1 | 2 |

- Of the facilities founded after the repair, 10 (flat) and 2 (living) stand on sites the old rule refused. All are primary.
- Most sites with another selling market keep their answer, because another check refuses them or both cells agree.
- First week that differs: 53 (flat) and 27 (living), each the first investor run. The living record counts from the player's arrival, in the middle of a year.
- One seed and one small map: the shift from secondary to primary in the flat start is an observation, not a judged effect.

## Tests

In `investment/plan_tests.rs`. The first two failed before the repair.

- `the_plan_of_the_town_a_village_sells_at_decides`: town at the minimum plan, not wanted; town full and the village's own cell low, wanted.
- `the_price_and_the_stock_of_the_town_decide`: a low price or a full shelf refuses at the town and does not at the village.
- `a_user_founded_at_the_village_moves_the_market_asked`: written with the repair, so not seen to fail.

Existing tests changed:

- `a_cell_whose_only_maker_closed_is_wanted_again` (note from the review of F): it now asserts, after the closing, that no other facility sells at the cell. Its search for a maker whose two cells agree is gone; for that reason it also failed before the repair.
- `grain_kept_for_the_next_harvest_does_not_stop_a_farm`: the shelf is set up where the farm sells, not at the village.
- `node_cap_cases`: the case now needs a node where the project founded is one the cap counts. The first node found now founds a primary, which the cap leaves out.
- `open_markets` (helper) opens the selling cells.

## Other callers of `find_nearest_market` that decide where goods go

Not changed.

- **Goods of a facility:** `agents/input_store.rs` `local_market`, for unused inputs (`consign_store`, `consign_unused_store`) and for the warehouse of a closing facility (`facilities/closing.rs` `consign_warehouse`). They go on the shelf of the nearest market carrying the good, also when nobody there uses it. The warehouse holds outputs, so it is the same question as this order.
- **Goods of others:** `bank_seizure.rs` `cargo_bid`, `merchants/exits/dealer_sale.rs` `cell`, `merchants/exits/estate.rs` `shelve_lot`, `ventures.rs` `offer_cargo`, `merchant_vehicles.rs` (a purchase).

## Open points

1. `unit_margin` prices the outputs with `price_of`, so at the nearest market, while `wanted` now looks at the selling market. The profit that ranks projects can rest on a village price nobody pays, and it leaves out the haul to the town. Outside this order; it would change results.
2. A change of use is judged with the facility's present inputs still counted. If they are the only use of the good at the node, the investor asks the village, and the changed facility sells at the town. Not met in a test or counted.

## Checks

- `cargo fmt` and workspace clippy with `-D warnings`: clean.
- 372 tests of `fes-sim` (investment, lines, offer, forecast, seed, production, closing, live values): passed. The full suite was not ordered and not run.
- The counts come from a temporary print in a separate worktree; nothing of it is committed. No golden records, no bench, no long run. No wasm leftover met. Nothing here needs a change in the client.
