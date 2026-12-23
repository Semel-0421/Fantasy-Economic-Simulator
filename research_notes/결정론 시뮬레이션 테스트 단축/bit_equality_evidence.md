# How strong is the evidence when a restored copy of a deterministic simulation stays bit-identical for a limited time? (December 2026)

Labels used below: **(a)** the copy equals the original now; **(b)** the copy keeps equalling it after the compared period; **(c)** the simulation itself has no long-horizon defects. Findings are paraphrased from sources. Anything under "Inferences" is the researcher's reasoning, not a source claim.

## 1. What theory applies: does equal state now imply equal futures? (central question)

### Takeaway
The owner's conclusion is right under one condition, but not for the reason given. If the compared state contains **everything** the next step reads, a single match guarantees all later matches, and 52 weeks are not needed. If anything that affects the future is left out of the comparison, no practical number of matching weeks is a proof; it is evidence only. The number of agents plays no part in either case.

### Cited Findings
**Why equality can be enough**
- A state machine is defined as a deterministic computation over state variables; its outputs are completely determined by the sequence of requests it processes, independent of time or other system activity — [Schneider 1990, ACM Computing Surveys](https://www.cs.cornell.edu/fbs/publications/SMSurvey.pdf)
- Fiedler defines determinism for game simulation as same initial condition plus same inputs giving the same result down to the bit, so that a checksum of the entire physics state at the end of each frame would match — [Gaffer On Games, Deterministic Lockstep](https://gafferongames.com/post/deterministic_lockstep/)

**Why a bounded match on observed output is not a proof**
- Moore 1956, Theorem 6: in a machine with n states, two distinguishable states can always be told apart by an experiment of length n-1. Theorem 7: for states of two different n-state machines the length is 2n-1. Moore gives examples showing these bounds are actually reached, i.e. two states can look identical for n-2 steps and then differ — [Moore, Gedanken-experiments on Sequential Machines](https://www.cs.cmu.edu/~cdm/resources/Moore1956-gedanken-experiments.pdf)
- Bounded model checking has the same shape: for each finite model and property there is a "completeness threshold" CT; finding no counterexample up to length CT proves the property. Finding the smallest CT is at least as hard as checking the property itself — [Clarke, Kroening, Ouaknine, Strichman 2004](https://www.mpi-sws.org/~joel/publications/compbmc04.pdf)
- Dijkstra: testing can reveal bugs but cannot establish that none exist — [EWD249](https://www.cs.utexas.edu/~EWD/transcriptions/EWD02xx/EWD249/EWD249.html)

**Hidden state and checkpoint completeness**
- OpenTTD's developer document lists as the first typical cause of desyncs that the savegame does not describe the complete game state: something that affects progression is not saved, not loaded, or not reset before loading so old data carries over. The second group is nondeterminism, including caches that are not invalidated properly and undefined ordering (for example sorting with equal keys) — [OpenTTD docs/desync.md](https://github.com/OpenTTD/OpenTTD/blob/master/docs/desync.md)
- Same document: the checksum may keep matching long after the real divergence; one desync was noticed by the checksum only after **20 game years**. Important qualifier: that checksum is only the state of the game-logic random number generator, not the full state — [OpenTTD docs/desync.md](https://github.com/OpenTTD/OpenTTD/blob/master/docs/desync.md)
- Factorio's lead developer says most desyncs come from hidden state that is not properly initialised or saved — [Factorio FFF-63](https://factorio.com/blog/post/fff-63)
- A controlled 2026 measurement (AI-agent benchmark states, not a game): byte-identical snapshots, restored under the same seed, diverged from the live run in 9 of 24 and 20 of 24 states (tool-failure rates 0.05 and 0.20), because the snapshot omitted the position of a random stream. The restored clones agreed **with each other** in 24 of 24. Saving the stream position removed every divergence. The authors note a state-hash check is blind to omitted state by construction, and that a clone-versus-clone check can pass and still be wrong — [Pakhomov & Nijkamp, arXiv 2611.05650 (preprint)](https://arxiv.org/pdf/2611.05650)
- The same pattern in weather modelling: a WRF user found two runs from one restart file identical to each other for at least 24 hours, while both differed from the uninterrupted run — [WRF forum](https://forum.mmm.ucar.edu/threads/restarts-not-producing-identical-output.5238/)

### Inferences
- **(a) to (b), strong form.** Let S be everything the turn function reads that can differ between the two worlds. If S is equal at one week boundary and the turn function is deterministic, S is equal at every later week (induction). This holds for a world of 10 agents or 10,000, and for 1 week or 30 years. Same inputs, build and platform are assumed.
- **What breaks the strong form.** The save deliberately omits per-turn caches and services. If the weekly comparison covers only saved fields, it cannot see a difference in an omitted field. Such a difference stays invisible until the omitted field changes a saved one.
- **How to recover the strong form.** Show for every unsaved item that it is (i) rebuilt from saved state before it is read each turn, (ii) a pure function of saved state on every read, or (iii) never read by simulation logic. Then equality of the saved state is equality of S, and the result is a guarantee about copy fidelity. This inventory, not the length of the run, carries the proof.
- **What the 52 weeks add.** They are an empirical test of that inventory: any omitted item that is read and has an effect within 52 weeks, on that trajectory, shows up.
- Moore's bound cannot be reached in practice: n is the number of possible world states, so n-1 steps is astronomically more than 52. It shows why "identical for a while" is not a proof. It does not say late divergence is likely.
- Neither the strong nor the weak form says anything about **(c)**. Original and copy run the same code, so a defect in the rules appears identically in both and the comparison passes.

### Gaps
- No source states the one-line theorem "equal complete state implies equal futures" in the setting of simulation save files; it follows from the definitions cited above.
- No published rate was found for how often hidden-state bugs appear later than N steps after a restore.

## 2. How games verify save/load and lockstep determinism

### Takeaway
Games compare very often (every frame or tick) and restore very often, rather than restoring once and running long. The bugs that escaped depended on **when** the save was taken and **which features were active**, not on too few entities.

### Cited Findings
**Methods**
- Factorio heavy mode saves and loads the game every tick and reports any difference between the state saved and the state loaded. It typically catches data changed on load, or variables changed but not persisted — [Factorio wiki, Desynchronization](https://wiki.factorio.com/Desynchronization)
- GGPO's sync test performs a 1-frame rollback on every frame, compares the first execution with the re-execution, and raises an error on a difference. The guide advises running it continuously on developer machines while writing game code, and warns about static variables and other hidden state — [GGPO Developer Guide](https://github.com/pond3r/ggpo/blob/master/doc/DeveloperGuide.md)
- GGRS (Rust): every frame it rolls back and re-simulates the last n frames (n = check distance; the docs example uses 7) and compares checksums. Its purpose is to verify that save, load and advance logic is correct and deterministic — [GGRS sessions guide](https://docs.rs/crate/ggrs/latest/source/docs/sessions.md)
- OpenTTD can recompute every cache each tick and compare it with the stored value (`-d desync=2`), and can write savegames at defined times during a run (`-d desync=3`). Its procedure is to replay from **incrementally later** savegames; the first one that fails locates the defect — [OpenTTD docs/desync.md](https://github.com/OpenTTD/OpenTTD/blob/master/docs/desync.md)
- Rapier documents that the same simulation after the same number of steps gives the same snapshot hash on different machines (JavaScript/WASM build) — [Rapier determinism docs](https://rapier.rs/docs/user_guides/javascript/determinism)

**Bugs that escaped**
- Factorio, unit groups: a group cached its maximum speed, which was not saved but recalculated on load. Loading while a unit stood on speed-reducing ground gave a different value. The logic had existed since unit groups began and was harmless until version 0.17 let unit speeds change. The base game hardly used the feature, so it surfaced through mods. It was described as fragile and very hard to reproduce — [FFF-340](https://factorio.com/blog/post/fff-340)
- Factorio, table order: the serialiser wrote a placeholder that deleted a key, so iteration order differed after saving. The contents looked right; the order did not — [FFF-340](https://factorio.com/blog/post/fff-340)
- Rapier issue 910 (reported January 2026, closed June 2026): a workspace struct was treated as scratch data and skipped in serialisation, but two of its counters chose which optimisation ran each frame. Restored worlds diverged. A field-by-field review found only those two mattered. Fixed in Parry 0.26.1 / Rapier 0.33 — [Rapier issue 910](https://github.com/dimforge/rapier/issues/910)
- Age of Empires: a deer slightly out of place at map creation led, minutes later, to a different food total. The team checksummed the world, objects, pathfinding, targeting and other systems, and something still slipped through — [1500 Archers](https://www.gamedeveloper.com/programming/1500-archers-on-a-28-8-network-programming-in-age-of-empires-and-beyond)
- OpenTTD's changelog still records new desync fixes in 2025 and 2026, over a decade after the desync guide was written — [OpenTTD changelog](https://github.com/OpenTTD/OpenTTD/blob/master/changelog.md)

**Disagreement between sources**
- FFF-63 claims heavy mode reliably finds all hidden-state problems — [FFF-63](https://factorio.com/blog/post/fff-63). FFF-340 later describes two save-related desyncs that reached players — [FFF-340](https://factorio.com/blog/post/fff-340). These fit together if heavy mode finds only problems active in the save being run; FFF-63 itself speaks of running it on a given problematic save.
- A strict comparison can also raise false alarms: in December 2025 a Factorio developer explained that a heavy-mode report came from a drawing-only value that could never cause a real desync — [Factorio forum](https://forums.factorio.com/viewtopic.php?p=686390)

### Inferences
- The Rapier case is the closest analogue to "some per-turn caches and services are deliberately not saved". A cache is safe to omit only if nothing in it survives a turn and influences the next one. Counters, rotation indexes, random-stream positions and iteration order are the usual offenders.
- The unit-group case shows why one save point is weak evidence: the defect existed only when the save coincided with a particular condition. A longer run after a save at a different moment would not have exposed it.
- The proposal (compare every week) matches good practice on comparison frequency. It falls short on the number of restore points (one).

### Gaps
- No primary source was found for how often Factorio exchanges CRCs in normal multiplayer.
- No Bevy-specific determinism test documentation was checked; GGRS is the rollback library documented here.

## 3. How climate, weather and HPC codes run exact-restart tests

### Takeaway
Exact-restart testing is standard and uses the owner's basic method (continuous run versus run restarted midway, compared bit for bit). Runs are usually **short**, so 52 weekly turns is not a short test by these standards. The sources present a pass as meeting a restart requirement for the tested configuration, not as proof of long-term stability or correctness.

### Cited Findings
**Run lengths and what is compared**
- CIME/CESM **ERS**: 11-day run writing a restart at day 6, then a 5-day run from that restart; history files are compared at day 11 and must be identical. **ERT** is the longer version: 2 months + 1 month. **IRT**: 4 + 7 days, restarting from an interim file. **ERP**: 6 + 5 days with a different processor layout after restart. **REP**: two identical initial runs, 5 days — [CIME system testing docs](https://esmci.github.io/cime/versions/master/html/system_testing.html)
- CIME **ERI** chains several restarts (restarts written at day 3, day 10 and day 5 of successive runs). One comparison is between a run that wrote an extra restart file and one that did not, because occasionally the mere act of writing a restart changes answers — [CIME system testing docs](https://esmci.github.io/cime/versions/master/html/system_testing.html)
- WRF: bitwise-identical restart is called an essential requirement for any new physics scheme. The documented check is a **1-hour** run with a restart at 30 minutes, compared at the 1-hour mark — [WRF wiki](https://github.com/wrf-model/WRF/wiki/How-to-Check-Bit-for-Bit-Results-with-Restart-Capability)
- WRF release testing repeats the restart comparison for each tested option, comparing all domains at the same end time — [WRF features testing](https://www2.mmm.ucar.edu/wrf/site/testing_capabilities_features.html)
- MOM6: its test suite includes `test.restart`, which compares a single run with two runs separated by a restart — [MOM6 .testing README](https://github.com/NOAA-GFDL/MOM6/blob/main/.testing/README.rst). It is one of eight verification tests that each require bit reproducibility, listed separately from validation, which covers over 60 tests — [MOM6 V&V slides](https://marshallward.github.io/mom6vv)

**What the tests are said to show**
- The CTSM land-model guide lists bit-for-bit restart as one requirement among several (runs to completion, independence from processor count, debug checks) and stresses verifying them across a wide range of model configurations — [CTSM System Testing Guide](https://github.com/ESCOMP/CTSM/wiki/System-Testing-Guide)
- A 2025 paper lists restart equality as a common test for ocean models, and separately describes the "oracle problem": nothing tells you whether the computed solution is itself correct — [Cherian, arXiv 2510.13692](https://arxiv.org/pdf/2510.13692)

**Bugs that remain**
- WRF 4.2 known problems: restarts were not bit-for-bit when the restart was **not at a boundary time**, a problem noted as lasting several major releases. Restarts were also not identical with adaptive time-stepping, certain microphysics and radiation options, and lightning options — [WRF V4.2 Known Problems](https://github.com/wrf-model/WRF/wiki/WRF-V4.2-Known-Problems)
- WRF 4.6 testing still lists several options whose restarts are not bit-for-bit, some only with one compiler — [WRF features testing](https://www2.mmm.ucar.edu/wrf/site/testing_capabilities_features.html)

### Inferences
- Short runs work because an omitted field that is read every step shows up almost at once. They do not cover fields read only at rare events or long cycles. CIME's separate longer variant (ERT) is consistent with that, though the docs do not say so.
- The WRF boundary-time bug transfers directly: a save taken at a quarter or year boundary can pass while a mid-quarter save fails, because accumulators are empty at the boundary. The proposal should include mid-quarter saves.
- ERI's extra-restart check transfers too: the original world must be compared with a run in which no save was made.

### Gaps
- No source explains **why** 11 days (6 + 5) was chosen. Do not attribute a reason to it.
- No restart-test documentation for MPAS was obtained.

## 4. Why thousands of agents is not the same as a large sample

### Takeaway
Thousands of agents acting for 52 turns is a large sample of **common per-agent behaviour**. It is a small sample of save moments (1), year closes (about 1), quarter closes (4) and world-level events. The agents share one world, one history and one code path, so they are not independent trials.

### Cited Findings
- Rule of three: if an event did not occur in n subjects, the 95% interval for its rate runs from 0 to about 3/n; the approximation is good above n = 30 — [Wikipedia, Rule of three](https://en.wikipedia.org/wiki/Rule_of_three_(statistics)); the original medical article is [Hanley & Lippman-Hand 1983, JAMA](https://doi.org/10.1001/jama.1983.03330370053031) (bibliographic record checked, full text not read)
- The rule needs independent trials with two outcomes and a constant probability — [Statology guide](https://www.statology.org/a-concise-guide-to-the-statistical-rule-of-three/) (seen through a search summary; secondary source)
- For agent-based models specifically: observations **within** one simulation run are not independent, while observations at the same time step **across** separate runs are independent and identically distributed — [Vandin et al., arXiv 2102.05405](https://arxiv.org/pdf/2102.05405)
- The same paper separates a model's transient phase from its steady state and provides methods to estimate warm-up and check ergodicity — [Vandin et al., arXiv 2102.05405](https://arxiv.org/pdf/2102.05405)
- Butler and Finelli (NASA) argue that quantifying very high software reliability by statistical testing is infeasible, because the required test time becomes impractical — [NASA Technical Reports Server](https://ntrs.nasa.gov/citations/20040139297)
- Evidence that features matter more than volume: Factorio's unit-group bug lay dormant in a widely played game because the base game did not exercise the feature — [FFF-340](https://factorio.com/blog/post/fff-340)

### Inferences
- Illustrative zero-failure bounds, **if** each item were an independent trial (they are not, so these are optimistic). Exact formula 1 - 0.05^(1/n):

| What is counted in a 52-week comparison | n | 95% upper bound on failure chance per item |
|---|---|---|
| Weekly turns | 52 | 5.6% |
| Quarter closes | 4 | 53% |
| Year closes | 1 | 95% |
| Save points tested | 1 | 95% |
| For contrast: weeks in 30 years | 1,560 | 0.19% |
| For contrast: year closes in 30 years | 30 | 9.5% |

- These numbers show how little four or one observations say **statistically**. Determinism gives a better argument than sampling: a full-state match is a proof, and a targeted test of each rule and save phase beats more agents.
- What agent count does help with: many agents make it more likely that each common branch runs at least once, and that a small difference spreads into visible state quickly. So the owner's intuition has some value for frequent per-agent code.
- What 52 weeks from any start does cover: one full pass of every calendar rule with a period of 52 weeks or less, including four quarter closes. It does not cover longer cycles (multi-year loans, ageing, generations), thresholds reached only by growth, or rare events (bank failure, war, default) that did not happen that year.
- Scenario tests inject actions. A comparison of two **undisturbed** worlds does not exercise the code those actions trigger after a restore. Bit equality there needs its own check.

### Gaps
- No source was found that quantifies agent count versus behaviour coverage in agent-based models; this point rests on the independence finding above plus reasoning.

## 5. Long-horizon defects that appear only after long runs

### Takeaway
Such defects are well documented, and a copy-versus-original comparison cannot find them, because both worlds share them. Only long runs, time-shifted starts or checks on invariants address **(c)**.

### Cited Findings
- **Counter overflow:** a Boeing 787 powered continuously for 248 days can lose all AC power because a software counter in the generator control units overflows — [FAA AD, Federal Register 2018](https://www.govinfo.gov/content/pkg/FR-2018-10-16/html/2018-22152.htm)
- **Accumulated rounding error:** the Patriot battery at Dhahran had run for about 100 hours; a tiny error in representing 0.1 had grown to about 0.34 seconds, enough to miss the target. The error grows with running time — [Univ. of Minnesota, quoting GAO/IMTEC-92-26](https://www-users.cse.umn.edu/~arnold/disasters/patriot.html)
- **Economic simulation (closest analogue):** OpenTTD's source explains that inflation is stopped after 170 years because it would always reach an overflow threshold some day, and because after a few hundred years maximum income would fall below minimum running cost, making the game unplayable — [OpenTTD src/economy.cpp](https://github.com/OpenTTD/OpenTTD/blob/master/src/economy.cpp)
- **Slow drift:** global climate models are susceptible to drift that causes spurious trends; in centennial-scale runs the two primary causes are insufficient spin-up and model errors — [Grandey et al. 2023, GMD](https://gmd.copernicus.org/articles/16/6593/2023/gmd-16-6593-2023.pdf)
- **Software aging as a class:** aging-related bugs raise the failure rate or degrade performance over time — [Duke scholars record](https://scholars.duke.edu/publication/1611775) (seen through a search summary); the foundational paper is [Grottke, Matias & Trivedi 2008](https://doi.org/10.1109/issrew.2008.5355512) (record checked, full text not read)

### Inferences
- The existing 30-year runs are the evidence for (c). The one-year comparison cannot replace them, and they cannot replace the comparison, since an uninterrupted run never tests restoring.
- If scenario tests start from copies of **later** years, they also exercise aged worlds (large balances, long histories), which a fresh world does not.

### Gaps
- The full GAO report could not be opened; its content is cited through the university page that quotes it.

## 6. What comparison design do the sources recommend?

### Takeaway
Compare every step, restore at many different moments including late and mid-period ones, compare against the uninterrupted original, and check caches directly. Restoring often is worth more than running long after one restore.

### Cited Findings
- **Restore every step:** Factorio heavy mode — [Factorio wiki](https://wiki.factorio.com/Desynchronization); GGPO sync test, run continuously in development — [GGPO guide](https://github.com/pond3r/ggpo/blob/master/doc/DeveloperGuide.md)
- **Restore at several, increasingly late times:** OpenTTD's replay procedure — [OpenTTD docs/desync.md](https://github.com/OpenTTD/OpenTTD/blob/master/docs/desync.md); CIME ERI's chained restarts — [CIME docs](https://esmci.github.io/cime/versions/master/html/system_testing.html)
- **Do not restore only at period boundaries:** WRF's non-boundary restart defect — [WRF V4.2 Known Problems](https://github.com/wrf-model/WRF/wiki/WRF-V4.2-Known-Problems)
- **Compare with the live original, not clone with clone** — [arXiv 2611.05650](https://arxiv.org/pdf/2611.05650)
- **Check that saving itself changes nothing** — [CIME docs, ERI](https://esmci.github.io/cime/versions/master/html/system_testing.html)
- **Recompute caches and compare each step** — [OpenTTD docs/desync.md](https://github.com/OpenTTD/OpenTTD/blob/master/docs/desync.md)
- **Compare broad state, not one proxy:** OpenTTD's RNG-only checksum let one desync run for 20 game years — [OpenTTD docs/desync.md](https://github.com/OpenTTD/OpenTTD/blob/master/docs/desync.md)
- **Repeat across configurations:** CTSM and WRF test each option separately — [CTSM guide](https://github.com/ESCOMP/CTSM/wiki/System-Testing-Guide), [WRF features testing](https://www2.mmm.ucar.edu/wrf/site/testing_capabilities_features.html)

### Inferences
A design that fits this engine (proposal, not from a source):
1. **Inventory** every unsaved cache and service, and classify each as rebuilt before use, pure function of saved state, or not read by the simulation. Anything else must be saved. This is what turns the test into a guarantee.
2. **Chained restore:** one world runs uninterrupted; a second is saved and reloaded **every week** for 52 weeks, with the full state compared each week. For the same 52 turns this tests 52 save points instead of 1, including mid-quarter weeks and each week around the quarter and year closes.
3. **Late saves:** repeat a shorter comparison from saves taken late in an existing 30-year run (for example years 5, 15 and 29), each long enough to cross a quarter close and a year close.
4. **Scenario horizon:** for saves used by scenario tests, compare original and copy for at least the scenario's 20 to 30 weeks **with the scenario's actions applied to both**. One year covers that length; the actions are the missing part.
5. **Keep the 30-year runs** for (c), with checks on invariants such as money conservation, value ranges and overflow margins.

Note on item 2: keep a single-restore run as well. Reloading every week resets unsaved items each time, so the two designs can expose different faults: chained restore covers many save moments, while one restore followed by a long run gives a lingering difference more time to surface.

### Verdict on the owner's claim (inference from all sections)

| Claim | What one year of weekly bit equality shows |
|---|---|
| (a) The copy equals the original | **Strong** for every compared field, at that save point. |
| (b) It stays equal afterwards | **Guaranteed only if** the compared state is complete (inventory done). Otherwise good evidence, weakest for rules and events not reached in that year and for other save moments. |
| (b, limited) It stays equal for a 20 to 30 week scenario | **Well supported** for the same save and undisturbed play, since the tested period is longer than needed. Not shown for the scenario's own actions. |
| (c) No long-horizon defects | **Nothing.** Both worlds run the same code, so the comparison passes even if the economy breaks in year 20. |
| "Because thousands of agents act" | **Not a valid reason.** Agents in one run are not independent, and the count of save points and yearly events stays at about one. |

### Gaps
- No source gives a recommended number of save points or a minimum run length after a restore.
- The engine's own save format and caches were not inspected for these notes; whether its unsaved items are all rebuilt before use is the open fact that decides (b).
