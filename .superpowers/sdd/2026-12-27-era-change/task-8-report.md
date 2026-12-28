# Task 8 report: the first maker and the first wish

Commit `62344cf3`, parent `15ef8c45`. Tests only: the plan says that nothing is added for the first maker and that the task
proves it, and nothing had to be repaired. Model: Opus.

The weekly doors stand in `EraSystem` (`agents.eras`, `LATE + 13`) since package A, so decision 7 needed no move, and
`recipe_profit.rs` is unchanged.

## What the tests prove

| Test | Where | Shows |
|---|---|---|
| `a_first_paper_mill_is_founded_by_an_ordinary_investor` | `tests/eras_shut.rs` | with era 2 known and fibre and timber at hand a rich family founds a mill at the next new year; paper is in trade the week after its first batch |
| `a_known_good_nobody_makes_stays_at_its_usual_price` | `tests/eras_shut.rs` | all eras known, 52 weeks: price and demand of what is not in trade stand still |
| `households_begin_with_the_basic_wish` | `economy/pricing/era_tests.rs` | the demand of the first week is `own_wish` at the usual price, in every city |
| `the_lines_are_built_once_more_when_a_door_opens` | `production/lines_cache.rs` | a finished node alone builds no lines anew, an opened door does it once |

## Set-up worth knowing

- The founding test empties every other shelf, allows four projects a year and one level. Without that the family spends
  its two projects of the year on workshops it took over at auction. In the untouched world it turned two of those into
  paper mills, so the first maker comes by either way.
- The wish is compared with households that can pay for all they wish.

## The note of Task 2: a first maker that starts small

A mill with its inputs at hand works in the week after its founding, long before the next quarterly forecast, so it
starts in full. Only one that waits a whole quarter for its inputs falls to the least plan (100 permille). Its first small
batch opens the door all the same, and the forecast after that plans for the wish. No rule was added.

## Checks

| Check | Result |
|---|---|
| Tests first | all four passed on the unchanged engine, as the task expects |
| Mutations | an empty cell planned at 0: the founding test fails; the base demand left out of the key of the lines: the lines test fails; a resting cell that takes a price step: no test fails, because nobody asks there either way |
| Pricing, lines and `eras_shut` | 68 run, 68 passed |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |

Not run: the whole suite (once, after Task 12).
