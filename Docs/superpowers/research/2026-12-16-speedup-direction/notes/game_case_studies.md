# Game & large-simulation performance case studies (for a 10x target on a deterministic turn-based economy sim)

Source-quality legend used below:
- **[P-read]** primary source, page fetched and read in this session.
- **[P-snippet]** primary source, but only the search-result snippet was seen (page not opened or failed to load). Treat numbers as less certain.
- **[C]** community / secondary source (forum users, wiki, press). Not developer-confirmed.

Result-preservation flags used below:
- **EXACT** = technique does not change simulation results if implemented correctly.
- **CHANGES** = technique changes simulation timing or outcomes (not allowed in the current phase).
- **EXACT-IF** = exact only under a stated condition.

---

## 1. Factorio: concrete techniques and gains

### Takeaway
Factorio's largest single wins were algorithmic/data-representation changes inside one subsystem (belts: 50-100x on item movement; roboport lookup O(N) -> O(log N); idle roboports 40x), while micro-optimisations (prefetch, struct shrinking) gave 2-13% each. Whole-game gains per release were about 2-2.4x, and every change was gated by CRC-based determinism tests.

### Cited Findings
- **Belts (FFF #176, 2017-02-03) [P-read].** Adjacent belts merged into "transport lines" sharing one item array; items stored as gaps between neighbours rather than absolute positions, so moving a line updates ~2 integers instead of every item; cached index of last positive gap gives amortised O(1). Reported: item movement ~50-100x faster; expected overall gain after all belt work ~5-10x for belts; factories went from 25 UPS to 35-40 UPS from this alone. EXACT (representation change, same rules). — [FFF #176](https://factorio.com/blog/post/fff-176)
- **Prefetching and memory layout (FFF #204, 2017-08-18) [P-read].** Software prefetch of the next entity in linked-list update loops: 9-13% on most saves, ~5% on a belt-heavy map. Moving rarely-used data out of entities touched many files and gave no measurable change. Shrinking crafting-machine animation state: ~+2% overall. Method: average update time over 3,600 ticks, 20 repeated runs per configuration, multiple maps, boxplots; stated principle "never guess about performance - always verify." EXACT. — [FFF #204](https://factorio.com/blog/post/fff-204)
- **Electric network (FFF #209, 2017-09-21) [P-read].** Connector data regrouped by prototype so prototype-wide values are read once per group; transfers "more than twice as fast as in 0.15". Smoke objects shrunk from 256 to 32 bytes, stored contiguously per chunk and only updated every 120 ticks. Whole-game: a large save ran 2.4x faster in 0.16 than 0.15, meeting a stated "2 times faster" goal. EXACT for the electric change. — [FFF #209](https://factorio.com/blog/post/fff-209)
- **Roboport/robot task dispatch (FFF #415, 2024-06-14) [P-read].** "Is this task inside the network" went from O(N) over 36,815 roboports, to O(N) over ~900 merged rectangles, to O(log N) by sorting + binary search. Tasks remain processed in small batches per update (time-slicing); the per-update batch count was then raised for 2.0. The batch-count change is CHANGES (timing of when jobs get picked up); the lookup change itself is EXACT. — [FFF #415](https://factorio.com/blog/post/fff-415)
- **Optimizations 2.0 (FFF #421, 2024-07-26) [P-read].**
  - Idle roboports switched off and woken only when needed: ~1 ms -> 0.025 ms per tick (40x on that subsystem). EXACT (sleep/wake of entities with no work).
  - Radars: per-chunk "keep revealed" counter + buckets, one bucket per tick: 3.6% whole-game on one save. Time-sliced.
  - Removing ~15,000 always-updating lamp control behaviours via a design change ("always on"): ~1.2 ms per tick. CHANGES (new feature replaces the need for work).
  - Parallel belt readers/combinators: 9.5% on a playtest save; a synthetic save with 77k combinators went 131 s -> ~8.2 s (14.9x) — safe because readers only read and their outputs are not consumed by other readers. EXACT.
  - Robots store a movement intention and skip most updates (max 20 ticks moving / 60 ticks stationary without update): ~15% on the office save, 10-25% on robot-heavy saves.
  - Multithreading the electric network **failed**: update is memory-bandwidth bound; 0.5 ms -> 0.39 ms while CPU use went 0.5% -> 15%, no overall gain. Also networks sharing an entity create ordering dependencies.
  - A combinator that used a global RNG could not be parallelised. — [FFF #421](https://factorio.com/blog/post/fff-421)
- **Determinism bug from core-count-dependent work (FFF #415) [P-read].** Forced chunk generation spread across "all available cores" combined with a mod made results depend on core count and caused desyncs; fixed in 2.0. — [FFF #415](https://factorio.com/blog/post/fff-415)

### Inferences
- The pattern across posts: 40-100x inside one subsystem from "stop doing work for things that did not change / are idle" and from better representations; single-digit to low-teens percent from cache/micro work; ~2-2.4x whole-game per major release. A 10x whole-program gain therefore needs the hot path to be dominated by removable algorithmic waste, not by irreducible per-entity arithmetic.
- Factorio's failed electric-network threading is a warning that memory-bound loops do not parallelise; now that the project targets native desktop (wasm dropped) threads are available, but this result supports prioritising data layout and work avoidance over threads.

### Gaps
- FFF posts on pathfinding and on the 0.17-era multithreading attempts were not opened; no numbers recorded here.
- FFF #176's "5-10x overall" is the authors' expectation at the time of writing, not a measured final result.

---

## 2. Other simulation / management / grand-strategy titles

### Takeaway
Developer-documented wins cluster around five techniques: frequency tiers for tick tasks, dirty-flag/dependency-ordered recalculation, "skip if nothing changed", entity aggregation (merging pops), and background jobs joined at fixed dates. Hard numbers are scarce outside Factorio and Captain of Industry; several titles named in the brief have no usable primary performance write-up that I could find.

### Cited Findings

**Victoria 3 (Paradox) — Dev Diary #76 "Performance", 2022-02-23 [P-read]**
- One tick = 6 in-game hours; tick tasks are classed yearly/monthly/weekly/daily/"tickly", each with a frequency and declared dependencies on other tasks. A weekly tick also runs all daily and regular tasks, so weekly ticks are the slowest. — [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- Most expensive task: `UpdateEmployment`, cost scales with the number of pop *objects* (not population). Split into a parallel pre-step and a serial part, with a sort between them so parallel order cannot cause multiplayer desync. — [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- Modifier nodes: dirty-flagging, recalculating only dependent nodes, batched so each batch depends only on earlier batches (then parallelised) — named as a main contributor to early-2022 gains. EXACT. — [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- More aggressive pop merging (tunable thresholds) to cut object count. CHANGES (aggregation alters the entity set). — [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- Switching allocator to mimalloc: ~4% faster on a late-game year. EXACT. — [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- Process: Optick profiler for tick captures (Superluminal/VTune for function-level), nightly automated runs with yearly timing averages used to compare versions. — [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- Late-game cause per later diary: migration "regularly splitting Pops up", raising pop count and worsening performance over time [P-snippet]. — [V3 DD #105 thread](https://forum.paradoxplaza.com/forum/threads/victoria-3-dev-diary-105-migration-in-1-6.1624226/page-6)

**Stellaris (Paradox)**
- Dev Diary #170: pops are the main time sink "by endgame we have SO MANY of them"; jobs distribution, previously redone every day, was changed to on-demand only [P-snippet; page failed to load]. On-demand recalculation is EXACT-IF every event that can change the result marks it dirty. — [Stellaris DD #170](https://admin-forum.paradoxplaza.com/forum/developer-diary/stellaris-dev-diary-170-performance-and-other-technical-issues.1335134)
- Dev Diary #192: growth-rule experiments cut end-date pop count to about half "with the expected performance improvements" [P-snippet]. CHANGES (rules changed to reduce N). — [Stellaris DD #192](https://forum.paradoxplaza.com/forum/threads/stellaris-dev-diary-192-perfectly-balanced-as-all-things-should-be.1443169/)
- Dev Diary #370 (4.0): pops grouped into Pop Groups by species/strata/ethics/faction producing Workforce; described as "crucial for backend performance improvements, reducing the number of calculations the game needs to make each month" [P-snippet]. CHANGES (model redesign). — [Stellaris DD #370](https://forum.paradoxplaza.com/forum/threads/stellaris-dev-diary-370-4-0-changes-part-4.1728047)

**OpenTTD — cargo distribution link graph [P-read, official docs]**
- Link-graph jobs run a CPU-heavy multi-commodity-flow algorithm in a separate thread "where possible". "A link graph recalculation time of X days means that each link graph job has X days to run before it is joined"; if it has not finished by then "the game will hang" until it does. Flow stats are not updated until the job is joined, so a longer window means slower reaction. Mitigations offered: longer recalculation time, lower accuracy. — [OpenTTD docs/linkgraph.md](https://raw.githubusercontent.com/OpenTTD/OpenTTD/master/docs/linkgraph.md)
- Scheduler spawns and joins components at fixed ticks to distribute link graphs' turns over available dates (2010 forum post by the cargodist author) [P-snippet]. — [tt-forums cargodist thread](https://www.tt-forums.net/viewtopic.php?p=773593)
- Current source has a pause mode for "link graph schedule lagging" and a perf counter for time waiting on link-graph jobs [P-snippet]. — [linkgraphschedule.cpp](https://docs.openttd.org/source/d9/d20/linkgraphschedule_8cpp_source)
- Classification: this design fixes the *application date* of the result independent of how long the computation took, so results do not depend on machine speed. It is EXACT only relative to a game whose rules already say "result applies X days after snapshot"; retrofitting it onto a sim that currently applies results in the same turn is CHANGES.

**Captain of Industry — Captain's Diary #37 (v0.5.4 era) [P-read]**
- Biggest simulation slowdown: memory jumps between objects. Ports rewritten so entities cache direct references: sending products across 4 ports went from 14 memory jumps to 5. — [CD #37](https://coigame.com/Blog/cd-37)
- Idle machines no longer re-search for a recipe if no input/output quantity changed since the last failed attempt: ~7x better minimum update time in a 1,500-idle-machine benchmark. EXACT. — [CD #37](https://coigame.com/Blog/cd-37)
- Cached flags on objects instead of manager lookups: extra 10-20%. — [CD #37](https://coigame.com/Blog/cd-37)
- Vehicle job search: buffers scanned once for all vehicles rather than once per vehicle; "finding jobs for 10 trucks takes about as long as for one". — [CD #37](https://coigame.com/Blog/cd-37)
- Developers' noted trade-off: cached references mean multiple sources of truth and more error-prone code; automated tests were important during the rewrite. — [CD #37](https://coigame.com/Blog/cd-37)
- Benchmarks were synthetic fixed-size scenes (4,000 ports; 1,500 busy machines; 1,500 idle machines). — [CD #37](https://coigame.com/Blog/cd-37)
- Later: vehicle update 1.4 ms -> 0.4 ms; one patch "simulation is 30-50% faster"; v0.8.3 roadmap 10-25% on large saves [P-snippet]. — [CD #52](https://dl.coigame.com/Blog/cd-52), [COI Roadmap](https://coigame.com/Roadmap)

**RimWorld 1.6 [P-snippet, public changelog copy; modder primer is C]**
- "We rewrote many systems to spread out their workload. The pathfinding system is now fully multithreaded and batched." — [RimWorld 1.6 public changelog](https://docs.google.com/document/d/e/2PACX-1vRCjqVtPQDFGu4POiKTUd_8o3U2Asdhx99SOvcgU66ABdYtk3Cgndd53yJ6BC4tZX530pp_m6lf4Z9P/pub)
- A "Variable Tick Rate" scheme adds a `TickInterval` method alongside per-tick `Tick` [C, modder document]. Variable tick rate is CHANGES unless the interval update is mathematically identical to N single ticks. — [modder primer](https://docs.google.com/document/d/1b7tgCQL6XQ5yZXdnwD_sdxd5p6ctynlQUdDaYqpnfro/export?format=pdf)

**Dwarf Fortress [C only]**
- Community wiki: unit turns are >60% of processing time in larger forts, of which <10% is pathfinding. — [DF wiki: Lag](https://dwarffortresswiki.org/index.php/Lag)

**Cities: Skylines II [press/secondary; primary diaries not opened]**
- Dev diary summaries say CPU problems appear as cities grow and are tied to pathfinding frequency and cost [P-snippet via press]. — [PCGamesN on the performance blog](https://www.pcgamesn.com/cities-skylines-2/performance-blog)

**X4: Foundations [C / patch notes only]**
- A developer comment on Steam links performance to economy stalls: many traders stuck in a "searching for trades" script hurts performance [P-snippet]. — [Steam workshop discussion](https://steamcommunity.com/workshop/filedetails/discussion/3255964595/4344365857083641320)

**Europa Universalis V [C]**
- Players report a multi-second hitch on the last day of each month; a reviewer notes extra lag at each month start "when there are more things to calculate". This is the same shape as the project's quarter-start spike. — [Steam discussion](https://steamcommunity.com/app/3450310/discussions/0/562545439722715184/)

### Inferences
- The project's 25 s quarter-start turn is the standard "all periodic tasks land on one tick" shape (V3's weekly tick, EU5's month tick). Shipping games address it either by making the periodic work cheaper (dirty flags, on-demand recalculation — EXACT) or by spreading/deferring it (OpenTTD jobs, Factorio buckets — CHANGES timing unless the rules already define a delay). In a "results must not change" phase only the first family is available.
- Captain of Industry's vehicle-job case (scan once for all agents instead of once per agent) and its "don't retry a failed search until inputs change" are the closest analogues to a market/contract-matching economy and both were exact and large (7x, ~10x on that step).
- Aggregation (V3 pop merging, Stellaris pop groups) is the most powerful lever Paradox found for economy sims but is a rules change; it belongs to a later phase.

### Gaps
- No usable primary performance write-ups found for: Anno, Songs of Syx, Simutrans, Offworld Trading Company, Workers & Resources, X4 (economy internals), EU4/HOI4/CK3 tick spreading. Searches returned only community posts or nothing relevant.
- Stellaris DD #170 and #370 pages failed to load (site error); figures such as a "14-30% speedup" attributed to DD #170 are from a forum commenter and are not confirmed.
- RimWorld and Dwarf Fortress: no developer-published numbers found.
- Cities: Skylines II "City Corner" diaries were not opened; no simulation-speed numbers.

---

## 3. Which techniques preserve exact results

### Takeaway
Work-avoidance (dirty flags, on-demand recompute, skip-when-unchanged, sleep/wake), better data structures/indices, and memory layout are exact; staggering, time-slicing, reduced update frequency, aggregation, and approximation change results unless the game rules already define the delay.

### Cited Findings
| Technique | Example | Result class | Source |
|---|---|---|---|
| Representation change (gaps instead of positions) | Factorio belts, 50-100x | EXACT | [FFF #176](https://factorio.com/blog/post/fff-176) |
| Spatial/sorted index replacing linear scan | Factorio roboports O(N)->O(log N) | EXACT | [FFF #415](https://factorio.com/blog/post/fff-415) |
| Sleep/wake idle entities | Factorio roboports 1 ms -> 0.025 ms | EXACT | [FFF #421](https://factorio.com/blog/post/fff-421) |
| Skip retry when inputs unchanged | Captain of Industry idle machines ~7x | EXACT | [CD #37](https://coigame.com/Blog/cd-37) |
| Dirty-flag + dependency-ordered recompute | Victoria 3 modifier nodes | EXACT | [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance) |
| On-demand instead of every-tick recompute | Stellaris jobs distribution | EXACT-IF all invalidating events are tracked | [Stellaris DD #170](https://admin-forum.paradoxplaza.com/forum/developer-diary/stellaris-dev-diary-170-performance-and-other-technical-issues.1335134) |
| Batch "scan once for all agents" | Captain of Industry truck jobs | EXACT-IF tie-breaking/order is kept identical (the developers also used it to change prioritisation) | [CD #37](https://coigame.com/Blog/cd-37) |
| Data layout, prefetch, allocator | Factorio 9-13%; V3 mimalloc ~4% | EXACT | [FFF #204](https://factorio.com/blog/post/fff-204), [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance) |
| Parallel read-only phase + deterministic merge/sort | V3 employment; Factorio belt readers | EXACT-IF merge order is fixed | [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance), [FFF #421](https://factorio.com/blog/post/fff-421) |
| Time-slicing across ticks / buckets | Factorio radar buckets, task batches | CHANGES timing | [FFF #421](https://factorio.com/blog/post/fff-421), [FFF #415](https://factorio.com/blog/post/fff-415) |
| Background job joined at a fixed later date | OpenTTD link graph | CHANGES unless rules already specify the delay | [OpenTTD linkgraph.md](https://raw.githubusercontent.com/OpenTTD/OpenTTD/master/docs/linkgraph.md) |
| Lower update frequency / intention-based skipping | Factorio robots, RimWorld variable tick | CHANGES (unless closed-form equivalent) | [FFF #421](https://factorio.com/blog/post/fff-421) |
| Aggregating entities | V3 pop merge, Stellaris pop groups | CHANGES | [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance), [Stellaris DD #370](https://forum.paradoxplaza.com/forum/threads/stellaris-dev-diary-370-4-0-changes-part-4.1728047) |
| Lower accuracy of solver | OpenTTD accuracy setting | CHANGES | [OpenTTD linkgraph.md](https://raw.githubusercontent.com/OpenTTD/OpenTTD/master/docs/linkgraph.md) |

- Hidden determinism hazards reported by developers: parallel execution order (V3 sorts between parallel and serial parts); work split by available core count (Factorio chunk generation desync); global RNG shared by parallelised entities (Factorio selector combinator). — [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance), [FFF #415](https://factorio.com/blog/post/fff-415), [FFF #421](https://factorio.com/blog/post/fff-421)
- A community commenter on the Stellaris diary notes caching can give different results on different machines if cache refresh happens at different times [C]. — [Stellaris DD #170 thread](https://admin-forum.paradoxplaza.com/forum/developer-diary/stellaris-dev-diary-170-performance-and-other-technical-issues.1335134/page-5)

### Inferences
- For a deterministic Rust engine whose simulation stays on one thread (native desktop target), the realistic exactness risks during optimisation are (a) iteration-order changes when replacing containers or batching, (b) RNG draw order, (c) caches that are not invalidated on every relevant event, and (d) floating-point reassociation if sums are reordered. All four are detectable by per-turn state hashes.

### Gaps
- No source quantified how often "exact" caching refactors introduced bugs; Captain of Industry only says they are "more error-prone".

---

## 4. Documented 10x+ stories and the algorithmic vs micro split

### Takeaway
Documented 10x+ gains come from removing algorithmic waste in a dominant hot spot (quadratic scans, repeated work); sustained micro-optimisation campaigns deliver roughly 2-3x over years. The first one or two profile-fix rounds usually capture most of the gain.

### Cited Findings
- **GTA Online loading (t0st, 2021-02-28) [P-read].** ~6 min load. Two causes found by stack sampling without symbols: `sscanf` calling `strlen` on a ~10 MB JSON for every token, and a linear-scan dedup on insert of ~63k entries (~1.98 billion comparisons, all items unique). Results: dedup fix alone 4m30s; parser fix alone 2m50s; both 1m50s (~69.4% reduction, ~3.3x). Two fixes, one profiling round. Rockstar shipped an official fix on 2021-03-16. — [nee.lv](https://nee.lv/2021/02/28/How-I-cut-GTA-Online-loading-times-by-70/)
- **rustc (Nethercote, 2020-09-08 retrospective) [P-read].** Estimates the compiler is "at least 2-3x faster than it was a few years ago in many cases"; ~171 PRs described across ten posts. Most work was "bottom-up micro-optimizations"; "It's rare that a single micro-optimization is a big deal, but dozens and dozens of them are". Only two changes are called architectural (pipelined compilation, LLVM bitcode elision). Early on the compiler was "basically a stress test for the allocator and the hash table implementation", so low-hanging fruit was plentiful; profiles later became flat. — [Nethercote 2020](https://blog.mozilla.org/nnethercote/2020/09/08/how-to-speed-up-the-rust-compiler-one-last-time/)
- rustc: a hash-function change alone sped most workloads 3-6% (2016) [P-snippet]. — [Nethercote 2016](https://blog.mozilla.org/nnethercote/2016/11/23/how-to-speed-up-the-rust-compiler-some-more/)
- **Factorio subsystem examples [P-read]:** belts 50-100x (representation), idle roboports 40x (work avoidance), combinators 14.9x on a synthetic save (parallelism), versus prefetch 9-13% and struct shrink ~2%. — [FFF #176](https://factorio.com/blog/post/fff-176), [FFF #421](https://factorio.com/blog/post/fff-421), [FFF #204](https://factorio.com/blog/post/fff-204)
- **Captain of Industry:** ~7x on idle machines from one skip-if-unchanged rule; an additional 10-20% from cached flags. — [CD #37](https://coigame.com/Blog/cd-37)

### Inferences
- Rough split implied by these cases: algorithmic/work-avoidance fixes = 3x to 100x on the affected component each; micro/layout fixes = 2-20% each, compounding to ~2-3x only after dozens of changes. A 10x whole-program target is plausible only if profiling shows a few components with super-linear or redundant work dominating.
- Applied to the stated numbers (my arithmetic from the brief, not a source): 4 quarter turns x 25 s = 100 s and 48 ordinary turns x 1.5 s = 72 s, about 172 s of the ~180 s year. Quarter-start work is ~55-58% of the year. Eliminating the entire quarter-start excess would still leave ~78 s (about 2.3x). Reaching 18 s requires roughly 10x on quarter turns (25 s -> ~2.5 s) **and** ~5x on ordinary turns (1.5 s -> ~0.3 s), or a larger cut on one side. A 17x gap between quarter and ordinary turns in an otherwise identical world is itself strong evidence of super-linear or redundant work on the quarter path, which is the kind of problem the 10x+ stories above fixed. The ordinary-turn 5x is the less certain half.
- Typical trajectory in the sources: 1-3 profile-fix rounds deliver the order-of-magnitude part (GTA: one round, two fixes); afterwards the profile flattens and each round yields single-digit percent (rustc).

### Gaps
- ripgrep and the "Accidentally Quadratic" blog were not retrieved; no figures from them are included. (The search tool's suggestion that the GTA post was by Nelson Elhage is wrong; the post is on nee.lv by "t0st".)
- No source gives a measured percentage split of algorithmic vs micro gains for a whole simulation game; the split above is inferred from individual items.

---

## 5. Engineering process: profiling, benchmarks, determinism protection

### Takeaway
The teams that optimised safely had three things: a fixed set of benchmark saves measured repeatedly, low-noise metrics in CI (instruction counts rather than wall time), and state-hash (CRC) comparisons against stored golden values on every commit.

### Cited Findings
- **Factorio golden CRCs (FFF #60, 2014-11-14) [P-read].** Integration tests build a small map, run updates, and compare a CRC against presaved CRC values after (and sometimes during) each test; values are regenerated only when game logic intentionally changes. Unit tests cover e.g. floating-point consistency across architectures. — [FFF #60](https://factorio.com/blog/post/fff-60)
- **Factorio replay CRC (FFF #47) [P-snippet].** A mode computes a map CRC every tick; a replay is checked against the live run and a mismatch raises a desync exception. — [FFF #47](https://direct.factorio.com/blog/post/fff-47)
- **Factorio "heavy mode" [P-snippet].** Saves and reloads the game every tick and compares a CRC before/after; very slow but "critical" for determinism; run automatically on dedicated machines after each commit; the heavy suite takes ~530 s on a 10-core dev machine. — [FFF #315](https://cf-www.factorio.com/blog/post/fff-315), [Factorio wiki: Desync](https://wiki.factorio.com/Desync)
- **Factorio measurement method [P-read].** Average update time over 3,600 ticks, 20 runs per configuration, several maps, boxplots. — [FFF #204](https://factorio.com/blog/post/fff-204)
- **Victoria 3 [P-read].** Nightly automated runs; yearly tick-time averages compared between versions; Optick for tick-task captures; task graph with declared dependencies viewable via console. — [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- **rustc [P-read].** `rustc-perf` suite used almost exclusively; instruction counts vary ~±0.1% vs ~±3% for wall time, so they are preferred for CI regression detection; profilers ranked by usefulness: Cachegrind/Callgrind instruction counts, DHAT allocation profiles, ad hoc counters, memory (DHAT/Massif), memcpy counts, then perf cycles. Deterministic batch programs are noted as easier to profile. Readers valued write-ups of failed attempts. — [Nethercote 2020](https://blog.mozilla.org/nnethercote/2020/09/08/how-to-speed-up-the-rust-compiler-one-last-time/)
- **Rust CI benchmarking tools [P-snippet, vendor docs].** Cloud CI virtualisation adds noise Criterion's statistics cannot fully remove; iai-callgrind (Callgrind-based instruction counts) is recommended for CI and Criterion for local wall-clock work; CodSpeed runs benchmarks in CI, flags regressions on PRs, and offers criterion/divan compatibility layers. — [CodSpeed Rust docs](https://codspeed.io/docs/benchmarks/rust/criterion), [iai-callgrind](https://lib.rs/crates/iai-callgrind)
- **Captain of Industry [P-read].** Synthetic fixed-count benchmark scenes per subsystem; automated tests called out as important during cache-introducing rewrites. — [CD #37](https://coigame.com/Blog/cd-37)

### Inferences
- A minimal equivalent for this engine: (1) a canonical full-scale seed/save; (2) a per-turn state hash for all 52 turns stored as a golden file (regenerated only by explicit rule changes); (3) per-phase timers or instruction counts per turn recorded in CI, with separate budgets for ordinary and quarter-start turns; (4) Callgrind/DHAT locally for finding waste. This mirrors Factorio's presaved-CRC tests plus rustc's instruction-count CI.
- Hashing every turn (not only the final state) localises a divergence to the first turn and phase where it appears, which is what makes aggressive caching refactors affordable. Factorio's per-tick replay CRC is the precedent.
- Per-phase budgets are not described in any source read here as a formal practice; V3's tick-task graph with per-task timings is the nearest documented equivalent.

### Gaps
- No primary source on lockstep-RTS state hashing was retrieved in this session.
- No source read describes explicit numeric "performance budgets per phase"; that item is unverified as an industry practice in these sources.
- Bencher (bencher.dev) was not researched; only CodSpeed and iai-callgrind surfaced.
- Factorio FFF #47/#315/#340 were seen only as snippets.

---

## 6. UX-side techniques for heavy periodic turns (no result change)

### Takeaway
Primary documentation is thin. The clearest documented pattern is OpenTTD's: run the heavy job off the main thread and apply it at a fixed point, blocking (with a visible pause state) only if it is late. No developer write-up on speculative next-turn precomputation was found.

### Cited Findings
- OpenTTD runs link-graph jobs in a separate thread and joins at a fixed date; if not finished "the game will hang"; current source has a dedicated pause mode for a lagging link-graph schedule [P-read docs; P-snippet source]. — [OpenTTD linkgraph.md](https://raw.githubusercontent.com/OpenTTD/OpenTTD/master/docs/linkgraph.md), [linkgraphschedule.cpp](https://docs.openttd.org/source/d9/d20/linkgraphschedule_8cpp_source)
- A patch collection notes that earlier behaviour was to block all user interaction when a job overran [P-snippet]. — [stormcone/OpenTTD-patches](https://github.com/stormcone/OpenTTD-patches)
- Victoria 3 runs simulation on a session thread separate from the UI/main thread, releasing game state to the UI only between tick tasks so the UI never reads half-updated state [P-read]. — [V3 DD #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- Captain of Industry accepted that vehicles render "a few simulation ticks behind" after moving pose computation — a presentation-only lag [P-snippet]. — [CD #52](https://dl.coigame.com/Blog/cd-52)
- Old World has a "Slow AI" option to leave CPU for background tasks [C, forum user]. — [GOG forum](https://gog.com/forum/old_world/any_fix_for_late_game_crawling_turns)

### Inferences
- Scope note (owner decision during this research): the browser/wasm build is dropped; the target is a native desktop release on Steam, Windows first. The relevant pattern is therefore a native background simulation thread, not a Web Worker.
- Running the turn on a dedicated native simulation thread, with the UI/render thread showing progress, changes no results (same code, same order on one thread) and removes UI freeze; this is exactly V3's session-thread / main-thread split. It does not reduce the 25 s; it only makes it tolerable.
- The V3 diary gives the rule that makes this safe: the UI may read game state only at defined points between tick tasks, never mid-task. For a turn-based game the simplest equivalent is that the UI reads an immutable snapshot of the last completed turn while the simulation thread owns the mutable state, and the swap happens once at turn end. Progress reporting should be a separate channel (phase name, counters) that does not touch simulation state.
- Result-safety conditions for a native simulation thread: the simulation still runs on exactly one thread; nothing in the simulation may depend on wall-clock time, thread scheduling, or core count (the Factorio chunk-generation desync is the documented counter-example); player commands are queued and applied only at a fixed point in the turn.
- With native threads available, the deterministic "parallel read-only phase, then sorted serial merge" pattern (V3 employment, Factorio belt readers) becomes an option it was not under single-threaded wasm. Factorio's failed electric-network threading shows it only pays for compute-heavy, not memory-bound, phases, and it adds determinism risk, so it should rank after single-threaded waste removal.
- Speculative next-turn computation is valid only for the part of the turn that does not depend on player input for that turn. If player orders are applied at the start of turn resolution, a speculative run started before the player commits is valid only if the player submits exactly the assumed input (e.g. "no orders"); otherwise it must be discarded. Splitting the turn into a player-independent prefix that can be precomputed would require proving the prefix reads no player-mutable state — a correctness obligation, checkable with the same per-turn hashes. This is my reasoning; no source read here documents it.
- OpenTTD shows the failure mode to design for: if the background result is late, the game must wait (visibly) rather than proceed, otherwise results would depend on machine speed.

### Gaps
- No primary source found describing speculative/pre-emptive next-turn simulation in a shipped turn-based game (Civilization, Old World, Dominions, Shadow Empire searches returned nothing usable).
- Beyond the Victoria 3 diary and OpenTTD docs, no primary source was found on how shipped turn-based games structure a native background simulation thread (snapshot hand-off, progress reporting, cancel).
- Web Worker / wasm offloading was not researched further because the browser build was dropped.
