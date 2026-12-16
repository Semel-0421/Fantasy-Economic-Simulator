# Validation order and delivery realism for the remaining economy build (notes, 2026-12-16)

Local sources read (read-only): Plan 4 execution file (2026-12-14), formula-checks design spec (2026-12-12), aid redesign plan (headings, constraints), seasons stage-1 plan (header, Global Constraints, spike, task headings), saved contest rules (2026-11-04). Local facts given by the caller are marked "(local)". Web sources are cited inline. Fourteen web calls were used; where a figure comes from a search snippet and not the full text, that is said.

## Q1. V&V of agent-based and stock-flow consistent models: does building banks, coinage, metals, debasement, aids and seasons in near parallel make causes hard to separate?

### Takeaway
Yes. The plan is strong on **verification** (accounting identities asserted every turn), which matches SFC practice, but weak on **attribution**: behavioural measurement, baselines and fixtures are taken only on merged trees (B4 for 4b+4m together, M2 for 4a+4b+4m+aid Task 1, M3 for 4c+aid Task 2), so a changed outcome cannot be traced to one mechanism without ablation runs. The literature's answer is staged introduction plus parameter-space exploration and ablation (switch one mechanism off, compare), not merely more invariants.

### Cited Findings
- The standard ABM-economics validation framework groups methods into three families: comparing artificial with real data, calibrating/estimating parameters, and exploring the parameter space; it separates concept validation (model vs. its theory) from empirical validation; it says hypothesis testing in ABMs needs work on stationarity and ergodicity — [Fagiolo, Guerini, Lamperti, Moneta, Roventini 2019, LEM WP 2017/23](https://www.lem.sssup.it/WPLem/2017-23.html); [RePEc record](https://econpapers.repec.org/RePEc:ssa:lemwps:2017/23). It updates the 2007 survey by Windrum, Fagiolo and Moneta (same source).
- The AB-SFC benchmark model (Caiani, Godin, Caverzasi, Gallegati, Kinsella, Stiglitz, JEDC 2016, vol. 69, 375-408) aims to give "rules and tools to build, calibrate, validate" AB-SFC models; it keeps accounting consistent at micro, meso and macro level, every financial stock is an asset of one agent and a liability of another, and every flow is an inflow for one and outflow for another (Copeland's quadruple entry); the companion JMAB platform enforces consistency "from the very bottom layer". Validation proper is separate: checks against empirical regularities plus sensitivity experiments on behavioural parameters — [Caiani et al. 2016, Columbia PDF](https://business.columbia.edu/sites/default/files-efs/imce-uploads/Joseph_Stiglitz/Agent%20based-stock%20flow.pdf); [RePEc](https://econpapers.repec.org/RePEc:eee:dyncon:v:69:y:2016:i:c:p:375-408). (Summary is from search snippets; the step-by-step procedure was not read.)
- The usual ABM validation standard "has so far essentially coincided with the replication of stylized facts"; Grazzini and Richiardi propose simulated-minimum-distance estimation for **ergodic** AB models because the criterion function has no analytical form; Barde estimated 18 free parameters of the Keynes+Schumpeter model on 10 US macro series — [search summary of Delli Gatti & Grazzini; Grazzini & Richiardi working paper](https://www.nuffield.ox.ac.uk/economics/Papers/2014/ABMestimation-ergodicv.18.pdf); [Dosi et al. K+S papers, LEM](https://www.lem.sssup.it/WPLem/files/2008-21.pdf). (Snippet-level.)
- The Keynes+Schumpeter family grew **incrementally**: the base model was later "extended with banks, a central bank and policy experiments", each version reproducing a list of stylised facts — [Dosi et al., LEM WP 2008-21](https://www.lem.sssup.it/WPLem/files/2008-21.pdf); [OFCE WP 2014-19](https://www.ofce.sciences-po.fr/pdf/dtravail/WP2014-19.pdf). (Snippet-level; it shows practice, not an explicit rule.)
- ODD second update (Grimm et al., JASSS 23(2) 7, 31 March 2020) adds a model-rationale element, an evaluation element and "patterns" for judging fitness for purpose, and points readers to code sections — [JASSS](https://jasss.soc.surrey.ac.uk/23/2/7.html); [USGS record](https://pubs.usgs.gov/publication/70209554).
- Local (plan): the long tests assert `assert_conserved`, `assert_ledger_matches_supply`, `assert_hoard_identity`, `assert_metal_identity`, `assert_physical_balance`, `assert_supply_accounts`, full reserve — i.e. SFC-style identities every turn or year. Measurement/user gate for 4b and 4m is done **once, together, in B4**; 4c's baseline is the **merged** M2 tree; fixtures are re-recorded only at M2 and M3; the aid redesign Task 1 is merged into lane B before B2's baseline. Seasons stage 1 is "built as a part of Plan 4". 4b alone "has nothing to tune".
- Local (formula spec): the forecast tool's stage 2 (`compare`, predicted vs actual per seed/year) is the project's own attribution instrument, but F3 is derived for the old minting rule and must change with the k% rule of 4b; F7 already predicts that aid can cut sector revenue 21% for a necessity — i.e. aid alone moves prices strongly, so mixing it with coinage changes confounds price-level readings.

### Inferences
- Verification (identities) is in good shape and follows Caiani/Godley-Lavoie practice; identity checks show the books balance, not that behaviour is right. They will not separate causes.
- The merged measurement points (B4, M2, M3) are where confounding happens: at M2 the price level can move because of banks (4a), coin path (4b), mined coin metal (4m) and aid kinds (aid Task 1) at once. The literature would advise: (1) one mechanism per measured step or (2) keep each mechanism behind a config switch and run the report examples on the merged tree with each switch off in turn (ablation), plus a small one-factor sensitivity sweep on its key parameters. The plan already has a precedent: `money_long.rs` from C2 runs a "sound" set-up with emergency chance 0 — that is an ablation switch; generalise it.
- Cheapest attribution tool already designed: the forecast `compare` stage 2 (prediction per formula vs actual). If F3 is updated to the k% path, a gap at M2 points at which rule departed. It is not scheduled in the remaining list (local); building it is small relative to the confusion it removes.
- Seasons on top of Plan 4 adds a further price-level driver (spoilage, harvest release, grain as stock) to a tree whose money system has never been accepted; by staged-introduction logic it belongs after M3 measurement, not inside it.

### Gaps
- No source found that states a quantified rule ("add one mechanism per validation cycle"); the advice is drawn from practice in the K+S and AB-SFC lineages and from the validation framework, not from an explicit guideline.
- Godley and Lavoie (2007) was not fetched; the SFC accounting principle is cited through Caiani et al.

## Q2. Game balancing practice for systemic economies

### Takeaway
Practitioner sources agree on simulation-driven iterative tuning plus playtests, but I found no authoritative source on one-change-at-a-time or feature flags in game economies; the evidence here is thin and mostly vendor or blog material.

### Cited Findings
- Economy balancing is iterative: tune earn rates, costs and progression until pacing hits target; "no formula gets it right on the first pass"; simulate player profiles over 30 days and check drift — [DEV Community practitioner guide](https://dev.to/hiroshi_takamura_c851fe71/game-economy-balancing-how-to-tune-rewards-costs-and-progression-2ale) (blog, low authority).
- Simulation and playtests catch different problems; playtests surface feel and perceived fairness that simulation does not — [DEV Community, simulate before launch](https://dev.to/roberto_mangiafico_5ed1e7/how-to-simulate-a-game-economy-before-launch-4kp6) (blog).
- GEEvo (2024) scores candidate game economies with a fitness function over many simulation runs — [arXiv 2404.18574](https://arxiv.org/html/2404.18574v1).
- Roblox's official guide on balancing virtual economies exists as a platform reference — [Roblox Creator Docs](https://create.roblox.com/docs/en-us/production/game-design/balance-virtual-economies.md) (not read in full).
- Local: the formula spec's own anti-goal is "a check that blocks balance work because a tunable value looks wrong"; its stage-1 static check (Hawkins–Simon viability) runs in milliseconds and is the cheapest pre-run balance gate the project has.

### Inferences
- For a contest build judged in short sessions, balance work should target what a judge sees in the first minutes (clear feedback, no runaway prices or mass bankruptcies), using seed runs and the static/forecast checks, not 30-year equilibria.
- Feature flags (config switches defaulting off) serve two goals at once: attribution (Q1 ablation) and shipping safety (a mechanism that is not tuned by freeze can ship dormant). Each flag doubles the relevant test set-up, so flag only the whole mechanism, not sub-rules.

### Gaps
- No primary source on one-variable-at-a-time tuning or feature flags in game economies was found.

## Q3. Testing: deterministic replay, golden tests, property-based tests, long soak runs, test selection

### Takeaway
Evidence favours many cheap randomized/property checks over few long runs: most defects that random testing finds are found within a small number of inputs. The plan's move from per-task full suite (85 min to 2 h 47 min, local) to a package gate with a selected test set and milestone full runs is consistent with test-selection practice; the 30-year × 3-seed long files are the costly part.

### Cited Findings
- An empirical study of property-based tests in Python (TOSEM, published Oct 2025) reports that 76% of mutations found were found within the first 20 random inputs — [Crossref record 10.1145/3764068](https://api.crossref.org/works/10.1145%2F3764068); [arXiv 2603.27002](https://arxiv.org/html/2603.27002v1) (figure from the search snippet; the sentence was cut off — verify).
- ICSE 2024 interview study: developers use PBT mainly for components of complex systems, for greater confidence — [Goldstein et al., PBT in Practice](https://cis.upenn.edu/~bcpierce/papers/icse24-pbt-in-practice).
- LLM agents writing property tests over 100 Python packages: after manual review 56% of reported issues were valid bugs, 32% worth reporting — [Maaz et al., arXiv 2510.09907](https://arxiv.org/html/2510.09907v1).
- DORA 2024: benefits of process improvements depend on basics such as small batch sizes and robust testing — [InfoQ on DORA 2024](https://www.infoq.com/news/2024/11/2024-dora-report/); [DORA 2024 report](https://dora.dev/report/2024).
- Local: golden-hash equality is paused; simulation fixtures are re-recorded only at milestones; tests that compare a simulation hash are allowed to fail between milestones if named. Long files: one test per seed (1, 2, 3), 30 years.

### Inferences
- With hashes expected to change in every package, golden tests carry little signal between milestones; replacing them by invariant assertions (as the plan does) is the right trade. Deterministic replay remains valuable for one thing that matters to the contest: a save/replay that reproduces a judge-visible bug.
- Long-run soak tests mainly catch slow drifts (ergodicity, Q1). Most identities could be asserted on 3-5 year runs per package, keeping 30-year runs for milestones only. This is an inference from the PBT evidence, not a measured result for this code base.
- Test selection: the package gate filter list is long; its run time is still unknown (local section 7 says so). Measuring it once early is needed for any schedule.

### Gaps
- No public data on cost/benefit of golden tests or soak tests specifically for deterministic simulations was found.

## Q4. Parallel work by AI coding agents: productivity, review burden, merge conflicts, defects

### Takeaway
Evidence up to early 2026 is mixed: a randomized study found experienced developers 19% slower with early-2025 AI, a late-2025 follow-up points to a possible small speed-up but METR itself calls the numbers unreliable; survey data link AI adoption with more delivery instability; agent-made PRs are accepted less often than human ones, most of all for new features. Plan for review and rework, not raw generation speed.

### Cited Findings
- METR RCT (published 10 July 2025; Feb–Jun 2025 data): 16 experienced developers, 246 tasks in mature repos; AI allowed **increased** completion time by 19%; developers forecast a 24% speed-up and still believed afterwards they had been 20% faster — [METR 2025](https://metr.org/blog/2025-07-10-early-2025-ai-experienced-os-dev-study/); [arXiv 2507.09089](https://arxiv.org/pdf/2507.09089).
- METR update (24 Feb 2026): new study from Aug 2025, 57 developers, 143 repos, 800+ tasks. Returning developers −18% time (95% CI −38% to +9%); new developers −4% (CI −15% to +9%); early-2025 estimate was +19% (CI +2% to +39%). 30-50% of developers withheld tasks they did not want to do without AI; time tracking was unreliable with several agents running at once; METR calls the estimate a likely lower bound and "a poor proxy" and is redesigning — [METR 2026 uplift update](https://metr.org/blog/2026-02-24-uplift-update/).
- DORA 2024 (Oct 2024): a 25% rise in AI adoption associated with an estimated −1.5% delivery throughput and −7.2% delivery stability (survey correlation) — [Google Cloud blog](https://cloud.google.com/blog/products/devops-sre/announcing-the-2024-dora-report); [InfoQ](https://www.infoq.com/news/2024/11/2024-dora-report/). Commentators link it to larger batch sizes with AI — [DX summary](https://getdx.com/blog/2024-dora-report).
- DORA 2025 "State of AI-assisted Software Development" (Sept 2025, ~5,000 respondents): AI adoption now correlates positively with throughput but delivery instability still rises; AI is an "amplifier" — gains for loosely coupled systems with fast feedback, little for tightly coupled ones — [Google research page](https://research.google/pubs/dora-2025-state-of-ai-assisted-software-development-report/); [InfoQ](https://www.infoq.com/news/2025/09/dora-state-of-ai-in-dev-2025); [TechTarget](https://www.techtarget.com/searchsoftwarequality/news/366631712/Google-DORA-Software-delivery-caught-up-to-AI-coding-tools).
- Agent PRs: 567 Claude Code PRs in 157 projects accepted 83.8% vs 91.0% for human PRs, rejections mostly for project-context reasons — [Watanabe et al., arXiv 2509.14745](https://arxiv.org/html/2509.14745v1). AIDev dataset, 7,156 PRs of five agents: acceptance 61.6% (Devin) to 77.9% (Codex); documentation 82.1% vs new features 66.1% — [Pinna et al., MSR '26, arXiv 2602.08915](https://arxiv.org/html/2602.08915v1). Another analysis of the same data gives Codex 0.83 and Copilot 0.45 average acceptance — figures differ by method — [Rahman et al., arXiv 2602.02345](https://arxiv.org/html/2602.02345v1).
- Local: one main builder, a helper not yet tried on this code base, a middle reviewer and a final reviewer, all with usage limits; Plan 4 section 7 already notes that three lanes need three builders with quota, with two "lane U waits".

### Inferences
- Taking the new-feature acceptance rate (~66%) as a rough first-pass success rate, about one package in three needs a fix round; with two review stages that is the main hidden cost.
- The tightly coupled engine (shared integrator files listed in plan section 6: seeding, module registration, config files, views, wasm view match, byte-pinned tests) is the "tightly coupled" case where DORA 2025 finds little AI gain; parallel lanes will spend time on merges and regenerated pins.
- An untried helper should not be on the critical path in the final three weeks.

### Gaps
- No published measurement of merge-conflict rates between parallel AI agents on one repository was found.
- No study measures usage-limit interruptions.

## Q5. Schedule evidence: overrun rates, planning fallacy, integration, freeze

### Takeaway
Reference classes say plans run long: students took 1.64 times their estimate; IT projects show a median schedule overrun of about a quarter and a fat tail. Game-jam practice is to cut early and stop features in the last days to debug.

### Cited Findings
- Planning fallacy: 37 students estimated 33.9 days for a thesis; actual mean 55.5 days (×1.64); about 30% finished by their own estimate — [Buehler, Griffin, Ross 1994, JPSP 67(3)](https://bear.warrington.ufl.edu/brenner/mar7588/Papers/buehler-et-al-1994.pdf); [Wikipedia summary](https://en.wikipedia.org/wiki/Planning_fallacy) (figures via Wikipedia snippet; verify against the PDF).
- IT projects: average cost overrun 27% over 1,471 projects with a fat tail; one in six a "black swan" with ~200% cost and almost 70% schedule overrun; a public-sector table lists median schedule overrun +24% for normal projects — [Flyvbjerg & Budzier, arXiv 1304.0265](https://arxiv.org/abs/1304.0265); overruns follow a power law over 5,392 projects — [arXiv 2210.01573](https://arxiv.org/abs/2210.01573). (Schedule figures from extracted tables; verify.)
- Game jams: cut scope as early as possible; cut a feature that is unreliable "during the last few days, then focus on debugging"; a hard end date let one team cut a whole feature to finish the rest well — [Game Developer: scoping down in a jam](https://www.gamedeveloper.com/design/a-successful-scoping-down-controlling-expectations-in-a-game-jam); [Game Developer: reducing scope mid-development](https://www.gamedeveloper.com/programming/-lessons-learned-from-reducing-scope-mid-development-); [Ludum Dare 35 postmortem](https://medium.com/@tehPHEN/ludum-dare-35-post-mortem-9675a82d5ea) (anecdotal).

### Inferences
- Apply ×1.24 (median IT overrun) as a mild and ×1.64 (planning fallacy) as a strong correction to any bottom-up estimate below.
- A freeze of engine features about one week before submission leaves time for UI, audio, video and embed testing, which the judging criteria weigh heavily (Q6).

### Gaps
- No authoritative source on optimal code-freeze length before a fixed deadline was found.

## Q6. Contest rules that bound scope, and differences from the official page

### Takeaway
The official terms confirm the deadline of 7 January 2027, 11:45 pm PT, and four equally weighted criteria; three of the four (creativity and AI use, craft and polish, sound and emotional impact) reward things that economy depth does not deliver. The saved local copy matches the official terms; one aggregator gives a wrong earlier deadline.

### Cited Findings
- Submission period "October 19th, 2026 (12:00pm PT) – January 7th, 2027 (11:45 pm PT)"; winners on or around 11 Feb 2027; judging period text ends "February 10th 2025", evidently a typo for 2027 — [Chroma Awards official terms](https://chromaawards.com/terms) (read 2026-12-16).
- Drafts can be saved before preliminary judging; after it no change is allowed (the sentence on the page is garbled, so the exact cut-off is unclear) — [official terms](https://chromaawards.com/terms).
- Criteria, each 25%, scored 1-10: Theme & Division Purpose; Creativity & AI Innovation (meaningful, non-gimmicky AI use); Craft & Technical Polish (no technical glitches); Sound & Emotional Impact — [official terms](https://chromaawards.com/terms).
- Requirements: at least one AI tool, disclosure accurate and complete; web-hosted link embeddable in the project gallery, not private or unlisted; English voice or subtitles; a download link and a thumbnail; must play as depicted — [official terms](https://chromaawards.com/terms).
- Conflict: an aggregator lists the deadline as 31 Dec 2026 — [AI Film Contests listing](https://aifilmcontests.com/contests/chroma-awards-season-2-2026); the official terms say 7 Jan 2027, and another listing agrees with 7 Jan — [Curious Refuge](https://curiousrefuge.com/all-events/chroma-awards-season2). Official terms prevail.
- Local copy (2026-11-04) matches dates and criteria; its game-specific items ("playable on the web without a download", Puzzle & Strategy guidelines "clear rules … without long tutorials") came from the category page, which I did not re-fetch; the terms page itself has no game-specific technical list. Local note: at that date the project had no screens, no audio and no AI tool in it, so three of four criteria had nothing to score; the embedded iframe argues for single-threaded wasm.

### Inferences
- Engine mechanisms mostly serve one criterion (Theme & Division Purpose, via "clever systems"). Each day moved from engine depth to audio, onboarding, visual polish and a clearly shown AI use raises expected score on three criteria.
- The build is frozen once submitted (local) and judged as is, so an untuned mechanism that produces glitches costs score under "Craft & Technical Polish"; shipping it dormant behind a flag is safer than shipping it live.

### Gaps
- Category page (Puzzle & Strategy) not re-checked on 2026-12-16.

## Verdict (A): Is the order of building and validating consistent with good practice?

### Takeaway
Partly. Dependency order (A1 base → banks → coinage → metals → credibility; aid Task 1 before metals; seasons after the money system) and the identity assertions are sound. The departure from good practice is that measurement and acceptance are batched on merged trees, so causes cannot be separated, and that seasons and aid Task 2 are folded into Plan 4's validation window instead of following it.

### Cited Findings
- Staged extension of a base model, each stage checked against stylised facts — [Dosi et al., LEM](https://www.lem.sssup.it/WPLem/files/2008-21.pdf); accounting consistency enforced at the lowest layer plus separate sensitivity experiments — [Caiani et al. 2016](https://business.columbia.edu/sites/default/files-efs/imce-uploads/Joseph_Stiglitz/Agent%20based-stock%20flow.pdf); parameter-space exploration as one of three validation families — [Fagiolo et al. 2019](https://www.lem.sssup.it/WPLem/2017-23.html).

### Inferences
- Concrete fixes that cost little: (1) a config switch per mechanism (private banks, coin path, mined metal, debasement/emergency, aid kinds, seasons) and an ablation table at M2/M3 (report examples run with each switch off); (2) update F3 to the k% path and build the forecast `compare` before M2 so the M2 gap is attributable; (3) keep the 30-year long files for milestones, assert identities in short runs per package.

### Gaps
- Package-gate run time and long-file run time are unknown (plan section 7), so the cost of the ablation table cannot be stated.

## Verdict (B): Is the remaining scope realistic for the deadline? Schedule estimate and what to cut

### Takeaway
No for the full scope. The middle case uses all 23 remaining calendar days with no margin; the reference-class corrections push it to 28-37 days. Only the optimistic case fits. Cut or flag seasons, 4c and aid Task 2 now.

### Cited Findings (inputs)
- Time available (local; [official terms](https://chromaawards.com/terms)): 2026-12-16 to 2027-01-07 inclusive = 16 days in December + 7 in January = **23 calendar days**.
- Throughput observed (local): 14 steps of the preceding plan committed in about 2.9 days (13 Dec 01:24 to 15 Dec 22:11), 2-9 commits/day, not yet accepted. Full suite: 85 min to 2 h 47 min.
- Remaining work (local): Plan 3 acceptance; Plan 4 = 46 tasks in 18 packages, longest chain 9 packages, milestones M1, M2, M3; aid redesign 2 tasks (5 and 4 parts); seasons stage 1 = 10 tasks + a spike, 3 tasks unbuildable until rewritten from the spike; then web UI, test cleanup, optimisation; contest packaging.
- Correction factors: ×1.24 [Flyvbjerg & Budzier](https://arxiv.org/abs/1304.0265); ×1.64 [Buehler et al. 1994](https://bear.warrington.ufl.edu/brenner/mar7588/Papers/buehler-et-al-1994.pdf). AI-agent new-feature acceptance ~66% [Pinna et al.](https://arxiv.org/html/2602.08915v1).

### Inferences (schedule estimate; all assumptions stated)

Assumptions:
1. Unit = task-equivalent. Plan 4 = 44 (46 less the UI bridge tasks merged away; rounded). Aid = 4 (two multi-part tasks counted as 2 each). Seasons = 11 (10 tasks + spike; the Planner's rewrite of Tasks 3, 5, 6 is counted inside). Total **59**.
2. Accepted task-equivalents per day for the whole crew (build + two reviews + fixes): optimistic 6, middle 4, pessimistic 2.5. Basis: the last plan's ~4.8 committed steps/day, not yet accepted; minus review/fix rounds (~1 in 3 needs one, from the 66% feature acceptance figure); pessimistic adds usage-limit stalls.
3. Helper takes 20% / 15% / 0% of the work off the main builder (untried on the code base).
4. Critical-path floor: 9 sequential packages at 0.5 / 1 / 1.5 days plus 3 milestones at 0.5 / 1 / 2 days (full suite, fixtures, reviews, user yes) = 6 / 12 / 19.5 days. Elapsed engine time = max(rate-based, floor).
5. Web UI beyond Plan 4's lane U, test cleanup, optimisation: 3 / 5 / 8 days (no local estimate exists; guessed).
6. Packaging and buffer (gameplay video, thumbnail, English check, AI-use disclosure, public embeddable URL tested in an iframe, freeze buffer): 1.5 / 2 / 3 days.
7. Work every calendar day including 24-25 Dec and 31 Dec-1 Jan; the user is present for each user gate.

Arithmetic:

| Item | Optimistic | Middle | Pessimistic |
|---|---|---|---|
| Plan 3 acceptance | 0.5 | 1 | 3 |
| Engine, rate-based: 59 / rate × (1 − helper share) | 59/6 × 0.8 = 7.9 | 59/4 × 0.85 = 12.5 | 59/2.5 × 1.0 = 23.6 |
| Critical-path floor (Plan 4 only) | 6 | 12 | 19.5 |
| Engine elapsed = max | 7.9 | 12.5 | 23.6 |
| Extra integration on merges (two lanes, pins regenerated) | 1 | 2 | 4 |
| Web UI, test cleanup, optimisation | 3 | 5 | 8 |
| Packaging and buffer | 1.5 | 2 | 3 |
| **Total days** | **13.9** | **22.5** | **42.2** |
| Available | 23 | 23 | 23 |
| Margin | +9.1 | +0.5 | −19.2 |

Reference-class check on the middle case: 22.5 × 1.24 = 27.9 days (−4.9); 22.5 × 1.64 = 36.9 days (−13.9). Only the optimistic case fits after correction (13.9 × 1.24 = 17.2).

Effect of cuts on the middle case (same rates):
- Seasons postponed: −11 units → 48/4 × 0.85 = 10.2; but the floor is 12, so engine = 12; total = 1 + 12 + 2 + 5 + 2 = **22.0**. Little gain, because Plan 4's chain dominates.
- Seasons + 4c (C1-C4, U4, M3) + aid Task 2 postponed or shipped dormant: units 44 − 12 (4c ≈ 10 tasks + 2 UI) + 2 (aid Task 1) = 34 → 34/4 × 0.85 = 7.2; floor = 5 packages (A1, A2, A3/A4, A5, A6) × 1 + 2 milestones × 1 = 7; engine = 7.2; total = 1 + 7.2 + 1.5 + 5 + 2 = **16.7** → margin +6.3; corrected ×1.24 = 20.7 (margin +2.3); ×1.64 = 27.4 (still −4.4).
- Additionally trim 4m to the minimum (B3 treasure/transmutation rows deferred; B2 only): about −4 units → total ≈ **15.7**, ×1.24 = 19.5.

Ranked list (cut, postpone or flag), largest benefit to score-and-schedule first:
1. **Seasons stage 1: postpone after submission.** Three tasks not buildable until a spike, new data and fixtures, and a new price-level driver on an unaccepted money system (confounds Q1). Saves ~11 units and the spike.
2. **Plan 4c credibility (C1-C4, U4, M3): postpone, or ship dormant behind a switch defaulting to "sound" (emergency chance 0, no debasement).** It is the tail of the 9-package chain; the plan already has the sound set-up. Saves ~4 chain days plus M3.
3. **Aid Task 2 (owner habits, aid mandates and subsidies): postpone.** It depends on M2 and C1; Task 1 stays because B2 needs it.
4. **4m package B3 (treasure, transmutation works, vein rows waiting for approval): defer; keep B2 only if coin metal must come from mines.** Removes a user-approval dependency.
5. **4a A4/A5 (margin credit, securities funds, share capital, 10A): flag off or cut to the skeleton** if A3 slips; they are the largest packages and least visible to a judge.
6. **Long tests: run 30-year × 3 seeds at milestones only; per package, short runs.** Saves gate time on every package.
7. **Do not cut:** Plan 3 acceptance, A1-A3, B1, aid Task 1, the bank/money UI, the ablation switches and the forecast compare (cheap, they make M2 readable), and the judge-facing work: onboarding without a long tutorial, audio, visible AI use, glitch-free embed.

Freeze proposal: engine feature freeze no later than about 31 Dec 2026, leaving ~7 days for UI, audio, video, embed tests and bug fixing, per game-jam practice ([Game Developer](https://www.gamedeveloper.com/design/a-successful-scoping-down-controlling-expectations-in-a-game-jam)).

### Gaps
- Rates 6 / 4 / 2.5 are judgement from one observed stretch (unaccepted), not measured acceptance throughput.
- Size of "web UI work, test cleanup and optimisation" is unknown; the 3 / 5 / 8 days are guesses and dominate the corrected result once engine work is cut.
- Package-gate and long-file run times are unmeasured (local plan section 7).
