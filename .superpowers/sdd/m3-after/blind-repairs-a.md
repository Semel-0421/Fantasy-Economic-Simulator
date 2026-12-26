# Blind review repairs, part A (order W1)

Branch `claude/blind-repairs-a` from `62ccdaa3`. Model: Opus, no subagents. Paths under `engine/fes-sim/src/`.

**Result.** Of A1 to A10, three are true and repaired (A2, A5, A9), one is a rule to decide (A3), five cannot be reached or are safe (A1, A4, A7, A8, A10) and one is not a fault (A6). B11, B12 and C1 are done without a change of results. C2 and C5 are left: with the shipped data that code never runs.

| Row | True? | Test (failed before the repair) | Commit | Effect |
|---|---|---|---|---|
| A1 | Not reachable | none can be made | none | `close_quarter` skips a market that is not `live`, and a land market is live only with `lender >= 0`. A town without a nation never reaches `burst`. |
| A2 | Yes | `forecast_output_market::a_closed_facility_does_not_plan_its_cell` | `3724b6d5` | A level 0 row was still listed and set the cell's plan to the minimum. That replaced a living maker with another recipe at the cell, and a cell whose only maker had closed never looked worth building at (`investment.rs`, `wanted`). |
| A3 | Rule not plain | none | none | See below. |
| A4 | Not reachable | none can be made | none | All four callers of `titled_to` ask for a household owner. Pledges are drawn only by merchants and facilities, and no pledged lot can pass to households, so reserved and pledged never overlap there. |
| A5 | Yes | `lots::tests::a_buyers_own_foreign_lot_is_not_taken_off_what_is_on_offer` (sum by hand: 5; the code gave -2) | `21857769` | `available_to` and `offered_by` now count the buyer's own lots only where the total counts them. Reachable: merchants who buy abroad and have own lots there. |
| A6 | No | none | none | Without home-owned goods the held amount is 0 too, and `share_capacity` (`flow_job/shares.rs`) has the same guard. The import branch has nothing to move. |
| A7 | Safe | none can be made | none | `Taxer::pay` takes at most the cash there is, so the shortfall that `can_close` checked stays 0. |
| A8 | Not reachable | none can be made | none | A storage debt moves only to a closing facility's owner or to an estate. Neither can be a wholesaler, and only a wholesaler operates a market. |
| A9 | Yes, for ended agencies | `storage::tests::an_ended_agency_leaves_no_rest_under_a_coin` | `0e892100` | The rest under a coin of an ended agency kept its contract terms for ever. `release_agency` drops it. Whole coins stay a debt of the custodian. For a closed seller nothing is needed: it is not the payer, and the debt ends with the payer's account. |
| A10 | Not reachable | none can be made | none | `PurseState.node_float` is built once at the start and never written again. |
| B11 | Yes, small | the existing closing tests | `e108e0fb` | The warehouse is read by holder. Cargo lots visited in five years (living start, 19 checks): 1805 before, 855 after. The one walk left looks for own goods held anywhere, for which there is no index. |
| B12 | Partly | the existing lot tests | `c7167632` | See below. |
| C1 | Growth decided, walk true | `window_tests::only_the_purchases_of_this_window_are_open`; `validation_tests::receipts_must_follow_the_turns_up_to_now` extended | `24d4da19` | See below. |
| C2, C5 | Not running | none | none | See below. |

## A3: two readings

The capacity is kept per cell, but the plan is written per maker (cell, recipe), so the last maker written wins. The C# code did the same. `production/job.rs` (`market_output`) and `investment.rs` (`wanted`) read the plan of the cell.

1. **A plan per cell and recipe.** Each maker follows its own inputs and price. `investment.rs` then needs a rule for which plan counts at a cell.
2. **One plan per cell**, weighted by capacity over its recipes. The readers stay as they are, but a cheap and a dear recipe slow down together.

The same choice covers a cell with no maker left. It keeps the last plan today, which can keep investors away or draw them in for ever. The other reading is to set it back to the full plan. In the shipped data only era 4 `solith` has two recipes with the same first output, so the effect today is small.

## B12, C1, C2, C5

- **B12, repaired.** `drop_sold_out` now looks up an owner only when one of its lots is gone and its shelves are kept: 438,612 lots read before, 7,390 after (living start, five years). `WholesaleBids` had two copies of `GroupTable::market_operator`; both are replaced by it. The groups read stay the same (139,332 searches, 121 each).
- **B12, left.** `Holds`: 29.1 million comparisons in five years, lists of at most 36. A sorted list would need 9.9 million plus the sorting, which wins nothing at this length. `retitled_sales` with nothing moved: one call in five years.
- **C1, kept.** Plan A of V44 decides it (`2026-12-18-v44-trade-core.md`, "Results and receipts are kept"; review plan D4, "keep for the slot's life"). A view can ask for any receipt, and a dropped request would run again when it is resent. Removing them needs a new decision.
- **C1, repaired.** `open()` walked every receipt on each question about parked money. It now reads only the last turn that has one. The load check still reads all.
- **C2, C5.** `policy.company_tax_step_permille` is 0 in the shipped data, so no rate is announced and no headquarters moves. Both runs show 0 wallets, 0 history rows and 0 walks after five years. If the step is switched on: history up to the oldest archived quarter can go, but the wallet number is its place in the saved list, so removing wallets changes the save format; for C5, sort the rows by group once per `dispatch`.

## Checks

- `cargo fmt --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- Touched modules after each commit: green.
- Five years (turns 0 to 260), small set, both starts, recorded at A2, A5, A9 and at the head (C1, B11 and B12 together): each file is byte-equal to the one of `62ccdaa3`. No week changes from any commit. A2, A5 and A9 therefore change nothing in these games; their effect shows in the tests only.
- Default suite (`cargo nextest run --workspace --all-features`) once at `c7167632`: 3296 run, 3296 passed, 95 skipped (the default filter).
- No golden records, no bench, no 30-year run. No wasm leftover met.
