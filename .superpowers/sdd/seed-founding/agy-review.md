BLOCK

Commit `6fb3ba01` on `49ee4eed` (`.superpowers/sdd/seed-founding/agy.diff`). Read-only review against `brief.md` and `report.md`.

---

## Blockers

### 1. [CRITICAL] `apply_boom` double-counts shared-ancestor seed across villages and skips cash checks, causing a panic in `buy_seed` -> `buy_input` in normal prehistory play
- **Where:** `engine/fes-sim/src/agents/start/history/effects.rs:90-149`, `effects.rs:231-290`; `engine/fes-sim/src/agents/investment.rs:820-852`; `engine/fes-sim/src/agents/production/job/purchase.rs:226-230`
- **Root cause:**
  1. `boom_seeds` (`effects.rs:270-290`) quotes each `(node, def.index)` independently on the unmodified world. When a boom batch (`facilities_min = 2`, `facilities_max = 3` in `data/free/history_events.csv:5`) places farms across two or more villages in the same region (e.g. `v1` has 1 free plot or 1 farm's worth of seed, `v2` takes the remaining slot), both villages share the same parent city `c` (and region market) in their input reach, so `boom_sites` (`effects.rs:108-120`) prices the **same cheapest lots** at `c` for both `v1` and `v2`.
  2. In `apply_boom` (`effects.rs:241-265`), each founding re-quotes `seed_cost(..., 1)` after the previous village has already consumed those lots, adds `seed` to `cost`, and calls `investment::found_facility` **without re-checking `groups.cash[group] >= cost` (or `+ family_stake`)**.
  3. Inside `found_facility` (`investment.rs:820-852`), `transfer(payer, Households(v2), cost - start - seed)` pays building + land first, and `transfer(payer, Facility(id), start + seed)` is silently clamped to the group's remaining cash (`payable()` in `stats/journal.rs:593`). Then `buy_seed` runs unconditionally on the underfunded facility.
- **Concrete play sequence:**
  - Prehistory runs with a `Boom` event (`count = 2`) in a region whose city `c` has two `plains` villages `v1` (1 free plot) and `v2` (1+ free plots), neither holding local grain. City `c` holds 15 `Mid` grain (price 10) and 15 `Best` grain (price 60; `food.best.price_permille = 6000` in `data/free/config.csv:139`) — or elevated `Mid` (25) and `High` (62), or `c` holds 15 `Mid` and the region market holds 15 at a higher price + haul. (`input_grades(Mid)` in `lines.rs:24-30` searches `[Mid, High, Low, Best]`.)
  - `boom_seeds` quotes `v1` for 1 run using `c`'s 15 `Mid` grain (`15 * (10 + h1)`) and quotes `v2` for 1 run using the **same** 15 `Mid` grain (`15 * (10 + h2)`).
  - `boom` (`effects.rs:82`) accepts an investor group whose cash equals (or is within `< 250` of) the combined quoted cost.
  - `apply_boom` founds `v1`, consuming `c`'s 15 `Mid` grain. On `v2`, `seed_cost` now prices the 15 `Best` grain: `+750` coins above the budgeted quote, exceeding `facility_start_cash[Primary] = 500` (`config/defaults.rs:285`).
  - `found_facility` drains building + plot to households, then transfers only `~250` coins to `Facility(id)` instead of `500 + seed2`.
  - `buy_seed` -> `buy_input` (`job/purchase.rs:226-230`) hits **`assert_eq!(value, qty * price, "facility input purchase was fully funded")` and panics**.
  - Even when the seed overrun is smaller than `start` (`500`), `Facility(id)` silently starts below `facility_start_cash` (working cash cannibalized for seed), or `pay_haul` (`job.rs:789-807`) silently accrues unpaid haul `Fee` debt.
  - Separately, if `c` only holds 15 grain total, `boom_seeds` returns `Some` for both `v1` and `v2`, `boom` selects `[v1, v2]` for a `facilities_min = 2` boom, and `apply_boom` founds `v1` then skips `v2` (`continue` at `effects.rs:245`), recording a 1-facility boom below `facilities_min` instead of selecting another place or type (violates `brief.md` rule 6).

### 2. [HIGH] Existing unit test `stats::facility_basis::construction_tests::private_construction_excludes_the_plot_and_working_cash` passes `seed: 0` for `grain_farm` and fails/panics; `found_facility` does not guard against underfunded `seed`
- **Where:** `engine/fes-sim/src/stats/facility_basis.rs:88-126`; `engine/fes-sim/src/agents/investment.rs:775-856`
- **Root cause & play sequence:**
  - `stats/facility_basis.rs:90-91` takes `sample = ctx.world.get::<FacilityTable>()` from `journal_tests::fixture()` (`data/free`, `world_sized_start = 1`, `world_prehistory_weeks = 0`) and uses `(sample.node[0], sample.def_index[0])`.
  - `start::spawn::sized` (`agents/start/spawn.rs:27`) iterates `placements` in `facilities.csv` order (`start/demand.rs:145-169`), where index `0` is `grain_farm` (`data/free/facilities.csv:3`), which requires 15 grain as seed (`needs_seed == true`).
  - Commit `6fb3ba01` updated `stats/facility_basis.rs:108` to pass `seed: 0` to `found_facility` (and `report.md:69-71` confirms this test was never run).
  - Inside `found_facility` (`investment.rs:845-852`), `Facility(f)` receives only `working_cash + 0` (`500` coins) and unconditionally calls `buy_seed(world, services, db, f)`:
    - If `node`'s reach has `< 15` grain, `buy_seed` panics at `job/seed.rs:78` (`assert_eq!(left, 0, "the seed was in reach")`).
    - If `15 * price > 500`, `buy_seed` panics at `job/purchase.rs:226` (`assert_eq!(value, qty * price)`).
    - Even if `15 * price <= 500` (e.g. `150` coins at anchor price `10`), `Facility(f).cash` drops to `350 != working_cash`, breaking `assert_eq!(ctx.world.get::<FacilityTable>().cash[f], working_cash)` (`facility_basis.rs:116`) **and** `assert_eq!(statement.cash_flow.operating, 0)` (`facility_basis.rs:125`).
  - More generally, `found_facility` accepts an arbitrary `Founding.seed: i64` without verifying `seed` matches the quote or that `Facility(id)` holds enough cash before mutating `LandState`, `GroupTable`, `HouseholdCash`, and `FacilityTable`, so any caller passing `seed: 0` (or a stale `seed`) for a `needs_seed` type panics mid-founding after mutating the world.

---

## High / Non-Blocking Findings

### 3. [HIGH — Performance / Turn-Budget Risk] `seed_cost` does $O(F)$ work and ~1 MB of transient allocations per quote, called ~800–2,300 times on a single fullscale new-year turn
- **Where:** `engine/fes-sim/src/agents/production/seed.rs:95-209`; `engine/fes-sim/src/agents/production/lines.rs:465-492`; `engine/fes-sim/src/agents/investment.rs:536-578`; `engine/fes-sim/src/agents/subsidies.rs:452-484`; `engine/fes-sim/src/agents/state_projects.rs:305-336`
- **Cost per single `seed_cost` call:**
  1. `lines_of_one` (`lines.rs:483`) calls `facility_uses(db, facilities)` (`lines.rs:231-248`), scanning **every facility $F$ in the world** to build an `IntSet<(i32, i32)>` that `seed_cost` never reads (`facility_uses` is only used by `output_market_uncached`, never by input reach `add_grade_markets`). It also allocates `b.out.start = vec![0; at + 1]` ($8F$ bytes).
  2. `TakenColumns::take` (`production/mod.rs:259-297`) builds `household_account_node` ($N$ nodes) and `SovereignPurses::take` (scans $N$ nobles + nations) and moves 18 components out and back.
  3. `with_job` (`seed.rs:135-148`) clones 5 full `FacilityTable` columns (`node, owner, group, level, efficiency`: $24F$ bytes) and allocates 4 full `i64` scratch columns ($32F$ bytes).
  - Total per quote: ~$64F$ bytes (~1 MB at $F \approx 15{,}000$) + a full $O(F)$ scan and hash-set build + $O(N)$ `TakenColumns` churn.
- **Quote count on `data/fullscale` (`map_nodes.csv`: 1,580 nodes = 5 continents, 25 nations, 50 regions, 250 cities, 1,250 villages, ~400 `plains` villages; 2 seed types `grain_farm` & `produce_farm`):**
  - **Ordinary weeks (51 of 52):** 0 quotes in `InvestmentSystem` and `SubsidySystem`; 0–25 in `StateProjectSystem::finish` (typically 0–3/week).
  - **New-year turn (`turn % 52 == 0, turn > 0`, counted in rule 16's worst-turn `< 1.0 s` limit):**
    - `InvestmentSystem::seed_costs` runs on every `plains` village with `free(node) > 0` **even when `cash <= 0`** (`investment.rs:308`, before checking affordability), up to `investment_projects_per_node = 2` passes × 2 seed types = **~700–1,800 quotes** (plus any repurposable facilities).
    - `SubsidySystem::site` (up to `subsidy_max_per_nation = 2` × 25 nations = 50 policies; whenever a policy covers `grain` or `produce`, scans the nation's running-minimum necessity-short plains villages): **~50–500 quotes**.
    - `StateProjectSystem::site_on_land` (25 nations × 1 farmland project × 2 seed types): **up to 50 quotes**.
    - **Total: ~800–2,300 quotes in one turn** = ~12M–35M `facility_uses` iterations + ~0.8–2.3 GB of transient heap allocations on a single turn. Fullscale was not measured (`report.md:99`).
- **Fix direction:** A read-only quote does not need `TakenColumns`, cloned `FacilityTable` columns, scratch vectors, or `facility_uses`; resolving only the seed line's `(good, cell, haul)` list (`add_grade_markets`) and reading `MarketStore::buyable_units` + `InputStore::held` directly eliminates both the $O(F)$ scan and all `O(F)` allocations. Also skip `seed_costs` in `InvestmentSystem` when `cash <= 0`.

### 4. [MEDIUM — Waiting-Feature Requirements] What state-farm waiting needs in `state_projects.rs`
Per brief, waiting week-by-week for seed at opening is already decided for the next step; noting only what the current code needs for it:
- **Where:** `engine/fes-sim/src/agents/state_projects.rs:163-174`, `475-503`, `506-558`
- **What waiting needs:**
  1. `finish()` (`state_projects.rs:482`) currently removes the project from `DevelopmentState.projects` **before** calling `open_facility(&p)`, and `open_facility` (`state_projects.rs:508-527`) increments `land_level`, `land.plots`, `land.used`, and stakes a new `KIND_PRIVATE_ENTERPRISE` family **before** checking `seed_cost` and `BankState.reserve[nation] >= start + seed` (`state_projects.rs:530-534`). For waiting, both the `seed_cost` check and the full reserve check (including `family_start_cash` when `family_at_node(world, p.node) < 0`) must run **before** removing the project or mutating land/families; otherwise a waiting project either loses its queue entry or repeatedly expands land/stakes families every week.
  2. `next_to_start` (`state_projects.rs:163-174`) returns `None` while any project of that nation has `done_turn >= 0`. Keeping a waiting farm in `projects` with `done_turn >= 0` will block that nation from starting any other planned project (roads, harbors, mines) until seed appears — decide explicitly whether waiting should block or not.
  3. Also note `neediest_land` (`state_projects.rs:350-377`) checks `some_type_fits` without checking seed availability; on shipped data `fibre_farm` fits `plains` without seed so `site_on_land` always has a fallback, but on custom data where every farm on a terrain needs seed, a seedless neediest village would drop the entire farmland project instead of picking the next-neediest village.

### 5. [MEDIUM — Pre-existing Interaction & Edge Cases]
- **`InvestmentSystem::wanted` vs input reach (`engine/fes-sim/src/agents/investment.rs:744-756`):** Pre-existing `wanted()` checks `markets.stock[cell] + markets.owned_units(cell) >= 15` only in the **nearest** cell of the recipe's exact grade (`Mid`). If a village has 0 `Mid` grain locally while its parent city (in input reach) has 2,000 `Mid` grain, or the village holds 50 `Low` grain, `wanted()` rejects `grain_farm` before `seed_costs` ever runs. Not introduced by this diff, but limits when private investment can actually use ancestor-market or alternate-grade seed.
- **Unobserved haul in `ProductionEvidence` (`engine/fes-sim/src/agents/production/job/seed.rs:95`):** `pay_haul` is called with `&mut |_| {}`, so haul on seed purchases transfers `TransferKind::Fee` in the journal (and is deducted in company tax and included in `InputStore` book/group basis, excluded from `tax_raw` via `operating_expense` — no double deduction), but is omitted from `ProductionEvidence` (`FacilityHaul`/`TransportOutput`/`TransportPaid`). Matches builder's Decision #5; harmless for current invariants.
- **Legacy negative `facilities.cash[f]` on repurpose (`engine/fes-sim/src/agents/investment.rs:590-600`):** In a loaded legacy save with `facilities.cash[f] < 0`, transferring `project.seed` leaves `cash[f] < project.seed`, which would panic in `buy_seed` -> `buy_input`. Cannot happen in fresh Rust-engine play (where `payable()` clamps balances at `>= 0`).
- **Config `request_store_cap_weeks == 0` (`engine/fes-sim/src/agents/production/job/seed.rs:104`):** `assert_eq!(rest, 0)` assumes `request_store_cap_weeks >= 1` (`8` in shipped configs).
- **`report.md` factual inaccuracy on player path (`report.md:48`):** Claims *"the player can consign grain under the facility's title"*. `ConsignGoods` (`engine/fes-sim/src/commands/trade/consignment.rs:33-35`) always consigns under `Account::Player(continent)`, never `Account::Facility(f)`. The player supply path still works as required by `brief.md` item 5 because `ProductionJob::eligible_owner` (`job.rs:463-465`) admits `Account::Player(home)`, so a player farm buys from the player's consigned lot using its own cash (funded via `MoveFacilityCash`).

---

## Checklist Verification (Items 1–5 Summary)
- **1. Coins/goods conservation & accounting:** Verified for `buy_seed` / `stock_seed` when fully funded: coins conserve through `journal.transfer_buffered`, goods conserve between `MarketStore` and `InputStore`, `InventoryBasis` carries `paid + haul` for book/group and `paid * Fx::ONE_RAW` for `LotTax` (no double tax deduction of haul `Fee`), `IncomeTaxState` runs before `InvestmentSystem`/`SubsidySystem`/`StateProjectSystem` so new facilities start their books at `start` cash (post-`buy_seed`) and repurposed facilities net to zero cash delta. **Broken** on underfunded `apply_boom` (Blocker 1) and `seed: 0` caller `stats::facility_basis` (Blocker 2).
- **2. Quote vs purchase:** Matches in `InvestmentSystem` (re-quoted per project in `invest_at`), `SubsidySystem` (quoted per policy in `open_producer`), and `StateProjectSystem` (quoted at opening). **Diverges and panics** in multi-node `apply_boom` (Blocker 1) and unguarded `found_facility` callers passing `seed: 0` (Blocker 2).
- **3. Paths & non-seed types:** All NPC founding/conversion paths (`Investment::found`, `Investment::repurpose`, `apply_boom`, `state_projects`, `subsidies`) are wired; non-seed types return `Some(0)` / `0` with unchanged logic; player `commands/facility.rs` is unchanged.
- **4. `TakenColumns` & non-existent row:** `FacilityTable::count()` reads `node.len()` (untaken), `cash` is resized for the job and truncated back to `count` before `restore()`, `InputStore::held` does not resize `rows` on read, `LinesCache` keys on `facility_node/def/level` so new/repurposed facilities invalidate it cleanly, and `&mut WorldState` prevents concurrent jobs. Note: no `Drop` guard on `TakenColumns`, so a panic inside `with_job` leaves `world` hollowed out if caught.
- **5. Determinism, save/load, overflow/div0, fullscale cost:** No RNG draws added or moved; `seed_cost` is a pure read; `InputStore` version 2 saves/loads `InventoryBasis` validly; `units >= 1` avoids div-by-zero in `allocate`; no `i32`/`i64` overflow in normal play; fullscale new-year quote cost is a major concern (Finding 3).

---

## Test Audit (Item 6)

### Tests that can pass without the change (or skip their assertions)
1. **`engine/fes-sim/src/agents/start/history/effects_seed_tests.rs:42-49` (`a_farm_boom_takes_only_places_with_seed_and_prices_it`):** The cost-pricing assertion is wrapped in `if plain == places { assert_eq!(cost, unseeded + need * price, ...); }`. Whenever `plain != places`, the seed-pricing check is silently skipped.
2. **`engine/fes-sim/src/agents/start/history/effects_seed_tests.rs:51-66` (`without_seed_a_boom_founds_no_farm`):** Wraps the assertion in `if let Some((_, def, _)) = boom(...)` without verifying that `boom` with `None` *would* have chosen the grain farm; passes vacuously if `boom` returns `None` or picks another type.
3. **`engine/fes-sim/src/agents/state_projects_seed_tests.rs:30-48` (`farmland_without_seed_in_reach_takes_no_farm_needing_it`):** Does not verify that the grain farm *would* have been selected when seed is in reach; passes without the change if another farm type (e.g. `produce_farm`, `fibre_farm`, `ranch`) had higher `output_dearness` or `neediest_land` lacked `plains`.
4. **`engine/fes-sim/src/agents/subsidies_seed_tests.rs:39-57` (`a_subsidised_farm_stands_only_with_seed_and_buys_it`):** All positive assertions (`seed > 0`, facility added, `held_seed == need`, coin & goods conservation) are guarded by `if site >= 0`, silently skipping them if `site == -1`.
5. **`engine/fes-sim/src/agents/investment/seed_tests.rs:62-71` (`seed_costs_leave_the_world_unchanged`):** Passes `group = -1`, so the repurpose (`uses`) branch of `seed_costs` is never exercised.

### Rules in `brief.md` with no test
- **Multi-node / end-to-end `apply_boom`** (never called in any test; missed Blocker 1 and fallback to another type/place or `None`).
- **Haul > 0 (ancestor-market seed purchase):** Every test places the seller at the farm's own village (`haul == 0`); road fees, haul basis, and company-tax haul handling are untested.
- **End-to-end `InvestmentSystem::invest`:** No test runs `invest()` to verify next-best project fallback when a farm drops out (for founding or repurposing), or world-unchanged refusal when no fallback exists, or bond raising with seed cost.
- **Affordability boundaries** for `repurpose` (`weigh_new_uses`), `boom`, and `subsidies::site` (`can_build` 1 coin short of `cost + plot + seed`).
- **Repurpose with existing store / own shelf lots** and **`weigh_new_uses` dropping a seedless farm**.
- **Group statements & company-tax books** for seed purchases (external vs same-group seller, quarterly taxpayer), plus fixing the broken `stats::facility_basis::construction_tests`.
- **Non-seed type unchanged end-to-end** (only `seed_cost == Some(0)` is tested).
- **Player seed supply** (`RepurposeFacility` + `ConsignGoods` + `MoveFacilityCash` + `step()`).
- **`free_seed1_year_leaves_no_new_farm_without_seed`** and **clippy / default suite** (never run in `report.md`).

### Universal properties that should hold for all inputs
1. **Coin conservation & journal reconciliation:** For every quote and every founding/conversion path, per-continent `Account::balances(world)` sum is invariant and every balance delta reconciles with `world.journal.records()`.
2. **Goods conservation:** For every base good (summed across all 4 grades), `MarketStore` owned units + `InputStore` held + `CargoTable` + `RequestBoard` flights is invariant.
3. **Pure read-only quotes & refusals:** `seed_cost`, `Investor::seed_costs`, `boom_seeds`, and any refused founding/conversion leave `sim.save()` byte-for-byte identical.
4. **Exact quote = actual spend:** Whenever `seed_cost(site, 1) == Some(q)` and no intervening market/store mutation occurs, `buy_seed` spends exactly `q` coins, leaves `Facility.cash` at `start` (or pre-repurpose cash), adds zero unpaid haul accruals, and never panics.
5. **All-or-nothing seed fill:** After any founding or NPC conversion of a `needs_seed` type, either the facility was not founded/converted, or every seed line holds `>= units(k, level1_capacity)` in `InputStore` (exact `need` transferred from reach shelves; never partial, never empty).
6. **Batch affordability & reach soundness (`apply_boom`):** For every facility actually founded in a boom, the investor's live cash covers `building + start + plot + actual_seed (+ family_stake)`, and a boom either founds at least `facilities_min` valid seeded facilities or falls back to another candidate / `None`.
7. **Basis & tax invariance:** Bought seed lots have `book == paid + haul`, `group == paid + haul` (external) or carried group cost + haul (internal), and `tax_raw == paid * Fx::ONE_RAW` (external under company tax, haul deducted once as `Fee`); group net assets are unchanged by the cash-to-seed swap.
8. **Non-seed invariance:** For every `!needs_seed` type, `seed_cost == Some(0)`, `buy_seed == 0`, and founding/repurposing state matches pre-change behavior.
9. **Determinism & save/load equivalence:** Identical seeds produce identical hashes; saving and reloading immediately after a seeded founding/conversion produces bit-identical subsequent turns.

END OF REVIEW
