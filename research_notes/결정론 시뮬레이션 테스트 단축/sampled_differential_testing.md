# Sampled and rotating differential testing of a cache against a slow reference

Accessed 2026-12-16. "Source read" means the raw source file, PR text or paper text was read directly, not a search summary. Numbers marked **[calc]** were computed for these notes from the figures in the assignment; they are not from a source.

## 1. Which real systems verify a cache on a sample or a rotation, at what rate, and why?

### Takeaway
The closest precedent is rustc: it re-checks 1/32 of the values loaded from its incremental cache, and since PR #160130 (merged 2026-08-05) the subset is `hash(key) % 32 == session_count % 32`. That is the same design as the proposed 13-group weekly rotation. Most other systems found do not sample: they offer an all-or-nothing verify mode, switched on in tests or on demand.

### Cited Findings

**rustc (source read)**
- Current rule, function `should_verify_loaded_value`: `hash % 32 == dep_graph_data.session_count() % 32 || incremental_verify_ich`. The doc comment says re-hashing is too expensive for every value, that the subset rotates with the session count and covers the whole cache every 32 sessions, and that it is deterministic so that a failure reproduces on retry. — [rustc_query_impl/src/incremental.rs](https://github.com/rust-lang/rust/blob/main/compiler/rustc_query_impl/src/incremental.rs)
- The same comment explains why both halves of the key fingerprint are mixed first: neither half is evenly distributed on its own (`DefPathHash` keys share a crate id, `HirId` keys contain a sequential id). — [same file](https://github.com/rust-lang/rust/blob/main/compiler/rustc_query_impl/src/incremental.rs)
- The older rule (checked at tag 1.80.0) was `prev_fingerprint % 32 == 0`, i.e. selected by the fingerprint of the *value*, with no rotation. — [plumbing.rs at 1.80.0](https://github.com/rust-lang/rust/blob/1.80.0/compiler/rustc_query_system/src/query/plumbing.rs)
- Why 1/32: verifying everything cost about 50% in the worst case, called "probably unacceptable"; 1/32 cost at most 7% on one benchmark and typically under 0.5%. Merged 2021-11-08. — [PR #90361](https://github.com/rust-lang/rust/pull/90361)
- In that PR's discussion the author considered 1/64 and declined, citing diminishing savings and a better chance of catching bugs the more is checked. A commenter worried that a 1-in-32 failure is harder to reproduce; the answer was to re-run with the full flag. — [PR #90361 discussion](https://github.com/rust-lang/rust/pull/90361)
- Two different paths, two different rates: a value loaded from disk is sampled, but a green query that is *re-executed* is always verified. The sampling applies only to the path where verification is extra work. — [plumbing.rs at 1.80.0](https://github.com/rust-lang/rust/blob/1.80.0/compiler/rustc_query_system/src/query/plumbing.rs)
- rustc's own incremental tests do not sample: `compiletest` passes `-Z incremental-verify-ich` (full verification) whenever an incremental directory is used. — [compiletest runtest.rs](https://github.com/rust-lang/rust/blob/main/src/tools/compiletest/src/runtest.rs)
- Important difference: for loaded values rustc re-*hashes* the cached value and compares fingerprints; it does not recompute the query from scratch. — [PR #160130](https://github.com/rust-lang/rust/pull/160130)

**GitHub Scientist (source read)**
- README example gates each run with `percent_enabled > 0 && rand(100) < percent_enabled`: independent random draws, not a rotation. The rate is the user's choice; the README example starts at 100. — [Scientist README](https://github.com/github/scientist/blob/main/README.md)
- In test suites the README recommends `raise_on_mismatches`, so every run compares and fails on a difference. — [Scientist README](https://github.com/github/scientist/blob/main/README.md)
- The README suggests first running control against control to learn the false-mismatch rate. — [Scientist README](https://github.com/github/scientist/blob/main/README.md)
- Merge rewrite, 2015: started at 1% of requests ("useful to catch the obvious bugs"), then raised the rate to catch corner cases, and finished with 100% of requests for 24 hours with no mismatch; tens of millions of merges compared. — [Move Fast and Fix Things](https://github.blog/engineering/engineering-principles/move-fast/)
- Rebase rewrite: the experiment ran for 0.5% of actors and over 730,000 runs. — [Scaling merge-ort across GitHub](https://github.blog/engineering/infrastructure/scaling-merge-ort-across-github/)

**Meta, Polaris (source read)**
- Triggered by invalidation events, not by random sampling of keys: it receives an invalidation, then queries all cache replicas for that key. — [Cache made consistent](https://engineering.fb.com/2022/06/08/core-infra/cache-made-consistent/)
- The expensive step (bypass the cache and read the database) is deferred until a suspect sample has stayed inconsistent past a reporting timescale (one or five minutes), because few suspects survive that long. — [same](https://engineering.fb.com/2022/06/08/core-infra/cache-made-consistent/)
- TAO consistency improved from 99.9999% to 99.99999999% of cache writes on the five-minute timescale. — [same](https://engineering.fb.com/2022/06/08/core-infra/cache-made-consistent/)

**All-or-nothing verify modes (source read)**
- Go build cache: `GODEBUG=gocacheverify=1` bypasses every entry, rebuilds everything and checks that the results match the cache. No sampling. — [go command help](https://pkg.go.dev/cmd/go#hdr-Build_and_test_caching), [cache.go](https://github.com/golang/go/blob/master/src/cmd/go/internal/cache/cache.go)
- PostgreSQL: `debug_discard_caches=1` invalidates each catalog cache entry at the first possible opportunity, whether or not anything changed. It is only available in assert-style builds and makes the server extremely slow. — [PostgreSQL docs](https://www.postgresql.org/docs/current/runtime-config-developer.html)
- SQLite: runs an entire test suite twice, optimizations on and off, and requires the same output; tests that count work are excluded. — [How SQLite Is Tested, section 9](https://www.sqlite.org/testing.html)
- Nix: `nix-build --check` rebuilds one chosen existing store path and compares it; the manual calls this spot-checking. — [Nix manual](https://nix.dev/manual/nix/stable/advanced-topics/diff-hook)
- LLVM: after a pass that claims to preserve the control-flow graph, a checker compares the cached snapshot with a freshly built one. It checks the *claim that the cache is still valid*. — [StandardInstrumentations.cpp](https://github.com/llvm/llvm-project/blob/main/llvm/lib/Passes/StandardInstrumentations.cpp)
- Gradle: `org.gradle.configuration-cache.integrity-check` adds stricter cache checks; the docs recommend it for troubleshooting because it slows the cache and enlarges entries. — [Gradle docs](https://docs.gradle.org/current/userguide/configuration_cache_debugging.html)
- Salsa: no recomputation check was found in the files read. It does assert a cheap invariant: if a re-executed query returns an equal value but its change revision went backwards, debug builds panic and release builds warn, pointing at untracked reads. — [salsa backdate.rs](https://github.com/salsa-rs/salsa/blob/master/src/function/backdate.rs)

**Two-tier test policy: small set often, full set before release (source read)**
- SQLite developers typically run "veryquick" before each check-in: about 304.7 thousand cases in a few minutes instead of a few hours, described as enough to catch most errors. All tests must pass before each release, and the pre-release soak test is about 248.5 million tests. — [How SQLite Is Tested](https://www.sqlite.org/testing.html)

**Sampling and rotation outside caches (source read)**
- GWP-ASan guards a very small share of allocations; the default `SampleRate` is 5000 (1 in 5000). — [LLVM GWP-ASan docs](https://llvm.org/docs/GwpAsan.html)
- KFENCE samples kernel allocations by time interval; its stated rationale is that with enough total uptime, for example across a large fleet, rare bugs get found. — [KFENCE docs](https://docs.kernel.org/dev-tools/kfence.html)
- Ceph deep scrub (reads all data and verifies checksums) covers each placement group at least every 7 days by default: a deadline for full coverage, not a random draw. — [Ceph osd options](https://github.com/ceph/ceph/blob/main/src/common/options/osd.yaml.in)

### Inferences
- The proposed design has a direct, recent precedent in rustc, including the reason (coverage over time plus reproducibility). The difference is that rustc rotates across *sessions* while the proposal rotates across *weeks inside one run*. So one run of the test covers every group once, but each lot in only one of its weeks.
- Sampling with no follow-up is justified in production by a huge number of runs (GWP-ASan, KFENCE, Scientist). A deterministic test re-run on the same seed gains nothing from repetition unless the sample changes between runs.
- Where the goal is a *test*, the systems found mostly verify everything (compiletest, SQLite on/off, `raise_on_mismatches`) and save time with a smaller input set instead.

### Gaps
- No documented sampling rate was found for Bazel or Buck2 re-running cached actions. One search and one look at Bazel's remote-cache debugging page found only manual comparison of execution logs. This does not prove that no such feature exists.
- Nothing was found on Google-internal or Meta-internal percentages for build-cache verification.

## 2. What incidents show sampled or disabled verification letting a cache bug through?

### Takeaway
rustc had a check from 2017 that was off by default, and a silent miscompilation went undetected until it was switched on in 2021. In 2026 a second weakness was fixed: a *fixed* 1/32 sample never looked at 31/32 of the values that did not change.

### Cited Findings
- 2017: fingerprint checks added for rustc developers, available only through an unstable `-Z` flag. — [Rust 1.52.1 announcement](https://blog.rust-lang.org/2021/05/10/Rust-1.52.1/)
- 2021-03-09: a user reported an incremental miscompilation that produced segfaults and out-of-bounds panics depending on the *order* of two commits; a clean build passed. — [issue #82920](https://github.com/rust-lang/rust/issues/82920)
- 2021-03-13: the check was turned on by default because this class of bug has soundness implications. — [PR #83007](https://github.com/rust-lang/rust/pull/83007)
- 2021-05-06: 1.52.0 shipped with the check on, although the team had planned for 1.53. Users hit "unstable fingerprints" compiler errors that exposed bugs older than 1.52.0. 2021-05-10: 1.52.1 disabled incremental compilation by default. Users were told not to downgrade, since older versions could miscompile silently. — [Rust 1.52.1 announcement](https://blog.rust-lang.org/2021/05/10/Rust-1.52.1/)
- The tracking issue counted at least 25 open reports at the time, some of them duplicates. — [issue #84970](https://github.com/rust-lang/rust/issues/84970)
- 1.54.0 (2021-07-29) re-enabled incremental compilation after fixes in 1.53 and 1.54, with two known issues left that could cause a compiler error. — [Rust 1.54.0](https://blog.rust-lang.org/2021/07/29/Rust-1.54.0/)
- The 2021 check covered only re-executed queries. Issue #85783 (2021-05-28) argued that values loaded from the cache could hide the same bugs; the 1/32 sample was the partial answer. — [issue #85783](https://github.com/rust-lang/rust/issues/85783), [PR #90361](https://github.com/rust-lang/rust/pull/90361)
- 1.59.0 (2022-02-24) disabled incremental again because of a deserialization bug (#94124) that caused errors and panics; 1.60.0 re-enabled it. — [Rust 1.59.0](https://blog.rust-lang.org/2022/02/24/Rust-1.59.0/), [Rust 1.60.0](https://blog.rust-lang.org/2022/04/07/Rust-1.60.0/)
- 2026-08-05, PR #160130 (milestone 1.99.0): under selection by value, a node whose value never changed "kept its roll forever", so 31/32 of unchanging values were never verified on a given toolchain. Selection by value also made failures flaky to reproduce. The rate stayed at 1/32; only the choice of subset changed. — [PR #160130](https://github.com/rust-lang/rust/pull/160130)
- The author's motive was a planned optimization after which the sampled check would be the *only* check those bytes ever receive. — [PR #160130 discussion](https://github.com/rust-lang/rust/pull/160130)
- GitHub's merge experiment shows what a small sample can miss. One mismatch needed a file with exactly 768 conflicts: the count was returned as an exit code, which keeps only 8 bits, so 768 became 0 ("success"). It was found during the four days in which the rate was being raised. The project fixed 2 serious Git merge bugs that had gone unnoticed for years. — [Move Fast and Fix Things](https://github.blog/engineering/engineering-principles/move-fast/)

### Inferences
- Lesson 1: select by a stable *key* (the lot identity), never by the value being checked, and mix the hash well. Lot ids are probably sequential, so a plain `id % 13` could line up with creation order, origin or good.
- Lesson 2: the sample must move, or part of the space is permanently blind. Week-based rotation moves within a run, but with a fixed seed the pairing (lot group, week) is the same in every run. Adding a run-dependent but *printed* offset would cover other pairings over time; a fixed offset is better for a gate that must be reproducible.
- Lesson 3: the known miscompilation depended on the sequence of changes, not on a single state. A cache check needs weeks in which inputs change between fill and use.

### Gaps
- No public case was found in which rustc's 1/32 check is documented as having missed a specific bug that full verification then caught. PR #160130 argues from the design, not from an incident.

## 3. Which statistics apply?

### Takeaway
The proposed rotation checks about 9,769 of 127,000 lot-weeks per mode. It certainly catches a defect that stays with a lot for all 13 weeks, almost certainly catches one that affects 0.1% or more of lot-weeks at random, but catches a defect in a single lot-week only 1 time in 13.

### Cited Findings
- Detection probability with n independent samples and failure rate p is 1 − (1 − p)^n. With zero failures seen, the 95% upper bound on p is about 3/n, from n·ln(1 − p) = ln 0.05 ≈ −2.996. — [Rule of three](https://en.wikipedia.org/wiki/Rule_of_three_(statistics)); original medical paper [Hanley & Lippman-Hand 1983](https://jamanetwork.com/journals/jama/article-abstract/389714) (abstract page only, full text not read)
- For clustered samples, the design effect is 1 + (m − 1)ρ, with m the cluster size and ρ the intra-cluster correlation; effective sample size is n divided by it. The term comes from Kish (1965). — [Design effect](https://en.wikipedia.org/wiki/Design_effect)
- Proportional allocation: a partition strategy that samples every subdomain at the same rate is never worse than random testing at finding at least one failure, wherever the failures lie, and it is the *only* allocation with that guarantee (Theorems 2 and 3). — [Chen, Tse & Yu 2001](https://i.cs.hku.hk/~tse/Papers/2000s/typssTR.pdf)
- When exact proportionality is impossible, the Basic Maximin Algorithm gives one test to each subdomain and then each further test to the subdomain with the lowest sampling rate so far. — [Chen, Tse & Yu 2001](https://i.cs.hku.hk/~tse/Papers/2000s/typssTR.pdf)
- Failure-causing inputs tend to cluster into contiguous regions, according to several studies cited in the survey. — [Survey on Adaptive Random Testing](https://arxiv.org/pdf/2007.03885)

### Inferences (calculations for this case)

**Detection of k bad lot-weeks scattered at random, per mode [calc]**

| Bad lot-weeks k | Rotation 1/13 | Random 5% | 2/13 (two modes with different offsets) |
|---:|---:|---:|---:|
| 1 | 7.7% | 5.0% | 15.4% |
| 5 | 33.0% | 22.6% | 56.6% |
| 10 | 55.1% | 40.1% | 81.2% |
| 20 | 79.8% | 64.2% | 96.5% |
| 39 | 95.6% | 86.5% | 99.9% |
| 100 | >99.9% | 99.4% | >99.9% |

- For 95% detection, a defect must touch about 38 scattered lot-weeks with 1/13, or 59 with 5%. **[calc]**
- Rule of three after a clean run, assuming scattered defects: defect rate below 0.031% (1/13 rotation), 0.047% (5% of lot-weeks), 0.010% (three weeks, if the cases were independent, which they are not). **[calc]**
- The 5% column treats the sample as lot-weeks. The actual option samples selector *calls*; its result depends on how many calls each lot-week makes and on whether the defect shows in every call.

**Defect shapes [calc / inference]**

| Defect shape | 13-group rotation | Random 5% | Three full weeks |
|---|---|---|---|
| Same lot wrong in all 13 weeks | Certain | 1 − 0.95^13 = 49% per lot | Certain |
| One lot wrong in one week | 1/13 = 7.7% | 5% | 0 or certain, depending on the week; 3/13 = 23% if weeks are random |
| Whole week wrong (e.g. stale cache after an event) | Certain if at least one lot in that week's group is affected | Near certain | Missed unless it is one of the three weeks |
| 1% of one week's lots (about 98) | 99.96% | 99.3% | 0 or certain |
| Lot that exists for only L weeks | L/13 chance of being checked at all | 1 − 0.95^L | Depends on overlap |

- Rotation versus independent draws: drawing a random 1/13 each week for 13 weeks would leave 35% of lots never checked (coverage 64.7%), while rotation covers 100%. Similarly, 32 independent 1/32 draws cover only 63.8%. **[calc]**
- The guarantee holds only for lots that exist in the week their group comes up. Lots created or sold mid-run can escape completely. Count and print the lots that were never compared.
- Clustering: the same lot in different weeks is probably strongly correlated. The rotation never samples a lot twice in a mode, so it avoids that loss. Three full weeks sample the same lots three times, so its larger case count (about 29,300) overstates its information, while 10 of 13 weeks stay unobserved.
- Cluster correlation also helps detection: a wrong cache entry is usually shared by many lots (same origin, destination, carrier, size), so a single bad entry tends to affect many comparisons. Group by lot, not by cache key: if all users of one cache entry fell into one group, that entry would be checked in only one week.
- If both modes use the same group in the same week, a mode-independent defect still has only a 1/13 chance. Offsetting the second mode by about 6 groups raises this to 2/13 at no cost.

**Cost [calc]**
- The test does not fall to a thirteenth. Outside the reference it spends 4,468 − 4,076 = 392 s, of which 88 s is the cached path. Only the 4,076 s shrinks.

| Option | Reference time | Whole test | Speed-up |
|---|---:|---:|---:|
| 1/13 rotation | 314 s | about 706 s | 6.3x |
| 5% of calls | 204 s | about 596 s | 7.5x |
| 2/13 | 627 s | about 1,019 s | 4.4x |
| 3 of 13 weeks | 941 s | about 1,333 s | 3.4x |

- These totals assume the 392 s stays and that reference time is proportional to the number of lots compared. Any setup shared per week in the reference would break that proportionality. The three-week total is an upper figure if the other ten weeks also skip the cached path.
- After sampling, the remaining 304 s that is neither reference nor cached path becomes the largest block and is worth profiling.

### Gaps
- The real correlation between lots, and the number of selector calls per lot-week, are unknown, so effective sample sizes cannot be given. Seeded defects (section 5) are a better measure than these formulas.

## 4. What does the testing literature say about partitioning, spreading and boundary cases?

### Takeaway
Partitioning by itself adds little over random testing. It pays when partitions are drawn narrowly around expected faults, and an equal sampling rate in every partition is the only allocation that is never worse than random. This supports a uniform rotation plus a small, always-checked set of risky cases.

### Cited Findings
- Duran & Ntafos (1984) and Hamlet & Taylor (1990) observed in simulations only a marginal difference between partition and random testing; random can be more cost-effective when partitioning is expensive. — [Chan, Chen & Tse 1997](https://i.cs.hku.hk/~tse/Papers/1990s/fteffTR.pdf) (secondary account of Duran & Ntafos)
- Hamlet & Taylor: partition testing is more valuable when partitions are narrowly based on expected failures and failures are reasonably likely; for gaining confidence from passing tests it has little value as usually practised. — [Hamlet & Taylor 1990](https://gwern.net/doc/cs/algorithm/1990-hamlet.pdf)
- Weyuker & Jeng (1991) gave the first formal analysis: with equal-size subdomains and equal numbers of tests, partition testing is at least as good as random. They also noted that truly homogeneous subdomains are extremely unusual. — [Chen, Tse & Yu 2001](https://i.cs.hku.hk/~tse/Papers/2000s/typssTR.pdf) (secondary account)
- Böhme & Paul: there is a bound on the extra cost per test beyond which random testing beats systematic testing on average; a hybrid that starts random and then turns systematic performed similarly to or better than the best of both. — [Böhme & Paul 2015](https://mboehme.github.io/paper/TSE15.pdf)
- Adaptive random testing spreads tests evenly because failures cluster; favourable conditions include a small failure rate. — [Survey on Adaptive Random Testing](https://arxiv.org/pdf/2007.03885)
- Counter-evidence: Arcuri & Briand (ISSTA 2011) argue that its benefit is slight for a fixed-size test set and that its computing cost matters. — [Simula publication page](https://www.simula.no/research/adaptive-random-testing-illusion-effectiveness) (abstract level only)
- Combinatorial testing: NIST studies (1999–2004) found that most failures involve one or two factors, progressively fewer three or more, and all or nearly all at most six. If all failures involve t or fewer factors, testing all t-way combinations is in some sense equivalent to exhaustive testing; NIST notes there is still no guarantee. — [NIST, interactions involved in software failures](https://csrc.nist.gov/projects/automated-combinatorial-testing-for-software/combinatorial-methods-in-testing/interactions-involved-in-software-failures)
- Random differential testing finds what hand-written suites miss: Csmith reported more than 325 previously unknown compiler bugs in three years, yet 10,000 random programs raised line coverage of GCC and LLVM by under 0.5 percentage points. — [Yang et al., PLDI 2011](https://users.cs.utah.edu/~regehr/papers/pldi11-preprint.pdf)

### Inferences
- The hash rotation is proportional sampling over any attribute independent of the hash (destination, carrier, size), so it inherits "never worse than random" approximately. It does not guarantee that a rare class appears in the sample. A class with 5 lot-weeks is missed entirely with probability (12/13)^5 = 67%. **[calc]**
- A practical hybrid: (a) the uniform rotation, plus (b) an always-checked set covering at least one lot per combination of the factors that change the code path, and the boundaries. Likely factors, to be confirmed against the code: mode, carrier, size class, same-region versus cross-region, no route, capacity just full, cheapest-quote ties, first week of a lot, first week after a price, route or rule change.
- (b) deliberately breaks proportionality, which is safe only because it is *added to* the uniform sample instead of replacing part of it.
- Since each sampled lot is still compared over all destinations, carriers and sizes, the pairwise coverage of those three is already complete per lot. What sampling thins out is lot attributes × week.

### Gaps
- The original texts of Duran & Ntafos (1984), Weyuker & Jeng (1991) and McKeeman (1998) were not retrieved; the first two are reported through later papers, and no claim here rests on McKeeman.
- NIST's exact percentages per number of factors are shown as a graph on that page and were not extracted.

## 5. Which alternatives cut the cost without sampling, and how can a reduced test be shown to be good enough?

### Takeaway
The strongest additions are checks aimed at *invalidation* (where cache bugs enter), small worlds that force every branch, and seeded-bug runs that measure what the reduced test still catches. Sharing work inside the reference is possible, but it weakens the reference's independence.

### Cited Findings

**Check invalidation, not only values**
- Meta found it impractical to log every cache change, since fills number over 10 trillion a day, and instead traces only the short window after a write in which invalidation and fill can race, where the bugs are introduced. One such bug then took under 30 minutes to locate instead of weeks. — [Cache made consistent](https://engineering.fb.com/2022/06/08/core-infra/cache-made-consistent/)
- PostgreSQL's forced invalidation (section 1) and LLVM's check of "analysis preserved" claims (section 1) are two working examples of testing the invalidation logic directly. — [PostgreSQL docs](https://www.postgresql.org/docs/current/runtime-config-developer.html), [LLVM source](https://github.com/llvm/llvm-project/blob/main/llvm/lib/Passes/StandardInstrumentations.cpp)
- Salsa's assertion targets the most typical cause: a query that read state the cache does not track. — [salsa backdate.rs](https://github.com/salsa-rs/salsa/blob/master/src/function/backdate.rs)

**Metamorphic relations and transformed queries**
- Metamorphic testing checks relations between several runs, so it needs no slow reference for the exact answer. — [Li et al. 2024, review of metamorphic relation generation](https://arxiv.org/pdf/2406.05397)
- NoREC rewrites a database query into a form the optimizer cannot optimize and compares the results: 159 previously unknown bugs in PostgreSQL, MariaDB, SQLite and CockroachDB, 51 of them optimization bugs. — [Rigger & Su 2020](https://arxiv.org/abs/2007.08292)

**Smaller worlds, varied constants, property-based tests**
- CockroachDB randomizes internal constants in test builds (build probability 0.8, value probability 0.75, boolean probability 0.5) on the rule that changing them must not change any result, to expose bugs at boundary conditions. It logs the seed for reproduction. — [metamorphic/constants.go](https://github.com/cockroachdb/cockroach/blob/master/pkg/util/metamorphic/constants.go)
- `proptest-state-machine` (Rust) generates sequences of state changes, compares the system with a reference model and shrinks failures to a minimal sequence. — [proptest book](https://github.com/proptest-rs/proptest/blob/main/book/src/proptest/state-machine.md)

**Proving that the reduced test still catches bugs**
- Just et al. (FSE 2014), 357 real faults and 230,000 mutants: mutant detection correlates with real-fault detection independently of coverage; 73% of real faults are coupled to common mutants, and 17%, mostly algorithmic changes or code deletion, to no mutant at all. — [Just et al. 2014](https://homes.cs.washington.edu/~rjust/publ/mutants_real_faults_fse_2014.pdf)
- SQLite mutates each branch in its compiled code and requires the suite to notice. It must exempt branches that only make code faster, since removing them changes no output. — [How SQLite Is Tested, section 7.6](https://www.sqlite.org/testing.html)
- Google limits mutation cost by mutating only changed, covered lines, at most one mutant per line. — [Petrović & Ivanković 2018](https://research.google.com/pubs/archive/46584.pdf)
- `cargo-mutants` (Rust) can restrict to a diff (`--in-diff`) and run a share of mutants (`--shard 1/100` runs 1%). — [in-diff](https://mutants.rs/in-diff.html), [shards](https://mutants.rs/shards.html)

**Evidence that a reduced gate plus a full fallback works**
- Facebook's learned test selection halved infrastructure cost while still reporting over 95% of individual test failures and over 99.9% of faulty changes. — [Machalica et al. 2018](https://arxiv.org/abs/1810.05286)

### Inferences (for this case)
- **Sharing work inside the reference:** results that do not depend on the cache under test, such as a route search per origin and week, could be computed once and reused by all lots. The risk is a common-mode error: if the shared part is the code that the cache also uses, both sides are wrong together. Share only what has its own test, and keep the full unshared version for occasional runs.
- **Check the key, not the value:** record every input the uncached quote reads and assert that each is in the cache key or triggers invalidation. This targets the "missing key field" bug at a cost near the cached path. It needs a manual list or instrumented accessors, so it can itself be incomplete.
- **Forced invalidation:** run the simulation once normally and once with the cache cleared before every use *for a small world*, then compare the final state hash. This covers side effects that a per-quote comparison does not see.
- **Candidate relations, to be checked against the rules:** quotes do not depend on the order in which lots are asked; asking twice in the same week gives the same answer; an unrelated change elsewhere leaves a quote unchanged; clearing the cache mid-week changes nothing.
- **Seeded bugs to run through both the full and the reduced test:** (1) drop one field from the cache key, once for each field; (2) skip invalidation for one event type; (3) keep last week's entry for one route; (4) off-by-one at a size or capacity threshold; (5) swap the tie-break; (6) apply one mode's rule in the other. Report which are caught and in which week. Mutants that only change speed (always miss) must be excluded, as SQLite does.
- If the rotation misses a seeded bug that the full test catches, add that case to the always-checked set rather than raising the rate for everything.

### Comparison of the three options

| | 13-group rotation | 5% of selector calls | Three full weeks |
|---|---|---|---|
| Whole-test time [calc] | about 706 s | about 596 s | about 1,333 s |
| Every week observed | Yes | Yes, likely | No, 10 of 13 unseen |
| Every lot observed | Yes, if it exists in its week | No | Yes, if it exists in those weeks |
| Full comparison of one lot's choices | Yes | No, calls are split | Yes |
| Reproducible | Yes | Only with a fixed seed or hash | Yes |
| Main blind spot | Short defect in few lots | Rare persistent defect | Anything outside the three weeks |

**Reading of the evidence (inference):** the rotation is the best of the three. The literature and the rustc history support five additions: mix the hash of the lot identity; offset the two modes; always check a small boundary set; print the number of lots never compared; and keep the exhaustive version on a defined schedule and whenever the cache, its key or its invalidation code changes.

### Gaps
- No source was found that measures detection loss for a rotation like this on a simulation cache. The seeded-bug run above is the way to get that number.
- No source gives a recommended interval for the exhaustive run. SQLite's "before every release" is the only concrete policy found.
