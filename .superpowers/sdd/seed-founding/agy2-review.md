BLOCK

Adversarial read-only re-review of `.superpowers/sdd/seed-founding/agy2.diff` (rework commits `77233574`, `524f49b2` on `6fb3ba01` / `49ee4eed`) against `agy-review.md`, `rework-1.md`, and `report.md` (`## Rework 1`).

---

## Blockers

### 1. [HIGH] A waiting state farm permanently blocks every other state project of its nation in normal play
- **Where:** `engine/fes-sim/src/agents/state_projects.rs:163-174` (`next_to_start`), `176-181` (`plan`), `467-497` (`finish`), `506-525` (`opening_seed`); `engine/fes-sim/src/agents/places.rs:53-59` (`land_projects_at`)
- **Root cause:** When `opening_seed(&p)` returns `None`, `finish()` leaves the finished farm project `p` in `DevelopmentState.projects` with `p.done_turn >= 0`. Because `next_to_start(nation)` returns `None` as soon as it sees **any** project of that nation with `p.done_turn >= 0`, a waiting farm stalls the entire nation's project queue indefinitely.
- **Concrete play sequence:**
  1. At a new-year turn, nation `N` plans a `FARMLAND` project `p` (`grain_farm` or `produce_farm`) at its neediest `plains` village `V` while seed is on sale in reach, plus a second project (e.g. `ROAD`, `HARBOR`, or `MINE`).
  2. `start_next` (`state_projects.rs:133-160`) pays `state_farmland_cost` from `BankReserve(N)` to `Households(V)` and sets `p.done_turn = turn + state_project_weeks`.
  3. Before `p.done_turn`, either:
     - **Seed disappears from `V`'s reach** (crop failure, mill consumption, or farm bankruptcy; note grain has no household demand class, so as `report.md:107-112` notes for `bor_n1_r1_c1`, merchants do not replenish an empty grain shelf without wholesale bids — grain may never return on its own), **or**
     - **`BankState.reserve[N]` dips below `start + seed + stake`** due to public wages, defense, or subsidies.
  4. On `p.done_turn` and every week after, `finish()` sees `opening_seed(&p) == None` and keeps `p` with `done_turn >= 0`.
  5. `next_to_start(N)` returns `None` every week: nation `N` can never start any road (even one needed to connect `V`), harbor, mine, or farm in another village that *does* have seed. Every new year `plan(N)` discards the unstarted `done_turn < 0` projects and queues new ones that also never start.
  6. Meanwhile `p` permanently occupies a slot in `DevelopmentState.land_projects_at(V)` (`places.rs:53-59`), reducing cap room at `V` for `InvestmentSystem` (`investment.rs:314`) and `SubsidySystem` (`subsidies.rs:469`), and `underway(kind::FARMLAND, V, -1)` prevents `V` from receiving another farmland project.
- **Note:** `report.md:201-204` and Question 3 (`report.md:265-267`) left this blocking behavior as an unapproved own decision. Waiting farms have already finished construction (`p.done_turn <= self.turn`); `next_to_start` should distinguish under-construction projects from finished projects waiting for seed (and decide whether waiting projects time out or release cap/queue pressure).

### 2. [HIGH] `Investor::repurpose` panics in debug/test builds — and leaves a half-changed seedless farm in release — after loading an old save with `facilities.cash[f] < 0`
- **Where:** `engine/fes-sim/src/agents/investment.rs:338-352`, `606-630`; `engine/fes-sim/src/agents/production/seed.rs:167-169`; `engine/fes-sim/src/agents/production/upkeep.rs:172`
- **Refutes `report.md:209`:** The report claims *"A legacy save with negative facility cash: `buy_seed` now returns `None` for a facility that cannot pay, so nothing panics."* That is false.
- **Concrete play sequence:**
  1. Load an old save containing a repurposable NPC facility `f` (`repurposable[f] == 1`, `level[f] > 0`) with legacy negative cash `facilities.cash[f] = -100` (persisted by `FacilityTable` and explicitly retained by `upkeep.rs:172`).
  2. On a new-year turn, `InvestmentSystem::invest` selects repurposing `f` into `grain_farm` with `best.seed = 150`. `seed_still_quoted` (`investment.rs:318`) passes because `seed_cost` does not check `facilities.cash[f]`.
  3. `invest()` (`investment.rs:339-345`) transfers `best.cost - best.seed` (`TransferKind::Construction`) from `Group(g)` to `Households(node)`.
  4. `repurpose()` (`investment.rs:606-624`) resets `facility_basis[f]`, calls `change_use(f, grain_farm)`, consigns unused store, withdraws requests, and transfers `project.seed` (`150`) from `Group(g)` to `Facility(f)`. `facilities.cash[f]` is now `-100 + 150 = +50 < 150`.
  5. `buy_seed` (`production/seed.rs:167-169`) checks `if world.get::<FacilityTable>().cash[f] < quote { return None; }` and returns **`None`**.
  6. **Debug / test builds:** `investment.rs:625` hits **`debug_assert_eq!(bought, Some(project.seed))` and panics**.
  7. **Release builds:** `repurpose()` silently finishes and publishes `FacilityRepurposed`. The world is left half-changed: `Group(g)` paid construction + seeding, `f` is now a `grain_farm` with **zero seed** in `InputStore`, and `project.seed` was silently absorbed by the negative cash balance.

---

## Non-Blocking Findings

### 3. [MEDIUM] Off-by-one `<` instead of `<=` in `Investor::seed_costs` drops an affordable zero-seed repurpose at exact cash
- **Where:** `engine/fes-sim/src/agents/investment.rs:555`, `574`
- **Play sequence:** A bankrupt `mill`, `malthouse`, or `porridge_kitchen` at a village holds `>= 15` grain in its `InputStore`, so repurposing it to `grain_farm` has live `seed_cost == Some(0)`. If the investor's `cash == repurpose_cost(grain_farm, config)`, `repurpose_cost(def, config) < cash` (`investment.rs:574`) is `false`, so `(f, def.index)` is never inserted into `seeds.uses`. `SeedCosts::use_of` (`investment.rs:136-139`) returns `None` for any unquoted `needs_seed` type, dropping an affordable project. (Same `<` vs `<=` at `investment.rs:555`.)

### 4. [LOW] `SeedTaken` and `pub fn buy_seed` API invariants are narrower than their signatures
- **`SeedTaken` omits `own` lots (`engine/fes-sim/src/agents/production/seed.rs:113`):** `took.push((cell, units - own.min(units)))`. Safe for current callers (only `boom_sites` shares a `SeedTaken` across sites, all via `SeedSite::new_at` where `own == 0`), but if a batch caller ever quotes two existing facilities sharing a cell, facility 1 withdrawing its `own` lots will not be subtracted from `others` for facility 2.
- **Multiple seed lines of the same base good (`production/seed.rs:95-123`):** `took` is only merged into `taken` after the `for line` loop, so a hypothetical recipe with two seed lines of the same base good would double-count shelf stock across lines. (No shipped recipe has >1 seed line.)
- **`pub fn buy_seed` assumes `facilities.level[f] == 1` (`production/seed.rs:150-175`):** `seed_cost` quotes at level 1 (`capacity_output(site.efficiency.raw(), 1, bonus)`), while `job.buy_seed` buys for `self.facility_level[f]`. Safe for all current callers (`NewFacility { level: 1 }` and `change_use` setting `level = 1`), but a `pub` call on `level > 1` will underquote and hit `assert_eq!(left, 0)` or `buy_input`'s assert.
- **Redundant quoting in `SubsidySystem::site` (`subsidies.rs:475-483`) and `boom` (`effects.rs:64-78`):** `site` calls `seed_cost` before checking `land.free(node) > 0` and `state_excess >= cost + plot`; `boom` recomputes `boom_sites` (independent of `g`) for every poorer investor after the richest investor fails `cost <= groups.cash[g]`.
- **`apply_boom` fallback loop (`effects.rs:234-265`):** Terminates in at most `target` iterations (since `facilities.len() > before` is strictly increasing) and consumes zero RNG draws. Because `boom_sites` now accurately models `projected_land.used`, `SeedTaken`, and `family_stake`, `found_facility` will not fail mid-batch on a plan returned by `boom(..., true)` in normal play; however, if it ever did fail after founding 1 of `facilities_min = 2` and the retry returned `None`, `apply_boom` would return a 1-facility boom below `facilities_min` (or mix facility types in one boom event if the retry picked a different type).

---

## Verification of First-Review Findings (`agy-review.md`)

1. **First Review #1 (CRITICAL — `apply_boom` shared-lot double-counting, missing cash recheck, `buy_input`/`buy_seed` panics): FIXED.**
   - `effects.rs:98-117` threads one `SeedTaken` ledger across all slots and nodes in `boom_sites`. `production/seed.rs:106-123` deducts `taken` from `others` and commits `took` only on `Some`.
   - `effects.rs:249-255` delegates each slot to `investment::found_facility`, which re-quotes seed and checks `groups.cash[group] >= total` (`investment.rs:835-844`) before mutating state.
   - `production/seed.rs:150-175` makes `buy_seed` return `Option<i64>` (`None` with no mutation if short on seed or cash), eliminating reachable panics in `buy_input` and `job/seed.rs:64,95` for fresh-world play. (Residual debug-assert panic on legacy negative cash in `repurpose` is Blocker #2 above.)
2. **First Review #2 (HIGH — `stats/facility_basis` test and untrusted `Founding.seed`): FIXED.**
   - `Founding.seed` is removed (`investment.rs:803-809`). `found_facility` computes `founding_cost` live and refuses with `None` and zero mutations unless the group's cash covers `cost + seed + stake` (`investment.rs:835-844`).
   - Verified all three callers (`Investor::found` at `investment.rs:645-660`, `apply_boom` at `effects.rs:242-256`, `stats/facility_basis.rs:88-116`): none is wrongly refused by `found_facility` (`Investor::invest` reserves `family_stake` in `own` and raises `best.cost - own` before calling `found`; `boom_sites` includes projected land prices, `SeedTaken` seed, and per-node family stakes).
   - `stats/facility_basis.rs:91-96` now selects the first `!needs_seed` standing facility and passes.
3. **First Review #3 (HIGH — quote cost $O(F)$ scan and ~1 MB allocations per quote): FIXED IN CODE; fullscale count still unmeasured.**
   - `seed_cost` (`production/seed.rs:71-125`) is now a pure read using `lines::input_sources` (`lines.rs:34-56`), `MarketStore::buyable_units`, `sells_to` (verified identical to `ProductionJob::eligible_owner` at `job.rs:565-579`), and `InputStore::held`. No `TakenColumns`, no `ProductionJob`, no cloned `FacilityTable` columns, no $O(F)$ scan.
   - `lines_of_one` (`lines.rs:480-505`, used only by `buy_seed` once per founding) no longer calls `facility_uses`, and `with_job` (`production/seed.rs:178-274`) borrows `FacilityTable` columns without cloning.
   - `Investor::seed_costs` (`investment.rs:546-578`) skips quoting when `cash <= 0` or when non-seed costs exceed `cash`.
   - Fullscale new-year quote count was **not measured** (`report.md:190-196`, deferred to cloud).
4. **First Review #4 (MEDIUM — state-farm waiting): PARTIALLY FIXED (see Blocker #1).**
   - `finish()` (`state_projects.rs:475-483`) now checks `opening_seed` (both seed availability and `reserve >= start + seed + stake`) **before** removing the project or mutating `land_level`, `LandState`, or `GroupTable`.
   - However, keeping `done_turn >= 0` while waiting blocks `next_to_start` for the entire nation (Blocker #1).
   - `neediest_land` (`state_projects.rs:350-377`) still ignores seed (benign on shipped data where `fibre_farm` fits `plains` without seed).
5. **First Review #5 (MEDIUM — edge cases & report accuracy):**
   - `request_store_cap_weeks < 1`: fixed in `production/seed.rs:83-85` (`seed_cost` returns `None`).
   - Legacy negative `facilities.cash[f]` on `repurpose`: **only claimed fixed** — still panics on `debug_assert_eq!` in debug/test and leaves a seedless farm in release (Blocker #2).
   - Player path wording: corrected in `report.md:212-215`.
   - `wanted()` ancestor/grade check and unobserved haul in `ProductionEvidence`: left as pre-existing / documented decisions.

---

## Determinism Audit

Checked all collections, iteration orders, RNG draws, and threading in `agy2.diff`:
- **Maps/sets:** `SeedCosts` (`investment.rs:125-128`) and `SeedTaken` (`production/seed.rs:66`) use `BTreeMap`. `lines_of_one` (`lines.rs:497-500`) uses `IntSet`/`IntMap` only for lookup/memoization, never iterated.
- **Iteration order:** `input_sources` (`lines.rs:34-56`) walks `nodes.parent` and fixed `input_grades` order; `seed_cost` walks `recipe.inputs`, `input_sources`, and `LotBook` arrival-order `Vec`; `boom` sorts `investors` by `(Reverse(cash), g)`; `boom_sites`, `state_projects`, and `subsidies` iterate slices in index order.
- **RNG & threads:** No RNG draws added or moved (`can_apply` keeps `seed = false`; `apply_boom` keeps the single `next_int_range` before the loop). `buy_seed` runs single-threaded (`with_job`, never `execute_forked`). `SovereignPurses::restore` aggregates takings via `BTreeMap`.
- **Result:** No determinism defects found.

---

## Test Audit

### Tests that can still pass without the change (or skip their core check)
1. **`engine/fes-sim/src/agents/state_projects_seed_tests.rs:30-48` (`farmland_without_seed_in_reach_takes_no_farm_needing_it`):** Still does not verify that a seed farm *would* have been selected when seed is in reach (acknowledged in `report.md:218-219`); passes without the change whenever another farm type has higher `output_dearness` or `neediest_land` is not `plains`.
2. **`engine/fes-sim/src/agents/start/history/effects_seed_tests.rs:99-132` (`an_applied_boom_seeds_every_farm_it_founds`):** Guards its seed check with `if needs_seed(&db, kind) && seed_good(&db, kind) == good` without asserting that any grain farm was actually founded. Because `stage(1000)` only stocks `node`'s own village cell (not reachable by sibling villages), if `node` has fewer than `facilities_min` (2) free plots, `boom` picks a non-grain facility and the seed assertion never executes. Even when `grain_farm` is picked, it tests only single-node infinite-cash booming, never multi-village shared-market lots, tight cash, or the fallback loop.
3. **`engine/fes-sim/src/agents/production/seed_tests.rs:435-469` (`free_seed1_year_leaves_no_new_farm_without_seed`):** Never run (`report.md:237`), and does not assert that at least one new `needs_seed` farm was actually founded during prehistory + 52 weeks (`bare.is_empty()` passes vacuously if none stood).

### Rules and behaviors with no test
- **Waiting state farm vs nation's other projects** (`state_projects.rs:163-174`, Blocker #1) and **waiting due to low reserve** (`reserve < start + seed + stake`).
- **Legacy negative `facilities.cash[f]` on `repurpose`** (`investment.rs:606-630`, Blocker #2).
- **End-to-end `InvestmentSystem::invest`** (next-best fallback when seed is missing/unaffordable, bond raising including seed cost, world-unchanged refusal, `weigh_new_uses` dropping a seedless farm).
- **`repurpose` with pre-existing grain in `InputStore`** (`seed == 0` / partial seed) and the `repurpose_cost == cash` boundary (Finding #3).
- **Multi-village shared-market `apply_boom` with tight cash** and the **`apply_boom` fallback loop** (`effects.rs:261-265`).
- **`SubsidySystem::site` affordability boundary** (`state_excess == cost + plot + seed - 1`).
- **`InventoryBasis`, group statements, and company-tax books on bought seed** (including `haul > 0` and external vs same-group seller).
- **Player seed supply path** (`RepurposeFacility` + `ConsignGoods` + `MoveFacilityCash` + `step()`).
- **Cloud-deferred checks still unrun:** `cargo clippy`, `free_seed1_year_leaves_no_new_farm_without_seed`, full default test suite, fullscale quote-count measurement.

END OF REVIEW
