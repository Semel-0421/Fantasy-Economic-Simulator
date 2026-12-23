# One run with many observers, and tiered or selective test gates

Research date: 2026-12-16. Context figures (1,240 tests, 30,235 CPU-seconds, about 93 min wall, 6 processes) come from the assignment and were not re-measured. Markers: **[PDF]** = read in the paper's own text; **[page]** = read from the page through a summarising fetch tool; **[snippet]** = seen only in a search summary, so check before quoting. All arithmetic on the suite's own numbers is under Inferences.

## 1. One run, many observers: what is known, who does it, and what overhead or speedup is reported?

### Takeaway
Observing a run is cheap compared with producing it: online monitors cost under 1% of simulation time in one study, and in situ analysis took 8-13% (33% in one bad case) of run time in HPC. The saving therefore comes from deleting repeated runs, not from reading data "in real time"; live reading mainly adds early abort (10-24% of simulation time) and avoids storing a trace.

### Cited Findings
**Runtime verification (online versus offline)**
- Online monitoring of signal temporal logic on industrial automotive Simulink models: "consistent 10%-20% savings in simulation time" in a majority of experiments, "with negligible overhead (< 1%)". The saving exists because the monitor aborts the simulation once the verdict is known. [PDF] — [Deshmukh et al., Robust Online Monitoring of STL](https://arxiv.org/pdf/1506.08234)
- Same paper, second case (automatic grader, roughly 1,500-1,800 traces per property): up to 24% simulation time saved, over 10% in a majority of cases. When a property needed the whole trace there was no saving, and the bookkeeping cost was about 0.1%. [PDF] — [Deshmukh et al.](https://arxiv.org/pdf/1506.08234)
- Incremental monitoring matters: the naive monitor that recomputes everything at each step cost 40x to 80x more than the incremental one (for one property, 1,355 s versus 30 s over 1,778 traces). [PDF] — [Deshmukh et al.](https://arxiv.org/pdf/1506.08234)
- Offline checking needs the whole observed trace stored; the RTAMT library offers the same specifications in offline and online form. [snippet] — [PerceMon](https://arxiv.org/pdf/2108.08289), [UC Berkeley copy of the STL journal version](https://escholarship.org/content/qt7dz7r2rm/qt7dz7r2rm.pdf?t=qu68y9)

**HPC in situ analysis (many analyses attached to one large simulation)**
- The SENSEI study attached analyses through one generic data interface. With the interface enabled there was "no measurable difference" in time to solution or memory footprint against direct subroutine calls, at 812, 6,496 and 45,440 cores. [PDF] — [Ayachit et al., SC16](https://www.osti.gov/servlets/purl/1468608)
- In the PHASTA flow solver (up to 1,048,576 MPI ranks), in situ work took 8.2% and 13% of run time in two runs and 33% in a third, which the authors call possibly excessive. One-time setup was a very small fraction; per-step analysis cost dominated. [PDF] — [Ayachit et al., SC16](https://www.osti.gov/servlets/purl/1468608)
- Record-then-analyse was slower there because of disk writes: one full-state step was 123 GB and took about 9 s to write at 45,440 cores, so 100 steps of writing alone exceeded every in situ configuration. [PDF] — [Ayachit et al., SC16](https://www.osti.gov/servlets/purl/1468608)
- A later study (NekRS, 280-1,120 ranks) reports slight run-time overhead for in situ against checkpointing, 6.5 MB of output versus 19 GB, and about 25% more CPU memory. [snippet] — [NekRS with SENSEI](https://arxiv.org/pdf/2312.09888)

**Hardware simulation (many assertions and coverage collectors on one run)**
- Verilator documents that `--no-assert` "will suppress checking assertions, which is faster" but may hide design errors. It gives no percentage for assertions, coverage or tracing. [page] — [Verilator guide](https://verilator.org/guide/latest/simulating.html)
- Engineers report individual badly written assertions causing dramatic slowdowns (for example very many attempts in flight), and simulators have an assertion profiler for this. Anecdotal, no overall figure. [snippet] — [Cadence community thread](https://community.cadence.com/cadence_technology_forums/f/functional-verification/11368/profiling-the-runtime-of-systemverilog-assertions)

**Autonomous driving (recorded logs)**
- Autoware's Driving Log Replayer feeds recorded input logs into the stack, gathers its output topics and evaluates them against conditions in a scenario file, with separate use cases for localisation, perception, diagnostics, planning and others. [page] — [Driving Log Replayer v2 overview](https://tier4.github.io/driving_log_replayer_v2/overview)
- One mode does "No evaluation", only recording output "for post-analysis": a direct record-then-check example. [page] — [All components use case](https://tier4.github.io/driving_log_replayer_v2/use_case/all_components)
- Several use cases can be included in one run, but the verdict is read from the last line of the result file, so results must be merged. [page] — [Scenario format](https://tier4.github.io/driving_log_replayer_v2/scenario_format/)

### Inferences
- Bundling shortens this suite only by the CPU time of duplicate runs. If k tests replay the same run costing R, with observer cost c each, the cost falls from about k(R + c) to R + k*c. With c at a few percent of R, four tests on one run save close to 75% of that group, and nothing elsewhere. The suite-wide gain is the sum over duplicate groups, so counting them is the first measurement to take.
- Determinism makes sharing sounder here than in general software: identical seed, configuration and inputs give identical state, so observers that only read cannot influence each other. This fails for any test that changes the world, uses another seed or configuration, or needs a mid-run intervention.
- "Real time" extraction versus record-then-check:
  - Live observers need no trace format and can abort early, but every check sits in one process, and changing one check means re-running the simulation.
  - A recorded trace keeps one test per check, lets checks be edited and re-run in seconds, and permits parallel checking. It costs disk, a format, and the risk of checking a stale trace, so the cache key must cover the binary, configuration and seed.
  - A middle form is compact: record daily or monthly aggregates and invariant results, not full state. The HPC write costs above are the argument against dumping full state.
- Early abort conflicts with many observers: the run may stop only when all observers have a verdict. Expect little of the 10-24% when suites normally pass.

### Gaps
- No published percentage was found for SystemVerilog assertion or functional coverage overhead in software simulation.
- No source was found measuring record-then-check against live observers for a single-machine, deterministic business or economy simulation.
- HPC numbers come from supercomputers and 3-D field data; only the direction is likely to transfer.

## 2. Merging tests: less duplicated setup versus isolation, masking, diagnosis and parallelism

### Takeaway
Papers that keep every assertion and only share setup report about 18-39% less test time with almost no measured loss of detection; papers that delete "redundant" tests lose far more real failures than mutation scores suggest (9.5-52.2% of failed builds). So share the run, do not drop checks, and collect all failures instead of stopping at the first.

### Cited Findings
**Sharing setup or merging, all checks kept**
- TestBoost (ASE 2024) runs fixtures once per class instead of once per test. Of 697 Java test classes in 34 projects, 500 were transformed with tests still passing and 169 of those had a statistically significant gain. Suite run time fell 18.24% on average per project, but only 5.17% when weighted by module run time. [PDF] — [Li, Baz, Shi](https://par.nsf.gov/servlets/purl/10611242)
- TestBoost's outlier matches the case here: one class fell 90.53% because its per-test setup was very expensive. [PDF] — [Li, Baz, Shi](https://par.nsf.gov/servlets/purl/10611242)
- TestBoost's cost: 54 classes lost covered lines (average 0.09%) and 31 classes stopped killing some mutants (average 1.67%). Three classes became flaky through shared state. [PDF] — [Li, Baz, Shi](https://par.nsf.gov/servlets/purl/10611242)
- Note on the same paper: 28.39% is called a per-class average in the abstract, but the results section gives 20.01% per class and 28.39% per project. [PDF] — [Li, Baz, Shi](https://par.nsf.gov/servlets/purl/10611242)
- Testler (ICSE 2018) merges partly redundant JUnit tests at statement level. In 15 projects 24% of tests were partly redundant; execution time fell 20% on average and up to 37%, with the same coverage, assertion count and mutation score. The authors say merging may hurt readability. [PDF] — [Vahabzadeh, Stocco, Mesbah](https://people.ece.ubc.ca/amesbah/resources/papers/icse18-testler.pdf)
- GUI test merging (ISSTA 2013), over 3,300 test cases on five web applications: 29% fewer steps and 39% less execution time. [page] The authors report no loss of fault-revealing power. [snippet] — [Microsoft Research page](https://www.microsoft.com/en-us/research/?p=167471)

**Deleting tests (test suite reduction)**
- On 1,478 real failed builds from 32 projects, reduced suites missed faults in 9.5% to 52.2% of failed builds, depending on how failures map to faults. [PDF] — [Shi et al., ISSTA 2018](https://mir.cs.illinois.edu/gyori/pubs/issta18.pdf)
- Coverage-based reduction removed 51.9% of tests on average. Average mutant-detection loss at reduction time was only 2.7%, and such metrics did not predict the real loss well. [PDF] — [Shi et al., ISSTA 2018](https://mir.cs.illinois.edu/gyori/pubs/issta18.pdf)

**Masking and diagnosis**
- In 207 versions of 6 open-source projects, 19.1% of failed tests ended early at an assertion failure, so later code and checks never ran. Removing early termination raised line/branch coverage in 55% of versions and improved fault localisation rank by 15.1% (Ochiai) and 10.7% (Tarantula). [page] — [Uddin et al., 2025](https://arxiv.org/abs/2504.04557)
- In a controlled experiment with 96 students, errors took longer to correct when tests had smells; Assertion Roulette (many assertions without clear messages) had a stronger effect than Eager Test. The abstract gives no times. [page] — [Aljedaani et al., ICSE 2023](https://arxiv.org/abs/2303.04234)
- Fowler's site advises adding a lower-level test when only a high-level test fails, since "Lower-level tests allow you to better narrow down errors". [page] — [Practical Test Pyramid](https://martinfowler.com/articles/practical-test-pyramid.html)

**Isolation in cargo-nextest**
- Nextest runs each test in its own process. Its design page says a "shared in-memory immutable cache that is primed on first access" is harder to achieve, and such state "must be stored on disk". It also says process creation is "quite slow on Windows". [page] — [Why process-per-test](https://nexte.st/docs/design/why-process-per-test/)

### Inferences
- A `LazyLock` or `OnceLock` world shared between test functions gives no benefit under nextest, because every test is a new process. Sharing needs one of: (a) one test function that runs the simulation and feeds many observers, (b) a recorded trace or snapshot on disk, or (c) plain `cargo test` for that one binary.
- To avoid masking, observers should return results into a list, the run should go on to the end, and the test should fail once with every failed check named with its tick and values. A panic or overflow inside the engine still ends the run for all observers.
- Critical path: wall time is at least max(longest single test, total CPU / processes). Here 30,235 / 6 is about 5,039 s, or 84 min, against 93 min observed, so packing is already about 90% efficient and total CPU is the limit. Cutting CPU therefore cuts wall time nearly in proportion, until one bundled run is the longest job. Bundling into one giant test would be harmful; one test per distinct world is safer.
- RAM: one shared run holds one world instead of k, so bundling may also allow more parallel processes. Not sourced; needs measuring.
- Setup-sharing percentages above come from Java unit and GUI tests with cheap setup. The expensive-setup outlier (90.53%) is the closer analogue, but only for tests that truly repeat the same run.

### Gaps
- No empirical paper was found on merging long simulation tests specifically.
- No measured professional-developer diagnosis cost was found; the human study used students.

## 3. Tiered gates: what large companies publish, and what fits one developer with one machine

### Takeaway
Every published scheme pairs a reduced early gate with a regular full run: Meta halves test cost while still reporting over 95% of individual failures and over 99.9% of faulty changes, and Google finds 85% of breakages with 25% of the tests. None supports dropping the full run, and the machine-learning methods need test history that a single developer does not have.

### Cited Findings
**Google**
- TAP handled on an average day more than 13K projects, 800K builds and 150 million test runs, and could not test each commit alone. Commits are bundled into milestones, typically cut every 45 minutes at peak, with observed delays of up to 9 hours. [PDF] — [Memon et al., ICSE-SEIP 2017](https://huang.isis.vanderbilt.edu/cs8395-f23/paper/google-testing-icse-seip-17.pdf)
- 91.3% of test targets passed at least once and never failed in their history; after removing flaky ones, 1.23% found a real breakage or fix. Of 5.5 million affected tests, 63K ever failed. [PDF] — [Memon et al.](https://huang.isis.vanderbilt.edu/cs8395-f23/paper/google-testing-icse-seip-17.pdf)
- Limiting runs to targets within 10 dependency edges of the change would save 42% of resources (55% within 6 edges), and in that simulation they "did not miss a single breakage or fix". The authors warn the threshold may not generalise. [PDF] — [Memon et al.](https://huang.isis.vanderbilt.edu/cs8395-f23/paper/google-testing-icse-seip-17.pdf)
- Speculative Cycles run a predicted subset about every 20 minutes between full cycles. With 25% of the full cycle's targets they catch 85% of breakages (random choice: 56%), and median detection time fell from 107 to 37 minutes. Full cycles continue. [page] — [Speculative Testing at Google](https://hackthology.com/speculative-testing-at-google-with-transition-prediction.html)

**Meta**
- Predictive test selection reduces total infrastructure cost of testing code changes by a factor of two, while over 95% of individual test failures and over 99.9% of faulty changes are still reported. [page] — [Machalica et al., Predictive Test Selection](https://arxiv.org/abs/1810.05286)

**Microsoft**
- Test Impact Analysis selects impacted tests, previously failing tests and new tests. It falls back to running all tests when it cannot understand a change (for example a non-code file), and Microsoft recommends setting a periodic run of all tests. [page] — [Microsoft Learn](https://learn.microsoft.com/en-us/azure/devops/pipelines/test/test-impact-analysis?view=azure-devops)
- Microsoft's suggested validation: run the selected tests and then all tests, and check that both agree. It supports managed (.NET Framework) code on a single machine, not .NET Core, so it cannot be used for Rust. The page gives no savings figure. [page] — [Microsoft Learn](https://learn.microsoft.com/en-us/azure/devops/pipelines/test/test-impact-analysis?view=azure-devops)

**Smaller scale and general guidance**
- Google's Testar (coverage-based selection) reported an average 60-70% time saving, but little when a frequently changed method is used by most tests. Its author concluded that running everything with high parallelism is more reliable when hardware is plentiful. [page] — [The Rise of Test Impact Analysis](https://martinfowler.com/articles/rise-test-impact-analysis.html)
- The same article criticises a per-commit subset plus nightly full run, because it delays bad news. [page] — [The Rise of Test Impact Analysis](https://martinfowler.com/articles/rise-test-impact-analysis.html)
- Fowler: a ten-minute commit build is "perfectly within reason" for most projects. A secondary stage may take a couple of hours, need not run on every commit, and does not stop the line when it fails. [page] — [Continuous Integration](https://martinfowler.com/articles/continuousIntegration.html)
- When the second stage finds a bug, the aim is that "any later-stage failure leads to new tests in the commit build". [page] — [Continuous Integration](https://martinfowler.com/articles/continuousIntegration.html)

### Inferences
- What transfers to one machine: a static tier split, dependency-based selection, always adding new and recently failed tests, fallback to the full suite for changes that cannot be mapped (data files, configuration, build settings), and a regular full run. What does not: learned selection, 20-minute cycles and automatic rollback.
- Cost arithmetic for a long plan: with N steps, full runs at every step cost 93N minutes. A quick gate of q minutes per step and a full run every m steps costs N(q + 93/m). For q = 15 and m = 5 that is about 34 minutes per step, a 64% cut (q is an assumed value; measure the quick profile).
- The price is diagnosis, not detection, if the full run is still mandatory before merge or push: a failure may come from any of the last m steps. With deterministic tests, re-running only the failed test at each suspect commit finds the step in about log2(m) runs.
- A full run can be started in the background on a committed worktree while the next step begins. On a RAM-limited desktop this competes with the builder's own tests, so overnight or plan-end runs are more realistic.
- Suggested triggers for a full run outside the schedule: changes to shared core code, data or configuration files, toolchain, or recorded expected results.

### Gaps
- No published miss rate was found for a small team or single developer.
- The Google Testing Blog post on presubmit efficacy could not be read (the fetch returned only comments), so its numbers are not used.

## 4. Rust tools for running only affected tests, and nextest features

### Takeaway
Nextest offers ready, documented parts: profiles with `default-filter`, the `rdeps()` filter, test groups, thread weights and priorities. True per-test selection in Rust exists (RustyRTS cut end-to-end time to 53-68% of a full run), but the tools are research-grade or very early, and they help least when every long test exercises most of the engine.

### Cited Findings
**Selection**
- `rdeps(name)` matches tests in the named crates plus all crates that transitively depend on them; `deps(name)` goes the other way. `package()`, `binary()`, `kind()` and `test()` filters can be combined with and/or/not. [page] — [nextest filterset reference](https://nexte.st/docs/filtersets/reference/)
- RustyRTS (ICST 2025) selected 99.99% (module-level), 97.87% (static) and 99.97% (dynamic) of tests that failed because of a code change on 9 projects with mutation testing. [page] — [RustyRTS, ICST 2025](https://conf.researchr.org/details/icst-2025/icst-2025-papers/30/RustyRTS-Regression-Test-Selection-for-Rust)
- On Git histories of 13 repositories, average end-to-end testing time fell to 67.80%, 62.52% and 52.79% of running everything, in the same order. Function-level selection did better on longer-running suites. [page] — [RustyRTS, ICST 2025](https://conf.researchr.org/details/icst-2025/icst-2025-papers/30/RustyRTS-Regression-Test-Selection-for-Rust)
- cargo-difftests marks a test dirty if any file it executed has changed, using LLVM coverage. It needs nightly Rust and cargo-binutils; the repository shows 7 stars and no published releases. [page] — [cargo-difftests](https://github.com/dnbln/cargo-difftests)
- cargo-affected works with nextest at function level and supports Windows MSVC. It calls itself "extremely early", is not on crates.io, does not see non-Rust inputs unless rules are added, and says CI should still run the full suite. No speedup figures. [page] — [cargo-affected 0.3.0 README](https://docs.rs/crate/cargo-affected/0.3.0/source/README.md)

**Profiles and default filter**
- `default-filter` is set per profile; the documented pattern has the `default` profile leave out a slow package and the `ci` profile use `all()`. `--ignore-default-filter` runs everything. [page] — [nextest: selecting tests](https://nexte.st/docs/selecting/)
- Nextest prints how many tests and binaries the default filter skipped, "because skipping some tests can be surprising". [page] — [nextest: selecting tests](https://nexte.st/docs/selecting/)

**Scheduling, slow tests, partitioning**
- Tests are marked SLOW after 60 s by default. `slow-timeout` with `terminate-after` kills hung tests, and `global-timeout` caps a run. On Windows termination is immediate. [page] — [nextest: slow tests](https://nexte.st/docs/features/slow-tests/)
- Priorities run from -100 to 100, and the docs suggest starting the slowest tests first so they do not delay the end of the run. [page] — [nextest: test priorities](https://nexte.st/docs/configuration/test-priorities/)
- `threads-required` gives memory-heavy tests more weight, but "will often cause test runs to become slower overall". [page] — [nextest: heavy tests](https://nexte.st/docs/configuration/threads-required/)
- Test groups with `max-threads` limit only the tests in a group, so light tests can fill the other slots. [page] — [nextest: test groups](https://nexte.st/docs/configuration/test-groups/)
- `--partition slice:m/n` distributes tests round-robin and evenly; `hash:m/n` keeps each test in a stable bucket; `count:` is deprecated. [page] — [nextest: partitioning](https://nexte.st/docs/ci-features/partitioning/)

**Sharing artefacts and re-running**
- Setup scripts run before matching tests (selected by a filterset) and pass `KEY=value` pairs through the `$NEXTEST_ENV` file; a failing script ends the run. They are experimental and must be enabled. [page] — [nextest: setup scripts](https://nexte.st/docs/configuration/setup-scripts/)
- `cargo nextest run -R latest` re-runs tests that failed, did not run, or are new. It "does not track code or build changes", and the docs recommend a full run afterwards. [page] — [nextest: rerun](https://nexte.st/docs/features/record-replay-rerun/rerun/)
- Record, replay and rerun are marked experimental. [page] — [nextest: record-replay-rerun](https://nexte.st/docs/features/record-replay-rerun/)

### Inferences
- A setup script is the natural nextest hook for record-then-check: it makes the 30-year trace once, exports its path, and many small test processes read it. The feature's experimental status is the main risk. A fallback without it is an explicit command that writes the trace before nextest starts.
- `rdeps()` helps only when crates are separate. A change in a low-level crate selects nearly everything; changes to leaf crates (data loading, UI bridge, tools) can skip the long simulation tests.
- Coverage-based selection will mark most 30-year tests dirty after almost any engine change, because a long run touches most functions. This is the Testar limitation quoted in section 3.
- Partitioning splits work across machines or sessions. On one machine it saves nothing by itself, though `hash:` partitions could rotate a fixed share of slow tests through successive steps so that every slow test runs at least once every n steps.
- Because RAM is the limit, a test group for large worlds plus a higher global thread count could fill idle CPU with light tests.

### Gaps
- Whether a setup script runs once per whole run was not stated explicitly on the page read; check before relying on it.
- RustyRTS's current maintenance, toolchain support and nextest compatibility were not checked.

## 5. Build profile for long tests: cost of checks, opt-level 3, LTO and codegen-units

### Takeaway
There is no published Rust-wide percentage for debug assertions or overflow checks; the best measured proxy is 8.7-11.8% average (0-40% range) for overflow checks in C on SPEC. LTO is documented at 10-20% or more, and opt-level 3 over 2 at roughly nothing on average, so this needs a local benchmark rather than a rule.

### Cited Findings
**Overflow checks and debug assertions**
- Signed overflow checking in LLVM slowed SPEC CINT 2006 by 11.8% overall: negligible for GCC, Perl and OMNeT++, about 20% for Sjeng and H264Ref, about 40% for HMMER. Later patches reduced the overall cost to 8.7%. This is C, not Rust. [page] — [Regehr, 2016](https://blog.regehr.org/archives/1384)
- The cause: "most of the slowdown comes from integer overflow checks interfering with loop optimizations" such as vectorisation, not the checks themselves. [page] — [Regehr](https://blog.regehr.org/archives/1384)
- RFC 560 ties overflow checks to debug assertions by default, says dynamic detection "can be costly", and gives no measurement. [page] — [RFC 560](https://rust-lang.github.io/rfcs/0560-integer-overflow.html)
- A comment in the Rust compiler source says overflow checks are performance neutral in almost all of the compiler; a few hot areas turn them off in distributed builds but keep them when debug assertions are on. [page] — [rustc_serialize int_overflow.rs](https://doc.rust-lang.org/nightly/nightly-rustc/src/rustc_serialize/int_overflow.rs.html)
- Cargo sets `debug-assertions` and `overflow-checks` separately. Both are on in `dev`, which `test` inherits, and off in `release`. [page] — [Cargo Book, Profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)

**Optimisation level, LTO, codegen units**
- opt-level 2 versus 3 on the `regex` and `quickersort` crates: level 2 was a few percent faster on several benchmarks, the same on several, and a few percent slower on some. Compile time differed by about 1-3%. Old, small sample (2017). [page] — [Rust internals thread](https://internals.rust-lang.org/t/default-opt-level-for-release-builds/4581)
- LTO "can improve runtime speed by 10-20% or more", and profile-guided optimisation "by 10% or more"; both lengthen builds. [page] — [Rust Performance Book](https://nnethercote.github.io/perf-book/build-configuration.html)
- `codegen-units = 1` may improve run-time speed at the cost of compile time. The page as read gave no percentage, although a search summary of the same book claimed 10% or more; treat that number as unconfirmed. — [Rust Performance Book](https://nnethercote.github.io/perf-book/build-configuration.html)
- An early ThinLTO test found 16 codegen units built about 10% faster but ran about 13% slower, and ThinLTO recovered the loss. Old figures. [snippet] — [Rust internals, ThinLTO thread](https://internals.rust-lang.org/t/help-test-out-thinlto/6017)
- Default codegen units are 256 for incremental and 16 for non-incremental builds. Thin LTO takes "substantially less time than fat LTO while achieving similar gains". [page] — [Cargo Book, Profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)
- Single packages can be overridden, for example `[profile.dev.package.foo] opt-level = 3`, but overrides cannot set `panic`, `lto` or `rpath`. [page] — [Cargo Book, Profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)

### Inferences
- If the test profile inherits `dev` without changes, incremental builds use 256 codegen units, which may cost run time in 30,235 CPU-seconds of tests. Trying `codegen-units = 1` or 16 with thin LTO for the long-test profile is a cheap experiment that changes no test. Not verified against this project's profile.
- A 10% run-time gain would save about 50 minutes of CPU, or about 8-9 minutes of wall time per full run at 6 processes. The extra build time must be less than that.
- Turning off overflow checks or debug assertions in the main gate removes real detection: overflows would wrap silently in a money simulation. A safer split is to keep checks on in the regular full run and use a release-like build only for extra soak runs. Compare results between the two builds, since a deterministic engine should give the same result in both.
- The cost of `debug_assert!` depends entirely on what the project puts in it (for example whole-world conservation checks each tick), so no outside number can estimate it. Time one 30-year run in four builds: both on, only overflow on, only assertions on, both off.

### Gaps
- No rustc-perf, Android or SPEC measurement of Rust with overflow checks on was found.
- No recent (2024-2026) controlled comparison of opt-level 2 and 3 for Rust was found.
