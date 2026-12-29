# Even test parts of the engine check

**The slowest part took 12:45 and 12:23 in the two final runs; the aim was 18 minutes.** The longest test now has a part of its own, the build is shorter, and the test parts no longer download images. The same 4,087 tests run, none lost, none twice, 93 ignored as before.

To move: `b5021ba1`, `8d219483`, `d1415394`, in this order. They sit on `rust-port` at `43e795c8`; no Rust file is changed.

## What the logs say

- **The order was already right.** `workshop_row_is_the_toolsmith_in_its_town` starts within the first second in all three runs, also in 52544658189: it was reported as slow (over 60 s) 60 s after the first test began. The 177 s are at the other end: the part ran on for that long after it. `priority` exists in nextest 0.9.154, works with `--partition` and is in use since `4a28c18a`, so way 1 had nothing left to give.
- **Part 2 was long because that test takes two of the four places for 8 to 13 minutes.** Without it the three parts hold nearly the same work.
- **The runners differ by up to about 2.3 times**, measured on the same tests in 33 jobs. That is more than any difference between the parts.
- **20 to 50 s of every job went into downloading images** (2,527 LFS files of the client, the web page and the documents).

## Changed

| Commit | File | Change |
|---|---|---|
| `b5021ba1` | `engine.yml` | Fourth part `longest`: that one test, chosen by its exact name. Parts 1 to 3: `not (that test)`, by hash as before |
| `b5021ba1` | `engine.yml` | `CARGO_PROFILE_TEST_DEBUG: "0"` for the test job |
| `8d219483` | `engine.yml` | The test job checks out without `lfs: true` |
| `d1415394` | `testing.md`, `testing.ko.md`, a comment in `nextest.toml` | They name the four parts |

- **Why only one test in the fourth part:** alone it took 4:46 to 9:48, and that part is already as long as the others. A second long test beside it would make it the slowest.
- **Building:** in this container a clean build of everything went from 245 to 206 s without debug information, and the build of `longest` took 170 s, because it needs only the integration tests. It builds with `--workspace`, since `-p fes-sim` would leave out the feature `parity` of `fes-data`.
- **A panic still names its file and line.** Checked on a small crate with the same profile, for a failed `assert_eq!` and for an `unwrap` in a dependency. Only the line numbers inside a backtrace are gone, and the check prints no backtrace.
- **LFS:** the engine's code and tests read `data/`, `engine/`, `web/tests/fixtures/commands.json` and `Tools/v44/native/src/trade.rs`. None of them is an LFS file, and both final runs are green without LFS.

## The same tests

Before: run 52552548748 on `f8287f34`, the same engine code. After: all four runs below, with the same result.

| | Before | After |
|---|---|---|
| Ran | 1,357 + 1,381 + 1,349 = 4,087 | 1,357 + 1,380 + 1,349 + 1 = 4,087 |
| Ignored | 93 | 93 |
| Lost / new / in two parts | | 0 / 0 / 0 |
| Moved between parts 1 to 3 | | 0 |

**A new or renamed test always has a part.** The filter and its `not` cover everything between them. Tried with nextest 0.9.154 on a small crate: after a rename the longest test falls into one of the parts 1 to 3 by itself, and `longest` fails with "no tests to run" (exit code 4), so the rename is noticed. `LONGEST` in `engine.yml` then needs the new name.

## Time

Whole part (building / tests), in minutes:

| Run | Part 1 | Part 2 | Part 3 | longest |
|---|---|---|---|---|
| 52544658189, before | 10:42 (3:39 / 5:53) | **22:25** (5:03 / 16:17) | 11:21 (3:50 / 6:51) | |
| 52547457415, before | 10:10 (3:53 / 5:29) | 14:26 (4:07 / 9:28) | **16:35** (4:54 / 10:49) | |
| 52548367411, before | 12:54 (3:52 / 7:59) | **19:05** (4:57 / 13:26) | 11:32 (3:44 / 7:07) | |
| 52552548748, before | 9:23 (3:31 / 5:17) | **12:23** (3:39 / 8:07) | 11:39 (3:45 / 6:47) | |
| 52554158391, `b5021ba1` | 9:52 (3:19 / 5:47) | **16:09** (4:19 / 10:46) | 12:29 (3:20 / 8:16) | 7:28 (1:50 / 4:46) |
| 52556042544, `b5021ba1` | 11:24 (3:28 / 7:11) | 9:25 (3:07 / 5:26) | 11:10 (3:16 / 6:43) | **11:27** (2:42 / 7:41) |
| 52558311107, `8d219483`, final | 11:08 (3:31 / 7:21) | 8:19 (2:59 / 5:06) | 11:32 (3:39 / 7:35) | **12:45** (2:41 / 9:48) |
| 52558323794, `8d219483`, final | 11:24 (3:49 / 7:20) | **12:23** (4:04 / 8:01) | 11:54 (3:22 / 8:15) | 10:35 (2:46 / 7:33) |

- The rest of each part is checkout and tools: 0:35 to 1:07 before, 0:12 to 0:16 in the final runs.
- `lint` is unchanged, about 3 minutes.
- A run uses 47 to 50 minutes of runners in all; the four runs before used 37 to 48.

**The two final runs met no very slow runner.** Part 2 of run 52554158391 did (about 2.2 times the fastest) and took 16:09, still with the LFS download. For the slowest runner seen so far I estimate:

- Parts 1 and 2: 15 to 16 minutes.
- Part 3: 16½ to 17½ minutes.
- `longest`: 13 to 16½ minutes. The longest time ever measured for its test, 14:51 beside other tests, would give about 18½.

So 18 minutes should hold on every runner seen, but with little room on the slowest. Beyond that only the test itself helps: it plays 26 weeks at full scale to look at one workshop. I did not touch it.

## Left as it is

- `lint` still downloads the LFS files. It does not need them either, but it is not the slow job.
