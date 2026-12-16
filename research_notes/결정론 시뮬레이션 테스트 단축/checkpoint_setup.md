# Checkpoint / snapshot-fork test setup for slow deterministic simulations (Rust, cargo-nextest)

Research date: 2026-12-16. Versions checked: cargo-nextest 0.9.154 (2026-12-14), Rust stable std docs 1.100.1, libtest-mimic 0.8.2. Nextest facts come from the docs source on the `main` branch and the changelog, read in full text, unless marked "source code".

## 1. Which real systems fork many tests or experiments from one warmed-up checkpoint, and what do they save?

### Takeaway
The pattern is standard where warm-up dominates: computer architecture, fuzzing, database tests. Reported gains run from about 2x (AFL fork server) to about 250x (TurboSMARTS), and they depend almost entirely on how much of each run is warm-up. No source found reports a figure for a game or economic simulation forking tests from a saved world.

### Cited Findings

**Computer architecture**
- TurboSMARTS (SIGMETRICS 2005) is the closest analogue. Its predecessor spent more than 99% of execution time on warm-up that "repetitively generates the same state". Storing that state in reusable checkpoints cut mean time per benchmark from 7.0 hours to 91 seconds, about 250x, at the same measured error (0.6% mean, 1.6% max). Full detailed simulation took 5.5 days. — [TurboSMARTS paper](https://www.eecg.utoronto.ca/~moshovos/ACA05/read/turbosmarts.pdf)
- TurboSMARTS storage: the full warmed state would be 36 TB; storing only the state each window touches gives a 12 GB compressed library. Mean checkpoint load is 10 ms. — [TurboSMARTS paper](https://www.eecg.utoronto.ca/~moshovos/ACA05/read/turbosmarts.pdf)
- TurboSMARTS limit: the checkpoints fix some parameters (maximum cache and branch predictor size) for every later experiment; other parameters may vary. — [TurboSMARTS paper](https://www.eecg.utoronto.ca/~moshovos/ACA05/read/turbosmarts.pdf)
- gem5 documents checkpoints as simulation snapshots for runs that take "an extremely long time", taken for example after the OS boots or at the start of the region of interest, then restored with the detailed CPU model. The page gives no speedup number. — [gem5 checkpoints doc source](https://raw.githubusercontent.com/gem5/website/stable/_pages/documentation/general_docs/checkpoints.md)
- A third-party gem5 guide argues that restoring a checkpoint beats fast-forwarding from the start, because one checkpoint can be restored many times (seen as a search excerpt). — [gem5 fast forward notes](https://cirosantilli.com/linux-kernel-module-cheat/gem5-fast-forward.html)
- SimPoint (ASPLOS 2002) is a different lever: simulate only representative intervals. Average IPC error was 3% with multiple simulation points, against 80% for blind fast-forwarding and 210% for simulating from program start. It trades accuracy for time, which checkpointing does not. — [SimPoint paper](https://sites.cs.ucsb.edu/~sherwood/pubs/LSBP-sherwood.pdf)

**Fuzzing**
- The AFL fork server (2014) stops the target at `main()` and forks a child per input. Reported gain: a factor of two or more on common image libraries. — [lcamtuf blog](https://lcamtuf.blogspot.com/2014/10/fuzzing-binaries-without-execve.html)
- AFL++ deferred initialisation moves the fork point past expensive set-up, such as parsing a large config file; gain "10x+" in some cases. Persistent mode (many inputs in one process) is "usually x10 to x20". — [AFL++ persistent mode doc](https://raw.githubusercontent.com/AFLplusplus/AFLplusplus/stable/instrumentation/README.persistent_mode.md)
- Nyx (USENIX Security 2021) restores a whole VM thousands of times per second, with performance comparable to AFL's fork server. Restore cost rises with the number of dirty pages and, for large resets, approaches memory throughput. — [Nyx paper](https://usenix.org/system/files/sec21-schumilo.pdf)
- Nyx-Net adds a second snapshot level, so tests skip a shared message prefix. The paper reports up to 300x test throughput against state-of-the-art network fuzzers, and 10-30x against AFL + Ijon on Super Mario. It puts the root-snapshot reset rate at about 12,000 per second on small targets. — [Nyx-Net paper](https://arxiv.org/pdf/2111.03013)
- In the Nyx-Net paper, creating the root snapshot is expensive (it copies all physical memory) while resetting to it is cheap. — [Nyx-Net paper](https://arxiv.org/pdf/2111.03013)

**Database template cloning**
- pgtestdb (Go) migrates one PostgreSQL template database, then clones it per test. The README says each test waits about 20 ms. Its worked estimate for about 1,000 migrations on a RAM-backed server is roughly 500 ms to build the template once and about 10 ms per clone. — [pgtestdb README](https://github.com/peterldowns/pgtestdb)
- IntegreSQL keeps a pool of clones ready in the background. In its 280-test benchmark, switching to a fresh database averaged 26 ms, while creating a clone in the background averaged 423 ms. — [IntegreSQL README](https://github.com/allaboutapps/integresql)
- One blog author claims up to 95% less integration-test time with template databases; anecdotal, seen only as a search excerpt. — [Medium post](https://medium.com/@mmacovv/how-i-reduced-integration-test-execution-times-by-95-using-a-secret-postgresql-gem-ebfaaeb96ed3)

**Deterministic hypervisor**
- Antithesis describes a test run as a tree of branching timelines from a fully deterministic environment, numbering tens or hundreds of thousands. — [Antithesis docs](https://antithesis.com/docs/introduction/how_antithesis_works.md)
- Antithesis says that on rare or interesting behaviour it copies the system state and explores many futures from there (seen as a search excerpt). No speedup number found. — [Antithesis GitHub profile](https://github.com/antithesishq)

**Games**
- Factorio integration tests do the opposite of the proposed setup: each test creates a small map, places a few objects, runs updates and checks conditions (2014 post). — [Friday Facts 60](https://factorio.com/blog/post/fff-60)
- Factorio uses save/load as a correctness check, not as a speed-up. "Heavy mode" saves and reloads every tick and compares a CRC before and after. The whole suite in heavy mode took 400 to 600 seconds on 10- to 18-core desktop CPUs (2019). — [Friday Facts 315](https://factorio.com/blog/post/fff-315)
- In the same Factorio tests, faster RAM cut a 12-core Ryzen's suite time from about 600 to 450 seconds. — [Friday Facts 315](https://factorio.com/blog/post/fff-315)

### Inferences
- Platform: techniques that need Linux are the AFL fork server and any `fork()` copy-on-write trick (Windows has no equivalent in std), plus Nyx and Nyx-Net (modified KVM). File-based save and load, as in gem5, TurboSMARTS and the PostgreSQL templates, works on Windows.
- Rough bound from the figures in the brief, if the 194 to 1,000 s is warm-up only: 15 builds cost 2,910 to 15,000 CPU-seconds, and 3 builds cost 582 to 3,000. The saving is therefore about 2,300 to 12,000 of 30,235 CPU-seconds (8% to 40%). At a perfect 6-way spread that is about 6 to 33 minutes of the 93. The true figure needs the per-world build times and the number of tests per world.
- If the 194 to 1,000 s includes the 20 to 30 weeks of play, the saving is much smaller. Post-checkpoint play of 20 to 30 weeks is comparable to the warm-up of 24 to 56 weeks, so it becomes the next bottleneck. Checkpointing cannot give a TurboSMARTS-like ratio here.
- Loading a save costs about a second against minutes of warm-up, so load cost is negligible. Load time was not given in the brief, only save time.
- Factorio's small-map approach suggests a second question per test: does it need the large world at all?

### Gaps
- No primary source with numbers for a game studio or agent-based simulation that forks tests from a saved world.
- gem5's own documentation gives no speedup figure for checkpoints.
- The exact baseline behind Nyx-Net's "up to 300x" was not traced to a table row.

## 2. What failure modes are documented for checkpoint-based testing, and what mitigations are recommended?

### Takeaway
Four failures are well documented: state missing from the snapshot, snapshots outliving the code that made them, shared fixtures coupling tests, and hidden order dependence. The strongest mitigation for a deterministic engine is Factorio's: prove that save, load and continue gives the same state hash as an uninterrupted run.

### Cited Findings

**State missing from, or wrongly carried in, the snapshot**
- Factorio requires that saving, exiting and loading changes no observable behaviour, and uses that property to test that save/load is implemented correctly. The developer calls it simple to state and quite complex in practice. — [Friday Facts 270](https://factorio.com/blog/post/fff-270)
- Factorio's wiki says heavy mode typically catches variables that are not persisted and wrong data changes during load. The state dump leaves out a mod's global table, so the check itself has blind spots. — [Factorio wiki, Desynchronization](https://wiki.factorio.com/Desynchronization)
- gem5: with the Ruby memory model, a correct checkpoint needs caches flushed to memory first, which only one protocol (MOESI hammer) supports. Restoring with a different CPU type than the one recorded may not work by default. — [gem5 checkpoints doc source](https://raw.githubusercontent.com/gem5/website/stable/_pages/documentation/general_docs/checkpoints.md)
- AFL++ warns against placing the fork point after threads, timers, temporary files, sockets or offset-sensitive file descriptors exist. In persistent mode, state that is not fully reset gives false positives or wasted CPU. — [AFL++ persistent mode doc](https://raw.githubusercontent.com/AFLplusplus/AFLplusplus/stable/instrumentation/README.persistent_mode.md)
- Nyx found that a small subset of emulated devices cannot be reset and had to identify them by hand. — [Nyx paper](https://usenix.org/system/files/sec21-schumilo.pdf)
- Firecracker documents the clone problem: every VM from one snapshot resumes from the same saved state, so user-space random pools can repeat across clones. — [Firecracker, entropy for clones](https://raw.githubusercontent.com/firecracker-microvm/firecracker/main/docs/snapshotting/random-for-clones.md)

**Stale checkpoints after code changes**
- gem5 ships a checkpoint upgrader because checkpointed state changes as features are added or bugs fixed; it records version tags in each checkpoint and runs missing upgrade steps. It calls manual fixing time-consuming and error-prone. — [gem5 cpt_upgrader.py](https://raw.githubusercontent.com/gem5/gem5/stable/util/cpt_upgrader.py)
- Firecracker stores a magic id, a format version and an optional CRC64 in each snapshot, and checks format compatibility on load. Its encoding allows no backward-compatible changes, so almost any state change bumps the major version. — [Firecracker snapshot versioning](https://raw.githubusercontent.com/firecracker-microvm/firecracker/main/docs/snapshotting/versioning.md)

**Shared-fixture coupling**
- Meszaros (PLoP 2004, the basis of xUnit Test Patterns) says reusing a fixture is the common reaction to slow tests and is "fraught with perils". Named risks: Interacting Tests, Unrepeatable Tests, Fragile Fixture (one fixture serving many tests becomes complicated and hard to modify) and Mystery Guest (the reader cannot see the set-up). — [Meszaros, PLoP 2004](https://www.hillside.net/plop/2004/papers/gmeszaros0/PLoP2004_gmeszaros0_0.pdf)
- The same paper says a Prebuilt Fixture is particularly likely to cause Unrepeatable Tests. Its mitigations: use a shared fixture only when a fresh one per test is unaffordable, keep shared parts immutable, and use finder methods to fetch the relevant parts. — [Meszaros, PLoP 2004](https://www.hillside.net/plop/2004/papers/gmeszaros0/PLoP2004_gmeszaros0_0.pdf)

**Hidden order dependence**
- iDFlakies (ICST 2019): of 422 flaky tests in Maven Java projects, 50.5% were order-dependent. — [iDFlakies abstract](https://par.nsf.gov/biblio/10101224)
- Python study (22,352 projects, 876,186 test cases): order dependence caused 59% of 7,571 flaky tests; test infrastructure caused another 28%. — [Gruber et al., arXiv 2101.09077](https://arxiv.org/abs/2101.09077)
- Nextest warns against using priorities plus serial groups to make one test depend on another, because a user may run only a subset; it points to setup scripts for pre-seeding data. — [nextest test priorities](https://nexte.st/docs/configuration/test-priorities/)

### Inferences
- A checkpoint each test loads into its own process memory behaves like a database template clone, not a mutable shared fixture. Interacting Tests and order dependence are avoided as long as the file is read-only and never rewritten. Fragile Fixture and Mystery Guest remain: changing a world affects all its tests at once.
- Correlated risk: today 15 independent builds exercise the build path. With checkpoints, one load bug can fail, or hide a failure in, many tests together.
- Suggested guards, by analogy with Factorio, gem5 and Firecracker:
  1. Round-trip test per world: run N weeks, save, load, run k more; compare the state hash with an uninterrupted N+k run. This is the direct proof that nothing is missing from the save. It costs one full build, which the setup step performs anyway.
  2. Hash before and after load: store the world's state hash in the checkpoint header and check it on load.
  3. Keep at least one scenario test building from scratch, possibly only in a nightly profile.
  4. Keep the world recipe in one named function (seed, data set, weeks, set-up actions) so each test states which world it uses.
- Likely places for missing state in a simulation engine: random generator position, lazily built caches and indexes, hash-map iteration order, thread-pool or scratch buffers, and values kept in statics. This list is engineering judgement, not from a source.

### Gaps
- No published study measures how often checkpoint-based test suites suffer stale or incomplete snapshots; the evidence is tool documentation and practitioner posts.
- The xunitpatterns.com "Shared Fixture" page refused connections; the author's 2004 paper was used instead.

## 3. What does cargo-nextest offer today?

### Takeaway
Setup scripts are the documented fit: they run once per run, before any test, and pass a path to matching tests through `$NEXTEST_ENV`. They are still experimental, three years after release, and run one after another. Test groups, `threads-required`, priorities, partitioning and archives are documented without an experimental marker.

### Cited Findings

**Setup scripts**
- Status: "Experimental: This feature is not yet stable". Added in 0.9.59 (2023-09-27), with the current `[scripts.setup]` syntax since 0.9.98 (2025-06-06). Enable with `experimental = ["setup-scripts"]` in `.config/nextest.toml`. — [setup scripts doc](https://nexte.st/docs/configuration/setup-scripts/), [changelog](https://nexte.st/changelog/)
- The tracking issue is still open. Open items include archive/reuse support for Cargo binaries, the `KEY=value` format, a syntax for running Cargo binaries, and a priority system. In December 2024 the maintainer said there is no teardown script support. — [issue 978](https://github.com/nextest-rs/nextest/issues/978)
- Definition is in two parts: the script, then a per-profile rule with a `filter` and/or `platform`. — [setup scripts doc](https://nexte.st/docs/configuration/setup-scripts/)
- Environment variables: the script appends `KEY=value` lines to the file named by `$NEXTEST_ENV`; only tests matching that script's rule see them. Keys starting with `NEXTEST` are reserved; since 0.9.129 a script that writes one is reported as failed. — [setup scripts doc](https://nexte.st/docs/configuration/setup-scripts/), [changelog](https://nexte.st/changelog/)
- A script runs only if at least one rule matches. Scripts run "serially, in the order they are defined". A non-zero exit ends the whole run. — [setup scripts doc](https://nexte.st/docs/configuration/setup-scripts/)
- Filtering and partitioning: the docs do not say how setup scripts interact with `--partition`. Source code on `main` evaluates rules only against tests that passed all filters, and a test outside the current partition is marked as a mismatch. So a script is skipped when none of its tests are selected, and each shard that has a matching test runs it again. — [source code: scripts/imp.rs](https://github.com/nextest-rs/nextest/blob/main/nextest-runner/src/config/scripts/imp.rs), [source code: test_list.rs](https://github.com/nextest-rs/nextest/blob/main/nextest-runner/src/list/test_list.rs)
- Timeouts: scripts are not marked slow or killed by default. `slow-timeout` can do so, and a script that times out always fails the run (clarified in 0.9.148, 2026-10-07). — [setup scripts doc](https://nexte.st/docs/configuration/setup-scripts/), [changelog](https://nexte.st/changelog/)
- Other options: `capture-stdout`, `capture-stderr` (default false), `relative-to` = `"none"`, `"target"` or `"workspace-root"` (the last since 0.9.99), and a per-command `env` map (0.9.131, 2026-03-18). The working directory is always the workspace root. — [setup scripts doc](https://nexte.st/docs/configuration/setup-scripts/)
- Scripts see `NEXTEST_RUN_ID` (a UUID per run, the same one tests see), `NEXTEST_TEST_THREADS` and `NEXTEST_WORKSPACE_ROOT` (last two since 0.9.130, 2026-03-09). — [environment variables doc](https://nexte.st/docs/configuration/env-vars/)
- Upgrade note: before 0.9.145 (2026-09-16), scripts defined in an intermediate profile of an inheritance chain were silently skipped. — [changelog](https://nexte.st/changelog/)

Configuration sketch (assembled from the documented syntax; not run):

```toml
experimental = ["setup-scripts"]

[scripts.setup.build-worlds]
command = ["cargo", "run", "--release", "-p", "world-builder"]
slow-timeout = { period = "300s", terminate-after = 6 }
capture-stderr = true

[[profile.default.scripts]]
filter = 'test(/^scenarios::/)'
setup = 'build-worlds'
```

**Wrapper scripts**
- Experimental, added in 0.9.98; enable with `experimental = ["wrapper-scripts"]`. The wrapper receives the test binary and its arguments, per test process, through `run-wrapper` and/or `list-wrapper`. Only the first matching wrapper applies. The docs warn it can make tests "silently stop working if used incorrectly". — [wrapper scripts doc](https://nexte.st/docs/configuration/wrapper-scripts/)

**Test groups, threads-required, priorities**
- Test groups (0.9.48) are named semaphores: `[test-groups] name = { max-threads = N }` plus a per-test override. The docs state in-process mutexes do not work across nextest tests. — [test groups doc](https://nexte.st/docs/configuration/test-groups/)
- `threads-required` (0.9.42) makes one test count as several slots, or `"num-cpus"` / `"num-test-threads"`. Memory-heavy tests are a listed use case; the docs warn it often makes runs slower overall. — [threads-required doc](https://nexte.st/docs/configuration/threads-required/)
- 0.9.151 (2026-11-02) fixed a scheduling fault: with both features in use, a test waiting for its group could be delayed although enough threads were free. — [changelog](https://nexte.st/changelog/)
- Priorities (0.9.91): integer from -100 to 100, higher runs first. The docs suggest starting very slow tests early so they do not hold up the end of the run. — [test priorities doc](https://nexte.st/docs/configuration/test-priorities/)

**Archives and partitioning**
- `cargo nextest archive` packs test binaries and metadata into a `.tar.zst`. `archive.include` (0.9.70) adds extra files, but only paths under the target directory. Project source is not included. — [archiving doc](https://nexte.st/docs/ci-features/archiving/)
- Partitioning offers `slice:m/n` (0.9.127, 2026-02-13, round-robin) and `hash:m/n` (a test never changes bucket); `count:` is deprecated. — [partitioning doc](https://nexte.st/docs/ci-features/partitioning/)

**Process model**
- Nextest commits to process-per-test as the permanent default. It names the cost directly: a cache primed on first access is harder to achieve, and in-memory state must be stored on disk. It also says process creation is quite slow on Windows. — [why process-per-test](https://nexte.st/docs/design/why-process-per-test/)

### Inferences
- Because scripts run serially and before every test, three separate scripts would add up their build times while all test slots sit idle. One script that builds the three worlds in parallel bounds the stall to the slowest world, possibly up to about 1,000 s, with at most 3 of 6 slots' worth of work in flight. This eats into the saving and argues for reusing checkpoints across runs or for option B in section 4.
- The `.sh` examples in the docs do not run directly on Windows. A compiled builder or `cargo run` avoids this.
- `cargo run` with a different profile or feature set from the test build triggers another compile. Match the profile.
- Plain `cargo test` and IDE runners do not run setup scripts. The loader should build the world itself when the variable is absent, or fail with a clear message.
- For RAM: after the change, 15 tests load roughly 200 MB each, so a test group or `threads-required` remains the way to cap concurrency if peak memory is set during play.

### Gaps
- No stabilisation date for setup or wrapper scripts; the maintainer's last statement seen is "hopefully soon" (June 2025).
- Whether `relative-to = "target"` adds `.exe` on Windows is not stated; needs a quick local test.
- No documented caching of setup script results between runs was found; nextest appears to run a matching script every time.

## 4. What alternatives exist in Rust when tests run in separate processes?

### Takeaway
A file lock with a first-comer build needs only stable std (since 1.89) and works on Windows, under nextest and under `cargo test`. `OnceLock` alone does not share across nextest processes. A custom harness can share memory, but only by giving up per-test isolation in nextest.

### Cited Findings

**File lock, first comer builds**
- `File::lock`, `lock_shared`, `try_lock` and `unlock` are stable since Rust 1.89.0. They map to `flock` on Unix and `LockFileEx` on Windows, and the lock is released when the file handle is closed. On Windows, locking fails if the file was opened only for append. — [std File docs](https://doc.rust-lang.org/stable/std/fs/struct.File.html)
- The lock may be advisory or mandatory, and its effect on reads and writes is platform-specific. — [std File docs](https://doc.rust-lang.org/stable/std/fs/struct.File.html)
- `fs::rename` does not work across mount points. On Windows 10 1607 and later it behaves as on Unix if the file system supports it. — [std rename docs](https://doc.rust-lang.org/stable/std/fs/fn.rename.html)
- pgtestdb is a working precedent: in-process locks plus PostgreSQL advisory locks ensure the template is built once however many tests or packages run in parallel. — [pgtestdb README](https://github.com/peterldowns/pgtestdb)

**OnceLock and once-fixtures**
- `OnceLock` is a thread-safe cell for use in statics, so it covers one process. — [std OnceLock docs](https://doc.rust-lang.org/stable/std/sync/struct.OnceLock.html)
- rstest's `#[once]` fixture ran several times at once under nextest and collided on a file. The nextest maintainer confirmed that one process per test is incompatible with it. — [nextest issue 209](https://github.com/nextest-rs/nextest/issues/209)

**Custom harness**
- Nextest recommends libtest-mimic (0.4.0, or 0.5.2 and later) for custom harnesses with `harness = false`. A harness must support `--list --format terse` and `<name> --nocapture --exact`. One meant to run as a unit must list exactly one test. — [custom test harnesses doc](https://nexte.st/docs/design/custom-test-harnesses/)
- libtest-mimic's current version is 0.8.2. — [docs.rs libtest-mimic](https://docs.rs/libtest-mimic/latest/libtest_mimic/)
- The `threads-required` docs list such single-unit, internally multithreaded harnesses as a use case. — [threads-required doc](https://nexte.st/docs/configuration/threads-required/)

**Build-time fixtures (`build.rs`)**
- A build script runs before its package is compiled, cannot use the package's normal dependencies, and should write only to `OUT_DIR`. `rerun-if-changed` compares file modification times. — [Cargo build scripts](https://doc.rust-lang.org/cargo/reference/build-scripts.html)

**Third-party crate**
- `cargo-fixture` (1.2.2) targets this problem but was last updated 2024-05-24, with 8,152 downloads. — [crates.io API](https://crates.io/api/v1/crates/cargo-fixture)

### Inferences

| Option | Works on Windows | Under nextest | Main cost |
|---|---|---|---|
| A. Nextest setup script | Yes | Yes, experimental | All tests wait for the builds; not run by `cargo test` |
| B. File lock, first comer builds | Yes | Yes, stable std only | Waiting tests hold nextest slots |
| C. `OnceLock` in one process | Yes | No sharing | Useful only inside B or D |
| D. One harness process per world | Yes | Yes, listed as one test | Loses per-test timeout, retry and crash isolation; needs a cloneable world |
| E. `build.rs` | Yes | Yes | Runs a slow simulation during `cargo build`; engine must be a build-dependency |
| F. `fork()` from a warm process | No | No | Linux/Unix only; unsafe with threads |

- Option B mechanics: open a lock file per checkpoint key, take the exclusive lock, re-check whether the final file exists, build to a temporary name in the same directory, rename, unlock. The rename means a crashed build never leaves a half-written file under the final name. A dead builder's handle closes, so the next waiter takes over.
- Option B's weakness here: with 6 slots, up to 5 tests could sit blocked on one world. Mitigation: give one test per world high priority so the three worlds start first and in parallel, and place each world's tests in a group with a small `max-threads`. Priority is only a scheduling hint, so correctness must not depend on it.
- A and B combine well: the same `load_or_build(world)` function can be called by a setup script to warm the cache and by each test as fallback. Tests then work under nextest, `cargo test` and an IDE.
- Option D avoids repeated loads, but loads are cheap compared with the weeks of play, so it gains little.

### Gaps
- No benchmark found comparing these options on a Rust suite.
- No authoritative write-up found of the first-comer lock pattern specifically for nextest; the mechanics above are built from std documentation and the pgtestdb precedent.

## 5. How should the cache key of a checkpoint be chosen so a stale one is never used?

### Takeaway
Two sound choices exist. Keying by `NEXTEST_RUN_ID` makes staleness impossible but rebuilds every run. Keying by a hash of everything that can affect the world (engine binary, data, recipe, format) allows reuse across runs, and is only as safe as the input list is complete.

### Cited Findings
- `NEXTEST_RUN_ID` is a UUID for one nextest run, set for setup scripts and tests alike. — [environment variables doc](https://nexte.st/docs/configuration/env-vars/)
- pgtestdb names each template by a hash of the migrations; changed migrations give a new name and therefore a new template, so old ones are bypassed instead of invalidated. — [pgtestdb README](https://github.com/peterldowns/pgtestdb)
- IntegreSQL hashes every file that affects the database, including migrations, fixtures and imports. — [IntegreSQL README](https://github.com/allaboutapps/integresql)
- Bazel's model for a cacheable action is its declared inputs, output names, command line and environment variables. Its documented problems include input files modified during a build, which can upload invalid results, and environment variables leaking into an action. — [Bazel remote caching](https://bazel.build/remote/caching)
- A VirtusLab guide separates a changed key (a different entry) from poisoning (a wrong result under a correct key), and suggests rebuilding with the cache off and comparing outputs (seen as a search excerpt). — [VirtusLab Bazel book](https://bazel.virtuslab.com/book/5~5~3/)
- Firecracker and gem5 rely on format versions or tags inside the snapshot. — [Firecracker snapshot versioning](https://raw.githubusercontent.com/firecracker-microvm/firecracker/main/docs/snapshotting/versioning.md), [gem5 cpt_upgrader.py](https://raw.githubusercontent.com/gem5/gem5/stable/util/cpt_upgrader.py)
- Cargo's `rerun-if-changed` uses modification time, not content. — [Cargo build scripts](https://doc.rust-lang.org/cargo/reference/build-scripts.html)

### Inferences
- A save-format version alone is not enough for tests. It tells whether a file can be read, not whether today's engine would produce the same world. A changed formula with an unchanged format would load a stale world without any error.
- **Per-run key** (`NEXTEST_RUN_ID` + world name): matches "build each world once per suite run" exactly and needs no input list. Costs three builds per run, also when re-running one test. Needs clean-up of old directories, since nextest has no teardown script.
- **Content key** for reuse across runs, suggested components:
  1. Hash of the bytes of one designated builder executable. It covers engine code, dependencies, compiler, features and profile together. It is over-sensitive (an unrelated change forces a rebuild), which is the safe direction.
  2. Hash of the contents of all data files read at run time, with their relative paths. Data embedded at compile time is already in the executable.
  3. Seed, number of weeks, and any set-up actions. If these are constants in the builder they are already covered by item 1.
  4. Values of environment variables that the engine reads.
  5. Save-format version, also checked on load as a separate guard.
- Do not use each test's own executable as the key: every integration-test binary has different bytes, so the same world would be rebuilt once per binary.
- The builder must be rebuilt before it is hashed. `cargo run` or a Cargo-built binary target does this; a manually copied executable does not.
- Avoid git commit hashes (they miss uncommitted edits) and file modification times (they change on checkout and can miss changes).
- Write the key components and the world's state hash into a small header or side file, and fail or rebuild on mismatch. That makes a wrong hit visible and shows which input changed.
- Suggested order: start with the per-run key, which cannot be stale, and measure. Move to the content key only if build time still dominates, with a periodic run that ignores the cache and compares state hashes.

### Gaps
- No source prescribes a key for simulation-world checkpoints in Rust; the component list is inference from database-template tools and Bazel.
- Whether two Cargo builds of identical source give byte-identical Windows executables was not checked. If they do not, the content key causes extra rebuilds but never a stale hit.
