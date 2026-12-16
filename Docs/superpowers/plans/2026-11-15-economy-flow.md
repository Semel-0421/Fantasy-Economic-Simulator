# Economy flow: the request board — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Goods reach the facilities and towns that need them through a public request board that NPC
merchants and the player fill by travelling the roads, so the 98-good economy passes its 30-year health test.

**Architecture:** A road-distance table (world service) and a per-facility input store come first. Then a
saved request board: facilities and towns post requests with escrowed rewards, merchants weigh them beside free
trades, take lots with a bond, travel hop by hop and deliver. Aggregate regions fill requests by flow. Player
commands and a web screen come last, then balance against the success test.

**Tech Stack:** Rust workspace `engine/` (fes-data, fes-sim, fes-wasm, fes-golden), TypeScript web app `web/`.

**Spec:** `Docs/superpowers/specs/2026-11-15-economy-flow-design.md` (approved 2026-11-15). Executors read it.

**Executor:** Sonnet subagents, one per task, with a fresh reviewer per task (the user's standing choice).

## Global Constraints

- Branch `rust-port`, shared checkout. Commit by path (`git add -- <paths>`, `git commit -- <paths>`); never
  `git add -A`; never stage `Packages/`, `ProjectSettings/`, `.serena/`, build output. Do not push.
- Commit trailer: `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`. Code, comments, reports in English.
- Determinism: same data, seed and commands give the same hashes; no randomness added; iteration in index order.
- Engine gate per task: in `engine/`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo test --release --all-features --no-fail-fast` (debug scenario tests are too slow on this machine),
  `cargo check -p fes-sim --target wasm32-unknown-unknown`, `bash scripts/check_file_length.sh`, and the four
  `fes-golden check` commands of `.github/workflows/engine.yml`.
- Fixtures: a task that changes simulation behaviour re-records with `fes-golden record --all` (and the
  full-scale fixture) as its last step and lists every re-recorded file in its report. Tasks 1 and 7 must leave
  fixtures unchanged.
- Web gate when `web/` changes: `npm run lint`, `npm run typecheck`, `npx vitest run --no-file-parallelism`
  (BROWSER_CHANNEL=chrome; Edge cannot launch here), `npm run build`.
- Turn budget: bench (`cd web/bench && npm run wasm && BROWSER_CHANNEL=chrome node run-bench.mjs`) worst < 1 s,
  average < 0.7 s; ceiling.json holds.
- New config keys go in `data/free/config.csv` and `data/fullscale/config.csv` with a `[Draft]` comment.
- New saved state is a `Component` (fes-sim/src/world/mod.rs) with a new stable key, version 1.
- Documentation: each task that adds a rule adds a `[Draft]` line to the GDD system file named in its task, and
  Task 8 adds DEC-138 to `Docs/GDD/03_Decisions.md`.
- Ledger and reports live in the plan's `.superpowers/sdd/` workspace; do not commit them.

## Review Focus

1. A poster whose escrow is refunded at the deadline must get back exactly what it put in less what was paid
   out — no coin created or lost. Test in Task 3 (money ledger conservation over a run).
2. A merchant that takes a lot and goes bankrupt mid-trip: its lot returns to the board and its bond goes to the
   poster; no stuck reservation. Test in Task 5.
3. A facility that closes, is seized or changes use while it has an open request: the request is withdrawn and
   the escrow refunded to its owner. Test in Task 3.
4. A request whose good no market within reach stocks: no merchant takes it, the reward rises to the cap and
   stops, and nothing panics. Test in Task 5.
5. Loading a save with an open request, reservation and bond in flight continues the same run bit for bit.
   Test in Task 5 (save mid-delivery, load, compare hashes).

---

### Task 1: Road distances

**Files:**
- Create: `engine/fes-sim/src/world/road_distance.rs`
- Modify: `engine/fes-sim/src/world/mod.rs` (register as a service at world build and load)
- Test: `engine/fes-sim/tests/road_distance.rs`

**Interfaces:**
- Produces: `pub struct RoadDistances` with `pub fn within(&self, from: i32, max_turns: i32) -> &[(i32, i32)]`
  (pairs `(node, turns)`, sorted by turns then cost then node index) and `pub fn turns(&self, from: i32, to: i32) -> Option<i32>`.
  Built by `RoadDistances::build(nodes: &NodeTable, routes: &RouteTable, max_turns: i32)`; `max_turns` is the
  largest reach any rule needs (`request.reach_turns`, Task 3; use a constant 8 until that key exists).
- Distance is the shortest total `travel_turns`; ties by lower total `cost_per_unit`, then lower node index
  (spec 6.1). Not saved: rebuilt from the map.

- [ ] **Step 1: Failing tests:** `village_is_one_week_from_its_city` (free map: `aur_n1_r1_c1_v1` → `aur_n1_r1_c1` = 1); `ties_break_by_cost_then_index` (a tiny inline route set); `within_lists_only_reachable_nodes_in_order`; `fullscale_build_stays_fast` (build for the full-scale world under 200 ms in release).
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement with Dijkstra from each node, cut off at `max_turns`, storing a CSR table.
- [ ] **Step 4:** Engine gate; fixtures unchanged. Commit: `World: road distances over the route graph`.

### Task 2: Facility input store and a running start

**Files:**
- Create: `engine/fes-sim/src/agents/input_store.rs` (component `agents.input_store`)
- Modify: `engine/fes-sim/src/agents/production/job.rs` and `mod.rs` (use the store first),
  `engine/fes-sim/src/agents/facilities.rs` (fill at spawn; follow the facility on owner change, seizure,
  repurpose, closing), `engine/fes-data/src/config/*` (keys), `Docs/GDD/systems/SYS_PRODUCTION.md`.
- Test: `engine/fes-sim/tests/input_store.rs`

**Interfaces:**
- Produces: `pub struct InputStore` with per-facility, per-input-line quantities by grade;
  `pub fn held(&self, facility: usize, good: i32) -> i64`, `pub fn add(&mut self, facility: usize, good: i32, qty: i64) -> i64`
  (returns what did not fit under the cap), `pub fn take(&mut self, facility: usize, good: i32, qty: i64) -> i64`.
- Config: `request.store_weeks` (4, the target), `request.store_cap_weeks` (8), `request.start_store_weeks` (4).
- Rules (spec 6.7-6.9): each week inputs and aids come from the store first, then the market; the all-or-nothing
  check counts both. At world spawn every facility holds `start_store_weeks` of its recipe's inputs and aids
  (mid grade). The store never spoils. On repurpose the store of goods the new recipe does not use is sold to the
  facility's market at the trader offer; otherwise it stays with the facility.

- [ ] **Step 1: Failing tests:** `store_is_used_before_the_market`; `all_or_nothing_counts_store_and_market`; `world_starts_with_four_weeks`; `store_is_capped`; `store_follows_a_seized_facility`; `save_load_keeps_the_store`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; re-record fixtures; report the 30-year free-mode bankruptcy shares (seeds 1-3) with the harness from the step-3a reports (copy it into `engine/fes-sim/tests/economy_health.rs` as an `#[ignore]` test that prints yearly bankruptcy share and goods traded — Task 8 turns it into the success test). Commit: `Facilities: input store, worlds start with four weeks of inputs`.

### Task 3: The request board and facility requests

**Files:**
- Create: `engine/fes-sim/src/agents/requests/mod.rs` (component `agents.requests`), `requests/post.rs`,
  `requests/settle.rs`
- Modify: `engine/fes-sim/src/agents/module.rs` (register the system after production), production (shortfall
  signal), facility lifecycle (withdraw on close/seize/repurpose), the money ledger
  (`agents/money_ledger.rs`) so escrow is counted, config keys, `Docs/GDD/systems/SYS_PRODUCTION.md`.
- Test: `engine/fes-sim/tests/requests_post.rs`

**Interfaces:**
- Produces:
  - `pub struct Request { pub poster: Poster, pub node: i32, pub good: i32, pub min_grade: QualityGrade, pub open: i64, pub reserved: i64, pub reward: i64, pub posted: i32, pub deadline: i32, pub escrow: i64 }`
  - `pub enum Poster { Facility(i32), Town(i32 /* node */) }`
  - `pub struct RequestBoard` (component) with `pub fn visible_from(&self, node: i32, reach: &RoadDistances, max_turns: i32) -> impl Iterator<Item = usize>`,
    `pub fn reserve(&mut self, r: usize, qty: i64) -> i64`, `pub fn deliver(&mut self, r: usize, qty: i64) -> i64` (returns coins paid),
    `pub fn release(&mut self, r: usize, qty: i64)`.
  - Events: `RequestPosted`, `RequestFilled`, `RequestExpired` (serde, like other events).
- Config: `request.reach_turns` (4), `request.deadline_weeks` (8), `request.start_premium_permille` (100),
  `request.weekly_rise_permille` (50), `request.facility_upkeep_floor_weeks` (4).
- Rules (spec 6.2-6.3): a facility posts when its store will run out within `store_weeks` at its recipe rate
  after its market purchase; quantity tops the store up to `store_weeks`; reward starts at its market price ×
  (1 + premium) and rises `weekly_rise` a week unfilled, capped at its break-even input price (the price at which
  outputs at current prices just cover inputs and upkeep); escrow = reward × quantity, only from cash above
  `facility_upkeep_floor_weeks` of upkeep (else a smaller quantity, never a loan); one open request per poster and
  good (a new shortfall raises it); unfilled escrow returns at the deadline; a closing, seized or repurposed
  facility withdraws its requests and gets the escrow back. Player-owned facilities post only when opted in
  (flag stored on the board, default off; the command comes in Task 7).

- [ ] **Step 1: Failing tests:** `short_facility_posts_with_escrow`; `reward_rises_until_the_cap`; `escrow_never_eats_the_upkeep_floor`; `one_request_per_poster_and_good`; `deadline_refunds_unfilled_escrow`; `closing_facility_withdraws_and_refunds`; `money_is_conserved_with_open_requests` (ledger totals equal over 52 weeks); `player_facility_posts_only_when_opted_in`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; re-record fixtures. Commit: `Requests: the board, facility requests and escrow`.

### Task 4: Town requests paid by the lord

**Files:**
- Modify: `engine/fes-sim/src/agents/requests/post.rs`, `engine/fes-sim/src/agents/nobles.rs` (a debit API),
  config keys, `Docs/GDD/systems/SYS_MARKETS.md`.
- Test: `engine/fes-sim/tests/requests_town.rs`

**Interfaces:**
- Consumes: `NobleState.cash` (per node: the purse of the house seated there) and `NobleState.lord`.
- Produces: `pub fn fief_purse(nobles: &NobleState, node: i32) -> Option<i32>` — the node whose house pays: the
  house seated at the node if it has one, else the nearest lord up the chain with a positive purse; `None` when
  none has money.
- Config: `request.town_short_permille` (700), `request.town_short_weeks` (2), `request.town_cap_permille` (2000).
- Rules (spec 6.2): a town posts for a necessity whose offered supply (stock plus supply) has been under
  `town_short_permille` of demand for `town_short_weeks`; quantity is the week's shortfall × 4; reward starts at
  the market price × (1 + premium), rises to `anchor × town_cap_permille / 1000`; escrow from the paying house's
  purse; a house with no money posts nothing; deliveries go into that market's stock.

- [ ] **Step 1: Failing tests:** `hungry_town_posts_paid_by_its_house`; `house_without_money_falls_back_to_its_lord`; `no_purse_no_request`; `delivery_goes_into_the_market_stock`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; re-record fixtures. Commit: `Requests: towns post, paid by the noble house`.

### Task 5: Merchants take requests, with bonds

**Files:**
- Create: `engine/fes-sim/src/agents/merchants/job_requests.rs`
- Modify: `engine/fes-sim/src/agents/merchants/job_search.rs` (compare with the best request),
  `job_trip.rs` / `job_carry.rs` (travel hop by hop to the poster; deliver on arrival), `state.rs` (a group's held
  reservation: request index, lot, bond), `bankrupt.rs` (release lot, bond to poster), config, 
  `Docs/GDD/systems/SYS_MERCHANTS.md`.
- Test: `engine/fes-sim/tests/requests_merchants.rs`

**Interfaces:**
- Consumes: `RoadDistances::within/turns` (Task 1), `RequestBoard::visible_from/reserve/deliver/release` (Task 3),
  `trip_score(profit, route_turns, power)` (job_search.rs).
- Produces: `fn weigh_requests(&self, a: usize, node: i32) -> Option<RequestPick>` with
  `struct RequestPick { request: usize, lot: i64, source_cell: i32, score: i64 }`.
- Config: `request.bond_permille` (100).
- Rules (spec 6.4): a detailed group with no cargo and no supply-contract duty weighs its best free load and its
  best visible request by `trip_score` over the whole trip's turns; request profit = reward × lot − buy cost at the
  cheapest market within its reach − fees, per-unit charges and tolls along the road path to the poster − upkeep ×
  trip weeks; the trip must arrive by the deadline; lot = min(open, vehicle capacity, affordable); taking it
  pledges `bond_permille` of lot × reward from the group's cash (cannot pledge → cannot take); it buys at the
  source, travels the shortest road path hop by hop (no selling on the way), delivers, is paid from escrow and gets
  the bond back; past the deadline the reservation ends, the lot returns, the bond goes to the poster; bankruptcy
  does the same. A group holds at most one reservation.

- [ ] **Step 1: Failing tests:** `merchant_takes_a_better_request_over_free_trade`; `merchant_keeps_free_trade_when_it_pays_more`; `delivery_pays_escrow_and_returns_bond`; `late_delivery_forfeits_bond_to_poster`; `bankrupt_merchant_releases_its_lot`; `unstocked_good_is_never_taken_and_reward_stops_at_cap`; `save_mid_delivery_resumes_identically`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; re-record fixtures; run the economy_health test (seeds 1-3) and report numbers. Commit: `Merchants: take requests by road, with bonds`.

### Task 6: Aggregate regions fill requests by flow

**Files:**
- Modify: `engine/fes-sim/src/agents/merchants/aggregate.rs` and `flow_job.rs`, `requests/settle.rs`.
- Test: `engine/fes-sim/tests/requests_aggregate.rs`

**Interfaces:**
- Consumes: Task 3 board, Task 1 distances.
- Rules (spec 6.5): each week an open request at an aggregate node is filled by `open × merchants.flow_permille ×
  margin / 1000` where margin is the reward's excess over the cheapest source price plus transport, as today's
  flow share; units leave the source market's real stock, the source is paid its price from escrow, the rest of the
  reward stays with the flow (as today's flow margin); filled units arrive after the road travel turns (an in-flight
  list in the board component); within the region's pooled capacity; no bond.

- [ ] **Step 1: Failing tests:** `aggregate_fill_takes_real_stock`; `aggregate_fill_arrives_after_travel`; `aggregate_fill_respects_capacity`; `fullscale_turn_stays_in_budget` (release, full-scale world, 53 turns, worst under 1 s native).
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; re-record fixtures incl. full-scale; run the bench and report. Commit: `Aggregate flows fill requests`.

### Task 7: The player's board

**Files:**
- Modify: `engine/fes-sim/src/commands/player_command.rs` and a new `commands/requests.rs`, the views
  (`engine/fes-sim/src/views.rs`), `engine/fes-wasm/src` bindings, `web/src/sim/types.ts`, a new web screen
  `web/src/ui/requests.ts`, i18n strings (21 languages), `Docs/GDD/systems/SYS_AUTOMATION.md`.
- Test: `engine/fes-sim/tests/requests_player.rs`, `web/tests/requests.test.ts`

**Interfaces:**
- Produces: `PlayerCommand::TakeRequest { request: i32, quantity: i64 }`, `PlayerCommand::SetFacilityRequests { facility: i32, on: bool }`;
  view `RequestView { id, node, good, min_grade, open, reward, deadline, turns_away, poster_kind }` listing requests
  within `request.reach_turns` of the player's node.
- Rules (spec 6.6): taking reserves a lot with the bond from the player's cash; the player's contract list shows
  it (good, quantity, deadline, reward); delivering at the poster's node pays from escrow and returns the bond;
  late forfeits the bond. Text uses `{key}` tokens for goods.

- [ ] **Step 1: Failing tests:** engine `player_takes_and_delivers_a_request`, `player_late_loses_bond`, `facility_opt_in_command`; web `board_lists_requests_with_names`, `take_button_sends_the_command`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement (engine, wasm, web screen in the existing UI style, strings in 21 languages translated from English).
- [ ] **Step 4:** Engine and web gates; fixtures unchanged (commands not in fixture runs). Commit: `Player: the request board screen and commands`.

### Task 8: Balance to the success test

**Files:**
- Modify: `data/free/config.csv`, `data/fullscale/config.csv` (request.* values), possibly `data/free/*.csv`
  quantities within the catalogue spec's section 4 rules, `engine/fes-sim/tests/economy_health.rs` (no longer
  ignored in release CI: mark it to run in `cargo test --release`), `Docs/GDD/03_Decisions.md` (DEC-138),
  `Docs/GDD/systems/*` [Draft] values.

Success test (spec section 9), asserted by `economy_health`:
- 30-year free mode, seeds 1-3: year-1 bankrupt share < 10%; no later year > 20%; bread, clothes and hand tools
  traded every year. Compare actual freight volume with transport demand and use any shortfall to assess the need for cart production.
- Free mode, year 3: for at least 80% of city pairs joined by a road, raw-goods price gaps ≤ transport cost +
  trader margin.
- Bench unchanged in gate.

- [ ] **Step 1:** Run `economy_health` (ignored mode) and record the starting numbers.
- [ ] **Step 2:** Tune config only (request.* first, then catalogue numbers within the rules); after each change rerun. Stop when the test passes or after the tuning budget below.
- [ ] **Step 3:** If after tuning a criterion still fails, report the numbers and the cause; do not change engine rules. The test then asserts what passes and the report lists what does not (planner rules on it).
- [ ] **Step 4:** Engine gate; re-record fixtures; bench. Commit: `Balance: request board meets the economy health test`.

Tuning budget: at most 12 tuning runs (each run = the three 30-year seeds).

### Task 9: Scenarios back on hand tools and jewellery

**Files:**
- Modify: `data/scenarios/s1_first_venture.ron`, `s3_licences_abroad.ron` (and S2 if its row or numbers moved),
  the scenario tests, `web/src/data/scenarios.ts` targets, web golden UI tests, `web/scripts/capture.mjs`.

- [ ] **Step 1:** Check whether a market near each scenario's start now stocks `hand_tools` (S1) and `solith_jewellery` (S3) within the scenario's opening weeks.
- [ ] **Step 2:** Where it does, move the scenario back to that good (S1 contract `hand_tools`; S3 licence `solith_jewellery`), restore S3's return trip if it fits, and retune to golden profit ≥ 1.3 × target with the warm-up as short as possible; where it does not, keep the stand-in and report why.
- [ ] **Step 3:** Engine and web gates; `npm run test:ui` and `npm run capture` (Chrome). Commit: `Scenarios: back on the catalogue's intended goods`.

### Task 10: Whole-branch check

- [ ] **Step 1:** All gates, bench, `npm run test:ui`.
- [ ] **Step 2:** Report: economy_health numbers per seed, bench numbers, scenario start times, re-recorded fixtures per task, anything left for step 3b.

---

## Amendment tasks (spec section 12, approved 2026-11-16)

Task 8 (26c1b66) spent its budget without meeting section 9. A diagnosis found rule causes (spec 12.1). Tasks 8a-8c
build spec 12.2-12.4; Task 8d reruns the tuning. Tasks 9 and 10 follow unchanged. Global constraints apply to all.

### Task 8a: Home surplus on consignment (spec 12.2)

**Files:** `engine/fes-sim/src/agents/purses_systems.rs` (home surplus), market stock/sale paths in
`engine/fes-sim/src/economy/` and `agents/` (where units leave a cell), the markets component (saved consigned share,
version bump), `Docs/GDD/03_Decisions.md` (note on DEC-117/118), `Docs/GDD/systems/SYS_MARKETS.md`.
**Test:** `engine/fes-sim/tests/consignment.rs`

**Interfaces:** per market cell `consigned: i64` (units owned by the node's households, saved); a helper used by every
sale out of a cell that takes consigned units first and pays the node's households the trader offer for them.

- [ ] **Step 1: Failing tests:** `surplus_arrival_costs_the_float_nothing`; `sale_pays_households_for_consigned_units_first`; `spoilage_takes_consigned_in_proportion`; `float_stays_positive_for_thirty_years` (free mode seed 1, the national floats never hit 0 after week 5); `money_is_conserved_with_consignment`; `save_load_keeps_consigned`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; re-record fixtures; report economy_health (it asserts only what passed in Task 8). Commit: `Markets: home surplus on consignment`.

### Task 8b: Village raws sell at the market town (spec 12.3)

**Files:** `engine/fes-sim/src/agents/production/lines.rs` (output cell choice), `engine/fes-sim/src/economy/layout.rs`
(cities carry their villages' sale goods; village cells only where used), production output path (per-unit charge),
`Docs/GDD/03_Decisions.md` (note on DEC-016), `Docs/GDD/systems/SYS_PRODUCTION.md`.
**Test:** `engine/fes-sim/tests/output_market.rs`

**Interfaces:** output line cell = own node's cell if a user of the good is at the node (household demand > 0, or an
input/aid line of a facility at the node), else the nearest ancestor's cell carrying the good; the producer pays the
route per-unit charge × units for each hop.

- [ ] **Step 1: Failing tests:** `village_grain_sells_at_the_parent_city`; `village_good_used_locally_stays_local`; `producer_pays_the_hop_charge`; `city_carries_its_villages_sale_goods`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; re-record fixtures (layout changes the world); report economy_health. Commit: `Production: village raws sell at the market town`.

### Task 8c: Inputs and aids reach up the chain; aids post requests; tools are common (spec 12.4)

**Files:** `engine/fes-sim/src/agents/production/job.rs` (`inputs_in_stock`, `try_aids`, `use_input`: own cell then
ancestors), `engine/fes-sim/src/agents/requests/post.rs` (aid lines post), `data/free/goods.csv` and
`data/fullscale/goods.csv` (`hand_tools` without `licensed`), `data/*/facilities.csv` (`toolsmith` not core-only),
`Docs/GDD/systems/SYS_PRODUCTION.md`.
**Test:** `engine/fes-sim/tests/input_reach.rs`

- [ ] **Step 1: Failing tests:** `aid_buys_from_the_city_when_the_village_is_empty`; `input_reach_keeps_all_or_nothing`; `aid_line_posts_a_request`; `hand_tools_are_not_licensed`; `toolsmiths_spawn_outside_the_core`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Engine gate; re-record fixtures; report economy_health and hand-tools supply vs Primary need. Commit: `Production: inputs and aids reach up the chain; tools are common`.

### Task 8d: Rerun the tuning (spec 12.5, section 9)

Same as Task 8, starting from `markets.trader_spread_permille` 250 and carriers `merchants.region/city/village`
8/6/2 (undo 26c1b66's config and the test overrides it added), with a fresh budget of 12 tuning runs. The
`economy_health` test asserts every criterion that passes; update DEC-138 with the final values and the amendment.
Commit: `Balance: rerun after the money and distribution fixes`.
