# Task 9 report: new workshops take the best way open to them

Commit `3b5471d1`, parent `108ce3d5`. `origin/rust-port` held nothing new to merge. Model: Opus.

## After the review: the player's way must be able to run (commit `349995eb`)

`RepurposeFacility` picks among the ways whose inputs are at hand, and among all only when none has them. Decision 12 is one
function now, `eras::has_inputs_for` (own store and the shelves in reach, for a workshop at a level with any recipe);
`has_failed_input` asks it for the present recipe, and Task 10 asks it for the others.

`the_player_buys_no_machines_for_a_way_that_cannot_run`: failed before (gears bought without produce on any shelf), passes now, with
the case in which no way has its inputs. The two older tests of the command share its set-up. fmt and clippy clean.

## After the review of package C (commit `8f488471`)

- **Order of buying and consigning** (finding 6): `Investor::repurpose` and `RepurposeFacility::apply` buy first and consign the old store and
  withdraw the requests after it, as `MethodChange::carry_out` does. A quote and its purchase now see the same shelves, so the check in
  `FirstCosts::build_in` asks for the quoted coins exactly, not "at most". No new test, as ordered.
- **Six unit tests of `agents::investment`** founded a project without a method. The helper `Village::project` takes the type and gives its
  first method; `far_owner_tests` uses the helper instead of a project of its own. The `expect` in `found` stays.

## What was built

- `agents/plots.rs`: `Plot`, `plot_for`, `take_plot`. The investor, the subsidised producer, the boom of the prehistory and the
  player's `BuyPlot` use it.
- `agents/eras/founding.rs`: `NewWorkshop` (a type at a place, founded or a row that becomes it): its open methods, what each buys
  first, the choice of the state (`of_state`), `best_start` for all others.
- `Project` and `Founding` carry the method and the plot. The two maps of seed quotes are gone from `investment.rs`: each way is
  quoted where it is weighed. The file has 912 lines (1,058 before).
- `RecipeSite::wanted` asks price, plan and stock of the machine alone where a recipe makes one. What such a workshop makes beside
  it counts in the gain only while its market has room (decision 23).
- State money: the newest method if the machines are to be had, there is room, and the whole lies above the target; else the first.

## Decisions

1. `best_founding(site, def, founder)` became `NewWorkshop` with `best_start`: investor, player and state have different
   conditions for a way to pass, and one signature would have hidden that.
2. An investor first takes the best way of each type by gain a week (decision 9), then the types compete by gain per coin, as today.
3. The player's change of use pays the works and the machines. Seed and right stay with the workshop, as before. A new answer:
   "The machines for that use are not to be had here."
4. A state goes from the newest method straight to the first; nothing in between, as the plan says.
5. `Founder::Owner` became `Founder::Group(i32)`, since what a founder may use hangs on the group.
6. `BuyPlot` does nothing if the last plot went between the check and the act.

## Checks

| Check | Result |
|---|---|
| `tests/era_founding.rs`, 12 tests, before the change | 10 failed as expected; `a_new_kind_needs_no_gears` and `a_state_without_the_newest_machines_builds_the_first_way` held already |
| New and changed tests | 119 run, 119 passed |
| Two unit tests written after the code (`a_maker_of_machines_is_asked_for_the_machine_alone`, `a_state_a_coin_short_of_the_machines_builds_the_first_way`) | each fails when its rule is taken out |
| fmt, clippy (all targets, all features) | clean |
| Nothing changes at (1, 1): seed 42, 60 weeks (investors act in week 52), against the parent | free world: all 81 sections equal, but it founds nothing in that time. Sample world: 79 of 80 equal, `stats.history` differs |

`stats.history` holds the journal. 20 payments became 40 with the same sum, one plot and one building each, and every later
record number moved by 20. Nothing else in the section differs.

## Older tests, set-up only

- `investment/seed_tests`: rewritten onto `Project` and `NewWorkshop`; what they check stands. `seed_costs_leave_the_world_unchanged` made
  grain dear at the village only, where a farm does not sell; it uses `make_grain_dear` now. The change of use on a cash below
  nothing is now refused while it is weighed, not after it was chosen.
- `cap_tests`, `margin_tests`, `method_tests`, `right_tests`, `machines/tests`: the argument with the seed quotes is gone, `Founder` as above.
- `far_owner_tests`, `plan_tests`, `production/seed_tests`, `stats/facility_basis`: a project names its plot.
- `subsidies_seed_tests`, `state_projects_seed_tests`: `site` and `opening_start` give one value with the method.

## Not done, not checked

- `a_house_founds_as_its_owner_may`: `open_farm` does not exist yet.
- The full suite, by the new order. The history effects and `BuyPlot` have no new test.

## For later

- `subsidies::producer_of`, `dearest_good` and `state_projects::output_dearness` still read the method of the start era. A good that only
  a later method makes (pastries) is never subsidised. Nobody asked for more; name it if it should change.
- Client: the new answer in decision 3; a change of use can cost more than `repurpose_cost`, so the screen should show the machines.
- `open_farm` and the plots of Tasks 13 and 21 join at `plot_for` and `NewWorkshop`.
