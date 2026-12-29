# Merge of `rust-port` with P3 into the work branch

**Merged:** `rust-port` at `49cd18e7` (P3 at `44e2f93a` and the plan notes after it).

## How the conflicts were resolved

A plain merge showed 14 files in conflict. All of them had one cause: P3 reached `rust-port` as moved commits, so the common base did not hold it and both sides seemed to have written it. With the moved P3 (`3ca4065d`) as the base of the merge, no conflict was left in the code. Two documents remained, the decision log and its Korean copy; both take the text of `rust-port`, since this branch had not changed them.

**No conflict was more than a choice of a side.** Before that I compared the two forms of P3: the text this branch was built on equals the moved one, except for what `rust-port` itself had changed below it.

So P3's own places read as in `rust-port` (state loans, the vote, the treasury, the fitted older tests, `RoadToll`, lobbying). What the merge brings into this branch is 18 files: plans, specs, the decision log, and the repairs of older tests made on the review branch.

## Checks

- Diff to `review/dispositions-p4a-head` (`d650e285`) for the files of Tasks 7 and 8: only what later tasks changed on purpose. Farms, works and set-aside money in `local_rule`; the guild index and the crafts' guild in `policy_system`; the lord's farm in `companies`; the goods of a site in `fiscal` and `stats`; the insurers of Task 12 in `merchants`, `travel` and `walk`; the two new config modules.
- `royal_vote` 20, `state_loans` 13, `lord_toll` 22, `lord_relief` 15, `lord_farm` 19, `lord_works` 20, the list of the client's data files 1: 110 run, 110 passed.
- clippy with `-D warnings` on all targets and features: clean. fmt: clean.

**Not checked:** anything wider than these tests, as ordered.
