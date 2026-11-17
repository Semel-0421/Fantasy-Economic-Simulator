# Living start — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An era-1 world starts as an unbalanced, running economy sized to demand, with a year of prehistory and a
few history events, and the player joins at its end.

**Architecture:** A build-time demand solver sizes facilities per region (city + villages); starting cash, stock
and noble purses are seeded from it out of the existing money supply; a prehistory runs the normal pipeline for
`world.prehistory_weeks` with seeded history events, then the player is placed. All behind config, flipped on for
free mode and full scale in the last task.

**Tech Stack:** Rust workspace `engine/` (fes-data, fes-sim, fes-wasm, fes-golden), TypeScript web app `web/`.

**Spec:** `Docs/superpowers/specs/2026-11-16-living-start-design.md` (approved 2026-11-16). Executors read it.

**Executor:** Sonnet subagents, one per task, with a fresh reviewer per task (the user's standing choice).

## Global Constraints

- Branch `rust-port`, shared checkout. Commit by path (`git add -- <paths>`, `git commit -- <paths>`); never
  `git add -A`; never stage `Packages/`, `ProjectSettings/`, `.serena/`, `.superpowers/`, build output. Do not push.
- Commit trailer: `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`. Code, comments, reports in English.
- Determinism: same map, seed, config and commands give the same hashes; seeded choices use `DetRandom::for_key`.
- Engine gate per task (in `engine/`): `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo test --release --all-features --no-fail-fast`, `cargo check -p fes-sim --target wasm32-unknown-unknown`,
  `bash scripts/check_file_length.sh`, the four `fes-golden check` commands of `.github/workflows/engine.yml`.
- Until Task 8 the new path is off by default (`world.sized_start` 0, `world.prehistory_weeks` 0): Tasks 1-7 must
  leave every fixture unchanged. Task 8 flips it on and re-records.
- New config keys in `data/free/config.csv` and `data/fullscale/config.csv` with `[Draft]` comments, plus the config
  struct/defaults/validation pattern of `fes-data/src/config/`.
- New saved state is a `Component` with a stable key, version 1.
- Money is never minted: the continent money supply (`initial_coin_supply`) is unchanged; new holdings are held out
  first like `other_money` (spec 7.3).
- Web gate when `web/` changes: `npm run lint`, `npm run typecheck`, `BROWSER_CHANNEL=chrome npx vitest run
  --no-file-parallelism`, `npm run build`. No new dependencies.
- GDD: each task that adds a rule adds a `[Draft]` line to the named system file; Task 8 adds DEC-139 to
  `Docs/GDD/03_Decisions.md`.

## Review Focus

1. Sized start with a region that has no terrain for a needed good: no facility of it there, no panic, the region
   is an importer. Test in Task 3.
2. Money held out for facility cash, purses and stock: each continent's total money equals `initial_coin_supply`
   before and after seeding. Test in Task 4.
3. A history event that closes the only source of a good on a continent: the economy keeps running (requests,
   imports), nothing panics. Test in Task 6.
4. Saving during the prehistory is impossible (player not placed); saving right after placement and loading
   continues bit for bit. Test in Task 5.
5. `world.sized_start 0` reproduces today's start exactly (old spawn path). Test in Task 3 (hash equals the
   pre-task fixture).

---

### Task 1: Era scale table and config keys

**Files:** Create `data/free/eras.csv`, `data/fullscale/eras.csv`; modify `fes-data` loader (`database.rs`, defs),
`fes-data/src/config/*`, both `config.csv`. Test: `engine/fes-data/tests/eras.rs`.

**Interfaces — Produces:** `pub struct EraScaleDef { era: u8, population_permille: i32, income_permille: i32,
facility_level_cap: i32, merchants_per_level: [i32; 5] }`, `GameDatabase::era_scale(era) -> &EraScaleDef`.
Config: `world.sized_start` (0), `world.prehistory_weeks` (0), `start.facility_cash_weeks` (8),
`start.stock_weeks` (2), `start.noble_purse_weeks` (52), `start.balance_spread_permille` (250),
`start.history_events_min` (2), `start.history_events_max` (4).

- [ ] **Step 1: Failing tests:** `era_one_row_reproduces_today` (multipliers 1000, merchants = today's per-level counts, level cap from data); `all_four_rows_load`; `new_config_keys_have_defaults_and_validate`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement. Era 2-4 rows: copy era 1 values (filled in step 3b).
- [ ] **Step 4:** Engine gate; fixtures unchanged. Commit: `Data: era scale table and living-start config`.

### Task 2: Build-time demand solver

**Files:** Create `engine/fes-sim/src/agents/start/demand.rs` (+ `start/mod.rs`). Test: `engine/fes-sim/tests/start_demand.rs`.

**Interfaces — Produces:** `pub struct Region { city: i32, nodes: Vec<i32> }`, `pub fn regions(nodes: &NodeTable) -> Vec<Region>`
(each city with its descendant villages; nodes above city level belong to no region);
`pub struct StartDemand { /* per region, per good: weekly units */ }` with `pub fn weekly(&self, region: usize, good: i32) -> i64`;
`pub fn solve(db: &GameDatabase, world: &World, era: u8) -> (StartDemand, Vec<Placement>)` where
`pub struct Placement { region: usize, facility_def: i32, count: i32, level: i32 }`.
- Rules (spec 5.1): household demand via `demand_forecast::at_anchor` over region population × era population
  multiplier; industry demand solved from finished goods back to raws (a placement adds its input and aid lines
  to the demand of the nearest region able to make them); count = demand ÷ level-1 weekly output × balance factor,
  rounded half up; balance factor = 1000 permille + terrain affinity/specialty raise + seeded spread within
  ±`start.balance_spread_permille`; no placement where terrain forbids; exclusive specialties sized by
  continental demand. Pure function of data and map.

- [ ] **Step 1: Failing tests:** `regions_group_each_city_with_its_villages`; `household_demand_scales_with_population`; `industry_demand_reaches_raws` (bread demand creates mill and grain-farm placements); `no_placement_without_terrain`; `balance_spread_is_seeded_and_bounded`; `solve_is_deterministic`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; fixtures unchanged (solver not wired). Commit: `Start: build-time demand solver`.

### Task 2b: Population scale (spec 7a)

**Files:** `data/free/map_nodes.csv`, `data/fullscale/map_nodes.csv` (node population), both `config.csv`
(`households.<level>.population`), `engine/fes-sim/tests/start_demand.rs`. 

- Find one integer divisor D (same for both maps) so that the Task 2 solver places 55-70 primaries per continent
  in free mode seed 1 (today's start: 55); divide every population by D (rounded, minimum 1). Report D and the
  solver's per-continent primaries, toolsmiths and hand tools vs need after the change.
- This changes every world: re-record all fixtures; run economy_health and report its numbers next to Task 8d's
  (it may fail — Task 8 retunes); scenario tests that break are `#[ignore]`d for economy-flow Task 9 with that
  reason.
- [ ] **Step 1: Failing test:** `solver_places_today_scale_of_primaries` (55-70 per continent, free seed 1).
- [ ] **Step 2:** Run; expect failure.
- [ ] **Step 3:** Change the data.
- [ ] **Step 4:** Engine and web gates; re-record fixtures. Commit: `Data: populations cut to the era-1 economy's scale`.

### Task 3: Sized spawn

**Files:** Modify `engine/fes-sim/src/agents/facilities.rs` (`spawn`: when `world.sized_start` is 1 use Task 2's
placements; node slots become a soft cap; levels raised up to the era cap before adding past the slot),
`Docs/GDD/systems/SYS_PRODUCTION.md`. Test: `engine/fes-sim/tests/start_spawn.rs`.

- [ ] **Step 1: Failing tests:** `sized_start_off_matches_today` (world hash equals the committed free-mode fixture's turn-0 hash); `hand_tools_supply_meets_primary_need` (free and full scale, ≥ 80% per continent at turn 0); `importer_region_has_no_facility_without_terrain`; `levels_rise_before_slots_overflow`; `exclusive_specialties_sized_by_continent`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; fixtures unchanged (default off). Commit: `Start: facilities sized to demand`.

### Task 4: Starting money and stock

**Files:** Modify `engine/fes-sim/src/agents/seeding.rs`, `ledger.rs` (hold out before the household/float split),
`nobles.rs` (purse seeding), market stock seeding, `Docs/GDD/systems/SYS_MARKETS.md`. Test: `engine/fes-sim/tests/start_money.rs`.

- Rules (spec 5.2, 7.3), only when `world.sized_start` is 1: facility cash = `start.facility_cash_weeks` × (upkeep
  + inputs at anchor); market stock = `start.stock_weeks` × the cell's computed supply (its value is held out of
  the supply as traders' stock); noble purse = `start.noble_purse_weeks` × the fief's expected weekly income (the
  income formula nobles already use).

- [ ] **Step 1: Failing tests:** `money_supply_unchanged_by_seeding` (per continent, equals `initial_coin_supply`); `facility_cash_covers_eight_weeks`; `noble_purses_start_funded`; `stock_is_two_weeks_of_supply`; `off_matches_today`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; fixtures unchanged. Commit: `Start: seeded cash, stock and noble purses`.

### Task 5: The prehistory run and the player's arrival

**Files:** Modify `engine/fes-sim/src/builder.rs` (run `world.prehistory_weeks` before placing the player, before
any scenario warm-up), player-facing systems that start at placement (opening protection, objectives, player
ledger), a `StartMark { turn: i32 }` component (`world.start_mark`, saved) that tests and stats use as "the
player's start". Test: `engine/fes-sim/tests/prehistory.rs`.

- Rules (spec 5.4, 7.4): the calendar does not restart; investment, bankruptcy, requests and events run during
  the prehistory; the player is placed at its end; scenarios then run their own warm-up.

- [ ] **Step 1: Failing tests:** `player_arrives_after_prehistory` (turn == prehistory_weeks, player placed); `calendar_keeps_running`; `opening_protection_starts_at_placement`; `save_after_arrival_resumes_identically`; `scenario_warmup_runs_after_prehistory`; `zero_weeks_matches_today`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; fixtures unchanged (default 0 weeks). Commit: `Start: prehistory before the player arrives`.

### Task 5b: Request lookup by reach (performance)

Found in Task 5: with the sized start, full-scale turns take about 2.3-2.8 s, 96% in `agents.merchants`, because
`RequestBoard::visible_from` scans every board entry (13,549 at turn 2) for each merchant search and
`RoadDistances::turns` scans its row linearly.

**Files:** `engine/fes-sim/src/agents/requests/mod.rs` (an index of open requests by node, kept in step with post,
reserve, close and compaction; not saved, rebuilt on load), `engine/fes-sim/src/world/road_distance.rs`
(`turns` by binary search over a node-sorted row), `agents/requests/post.rs` (`find` by index).

- `visible_from(node, ..)` walks `RoadDistances::within(node, max_turns)` and the index, and yields requests in the
  same order as today (ascending board index), so every hash stays the same.
- [ ] **Step 1: Failing tests:** `visible_from_matches_the_full_scan` (random-free sweep over many boards and nodes, same sequence as the old scan); `index_survives_compaction_and_load`.
- [ ] **Step 2:** Implement; all fixtures unchanged (hash-preserving).
- [ ] **Step 3:** Measure full-scale sized turns (avg/worst of turns 0-9, native) before and after; target < 1 s worst. Commit: `Requests: look up by road reach`.

### Task 6: History events

**Files:** Create `engine/fes-sim/src/agents/start/history.rs` (component `world.history`: the planned and applied
events), data `data/*/history_events.csv` (kind, effect numbers from spec 5.3), `Docs/GDD/systems/SYS_EVENTS.md`
(or the system file that covers world events). Test: `engine/fes-sim/tests/history_events.rs`.

**Interfaces — Produces:** `pub enum HistoryKind { CropFailure, WorkedOutMine, NewRoad, Boom }`,
`pub struct HistoryEvent { kind, region: usize, node: i32, turn: i32 }`, `HistoryLog::events() -> &[HistoryEvent]`.
- Rules (spec 5.3): `start.history_events_min..=max` per continent, regions at least one apart, kind/region/week
  chosen with `DetRandom::for_key(seed, "history", continent)`; effects through existing systems (crop yield
  modifier 40% for 26 weeks; a source facility closed for good; a route's cost and turns reduced — distances
  rebuilt; 2-3 facilities of one trade placed for an NPC group).

- [ ] **Step 1: Failing tests:** one per kind (`crop_failure_cuts_yield_for_26_weeks`, `worked_out_mine_closes_the_source`, `new_road_is_cheaper_and_faster`, `boom_places_facilities`); `events_are_seeded_and_spaced`; `closing_the_only_source_keeps_the_world_running` (52 weeks, no panic, requests posted).
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; fixtures unchanged (default off). Commit: `Start: history events in the prehistory`.

### Task 7: Chronicle and loading screen

**Files:** views (`engine/fes-sim/src/views.rs`: `ChronicleView { kind, place, turn }`), wasm bindings, `web/src/sim/types.ts`,
a chronicle panel shown at the player's arrival in the existing UI style, a loading screen while the world builds,
i18n strings in 21 languages. Tests: engine `chronicle_lists_applied_events`; web `chronicle_shows_events_with_names`,
`loading_screen_shows_while_building`.

- [ ] **Step 1: Failing tests** (above).
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement (real translations from English; `{key}` tokens for goods and places as elsewhere).
- [ ] **Step 4:** Engine and web gates; fixtures unchanged. Commit: `Start: chronicle and loading screen`.

### Task 8: Turn it on and tune to the success test

**Files:** both `config.csv` (`world.sized_start` 1, `world.prehistory_weeks` 52), `engine/fes-sim/tests/living_start.rs`
(spec section 6, release, seeds 1-3), `engine/fes-sim/tests/economy_health.rs` (count years from `StartMark`),
`Docs/GDD/03_Decisions.md` (DEC-139), GDD `[Draft]` values.

- [ ] **Step 1:** Flip the defaults; run `living_start` and `economy_health`; record starting numbers.
- [ ] **Step 2:** Tune only the sizing inputs (`start.*`) and `world.prehistory_weeks` (≤ 104); at most 12 tuning runs (each = seeds 1-3); no economy rule changes. Keep a run log.
- [ ] **Step 3:** Tests assert every criterion that passes; failing ones stay OPEN with numbers and cause; planner rules.
- [ ] **Step 4:** Start time: web bench of world build + prehistory, free < 3 s, full scale < 12 s; report.
- [ ] **Step 5:** Engine and web gates; re-record all fixtures (`fes-golden record --all` + full scale, web fixtures). Scenario tests that break are `#[ignore]`d for economy-flow Task 9 with that reason. Commit: `Start: living start on, tuned`.

After this plan, economy-flow Tasks 9 (scenarios, now on the living start) and 10 (whole-branch check) run.

---

## Follow-up tasks (2026-11-17, economy-flow spec section 13)

Task 8 (632e01e) met the arrival criteria but not the later years. A money diagnosis (`diagnosis-money.md`) found
the traders' float has no return path. The user chose the fixes below.

### Task 9: Households buy up the chain (economy-flow 13.1)
**Files:** `engine/fes-sim/src/economy/consumption.rs`, `economy/pricing/reprice.rs`, related tally code;
`Docs/GDD/systems/SYS_MARKETS.md`. **Test:** `engine/fes-sim/tests/household_reach.rs`.
- [ ] Failing tests: `household_buys_from_the_city_when_the_village_is_empty`; `payment_goes_to_the_selling_market_float`; `money_is_conserved_with_household_reach`; `own_cell_first`.
- [ ] Implement; re-record fixtures; report economy_health and float trajectory vs Task 8.

### Task 10: Inputs take any grade (economy-flow 13.2) and the supply guard (13.3)
**Files:** `engine/fes-sim/src/agents/production/{job.rs,lines.rs}`, `engine/fes-sim/src/agents/start/balances.rs`
(guard). **Test:** `engine/fes-sim/tests/input_grades.rs`.
- [ ] Failing tests: `bakery_uses_low_flour_when_mid_is_missing`; `output_grade_capped_by_lowest_input`; `build_fails_when_start_balances_exceed_supply`.
- [ ] Implement; re-record; report economy_health.

### Task 11: Re-measure and decide wages
- [ ] Run the success tests (living_start, economy_health) seeds 1-3; measure the facility sector's yearly balance. Report; the planner and user decide on 13.3 wages.

### Task 12: Turn time back under the 500 ms bench ceiling
- [ ] Profile a full-scale living-start turn per system; optimise the top systems without changing results (hashes byte-identical); target web bench worst < 500 ms.


### Task 11b: Utilisation wages (economy-flow 13.4)
**Files:** `engine/fes-sim/src/agents/production/upkeep.rs` (+ the counters in `production/job.rs`, `production/mod.rs` the Task 11 probe used). **Test:** `engine/fes-sim/tests/utilisation_wages.rs`.
- [ ] Failing tests: `idle_facility_pays_no_fixed_wage`; `half_utilised_facility_pays_half`; `full_utilisation_pays_base`; `zero_capacity_pays_zero`; `wages_conserve_money`.
- [ ] Implement as the Task 11 W2 probe (`task-11-probe.patch`, mode 2); GDD [Draft] line; re-record; report economy_health and living_start against Task 11's W2 numbers.
