# Windows PC speed check: before and after the parallel groundwork (2026-12-17)

A quick before/after ratio of engine speed on a Windows desktop. One run each. No code was changed.

## Setup

- **PC:** AMD Ryzen 7 2700 (8 cores, 16 threads, 3.2 GHz), 16 GB RAM, Windows 10 Pro.
- **Rust:** rustc 1.99.1 (58cf8f9c3 2026-10-13), cargo 1.99.1.
- **Before:** `6a00c8c8725a10d42e490258a8bc0188ce2ef151`.
- **After:** `9b08fa6b037ae6ffa94474467d150f86e5952d80` (tip of `origin/claude/relaxed-gates-83gt3t` at fetch time).
- **Tool:** `Docs/superpowers/research/2026-12-16-refactor-baseline`, built per commit in its own worktree with `cargo +1.99.1 build --locked --release`.
- **Command:** `fes-refactor-baseline.exe ..\..\..\..\data --dataset fullscale --seed 1 --weeks 13 --pass normal`. Both commits accepted `--weeks`.
- **After, 1 thread:** the same command with `FES_WORKERS=1`. The default run lets the engine pick the worker count (core count, at most 8).

## Result [measured, one run each]

| Part | Before (s) | After, default (s) | After, 1 thread (s) | Before/after (default · 1 thread) |
|---|---:|---:|---:|---:|
| Startup | 82.41 | 54.09 | 63.87 | 1.52x · 1.29x |
| Play, 13 weeks | 70.47 | 21.20 | 22.92 | 3.32x · 3.07x |
| Ordinary turns (11) | 20.75 | 7.69 | 9.76 | 2.70x · 2.13x |
| Quarter open (1 turn) | 40.73 | 12.04 | 11.22 | 3.38x · 3.63x |
| (Note) Quarter close (1 turn) | 8.99 | 1.47 | 1.94 | 6.1x · 4.6x |

Startup parts:

| Part | Before (s) | After, default (s) | After, 1 thread (s) |
|---|---:|---:|---:|
| definitions | 3.39 | 0.22 | 0.02 |
| assignment | 24.95 | 22.49 | 23.72 |
| prehistory | 54.06 | 31.38 | 40.12 |

- **How startup is counted.** The `startup` row is used, not the sum of every `kind=init` row. `startup` is the total of `definitions`, `assignment`, `prehistory` and `arrival`, and the per-turn `init,total` rows (turns 0–19) add up to `prehistory`. Summing every init row counts the same time more than once (218.8 / 139.5 / 165.3 s). The before run's wall time, 153.2 s, matches startup plus play (82.4 + 70.5).
- **Play** is the sum of the `total` rows of turns 20–32: 11 ordinary turns, 1 quarter close, 1 quarter open.
- **Quarter open**, 1 thread (11.22 s), is faster than the default (12.04 s). A single run cannot tell this apart from noise.
- **Wall time:** before 153.2 s, after default 75.6 s, after 1 thread 86.9 s.

## Background load

Not fully controlled. Another session's wasm build was running just before the measurement; it was not stopped (it was not started by this check), and the runs began after it ended. During all three runs, processes this check could not stop kept running: `conhost` about 1.6 cores and `admin-daemon` about 0.6 cores of 16 logical cores. The same load applied to all three runs.

## Raw data

- `raw/fullscale-seed1-w13-6a00c8c.csv` (before)
- `raw/fullscale-seed1-w13-9b08fa6-default.csv` (after, default workers)
- `raw/fullscale-seed1-w13-9b08fa6-w1.csv` (after, `FES_WORKERS=1`)

Columns: `dataset,pass,turn,kind,name,ms`.
