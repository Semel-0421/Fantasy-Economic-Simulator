# Task R12: The pace of the villages (VF1 to VF3)

## Please look at these first

1. **"From the next quarter on" needed a note.** R9 and R10 read the share of free people of the day. That share becomes whole in the first week of a year, so the taxes of the quarter that had just begun would have been cut at once, by a figure made of the causes of a village. `Discontent` now notes at each close of a quarter whether all people of a place are free (`free`), and the collection and the view read that note. Cities are always free there.
2. **The share that runs away is multiplied after the law too.** VF2 says "before the law"; the plan says "`move_from` the share that runs away". The code has one such share, before and after the law, and I followed the plan. If the pace shall touch it only before the law, it is one condition in `move_from`.
3. **A quiet village is now slower than before.** At a figure of 0 the pace is a half, as VF1 says: 5 points a year in place of 10. All figures start at 0, so the first years of every game free fewer people than until now. For balancing, not a fault.

## Built

- `discontent.rs`: `pace(figure, rules)` as in the plan, and `at_pace`, the one place that multiplies a share by it. `emancipate` and `move_from` call it. A world without the figures keeps the customary pace.
- `Discontent.pull` by place, 0 to 1,000: how much better the best town pays, as a part of its pay. Every new year begins with 0; `move_from` then notes it from the earnings it decides by, before the people of that village move. So there is one computation; as in the decision, a village later in the order sees the towns with the people who came from the earlier ones. No town, no gain or no people leave 0.
- `causes`: "work" is the pull while a village has bound people, and the count of the jobless from the day all are free. The view takes it from there.
- No more people run away than are bound, whatever the share.
- Keys in both sets, `[Draft]`: `migration.pace_least_permille` 500, `migration.pace_most_permille` 2000.
- The section `agents.discontent` stays at version 1 with two more columns (one version until the plan is joined). A pull outside 0 to 1,000 is refused at load.
- No coin moves by the pace itself; redemption payments follow the people freed, as before.

## Tests

New, `tests/village_opinion.rs` (7): the six of the plan and `the_best_town_pulls_by_its_pay`. On stubs six were red; `the_villages_figure_cuts_no_tax` holds what R10 built. With the share of the day in place of the note, the tests of the free village fail; without the bound on those who run away, 239,996 of 100,000 leave.

| Older test | Change |
|---|---|
| `tax_collection::a_village_that_is_not_free_pays_whole`, `collection_tests::a_company_in_a_village_that_is_not_free_pays_whole`, `discontent::the_settlement_shows_the_figure_and_its_causes` | set the note of the quarter, not the share of the day |
| `discontent::a_wrong_figure_is_refused` | the pull too |
| fes-data `both_files_state_every_number_of_the_dispositions` | looks for the two keys |

## Checks

- `village_opinion`, `discontent`, `tax_collection`, `collection_tests`, `rulers_answer`, the unit tests of migration and the tests of `systems_finance_b` on migration, last run: 45 run, 45 passed.
- fes-data `dispositions`: 4 run, 4 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the whole suite, `web_fixtures`, the client. The client reads none of the changed names.

## Older tests that may turn red

Those that play over a new year and count people, free shares or redemption payments: `agents_society`, `economy_health`, `systems_finance_*`; those that hold a list or a size of saved sections: `serde_roundtrip`, `save_continuation`, `web_fixtures`.

## For the next task

The view shows the figure and its causes for a village, not yet its pace; the plan has that in R17.
