# Task 3 report: what the eras cost

Commit `2d692224`, parent `5625b7d7` (the report of Task 2). New: `engine/fes-sim/examples/era_report.rs`. No engine
code changed.

**In short.** Four eras are inside both limits of the plan: in the game build a week takes 1.07 times that of one era
(limit 1.25) and memory is 1.11 times (limit 1.3). The first runs were made with the feature `testing`, as the plan's
command has it; that is the checking build, and its times are mostly those of its checks. So the three runs were
repeated once without it, by decision of the lead session ([Lead 12-28]), not of the user.

## The table

`data/fullscale`, seed 1, 8 weeks, start era 1. In brackets: the ratio to last 1.

| | last 1 | last 2 | last 4 |
|---|---|---|---|
| Market cells, either build | 151,186 | 194,686 (1.29) | 266,272 (1.76) |
| Save bytes, either build | 149,564,463 | 164,170,210 (1.10) | 184,859,404 (1.24) |
| Highest memory, kB, **game build** | 1,276,080 | 1,273,036 (1.00) | 1,416,640 (1.11) |
| ms a week, mean, **game build** | 929 | 936 (1.01) | 993 (1.07) |
| ms, week 7, which opens the quarter, **game build** | 2,877 | 2,864 (1.00) | 2,830 (0.98) |
| ms a week, mean of the other seven, **game build** | 651 | 660 (1.02) | 730 (1.12) |
| Highest memory, kB, checking build | 2,348,996 | 2,436,292 (1.04) | 2,559,744 (1.09) |
| ms a week, mean, checking build | 14,548 | 19,301 (1.33) | 20,698 (1.42) |
| ms, week 7, which opens the quarter, checking build | 84,285 | 119,399 (1.42) | 131,230 (1.56) |
| ms a week, mean of the other seven, checking build | 4,586 | 5,002 (1.09) | 4,908 (1.07) |

The highest memory includes the save, which is written before it is read.

## The runs

All six: one process each, one after the other, nothing else running, 4 workers. Machine: cloud container, 4 cores
(Intel Xeon, 2.30 GHz), 16,473,212 kB of memory, Linux. The program was started without cargo, whose configuration
sets 1 worker; the game uses the cores of the machine too.

**Game build**: release, without `testing`, engine of `e7c83edc` (the licence correction; it acts at the new year,
which is not within the 8 weeks).

```text
$ era_report load ../data/fullscale 8 1
market cells: 151186
save bytes: 149564463
ms a week: mean 929, longest 2877 (4 workers; 578 556 555 562 559 1223 2877 521)
highest memory: 1276080 kB
exit 0 after 89 s
$ era_report load ../data/fullscale 8 2
market cells: 194686
save bytes: 164170210
ms a week: mean 936, longest 2864 (4 workers; 648 566 546 561 572 1199 2864 531)
highest memory: 1273036 kB
exit 0 after 88 s
$ era_report load ../data/fullscale 8 4
market cells: 266272
save bytes: 184859404
ms a week: mean 993, longest 2830 (4 workers; 690 578 561 555 607 1466 2830 656)
highest memory: 1416640 kB
exit 0 after 93 s
```

**Checking build**: release with `testing`, engine of `14f845cf` (Task 2).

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

## Against the plan's limits

Four eras when a week takes at most 1.25 times and memory at most 1.3 times that of one era. Read from the game build:

| | Limit | last 2 | last 4 |
|---|---|---|---|
| A week, mean of the eight | 1.25 | 1.01 | 1.07 |
| A week, without the one that opens the quarter | 1.25 | 1.02 | 1.12 |
| Highest memory | 1.3 | 1.00 | 1.11 |

By the plan's rule: **four eras**. The choice is the user's.

What the runs do not show: no code finishes a node yet, so the goods of the later eras are not in trade in these weeks,
and their cells rest and cost little. Once they are in trade, a world of four eras works on 1.76 times the cells of one
era and a world of two on 1.29 times. What that costs is not measured; it can be when research runs. Each figure is one
run; differences of a few percent are noise.

## Why the first runs did not answer the question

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

So most of the time in the checking build is that of the checks.

## The short check

`cargo run --release --example era_report --features testing -- load ../data/free 8 4` prints four lines:

```text
market cells: 5850
save bytes: 6051363
ms a week: mean 59, longest 183 (1 workers; 183 41 42 41 42 40 42 41)
highest memory: 47424 kB
```

Stopped here, as ordered. Task 12 and package B are not begun.

## The client's test code

`cargo check --tests --locked` in `Tools/v44/native`, only the check: **it compiles**, `asset_tests.rs` and
`delivery_tests.rs` included (Task 1 changed one line in each; both are in the list of files the compiler read). Engine
and client at `242a6795`. The first try stopped at `gdk-sys`, before the client's own code, because the container had no
GTK; with the packages `libgtk-3-dev` and `libwebkit2gtk-4.1-dev` of Ubuntu 24.04 it went through. Nothing in the client
was changed and no test was run.

Built without `testing`, `fes-sim` warns that `ResearchTree::finish` is not used: only tests finish a node until the
package that brings research. Two more such warnings are older than this package.

## Repairs after the review

Commit `d4845f91`, on top of package B's Tasks 4 and 5; it touches the code and tests of package A only.

| Finding | Repair |
|---|---|
| F1: data in which the first workshops of a node can never run was loaded | `research::check` refuses it: the inputs of the types new in a node, or of all its types where none is new, and there the machine good too, come from the start, the node or one before it. The error names node, type and good |
| F2: a cell that rested carried what was laid down and sold in it into the first week of trade, and an unknown good that was gone again opened its door later | after each week's look at the doors the marks (`deposited_owned`, `sold_owned`) of every cell that rested until then go to 0, those of the goods that open now included, whether or not a good is waiting (`MarketStore::clear_rest_marks`) |
| F3: no test for an older or damaged section | tests of `WorldState::load_section`; no code changed |

**A later good that nobody makes** counts as missing too. Both data folders load with it in all ten spans
(`shipped_data_loads_in_every_span`). Two tests of `facility_eras.rs` had such data by accident (a plant that needs a
steel made nowhere, or by a node the plant did not wait for); their plant takes flour now, no asserted value changed.

**Tests seen to fail before the repair:** `a_bad_tree_is_refused` (two rows more, an input and a machine good),
`a_later_good_that_nobody_makes_is_missing`, `the_first_workshops_of_a_node_can_get_what_they_need` (the shipped tree
loads; the same tree without its order is refused, both folders), `the_first_week_of_trade_counts_nothing_from_before`,
`an_unknown_good_that_is_gone_again_opens_nothing_when_it_becomes_known`.

**Tests green from the start,** because they guard what already held. Each was seen to fail with the guarded line
broken on purpose, and the line was put back: `a_type_that_changes_its_method_waits_for_nobody_where_another_is_new`
(every method of the node asked), `an_older_section_shuts_the_door_again` (no `restore_trade` on load),
`a_damaged_section_of_doors_or_nodes_is_refused` (a door of 2 let through; then a turn of -2 let through).

| Check | Result |
|---|---|
| `cargo nextest run --all-features`, `fes-data` and `fes-sim` | 3575 run, 3575 passed, 96 skipped |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| Nothing changes at (1, 1), 26 weeks, against `b0580091` | sample/42/1 worker, sample/42/8, sample/7/1 (78 sections each), free/42/8 (79): 0 differ |
| Marks at (1, 1) | in these worlds no good rests at all (0 cells in the sample world with seeds 42 and 7 and in the free one, looked at after each of the 26 weeks), so `open_doors` returns before it touches a mark |

One thing follows from F2: `closing_pending` of the price statistics counts `sold_owned` and is read at the end of the
week, after the look at the doors. A unit sold of a good that is not in trade is no longer in it.
