# Task 3 report: what the eras cost

Commit `2d692224`, parent `5625b7d7` (the report of Task 2). New: `engine/fes-sim/examples/era_report.rs`. No engine
code changed.

**In short.** Memory and save size are inside the proposal for four eras. The time cannot be judged from these runs:
they were made with the feature `testing`, as the plan's command has it, and that build is not the game. One week of
the eight, the opening of a quarter, makes up about three quarters of the time, and there the checks copy and compare
the whole world.

## The three runs

`data/fullscale`, seed 1, 8 weeks, start era 1; release build with `testing`; one process each, one after the other,
nothing else running. Machine: cloud container, 4 cores (Intel Xeon, 2.30 GHz), 16,473,212 kB of memory, Linux. 4
workers: the program was started without cargo, whose configuration sets 1; the game uses the cores of the machine
too.

```text
$ era_report load ../data/fullscale 8 1
market cells: 151186
save bytes: 149564463
ms a week: mean 14548, longest 84285 (4 workers; 3813 3798 3770 3798 3743 9663 84285 3515)
highest memory: 2348996 kB
exit 0 after 327 s
$ era_report load ../data/fullscale 8 2
market cells: 194686
save bytes: 164170210
ms a week: mean 19301, longest 119399 (4 workers; 4646 4150 3930 4222 4157 10193 119399 3715)
highest memory: 2436292 kB
exit 0 after 386 s
$ era_report load ../data/fullscale 8 4
market cells: 266272
save bytes: 184859404
ms a week: mean 20698, longest 131230 (4 workers; 4165 4105 4034 4048 4078 9976 131230 3949)
highest memory: 2559744 kB
exit 0 after 396 s
```

| | last 1 | last 2 | last 4 |
|---|---|---|---|
| Market cells | 151,186 | 194,686 (1.29) | 266,272 (1.76) |
| Save bytes | 149,564,463 | 164,170,210 (1.10) | 184,859,404 (1.24) |
| Highest memory, kB | 2,348,996 | 2,436,292 (1.04) | 2,559,744 (1.09) |
| ms a week, mean | 14,548 | 19,301 (1.33) | 20,698 (1.42) |
| ms a week, longest (week 7) | 84,285 | 119,399 (1.42) | 131,230 (1.56) |
| ms a week, mean without week 7 | 4,586 | 5,002 (1.09) | 4,908 (1.07) |

In brackets: the ratio to last 1. The highest memory includes the save, which is written before it is read. Cells and
save bytes do not depend on the build.

## Why the times do not answer the question

- Week 7 is turn 26 (20 weeks of prehistory), the first week of a quarter: hiring survey and remote sale. With
  `testing` each checkpoint of the hiring writes the whole statistics section and a copy of the whole world to compare
  (`stats/save/rollback.rs`, `agents/intermediation/hiring/checkpoint.rs`), and reused quotes are computed again. The
  speed plan found the same (`Docs/superpowers/plans/2026-12-26-time-growth-repair.md`, "Evidence"): 110 to 260 s for
  such a week in the checking build against 9.4 s in the game build.
- The same program on `data/free`, 8 weeks, 4 workers, with and without `testing` (week 1 opens a quarter there):

| `data/free` | last 1: mean, longest | last 4: mean, longest |
|---|---|---|
| with `testing` | 39, 143 | 45, 157 |
| without | 9, 21 | 9, 24 |

So most of the time measured is the checks' own. Each figure is one run; small differences (last 2 against last 4 in
the plain weeks) are noise.

## The short check

`cargo run --release --example era_report --features testing -- load ../data/free 8 4` prints four lines:

```text
market cells: 5850
save bytes: 6051363
ms a week: mean 59, longest 183 (1 workers; 183 41 42 41 42 40 42 41)
highest memory: 47424 kB
```

## Against the proposal

Four eras when a week takes at most 1.25 times and memory at most 1.3 times that of one era.

- Memory: 1.09 for four eras, 1.04 for two. Inside.
- Time: 1.42 for four eras and 1.33 for two by the mean as measured, 1.07 and 1.09 without week 7. Not decided.

**Proposed before the user chooses:** the same three runs once more without `testing`, in less than the 19 minutes
these three took. They were not made, because the plan says once and rule 16 leaves benchmarks to the user. The
program builds without the feature, and its head says how to run it so.

Stopped here, as ordered. Task 12 and package B are not begun.
