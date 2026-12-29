# Task 16 report: the state's part

Commit `f2196e38`, parent `fd0dd9c6`. Model: Opus.

## What was built

- `agents/research/state.rs`: `StateResearch`, the node each state gives for (saved after the rights; the section stays at version 1), its choice at a new
  year and its week. The scholars are the households of the capital, paid as `Wage` from `BankReserve`.
- `tree.rs`: `missing` (points a node still takes), `waiting` (unfinished nodes behind one), `within` (coins' worth of points that keep a giver under a limit
  after R9). `houses.rs`: `at_work` (nodes owners work on in a nation).
- Order of the research week: rights that end, gifts and the look of the owners at a new year, **the choice of the states**, the houses, **the states**, full
  bars, the owners' new projects, idle houses.

## Names and lines that differ from the plan

| Plan | Now |
|---|---|
| `aim: Vec<i32>` with -1 | `aim: Vec<Option<TechId>>`; the save holds -1 |
| `state_points(excess, private_lead, rules)` | `state_points(excess, rules)` and `below_the_owners(world, nation, tech)`: the cap counts in points of the bar, the pay in points before R9 |
| `pick` is `pub(crate)` | private; nobody else asks |
| `it_pays_for_whole_points_only` | a row of `it_gives_a_fifty_second_of_a_tenth_of_its_excess` |

Four tests more than the plan names: `it_begins_with_the_first_year`, `a_state_that_was_alone_waits_for_the_owner`,
`points_of_those_behind_count_more_and_so_does_the_limit`, `the_choice_of_a_state_comes_back_from_a_save`.
`research_houses.rs` was adjusted: it counts the owner's points alone, and the section of a world of eras (1, 1) is 36 bytes of zero instead of 32.

## The questions of the order

- **What a state can spare.** `state_excess`: what its wallet holds above its target, nothing while it is behind on its bonds. State spending and projects
  come later in the week and see what is left.
- **Entry of a guild, plots, licences.** Not touched: the state has no house.

## Decisions

1. The states choose in the first week too: turn 0 is a new year. Else the trunk would wait a year.
2. The cap is taken after the houses' work of the same week. A state that was alone and is ahead stops until the owner has passed it.
3. "At work" is a project on the node in a house that stands in the nation, paid this week or not. While such an owner has no points yet, the state gives
   nothing.
4. A full bar that waits for its turn is no candidate.
5. A capital without people has no scholars: nothing is paid.
6. The pay is marked `PublicWageSource::Excess` like the wages of state spending. It is not a royalty and not in `RoyaltyYear`.

## Checks

| Check | Result |
|---|---|
| New: `research_state` (11), `research::state` (1) | 12 run, 12 passed |
| The eleven on the bare data, before the code | 11 run, 10 failed (the save test passed) |
| With the neighbours, before the last change of two tests | 1027 run, 1027 passed |
| Ten rules broken on purpose, one at a time | each caught by a test; two only after `it_takes_what_nobody_works_on` and `the_state_opens_the_trunk_first` were tightened |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean before the last change of the two tests; `cargo fmt --check` clean after it, clippy runs over them with Task 17 |

"Neighbours" are the tests of research, eras, methods, founding, save, fiscal, macro accounts and player commands.
