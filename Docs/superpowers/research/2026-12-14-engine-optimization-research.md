# Engine optimization research: build, test and simulation time

Date: 2026-12-14. Scope: research and measurement only. Nothing in the engine was changed. Optimization work starts after Plan 3 and Plan 4 are built.

Code measured: `codex/plan3-impl` at commit `dddc48f` ("Plan 3 5: bankruptcy and custody"), checked out as a detached worktree at `D:/FES-opt-research-wt`. That worktree held one extra file, the throwaway probe `fes-sim/tests/opt_probe.rs`. It is described in section 2.4. It was deleted with the worktree, and a copy is kept in `D:/FES-target/opt-research/logs/scripts` with the measurement scripts. Codex's uncommitted Plan 3 changes in `plan3-impl` were not part of the measurement. Build output went only to `D:/FES-target/opt-research`. Logs and `cargo --timings` reports are in `D:/FES-target/opt-research/logs`.

## 1. Summary

- **The full test run is slow because of a few long tests run one after another, not because of the number of tests.** In the latest full run on 2026-12-14 (test profile at optimization level 2), 108 test programs took 2,118 s in sum. Seven programs took 90% of it (measured). One test, `living_start_free_mode`, takes 715 s by itself and is the floor for any parallel scheme until it is split (measured).
- **The cheapest large win is running tests in parallel with cargo-nextest, with a cap on the full-scale tests.** Estimated wall time is 11 to 17 minutes instead of 35 to 45, and about 9 minutes after the two test changes below (estimate). The cap is needed. One scenario program holding six full-scale worlds peaked at 2.68 GB (measured), and this PC has 3 to 4 GB free.
- **Two test changes remove most of the remaining time.**
  - Split `living_start_free_mode` into one test per seed.
  - Build the full-scale start world once and load it from a save instead of rebuilding it in every scenario test. Building takes 42 s. Saving takes 0.37 s and loading 0.96 s, with the same world hash (measured).
- **The 13.5-minute `fes-sim` compile from step 9 did not reproduce.** In this research the library compiled in 174 s without features and 215 s with all features, with the same profile and two jobs (measured). The step 9 figure most likely came from the machine state at the time, such as memory pressure or other agents' builds. This cause is not verified. Warm rebuilds are dominated by the 86 integration test programs. Merging them into one program is the main build-time change (estimate in section 3).
- **On the simulation side, three systems take three quarters of a full-scale turn, and build settings barely help.** At test settings a full-scale turn averages 4.2 s. `agents.merchants` takes 39%, `agents.banks` 25% and `economy.pricing` 12% (measured).
  - With the release profile the average is still 3.4 s and the slowest turn 9.0 s, natively (measured). That is only 18% faster than test settings.
  - `agents.banks` gained almost nothing: 108 s to 102 s over 104 turns. Its share grows from 3% of a free-mode turn to 29% of a full-scale turn. This points to an algorithm that grows faster than the world, not to compiler settings. The cause is inferred, not verified.
  - The web build runs the same code as single-thread wasm, which is not faster than native. Full-scale turn time is therefore a player-facing problem as well as a test-time problem.
  - A sampling profiler is needed before choosing code changes inside these systems, and none is installed (see section 5).
- **Determinism.** None of the build or test changes alter simulation code. The engine is integer-only: three `fes-sim` source files use `f32`/`f64`, all for timing or tests, and `fes-core` and `fes-data` use none (measured by search). PGO and most code changes are therefore expected to keep results identical. This expectation must be proven by the seven `fes-golden` checks and by turning the golden hash comparison back on before any code optimization.

## 2. Measurements

"Measured" means taken from a log or a run listed here. "Estimate" means calculated from measured numbers with stated assumptions. All runs used the step 9 test settings unless noted: `CARGO_BUILD_JOBS=2`, test profile at optimization level 2, debug info 0, debug assertions and overflow checks on.

### 2.1 Where full-suite time goes (measured, from existing logs)

| Run | Test programs | Tests | Sum of program times |
| --- | ---: | ---: | ---: |
| Step 5 (`plan3-impl-step5-logs/test-nofail.txt`) | 108 | 1,106 | 2,711 s (45.2 min) |
| Step 9 final tree, 2026-12-14 02:34 (`plan3-impl-step9-logs/test-final-tree.txt`) | 108 | 1,126 | 2,118 s (35.3 min) |

Slowest programs in the step 9 final run: `living_start` 654.6 s, `scenario_s3` 322.4 s, `scenario_s1` 278.4 s, `js_safe_integers` 211.5 s, `preview_fullscale` 188.0 s, `scenario_s2` 140.3 s and `input_grades` 112.5 s. Together that is 1,907.7 s, or 90.0% of the sum. 93 of the 108 programs finish in under 10 s each. `cargo test` runs the programs one at a time, so the sum is the wall time of the test phase.

The step 5 and step 9 trees differ, and so do machine loads. The 2,711 s to 2,118 s change cannot be credited to the optimization level alone.

### 2.2 Build times (measured, this research)

Cold builds into empty folders under `D:/FES-target/opt-research`. Each built the `fes-sim` library plus eight test programs: the seven heavy ones and the probe.

| Build | Wall time | `fes-sim` library unit | One test program (compile + link) |
| --- | ---: | ---: | ---: |
| No features (`o2`) | 261.7 s | 174.3 s | 10 to 15 s |
| `--all-features` (`o2f`) | 316.4 s | 215.2 s | 9.6 to 19.1 s |
| `--all-features`, linker `rust-lld` (`lld`) | not measured | not measured | not measured |
| `--all-features`, optimization level 1 (`o1`) | not measured | not measured | not measured |

The `lld` and `o1` builds were not run. From 03:34 Codex ran `fes-golden record` and from 03:59 a full `cargo test --all-features`, so no window opened where a measurement build could run alone. The scripts to run them later are in `D:/FES-target/opt-research/logs/scripts`: `measure-build.ps1 -Tag lld -Opt 2 -AllFeatures -Rustflags '-C linker=rust-lld'` and `measure-build.ps1 -Tag o1 -Opt 1 -AllFeatures`, then `measure-rest.ps1` for the 20-turn probes. They need the throwaway worktree again, with `opt_probe.rs` copied into `fes-sim/tests/`.
| Release profile (`lto = true`, `codegen-units = 1`), probe only (`rel`) | 311 s, with two other agents' builds running beside it | 163.2 s | 119.8 s (probe, with LTO) |

For comparison, step 9 recorded 13 min 31 s for the same library unit, inside a full `cargo test --all-features` build of the whole workspace. Its 86 integration programs had a median of 13.6 s each (`build-time-9.md`). The library figure here is 3.8 to 4.7 times smaller. The source differs only by the later step 9 edits. The likely cause is the machine state during step 9: at the time of this research only 2.2 to 3.2 GB of RAM was free, and other agents ran builds. This is not verified.

### 2.3 Heavy tests one by one (measured)

`living_start`, its five tests started at the same time, each in its own process:

| Test | Wall time | Peak memory |
| --- | ---: | ---: |
| `living_start_free_mode` (seeds 1 to 3, 30 years each, in one test) | 715.7 s | 121 MB |
| `every_random_start_has_saleable_stock` (40 free-mode starts) | 73.9 s | 28 MB |
| `vehicle_makers_are_placed` | 66.6 s | 348 MB |
| `living_start_full_scale` | 62.4 s | 346 MB |
| `living_start_is_deterministic_and_saves` | 8.8 s | 44 MB |

`living_start_free_mode` failed at `living_start.rs:224`, as it does in Codex's runs. The failure is part of the Plan 3 work in progress, and it does not affect the timing.

Scenario programs, run two at a time, each with its normal in-process test threads:

| Program | Tests | Wall time | Peak memory |
| --- | ---: | ---: | ---: |
| `scenario_s3` | 4 | 335.7 s | 1,850 MB |
| `scenario_s1` | 6 | 289.5 s | 2,682 MB |
| `js_safe_integers` | 1 | 278.2 s (211.5 s alone in the suite) | 125 MB |
| `input_grades` | 17 | 181.7 s | 353 MB |
| `preview_fullscale` | 1 | 168.6 s | 575 MB |
| `scenario_s2` | 5 | 133.8 s | 1,423 MB |

Peak memory is sampled once a second from the process working set, so short peaks can be missed. A full-scale world costs about 350 to 450 MB per test. For example, `scenario_s1` peaked at 2,682 MB with six tests.

### 2.4 Simulation profile (measured)

The probe built a world, saved and reloaded it, and stepped it with `Simulation::step_timed`. That function reports the time of each system, so this is a per-system profile, not a per-function one.

Test settings (optimization level 2 with debug assertions and overflow checks):

| World | Build | Save / load | Turns | Average turn | Slowest turn |
| --- | ---: | --- | ---: | ---: | ---: |
| Full scale, seed 1 | 42.1 s | 371 ms (104 MB) / 957 ms, same hash | 104 | 4,204 ms | 10,784 ms |
| Free mode, seed 1 | 1.18 s | 7.8 ms (2.2 MB) / 11.4 ms, same hash | 260 | 65.7 ms | 341 ms |

Share of turn time per system:

| System | Full scale | Free mode |
| --- | ---: | ---: |
| `agents.merchants` | 39.1% | 40.4% |
| `agents.banks` | 24.8% | 2.9% |
| `economy.pricing` | 12.3% | 13.2% |
| `agents.production` | 6.9% | 11.9% |
| `agents.requests` | 2.8% | 2.8% |
| `agents.credit` | 1.9% | 4.1% |
| `agents.defense` | 1.0% | 1.9% |
| All other systems | under 0.2% each | under 0.2% each |
| Not inside any system (turn overhead) | about 10% | about 22% |

The banking share grows from 3% to 25% with world size, so the bank system likely scales worse than linearly with the number of nodes or loans. This is an inference, not verified.

Release settings (`cargo test --release`: optimization level 3, `lto = true`, `codegen-units = 1`, no debug assertions). The run overlapped Codex's `fes-golden record` run, which used other cores. The probe itself is single-thread.

| World | Build | Save / load | Turns | Average turn | Slowest turn |
| --- | ---: | --- | ---: | ---: | ---: |
| Full scale, seed 1 | 35.3 s | 217 ms / 463 ms, same hash | 104 | 3,432 ms | 9,046 ms |
| Free mode, seed 1 | 1.00 s | 4.6 ms / 10.8 ms, same hash | 260 | 52.0 ms | 305 ms |

Release compared with test settings, as total time over the same turns:

| | Test settings | Release | Change |
| --- | ---: | ---: | ---: |
| Full scale, all systems | 437.2 s | 357.0 s | -18% |
| `agents.merchants` | 171.1 s | 129.5 s | -24% |
| `agents.banks` | 108.3 s | 102.2 s | -6% |
| `economy.pricing` | 53.7 s | 38.0 s | -29% |
| `agents.production` | 30.3 s | 22.9 s | -24% |
| Free mode, all systems | 17.1 s | 13.5 s | -21% |

In release, full-scale shares are `agents.merchants` 36.3%, `agents.banks` 28.6%, `economy.pricing` 10.6% and `agents.production` 6.4%. Free-mode shares are `agents.merchants` 39.7%, `economy.pricing` 12.3%, `agents.production` 10.4%, `agents.credit` 4.4% and `agents.banks` 3.2%.

`agents.banks` runs, in order: minted coin distribution, international balancing, deposit interest per nation, player loan servicing, a margin check, NPC loan servicing (one call per NPC loan), NPC lending and auction closing (`bank_system.rs:156`). Which of these grows with the full-scale world is not measured. The per-loan loops are the first place to profile.

Optimization level 1 was not measured (section 2.2).

### 2.5 Code facts (measured by search of `dddc48f`)

- `fes-sim` has 86 integration test files under `tests/`, and each becomes its own program. It also has one `[[test]]` target from `benches/build.rs`.
- Scenario tests call `scenario_play::start`, which builds the full-scale world from data, seed 1, in every test. Living-start tests build their worlds the same way.
- `Simulation` has `save()` and `Simulation::load(db, map, bytes)`. A scenario attached with `SimulationBuilder::scenario` lives in a separate field. Whether it survives a save and load is not verified, so a shared start world for scenario tests needs a small builder change or a check.
- `rust-lld.exe` ships in the pinned toolchain at `~/.rustup/toolchains/1.99.1-x86_64-pc-windows-msvc/lib/rustlib/x86_64-pc-windows-msvc/bin/`.
- Not installed on this PC: cargo-nextest, samply, cargo-flamegraph, sccache, hyperfine, cargo-llvm-lines.

## 3. Methods

Effects marked "estimate" are calculations from section 2. Effects from outside sources cite them. "Unverified" means no source or measurement confirmed it.

### 3.1 Test running

**A. cargo-nextest with a full-scale test group.**
- Effect: estimated 11 to 17 min wall time for the full run instead of 35 to 45 min. Assumptions: about 3,900 s of single-thread test work in the heavy programs, 4 to 6 slots for heavy tests, and every other test fitting in the gaps. The floor is 715 s while `living_start_free_mode` stays whole. Nextest runs each test in its own process and in parallel, while `cargo test` runs programs one at a time ([nextest: how it works](https://nexte.st/docs/design/how-it-works/)).
- Cost: install the tool (a download needs your permission) and add a `.config/nextest.toml` with a `[test-groups]` entry such as `fullscale = { max-threads = 4 }` and an override that matches the heavy tests ([test groups](https://nexte.st/docs/configuration/test-groups/)). `threads-required` can mark a test as heavier ([threads-required](https://nexte.st/docs/configuration/threads-required/)).
- Risk: memory. Each full-scale test needs 350 to 450 MB, so 4 slots need about 1.8 GB on top of everything else. Starting a process is slow on Windows ([why process per test](https://nexte.st/docs/design/why-process-per-test/)), but 1,126 tests at a few tens of milliseconds each is small next to the long tests. Timeouts on Windows kill a test immediately ([slow tests](https://nexte.st/docs/features/slow-tests/)).
- Determinism: none. Each test still runs alone in its process. Tests that share files on disk would need a check.

**B. Split `living_start_free_mode` into three tests, one per seed.**
- Effect: estimated floor drops from 715 s to about 240 s, if the three seeds cost about the same. That is not verified, since the seeds have different worlds. Under plain `cargo test` the three tests also run in parallel threads, so the program drops to roughly the slowest seed even without nextest (estimate).
- Cost: small test change. Peak memory rises from 121 MB to about 360 MB.
- Risk: low. Determinism: none.

**C. Build the full-scale start world once and share it.**
- Effect: about 42 s of CPU per full-scale test at test settings. There are about 20 such tests: `scenario_s1` 6, `scenario_s2` 5, `scenario_s3` 4, `preview_fullscale` 1, `scenario_contract_text` 2 and two `living_start` tests. Up to about 14 CPU-minutes are saved per full run (estimate).
- Two ways:
  - Under `cargo test`, a `std::sync::OnceLock` holding the save bytes, shared by the tests in one program ([OnceLock](https://doc.rust-lang.org/std/sync/struct.OnceLock.html)). Each test then loads in under 1 s.
  - Under nextest, every test is a new process, so an in-memory cache does not carry over ([why process per test](https://nexte.st/docs/design/why-process-per-test/)). The cache must be a save file on disk, keyed by the data and code version, written once per run.
- Risk: a stale cache file would test an old world. Key it by the data hash and the build. The scenario field must be re-attached after loading (section 2.5).
- Determinism: loading reproduced the same world hash in both worlds measured. The golden check that a loaded save continues identically already exists and covers this.

**D. Quick and full test tiers.**
- Effect: an edit-and-test loop that skips the heavy programs runs the remaining about 210 s of tests, plus their build. The full tier stays the gate before a push.
- How: `#[ignore]` on heavy tests with `--run-ignored all` in the full tier, or nextest profiles with `default-filter` ([running](https://nexte.st/docs/running/), [filtersets](https://nexte.st/docs/filtersets/)).
- Risk: regressions found later. Keep the full tier mandatory before pushes and Copilot checks. Determinism: none.

### 3.2 Build

**E. Merge the 86 integration test files into one test program.**
- Effect: warm rebuilds after a library change currently spend most of their 5 min 44 s compiling and linking 86 programs at 10 to 19 s each, with two jobs. One program would compile the same test code once and link once. Estimate: 3 to 4 min saved per warm rebuild, and much less disk. Matklad reports about 3 times faster test compilation and 5 times less disk for Cargo's own suite ([Delete Cargo Integration Tests](https://matklad.github.io/2021/02/27/delete-cargo-integration-tests.html), 2021).
- How: `tests/it/main.rs` declares each old file as a module, with `autotests = false` and one `[[test]]` entry ([Cargo targets](https://doc.rust-lang.org/cargo/reference/cargo-targets.html)).
- Risks:
  - Under plain `cargo test` all heavy tests then run as threads of one process at the same time, which can exhaust memory. Pair this with A, or cap `--test-threads`.
  - Each file now includes `mod common;` and `mod scenario_play;`, which must be shared once.
  - The 1,000-line limit and the deny lints apply to the new `main.rs` too. It is only module declarations, so this should be fine.
  - Edits to any one test file recompile the whole test program. That costs more than today's single small program.
- Determinism: none.

**F. Optimization level of the test profile.**
- Facts: the test profile inherits `dev`. The defaults are optimization level 0, incremental on and 256 code units ([profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)). Release builds are often 10 to 100 times faster at run time ([perf book: build configuration](https://nnethercote.github.io/perf-book/build-configuration.html)).
- Measured here: level 2 versus release only (section 2.4). Release, which adds level 3, LTO and no debug assertions, made full-scale turns 18% faster. Level 1 was not measured.
- Option: per-package overrides can keep the simulation crate optimized while light crates and test programs stay at a lower level, for example `[profile.test.package.fes-sim] opt-level = 2` ([profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)). The effect on this workspace is unverified.
- Risk: lower levels make the long tests slower. Determinism: none for integer code. Overflow checks stay on in tests either way.

**G. Build jobs and memory.**
- Facts: `build.jobs` limits compiler processes. Cargo has no setting that limits linker processes on their own ([Cargo config](https://doc.rust-lang.org/cargo/reference/config.html); [cargo#12912](https://github.com/rust-lang/cargo/issues/12912)).
- Measured here: two jobs never hit a memory problem. Not measured: three or four jobs.
- Recommendation: after E there are far fewer link steps, and with them less risk of the 15-linker pile-up from step 9. Re-measure 3 and 4 jobs then. Keep two until measured.

**H. rust-lld on Windows.**
- Facts: lld is the default linker only on `x86_64-unknown-linux-gnu`, since 1.90 ([Rust blog](https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable/)). For Windows MSVC it is opt-in with `linker = "rust-lld"` for the target. The tracking issue is still open ([rust#71520](https://github.com/rust-lang/rust/issues/71520)). One data point there shows a small gain on Windows (1,714 ms to 1,503 ms incremental link).
- Measured here: not run (section 2.2). Each test program took 10 to 19 s to compile and link with `link.exe`, and the link part alone was not separated.
- Risk: a different linker for native builds only. Wasm builds already use `rust-lld`. Determinism: none.

**I. Nightly-only compiler options (`-Zshare-generics`, parallel front end, Cranelift).**
- All three need nightly ([perf book](https://nnethercote.github.io/perf-book/build-configuration.html); [parallel front end goal](https://goals.rust-lang.org/2026/parallel-front-end.html); [Cranelift readme](https://rust.googlesource.com/rust/+show/HEAD/compiler/rustc_codegen_cranelift/Readme.md)).
- The toolchain is pinned to stable 1.99.1, so these are out of scope unless the pin changes.
- Cranelift makes slower code, which is wrong for long simulation tests. Its Windows unwinding is not supported, which can break panic-based tests.
- Whether stable rustc shares generics by default at optimization level 2 is unverified.

**J. Reusing build output (sccache).**
- sccache cannot cache crates that run the linker, which includes every test program. It does not cache incremental builds by default, and it needs matching absolute paths unless `SCCACHE_BASEDIRS` is set ([sccache](https://github.com/mozilla/sccache)).
- Most of this workspace's build time is its own crates in changing worktrees, so the gain is small (estimate).
- Better: keep one warm target folder per worktree and avoid changing `RUSTFLAGS` or profile environment variables between runs, because a change rebuilds everything.
- `build.build-dir` can separate intermediate output from final output ([Cargo config](https://doc.rust-lang.org/cargo/reference/config.html)). Its stable status for 1.99 is unverified.

### 3.3 Simulation

**K. Profile first.**
- `step_timed` locates the systems (section 2.4), but not the functions inside `agents.merchants` (6,464 lines), `agents.banks` and `economy.pricing`.
- samply supports Windows and opens the Firefox Profiler ([samply](https://github.com/mstange/samply)). cargo-flamegraph uses blondie on Windows ([flamegraph](https://github.com/flamegraph-rs/flamegraph)). AMD uProf and VTune also work ([perf book: profiling](https://nnethercote.github.io/perf-book/profiling.html)).
- Use a profile that inherits release with `debug = "line-tables-only"` and frame pointers.
- Cost: install samply (needs your permission). Determinism: none.

**L. Dense arrays instead of `BTreeMap` for dense IDs.**
- `fes-sim/src` has 334 `BTreeMap` uses. The densest are `agents/intermediation/state.rs` (32), `stats/save.rs` (17) and `stats/aggregate.rs` (15). `agents/merchants` has 14.
- When keys are dense indices, a `Vec` indexed by ID keeps the same iteration order as a `BTreeMap` and avoids tree walks.
- Effect: unknown until K shows whether these maps are hot.
- Determinism: preserved only if iteration stays in ascending key order and absent keys behave the same. The golden checks must pass. Do not replace them with `HashMap`: iteration order would then depend on the hasher and insertion history. The Fx hasher is fast but does not fix the order ([perf book: hashing](https://nnethercote.github.io/perf-book/hashing.html)).

**M. Reuse allocations.**
- `fes-sim/src` has 640 `Vec::new`/`vec!` and 261 `.clone()` uses. Buffers rebuilt every turn can be kept and cleared ([perf book: heap allocations](https://nnethercote.github.io/perf-book/heap-allocations.html)). The engine already does this for previews (`preview_scratch`).
- Effect: unknown until K. Determinism: none if the buffer is cleared before use. Saved state must not include scratch buffers.

**N. Struct-of-arrays layout.**
- Several stores already use parallel arrays (`MarketStore` with `stock`, `market_cell_start` and `market_cell_count`).
- Further changes are worth it only where K shows cache misses on wide structs. Effect unverified. Determinism: none.

**O. PGO (profile-guided optimization) for the native build.**
- Typical gain is 10% or more ([perf book](https://nnethercote.github.io/perf-book/build-configuration.html)). The steps are `-Cprofile-generate`, a training run, `llvm-profdata merge` and `-Cprofile-use` ([rustc PGO](https://doc.rust-lang.org/rustc/profile-guided-optimization.html)). They need `llvm-tools-preview`.
- PGO for the web's wasm build is not documented, so this is for the native build only. That claim is unverified.
- Cost: an extra build and training run per release.
- Risk: a profile that does not match play can slow the binary ([cargo-pgo](https://github.com/Kobzol/cargo-pgo)).
- Determinism: integer code keeps its meaning. Confirm with golden checks.

**P. Parallel systems (native only).**
- The web build is single-thread wasm, and rayon cannot create threads there ([rayon#861](https://github.com/rayon-rs/rayon/issues/861)). Any parallel path would be native-only and would need a serial path for the web that gives identical results.
- Reductions must combine in a fixed order, because rayon's reduce order is not specified ([rayon docs](https://docs.rs/rayon/latest/rayon/iter/trait.ParallelIterator.html)).
- Effect: only native play and tests gain, so it is low priority for a web-first submission.

**Q. Allocator (mimalloc).** It can help allocation-heavy programs, with results that vary by platform ([perf book](https://nnethercote.github.io/perf-book/build-configuration.html); [mimalloc](https://github.com/microsoft/mimalloc)). It works natively. Its wasm support is unverified, and wasm uses dlmalloc by default ([dlmalloc-rs](https://github.com/alexcrichton/dlmalloc-rs)). Measure after M. Determinism: none.

## 4. Order

**Now (test and tool changes only; they do not touch simulation code and can run beside Plan 3 and 4):**

1. Install cargo-nextest and add a config with a full-scale test group of 4 (A). Needs your permission to download.
2. Split `living_start_free_mode` by seed (B).
3. Add the quick tier for edit loops (D). Keep the full tier before every push.
4. Install samply and record one full-scale profile in release settings (K). This is measurement only.

Changes to test files touch Codex's working area. Schedule them between Plan 3 steps, not during one.

**After Plan 3 and Plan 4 are built:**

5. Shared start world for scenario tests (C), once the scenario and save formats stop changing.
6. Merge the integration tests into one program (E). Then re-measure build jobs 3 and 4 (G) and, if section 2.2 shows a gain, `rust-lld` (H).
7. Turn the golden hash comparison back on and record new fixtures. Every following step must keep the hashes the same.
8. Code work guided by step 4's profile.
   - Start with `agents.banks` if the profile confirms that its cost grows faster than the world. It is the one large system that compiler settings did not help (section 2.4), and it likely holds the biggest single gain for full-scale play.
   - Then `agents.merchants` and `economy.pricing`.
   - Within each, look at the algorithm first, then dense maps (L) and allocations (M).
9. PGO for the native build (O), and the allocator (Q) only if allocation shows up in the profile.
10. Parallel systems (P): not before the Chroma Awards submission.

Submission timing: the Chroma Awards deadline is 2027-01-07 23:45 PT. Steps 1 to 4 save time during Plan 3 and 4 work. Steps 5 to 9 change code that the submission build depends on, so each needs the golden checks passing before the submission build.

## 5. Decisions for you

1. Install cargo-nextest and samply (downloads from crates.io or GitHub releases)?
2. Allow a test-only change now to split `living_start_free_mode` by seed, or wait until after Plan 3?
3. Size of the full-scale test group: 4 (safer, about 1.8 GB) or 6 (faster, about 2.7 GB, near the free memory)?
4. Is a quick tier without heavy tests acceptable for edit loops, with the full tier only before pushes?
5. Should code optimization (steps 8 and 9) happen before the Chroma submission at all, or only build and test speed?

### 5.1 Decided (2026-12-14)

- 1: yes. Installed from the official GitHub release zips into `~/.cargo/bin`, SHA-256 checked: cargo-nextest 0.9.152 and samply 0.13.1. No repository change.
- 3: group size 4 (the safer option), since no size was named.
- 4: yes. Edit loops run the quick tier; the full tier runs before every push.
- 2 and 5: still open.

## 6. Sources

Web pages consulted on 2026-12-14:

- https://matklad.github.io/2021/02/27/delete-cargo-integration-tests.html
- https://nnethercote.github.io/perf-book/build-configuration.html
- https://nnethercote.github.io/perf-book/compile-times.html
- https://nnethercote.github.io/perf-book/profiling.html
- https://nnethercote.github.io/perf-book/hashing.html
- https://nnethercote.github.io/perf-book/heap-allocations.html
- https://doc.rust-lang.org/cargo/reference/config.html
- https://doc.rust-lang.org/cargo/reference/profiles.html
- https://doc.rust-lang.org/cargo/reference/cargo-targets.html
- https://doc.rust-lang.org/rustc/codegen-options/index.html
- https://doc.rust-lang.org/rustc/profile-guided-optimization.html
- https://doc.rust-lang.org/std/sync/struct.OnceLock.html
- https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable/
- https://blog.rust-lang.org/2023/11/09/parallel-rustc/
- https://blog.rust-lang.org/2026/03/13/call-for-testing-build-dir-layout-v2
- https://goals.rust-lang.org/2026/parallel-front-end.html
- https://github.com/rust-lang/rust/issues/71520
- https://github.com/rust-lang/cargo/issues/12912
- https://rust.googlesource.com/rust/+show/HEAD/compiler/rustc_codegen_cranelift/Readme.md
- https://bevy.org/learn/quick-start/getting-started/setup/
- https://github.com/mozilla/sccache
- https://nexte.st/docs/design/how-it-works/
- https://nexte.st/docs/design/why-process-per-test/
- https://nexte.st/docs/running/
- https://nexte.st/docs/configuration/test-groups/
- https://nexte.st/docs/configuration/threads-required/
- https://nexte.st/docs/features/slow-tests/
- https://nexte.st/docs/filtersets/
- https://github.com/mstange/samply
- https://github.com/flamegraph-rs/flamegraph
- https://github.com/Kobzol/cargo-pgo
- https://github.com/microsoft/mimalloc
- https://github.com/alexcrichton/dlmalloc-rs
- https://github.com/rayon-rs/rayon/issues/861
- https://docs.rs/rayon/latest/rayon/iter/trait.ParallelIterator.html
- https://learn.microsoft.com/en-us/cpp/build/reference/debug-generate-debug-info

Local evidence:

- `plan3-impl/.superpowers/sdd/plan3/build-time-9.md`
- `D:/FES-target/plan3-impl-step5-logs/test-nofail.txt`
- `D:/FES-target/plan3-impl-step9-logs/test-final-tree.txt`
- `D:/FES-target/opt-research/logs/` (`summary.txt`, `build-*.txt`, `timing-*.html`, `run-*.txt`)
