# Task 7 report: machines, the change of a method, the player's command

Commit `b54a8dc1`, on top of task 6 (`18bf5b46`). It ends package B; nothing of package C is begun.

## What it does

- `Machines` (`production/machines.rs`): who needs them (M4), what they cost now, and the purchase. Bought in every
  grade from the shelves in reach, own lots first and for nothing, the road paid for every unit, then used up.
- `MethodChange` (`eras/change.rs`): `quote` reads the world and names the first thing that stands against a change;
  `carry_out` pays works and machines, changes the method, puts up for sale what the new recipe does not use, withdraws
  the open requests, adds the sum to `facility_basis` and publishes `MethodChanged`, all in one call.
- `ChangeMethod` (`commands/method.rs`, `PlayerCommand::ChangeMethod { facility, method }`) and `method_view`
  (`views/eras.rs`): for each method of an own workshop its gain a year, cost and what is missing.
- `FirstCosts.machines`: a founder is asked for the machines of a later method. Every caller names the type's first
  method until Task 9, so no founder pays any today.
- Quote and purchase share their walk over the shelves with the seed: `Basket` in `production/seed.rs`,
  `ProductionJob::buy_from` in `production/job/seed.rs`. What a seed costs and in which order it is paid is unchanged.

## Checks

| Check | Result |
|---|---|
| Tests first, with stub bodies | 25 run, 19 failed for want of the rules; the 6 that passed are older tests of the money exchange that the filter also matched |
| The ten tests of the plan, under their names, and 7 more in `tests/method_change.rs`; 4 unit tests | all pass |
| Mutations, one at a time: no withdrawal, no consignment, nothing in the basis, a way back that waits, one that never waits, 53 weeks for 52, a closing workshop let through, a free road | each fails at least one test |
| Mutation: own lots paid for | passed at first; `its_own_gears_come_first` was added and catches it |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| `cargo nextest run --workspace --all-features` | 3656 run, 3656 passed, 97 skipped |
| Nothing changes at (1, 1), 26 weeks, against `18bf5b46` | sample/42/1 worker, sample/42/8, sample/7/1 (78 sections each), free/42/8 (79): 0 differ, `stats.history` included; no layout changed |
| Client: `cargo check --tests --locked` in `Tools/v44/native` | compiles; three warnings about unused test helpers in `fes-sim`, none of them in the files of this task |

`assert_conserved` stands in every test in which something is paid. `the_player_pays_what_the_preview_said` compares the
save and the whole market store before and after the preview: equal, so `preview.rs` needed no change.

Not run: `fes-golden check` (suspended). Tests the default profile leaves out for their length.

## Rulings

1. **Order of refusals** is that of the enum: `Closed`, `SameMethod`, `NotOpen`, `Resting`, `PlaceFull`, `Busy`,
   `NoMachines`. The player reads one reason at a time, the one that lasts longest first.
2. **Failed input (decision 12)** is asked of the present recipe with the workshop's own store counted. Only then, and
   only to an older method, are rest and room skipped. The change is counted at the place all the same.
3. **`Busy`** is: owned by a bank after a seizure (which is also the auction), closing, open commitments, or a title the
   market holds back. `bankruptcy.rs` is called, not changed.
4. **A workshop in debt still gets its machines.** The payer's coins are set apart for the purchase, so neither the debt
   nor the cash of the workshop touches it. The payer may be the workshop itself (needed by decision 13).
5. **`FirstCosts::quote` takes the method literally**: `methods[0]` and not the starting method of the game, so that a
   world that starts in a later era also founds as before. Task 9 replaces the four call sites.
6. **`gain` is a year's**, 52 times the week of `RecipeSite::weekly_gain`, because the client text of Task 24 speaks of
   a year. `royalty_permille` is 0 until Task 14.
7. **`Shut` has `NotFinished` only**; `Kept` comes with Task 14, the entry fee with Task 17.
8. **`Machines` is `pub`, not `pub(crate)`**, as it is a field of the public `MethodChange`. `GoodId` can be serialised
   (feature `serde`), as `NoChange` holds one and goes to the front end.
9. **Files beside the plan's list:** `production/seed.rs` and `production/job/seed.rs` for the shared walk;
   `investment.rs` (three lines shorter), `subsidies.rs`, `state_projects.rs` for the new argument;
   `commands/facility.rs` (`player_at` visible to its sibling); `event_record.rs`. The price helpers of `methods.rs`
   moved to `tests/common/eras.rs`; no asserted value of an older test changed.
10. **Client and web untouched.** `Tools/v44/native` compiles without the new command, which its screens get in Task 24.
    `web/src/sim/types.ts` does not list it; no test asks for that.
