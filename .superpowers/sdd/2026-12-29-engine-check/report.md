# The engine check in parallel jobs

**One run takes 12 minutes instead of 33.** The slowest part took 12:02; the aim was 18 minutes. The change is the one commit `4a28c18a`: it applies to `a5486878` as it is and can be moved alone. For a green run the head also needs `37516599` (a unit test of the repairs) and `cbd3cd07` (the mine test).

## Built

| File | Change |
|---|---|
| `.github/workflows/engine.yml` | The job `engine` became `lint` (fmt, clippy, doc tests) and `test` (three parts, `fail-fast: false`). `scope`, its gate, the triggers, the `workflow_call` output, the toolchain and `FES_WORKERS: "0"` are as before. Both jobs have `contents: read` |
| `engine/.config/nextest.toml` | New profile `ci`: `default-filter = "all()"`, so all three tests that the default profile leaves out run too |
| `Docs/superpowers/agent-rules.md` | Line 118: after an asset push "the lint and test jobs are skipped" |

- **Nextest:** the prebuilt release 0.9.154, checked against its SHA-256. No action, no secret.
- **Limits:** a test is stopped after 20 minutes, `workshop_row_is_the_toolsmith_in_its_town` after 30. The longest seen was 14:51, that test on a slow runner.
- **Kind of partition: `hash`.** The part with `workshop_row…` is the critical one in every kind, and `hash` puts the least beside it (time of the other tests of its part, calculated from the measured times: `slice` 1,666 s, `count` 1,605 s, `hash` 1,578 s). A test's part follows from its name alone, so a new test does not move the others, as it does with `slice`.
- **Order:** `workshop_row…` and `stock_burst_stops_credit…` start first and take two of the four places, because the engine works in several threads. The other long tests come next. In run 52529182668 `stock_burst…` waited for two free places until the end and then ran alone for four minutes; `4a28c18a` corrects that.

## The same tests

Base: run 52510777069 on `a5486878`, one job. Head: run 52535196191 on `4a28c18a`.

| | Base | Parts 1 + 2 + 3 |
|---|---|---|
| Ran | 4,040 | 1,345 + 1,368 + 1,333 = 4,046 |
| Ignored | 93 | 93 |
| Doc tests | 0 in 5 crates | 0 in 5 crates (job `lint`) |
| In the base and not in a part | | 0 |
| In two parts | | 0 |
| New | | 6, all of `lord_farm`, from the repairs after review 1 |

- With the code of the base the two lists are equal: the trial run 52515317667 ran 4,040 tests, none lost, none new, none twice.
- **How the names were matched:** by binary and test. The n-th `Running …` line of `cargo test` belongs to its n-th block of results. `unittests src/lib.rs (fes_sim-…)` is `fes-sim` in nextest, `tests/main.rs (integration-…)` is `fes-sim::integration`, and so on for all 29 binaries. Test names are the same in both.
- The three long tests ran and passed: `workshop_row…` and `ten_years…` in part 2, `write_web_fixtures` in part 3.
- No test passes under `cargo test` and fails under nextest.

## A red test makes the run red

- `4cbeaa57` made one assertion of `fes-core::ids_and_enums` fail, `e98b66cb` took it back. In run 52515317667 part 3 failed on it after running all its other tests, part 2 without a red test stayed green, and the run was red. (Part 1 was red too, by the mine test that is red on the base.)
- The final form showed it too, without intent: in run 52529182668 one unit test was red (repair 5, now `37516599`). Part 3 failed, parts 1 and 2 were green, the run was red.
- The first attempt (`b18b880d`, run 52514074595) showed nothing: its checksum was of another build, and it ended before the tests.

## Time

| Run | Whole run | lint | Part 1 | Part 2 | Part 3 |
|---|---|---|---|---|---|
| 52510777069, base, one job | 32:54 | | | | |
| 52515317667, trial with `slice` | 20:48 | 2:56 | 20:43 | 13:04 | 10:29 |
| 52529182668, `hash`, old order | 19:34 | 3:14 | 14:43 | 12:57 | 19:31 |
| **52535196191, final, green** | **12:06** | 3:00 | 12:02 | 11:45 | 11:32 |

Of a part of the final run about 1 minute is checkout and tools, 3:14 to 3:51 the build and 6:48 to 7:42 the tests. Building is not most of the time.

**The runners differ a lot, and three runners draw a slow one more often than one.** The same build took from 3:14 to 5:04. A single job on a slow runner took 46 minutes (run 52495403319). For the parts on a slow runner:

- Part 1: 14:43, measured.
- Part 3: about 17½ minutes. Calculated from run 52529182668 with the corrected order, by nextest itself on tests that only sleep.
- **Part 2: about 16 to 19½ minutes, an estimate.** It has not met a slow runner yet. It holds `workshop_row…`, which alone took 6:30 to 14:51, so such a run can miss the 18 minutes.

I added no fourth part and no cache. If part 2 turns out too slow, the lever is `workshop_row…` itself: it builds the start of its scenario at full scale, 26 weeks in, only to look at one workshop. A shorter way to that state changes the test, so it is only a proposal.

## Left as it is

- `Docs/superpowers/agent-rules.ko.md`, line 159, still says that the engine job skips its checks, and `testing.md` does not name the profile `ci`. The order allowed only the three files above.
- Before `4a28c18a` the branch holds the trial (`0f620202`, `ce8d533d`, `2277118e`), the red proof and what took them back. None of it needs to be moved.
- The final run used 38 minutes of runners in all, the single job 33.
