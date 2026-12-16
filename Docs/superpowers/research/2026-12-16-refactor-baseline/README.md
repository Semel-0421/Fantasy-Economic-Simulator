# Engine baseline before refactoring · 2026-12-16

Measure the opening and closing pipeline functions separately before choosing a refactor. Full-scale turns 26, 39, 52 and 65 took 53.33, 54.16, 117.33 and 72.44 seconds, 75.2% of the 52-week total.

## Conditions and normal step results

codex/test-restructure d71c77ec4ed76109524d38bd8c0772c884de74d6. Windows, Ryzen 7 2700, approximately 16 GiB RAM, Rust 1.99.1, release opt 3, LTO, one codegen unit. Default modules, shipped data, seed 1, LOD 1, sized start, no commands. Fresh worlds for one normal and one instrumented run per dataset. Background load uncontrolled. No variance estimate, rendering or save/load timing. Free covers turns 26–77 after 26 prehistory weeks, fullscale 20–71 after 20.

| Segment | Free | Fullscale |
|---|---:|---:|
| Definitions, map and builder | 0.022 s | 0.017 s |
| Pipeline and initial assignments | 0.294 s | 25.025 s |
| Prehistory and warm-up | 1.357 s | 49.346 s |
| Startup including arrival | 1.673 s | 74.388 s |
| 52 playable turns | 2.903 s | 395.206 s |
| Ordinary mean, 44 | 24.21 ms | 1741.75 ms |
| Ordinary median | 23.40 ms | 1645.22 ms |
| Nonannual quarter opening mean, 3 | 317.11 ms | 59977.01 ms |
| Nonannual quarter close mean, 3 | 130.04 ms | 5522.61 ms |
| Year close 51, one sample | 123.23 ms | 4736.79 ms |
| Year opening 52, one sample | 372.95 ms | 117333.38 ms |

## Where to measure next

The separate step_clocked fullscale run took 394.478 s and omits normal event report conversion. In engine/fes-sim/src/pipeline.rs:128–151 the system and dispatch timers leave 237.30 s (60.2%) unattributed, rising to 86.3% at nonannual quarter openings. Split begin_turn:203 and finish_turn:240 from other overhead. Measure queue_facility_hires:215/225, open_quarter:227, relocation::dispatch:231 and stats::finish_turn:270 before attributing cost.
Contracts took 45.6% at year opening and 55.82 s (14.1%) overall. Count candidates and evaluations. Merchants took 41.4% of ordinary weeks and 37.01 s (9.4%) overall. Facility remote sale took 27.71 s (7.0%) and pricing 10.38 s (2.6%). Free merchants and remote sales took 23.5% and 16.9%. Profile initialization separately. Compare work counts, currency balances, settlement, contract outcomes and event order alongside timings.

## Handoff

14c 52e5b4b accepted in R-86. Plan ed3ed60, Tasks 1–5 409841e, 90e7e04, fae90e2, a127e44, d71c77e. R-87 uses turn 38 for the stale-rate control. R-88/89 cover actual writer cadence and independent register acceptance. R-90 covers the missing hold control and storage.
Nextest 0.9.152 with six workers, test opt 2, debug 0. Full gate 1857.822s excluding compilation, 1251/1256 passed, 39 skipped, exit 100. Plan 3 comparator exit 0, same five R-6 failures (three contract text cases, refused resume and six of twelve sold). See D:/FES-target/test-restructure/t6/full.txt and nextest-compare.txt. The 66.7% reduction from 5584.563 s includes changed test coverage per gate and cannot measure engine speed.
User paused Task 6 after the full gate and 25-test long listing. Pending final quick and long runs, independent comparison, commit and Plan 3 Simulation acceptance with bilingual reports. Rules saved as D:/FES-target/test-restructure/refactor-baseline/task6-rules.patch, unapplied. No engine optimization or gameplay or save change. Only large shared snapshots used C:/FES-large-tests. Same 157679753-byte file birth to last write gave SSD 42.6 MB/s, HDD 54.2 MB/s. Single cached observation, HDD run interrupted by user, no disk or end-to-end conclusion.

## Reproduction

Use src/main.rs, times.csv, summary.py, summary.txt and nextest-compare.txt. Run from the repository root. summary.py reads times.csv. Do not add individual rows to total. Dispatch occurs once per phase.


```powershell
Set-Location 'Docs/superpowers/research/2026-12-16-refactor-baseline'
$env:CARGO_TARGET_DIR='D:/FES-target/test-restructure/native'
$env:CARGO_BUILD_JOBS='4'
cargo build --locked --release
& "$env:CARGO_TARGET_DIR/release/fes-refactor-baseline.exe" '../../../../data' > repeat.csv
```

## Probe-baseline runs (plan 2026-12-16-engine-probe-baseline, Task 3)

Rows and turn classes are described in `src/lib.rs`; `src/main.rs` lists the flags. `--dataset s1` builds scenario `s1_first_venture` on the full-scale data the way `engine/fes-sim/tests/scenario_play` does (`SimulationBuilder::from_data(...).scenario(def)`, seed 11 from the scenario) and times each of its 53 start-up weeks around `pipeline.advance` (normal pass) or `step_clocked` (profile pass); history application, the authored opening hold and arrival stay outside the week rows. `--startup-limit N` is for smoke runs. Summaries: `../2026-12-16-engine-probe-baseline/summary.py`.

```bash
cd Docs/superpowers/research/2026-12-16-refactor-baseline
export CARGO_TARGET_DIR=/home/user/fes-target-b/harness CARGO_BUILD_JOBS=4
cargo build --locked --release
for i in 1 2 3; do "$CARGO_TARGET_DIR/release/fes-refactor-baseline" ../../../../data --dataset s1 \
  > ../2026-12-16-engine-probe-baseline/raw/s1-seed11-run$i.csv; done
```

WASM (one run each, profile pass, `performance.now`; needs `wasm-bindgen-cli` 0.2.100 and the engine toolchain 1.99.1 with `wasm32-unknown-unknown`; no `wasm-opt`):

```bash
export CARGO_TARGET_DIR=/home/user/fes-target-b/harness-wasm CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner
for case in fullscale_seed1 s1_seed11; do
  cargo +1.99.1 test --locked --release --target wasm32-unknown-unknown --test wasm -- --include-ignored --nocapture $case \
    | grep -E '^(dataset|fullscale|s1),' > ../2026-12-16-engine-probe-baseline/raw/wasm-$case-run1.csv
done
python3 ../2026-12-16-engine-probe-baseline/summary.py ../2026-12-16-engine-probe-baseline/raw/*.csv
```

## Equality harness (plan 2026-12-16-engine-exact-speedups, Task 1)

- `--digest PATH` writes `dataset,phase,turn,save_sha256,events,events_sha256` to PATH (`src/digest.rs`): one row after the opening assignment (`opening`, turn -1) and one after every start-up week (`startup`) and play week (`play`), with the SHA-256 of the save bytes, the week's event count and the SHA-256 of the events' `Debug` text in delivery order. One dataset and one pass per run; timing rows still go to standard output.
- `--invariants` checks `src/invariants.rs` at the same points and fails the run at the first violation with the stage, turn and entity: coins (each continent's money equals its coin supply, as `tests/coin_conservation.rs`); goods (market lots, cargo lots, input-store lots and request lots never negative; market lots add up to the shelf total, cargo lots to their row quantity, input lots to the slot quantity); journal (each new cash and goods posting is positive, between two different accounts, the genesis account only mints, seeds or writes off, and is dated after the last closed quarter and not after the current turn; accruals positive between two accounts); contracts (a closed carriage contract has no shipment and no open replacement, a closed agency holds no shelf custody, supply quantities, escrows and claims non-negative, listed debts outstanding); ownership (each facility and merchant, with its vehicle, has one valid owner; each share row one facility and one holder, no repeats).
- `compare.py A.csv B.csv` prints the first differing row and field, or `identical N turns` (N counts the opening row); exit 1 on a difference.
- Reference digests and their conditions: `../2026-12-16-engine-exact-speedups/digests/`.

```bash
cd Docs/superpowers/research/2026-12-16-refactor-baseline
export CARGO_TARGET_DIR=/home/user/fes-target-a CARGO_BUILD_JOBS=2
cargo +1.99.1 build --locked --release --no-default-features
bin="$CARGO_TARGET_DIR/release/fes-refactor-baseline"
"$bin" ../../../../data --dataset fullscale --seed 1 --pass normal --invariants --digest fullscale-seed1.csv > /dev/null
"$bin" ../../../../data --dataset s1 --pass normal --invariants --digest s1-seed11.csv > /dev/null
python3 compare.py ../2026-12-16-engine-exact-speedups/digests/fullscale-seed1.csv fullscale-seed1.csv
```
