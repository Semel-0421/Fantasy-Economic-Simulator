# Request Board Repair Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Find out, with numbers, which rule change gets request-board goods delivered, let the user choose, then ship the chosen rule.

**Architecture:** Measure first, change second. Tasks 1–2 add counters and study tests and change no rule. Task 3 adds one candidate rule behind a switch that defaults to today's behaviour. Task 4 runs a measured sweep and stops for the user. Task 5 applies only what the user approves.

**Tech Stack:** Rust workspace in `engine/` (`fes-data`, `fes-sim`, `fes-golden`), cargo-nextest, the shipped CSV configs in `data/free` and `data/fullscale`.

**Spec:** `Docs/superpowers/specs/2026-11-15-economy-flow-design.md` §6 (request board). This plan changes no spec rule until Task 5, and Task 5 changes only what the user approves from the Task 4 report.

## Findings that start this plan

Measured on `aa11298` (Plan 3 step 12), free data, seed 1, 3 years (`D:/FES-work/health-aa11298/engine/fes-sim/tests/request_probe.rs`), and the 30-year `economy_health` run on seeds 1–3.

| Year | Posted requests (town / facility) | Posted units | Expired units | Filled whole | Lots taken by merchants |
|---|---|---:|---:|---:|---:|
| 1 | 579 / 1,097 | 36,723 | 44,369 | 2 | 10 (173 units) |
| 2 | 765 / 506 | 20,528 | 23,987 | 0 | 11 (133 units) |
| 3 | 694 / 371 | 14,450 | 16,345 | 0 | 3 (25 units) |

(Expired can exceed posted: top-ups of an open request publish no `RequestPosted`.)

Over the 3 years, at the merchant decision point (`job_search.rs::took_a_request`, 5,300 calls): 3,907 had cargo and never looked at requests; 758 more had no budget, were abroad, or saw an empty board; 152 took a request; 215 found a request but free trade scored higher. Of 57,309 request evaluations (`job_requests.rs::weigh_request`): 29,998 (52%) had no stocked source within `request.reach_turns` that could arrive before the deadline; 17,488 (30%) of source checks had profit ≤ 0; 6,536 had no lot (cash or room); 3,490 had budget ≤ fixed trip costs; 3,177 were past the deadline, abroad or unlicensed. At the last week, 137 of 147 open requests offered more than their own market's price.

Other facts:
- `economy_health` counts a request only when it is filled whole (`RequestFilled`), and town requests top up while the shortage lasts, so its "0 completed requests in 30 years" understates partial delivery. Delivered units are not measured anywhere.
- Both shipped configs set `lod.mode,1` (every node detailed), so the aggregate fill of spec §6.5 (`merchants/flow_requests.rs`) never runs in the shipped game. Out of scope here; noted for the user.

## Global Constraints

- **Order.** Start after Plan 3 step 14 is accepted, on the tip of `codex/plan3-impl` (Plan 3 edits `agents/merchants/*` and the config fixtures). Record that commit as the base in the first report.
- **No rule or number changes before Task 5** (agent-rules rule 14). Every switch added here defaults to today's behaviour. Values in the Task 4 sweep are measurement points, not settings.
- **Counters are diagnostics only:** compiled under the existing `testing` feature of `fes-sim`, owned by the simulation, never saved, never in a world or section hash.
- **Golden runs.** With defaults, Tasks 1–4 must leave all run and step fixtures byte-identical. Only the data fixtures that list config fields change in Task 3 (`fixtures/data/config_effective.json`, `config_defaults_effective.json`, `config_fields.json`, `hashes.json`).
- **Gates per task:** `cargo fmt --check`; Clippy with 0 new warnings over the base; one complete `cargo nextest run --all-features` whose failures equal the base's known failures (list them in the first report); `wasm32` build; Rust files ≤ 1,000 lines; `typos`; the 7 `fes-golden` checks; Copilot commit-batch PASS. `CARGO_BUILD_JOBS=2`, one heavy cargo job at a time.
- **Commits:** by path only, Codex trailer, no push. Reports in `.superpowers/sdd/request-board/task-N-report.md` with a `.ko.md` copy.

## Review Focus

1. A loaded group that takes a request for goods it carries must not also sell those units (no double use of one unit). → Task 3 test `loaded_lot_units_are_not_sold_twice`.
2. Save and reload while a loaded group is on its way to a poster: lot, cargo, bond and cost basis come back unchanged. → Task 3 test `loaded_lot_survives_save_and_reload`.
3. The poster withdraws (facility closed, seized or sold) while the goods are on the road: the group keeps the goods, gets its bond back, is paid nothing. → Task 3 test `withdrawn_request_leaves_loaded_cargo_with_the_group`.
4. A town request topped up after a partial delivery: delivered units count, not whole completions. → Task 1 test `delivered_units_count_partial_deliveries`.
5. Licence and abroad limits apply to a loaded take exactly as to an empty take. → Task 3 test `loaded_take_respects_licence_and_abroad`.

---

### Task 1: Request tally (diagnostics, no rule change)

**Files:**
- Create: `engine/fes-sim/src/agents/requests/tally.rs`
- Modify: `engine/fes-sim/src/agents/requests/mod.rs` (declare `pub mod tally` under `#[cfg(feature = "testing")]`), `requests/post.rs`, `requests/town.rs`, `requests/settle.rs`, `engine/fes-sim/src/agents/merchants/job_search.rs`, `merchants/job_requests.rs`, `engine/fes-sim/src/simulation.rs`
- Test: `engine/fes-sim/tests/request_tally.rs`

**Interfaces:**
- Produces:
  - `pub enum RequestOutcome { HasCargo, NoBudget, Barred, PosterFull, NoSource, NoRoad, UnderFixedCost, NoLot, NoProfit, LostToTrade, Taken }` — `Barred` is past deadline, abroad or unlicensed.
  - `pub enum PosterKind { Town, Facility }`
  - `pub struct RequestTally { pub decisions: [u64; 11], pub weighed: u64, pub picks: u64, pub posted: [i64; 2], pub topped_up: [i64; 2], pub reserved: [i64; 2], pub delivered: [i64; 2], pub expired: [i64; 2], pub lost: [i64; 2] }` — unit counts indexed by `PosterKind as usize`; `decisions` indexed by `RequestOutcome as usize`. `expired` covers every refund (deadline or withdrawal); `lost` covers units a lot loses on the road that do not go back on the board.
  - Counting rule: each decision point records at most one of `HasCargo`, `NoBudget` (no budget, abroad or empty board), `LostToTrade` or `Taken`; it records none when every request it weighed was refused (those refusals are counted per request). Each weighed request records exactly one outcome: `picks` when `weigh_request` returns `Some`, otherwise its first refusal — `Barred`, `PosterFull`, `NoSource`, or, when sources existed, the refusal of the best-ranked source (`NoRoad`, `UnderFixedCost`, `NoLot`, `NoProfit`).
  - `Simulation::request_tally(&self) -> RequestTally` (testing feature only).
- The builder picks the wiring (a service in `ctx.services` or a field on the simulation). Increments must not touch `WorldState`.

- [ ] **Step 1: Write the failing tests** in `tests/request_tally.rs` (free data, seed 1, `lod.mode` as shipped):
  - `units_balance_by_poster_kind`: after 26 weeks, for each kind, `posted + topped_up == delivered + expired + lost + open_now`, where `open_now` is the summed `open + reserved` of not-closed requests of that kind on the board plus their units in flight.
  - `every_weighed_request_has_one_outcome`: after 26 weeks, `weighed == picks + sum of decisions[Barred..=NoProfit]`.
  - `delivered_units_count_partial_deliveries`: a scripted town request of 40 units, one merchant lot of 10 delivered, then a top-up of 8: `delivered[Town] == 10`, `topped_up[Town] == 8`, no `RequestFilled`.
- [ ] **Step 2: Run** `cargo nextest run -p fes-sim --all-features --test request_tally` — expect FAIL (no `request_tally`).
- [ ] **Step 3: Implement** the tally and count at: request posted and topped up (`post.rs`, `town.rs`), lot reserved and units delivered (`settle.rs::deliver_to_poster`, `settle.rs::land_flights`), refund at deadline or withdrawal (`settle.rs` refund paths), each return in `took_a_request` and `weigh_requests_with`/`weigh_request`/`weigh_source`.
- [ ] **Step 4: Run** the three tests — expect PASS. Run the gates; confirm run and step fixtures unchanged.
- [ ] **Step 5: Commit** `Requests: tally request outcomes for studies` (paths only).

### Task 2: Study tests that report delivered units

**Files:**
- Create: `engine/fes-sim/tests/request_flow.rs`, `engine/fes-sim/tests/common/study_config.rs`
- Modify: `engine/fes-sim/tests/economy_health.rs`

**Interfaces:**
- Consumes: `Simulation::request_tally()` (Task 1).
- Produces: `common::study_config::overrides() -> Vec<String>` reads env `FES_STUDY_CONFIG` (`key,value;key,value`) and returns config rows; `FES_STUDY_YEARS` (default 5) and `FES_STUDY_SEEDS` (default `1,2,3`).

- [ ] **Step 1:** In `economy_health.rs`, keep every existing pass rule unchanged. Add per seed one line `seed N: request units posted+topped A, delivered B (P%), expired C (Q%) [town | facility]` from the tally at the end, and add `OPEN (requests): seed N: delivered P% of requested units` for every seed. No threshold.
- [ ] **Step 2:** Write `#[ignore] request_flow_study` in `request_flow.rs`: for each seed, build free data with `overrides()` applied, run `FES_STUDY_YEARS` years, print per year the Task 1 counts and per run: delivered share and expired share by poster kind, `decisions` shares, lots taken, year-1 and worst-year bankruptcy % of starting facilities (same rule as `economy_health`), year-3 price-gap pass share (`common::price_gap`), and wall seconds. One final line per seed beginning `STUDY` with the same numbers tab-separated, so a sweep can be pasted into a table.
- [ ] **Step 3: Run** `FES_STUDY_YEARS=1 FES_STUDY_SEEDS=1 cargo test --release -p fes-sim --all-features --test request_flow -- --ignored --nocapture` — expect one `STUDY` line and exit 0.
- [ ] **Step 4:** Gates (both tests are `#[ignore]`, so the nextest default run is unchanged).
- [ ] **Step 5: Commit** `Tests: request flow study and delivered share in economy health`.

### Task 3: Candidate rule — a loaded group may deliver its own cargo to a request (switch, default off)

Spec §6.4 says only a group with no cargo weighs requests; 74% of decision points had cargo. This task adds the alternative behind `request.loaded_takes` (0 = today, 1 = on). With 0 nothing changes.

**Rule when on.** At its decision point, a detailed group carrying cargo also weighs visible requests for goods it carries at or above the request's minimum grade. The source is its own cargo: no purchase. Profit = reward × lot − road per-unit charges and tolls to the poster − upkeep for the trip's weeks − cargo-loss expectation when `count_trip_costs` is on (same terms as `weigh_source`, without the buy). Lot = min(open, poster room, carried units of that good). Bond as for any lot. It takes the request when its `trip_score` beats the score of the sale it was going to make with that cargo; the rest of the cargo keeps its plan. Delivery, payment and cost basis use the existing lot path.

**Files:**
- Modify: `engine/fes-data/src/config/fields.rs`, `fes-data/src/config/request.rs` (read `request.loaded_takes`, accept only 0 or 1), `fes-data/src/config/defaults.rs` (0), `data/free/config.csv` and `data/fullscale/config.csv` (add `request.loaded_takes,0` under the `[Draft] Request board` comment, with a one-line comment naming this plan), `engine/fixtures/data/config_effective.json`, `config_defaults_effective.json`, `config_fields.json`, `hashes.json` (re-record with `fes-golden record`, data kind), `engine/fes-sim/src/agents/merchants/job.rs` (`JobParams.loaded_takes: bool`), `merchants/system.rs` (wire it), `merchants/job_search.rs` (call the cargo path before `has_cargo` returns), new `engine/fes-sim/src/agents/merchants/job_requests_cargo.rs`
- Test: `engine/fes-sim/tests/requests_loaded.rs`

**Interfaces:**
- Produces: `DetailedJob::weigh_cargo_requests(&self, a: usize, search: &TripSearch) -> Option<RequestPick>` in `job_requests_cargo.rs`; `RequestPick` gains nothing new (source = current node, `source_cell` = the current node's cell for the good). Task 1's tally counts these evaluations under the same outcomes.

- [ ] **Step 1: Write the failing tests** in `tests/requests_loaded.rs`, each in both `loaded_takes` values where it matters, using the scripted world helpers already used by `tests/requests_merchants.rs`:
  - `loaded_group_delivers_its_own_cargo_to_a_request` (on): a group holding 20 units of a good at node A; a request for 10 at node B within reach, reward well above A's price. Expect one lot of 10, delivery on arrival, payment = reward × 10 from escrow, bond back, 10 units left in cargo.
  - `loaded_takes_off_keeps_todays_choice` (off): same world, no lot taken.
  - `loaded_lot_units_are_not_sold_twice`, `loaded_lot_survives_save_and_reload`, `withdrawn_request_leaves_loaded_cargo_with_the_group`, `loaded_take_respects_licence_and_abroad` (Review Focus 1, 2, 3, 5).
  - Config: `fes-data/tests/config.rs` gains `loaded_takes_reads_0_and_1_and_rejects_2`.
- [ ] **Step 2: Run** them — expect FAIL.
- [ ] **Step 3: Implement** the switch and `weigh_cargo_requests`.
- [ ] **Step 4: Run** the tests — PASS. Gates; run and step fixtures unchanged (default 0).
- [ ] **Step 5: Commit** `Requests: optional loaded takes behind request.loaded_takes`.

### Task 4: Measured sweep and the user's decision (stop here)

No code. Run `request_flow_study` with `FES_STUDY_YEARS=5`, seeds 1–3, release build, for each row below, one at a time:

| Row | `FES_STUDY_CONFIG` | Question it answers |
|---|---|---|
| S0 | (none) | today |
| S1 | `request.loaded_takes,1` | does letting loaded groups deliver help? |
| S2 | `request.reach_turns,6` | does wider sight find sources? |
| S3 | `request.deadline_weeks,12` | do longer deadlines let trips arrive? |
| S4 | `request.town_cap_permille,3000` | does a higher town reward ceiling make trips pay? |
| S5 | `request.loaded_takes,1;request.reach_turns,6;request.deadline_weeks,12` | combined |

- [ ] **Step 1:** Run the six rows; keep each raw log in `D:/FES-target/request-board-sweep/`.
- [ ] **Step 2:** Write `.superpowers/sdd/request-board/sweep-report.md` and `.ko.md`: one table per poster kind with, per row, delivered share, expired share, lots taken, the three largest refusal outcomes, bankruptcy year-1 and worst year, price-gap pass share and seconds per seed; then the differences from S0. Say which rows change bankruptcies or price gaps for the worse.
- [ ] **Step 3: Stop.** The Planner brings the table to the user. The user chooses which switch and values (if any) to ship, and whether the 30-year `economy_health` should gain a delivered-share pass rule and its threshold.

### Task 5: Ship the user's choice

Runs only after the user's decision is written in `.superpowers/sdd/request-board/review.md`.

**Files:** `data/free/config.csv`, `data/fullscale/config.csv` (the approved values, comments naming the decision and date); if approved, `engine/fes-sim/tests/economy_health.rs` (the delivered-share rule); every fixture the change moves (re-record with `fes-golden record --all --data ../data/free`).

- [ ] **Step 1:** Set the approved values. If the user approved a delivered-share rule, add it to `economy_health` with the approved threshold and run it before the config change to show it fails on today's values.
- [ ] **Step 2:** Re-record fixtures; report how many files changed and their size change.
- [ ] **Step 3:** Run `economy_health` (30 years, seeds 1–3, release) and the gates. Report every printed line that differs from the Task 4 S0 run.
- [ ] **Step 4: Commit** `Requests: apply the approved request-board settings`.

## Not in this plan

- The aggregate fill path (`lod.mode` 0) and full-scale turn budget.
- The facility reward cap (spec §6.3: break-even) and the town top-up rule.
- Any change to `RequestFilled`'s meaning.
