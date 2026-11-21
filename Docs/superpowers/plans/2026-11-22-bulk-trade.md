# Bulk Trade Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Built by Codex (planner reviews).

**Goal:** Year-3 raw price convergence reaches the spec's 80% on free-mode seeds 1-3 by making heavy cheap raws worth carrying: a bigger vehicle pays less per unit (Proposal A), and processors can be built at glut towns (Proposal B step 2).

**Architecture:**
- Today a merchant's per-unit carriage is `route per-unit charge x vehicle cost multiplier`, so a wagon (cost 1.8, capacity 3.0) pays 1.8 per unit, more than a cart. Real carriers get cheaper per unit as they get bigger.
- New rule: per-unit carriage = `route per-unit charge x (vehicle cost multiplier / vehicle capacity multiplier)`. The per-trip base fee stays `x cost multiplier`. Upkeep (`job.rs upkeep`) and danger stay on the cost multiplier.

  | Vehicle | capacity | cost | per-unit factor now | per-unit factor new |
  |---|---|---|---|---|
  | pack animal (vehicle0) | 0.5 | 0.6 | 0.6 | 1.2 |
  | cart (vehicle1) | 1.0 | 1.0 | 1.0 | 1.0 |
  | wagon (vehicle2) | 3.0 | 1.8 | 1.8 | 0.6 |

- Investment: the per-node cap `investment.max_per_node` (24) counts only non-primary facilities, so primaries stop blocking processors at the four capped glut towns (probe: 26-40 facilities, cap reached from turn 52).
- Then measure, with one allowed lever (wagon share).

**Tech Stack:** Rust workspace `engine/` (fes-data, fes-sim, fes-golden, fes-wasm); TypeScript web app `web/`.

**Spec:** `Docs/superpowers/specs/2026-11-22-bulk-trade-proposal.ko.md` (user-approved: Proposal A, with Proposal B step 2 folded in). Success test: `Docs/superpowers/specs/2026-11-15-economy-flow-design.md` section 9. Probe: `.superpowers/sdd/2026-11-22-stock-decay/b-processor-probe.md`.

**Baseline at de5a7da (free mode, seeds 1/2/3):**
- Year-3 price gaps pass 97 / 99 / 93 of 140 (target 112; 80%).
- Later-year bankruptcy worst 0.6 / 1.2 / 0.9% (limit 20%); year-1 0 / 0 / 0% (limit 10%).
- Carts at year 5: 577 / 597 / 350.
- Arrival gaps (`living_start`): 41.4 / 40.7 / 37.1% (at least 30%).
- Consignment dry weeks [(32,1),(687,1),(719,1)].

**Rulings:**

| Question | Ruling |
|---|---|
| Which vehicles get the new rule | All three, pack animals included (0.6 / 0.5 = 1.2 per unit; the real world: small carriers cost more per unit). No special case unless a criterion breaks (Task 3 measures poor merchants, class3, who use packs). |
| Where the factor lives | A new static `vehicle_unit: Vec<i64>` (raw Fx) in `merchants/statics.rs`: `unit = cost_raw * ONE_RAW / capacity_raw`, one division at build time, no config key. A new `vehicle_unit_cost(a)` helper beside `vehicle_cost(a)` in `job_trip.rs`. The base fee, upkeep, danger and premium keep `vehicle_cost`. |
| Aggregate (undetailed) merchants | `AggregatePool` gets `vehicle_unit: Vec<i64>`, the per-node mean of the groups' unit factors (same loop and `/ groups` as `vehicle_cost`). `flow_job.rs` (`vehicle_cost_raw` renamed `vehicle_unit_raw`) and `flow_requests.rs road()` use it for the per-unit charge. Both use the vehicle only for the per-unit charge. |
| The player | Unchanged. The player's quote (`commands/travel.rs quote`, `TravelCosts.per_unit_charge`) has no vehicle multiplier: it prices the reference cart (cost 1.0 / capacity 1.0 = factor 1.0). DEC-015 ("merchants pay the same costs as the player") therefore holds exactly for a cart; a wagon or pack merchant deviates by its vehicle, as it already did for the base fee. A player-owned wagon is a separate feature, not in this plan. |
| Investment cap | Reuse `investment.max_per_node` (24) and count only non-primary facilities against it. Reason: no new config key, no `parity.rs` or CSV schema change, and the cap keeps a clear meaning (limit on processors and other secondary buildings). Primaries are already limited by free plots (`weigh_new_facilities`). A new key would only add a second number to tune. `planned` land projects still count. |
| Same-type guard | Not added. The probe's guard ("at most one new facility of the same def per node per year") is not needed: `investment.projects_per_node` (2) already limits new projects per node per year, and the `wanted()` gates and the 8-year payback stay unchanged. Task 3 prints facilities built per glut town; add the guard only if a (node, def) pair gains 3+ facilities in one year in the measured runs. |
| Lever | Wagon share only: `merchants.classN.vehicle` in `data/free/config.csv` (and `data/fullscale/config.csv`), at most 6 full runs, adopted only if every criterion holds. |
| Criterion | If year-3 reaches 80% (112 of 140) on all seeds, `price gaps` becomes asserted (`OPEN` empty). Otherwise it stays `OPEN` with the numbers. |

## Global Constraints

- **Allowed changes:**
  - The per-unit carriage rule (Task 1) and the investment cap count (Task 2).
  - The `merchants.classN.vehicle` entries of `data/free/config.csv` and `data/fullscale/config.csv` (Task 3 lever only), plus comments next to the keys named in Tasks 1 and 2.
  - The `OPEN` list and comments of `economy_health.rs` and `living_start.rs`.
  - Scenario warm-ups (only if a scenario golden drops below 1.3 x target).
  - Nothing else in economy rules, config or catalogue numbers. In particular no vehicle cost or capacity values.
- **Success test (spec 9, unchanged):**
  - Year-1 bankruptcies under 10%.
  - No later year above 20%.
  - Bread, clothes and hand tools traded every year.
  - The cart chain produces.
  - At least 80% of year-3 (pair, good) raw price entries pass.
  - Bench worst under 500 ms (web/bench/ceiling.json).
- **Living start (spec 6):** arrival gaps above the trade band stay at or above 30% on seeds 1-3.
- **Fixtures:** re-records are approved. Re-record once per result-changing task. Tasks 1 and 2 both change results, but their effect is judged together, so the ruling is: **re-record once, in Task 3**. Tasks 1 and 2 run only their own tests and the non-golden gates (fmt, clippy, wasm check, length script); Task 3 runs the full set.
  - engine: `cd engine; cargo run --release -p fes-golden -- record --fixtures fixtures --all`;
  - web: the `write_web_fixtures` test.
  - Say which fixtures changed and why.
- **Engine gates** (`RUST_TEST_THREADS=1`, `CARGO_BUILD_JOBS=4`; run one cargo command at a time, long commands alone; Git Bash for the length script):
  - `cargo fmt --check`;
  - `cargo clippy --all-targets --all-features -- -D warnings`;
  - `cargo test --release --all-features --no-fail-fast`;
  - `cargo check -p fes-sim --target wasm32-unknown-unknown`;
  - `bash scripts/check_file_length.sh` (1,000 lines max per .rs file; `job_search.rs`, `job_trip.rs`, `investment.rs` must stay under);
  - all seven fes-golden checks: default, `--steps`, and `--runs` for Default_Seed2, Default_Seed3, NoBills, Default_Seed1_ThirtyYears `--until 520`, and Default_Seed1_Living.
- **Web gates** (in `web/`; wasm-bindgen 0.2.100 from `.superpowers/sdd/2026-11-16-living-start/task-11b-tools/wasm-bindgen-0.2.100-x86_64-pc-windows-msvc` on a process-local PATH):
  - `npm run lint`;
  - `npm run wasm`;
  - `npm run typecheck`;
  - `BROWSER_CHANNEL=chrome npx vitest run --no-file-parallelism`;
  - `BROWSER_CHANNEL=chrome npm run test:ui`;
  - `npm run build`, then `BROWSER_CHANNEL=chrome npm run capture` (capture uses dist);
  - `BROWSER_CHANNEL=chrome npm run smoke`.
- **Scenario goldens:** each scenario golden must stay at least 1.3 x its target. Only warm-ups (`data/scenarios/*.ron` `warmup_weeks`) may change to fix a shortfall: the shortest value that clears it. Then update the scenario pins, web goldens and the `web/scripts/capture.mjs` score.
- **Bench:** run last and alone: `web/bench`: `npm run wasm; node run-bench.mjs`. The host is slower now, so compare to a same-host back-to-back baseline: build and run the bench at HEAD de5a7da first (before Task 1 is merged into the working tree, or from a scratch copy of the tree at de5a7da), then with the change, three runs each. Report both worst numbers against 500 ms. Pass if the change adds no more than 3% over the baseline.
- **Git:**
  - Commit by path only (`git add -- <paths>; git commit -- <paths>`); never `git add -A`.
  - Never stage `Packages/`, `ProjectSettings/`, `.serena/`, `.superpowers/`, `Docs/superpowers/plans/2026-11-11-ui-assets*`, `Docs/assets/*`, `web/public/assets/*` or `web/scripts/pixel-fit.mjs`.
  - No push. Never stash, reset or switch branches.
  - Add a Co-Authored-By trailer for the builder's model.
- **Code and text:**
  - English code.
  - Player-facing text, if any changes, in all 21 languages (none expected).

## Review Focus

1. **Per-unit rule everywhere.** Every place that prices a merchant's per-unit carriage uses the unit factor, none uses the cost factor for it, and the base fee still uses the cost factor: `weigh_unit`, `beyond`, `carry_worth`, `walk`, `trip_charges`, `flow_job::flow`, `flow_requests::road`. A planned cost and the charged fee agree. Tests `wagon_pays_0_6_of_a_cart_per_unit`, `charge_matches_the_search` (Task 1).
2. **Money and packs.** Only the amount of an existing payment changes; no coin is created. `coin_conservation` and `money_is_conserved_with_consignment` stay green. Pack animals pay 1.2 and the effect on poor merchants (class3) is measured (Tasks 1 and 3).
3. **Cap ignores primaries.** Only non-primary facilities count; planned land projects still count; closed (level 0) facilities still free their place. Tests `cap_ignores_primaries`, `cap_counts_processors` (Task 2).
4. **Aggregate and detailed agree.** Detailed and aggregate merchants use the same factor definition (aggregate = per-node mean); the `systems_merchants` aggregate-flow test uses the renamed field (Task 1).
5. **Adoption on numbers.** The lever and the `price gaps` assertion are adopted only on measured numbers (every criterion holds on all seeds); the same-host bench is compared to the baseline; fixtures are re-recorded once with reasons (Task 3).

---

### Task 1: Vehicle economies of scale (per-unit carriage)

**Files:**
- Modify: `engine/fes-sim/src/agents/merchants/statics.rs`: new `pub vehicle_unit: Vec<i64>`, filled with `unit_factor(cost.raw(), capacity.raw())` per vehicle from `merchant_vehicle_cost` and `merchant_vehicle_capacity`.
- Modify: `engine/fes-sim/src/agents/merchants/job.rs` (the globals struct next to `vehicle_cost`, ~L133: add `pub vehicle_unit: &'a [i64]`) and `system.rs` (~L421: `vehicle_unit: &statics.vehicle_unit`).
- Modify: `engine/fes-sim/src/agents/merchants/job_trip.rs`:
  - add `pub(super) fn vehicle_unit_cost(&self, a: usize) -> i64`;
  - in `trip_charges` (~L113-115) the fee becomes `Fx::mul_int_raw(base, self.vehicle_cost(a)) + Fx::mul_int_raw(units, Fx::round_shift(self.p.route_cost_raw[u(route)].wrapping_mul(self.vehicle_unit_cost(a))))`. Use the same rounding order as the search's `per_unit_raw` (round per unit first, then multiply by units).
- Modify: `engine/fes-sim/src/agents/merchants/job_search.rs`: `weigh_unit` (~L288) `per_unit_raw` uses `vehicle_unit_cost`, `base_fee` keeps `vehicle_cost`; `beyond` (~L390) `carriage` uses `vehicle_unit_cost`.
- Modify: `engine/fes-sim/src/agents/merchants/job_carry.rs` (`carry_worth` ~L47): the base fee keeps `vehicle`, the per-unit term `units x route_cost_raw` uses the unit factor.
- Modify: `engine/fes-sim/src/agents/merchants/job_requests.rs` (`walk` ~L186): `leg.fixed` keeps `vehicle`, `leg.unit_raw` uses the unit factor.
- Modify: `engine/fes-sim/src/agents/merchants/aggregate.rs`: `pub vehicle_unit: Vec<i64>` in the pool, sized and reset with `vehicle_cost` and `vehicle_danger` (~L50 loop), summed per group like `vehicle_cost` (~L82), divided by `groups[n]` (~L96), passed to the flow inputs at ~L149 as `vehicle_unit_raw: &pool.vehicle_unit`.
- Modify: `engine/fes-sim/src/agents/merchants/flow_job.rs` (L28 field `vehicle_cost_raw` renamed `vehicle_unit_raw`; L151 uses it) and `flow_requests.rs` (`road()` L190 uses `self.pool.vehicle_unit`).
- Modify: `engine/fes-sim/tests/systems_merchants.rs` (L437: `vehicle_unit_raw: &[one, one]`).
- Do not touch: `job.rs upkeep` (cost), `vehicle_danger`, `vehicle_premium`, the player's `commands/travel.rs`.
- Modify: `data/free/config.csv`, `data/fullscale/config.csv`: a comment above `merchants.vehicle0.capacity_permille` ("Per-unit carriage = route charge x cost / capacity; the per-trip fee x cost (DEC-139)"). No value changes.
- Test: create `engine/fes-sim/tests/bulk_carriage.rs` (`mod common;` like `consignment.rs`).

**Interfaces:**
- Produces:
  - `pub fn unit_factor(cost_raw: i64, capacity_raw: i64) -> i64` in `statics.rs`: `cost_raw * Fx::ONE_RAW / capacity_raw` (i64, integer division); `cost_raw` when `capacity_raw <= 0`.
  - `MerchantStatics::vehicle_unit: Vec<i64>`; shipped config gives pack 1.2, cart 1.0, wagon 0.6 (times `ONE_RAW`).
  - `Charges.fee` = `mul_int(base, cost) + units x round(route_cost_raw x unit)`.

- [ ] **Step 1: Write the failing tests** in `bulk_carriage.rs`:
  - `unit_factor_matches_the_table`: with the shipped config raws, `unit_factor` gives 1.2, 1.0 and 0.6 (compare raws to `Fx::from_permille(1200)`, `1000`, `600`).
  - `capacity_zero_falls_back_to_cost`: `unit_factor(1800, 0) == 1800`.
  - Sim tests (build the sample world, take a detailed merchant, give it the same load on the same route, set `agents.vehicle[a]` to each id):
    - `wagon_pays_0_6_of_a_cart_per_unit`: `fee(wagon) - 1.8 x base == 0.6 x (fee(cart) - base)` within 1 coin of rounding.
    - `pack_pays_1_2_of_a_cart_per_unit`: the same with vehicle0 and 1.2 (`fee(pack) - 0.6 x base`).
    - `base_fee_still_scales_with_cost`: a 0-unit load: `fee(wagon) == 1.8 x base`, `fee(pack) == 0.6 x base`, `fee(cart) == base`.
    - `charge_matches_the_search`: for a profitable trip, `carry_worth`'s cost equals `trip_charges.fee + tolls` for the same rows.
    - `aggregate_pool_means_the_unit_factor`: two groups in one node, a wagon (0.6) and a pack (1.2): `vehicle_unit[n] == 0.9`.
    - `money_is_conserved_with_wagons`: `assert_conserved` over 26 turns with every class set to wagons.
- [ ] **Step 2:** Run `cargo test --release -p fes-sim --test bulk_carriage`. It fails: `unit_factor` and the field are not defined.
- [ ] **Step 3:** Implement the statics, the helper and every call site above. After the edit `grep -rn "vehicle_cost" engine/fes-sim/src/agents/merchants` shows `vehicle_cost` only for the base fee, upkeep and the aggregate pool's own sum. Keep every file under 1,000 lines.
- [ ] **Step 4:** Run the new tests (they pass), then `--test systems_merchants`, `--test coin_conservation`, `--test requests_merchants`, `--test requests_aggregate`, `--test merchant_sales`, `--test price_gap_band`. Golden hashes and `economy_health` numbers change by design; do not re-record yet.
- [ ] **Step 5:** Run `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo check -p fes-sim --target wasm32-unknown-unknown`, `bash scripts/check_file_length.sh`.
- [ ] **Step 6:** Commit "Merchants: per-unit carriage falls with vehicle capacity" (paths above).

### Task 2: Investment cap counts processors only

**Files:**
- Modify: `engine/fes-sim/src/agents/investment.rs`:
  - add `pub fn counts_toward_node_cap(tier: IndustryTier) -> bool { tier != IndustryTier::Primary }`;
  - `weigh_expansions` (L283) counts a live facility (`level > 0`) only when `counts_toward_node_cap(self.db.facilities[facilities.def_index[f] as usize].tier)`, before the group/owner `continue`; the expansion rules are unchanged;
  - `invest` (L245) keeps `if count + planned < config.investment_max_per_node`.
- Modify: `data/free/config.csv`, `data/fullscale/config.csv`: the comment above `investment.max_per_node` says it counts non-primary facilities (value stays 24).
- Test: create `engine/fes-sim/tests/investment_cap.rs`.

**Interfaces:**
- Produces: `counts_toward_node_cap(tier: IndustryTier) -> bool` (primary false; secondary and tertiary true). No new config key.

- [ ] **Step 1: Write the failing tests:**
  - `primary_does_not_count_toward_the_cap`: `counts_toward_node_cap(Primary) == false`, `Secondary == true`.
  - `cap_ignores_primaries`: a node with 30 live primary facilities and 3 processors, `investment.max_per_node` 24: one `agents.investment` step still founds a new facility there (a candidate that passes `wanted()` and the payback gate; assert the node's facility count grows).
  - `cap_counts_processors`: the same node with 24 live processors: nothing new is founded.
  - `closed_facilities_free_their_place`: a level-0 processor does not count.
  - `planned_land_projects_still_hold_places`: planned projects plus processors at the cap block a new facility (DEC-135 behaviour).
  - `projects_per_node_still_limits_a_pass`: at most `investment.projects_per_node` (2) new facilities at one node in one pass.
  Follow the setup of `systems_finance_b.rs investment_founds_and_expands` (forced cash for the richest group, forced stocks and prices so `wanted()` passes).
- [ ] **Step 2:** Run `cargo test --release -p fes-sim --test investment_cap`; it fails (`counts_toward_node_cap` missing).
- [ ] **Step 3:** Implement. `investment.rs` must stay under 1,000 lines.
- [ ] **Step 4:** Run the new tests, `--test systems_finance_b`, `--test coin_conservation`, `--test start_spawn`. Do not re-record.
- [ ] **Step 5:** Run fmt, clippy, the wasm check and the length script.
- [ ] **Step 6:** Commit "Investment: the node cap counts processors, not primaries".

### Task 3: Measure, bounded tuning, adopt, re-record, document

**Files:**
- Modify (lever only, if adopted): `data/free/config.csv`, `data/fullscale/config.csv` (`merchants.class0..3.vehicle`).
- Modify: `engine/fes-sim/tests/economy_health.rs` (`OPEN` list at L294 and comments), `engine/fes-sim/tests/living_start.rs` (numbers in comments).
- Modify: `Docs/GDD/03_Decisions.md` (DEC-139: add a dated paragraph with the carriage rule, the cap rule, the class3 numbers and the result; keep the note that the player quote prices the reference cart, DEC-015), `Docs/GDD/systems/SYS_MARKETS.md` (the price-convergence line with the new numbers), `Docs/GDD/systems/SYS_MERCHANTS.md` (line 16, the vehicle sentence: per-unit carriage = route charge x cost / capacity, base fee x cost), `Docs/GDD/CHANGELOG.md` (new dated entry with numbers).
- Modify: re-recorded fixtures, scenario pins, web goldens and the `web/scripts/capture.mjs` score.

- [ ] **Step 1: Measure Tasks 1 and 2 together (run 1).** `cargo test --release -p fes-sim --test economy_health -- --nocapture` and `--test living_start -- --nocapture`. Record per seed: year-3 pass and the A/B/C split (A: one end stock >= 1000 and the other dearer; B: both <= 10; C: the rest); year-1 and later-year bankruptcy; carts by year 5; bread, clothes and hand tools traded each year; arrival gaps (>= 30%); consignment dry weeks.
- [ ] **Step 2: Poor merchants (class3, packs).** From the same runs print, for class3 groups at years 1, 3 and 5: count alive, mean cash, bankruptcies per year, share of trips by packs. Compare to the de5a7da baseline (run the baseline from a scratch copy of the tree at de5a7da). Write the result into DEC-139. Packs stay on the 1.2 rule unless a criterion breaks (bankruptcy limits, bread/clothes/hand tools traded, cart chain, arrival gap). If one breaks and packs are the cause, stop and report to the planner; do not special-case.
- [ ] **Step 3: Same-type guard check.** Print, per glut town (the six in the probe), facilities built per year by type. If one (node, def) pair gains 3 or more in a year, stop and report (the planner adds the guard); otherwise add none.
- [ ] **Step 4: Lever, only if year-3 < 80% on any seed or another criterion fails.** At most 6 full `economy_health` runs in total including run 1. Vary only the wagon share through `merchants.classN.vehicle` (for example class1 -> 2, then class2 -> 2). Adopt the smallest change where every criterion holds on seeds 1-3. If none qualifies, keep the shipped assignment. Record every run (class assignment, pass per seed, A/B/C, other criteria).
- [ ] **Step 5: Assertion.** If year-3 >= 80% on all three seeds, remove `price gaps` from `OPEN` (so `OPEN` is empty) and assert year-3 >= 80%; else keep `OPEN` and write the numbers into the comments. Update the `living_start.rs` comment numbers.
- [ ] **Step 6: Re-record once.** Engine and web fixtures (commands in Global Constraints). Run the scenario tests; any scenario golden below 1.3 x target gets the shortest `warmup_weeks` that clears it. Then update the golden pins, web goldens and the `web/scripts/capture.mjs` score. Re-pin consignment and preview values with a comment saying better or worse. Say which fixtures changed and why.
- [ ] **Step 7:** Run all engine and web gates (one command at a time), then the bench alone: same-host baseline first, then with the change, three runs each; report the worst per run against 500 ms (pass: not more than 3% over the baseline).
- [ ] **Step 8:** Update the four docs listed above (English).
- [ ] **Step 9:** Commit by path "Bulk trade: wagons carry cheaper per unit, processors at glut towns" (config, tests, fixtures, goldens, docs). If the price-gap criterion stays OPEN, use "Bulk trade: wagons carry cheaper per unit, price gaps stay OPEN".

## Not in this plan

- Proposal C (measurement band correction): only by the user's decision after this plan.
- Raw stock decay above rate 0, more merchants, producers closing: ruled out by experiments.
- A player-owned wagon or pack animal (the player quote stays the reference cart).
- Kind B distribution (exclusive raws with no supply in reach): step 3b.
