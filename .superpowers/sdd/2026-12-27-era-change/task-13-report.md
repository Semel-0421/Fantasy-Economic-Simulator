# Task 13 report: bars, houses and projects

Commit `67a299aa`, parent `5e25a9d9` (guild package G merged into this branch). Model: Opus.

## What was built

- `agents/research/tree.rs`: a `Bar` (points, givers, turn it was finished) for every node of every nation; `entered` (R3), `open`, `give` with
  the catching up of R9, `gift` (R13), `forget_giver` (R6).
- `agents/research/houses.rs`: `House`, `Project`, `ResearchHouses` and their week (R4, R5); `NewHouse`, the quote of a house and its building.
- `ResearchSystem` ("agents.research", Finance, `LATE + 4`, which is still free): houses in order of owner, full bars, idle houses.
- Four player commands on the player's company, wherever the player is: found, raise, start, stop.
- Events `NodeFinished` and `EraEntered`, and news of both. The four article kinds of decision 21 have their bytes (15 to 18).
- A loaded save is refused if its research names a group, a place or a node the world does not have.

## Names and lines that differ from the plan

| Plan | Now |
|---|---|
| `ResearchCtx` | the present `EraCtx` (`eras/change.rs`): the same three fields |
| `house_quote`, `found_house` | `NewHouse::quote(world, services, group) -> Result<NewHouse, NoHouse>`, `cost`, `build`, as `MethodChange` does it; the reason of a refusal reaches the player |
| `ResearchTree::give(db, …)` | without `db`: catching up needs only the bars. `give` and `gift` are `pub`, since the tests fill bars with them |
| `Project.unpaid: u8` | `i32`, as its key `research.break_off_weeks`: with a larger value a byte would never get there |
| `of_money` with an upper bound | renamed `of_nation`, without one: its two readers ask whether the article names a nation, which is true of the new four too |
| `preview.rs`, `plots.rs` | no change needed: the preview restores the whole section; `plot_for` and `take_plot` fit as they are |

## The questions of the order

- **What a group can spare.** Escrows, tax holds, relocation cash and the opening reserve lie in accounts of their own by now, and guild dues come
  from the member workshops. So what `Account::Group(g).spendable` says is free. The weekly bill and the player's commands ask exactly that. What an
  owner other than the player starts (Task 15) is measured above `group_start_cash` on top.
- **Entry of a guild, plots, licences.** A house asks for a free plot like every building. A finished node opens methods only through
  `usable`/`may_found`, which the guild entry, the local rule and the licences are asked after or beside, as before. Nothing goes round them.

## Decisions

1. A bar may run over: every house that was paid in its last week counts and is a giver.
2. The upkeep comes first, as far as the coins go; then the week of the project, whole or not at all.
3. The extra of a full term goes through R9 like the other points.
4. Articles about research are neutral (sentiment 0), so they give no push to the papers' effect on securities. They name the nation, not the node:
   `Article` has no field for it, and decision 21 adds none. Two nodes finished in one nation in one month are one article; the events tell them apart.
5. A house has no value in the balance sheet of its group: it is no workshop and has no book value. Building one lowers the equity.
6. `group_ended` (points in nobody's name, houses gone) is there and tested; a closing group calls it from Task 14 on, as planned.
7. The test for five nations is a unit test in `tree.rs`, since the sample map has two.

## Checks

| Check | Result |
|---|---|
| New: `research_houses` (15), `agents::research` (2) | 17 run, 17 passed |
| The same with the neighbours: news, `eras_shut`, player commands, preview, `serde_roundtrip`, `method_review`, `reject_reasons` | 173 run, 173 passed |
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --all-features -- -D warnings` | clean |

The tests were written after the code of this task, not before it. So I broke six rules on purpose in one run (extra on the last week only, a 14th
unpaid week, the player's idle house closes, a full bar before its turn, 6 of 13, projects go on after a full bar): the six tests of these rules
failed, the other 11 passed; then the code was put back.

## For later

- The client: the four commands, two events, four article kinds; a list of bars and houses comes with the view of Task 22.
- The plot of a house that closed stays used until Task 21.
