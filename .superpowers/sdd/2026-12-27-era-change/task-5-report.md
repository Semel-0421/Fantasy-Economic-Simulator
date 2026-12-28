# Task 5 report: the profit of a recipe is a type of its own

Commit `c62d85d8`, parent `713684ed`. A move, not a change.

## What moved

| From `agents/investment.rs` | To `agents/recipe_profit.rs` |
|---|---|
| `Site` | `RecipeSite` (node, output markets, and what it reads: world, services, data, turn) |
| `facility_gain` | `RecipeSite::weekly_gain` |
| `unit_margin` | `RecipeSite::unit_margin` |
| `wanted` | `RecipeSite::wanted`; its question about the inputs is `inputs_at_hand` |
| `STOCK_WEEKS_ENOUGH`, `INPUT_WEEKS_AT_HAND` | the same names |

`investment.rs` is 1,061 lines (1,167 before). New beside them: `AidUse`, `Terms` (`Terms::PLAIN` is what the investor
passes everywhere), and `InputStore::held_in_any_grade`, which `add_under` uses as well.

## Checks

| Check | Result |
|---|---|
| Tests first | with the move done and the terms and the store not read: `a_royalty_comes_off_the_gain` 0 instead of 500, `the_own_store_counts_as_at_hand` no instead of yes, `thrifty_owners_count_no_aid` 98,281 instead of 64,296. `an_input_out_of_reach_makes_no_profit` guards the moved rule: it passed at once and fails when the missing input is counted as free (54,260 instead of the upkeep, -10,000) |
| `recipe_profit::`, `investment`, `input_store`, `state_projects`, `subsid` | 109 run, 109 passed |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| Nothing changes at (1, 1), 26 weeks, against `e1cdb952` | equal: sample/42/1 worker, sample/42/8, sample/7/1 (78 sections each) and free/42/8 (79): 0 differ. `agents.facilities` has the layout of Task 4, its old columns are equal |

## Rulings

1. **The tests of the investor** ask the site now (`i.site_at(node).wanted(..)`, `.unit_margin(.., Terms::PLAIN)`)
   where they asked the investor. Names and asserted values are unchanged.
2. **`RecipeSite::new` takes the data apart from the services**: the investor's rules can be another database in tests.
3. **The royalty** is taken from each output line at the good's base price: the usual price of Task 11 is not there yet.
   It is taken beside the wage, before the cut for running without an aid, as the wage is.
4. **The own store** (`store_of`) is added to what the nearest market holds, any grade, before it is compared with the
   four weeks. The investor passes none.
5. Test helpers of `investment/aid_tests.rs` are open to the crate, for the tests of the new file.
