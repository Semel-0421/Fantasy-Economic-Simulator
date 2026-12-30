# Task 15 report: what owners research

Commit `0037ee60`, parent `91fbeb47`. Model: Opus.

## What was built

- `agents/research/choice.rs`: `Prospect` (what a node brings and costs), `from_others`, `term`, and the yearly look of an owner (R8). It runs in
  `ResearchSystem` after the full bars are finished and before idle houses close, so a house that is about to close is used first.
- `tree.rs`: `to_give` (the points to work for after R9) and `can_lead`.
- `research.rs`: `price_of` (decision 29), for this task and the next two.
- `GameDatabase::method_of(def, tech)`: the way back from a node to the method of a type. The review and the patents had it each for themselves.

## Names and lines that differ from the plan

| Plan | Now |
|---|---|
| `prospects(world, services, shares, group)` as a free function | a method of the owner at its look. **Task 22 needs it for the player's group too**: then it gets a door of its own |
| `Prospect { aim, a_year, cost }` | and `weeks`, which the first year and the term need |
| `term(spare, weeks, rules)` | `term(spare, weeks, pay_a_week)`: a house of a higher level is paid more |
| the first seven tests in `research_choice.rs` | the ones on plain numbers are unit tests in `choice.rs` and `tree.rs`, since the names are not public; the rest runs on a world |

## The questions of the order

- **What a group can spare.** `Account::Group(g).spendable` less `group_start_cash` of its kind; the house is taken off before the term is chosen. No bonds.
- **Entry of a guild, plots, licences.** A new house goes through the quote of Task 13 with its plot. Nothing else is touched.

## Decisions

1. "It takes what brings most per coin, if ...": the best node is looked at alone. If the owner cannot pay its first year, it waits a year and does not
   take the second best.
2. `from_others` is the formula of the plan as long as the right is not longer than the time of taking up. Longer than that the plan's formula would count
   more than all others; there the years after `adoption_years` count whole. With the placeholders (5 and 15) it changes nothing.
3. A term is "paid whole" when the owner holds the pay for its weeks, or for the weeks until the node is full if these are fewer.
4. The upkeep of the house (5,000 a week) is not in the first year: R8 and the plan speak of the pay.
5. The state counts among the givers an owner must be able to pass.
6. A customary owner looks at the trades of all its open workshops, also those abroad; what its workshops gain counts in the nation of the house alone.

## Seen on the way (no fault, for the balancing)

In the sample world with 100 M coins for every group nobody goes for tools of era 2, the one node open at the start: 80,000 points cost 16 M, and an owner
with one toolsmith and a cooperage gets 33.9 M over the five years, where 35.0 M would be asked. This is what the design says (two workshops for tools).
So the state opens the trunk (Task 16). The test of the small world therefore starts with tools known; then owners start by themselves.

## Checks

| Check | Result |
|---|---|
| New: `research_choice` (8), `research::choice` (4), `research::tree` (1 new) | all passed |
| The eight on a world before the code was there | 8 run, 8 failed |
| With the neighbours (research, eras, methods, founding, save, player commands, machines, preview) | 544 run, 544 passed |
| `fes-data` (for `method_of`) | 196 run, 196 passed |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean |
