# Task R9: The figure of discontent (DC1, DC2, DC7)

## Please look at these first

1. **The first week of a year counts to no quarter from the second year on.** The sums of the necessities start again in the phase Finance of the first week, after its consumption. So the stored sums never hold that week, and the first quarter reads its other twelve weeks. Nothing in the households' books was changed for it. If the week shall count, the clearing must move to the end of the year; that is a rule of the growth of the people, so I left it.
2. **The view shows the causes as they stand in the running quarter**, from the same `causes(world, services, node)` as the figure. Before the first week of a quarter is played, "want" is therefore 0. The figure itself is that of the last quarter.
3. **The view already says what part of the taxes is collected; nothing is cut before R10.** `collected` and `collected_at` stand in `discontent.rs` and only the view calls them so far. R10 puts the taxes on them.
4. **One count of jobs.** `count_jobs` (in `migration_system.rs`) is the only one; migration and the figure both call it, and the loop inside the system is gone. `policy.jobs_per_facility_level` in `policy_system.rs` is no second count: it weighs the voice of a group in a nation by the size of its workshops, by group and not by place, with another key and value. I left it.

## Built

- `agents/discontent.rs` (new): `Causes`, `target`, `moved`, `causes`, `close_quarter` as in the plan, and the section `agents.discontent`, version 1: `figure`, `met_seen`, `wanted_seen` by place. A figure outside 0 to 1,000 and a negative sum are refused at load.
- `close_quarter` runs in `pipeline.rs::close_public_books`, last. The company tax of that week has been taken before it, so the figure changes between two quarters.
- Want and work go through one function, "twice what is missing of a whole". Both are cut at 1,000, the burden too.
- A step below the customary toll counts as 0 for the lord and for the king each: a low toll of one does not make up for a high one of the other.
- A place without people is at 0 at once, not by quarters.
- A place outside every region has no lord's step; the nation's counts (Q-a).
- Seven keys in both sets, `[Draft]`: `discontent.want_permille` 500, `.burden_permille` 200, `.work_permille` 300, `.lord_step` 250, `.nation_step` 100, `.relief_step` 100, `.cut_permille` 500. `discontent.answer_permille` and the two of the villages come with R11 and R12.
- `SettlementView.discontent`: figure, causes, `collected_permille` (1,000 in a village that is not wholly free). The client builds its answer field by field and is not changed; the screen is Codex's.

## Tests

New: `tests/discontent.rs` (12), on a small world without systems: the seven of the plan, and `only_the_end_of_a_quarter_moves_it`, `each_step_above_the_custom_weighs`, `work_is_counted_as_for_those_who_move`, `a_wrong_figure_is_refused`, `the_settlement_shows_the_figure_and_its_causes`. All twelve were red on stubs. With six places of the rule broken at once (steps below the custom, the new year, relief, the villages in the view, the end of the quarter, the check at load) the six tests of those places failed.

Older test changed: fes-data `both_files_state_every_number_of_the_dispositions` looks for the new keys too.

## Checks

- `discontent`, `settlement_view` and the unit tests of migration, last run: 20 run, 20 passed. fes-data `dispositions`: 4 run, 4 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the whole suite, `web_fixtures`, the client.

## Older tests that may turn red

Those that hold a list or a size of all saved sections, or the fields of the settlement view: `serde_roundtrip`, `js_safe_integers`, `web_fixtures`. No rule of the economy reads the figure yet.

## For R10

`collected_at` takes `services`, which `collect_tax` and `collect_allotted_tax` do not have.
