# Tile map, stage 3: capacity share and markets out of reach

Builder: Claude (Opus). Plan: `Docs/superpowers/plans/2026-12-25-tile-map-stage-3c.md`. Both rules are built; `cargo fmt` and `cargo clippy -p fes-sim --all-targets --all-features -- -D warnings` are clean.

## What the lead should know first

1. **The capacity share does not run on the shipped data.** Only places simulated in aggregate use the flow job, and both sets have `lod.mode,1`: every place detailed. The equal parts did not thin trade there either. Wherever trade is thin on the shipped sets, the cause is elsewhere. The rule works as soon as a place is aggregate (`lod.mode` 0 or 2).
2. **The demand forecast did not leave out a market out of reach.** Households do (`economy/pricing/mod.rs`, the reach lists), and so does the forecast of what households buy. But the forecast of what makers buy asked for the nearest market at any distance (`demand_forecast.rs`, `add_fed_lines`). It now takes the input cells of the maker's own lines.
3. **More rules use the nearest market at any distance.** I left them, since the order names `lines.rs`:
   - Goods laid on that market without a road charge, at any distance: a facility's unused store (`input_store.rs`, `consign_store`) and the warehouse of a closing facility (`facilities/closing.rs`). With a reach limit a facility with goods and no market in reach could never close, so this needs a rule first.
   - Sales of seized goods and of estates: `bank_seizure.rs`, `merchants/exits/estate.rs`, `merchants/exits/dealer_sale.rs`.
   - Judgement only: `investment.rs` (`price_of`, `wanted`) may still build a facility for a market out of reach, which then sells nothing. `credit_system.rs` and `asset_prices.rs` read prices the same way.
   On today's map nothing is out of reach, so nothing changes yet.

## Part 1: capacity by want

- `flow_job/shares.rs` (new): one pass over the goods and ways of a place keeps every pair worth carrying (`Outlet`) and sums the wants per way; `share_by_want` turns wants into parts. The move goes over the kept pairs in the same order as before: by good, then by way.
- `flow_job.rs`: the test of margin moved to `outlet`; the old `share_capacity` and `move_cell` are gone. Callers of `FlowJob` change nothing.
- **One order changed.** The share of the flow between continents is now taken before the weight limit. Before, the limit came first, so a want abroad that fits would have been cut by that share a second time, against rule 2 of the design. It matters only for ways abroad with a share under one.
- The want does not know the purses of the merchants or the room on the shelf there; the design asks only for margin and quantity. A way may so hold a part it cannot use.
- A good of weight 0 has no want, so it goes only along with goods that weigh something. No good of either set weighs 0.

Cost, counted with every place aggregate (`lod.mode` 2, counters removed again), large map, seed 1, second week: 778 places, 64,039 pairs of good and way tested, 6,826 kept for the move. The old loop tested the pairs in the move itself, so the new pass takes its place. What comes on top is the quantity of the kept pairs, asked twice. The pass takes about 15 ms in a test build (opt-level 1). 1,908 of 3,309 ways had no want, and in 100 places the wants were above the capacity.

## Part 2: out of reach

- `lines.rs`: one search, `market_in_reach`, serves inputs and outputs. `find_ancestor_market` and `unwrap_or(0)` are gone.
- If the nearest market is out of reach but a higher one is within 8 weeks, the higher one counts as the nearest and is bought at without haulage.
- Callers: a line may have `cell` -1 for an input that is traded only out of reach, as for a good nobody carries. A world with all villages 9 weeks out ran 14 weeks with its coins conserved.

## Tests

Seen to fail first:

| Test | Failed with |
|---|---|
| `flow_capacity::a_way_with_nothing_worth_carrying_takes_no_part` | 15 units instead of 60 |
| `flow_capacity::wants_that_fit_are_not_cut` | cut |
| `flow_capacity::wants_above_the_capacity_are_cut_in_the_same_proportion` | equal parts |
| `flow_capacity::a_want_abroad_that_fits_is_not_cut` | cut twice (fault of my first version) |
| `market_reach::a_facility_nine_weeks_from_its_city_neither_buys_nor_sells_there` | 570 buying and 1,150 selling places away |
| `market_reach::out_of_reach_a_good_sells_at_its_own_place_or_has_no_market` | a cell of the city |
| `market_reach::the_forecast_leaves_out_a_market_that_no_line_reaches` | failed after the change of the lines, before that of the forecast |

These passed before the change too and guard the rules: equal wants give equal parts, parts within the capacity, no want abroad while that flow is off, coins and goods conserved, the own nearest market free within 8 weeks, 14 weeks out of reach.

Removed tests: none.

Neighbours run: library tests `merchants`, `production`, `facilities`, `input_store`, `investment`; integration tests `merchant`, `input_reach`, `forecast`, `input_store`, `household_reach`, `systems_production`, `requests_post`, `facility`, `road_distance`, `start_money`. All pass but one:

- `agents::facilities::remote_sale_tests::quarterly_facility_sales_registered`: the world registers 51 systems, the recorded list `build/systems.json` holds 48. It fails the same way on the map branch at `07e9eaab`, which does not have this work.

## Not checked

- The full suite, golden runs and turn times.
- Trade over many weeks with aggregate places.
- The new maps of `next/`.

## Review follow-ups

Review of `ac247c68`: PASS. Four follow-ups, each its own commit.

| Point | Commit | Done |
|---|---|---|
| 1. No output market, no run | `ed55e58c` | An NPC facility none of whose output lines has a market for any grade plans zero: nothing is made, no input, wage or cash is spent |
| 2. `still_due` | `d8db4e7c` | A kept shelf books a harvest where the lines sell it |
| 3. Product of the want | `4ff6e963` | `saturating_mul`, like the sum around it; the test overflowed before |
| 4. Conservation test | `89f7208d` | One way each: at home, at home with a loss, abroad, abroad with a loss |

To 1:

- Idle reason: `NoDemand` ("no room for the output, or a plan of zero"). A lack of inputs is still `MissingInput`.
- A line counts as selling when its good, the grade above it or any other grade has a cell in reach, so a place that sells only a higher grade is not stopped.
- A mine still digs the share the crown takes; that share needs no market.
- **The player's line went the same path.** Its output goes to the warehouse first, and what did not fit was lost without a word when no market was in reach. `ed55e58c` did not close this: it asked each line alone, so several lines, or one beside a line that sells, still lost goods. Closed by `c851bf64`, see "Review follow-ups" in `s4-report.md`.
- The forecast already left out makers without an output cell, so their inputs were not counted as demand. No change.

To 2: the search of the lines is now a type of its own, `OutputMarkets` in `production/lines.rs`, used by both. The old booking was wrong at any distance, not only out of reach: with villages one week away the test found 100 units booked at a market the line does not sell to, because the line passes over its own place when nothing there uses the good.

Red first: 1, 2 and 3. Test 4 guards what held already.
