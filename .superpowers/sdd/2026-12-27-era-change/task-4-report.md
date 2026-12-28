# Task 4 report: a workshop runs its own method

Commit `e2cd96d6`, parent `e1cdb952`. Package B starts here by the lead's decision of 12-28; the code of package A was still in review.

## Names, paths and versions checked before the work

| Plan | Code | Done |
|---|---|---|
| `FacilityTable` version 5 → 6 | 5 | 6 |
| `native_table!` at `columns.rs` 116, one `since` block | the same | takes any number; the tables with one are unchanged |
| `change_use` in `facilities.rs` | stood in `investment.rs` | moved to `facilities.rs`, where the interface of the plan puts it |
| `weigh_expansions` 491, `weigh_new_uses` 539 | 492, 540 | by name |
| `DemandForecast` version 2 → 3 (Task 6) | 2 | Task 6 |
| `S/agents/eras/change.rs` (Task 7) | `S/agents/eras.rs` with `eras/doors.rs` | fits |

## Checks

| Check | Result |
|---|---|
| Tests first | with the columns and functions in and every reader left as it was: 11 run, 9 failed for the reason meant (old recipe used, no rebuild of the lines, no difference in worth, need, aid and gain); the two that passed are of the table and of the save, seen red before that without the macro and the columns |
| Whole suite `cargo nextest run --workspace --all-features` | 3616 run, 3616 passed (2 slow), 97 skipped, 765 s; the two tests of a mine and a cartwright were written during that run and pass by themselves |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| Nothing changes at (1, 1), 26 weeks | equal, below |

Not run: `fes-golden check` (suspended).

## Nothing changes at (1, 1)

The save of a build of `e1cdb952` against one of this tree, section by section (`stats.history` is one of them).

| World | Seed | Workers | Sections | Differ |
|---|---|---|---|---|
| sample | 42 | 1 | 78 | 0 |
| sample | 42 | 8 | 78 | 0 |
| sample | 7 | 1 | 78 | 0 |
| free | 42 | 8 | 79 | 0 |

`agents.facilities` changes its layout. Its old columns are equal byte for byte (13,348 bytes in the sample world,
17,598 in the free one); behind them stand the two new columns, `method` 1 and `method_turn` -1 in every row.

## Who reads the row

By `recipe_of`, `SeedSite::recipe` or the method in the key: `production/lines.rs` (lines, twins, `GoodsUsed`),
`production/lines_cache.rs`, `production/seed.rs`, `production/mod.rs` (`aid_place`, `seasons_now`), `input_store.rs`
(`at_start`, `consign_unused_store`), `demand_forecast.rs` (`list_maker`), `credit_system.rs` (`working_cash_need`),
`asset_prices.rs` (`weekly_earnings`), `contract_system.rs` (`seller_in`), `policy_system.rs` (`gather_facilities`),
`groups.rs` (guilds at the start), `mining_rights.rs` (`site_capacity`), `eras/doors.rs` (`in_workshops`; not in the
plan's list), `start/crops.rs`, `start/balances.rs`, `start/history/effects.rs` (`sources`), `investment.rs`
(`weigh_expansions`, the present use in `weigh_new_uses`).

## Who keeps `method(..)` by type, and why

| Place | Why |
|---|---|
| `database.rs` `starting_method`, `starting_recipe` | the one place that says for which method a new workshop is built; Task 9 changes it |
| `subsidies.rs` 301, 347 | which type makes a good and which good is dearest: no workshop yet |
| `state_projects.rs` 276, 434 | which types the state may found |
| `start/demand.rs` 169 | how many workshops of a type the start needs |
| `facilities.rs` `FacilitySpawn` (`learn_slot`, `draw`) | the draw among types |
| `order_system.rs` `made_goods` | every method up to an era, by type (Task 2) |
| `production/seed.rs` `needs_seed(db, def)` | asked before there is a workshop; the seed is the same good and number in every method of every type, checked by script in both data folders. For a row or a site the recipe is asked |
| `mining_rights.rs` 240 `mined_metal(db, def)`, and through it `mines`, `metal_purchases.rs`, `first_costs.rs` | which metal a type digs: the first output is the same good in every method (decision 2) |
| `investment.rs`, new types and the new use itself | only a type is there: `starting_recipe` |
| `economy/layout.rs` 122, `research.rs` | all methods of a type |
| `fes-data/parity_defs.rs` 61 | a print of the definitions |

`FacilityDef::tier`, terrain and the like belong to the type and are read as before.

## Rulings

1. **What a new workshop starts with.** The plan: "until Task 9 callers pass the type's first method". Taken as the
   method of the era in use at the start (`starting_method`), which is the first one at (1, n) and keeps the worlds
   loaded at a later era, (e, e), as they are. `method_turn` is -1.
2. **`change_use` sets `method_turn` to -1**: a new use is a new workshop, not a change of method. Task 9 sets the turn
   where decision 15 asks for it.
3. **A row on a method its type has no longer or not yet** falls to `FacilityDef::method`, as before: the newest one
   not later than the row's. So an old save (every row 1) loads with types of a later era too.
4. `seasonal_output` takes the recipe instead of the type; `SeedSite::of` takes the method as `new_at` does.
5. **The tests of the investor** (`an_expansion_weighs_the_method_that_runs`, and
   `a_new_use_is_weighed_against_the_method_that_runs`) are in `investment/method_tests.rs`: the functions are private
   to the crate.
6. **`aid_place`** reads the first output, which is the same good in every method of the shipped data. So
   `the_aid_terms_follow_the_method` turns the outputs of one recipe round; the lines and the runs with aid show the rest.
7. The test of the standing crop compares each good of the field: at every week no less than before the change, at the
   harvest at least what grew times the yield of the year, and the harvest is brought in to its end.

Tests beyond the plan: `the_aid_terms_follow_the_method`, `a_new_use_is_weighed_against_the_method_that_runs`,
`a_mine_is_measured_by_its_method`, `a_changed_cartwright_opens_the_trade_in_wagons`; the key of the lines knows the
recipe and the era of a later method.

No test tells the row from the type in `contract_system.rs` `seller_in` and `policy_system.rs` `gather_facilities`.
At the start (`groups.rs`, `start/*`, `input_store::at_start`) the two cannot differ. `list_maker` is Task 6,
`consign_unused_store` Task 7.

Test helpers moved for a second user: `know_all` to `tests/common/eras.rs`, `fund_local_bidder` and `add_auction` to
`tests/common/bank_kit.rs`.
