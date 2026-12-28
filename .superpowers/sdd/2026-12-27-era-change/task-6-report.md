# Task 6 report: a plan for each recipe of a market

Commit `6572cfe1`, on top of the repairs of package A (`d4845f91`).

## What it does

- `DemandForecast::by_recipe`: for each market cell and recipe that sells its first output there, `plan` (the share of
  capacity its makers run at) and `used` (the same before the least plan lifts it). Section `agents.demand_forecast` is
  version 3; an older one is read with no pairs, so every maker takes the plan of its cell until the next quarter.
- `plan[cell]` is the largest plan among the makers of the cell, no longer the last one written.
- `GameDatabase::machine_output`: a recipe that makes a machine good is planned by that output alone, and starts in full
  where it is new.

## Finding: era 1 does not change

The plan expected a change, because hunting lodge and butchery "sell meat into one cell". They do not: since `74806579`
the lodge's first output is meat of grade Low, the butchery's is Mid, and each grade has a cell of its own. In both data
folders no two types share their first output in eras 1 to 3; the first that do are `solith_mine` and
`transmutation_works` in era 4. What does share it from era 2 on are the methods of one type, once workshops change. So
N2 is needed, but it has nothing to correct at (1, 1).

After 26 weeks, the pairs in `by_recipe`:

| World | Pairs | Cells with more than one recipe | Pairs whose plan differs from `plan[cell]` before and after | Pairs with `used` below `plan` |
|---|---|---|---|---|
| sample, seed 42 (1 and 8 workers) | 139 | 0 | 0 | 40 |
| sample, seed 7 | 139 | 0 | 0 | 43 |
| free, seed 42 | 224 | 0 | 0 | 23 |

There is therefore no cell for the table "both plans before and after" that the plan asks for. **No section differs**, so
there is none to explain: see the checks.

## Who reads the plan

| Reader | Its question | Asks now |
|---|---|---|
| Production (`ProductionJob::market_output`) | at what share does this facility run? | `facility_plans`: `plan_of` its own recipe at its first output |
| The investor (`RecipeSite::wanted`) | would a maker of this recipe have work here? | `plan_of` that recipe |
| `plan_of` itself, for a recipe new at the cell | how busy is the best maker here? | `plan[cell]` |

Nothing else reads it: no view, no client, no command. The seed purchase was given the column and never asked it.

## Checks

| Check | Result |
|---|---|
| Tests first, with stubs in place of the rules | the seven new tests failed for want of the rules, the ten older ones of `methods::` passed |
| New tests, scenario tests, and those of the forecast, job, investor and eras | 234 run, 234 passed; 56 of them `scenario_*` |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| Nothing changes at (1, 1), 26 weeks, against `d4845f91` | sample/42/1 worker, sample/42/8, sample/7/1 (78 sections each), free/42/8 (79): 0 differ. `agents.demand_forecast` grew by the pairs; its old columns are equal |

Not run: `scenario_s2::workshop_row_is_the_toolsmith_in_its_town`, which the default profile leaves out for its length.
The whole suite runs at the end of Task 7.

## Rulings

1. **`plan_of` takes the data as well** (`plan_of(&self, db, cell, recipe)`): the start in full of a maker of machines
   is a rule about the recipe, and with it here production and investor cannot answer differently.
2. **`plan[cell]` as "largest among its makers" counts a maker of machines too.** A toolsmith that runs in full for its
   gears lifts the plan of the hand tools' cell, which only a recipe new at that cell reads. Taken as written; with
   eras 2 and 3 a new hand tool maker would start too busy for one quarter.
3. **The investor's other questions** (`unit_margin`, the gate on side outputs) still look at all outputs. Decision 23
   gives them to the machine output in the package that changes methods (Task 9).
4. **Test recipes.** As no shipped pair shares a cell, three tests give lodge and butchery recipes that both sell Mid
   meat first. The tailor and toolsmith tests use the shipped recipes.
5. All tests of the task stand in `tests/methods.rs`, `no_recipe_of_era_one_makes_a_machine` in `fes-data/tests/eras.rs`.
   The helpers for a still place moved from `methods.rs` to `tests/common/eras.rs`; no asserted value of an older test
   changed.
