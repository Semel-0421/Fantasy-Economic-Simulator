# Task 8: Relief (G3)

Built on `16a5fdda` (Task 7 with R12 and R10). Section `agents.local_rule` stays version 1; it has two more columns, so a save made between Task 7 and this commit does not load.

## Built

- **`agents/local_rule/relief.rs`:** `relief_move`, `relieved` and the yearly review, which runs right after that of the tolls. All moves are worked out from the steps as they stood, then applied (C3).
- **`collect_tax`:** the share of the house seated at the place is paid less its relief. The rest for the state still falls by the whole share, so the state and the lords above get what they got. What is forgone is never asked for, so it is no debt. The return value is what was really paid.
- **`LocalRule`** got `relief_step` and `supply_last`, both by place. A load refuses a step outside 0 to the configured most and a negative supply.
- **Shared with the tolls**, moved up to `local_rule.rs`: `toward_mean`, the map of road neighbours (`roads_between`, `neighbours`) and `covers_keep`.

## Decisions

| Point | Decision |
|---|---|
| **The year's supply is stored** | `agents.households` sets `necessity_wanted` and `necessity_met` to 0 in the first week of a year, before the houses review it. Read there, every place would look fully supplied and no improver would ever give relief. `close_week` therefore keeps the figure of the year's last week in `supply_last`; it starts at 1000. |
| What that figure covers | from the second year on 51 of the 52 weeks: the people's figures are cleared at the end of a year's first week, after its shopping. That is how they were before. |
| `relief_move` has a third parameter | `rules`, since the limit of 900 permille is a key of the config. The plan's signature had no way to get it. |
| Who reviews | the house of each village and of each city in a nation. A king acts in the city he holds by his type and by his own purse, as G3 asks, not by the treasury as with his toll. |
| A place without people | stands still, whatever the type (review focus 1). |
| When a step counts | the review comes after the year's tax, so a step holds for the tax of the next year. |

## Checks

- Tests of this task: 12. Those of the tolls (their helpers moved), the two unit tests of `local_rule` and two of R10 on the joined tree with them: 32 run, 32 passed.
- Before the code, with empty bodies: 12 run, 10 failed. The two that passed say what must not change: `a_place_without_people_stands_still` and `trading_companies_pay_as_before`. `relief_leaves_no_debt` failed at that time because its set-up raised no tax; with the set-up right it was run once more without the relief and failed for the rule.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: 0.
- Trial join with `claude/upbeat-brown-1057qd`: the same eight files conflict as after Task 7.

## Not checked

- The whole suite (order of 12-29), the full-scale map, and what relief does to the purses of houses over years.

## For the next task

- Task 9 begins after both reviews in `LocalRuleSystem::execute`. `supply_last` is also the figure for an improver's choice between a farm and a road (`lord.relief_need_permille`).

## After the review

- A matcher looks along roads and ways over water, not along trails, and only at the places of `seats()`: a place without people has no step to look at.
- `seats()` leaves out a city that no house holds. Before, a review of such a city stopped the program (index -1); every city of the data has a holder.
- The saved steps are checked before anything is built from them, see Task 7.
- New tests: `matchers_look_over_water_but_not_along_trails`, `a_matcher_looks_at_ruled_places_alone`, `a_workshop_with_a_profit_pays_less_and_owes_nothing` (passed at once: the code was right, the test was missing).
- `matchers_look_at_the_places_at_the_other_end_of_their_roads`: its set-up cut the table of the routes short, which stopped the program since Task 9 reads that table in the same review. It now keeps the length. I had not run the tests of this task again after Task 9.

The two new tests of the matcher were put in after the code; with each of the two changes taken out they fail as meant.

**Checks:** see the same section of Task 7.
