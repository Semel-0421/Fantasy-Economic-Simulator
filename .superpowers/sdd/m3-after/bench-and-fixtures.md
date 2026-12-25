# After M3: the bench and the new records

Tree: `rust-port` at `2767a2f6`. Local branch `claude/m3-after-fixtures`, pushed as `claude/eager-planck-4wbhpn`: this environment may push only that name.

## Result

1. **Turn time fails both limits of rule 16.** The game build, one worker, at `2767a2f6`: mean 4.77 s (limit 0.7), worst 25.7 s (limit 1). Last recorded: 0.72 s mean. Two causes are repaired (sections 1b and 1c): mean 1.84 s, worst 10.5 s, results unchanged. Both limits still fail.
2. **All records are made again**, no file over 5 MB, and every `fes-golden check` passes on them.
3. **No engine fault was found by the records.** The step replay differed on turn 104; the cause was the tool's own list of systems, corrected.
4. No test had to be removed.

## 1. Bench

Plan 4c says only "bench" for package C3 and names no command; there is no standing bench (rule 16). Run here: the only turn bench in the repository, `full_scale_turns_0_to_53`, and then the method of rule 16 (full scale, seed 1, 52 playable turns, clock turns 20 to 71, start-up left out). Cloud container, 4 cores. One run each.

**The repository's bench does not measure the game.** `fes-golden` builds `fes-sim` with the feature `testing`, whose self-checks (`shadow::Sequential::compare`, `assert_no_room`, the full section compare of `OpeningCheckpoint`) run inside every turn. So the second row was measured with a small program outside the repository that calls `step_timed` on `fes-sim` without the feature, with the same release profile.

| Build | Workers | Mean | Worst | 52 turns | Building the world with its 20 weeks of prehistory |
|---|---|---:|---:|---:|---:|
| `full_scale_turns_0_to_53` (`testing`, 54 turns) | 1 | 17.74 s | 181.5 s (turn 52) | not split | about 250 s |
| Game build | 1 | **4.77 s** | **25.69 s** (turn 39) | 248.2 s | 120 s |
| Game build | 4 | 3.57 s | 18.26 s (turn 39) | 185.8 s | 144 s |
| Last recorded, 2026-12-18 (`21bf937`, speed-up plan 25.2) | 1 | 0.72 s | not recorded | 37.56 s | not recorded |
| Same | 4 | 0.57 s | not recorded | 29.63 s | not recorded |

The last recorded means are the recorded totals divided by 52. They come from another program (`fes-refactor-baseline`, no longer in the repository) on another container, so read the size of the change, not the digits. The older 0.473 s mean and 0.778 s worst in `port-notes.md` are from Plan 4 of November. Both game-build runs end on the same world hash (`9525556939134050954`): the worker count changes no result.

By kind of turn, game build, one worker (52 turns):

| Kind | Turns | Total | Mean |
|---|---:|---:|---:|
| Ordinary | 44 | 132.1 s | 3.0 s |
| Quarter close | 4 | 22.3 s | 5.6 s |
| Quarter open | 4 | 93.9 s | 23.5 s |

By part, seconds of the same run. A part is counted only on turns where it was among the four slowest systems, so the figures are lower bounds.

| Part | Now | Last recorded |
|---|---:|---:|
| `agents.labor` | 70.8 | not split |
| Quarter open, outside the systems (hiring, exits) | 68.3 | not comparable |
| `agents.merchants` | 31.1 | 10.2 |
| `agents.facility_remote_sale` | 19.9 | 2.9 |
| `economy.pricing` | 9.9 | 4.2 |
| `agents.production` | 4.0 | 3.1 |

**Where the time goes** (stack samples of the game build, one worker; 59 in ordinary weeks, 58 in quarter openings):

- *Fault:* `partnership::assets::AssetReader::collect_shelves` walks every titled lot of the world for every debt a merchant company pays. It is on the stack in 30 of 59 samples of ordinary weeks (all through `pay_from_unit_with` → `call_members` → `members`, mostly from `agents.labor`) and in 18 of 58 of the quarter openings (also through `Desk::distribute` → `lost_capital`). It came with merchant exits, package 2 (`a83534d3`).
- *Repair:* made after this bench, on the user's word; see 1b. An earlier version of this report proposed to build the reader only when capital does not cover the coins due, "since `draws` takes all capital before it reads `own_left`". That was wrong: the first stage of `draws` already reads `own_left`.
- The rest of a quarter opening is the facility hiring survey (`queue_facility_hires`, 19 of 58) and the remote sale (14 of 58), mostly in `Comparison::non_direct` and the carriage quotes. The old plan did not have trails: free mode went from 54 routes to 88. Whether that is the cause was not measured.

## 1b. The repair (`57d17208`)

`LotBook` keeps, for each merchant and company, the cells where it holds a lot (`lots/trader_shelves.rs`; derived, not saved, as `sovereign_cells`). `AssetReader::collect_shelves` and `lots_owned_by` read only those cells, in the same order as before. No rule and no value changed.

Same program, container and method as section 1; one run each, nothing else running.

| Workers | Mean before | Mean after | Worst before | Worst after | 52 turns before | 52 turns after |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 4.77 s | **2.62 s** | 25.69 s | **20.54 s** (turn 39) | 248.2 s | 136.1 s |
| 4 | 3.57 s | 1.97 s | 18.26 s | 10.82 s (turn 39) | 185.8 s | 102.3 s |

| Kind, one worker | Turns | Mean before | Mean after |
|---|---:|---:|---:|
| Ordinary | 44 | 3.0 s | 1.11 s |
| Quarter close | 4 | 5.6 s | 3.0 s |
| Quarter open | 4 | 23.5 s | 18.8 s |

`agents.labor` went from 70.8 s to 4.2 s. `collect_shelves` is on the stack in none of 152 new samples.

**What is left.** The four quarter openings are 75 of the 136 s, and 34 of 40 stack samples there are in the facility hiring survey (`queue_facility_hires`, 19) or `agents.facility_remote_sale` (15), mostly in `Comparison::non_direct` (21). Next are `agents.merchants` and `economy.pricing`, in every week. None of these was touched in this repair; the quarter openings are in 1c.

| Check of the repair | Result |
|---|---|
| World hash after the bench, 1 and 4 workers | `9525556939134050954`, as before |
| `fes-golden check` | 300 ported, 4 not ported, 0 different |
| `check --steps` | 504 equal |
| `check --runs`, all five runs | all comparisons match; final hashes match |
| `fes-sim` tests of partnership, markets, labor, hiring, succession, saves, seasons, facilities, merchants and neighbours | 934 passed |
| `cargo fmt --check`; workspace clippy | clean |

New test: `the_trader_shelves_follow_every_change_of_the_lots` (add, part and whole removal, return, retitle, move). With the feature `testing`, every save also compares the kept cells with a full walk.

## 1c. The quotes of the quarter opening (`ba38bc4b`)

One opening surveys about 250,000 lots twice (hiring, sale), but they stand on only 17,500 shelves (facility and cell), and the lots of a shelf mostly ask for the same quotes: 2.9 million outside quotes in the hiring survey had 1.0 million distinct (shelf, destination, units).

- `ShelfQuotes` (`remote_sale/scratch.rs`) keeps the outside quotes, direct trips and their returns while the lots stand on the same shelf. A sale drops them.
- The rooms of the outside carriers are kept as one list for each origin and good, so a lot visits only destinations with a carrier, not every destination and row (39 million visits an opening).

What depends on the lot itself (its cost, the local market, wholesale, agencies) is still computed for each lot, and the order of the choices is the same. No rule and no value changed.

Same program, container and method as section 1; one run each, nothing else running. "Before" is after 1b.

| Workers | Mean before | Mean after | Worst before | Worst after | 52 turns before | 52 turns after |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 2.62 s | **1.84 s** | 20.54 s | **10.53 s** (turn 39) | 136.1 s | 95.6 s |
| 4 | 1.97 s | 1.31 s | 10.82 s | 6.60 s (turn 52) | 102.3 s | 68.2 s |

| Kind, one worker | Turns | Mean before | Mean after |
|---|---:|---:|---:|
| Ordinary | 44 | 1.11 s | 1.08 s |
| Quarter close | 4 | 3.0 s | 2.6 s |
| Quarter open | 4 | 18.8 s | 9.4 s |

**What is left.** No single fault stands out in the samples of an opening any more. The quotes are still about two thirds of its main-thread time, spread over many small lookups; opening the quarter's hiring (`open_quarter`) is about a fifth. An ordinary week alone (1.08 s) is over both limits, so the openings are not the only part left.

| Check of the repair | Result |
|---|---|
| World hash after the bench, 1 and 4 workers | `9525556939134050954`, as before |
| `fes-golden check`; `--steps`; `--runs`, all five runs | 0 different; 504 equal; all comparisons and final hashes match |
| `fes-sim` tests of the same groups as in 1b, with remote sale and carriage | 986 passed |
| `cargo fmt --check`; workspace clippy | clean |

New tests: `scratch_tests.rs` (another shelf or a sale prices again; a stale quote is caught). With the feature `testing`, every reused quote is compared with a fresh one. The probe counters `facility_quotes.service_rooms_*` are out: the lookup they counted no longer exists.

## 2. Records

`fes-golden record`, one worker. The parts of `--all` were run as separate calls, and `fullscale/turns.json` through the same function `--all` calls. Total about 20 minutes, 11 of them for the full-scale file.

Compared with the last committed records (the parent of `2eb307fb`), no world hash is equal. The causes, by letter:

- **S** silver unit: money values are 100 times the old ones (prices, with rounding; wages, upkeep, start cash).
- **M** tile map and trails: free mode has 88 routes (4 written, the rest trails), was 54; new terrain "trail", `world.tile_roads`, `world.works`, tariffs of 12 places, tags of 20.
- **F** Plans 4, 4b, 4m and 4c: private banks, funds, shares, coinage, credibility, treasure, mining rights, hoards, emergencies, debt service.
- **N** seasons stage 1: standing crops, spoilage, 12 goods preserved, demand for fresh fish, the drought and bumper harvest events leave the event list.
- **X** merchant exits. **R** one aid per recipe (`64395471`): `Aids` and `Inputs` of 5 recipes.
- **L** the demand curve takes the shared `Fx::log2` (`519bb1f2`); the last digits of prices move.

| File (`engine/fixtures/`) | Size | Why it changed |
|---|---:|---|
| `data/config_effective.json` | 22 KB | S, M, F, N, R: 103 keys new, 15 gone (old mint, deposit interest, bank run, `market.decay_*`) |
| `data/config_defaults_effective.json` | 22 KB | the same |
| `data/config_fields.json` | 33 KB | S, M, F, R |
| `data/definitions.json` | 86 KB | S (`BasePrice` of all 212 goods), N (`IsPreserved` of 12 goods, `BaseDemand` of fresh fish, 2 events gone), R, M |
| `data/hashes.json` | 144 B | all of the above; all four hashes differ |
| `build/nodes.json` | 13 KB | M: routes only, the 36 nodes are equal |
| `build/systems.json` | 3 KB | new: `agents.debt_service` and `economy.emergency` (F), `seasons.store_spoilage` (N), `agents.tile_works` (M) |
| `runs/{Default_Seed1_ThirtyYears, Default_Seed2, Default_Seed3, NoBills}/start.save` | 0.54 MB each | S, M, F, N, X, R |
| the same four, `turn0.json` | 3 KB each | the same |
| `runs/Default_Seed1_ThirtyYears/turns.json` | **4.997 MB** | the same and L; 75 sections a turn, were 49 |
| `runs/{Default_Seed2, Default_Seed3, NoBills}/turns.json` | 0.83 MB each | the same |
| `runs/Default_Seed1_Living/turns.json` | 0.84 MB | the same; 76 sections, were 50 |
| `runs/Default_Seed1_ThirtyYears/steps/turn_{0,1,3,51,52,53,103,104}.bin.gz` | 0.13 to 3.7 MB | the same; kept in Git LFS, as before |
| `fullscale/turns.json` | 0.6 KB | the same, on the new full-scale map |
| `primitives.json`, `written_roads/` | | not touched |

The causes are read from the differences of the files and the merged plans. No cause was tested alone.

The 30-year `turns.json` is 3 KB under the 5 MB limit. One more saved section takes it over: keep fewer turns in it then, or store it compressed.

## 3. Checks

| Check on the new records | Result |
|---|---|
| `check` (start saves, data hash) | 300 ported, 4 not ported, 0 different |
| `check --steps` | 504 equal, 0 different, after the correction below |
| `check --runs`, the 30-year run | all 1561 comparisons match; final hash match; 351 s |
| `check --runs`, seeds 2 and 3, `NoBills` | all 261 comparisons match; final hash match |
| `check --runs`, `Default_Seed1_Living` | all 260 comparisons match; final hash match |

**Corrected in the tool (`fes-golden/src/steps.rs`).** First run: `turn 104 system:agents.defense: different (section agents.banks, first differing byte 4)`, 14 steps of turn 104 in all. `PORTED_SYSTEMS` lacked eight systems of the pipeline, so the replay laid their recorded sections over the world and never ran them. The list now has all of them, and `agents.trader_loans`, which no longer exists, is out. Which of the eight carries the state that defense missed was not traced.

To rule out a save fault, a temporary test (not committed) played the five kept runs for 240 turns and, on every 13th turn and the first two of each year, also loaded the save and played that turn: every world hash was equal.

`fullscale/turns.json` is read by no check and no test, as before.

| Tests, all features | Result |
|---|---|
| Packages `fes-golden`, `fes-core`, `fes-data`, `fes-save` | 215 passed, 1 skipped |
| `fes-sim` integration tests that read recorded files before `2eb307fb`, with their neighbours (replay, full run, prehistory, start, build, world, pipeline, old saves) | 119 passed |
| `cargo fmt --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |

**Tests removed: none.** `2eb307fb` already took out the tests that pin recorded numbers, and no `cargo test` reads the new records; only `fes-golden check` does. `primitives.json` is read by `fx_vectors` and `det_vectors`, which pass.

## 4. Other files changed

- `.github/workflows/engine.yml`: the `fes-golden check` steps are back, as `testing.md` asks; a commit of its own, so the lead can leave it out.
- `Docs/superpowers/testing.md`, `testing.ko.md`, `engine/fixtures/README.md`: the "no records" notes replaced.
- Engine: the repairs of sections 1b and 1c only. No data file is changed.

## Open for the lead, and decided

1. The turn time still fails rule 16. Decided by the user, 2026-12-25: no more speed work now; it is taken up again if the turn time becomes a problem. Known and left as it is: ordinary weeks 1.08 s, quarter closes 2.6 s, quarter openings 9.4 s on average (one worker). Where to start then: `agents.merchants` and `economy.pricing` in ordinary weeks, the quotes and `open_quarter` in the openings (section 1c).
2. Rule 13 of `agent-rules.md` still says "suspended until the records are made again". Whether it is in force again now, or after balancing, is the lead's to say. The restored CI steps make every later change of rules or data red until the records are made again.
3. Not run, by the order: the full suite, the long gate, the 10-year runs, the report examples.
