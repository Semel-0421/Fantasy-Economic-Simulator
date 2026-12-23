# Seasons Core Implementation Plan (stage 1 of seasons, manor and patronage)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the world a harvest calendar, spoilage by good and fresh-first eating, so that farms grow all year and sell at harvest, perishables force preserving, and grain is priced as stock kept until the next harvest.

**Architecture:** Nine tasks, one commit each. Data and a pure calendar first; then the engine in the order goods move (grow, release, spoil, eat, price); then views, two formulas and a 3-year run. New rules live in a new `seasons/` module and `pricing/fresh.rs`. A harvest is released by the production job itself, and shelves spoil inside the pricing system, so both reuse the paths that exist for output and for loss.

**Tech Stack:** Rust workspace under `engine/` (`fes-core`, `fes-data`, `fes-save`, `fes-golden`, `fes-sim`), CSV data under `data/free` and `data/fullscale`. **[Planner 2026-12-22]** `fes-wasm` and the web loader are removed from the project (user 12-19); `fes-forecast` is not on this line (Task 8).

**Spec:** `Docs/superpowers/specs/2026-12-15-seasons-manor-patronage-design.md` (Korean copy beside it). Read it first; rule ids (C1, G3, R2, F2) below are its.

**Reviews:** Codex reviewed this plan three times on 2026-12-15 (`.superpowers/sdd/seasons-manor-patronage/codex-plan-review.md`, `-2.md` and `-3.md`, local), and four Claude agents a fourth time (`claude-parallel-review-4.md`, with the Planner's triage; "fourth" below). Codex and Cursor reviewed that revision (`codex-plan-review-5.md`; "fifth" below). "Finding n" below is the first review's, "second finding n" the second's, "B n" and "M n" the third's.

**State (user, 2026-12-15):** Tasks 0, 1, 2, 4, 7, 8 and 9 are revised through the fifth review. **Tasks 3, 5 and 6 are not buildable as written**: their interfaces are settled by a spike first (see "The spike" below), and the Planner rewrites them from its report.

**Order (fifth; Task 8 moved by the Planner 2026-12-22):** Task 0 with the sold-out base line; Tasks 1 and 2; the spike, on the tree with Tasks 1 and 2 and Task 4's store rule; Task 4 and Task 7's calendar and forecast views (these do not wait for the spike's report); the Planner's rewrite of Tasks 3, 5 and 6, their build and Task 7's `crop_view`; Task 9. **[Planner 2026-12-22]** Task 8 is out of this order: it needs the `fes-forecast` crate and waits until the formula-checks package (`claude/formula-checks-f8`) is joined. Stage 1's acceptance (Task 9) does not wait for it.

## Revision after Task 0 (2026-12-22)

Task 0 Steps 1 to 4 re-read the anchors on `claude/seasons-stage1` (`d5b12cc0`, on M2's `480d61a4`); the result is in `.superpowers/sdd/seasons-manor-patronage/anchors.md` and `task0-report.md` (local). The Planner's decisions on it, each marked **[Planner 2026-12-22]** where it changes the text below. No rule or value of the spec changes.

1. **wasm is gone** (user 12-19). Every wasm and web item is deleted or rewritten: the Tech Stack line, the Global Constraints (the wasm 11-turn fixture, the web benchmark), Review Focus 7, Task 1's web and wasm tests and its Steps 6 and 7, Task 7's `WasmSim::view` dispatch and `node.rs` tests. Task 7's views are plain `pub fn`s in `views.rs` / `views/*.rs`, as the other views are, with engine tests. `web/src/data/files.ts` is not changed. How the Steam client loads `harvest.csv` and `food_groups.csv` is the client plan's (see "Not in this package").
2. **Task 8 waits** for the formula-checks package to be joined (it needs `fes-forecast`, which is on `claude/formula-checks-f8`). It leaves stage 1's build order; Task 9 does not wait for it.
3. **Test commands.** fes-sim's integration tests are one binary (`tests/main.rs`). Every `cargo test -p fes-sim --test X` is now `cargo nextest run -p fes-sim --all-features -E 'test(/^X::/)'` (several files joined with `|`), and a task that adds a test file registers it with a `mod` line in `tests/main.rs`. Builds use a `CARGO_TARGET_DIR` on D:.
4. **Tests and fixtures** (user 2026-12-22). Tests check technical errors mechanically: panic, invariant, conservation, save/load, determinism. Recorded numbers are no gate. The pinned-fixture and hash tests that move are listed once in the package report with the reason and are not run as gates; nothing is re-recorded inside this package. Steps that prove a real invariant stay.
5. **Roles** follow execution plan section 12: the builder is chosen at dispatch (Codex, or Claude on Opus or cheaper), the other side reviews, Antigravity reads before a push, Copilot is dropped. Pushes, joins, benches and long runs need the user's yes each time.
6. **Task 3** releases in both facility paths: `run_facility` and `job/survey.rs::apply` (or in a function both call); the file joins Task 3's Files and spike question K1. The moved anchors are noted where a task names an old place.
7. **Task 4** adds `agents/seeding/opening/opportunities.rs` (a reader of the decay keys) to its Files, and names `economy/metal_purchases.rs` as a second writer of `DemandForecast.produced` that `spoiled` must match. `parity.rs` has no `market_decay` rows: that step is dropped.
8. **Task 5, K8 and K10:** `household_wish_parallel` is a fourth live reader.
9. **Order against the packages in flight.** Stage 1 code starts only after aid Task 2 is joined into `claude/plan4a-impl` (same production job and config files; K13 needs the aids as built). It may run beside the unified stock market package: in the config files each package edits only its own keys; Task 3's change to `production/upkeep.rs` is made after the stock market package's Tasks 4 to 6 are committed, or goes to the lead as a patch at the join. Shared pinned files (`tests/main.rs`, `build.rs`, `agents_society.rs`, `old_save.rs`, `world_module.rs`, `Docs/GDD/03_Decisions.md`) are merged by the lead at the join.
10. **Seed.** Task 9's run and Task 0 Step 5 use seed 1, era 1.
11. **Task 0.** Steps 1 to 4 are done (2026-12-22, result in `anchors.md`). Step 5 (the 156-turn base line) waits for the user's yes and needs throwaway recording code on a scratch branch, as the report describes.

## Scope (user, 2026-12-15: reduce the scope first)

The spec is built in three stages. **This plan is stage 1.** Stage 2 (the manor, M1-M10) and stage 3 (patronage, P1-P8) are drafts in `2026-12-15-manor-patronage-drafts.md`; each needs its own plan and the user's go-ahead. Nothing in the spec is dropped; what is not here is deferred.

In stage 1: C1, C2, C3 (nation and region), C4, C5, G1-G4, G6 (as a view), G8, R1-R3, R5, R7, F1-F6, and the 52-week buffer of D6.

Deferred from the seasons part of the spec, and why:

| Deferred | Rule | Why |
|---|---|---|
| A village's own offset of ±1 week | C3 | it puts villages of one region in different harvest years (finding 24); every node uses its region's calendar |
| Seasonal home output | G7 | per-village crop state under absorbed markets (finding 5); home produce stays weekly |
| Named drought and bumper news | G5 | saved news tags and subjects (finding 23); the yield applies and the forecast view shows it |
| Spoilage on the road, in the player's cart and in warehouses | R2 | one unit could spoil twice a week across holders (finding 14); shelves and input stores only. Until it is built a player's warehouse keeps fish for ever |
| Warehouse capacity and the 25% share | R4 | the storage charge already exists; without R6 no dealer hoards |
| Price history and the dealer's time arbitrage | R6 | undefined for goods without a season and for long projections (finding 25) |
| F11, F13, F14, F15 | 5.7 | follow their rules |

### Not in this package **[Planner 2026-12-22]**

- **The client's data files.** How the Steam client loads `harvest.csv` and `food_groups.csv` (and shows the Task 7 views) is the client plan's (Codex). This package does not change `web/src/data/files.ts` or anything under `web/`.
- **Task 8** (F10, F16), until the formula-checks package is joined (Order above).

## Global Constraints

- **Base.** Built as a part of Plan 4 (user, 2026-12-15), not as a plan of its own after it. It still needs Plan 3 and the aid redesign on its base (spec section 6; K13). **[Planner 2026-12-22]** It is built from M2 (`480d61a4` of `claude/plan4a-impl`, execution plan sections 10 and 12), and its code starts only after aid Task 2 is joined into `claude/plan4a-impl`: aid Task 2 writes the same production job files (`job.rs`, `production/mod.rs`, `job/tests.rs`, `job/survey.rs`, `agents/module.rs`) and config files, and K13 needs the aids as built.
- **Roles** **[Planner 2026-12-22]** (execution plan section 12). The builder of each task, the spike included, is chosen at dispatch: Codex, or a Claude session on Opus or cheaper. The other side reviews; nobody gates their own commit. Antigravity reads the outgoing range before a push. Copilot is dropped. Pushes, joins, benches and long runs need the user's yes each time.
- **Packages beside it** **[Planner 2026-12-22]**. It may run beside the unified stock market package. In the config files (`fields.rs`, `defaults.rs`, `config/mod.rs`, `parity.rs`, both `config.csv`) each package edits only its own keys. Task 3's change to `production/upkeep.rs` is made after the stock market package's Tasks 4 to 6 are committed, or goes to the lead as a patch at the join. Shared pinned files (`tests/main.rs`, `tests/build.rs`, `tests/agents_society.rs`, `tests/old_save.rs`, `tests/world_module.rs`, `Docs/GDD/03_Decisions.md`) are merged by the lead at the join.
- **Names.** Every file, function and field below was read from `codex/plan3-impl` at `aa11298` (Plan 3 step 12). Task 0 re-reads them on the base; a renamed one is replaced and named in the commit body; if the behaviour it had is gone, stop and ask the Planner. **[Planner 2026-12-22]** Task 0 re-read them on 2026-12-22 (`anchors.md`); the moved ones are noted in the tasks that name them.
- Determinism: only `DetRandom` and `det_hash` keyed by the world seed. Integers only in `fes-sim`. No hash-map iteration order.
- **Saves.** A save made with other data is refused by its data hash (`Simulation::load_with`; `tests/old_save.rs`), and this build changes the data, so no save from before it loads and no migration is written. Every new component has a key and a version, and a save made mid-season must load and continue identically.
- Money is conserved: every new payment is a `transfer` between existing accounts or an `Accrual`. Stage 1 adds no new payment.
- Golden hashes change; equality is not a gate. **Tests and fixtures** **[Planner 2026-12-22]** (user 2026-12-22): tests check technical errors mechanically (panic, invariant, conservation, save/load, determinism); recorded numbers are no gate. The pinned-fixture and hash tests that move (data fixtures under `engine/fixtures/data/`, simulation hashes, recorded runs, system lists, byte pins such as `TURN0_KEYS`: Task 0's lists in `anchors.md`) are listed once in the package report with the reason and are not run as gates. Nothing is re-recorded inside this package. A step that proves a real invariant (a save that continues identically, money conserved, a cost that closes) stays a gate.
- File and function limits of the refactoring standards hold; split a file before it crosses them.
- Each commit leaves the workspace compiling: `cargo check --workspace --all-targets` from `engine/`.
- **Test commands** **[Planner 2026-12-22]**. fes-sim's integration tests are one binary (`tests/main.rs`): a test file `X` runs as `cargo nextest run -p fes-sim --all-features -E 'test(/^X::/)'`, several joined with `|` inside `-E`. A task that adds a test file under `engine/fes-sim/tests/` registers it with a `mod` line in `tests/main.rs`. Every build and test sets `CARGO_TARGET_DIR` to a directory on D: (for example `D:/FES-work/seasons-target`).
- Gates before each commit, from `engine/`: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` for the crates touched, the unit tests of the files touched and every test file the task names, less the pinned-fixture and hash tests of Task 0's lists. The full default suite (`cargo nextest run --workspace --all-features`) runs in Task 9.
- Commits follow `Docs/superpowers/agent-rules.md` sections 3 and 4: the co-author line, the builder's commit-batch check with the gate evidence of the checked tree, review by the other side **[Planner 2026-12-22]**, commit by path only (`git commit -m "..." -- <paths>`). Never commit `Packages/` or `ProjectSettings/`. Do not push.
- Placeholder numbers are copied from the spec as written. Do not tune them.
- Statistical tests pin their seed and key range in the test; a behavioural price test states its start price, stock, demand and cadence in its fixture and also asserts the price cell it built.

## Where the plan departs from the spec

The user approved D1-D11 on 2026-12-15. Those that touch stage 1 (the others are in the drafts file):

| # | Spec | Engine as read | What is built |
|---|---|---|---|
| D4 | F3: one curve for the group | Demand is computed per market cell | Each good keeps its own curve at its own price; the group only moves weight between its members |
| D5 | R5: a holder offers part of its stock | All stock sits on the shelf as lots | The offer changes what the price reads as supply. Everything on the shelf can still be bought |
| D6 | M4: entry and exit read 52 weeks | A facility closes after 5 weeks of unpaid wages | A seasonal facility starts with cash to its next season's end and keeps 52 weeks of costs before it pays dividends |
| D10 | G6: a row on the region's screen | — | The engine exposes views (Task 7). Web screens belong to the pixel UI plan |
| D11 | G8: markets start as if they had run | `start.stock_weeks` seeds shelves | Only goods of R5 (grain) get the even-sale stock; other shelves start as today |

Two more follow from the scope cut: every node of a region shares one calendar (C3 without the village offset), and F6 stays a guideline with no loader check (the spec keeps produce at `base_demand` 12, a city weight of 48 against a cap near 20, and leaves the decision to the acceptance run).

**Weights.** A good outside the food and drink categories has its `base_demand` in every grade a market sells; a food product's is split by `food.<grade>.demand_permille` (360, 500, 100, 40) (`database.rs::grade_demand`). A city carries four grades, a village Low and Mid. The spec's F1, F5 and F6 were corrected for this on 2026-12-15: fish `base_demand` 4, group needs counted per market from the cells it carries.

### Planner decisions of the second revision

These settle second-review findings where the spec is silent or the engine forces a choice. They are the Planner's and the user can change them.

| # | Decision | Why |
|---|---|---|
| S1 | A harvest is released inside the production job, before the week's growth | the output path (`emit`, `consign_to_market`, `pay_haul`, subsidies, observations) is the job's (second finding 4) |
| S2 | Harvest units that find no room stay due and join the next harvest's target; a crop that grew any unit yields at least 1 | no cost is ever written off, so no new loss path is needed (second finding 3) |
| S3 | R7 protects the buyer in the week of purchase: households eat at once, and input stores spoil before production, so a purchase is first exposed a week later. Whatever lies on a shelf after the week's eating is stock and spoils from the first pass: a trader's goods, and also what a town request delivered beyond that week's wish (M5) | input lots carry no intake turn (second finding 6) |
| S4 | Shelves spoil inside the pricing system, every turn, between its price pass and `close_spoilage` | `close_spoilage` is private and runs while the market store is taken out of the world (second finding 7) |
| S5 | Home produce is taken off the greens group's need at anchor prices before the rest is split between fresh and preserved | at the choke price the fresh wish is 0 and nothing would be eaten (second finding 11) |
| S6 | The group multipliers are a saved component that every live demand reader uses | town requests and order forecasts compute wishes outside the pricing pass (second finding 12) |
| S7 | The forecast of every seasonal good of a place appears 8 weeks before the place's earliest season, as G6 says | the first revision published per good (second finding 18) |
| S8 | `climate` and `hemisphere` may be set on continent, nation and region rows only | a village override would break the one calendar per region (second finding 19) |
| S9 | The opening crop has no cost basis and the opening harvest has yield 1000‰ | there is no run to take a cost from (second finding 16) |

### The spike (user, 2026-12-15: Tasks 3 and 5 go to a trial build)

Three reviews changed Tasks 3 and 5 each time: the production job and the consumption pass cannot be fitted from a document. After Task 2, on the tree that holds Tasks 1 and 2 (with Task 4's store pass and store target, or the same rule written into the spike), the builder chosen at dispatch (**[Planner 2026-12-22]** was: Codex) builds a throwaway spike on a branch of its own (never merged, never pushed) that makes the smallest seasonal farm and the smallest food group run, and reports the interfaces it needed. It decides nothing about rules; S1, S2, S5 and S6 give the direction. It must answer:

| # | Question | From |
|---|---|---|
| K1 | Who advances a harvest when a week is skipped: a business-blocked facility never enters `run_facility` (a blocked first week, a whole blocked season). The three states of a farm's week (before the season with last harvest's rest still due; in season from the real start, not from the harvest year's first turn; after it) and what `run_production` hands the job for each. **[Planner 2026-12-22]** Both facility paths: `run_facility` and `job/survey.rs::apply` ("`run_facility` from a current reading", which also zeroes `facility_handed[f]` and runs the facility); the release goes into both or into a function both call | B1 |
| K2 | The placement constructor for a fixed quantity: cell and haul of the current route through `Lines.output_grades`, no production modifier, the warehouse only for `OWNER_PLAYER`, `stored + handed` capped before `take`, the `i32` limit | B2 |
| K3 | The weekly cost D6's 52-week buffer is computed from (`Upkeep::run` uses this week's upkeep and input cost, which fall in a short or blocked week). One `grown_units` figure used by `wages_due`, `facility_handed` and the output wage, so that booked and paid payroll agree for a farm with a warehouse or without a market | B3 |
| K4 | Which counter the forecast reads for a release: shelf units only, not warehouse units | M1 |
| K5 | `CropCost` with a valued zero, exhausted records dropped, and the quotient-and-remainder division `ProductionCost::allocate` uses; how `StandingCrops` is taken out of the world beside `InputStore` | M2 |
| K6 | What happens to a crop when its facility is repurposed, changes owner or leaves the company tax | M3 |
| K7 | The start: one basis for a farm's weekly output and the region's supply, the subtraction at an exact start, the `max` with `start.stock_weeks`, the cash horizon | M4 |
| K8 | The canonical inputs all four readers use for a cell's anchor quantity (today `Scratch::wish` takes the category demand modifier and a value modifier with specialty, `weekly_order` both modifiers, specialty and the wealth multiplier, `household_wish` a multiplier of 1; **[Planner 2026-12-22]** and `household_wish_parallel`, the forked twin of `household_wish`, a fourth live reader that must call the same allocation), tested with an event on one category only. Group demand from settled per-cell anchor quantities: the group's net units allocated to fresh and preserved cells with deterministic remainders, each cell's price response after that, how the necessity and luxury parts of High and Best are carried, and one allocation that all four readers call | B5 |
| K9 | `consume_cell` for a grouped fresh cell: the withdrawal, `eaten`, `to_buy` and `luxuries` without subtracting home twice, and home in `wanted` and `met` once; home pickles (`home_output` 10, a preserved member) beside home produce | B4 |
| K10 | The other readers (`refresh_needs`, `requests/town.rs::scan`, `weekly_order`, and **[Planner 2026-12-22]** `household_wish_parallel`): which home amount each still subtracts, the first turn, and goods households receive after the snapshot | M7 |
| K11 | The offer of a kept good inside its season (Task 6): the harvest still to be released counts as offered, so the price does not climb through the harvest, and nothing is offered twice or offered that cannot be sold (seed, warehouse units). A slow market's interval that crosses a harvest start, where `weeks + elapsed − 1` does not hold. What `step_cell` reads from `StandingCrops` for a market, and an in-season price test | fourth, Task 6 |
| K12 | A year's grain on the shelf against the three readers of whole stock: the quarterly production plan (`demand_forecast.rs::plan_makers`, target from stock, floor `forecast_min_plan`, multiplied into growth by `planned_output`), the investment check (`investment.rs`, stock above 26 weeks of one facility's output refuses the build) and `contract_system.rs::agree_terms`. Report what each does over two harvests and the smallest reading that keeps farms growing | fourth |
| K13 | Seed of a seasonal farm under the aid redesign (seed is a required input a facility supplies from its own output before it sells): output reaches the input store only at release, the slot has a cap, and produce seed spoils at 80‰ a week in the store (Task 4). Report whether a farm can run short of seed between harvests. Retained seed is a third destination of a release beside warehouse and shelf: reconcile `units taken = seed kept + warehouse + shelf` and the basis of each (no haul on seed), keep seed out of the forecast's counter (K4) and the offer (K11), and say whether a seed-only release counts as a harvest released | fourth, fifth |

The spike's main fixture has no prehistory, greens as the group and a calendar pinned so that two releases finish inside about 110 turns (one harvest alone is the unvalued opening crop); each data set is also built once with its own prehistory for K7 and K10. A run does not reach every state, so these are forced in tests of their own: a blocked week and a blocked season, a repurposing, a change of owner and of tax group with a crop standing, an investment candidate, a contract on an eligible route, a full shelf, a full warehouse, no outlet, and a save in mid-season with a partly released valued crop and a group snapshot that continues identically. Its report holds: final signatures and call sites per question, the state table of K1, every file touched (struct literals in tests included), each conservation test with its numbers, what failed or was stubbed, and every rule question it could not settle.

The spike's tests are the conservation checks: every cost channel of a crop closes (run cost plus release haul equals released basis plus what is left), payroll booked equals payroll paid, and a group's need at anchor prices equals home eaten plus fresh plus preserved wishes. Home produce is tested at 2 and at 5 times the anchor (the necessity choke is 5000‰).

## Review Focus

1. **A season that crosses the calendar new year** (southern warm produce: start 14 + 26 = 40, 30 weeks, so weeks 40 to 69): release continues through week 0 and the harvest index does not change there. Test in Task 2.
2. **A market that reprices every N turns:** shelves spoil every turn in every market, so stock that arrived in the last week of the interval loses one week, not N. Test in Task 4.
3. **A food group with a member missing:** no preserved stock on the shelf, no fresh cell in the market, `canned_food` absent before era 3, a village with two grades. The share is defined in each case and nothing divides by zero. Test in Task 5.
4. **Home produce when fresh is dear:** a village with its own produce eats it first even at the choke price, and buys that much less preserved food. Test in Task 5.
5. **A full market or warehouse at harvest:** what cannot be released stays due and is released later; nothing panics and no cost is lost. Test in Task 3.
6. **A save in the middle of a season:** loads and runs the same turns as the run that was not saved. Test in Task 3.
7. **[Planner 2026-12-22]** Removed: it was the wasm web build, which is gone (user 12-19). That the shipped data sets have seasons and food groups is tested in Task 1 (`harvest_rows_are_the_specs`, `food_groups_are_the_specs`); how the Steam client loads them is not in this package.

---

## Task 0: Re-read the anchors

**Files:** none changed.

**State [Planner 2026-12-22]:** Steps 1 to 4 were done on 2026-12-22 on `claude/seasons-stage1` (`d5b12cc0`); the result is in `anchors.md` and `task0-report.md` beside it (local). Step 5 has not run.

- [x] **Step 1:** On the base commit, confirm each anchor exists and does what is written here. Record the result in `.superpowers/sdd/seasons-manor-patronage/anchors.md` (local, not committed).

  | Anchor | What it must still do |
  |---|---|
  | `economy/pricing/reprice.rs` `step`, `Reprice::step_cell` | takes `sold_owned` and `deposited_owned`, quotes stock through `MarketExchange::quote_stock` when foreign or agency stock is present, builds `PriceCell { stock: offered − deposits, supply: deposits, demand: cleared_demand }` with `offered = available + sold`; `step` adds `input_bid` and clears the demand; calls `decay_loss`, `spoil_with_owners`, pushes a spoilage record into `cash.spoilage` |
  | `economy/pricing/mod.rs` `PricingSystem::execute`, `run`, `scratch`, `close_spoilage`, `grow_at_home` | `execute` takes `MarketStore` and `HouseholdCash` out of the world, grows home output, runs the pass, drains `cash.spoilage` through `close_spoilage` (owners, agency, consignment bound, loss evidence, the tax book's carrying loss), puts both back |
  | `economy/pricing/consumption.rs` `Scratch::wish`, `consume_cell` | one wish per cell; eats `min(home_grown[c], wish.met)` first |
  | `agents/merchants/needs.rs` `household_wish`; `agents/demand_forecast.rs` `weekly_order`, `at_anchor`, `measure_markets` | the other readers of household demand; `measure_markets` folds `stock_at_start + produced − stock` into the forecast |
  | `agents/production/mod.rs` `run_production`; `production/job.rs` `run_facility`, `make_goods`, `has_output_room`, `bid`, `ProductionCost` | `run_facility` zeroes `facility_handed[f]`, `make_goods` builds one `ProductionCost` (wages through `operating_expense`, tax part 0) and calls `emit_costed`; `ProductionCost { financial: Option<{book, group}>, tax_raw: i128 }` is private with `allocate(from, weight, total, group, tax_group, haul)` |
  | `production/job/output.rs` `output`, `plan_storage`, `emit_costed`, `emit`, `consign_to_market` | the only path from a run to stock; `plan_storage` is for the player's facilities; `consign_to_market` adds to `facility_handed`; `emit` adds to `cell_produced` and observes |
  | `agents/production/upkeep.rs` `Upkeep::run`, `pay_dividend` | payroll from the handed units; bankruptcy counter; dividends above `dividend_buffer_weeks` |
  | `economy/markets.rs` `WholesaleProjection::price_band`; `agents/intermediation/agency/offer.rs` `MarketTerms::sales` | linear decay behind a cover; `sales` adds the gross units to `planned_units` and the loss-adjusted units to `batches`, for `week < end` |
  | `agents/input_store.rs` `InputStore`, `InputLot { units, basis }`, `take_with_basis` | stored inputs by lot, oldest first; never spoils |
  | `stats/losses.rs` `CarryingLossCause`, `LossClass`, `CarryingLossEvidence::record`; `stats/price_save.rs` `impl Wire for CarryingLossCause` (tags 0 to 3); `tax_books/stock.rs` `record_carrying_loss` | loss kinds, their saved tags, and the tax posting of a lost lot |
  | `agents/start/demand.rs` `solve`; `start/balances.rs` `seed`, `distribute_opening_stock`, `check_supply`; `builder.rs` | the start sizes facilities from demand with `start.balance_spread_permille`, seeds cash and shelves, rejects a continent whose coins and stock exceed its money, then runs `world.prehistory_weeks` |
  | `simulation.rs` `load_with`; `world/mod.rs` `load_sections`; `fes-data` `compute_hash` | a different data hash or a missing section is refused |
  | `web/src/data/files.ts` `REQUIRED_FILES`, `OPTIONAL_FILES`; `fes-wasm/src/lib.rs` | the web loads a fixed list of data files (**[Planner 2026-12-22]** gone: `fes-wasm` was removed; see the Revision) |
- [x] **Step 2:** List every reader of `market_decay_permille` and `market_decay_cover_weeks`; the name of the household shortage `step_cell` reads; where `DemandForecast.produced` is filled; whether `InputStore` and `DemandForecast` are saved and at which version. Tasks 3, 4 and 9 use the list.
- [x] **Step 3:** If an anchor's behaviour is gone, stop and ask the Planner.
- [x] **Step 4: The fixture lists.** Name every test that compares a recorded data fixture and every test that compares a simulation hash, in `anchors.md`. **[Planner 2026-12-22]** These lists are what the package report names as moved; none is re-recorded or run as a gate (Global Constraints).
- [ ] **Step 5: The sold-out base line.** **[Planner 2026-12-22] Waits for the user's yes.** On the base commit, on a scratch branch (`claude/seasons-baseline` from `d5b12cc0`, never merged, never pushed), add throwaway recording code: a minimal `WeekDemand` record (the bid of short input lines counted before the affordability guard in `bid_for_inputs`, the household demand left unmet in `buy_up_chain`; recording only, no change of behaviour), `longest_sold_out`, and an ignored test `engine/fes-sim/tests/seasons_baseline.rs` registered in `tests/main.rs`. Run both data sets from their own directories and config, seed 1, era 1, with their own prehistory, for 156 turns after the prehistory and record `longest_sold_out` per staple per market; include a plains village, which holds grain cells through its specialty. Run from `engine/` with `CARGO_TARGET_DIR` on D: and `cargo nextest run -p fes-sim --all-features --run-ignored only -E 'test(/^seasons_baseline::/)' --no-capture`. If the base already exceeds 8 anywhere, bring the Planner the figures before Task 1.

---

## Task 1: Data and loaders

**Files:**
- Modify: `engine/fes-core/src/enums.rs` (`Climate`, `Hemisphere`)
- Modify: `engine/fes-data/src/map.rs`, `defs.rs`, `database.rs`, `enum_names.rs` (the `preserved` tag, `GoodTags::PRESERVED` and `GoodTraits.is_preserved` exist already; `pickles` has the tag)
- Create: `engine/fes-data/src/harvest.rs`, `engine/fes-data/src/food_groups.rs`, `engine/fes-data/src/config/seasons.rs`
- Modify: `engine/fes-data/src/config/fields.rs`, `defaults.rs`, `mod.rs`, `parity.rs`
- Modify: `data/free/` and `data/fullscale/`: `map_nodes.csv`, `goods.csv`, `events.csv`, `config.csv`; create `harvest.csv`, `food_groups.csv` in both
- Modify: `engine/fes-sim/tests/world_module.rs` (`map_of` builds `MapNodeDef` literally; a shared pinned file, merged by the lead at the join)
- Test: `engine/fes-data/tests/seasons_data.rs` (new; fes-data tests are separate binaries, no `mod` line needed), `tests/config.rs`, `tests/database.rs` (`map_without_routes_file_loads` gains the two columns)
- **[Planner 2026-12-22]** Not changed: `web/src/data/files.ts` and `fes-wasm` (removed). No data fixture is re-recorded; the fixture tests that move are listed in the package report (Global Constraints).

The decay keys and fields (`market.decay_permille`, `market.decay_cover_weeks`) are **not** touched here; Task 4 removes them with their readers.

**Interfaces (produces):**
- `fes_core::Climate { Warm, Temperate, Cold }`, `fes_core::Hemisphere { North, South }`.
- `MapNodeDef.climate: Option<Climate>`, `MapNodeDef.hemisphere: Option<Hemisphere>` (a blank column is `None`); both enter `MapDef::compute_hash`. `MapDef::load` rejects a continent row without both and a value on a row below the region level, each naming `map_nodes.csv` and the key (S8). A `MapDef` built in code with a continent at `None` fails in `build_nodes` with a `SimError` naming the node.
- `GoodTraits.spoil_permille: i32` (column `spoil_permille`, blank = 0, 0 to 1000).
- `HarvestDef { base_good: i32, climate: Climate, start_week: i32, length_weeks: i32 }`; `GameDatabase.harvests`; `GameDatabase::harvest(base_good, climate) -> Option<&HarvestDef>`; `GameDatabase::is_seasonal(base_good) -> bool`. `start_week` 0 to 51, `length_weeks` 1 to 40.
- `FoodGroupDef { key: String, fresh: i32, preserved: Vec<i32> }` (base-good indices); `GameDatabase.food_groups`.
- `harvest.csv` and `food_groups.csv` are optional to the loader (an old test source has neither) and enter the database's `content_hash` when present. The shipped data sets always have both (**[Planner 2026-12-22]** "and the web" removed).
- Config (key → value): `households.fresh_premium_permille` 1500; `seasons.harvest_year_lead_weeks` 10; `seasons.forecast_lead_weeks` 8; `seasons.drought_permille` 880; `seasons.bumper_permille` 1130; `seasons.keep_spoil_permille` 5; `seasons.min_offer_weeks` 4. The loader rejects `harvest_year_lead_weeks < forecast_lead_weeks + 2` and `harvest_year_lead_weeks + 2 + 40 > 52`, naming both keys.

- [ ] **Step 1: Write the failing tests** in `tests/seasons_data.rs`, each for both data sets unless it builds its own source:
  - `harvest_rows_are_the_specs`: `grain` warm (32, 8), temperate (36, 6), cold (38, 4); `produce` warm (14, 30), temperate (24, 16), cold (28, 10); nothing else is seasonal.
  - `a_harvest_row_needs_a_raw_good_and_all_three_climates`: a row for `bread`, a good with two climates, a climate given twice, `start_week` 52, and `length_weeks` 0 and 41 each fail with a message naming `harvest.csv` and the good. A source without `harvest.csv` loads with no seasonal good.
  - `spoilage_is_the_specs`: `grain` 1, `produce` 80, `meat` 150, `fish` 250, `flour` 2, every other good 0; −1 and 1001 are rejected; 1000 loads.
  - `preserved_goods_are_tagged`: exactly `pickles`, `salt_fish`, `sausage`, `cheese`, `canned_food`. `the_preserved_tag_changes_nothing_else`: a source with and without the tag on `cheese` gives the same `base_demand`, class and market cells.
  - `food_groups_are_the_specs`: greens (`produce` | `pickles`, `canned_food`), meat (`meat` | `sausage`), fish (`fish` | `salt_fish`); at era 1 `canned_food` is not loaded and the greens group has one preserved good.
  - `a_food_group_member_must_be_a_household_necessity`, `a_good_sits_in_one_group`, `a_preserved_member_needs_the_tag`: each fails with a message naming `food_groups.csv`.
  - `fish_is_bought_by_households`: `fish` has tag `consumer`, is neither luxury nor semi-luxury, and has `base_demand` 4 in each of its four grades. (A household necessity, here and for food groups, is a good with `CONSUMER` that is neither.)
  - `group_weights_by_market_level` (second finding 1): summing `base_demand` over the grade cells a market level carries (the test matches the `market_profiles.csv` rules itself), a city has greens 48 + 16 = 64 (76 from era 3), meat 40 + 20 = 60, fish 16 + 20 = 36; a village has greens 24 + 13 = 37 (48 from era 3), meat 20 + 17 = 37, fish 8 + 17 = 25. (A food product of 20 splits 7, 10, 2, 1; of 16 splits 6, 7, 2, 1; of 12 splits 4, 7, 1, 0.)
  - `every_continent_has_a_climate_and_a_hemisphere`; `a_continent_without_one_is_rejected` and `a_village_with_a_climate_is_rejected` (messages name `map_nodes.csv` and the key).
  - `the_lead_must_hold_the_forecast_and_the_longest_season`: lead 9 with forecast 8, and lead 11, are rejected.
  - `the_new_files_change_the_data_hash`: the hash with `harvest.csv` differs from the hash without it; the same for `food_groups.csv`; a changed climate changes `MapDef::compute_hash`.
  - `drought_and_bumper_harvest_are_gone`: `events.csv` has neither key; `festival` remains in both data sets and `mine_collapse` in `data/free` (fullscale has only `drought` and `festival` today).
  - **[Planner 2026-12-22]** The wasm and web tests (`the_web_data_has_seasons`, `season_counts`, `the_wasm_fixture_lists_the_web_files`) are deleted: `fes-wasm` is removed.
- [ ] **Step 2: Run** `cargo test -p fes-data --test seasons_data`; all fail.
- [ ] **Step 3: Build the loaders** to the interfaces above.
- [ ] **Step 4: Edit both data sets.** `harvest.csv` header `good,climate,start_week,length_weeks`; `food_groups.csv` header `group,fresh,preserved` with `|` between preserved goods. `goods.csv`: the new column, the four new `preserved` tags, `fish` as above. `events.csv`: delete the rows of the two keys that are present (no engine source reads either key). `config.csv`: add the new keys, each with a one-line comment naming the spec rule.
- [ ] **Step 5: Climate and hemisphere in `map_nodes.csv`.** Columns `climate`, `hemisphere`. Both maps are hand-kept: set them on continent rows only, in key order: temperate north, warm north, cold north, temperate south, warm south, then again (`data/free` has two continents).
- **Step 6** **[Planner 2026-12-22]**: deleted (it edited the web file lists; the web loader has no engine and the client's loading is not in this package).
- [ ] **Step 7: Run** **[Planner 2026-12-22]** `cargo nextest run -p fes-data` (default profile: the seven known-red C# parity fixture tests stay excluded and are listed in the package report, not re-recorded), `cargo nextest run -p fes-sim --all-features -E 'test(/^world_module::/)'` less the pinned tests of Task 0's list, and `cargo check --workspace --all-targets`, each with `CARGO_TARGET_DIR` on D:; commit.

---

## Task 2: The calendar

**Files:**
- Create: `engine/fes-sim/src/seasons/mod.rs`, `engine/fes-sim/src/seasons/calendar.rs`, `engine/fes-sim/src/seasons/calendar_tests.rs`
- Modify: `engine/fes-sim/src/lib.rs`, `engine/fes-sim/src/world/nodes.rs`

**Interfaces (produces):**
- `NodeTable.climate: Vec<Climate>`, `NodeTable.hemisphere: Vec<Hemisphere>`: a node's own value, else its parent's (C1). `NodeTable.calendar_place: Vec<i32>`: the node's `WorldLevel::Region` ancestor (itself if it is a region), else its nation, else its continent, else itself. A node's calendar is its calendar place's: that place's effective climate and hemisphere, offsets and draws. Since no row below a region carries either value (S8), every node of a place also has the place's climate.
- In `seasons::calendar`:
  ```rust
  pub struct Harvest { pub index: i32, pub start_turn: i32, pub length: i32, pub shift: i32, pub yield_permille: i32 }
  pub struct Calendar { /* built once per world: seed, lead weeks, per calendar place × seasonal good the base start and length */ }
  impl Calendar {
      pub fn new(seed: u64, nodes: &NodeTable, db: &GameDatabase, config: &SimulationConfig) -> Self;
      /// The harvest whose year holds `turn`. `None` when the good has no season at the node.
      pub fn harvest(&self, node: i32, base_good: i32, turn: i32) -> Option<Harvest>;
      /// The harvest of a given index (may be negative: its year began before turn 0).
      pub fn harvest_at(&self, node: i32, base_good: i32, index: i32) -> Option<Harvest>;
      /// 0-based week inside the season of the harvest year that holds `turn`, or `None` outside it.
      pub fn week_in_season(&self, node: i32, base_good: i32, turn: i32) -> Option<i32>;
      /// Weeks from `turn` to the first season start after `turn`. Never 0: in a season's first week it is the gap to the next.
      pub fn weeks_to_next_start(&self, node: i32, base_good: i32, turn: i32) -> Option<i32>;
      /// The last turn at or before `turn` on which a season started (may be before turn 0).
      pub fn last_start(&self, node: i32, base_good: i32, turn: i32) -> Option<i32>;
      /// The seasonal good whose `start_week` is smallest for the node's climate (the forecast cohort's leader, S7).
      pub fn earliest_good(&self, node: i32) -> Option<i32>;
  }
  pub fn place_offset(seed: u64, nodes: &NodeTable, place: i32, length: i32) -> i32;
  pub fn released(target: i64, length: i32, weeks_done: i32) -> i64;
  ```
- Rules the signatures do not fix:
  - Base of a place and good: `start_week + 26 if south + place_offset`. Harvest year `h` begins at turn `base − lead + 52 × h`; `index = (turn − (base − lead)).div_euclid(52)`. The season of `h` starts at `base + 52 × h + shift` and lasts `length`. With `lead` 10, shift −2 to 2 and length at most 40 a season lies inside its harvest year (Task 1 validates the lead).
  - `place_offset` (C3): the nation draws −1 to 1 and the region −2 to 2, each from `h = det_hash::hash(seed, 0, of("seasons.place"), node, 0)` as `(h % 3) as i32 − 1` and `(h % 5) as i32 − 2` (`h` is a `u64`), summed; for `length < 8` the sum is divided by 2 toward zero (`−3 / 2 = −1`). A place that is a nation or a continent has only the draws of the levels it has.
  - `shift` (C4): continent draw + region draw, each −1 to 1: the continent's from `DetRandom::for_key(seed, index, of("seasons.shift"), continent, base_good as u32)`, the place's from the stream `of("seasons.shift.place")` keyed by the place. Sibling regions share the continent's draw. Two streams, so that a place that is its own continent still has two independent draws (fourth).
  - `yield_permille` (G4): continent factor × region factor ÷ 1000 rounded down, each factor `900 + (a + b) / 2` with `a`, `b` = `next_int(201)` from `DetRandom::for_key(seed, index, of("seasons.yield"), continent, base_good as u32)` and, for the place's factor, the stream `of("seasons.yield.place")` keyed by the place.
  - `released` (C5, G3): `target × Σ_{i<weeks_done} min(i + 1, length − i) ÷ Σ_{i<length} min(i + 1, length − i)`, rounded down; `released(target, length, k) = target` for `k ≥ length`.

- [ ] **Step 1: Write the failing tests** in `calendar_tests.rs`. Tests of exact turns use a fixture with every offset and shift forced to 0 (a `Calendar::for_test(bases)` constructor):
  - `released_follows_the_triangle`: `released(100, 4, k)` for k = 0..=4 is 0, 16, 50, 83, 100; `released(72, 16, 8) = 36`; `released(7, 6, 6) = 7`; `released(121, 6, k)` for k = 0..=6 is 0, 10, 30, 60, 90, 110, 121; `released(10, 5, k)` is 0, 1, 3, 6, 8, 10; `released(9, 1, 1) = 9`; `released(9, 4, 7) = 9`.
  - `place_offsets_stay_in_range`: over the fullscale map (5 continents, 50 regions), a region's offset for `length` 16 lies in −3..=3 and for `length` 4 in −1..=1; a nation's own draw lies in −1..=1.
  - `regions_of_a_nation_share_its_draw`: two regions of one nation differ by at most 4 and both contain the same nation draw (recomputed in the test from `det_hash`).
  - `climate_is_inherited`: a region without a value takes its nation's, a nation its continent's; a region with its own value keeps it; a node without a region uses its nation as calendar place, and one without either its continent.
  - `every_node_of_a_region_shares_its_calendar`: a village, its city and its region return equal `Harvest` values on every turn of two years.
  - `shift_and_yield_stay_in_range`: over `index` 0..100 and the places of the fullscale map with seed 7, shift in −2..=2 and yield in 810..=1210; the mean yield is within 5 of 1000.
  - `the_yield_is_built_from_four_draws`: for three pinned `(seed, index, place, good)` keys the yield equals the product computed in the test from `DetRandom::for_key` directly; the same for the shift; for a continent used as a place the two draws come from the two streams (pinned values; they may be equal), and one pinned key gives a result the single-stream rule would not.
  - `sibling_regions_share_the_continents_shift`.
  - `a_harvest_is_the_same_all_year`: for every turn of one harvest year `harvest()` returns the same value; the next turn returns `index + 1`.
  - `a_harvest_before_turn_zero_has_a_negative_index`: `harvest_at(.., −1)` starts 52 weeks (± shifts) before index 0 and has its own yield.
  - `the_year_begins_before_the_forecast`: for every place, good and harvest, `start_turn − 8` is not before the turn the harvest year begins. (The forecast cohort of Task 7 opens by its leader and reads the other goods with `harvest_at` at the cohort's index, which may be the harvest after the one `harvest()` returns that turn.)
  - `a_season_that_crosses_the_new_year_keeps_its_index` (Review Focus 1): southern warm produce at zero offsets starts at week 40; `week_in_season` counts 0 to 29 without a break across week 0 and `index` is constant.
  - `a_harvest_year_that_begins_at_the_new_year`: southern temperate grain at zero offsets (base 62, year begins at turn 52).
  - `the_longest_season_fits_its_year`: length 40 with shift 2 ends at the turn the next harvest year begins, not after.
  - `south_is_half_a_year_later`: two places alike but for the hemisphere have bases 26 apart.
  - `gaps_between_starts_are_48_to_56`: `weeks_to_next_start` in a season's first week lies in 48..=56 and a week later is one less; it is never 0.
  - `produce_leads_the_forecast`: `earliest_good` is `produce` in all three climates.
  - `a_good_without_a_row_has_no_season`.
- [ ] **Step 2: Run** `cargo test -p fes-sim seasons::`; all fail.
- [ ] **Step 3: Build** to the interfaces. `Calendar` is a service (not saved): every value is a function of the seed, the map and the turn.
- [ ] **Step 4: Run** the tests, commit.

---

## Task 3: Standing crop, release and the start

**Files:**
- Create: `engine/fes-sim/src/seasons/crops.rs` (component), `engine/fes-sim/src/seasons/crops_tests.rs`, `engine/fes-sim/src/agents/production/job/crop.rs` (growth and release inside the job)
- Modify: `engine/fes-sim/src/agents/production/mod.rs` (`run_production` hands the job the crops and each facility's season), `production/job.rs`, `production/job/survey.rs` (**[Planner 2026-12-22]** `apply`, the second facility path), `production/job/output.rs`, `production/upkeep.rs` (dividend buffer; **[Planner 2026-12-22]** edited only after the stock market package's Tasks 4 to 6 are committed, or handed to the lead as a patch at the join), `agents/start/balances.rs`, `agents/module.rs` (register), `engine/fes-core/src/io.rs` only if it has no way to write two `i64`
- Test: `engine/fes-sim/tests/seasons_harvest.rs` (new), `tests/seasons_start.rs` (new), `tests/save_load_run.rs`. **[Planner 2026-12-22]** Register each new file with a `mod` line in `tests/main.rs`.
- **Moved anchors [Planner 2026-12-22]** (Task 0): `run_facility(f, in_company_tax, observe, sampled, marks)`; `emit_costed(f, outputs, joint, cost, tax_group, observe, marks)` takes `marks` as a seventh argument; room is asked through `week_with_room` (Plan 4m mines use `outputs_fit`, others `has_output_room`); `make_goods` runs `sell_to_crown` and `record_metal` before `emit_costed`; `Output` carries `kept` and `seed_line` (aid Task 1's seed retention, `plan_seed`) and `taken` (the crown), and `emit` counts `qty − kept − taken` as produced, so K13's third destination exists already.

**Interfaces:**
- Consumes: `Calendar` (Task 2), `GameDatabase::is_seasonal`.
- Produces, in `seasons::crops`:
  ```rust
  /// A cost that can be saved: `ProductionCost` without its private type. `financial` is (book, group); `None` is unvalued.
  #[derive(Clone, Copy, PartialEq, Debug)]
  pub struct CropCost { pub financial: Option<(i64, i64)>, pub tax_raw: i128 }
  impl CropCost { pub const UNVALUED: Self; pub fn add(&mut self, other: Self); }
  /// One good (a grade of a base good) of one facility.
  pub struct CropLine { pub good: i32, pub growing: i64, pub growing_cost: CropCost,
                        pub target: i64, pub taken: i64, pub cost: CropCost, pub cost_taken: CropCost }
  /// `agents.standing_crops`, version 1. Rows follow the facility index; lines are sorted by good.
  pub struct StandingCrops { /* per facility: Vec<CropLine>, and the harvest index begun last */ }
  impl StandingCrops {
      pub fn grow(&mut self, facility: usize, good: i32, units: i64, cost: CropCost);
      pub fn growing(&self, facility: usize, good: i32) -> i64;
      /// Starts harvest `harvest` once: per line, what was not taken stays, and the growing crop joins it.
      pub fn begin(&mut self, facility: usize, harvest: i32, yield_permille: i32);
      /// Per line with something due: `released(target, length, weeks_done) − taken`.
      pub fn due(&self, facility: usize, length: i32, weeks_done: i32) -> Vec<(i32, i64)>;
      /// Marks `units` of a good as taken (at most what is due) and returns the cost that goes with them.
      pub fn take(&mut self, facility: usize, good: i32, units: i64) -> CropCost;
      pub fn harvest_begun(&self, facility: usize) -> Option<i32>;
      pub fn lines(&self, facility: usize) -> &[CropLine];
  }
  ```
- Rules the signatures do not fix:
  - `CropCost::add` follows `ProductionCost::add`: an unvalued side makes the financial part unvalued; the tax parts add.
  - `begin`: per line, `left = target − taken`; the new `target = left + max(growing × yield ÷ 1000 rounded down, 1 if growing > 0)`; the new `cost = (cost − cost_taken) + growing_cost`; `taken`, `cost_taken`, `growing` and `growing_cost` become 0 (S2). Calling it again with the same harvest index does nothing.
  - `take`: each component (book, group, tax) returns `cost × (taken + units) ÷ target − cost_taken`, in `i128`, rounded down; when `taken + units = target` it returns the rest, so a line's takes sum to its cost exactly.
  - Saved form: the `i128` is written as its low and its high 64 bits; `financial` as a flag and two `i64`.
- In the production job (S1). `run_production` fills `ProductionJob.season: &[Option<SeasonNow>]` from the calendar, `SeasonNow { harvest: i32, yield_permille: i32, length: i32, weeks_done: i32 }` with `weeks_done = week_in_season + 1` inside the season and `length` outside it; `None` for a facility with no seasonal output. A facility is seasonal when any output of its recipe is a seasonal good; its calendar is that good's at the facility's node. The job also holds `&mut StandingCrops`.
  - **Release**, in `run_facility` right after `facility_handed[f]` is zeroed, and in the same way in `job/survey.rs::apply`, which also zeroes `facility_handed[f]` and runs the facility (**[Planner 2026-12-22]**: or in one function both paths call; a release in `run_facility` alone would miss the survey path): if the season's harvest is not the one begun, `begin`. For each `(good, units)` due, resolve the output as a run does today (`output`: the cell and haul of the facility's current route; the player's warehouse first through `plan_storage`), cap the units at the room the destination has (the market's part of `has_output_room`, extracted as `output_room(f, cell) -> i64`; a negative or missing cell places nothing at the market), `take` those units, turn the returned `CropCost` into a `ProductionCost` and call `emit_costed(f, vec![out], false, cost, tax_group, observe, marks)` (**[Planner 2026-12-22]** `marks` added, Task 0) with the tax group `make_goods` computes. Then restore `facility_handed[f]` to 0: released units are not this week's work.
  - **Growth**, in `make_goods` for a seasonal facility: inputs, aids and payroll are used and paid as today; `has_output_room` is not asked; instead of `emit_costed` each planned output is grown: the run's `ProductionCost` is split over the outputs with the weights `emit_costed` uses (`ProductionCost::share(from, weight, total) -> ProductionCost`, the arithmetic of `allocate` without haul and groups; an output with no weight makes the run's crop unvalued) and `grow(f, good, units, cost)`. `facility_handed[f]` gets the grown units, so `Upkeep::run` pays the payroll the run's cost assumed. Nothing is observed as output and `cell_produced` is untouched.
  - Counted at release, by `emit` as it stands: `cell_produced` (so `DemandForecast.produced`), the output observations, the consignment subsidy, haul and the freight evidence.
- A crop is not stock: no lot, no shelf, no collateral, no spoilage.
- The start (G8, D11, S9), in the seed state before prehistory. For each seasonal facility let `w` be its weekly output at capacity per good, `s = last_start` and `n` the calendar of its node:
  - turn 0 is a season start: growing `52 × w`; the release code begins the harvest in turn 0.
  - inside a season (not its first week): a harvest in progress with `target = 52 × w` (yield 1000‰), `taken = released(target, length, weeks done)`, harvest index set as begun; growing `(0 − s) × w`.
  - outside a season: growing `(0 − s) × w`; no harvest in progress.
  - every opening `CropCost` is `UNVALUED`.
  - cash: the existing opening cash plus weekly wages, upkeep and input cost for the weeks to the end of the next season.
  - shelves of a kept good (Task 6: grain): the quantity `seed` gives a region becomes `max(weekly supply × start.stock_weeks, weekly supply × weeks_to_next_start − what the region's farms still have to release)`, spread over cells by `distribute_opening_stock` as today. Other goods are unchanged.
  - `check_supply` must still pass on both data sets. If it rejects a continent, stop and bring the Planner the continent and the two figures.

- [ ] **Step 1: Write the failing tests** in `crops_tests.rs`:
  - `the_target_is_fixed_on_the_total`: 52 calls of `grow` with 1 unit, then `begin` at 900‰, give a target of 46.
  - `a_crop_that_grew_yields_at_least_one`: 1 unit at 810‰ gives a target of 1; a line that grew nothing has target 0 and nothing due.
  - `releases_sum_to_the_target_and_the_cost`: 100 units with book cost 1,003 at 1210‰ over a 6-week season: units due week by week 10, 20, 30, 30, 20, 11; `take` returns book 82, 166, 249, 249, 165, 92 (cumulative 82, 248, 497, 746, 911, 1,003).
  - `each_cost_channel_closes_on_its_own`: book 1,003, group 700 and tax `5 × Fx::ONE_RAW + 1` each sum over the takes to exactly their stored value.
  - `an_unvalued_crop_stays_unvalued_but_keeps_its_tax_basis`.
  - `what_is_not_taken_stays_due`: after the season, `due(.., length, length)` is `target − taken`.
  - `the_rest_joins_the_next_harvest`: target 121 with 60 taken and book cost left 506, then 100 units of cost 900 at 1000‰: `begin` gives target 161 and cost 1,406.
  - `begin_twice_is_once`.
  - `two_goods_of_one_facility_keep_their_own_lines`.
  - `a_crop_survives_save_and_load`: two goods, unequal costs, a partial take, a tax-only basis and a tax part above `i64::MAX`; the loaded component equals the saved.
- [ ] **Step 2: Write the failing tests** in `tests/seasons_harvest.rs` (worlds built in the test, prehistory 0):
  - `a_seasonal_farm_puts_nothing_on_the_market_outside_its_season`: over the weeks before the season its market lots do not grow, its crop does, and it pays the same wages, aids and upkeep as an unseasonal copy of itself (G1, G2).
  - `the_harvest_is_the_crop_times_the_yield`: the units placed over a season sum, per good, to `crop × yield ÷ 1000` rounded down (G3).
  - `a_farm_releases_and_grows_in_the_same_week`: in a season week the farm's lots rise by the week's release, its crop by the week's run, and its payroll is that of the run alone (G1; second finding 4).
  - `what_grows_in_the_season_waits_for_the_next_harvest`.
  - `an_unaided_week_grows_less`: with the aid redesign's rule, a week without the aid adds less (or a lower grade) to the crop (G2).
  - `production_is_counted_in_the_week_of_release`: `production_evidence` has no output observation for the farm in a growing week and has one in a release week; `DemandForecast.produced` rises by exactly the units placed (G3).
  - `a_crop_is_not_stock`: a bankruptcy seizure, a bank's collateral count and the spoilage pass do not see the crop; the crop cannot be bought or moved (G2).
  - `released_units_carry_their_cost` (second finding 9), for a farm with inputs worth 100 in the company tax, wages 20 and release haul 5 over its season: the lots' book basis sums to 125, their tax basis to 100, the company's operating expense holds the 20 of wages once, and `crop cost left + released basis` equals the runs' cost in each channel.
  - `a_full_market_holds_the_harvest_back` (Review Focus 5): with no room, nothing is placed and nothing panics; when room opens the due units arrive with their cost; units still due at the next season start arrive with that harvest.
  - `a_harvest_follows_the_current_route`: a farm whose output market changes between growth and release places the harvest at the new market with the new haul; one with no market keeps its units due.
  - `the_players_farm_fills_its_warehouse_first`: a harvest larger than the warehouse room puts the rest on the market.
  - `a_seasonal_farm_keeps_a_year_of_costs` (D6): it pays no dividend while its cash is under 52 weeks of costs; an unseasonal one still uses `dividend_buffer_weeks`.
  - In `tests/save_load_run.rs`, `a_save_in_mid_season_continues_the_same` (Review Focus 6): save at a turn inside a grain season, load, run 30 turns; the world hash equals the unsaved run's.
- [ ] **Step 3: Write the failing tests** in `tests/seasons_start.rs`, on the seed state (config with `world.prehistory_weeks` 0 and `start.balance_spread_permille` 0) unless said:
  - `a_farm_outside_its_season_starts_with_the_weeks_grown`; `a_farm_in_its_season_starts_with_a_harvest_in_progress` (target, taken and growing as the rules give); `a_farm_whose_season_starts_at_turn_zero_begins_it` (one fixture each, with the calendar forced so that turn 0 is outside, inside and exactly on a start).
  - `grain_shelves_hold_the_time_to_the_next_harvest`: per region, shelves plus what its farms still release equal `weekly supply × weeks_to_next_start`, and never less than `start.stock_weeks` of supply.
  - `a_seasonal_farm_starts_with_cash_to_its_seasons_end`: opening cash covers wages, upkeep and inputs to the end of the next season.
  - `the_start_still_fits_the_money_supply`: `check_supply` passes for `data/free` and `data/fullscale` with their own config.
  - `the_normal_start_has_working_farms`: with the data sets' own prehistory, every seasonal farm alive at turn 0 has a crop or a harvest in progress and none is in arrears.
- [ ] **Step 4: Run** them; all fail.
- [ ] **Step 5: The component, then growth and release in the job.**
- [ ] **Step 6: The start and the dividend buffer.**
- [ ] **Step 7: Run** the tests and **[Planner 2026-12-22]** `cargo nextest run -p fes-sim --all-features -E 'test(/^systems_production::/) | test(/^living_start::/) | test(/^start_spawn::/) | test(/^coin_conservation::/)'` (less the pinned tests of Task 0's list), commit.

---

## Task 4: Spoilage by good

**Files:**
- Create: `engine/fes-sim/src/seasons/spoilage.rs` (arithmetic, the shelf pass, system `seasons.store_spoilage`), `engine/fes-sim/src/seasons/spoilage_tests.rs`
- Delete: `engine/fes-sim/src/economy/pricing/decay.rs`; replace `engine/fes-sim/tests/stock_decay.rs` with `tests/spoilage.rs` (**[Planner 2026-12-22]** and its `mod` line in `tests/main.rs`: `stock_decay` out, `spoilage` in)
- Modify: `engine/fes-sim/src/economy/pricing/reprice.rs` (the decay leaves `step_cell`; **[Planner 2026-12-22]** moved: the arithmetic, `decay_loss` included, is in `Reprice::stepped`, the write and the spoil (`spoil_with_owners`, the `MarketSpoilage` record) in `Reprice::apply_step`; edit those two), `pricing/mod.rs` (`execute` calls the shelf pass), `economy/markets.rs` (`WholesaleProjection`), `agents/intermediation/agency/offer.rs` (`MarketTerms`), `agents/seeding/opening/opportunities.rs` (**[Planner 2026-12-22]** a reader of the decay keys, lines 733-736 at the base), `agents/input_store.rs`, `agents/demand_forecast.rs`, `agents/orders.rs` (`DemandForecast` and its saved form, version 2), `stats/losses.rs`, `stats/price_save.rs` (the saved tag), `stats/office.rs` (`loss_table`; **[Planner 2026-12-22]** path corrected), `stats/office_tests.rs` (the class audit), `agents/requests/post.rs` (`post_for_line`), `agents/requests/settle.rs`, `agents/merchants/job_requests.rs`, `agents/module.rs`
- Read, not changed **[Planner 2026-12-22]**: `economy/metal_purchases.rs`, a second writer of `DemandForecast.produced` (+ at line 296, − at 313 and 426 at the base, Plan 4m); `spoiled` must match what `produced` counts there (see the `spoiled` rule below).
- Modify, because they set the removed keys or fields: `tests/household_reach.rs`, `tests/systems_purses.rs`, `tests/opening_wholesaler.rs`, `agency/shelf_tests.rs`, `transport_tests.rs`, `stats/losses_tests.rs`, `wholesale_consumption_tests.rs`. **[Planner 2026-12-22]** The data fixtures in `engine/fixtures/data/` that hold the keys are not re-recorded (`engine/fixtures-timing/` is gone); the tests that compare them are listed in the package report (Global Constraints).
- Modify: `engine/fes-data/src/config/` (remove `market_decay.rs`, its fields and defaults; **[Planner 2026-12-22]** `parity.rs` has no `market_decay` rows, so nothing to remove there), both `config.csv`

**Interfaces (produces):**
- `pub fn spoil_week(units: i64, permille: i32, rng: &mut DetRandom) -> i64`: `units × permille ÷ 1000` rounded down, plus one more unit with a chance of the remainder in permille.
- `pub fn survival_permille(permille: i32, weeks: i32) -> i64`: 1000 multiplied `weeks` times by `(1000 − permille) ÷ 1000`, rounded down at each step, stopping at 0. Fish: 750, 562, 421, 315 for 1 to 4 weeks.
- **Shelves (S4).** `pub(crate) fn spoil_shelves(world: &WorldState, markets: &mut MarketStore, spoilage: &mut Vec<..>, db, seed, turn)` (the world gives the household account of a market for the record's `remaining_consigned`), called by `PricingSystem::execute` every turn after `run` and before the existing drain of `cash.spoilage` into `close_spoilage`. For each cell of every market, whatever its cadence, whose good has `spoil_permille > 0`: `spoil_week` on the cell's physical units, keyed `DetRandom::for_key(seed, turn, of("seasons.spoil"), cell, 0)`, removed with `spoil_with_owners` and pushed as the record the decay pushed. `close_spoilage` is not changed: agency, consignment, currency, owner and tax handling stay as they are. Home surplus consigned later in the turn (`LATE + 2`) is first exposed the next turn.
- **Input stores (S3).** System `seasons.store_spoilage`, phase `Production`, ordered before the production system: for each facility and stored good with `spoil_permille > 0`, `spoil_week` keyed `DetRandom::for_key(seed, turn, of("seasons.store"), facility, good)`, removed with `InputStore::spoil(facility, good, units) -> Vec<(i64, Option<InventoryBasis>)>` (built on `take_with_basis`, oldest lots first). Each lost lot is booked through `tax_books::record_carrying_loss` (the module's export; **[Planner 2026-12-22]** it is `pub(crate)` in `agents/intermediation/tax_books/stock.rs`) with owner `Account::Facility(f)`, its group, the currency of the facility's continent, the good, the facility's node and the lot's own basis, cause `CarryingLossCause::StoreSpoilage`; its physical loss is recorded as a new `LossClass::StoreSpoilage` (value 4, a row in `stats/office.rs::loss_table`; loss rows are keyed by node, good and class, so a store row must not share a market row's class) through a new `LossEvidence::record_value(.., units, total_value)` that takes the lost book basis as a total (the existing `record` multiplies a unit price), units only when the lot is unvalued. `LossEvidence::valid_for` accepts class 4, rejects higher ones, and for a `StoreSpoilage` row checks the node and the good by range instead of by market cell (M6). **Store target of a perishable input:** `pub fn store_weeks(db, good, configured: i32) -> i32` returns 1 for an input with `spoil_permille` above `seasons.keep_spoil_permille`, else `configured`; it is applied to the request target (`post_for_line`, `request_store_weeks`) and to the opening store (`InputStore::at_start`, `request_start_store_weeks`). The physical cap (`set_store_caps`, `request_store_cap_weeks`) is not changed. How it meets the aid redesign's own-output retention is K13's.
- `CarryingLossCause::StoreSpoilage` with saved tag 4 in `stats/price_save.rs`; tags 0 to 3 keep their numbers.
- `DemandForecast.spoiled: Vec<i64>` per cell, filled by the shelf pass with `owned_units(cell)` read just before `spoil_with_owners` less the same read just after (the records cannot give it: reservations move inside the call), zeroed where `produced` is zeroed and saved beside it (component version 2); `measure_markets` reads `left = max(stock_at_start + produced − spoiled − stock, 0)` (second finding 20). **[Planner 2026-12-22]** `produced` has a second writer, `economy/metal_purchases.rs` (+ and −); `spoiled` must match it (the same cells, the same units), or the fold is wrong in a cell where both write.
- `WholesaleProjection::price_band` and `MarketTerms::sales` lose the cover and use `1000 − survival_permille(spoil, weeks)` as the loss.
- `market.decay_permille` and `market.decay_cover_weeks` are removed from data and config; a config file that still has them is an error naming `goods.csv spoil_permille`.
- R7 as built (S3): households' purchases have left the shelf when the shelf pass runs; a facility's purchase enters its store after the store pass of that turn. A unit is in one holder at each pass, so it spoils at most once a week. Not built: spoilage of cargo, of the player's cart and of warehouses (deferred).

- [ ] **Step 1: Write the failing tests** in `spoilage_tests.rs` and `tests/spoilage.rs`:
  - `whole_lots_lose_the_rate`: 1000 units at 80‰ lose 80; 1000 at 250‰ lose 250; any units at 1000‰ lose all.
  - `small_lots_lose_the_rate_on_average`: 5 units at 80‰ over the keys `turn` 0..10,000 with seed 7 lose 0 or 1, with a mean of 0.4 ± 0.02.
  - `survival_compounds`: fish 750, 562, 421, 315; grain over 46 weeks is 954.
  - `a_good_at_zero_never_spoils`; `grain_loses_a_thousandth`.
  - `there_is_no_cover`: a market with one week of demand in fish still loses a quarter.
  - `a_slow_market_spoils_every_week` (Review Focus 2): a market that reprices every 4 turns, with 1000 fish laid on its shelf before the shelf pass of the interval's last turn, has 750 after that pass; the same stock after 4 passes has 315 to 318 left.
  - `what_households_bought_this_week_does_not_spoil` (R7): units eaten in a turn are not in that turn's loss.
  - `what_a_facility_bought_this_week_does_not_spoil` (R7): a salter's fish bought in turn `t` is whole at the end of `t` and loses a quarter in the store pass of `t + 1`.
  - `old_stock_in_a_store_spoils_every_week`; `a_traders_fish_on_a_shelf_spoils_from_the_first_pass`; `a_town_delivery_beyond_the_wish_is_stock` (M5: the three delivery paths, `deliver_to_poster`, `land_flights` and `job_requests.rs::deliver_lot`, do not record the consignment in the loss evidence today; each now calls `loss_evidence.consign` as the home-surplus path does, so the loss is not booked as the village's own harvest; cases: alone, and after home surplus already classified in the same cell, asserting units and loss class; a request delivers 100 fish to households that eat 60 that turn; the 40 left on the shelf lose a quarter in that turn's pass, in a market that reprices that turn and in one that does not).
  - `a_unit_spoils_once_a_week`: fish that sits on a shelf through the pass of turn `t` and is bought into a store in `t + 1` is next exposed in the store pass of `t + 2`.
  - `the_input_store_spoils`: a salter's stored fish loses 250‰ a week, booked as `StoreSpoilage` against the facility with the lost lots' basis; its stored salt loses nothing. Cases: a loss inside one lot, a loss across two lots with different bases, an unvalued lot (`book_cost()` is none: units recorded, no deduction), 3 units lost from a lot of book basis 10 (the evidence holds the split basis exactly), a grade the facility's node does not trade (recorded, saved and loaded), a saved row with an unknown good (refused), a perishable input's request and opening store at 1 week beside salt at the configured weeks, and the tax book deducts each lost lot once.
  - `mixed_owners_lose_in_proportion`: a cell with a producer's lot, an agency lot and a household consignment loses from each as the decay did (with a partly reserved lot, an agency lot and a foreign-sale lot, `spoiled` equals the fall of `owned_units`), and the agency note, the consignment bound and both loss classes are as `close_spoilage` books them today.
  - `a_market_that_does_not_reprice_this_turn_still_books_its_loss`.
  - `spoilage_is_not_demand` (second finding 20): a shelf of 1000 fish with no buyer adds nothing to `DemandForecast.forecast`. (The release half of this test belongs to Task 3.)
  - `the_dealer_expects_the_compound_loss`: with `queued_sale` and a retail price of 1000, the bid for fish cleared in 1 week is 749 and in 2 weeks 561 (`marginal_bid` is strict; the quote is given cash of 1000, not the 100 of the existing fixture). The existing `spoilage_reduces_retail_revenue_for_the_unit_above_cover` is deleted.
  - `the_seller_expects_the_loss`: `MarketTerms::sales` for fish with nothing ahead in the queue, funded sales of at least 1000, first turn 0, next clearance 1 and end 2 gives `planned_units = 1000 × SCALE` and batches summing to `750 × SCALE`.
  - `the_old_decay_keys_are_rejected` (in `fes-data`).
  - `a_store_spoilage_loss_is_saved_and_loaded`: save in the turn after an input store spoiled, across a quarter boundary; the loaded loss evidence and tax book equal the saved.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.** Remove the decay from `step_cell` (**[Planner 2026-12-22]** `Reprice::stepped` and `Reprice::apply_step`) and the config fields with every reader on Task 0's list (`opportunities.rs` included).
- [ ] **Step 4: Run** **[Planner 2026-12-22]** `cargo nextest run -p fes-data`, `cargo test -p fes-sim --lib seasons`, `cargo nextest run -p fes-sim --all-features -E 'test(/^spoilage::/) | test(/^save_load_run::/) | test(/^systems_pricing::/) | test(/^input_store::/) | test(/^opening_wholesaler::/) | test(/^household_reach::/) | test(/^systems_purses::/)'`, then the whole default `fes-sim` suite once (spoilage was 0 in both data sets until now; pinned-fixture and hash tests that move for that reason alone are listed in the package report, not gates), commit.

---

## Task 5: Fresh first

**Files:**
- Create: `engine/fes-sim/src/economy/pricing/fresh.rs` (arithmetic, the component, the per-market fill), `engine/fes-sim/src/economy/pricing/fresh_tests.rs`
- Modify: `engine/fes-sim/src/economy/pricing/consumption.rs` (`wish`, `consume_cell`), `economy/pricing/mod.rs` (`execute`, `scratch`), `agents/merchants/needs.rs` (`household_wish` and **[Planner 2026-12-22]** `household_wish_parallel`, its forked twin), `agents/demand_forecast.rs` (`weekly_order`), `agents/module.rs`
- Test: `engine/fes-sim/tests/fresh_first.rs` (new; **[Planner 2026-12-22]** register it with a `mod` line in `tests/main.rs`), `tests/requests_town.rs`, `tests/start_demand.rs`

**Interfaces (produces):**
```rust
/// F2: 1000 while `ratio ≤ 1000`, 0 from `premium`, a straight line between.
pub fn fresh_share_permille(ratio_permille: i64, premium_permille: i64) -> i64;
/// The fresh good's price over its anchor, divided by the same of the preserved goods averaged by shelf units.
/// `None` when no preserved unit is on the shelf.
pub fn price_ratio_permille(fresh: (i64, i64), preserved: &[(i64, i64, i64)]) -> Option<i64>;
/// F4 (S5): what the households eat of their own (`min(home, need)`) and the permille of the need still to buy.
pub fn after_home(need_units: i64, home_units: i64) -> (i64, i64);
/// Multipliers (permille) for the fresh and the preserved members:
/// `need × bought × share ÷ (fresh weight × 1000)` and `need × bought × (1000 − share) ÷ (preserved weight × 1000)`, need = the two weights' sum.
pub fn group_mul_permille(fresh_weight: i64, preserved_weight: i64, share_permille: i64, bought_permille: i64) -> (i64, i64);
/// `economy.fresh_groups`, version 1: per market cell the multiplier as raw `Fx` (`permille × Fx::ONE_RAW ÷ 1000`),
/// `Fx::ONE_RAW` for a good in no group, and per cell the home units to eat this pass.
pub struct FreshGroups { pub mul: Vec<i64>, pub home_eaten: Vec<i32> }
pub fn weighted(base: i64, mul_raw: i64) -> i64;
```
- **The fill**, in `PricingSystem::execute` after `grow_at_home` and before `run`, where the `MarketStore` and `HouseholdCash` are in hand; `scratch` receives the filled component. Per market (a layout market: an absorbed village's cells are its core's) and group:
  - A member's weight is the sum of `base_demand` over that member's grade cells present in the market; its weekly units are those cells' anchor demand (`at_anchor`'s quantity, no price curve). The need is the sum over the members present.
  - A base good's price ratio is its cells' `price ÷ anchor` averaged by shelf units (the lowest present grade's when the shelf is empty).
  - Share: no fresh cell → 0; no preserved unit on any preserved cell's shelf → 1000; else `fresh_share_permille(price_ratio_permille(..), households.fresh_premium_permille)`.
  - Home: `after_home(need in units, home_grown of the fresh good's cells)`. `home_eaten` is spread over the fresh cells lowest grade first, at most each cell's `home_grown`.
  - Multipliers: `group_mul_permille`, the fresh one on every fresh cell and the preserved one on every preserved cell. No preserved cell present: the fresh cells' multiplier is `bought` (the need is the fresh weight). No fresh cell: the preserved cells keep `Fx::ONE_RAW`.
- **Readers.** `Scratch::wish` takes the cell and multiplies `weekly_base` by `FreshGroups.mul[cell]` through `weighted`; `household_wish`, `household_wish_parallel` (**[Planner 2026-12-22]** the fourth live reader) and `weekly_order` do the same from the component in the world, which holds the last pass's values (S6). `demand_forecast::at_anchor` and the start solver do not read it: the start is sized from the data's weights (F5).
- **Eating.** In `consume_cell`, for a cell of a group's fresh good the line `home = min(home_grown[c], wish.met)` becomes `home = home_eaten[c]`: those units leave `home_grown`, enter the necessity tally once as eaten, and are not bought; the wish that follows is already net of them through the multiplier. Other cells are unchanged.
- F6 has no check in code.

- [ ] **Step 1: Write the failing tests:**
  - `fresh_tests.rs`: `the_share_is_a_straight_line` (800 → 1000, 1000 → 1000, 1250 → 500, 1500 → 0, 2000 → 0); `multipliers_keep_the_need` (weights 16 and 20: share 1000, bought 1000 → (2250, 0); 500, 1000 → (1125, 900); 0, 1000 → (0, 1800); 0, 500 → (0, 900); 333, 1000 → (749, 1200); in each case `16 × fresh + 20 × preserved` is within 36 of `36 × bought`); `the_ratio_weighs_preserved_goods_by_the_shelf` (fresh 12 over 10; preserved (8, 10, 30) and (11, 10, 10) → 1200 × 1000 ÷ 875 = 1371); `home_comes_off_the_need` (`after_home(100, 30) = (30, 700)`, `(100, 150) = (100, 0)`, `(0, 10) = (0, 1000)`); `weighted_is_identity_at_one`.
  - `tests/fresh_first.rs`: `cheap_fresh_fish_empties_the_salt_fish_wish`; `dear_fresh_fish_moves_the_wish_to_salt_fish` (fresh at 1.5 times its anchor against salt fish at its anchor); `each_good_answers_its_own_price` (D4: with the share fixed at 500, doubling the salt fish price lowers the salt fish wish by its own curve and leaves the fish wish); one test for each missing member (Review Focus 3): no preserved unit on the shelf, no fresh cell, `canned_food` absent in era 1, both greens preserved goods present with unequal weights, neither member carried; `a_village_with_two_grades_splits_its_own_need` (need 25 for fish, not 36); `two_absorbed_villages_share_their_cores_groups`; `a_good_outside_the_groups_is_untouched` (bread, cheese); `home_produce_is_eaten_at_the_choke_price` (Review Focus 4: produce at twice its anchor, a village whose home produce in its lowest grade covers half its greens need eats all of it, the tally counts it once, and its pickles wish is half what it is without the plot); `home_produce_beyond_the_need_is_consigned_as_today`; `the_groups_survive_save_and_load`.
  - `tests/requests_town.rs`: `a_town_does_not_ask_for_a_preserved_good_nobody_wishes_for`; `the_order_forecast_reads_the_same_wish` (with cheap fresh fish, `household_wish`, `household_wish_parallel`, `weekly_order` and the pricing pass all give a salt fish wish of 0).
  - `tests/start_demand.rs` (second finding 15): `the_start_counts_fresh_fish` — on `demand::solve`'s result, before placement, with spread 0: the weekly fish demand with `fish` at `base_demand` 4 equals that of the same source with 0 plus the households' fish units at anchor, exactly. `the_normal_start_has_working_fisheries` — with the data sets' own config, after prehistory every continent that has a fishery has one with output in the last 4 weeks, and a salter with input.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.**
- [ ] **Step 4: Run** the tests and **[Planner 2026-12-22]** `cargo nextest run -p fes-sim --all-features -E 'test(/^systems_pricing::/) | test(/^household_reach::/) | test(/^economy_health::/)'`, commit.

---

## Task 6: Kept stock is offered until the next harvest (R5)

**Files:**
- Create: `engine/fes-sim/src/seasons/offer.rs`
- Modify: `engine/fes-sim/src/economy/pricing/reprice.rs` (`step_cell`; **[Planner 2026-12-22]** moved: the `PriceCell` arithmetic is in `Reprice::stepped`), `pricing/consumption.rs` (`Scratch` carries the `Calendar`), `pricing/mod.rs` (`scratch` fills it)
- Test: `engine/fes-sim/tests/seasons_offer.rs` (new; **[Planner 2026-12-22]** register it with a `mod` line in `tests/main.rs`)

**Interfaces (produces):**
- `pub fn kept_offer(stock: i64, weeks_to_next_start: i32, min_weeks: i32) -> i64`: `stock ÷ max(weeks_to_next_start, min_weeks)`, rounded up when `stock > 0`.
- `pub fn kept_cell(offered: i64, weeks: i32, min_weeks: i32, elapsed: i32) -> (i64, i64)`: the `(stock, supply)` of a kept cell, `(0, kept_offer(offered, weeks + elapsed − 1, min_weeks) × elapsed)`. `offered` holds the period's sales and `weeks` is read at the period's end, so the period's own weeks are added back (fourth: without it a 4-turn market reads 11% to 43% too much).
- A cell is a kept cell when its good is seasonal and its `spoil_permille` is at most `seasons.keep_spoil_permille`. In stage 1 that is grain (1‰); produce (80‰) is not.
- In `step_cell` (**[Planner 2026-12-22]** now `Reprice::stepped`), only the two expressions that fill `PriceCell.stock` and `PriceCell.supply` change, and only for a kept cell: they are `kept_cell(offered, weeks, seasons.min_offer_weeks, self.level_elapsed[level])`, clamped to a non-negative int. `offered` is the value the function has today (the quoted quantity when stock is quoted through `quote_stock`, plus what was sold), so this period's deposits are inside it once. The counter drains, `cleared_demand`, `weekly_demand`, `input_bid` and its reset stay as they are and run once. `weeks` is `Calendar::weeks_to_next_start` at the market's node.
- Nothing else changes: all units stay on the shelf and can be bought (D5).
- **Open until the spike (K11, K12):** inside the season the shelf holds only what was released, so this rule alone lets the price climb through the harvest; and the production plan, the investment check and the contract terms still read the whole shelf. Task 6 is built after the spike's report, with the Planner's revision.

- [ ] **Step 1: Write the failing tests:**
  - Unit: `kept_cell(1000, 20, 4, 4) = (0, 176)` (1000 ÷ 23 rounded up is 44) and `kept_cell(1000, 20, 4, 1) = (0, 50)`; `kept_offer(1200, 30, 4) = 40`; `kept_offer(1200, 2, 4) = 300`; `kept_offer(10, 30, 4) = 1`; `kept_offer(0, 30, 4) = 0`.
  - `tests/seasons_offer.rs`, each fixture stating its start price, demand, stock and cadence:
    - `the_price_cell_of_a_kept_good`: 100 sold, 900 available, 20 weeks to the next start, 4 elapsed turns, a deposit of 300 this period, a shortage and an input bid: the price step equals the step of a cell given `kept_cell`'s values; its demand and the bid `step` adds are those of the same fixture with `seasons.keep_spoil_permille` 0.
    - `quoted_stock_is_what_is_offered`: with agency stock on the shelf, `offered` is the quoted quantity, not the physical one.
    - `the_keep_line_is_five_permille`: a seasonal good at 5‰ is kept, at 6‰ it is not.
    - `a_harvest_does_not_crash_the_grain_price`: demand of 100 a week, price at the anchor, a year's grain (5,200) consigned through `consign_owned` in one week, 46 weeks before the next start: after 4 price steps the price is above 0.8 of the anchor; with `seasons.keep_spoil_permille` 0 the same run falls below it.
    - `a_market_with_a_years_grain_sits_at_its_anchor`: stock equal to demand × weeks to the next start holds the price within 5% of the anchor over 8 weekly steps that end more than `seasons.min_offer_weeks` before the next start.
    - `produce_is_priced_on_its_whole_stock`.
    - `a_slow_market_offers_for_each_elapsed_week`: a market repricing every 4 turns reads 4 weeks of offer against 4 weeks of demand.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.**
- [ ] **Step 4: Run** the tests and **[Planner 2026-12-22]** `cargo nextest run -p fes-sim --all-features -E 'test(/^systems_pricing::/) | test(/^price_gap_band::/) | test(/^economy_health::/)'`, commit.

---

## Task 7: Views (**[Planner 2026-12-22]** was "Views for the web")

**Files:**
- Create: `engine/fes-sim/src/views/seasons.rs` (**[Planner 2026-12-22]** the views are plain `pub fn`s, as the other views in `views.rs` / `views/*.rs` are; the `mod` line in `views.rs`, a file the stock market package also edits, is merged by the lead at the join)
- **[Planner 2026-12-22]** Not changed: `fes-wasm` (removed; no `WasmSim::view` dispatch).
- Test: `engine/fes-sim/tests/views_web.rs`, `tests/js_safe_integers.rs` (**[Planner 2026-12-22]** engine tests only; no `node.rs`)

**Interfaces (produces):**
- `calendar_view(sim, node) -> Vec<SeasonRow { good, start_week, length, weeks_to_start, in_season }>`
- `forecast_view(sim, node) -> Vec<ForecastRow { good, shift, band, drought, bumper }>` (G6, S7). The cohort of a place is led by `Calendar::earliest_good`: cohort `k` opens `seasons.forecast_lead_weeks` before the start of the leader's harvest `k` and closes when cohort `k + 1` opens. Inside cohort `k` each seasonal good has a row for its own harvest `k` (`Calendar::harvest_at`), from the cohort's opening to the end of that good's season. `band` is `Poor` under 950‰, `Good` over 1050‰, else `Fair`; `drought` is yield under `seasons.drought_permille`, `bumper` over `seasons.bumper_permille`. Computed from the calendar; nothing is saved.
- `crop_view(sim, facility) -> Vec<CropRow { good, grade, growing, target, released }>` for the player's own facilities.

- [ ] **Step 1: Write the failing tests:** one per view; the calendar and forecast views need Task 2 only and are built first, `crop_view` and its test wait for the rewritten Task 3; `the_forecast_opens_eight_weeks_before_the_earliest_season` (on Task 2's test calendar with offsets and shifts at 0; a second fixture with shifts checks the index the cohort reads; northern warm: produce starts at week 14 and grain at 32; both rows appear at week 6 and not at week 5, the grain row carrying the shift, band and flags of `harvest_at` for the cohort's index; the produce row goes at week 44, the grain row at week 40); `band_and_flags_at_their_edges` (949, 950, 1050, 1051; 879, 880, 1130, 1131); every number is JS-safe.
- [ ] **Step 2: Run, build, run again** **[Planner 2026-12-22]**: the three views are added to `js_safe_integers.rs::views_max`; run `cargo nextest run -p fes-sim --all-features -E 'test(/^views_web::/) | test(/^js_safe_integers::/)'` (the ignored long 30-year test is not run), commit.

---

## Task 8: Forecast checks F10 and F16

F10 is computed for kept goods only (grain); a perishable's path passes the 5× choke. Survival after `j` lean weeks is `(1 − spoil)^j`, `j` from 1. The checks do not depend on the era and are printed once.

**Files:**
- Create: `engine/fes-forecast/src/season_price.rs`
- Modify: `engine/fes-forecast/src/report.rs`, `lib.rs`
- Modify: `Docs/superpowers/specs/2026-12-12-formula-checks-design.md` and `.ko.md` (two sections after 5.14)
- Test: `engine/fes-forecast/tests/season_price.rs`

Needs the formula-check branch (`claude/formula-checks-f8`) merged into the base; if it is not, stop and ask the Planner. **[Planner 2026-12-22]** It is not (Task 0: `fes-forecast` lives on `claude/formula-checks-f8`, commit `f19b1bc6`, not an ancestor of this line). Task 8 leaves stage 1's build order and waits until the formula-checks package is joined; stage 1's acceptance (Task 9) does not wait for it.

**Interfaces (produces), each printed once per data set by `fes-forecast check` with a CSV section of its own (F10 for each kept good and climate; the 80‰ path below is a unit test of the function only):**
- **F10** `price_path(curve: &dyn Fn(f64) -> f64, length: usize, storage: f64, spoil: f64) -> [f64; 52]`, weeks counted from the season's start. `curve(p)` is weekly demand at price ratio `p`, 1 at `p = 1`. The report passes the continuous constant-elasticity curve `p^−e` with the configured necessity elasticity and no choke (with the choke the year's sales jump and the equation can have no root, M8), and takes `storage` from `market.storage_permille_per_week` (0 when the data does not set it); it prints both values. The path is flat at a level `p0` through the `length` season weeks and then rises by the factor `1 + storage + spoil` each lean week. `p0` is found by bisection so that the year's sales, each lean week's divided by the share of the stock that survived to it, equal a harvest of 52, to a relative `1e-9`. Prints the low, the high and their ratio per seasonal good and climate.
- **F16** `weather() -> Weather { drought: f64, bumper: f64, drought_yield: f64 }`: the shares of harvests under 880‰ and over 1130‰ and the mean yield of a drought year, exact from G4's distribution; `drought_price(curve, drought_yield) -> f64`: the price ratio at which `curve` equals the drought yield (a market alone, no stock, no trade), by bisection.

- [ ] **Step 1: Write the failing tests:** with the stub curve `p^−0.5`: a path with storage 3‰ and spoil 1‰ and a 6-week season has `high ÷ low` within `1e-9` of `1.004^46` (1.20157…); with spoil 80‰ and a 16-week season within `1e-9` of `1.083^36`; the year's sales along the path, adjusted as above, are within `1e-6` of 52; `drought_price(stub, 0.85)` is within `1e-6` of `0.85^−2` (1.38408…). `weather()` equals an enumeration in the test: the frequency of each single factor over its 201 × 201 draws, then every pair of factors weighted by both frequencies with the product divided by 1000 and rounded down, which gives drought 24,819,377 and bumper 19,179,843 of 1,632,240,801 (1.52% and 1.18%), and the drought mean from the same loop.
- [ ] **Step 2: Run, build, run again.**
- [ ] **Step 3: Run** `fes-forecast check` on both data sets, paste the new sections' lines into the commit body, add the two spec sections, commit. Do not change any placeholder.

---

## Task 9: The acceptance run and the records

**Files:**
- Create: `engine/fes-sim/tests/seasons_three_years.rs` (**[Planner 2026-12-22]** register it with a `mod` line in `tests/main.rs`), `engine/fes-sim/src/seasons/sold_out.rs` (the counter and the weekly observation, with unit tests)
- Modify: `engine/fes-sim/src/agents/production/job.rs` (`bid_for_inputs` counts the week's needs), `agents/production/mod.rs`, `production/job/tests.rs` (the job literal), `economy/pricing/reprice.rs` (`buy_up_chain`), `economy/pricing/mod.rs`, `agents/module.rs`
- Modify: `Docs/GDD/03_Decisions.md` (a shared file, merged by the lead at the join) and the GDD pages that describe harvest, storage and food. **[Planner 2026-12-22]** No fixture is re-recorded.

**Interfaces (produces):**
- `pub fn longest_sold_out(weeks: &[bool]) -> usize`: the longest run of `true`.
- `WeekDemand { bid: Vec<i64>, unmet: Vec<i64> }` per market cell, world component `economy.week_demand`, version 1 (B6: the job's `Week` is a local of `run_production` and `cleared_demand` is rewritten by `step_cell`). `bid` is zeroed at the start of `run_production` and `bid_for_inputs` adds the need of every short input line (not aids) to it **before** its guard `input_cost >= output_value || input_cost > cash`: a mill that cannot afford dear grain still wants it, and without this a grain sell-out reads as unwanted once the price passes about 1.5 times the anchor (fourth). The component is taken out of the world beside `InputStore`. `unmet` is zeroed at the start of `PricingSystem::execute`; `buy_up_chain` writes (through `Books`, which holds the world during `run`) the household demand still unmet after the ancestors' shelves, before `step_cell` touches `cleared_demand`. A market whose households do not buy this turn leaves `unmet` 0: a pending wish is not a shortage.
- `pub fn wanted(week: &WeekDemand, cell: usize) -> bool`: `bid[cell] > 0 || unmet[cell] > 0`. It is read at the end of a turn.
- A staple is sold out in a market in a week when, at the end of the turn, the shelf holds no unit of any grade of it and `wanted` is true for one of its cells. Staples: `grain`, `flour`, `bread`, `porridge` (those of them the era loads). Markets: every market that holds a cell of the staple (found from the realised layout: a plains village holds grain cells through its specialty).

- [ ] **Step 1: Write the tests.** Unit: a run of 8 passes the limit and a run of 9 fails it; `an_empty_grain_shelf_with_a_mills_bid_is_sold_out` (9 turns of an empty industrial grain cell with a bid each turn count 9; the same with grain at twice its anchor, where the mill no longer bids, still counts 9; a turn without a bid breaks the run); `a_slow_market_does_not_reuse_last_weeks_bid` (a market that reprices every 4 turns with one bid in turn 1 is wanted in turn 1 only); `an_unmet_household_wish_is_wanted_in_its_week` (an empty bread shelf with households buying: `unmet` is the wish; the next turn, with the shelf full, 0); `a_week_without_a_clearing_has_no_shortage`; `week_demand_survives_save_and_load`. `three_years_of_seasons_hold_together`, for `data/free` and `data/fullscale` built from their own data directories and config (not `common::build_sample`, which forces the flat start), seed 1, era 1 (**[Planner 2026-12-22]**), 156 turns after the prehistory, asserting each week: no money residual (the check of `tests/coin_conservation.rs`); no negative stock, crop or store; and at the end: `longest_sold_out` is at most 8 for every staple in every market; every eligible seasonal farm released a harvest in each full harvest year (M10: read from `StandingCrops` each turn, per facility — its harvest index advanced and units were taken; eligible means only that it existed with the same recipe and owner through that whole harvest year; that it released units is the assertion, and what counts as released follows K13); no seasonal farm entered the bankruptcy list in its growing weeks: `ProductionSystem` records `(facility, turn)` in a test observation when `Upkeep::run` lists it, before `go_bankrupt` (which resets `negative_cash_weeks` in the same execution and does not always publish the event). Negative tests: a farm that crosses the limit and is restarted in the same turn is seen; an eligible farm that released nothing fails the run. This task is complete only on the tree with the rewritten Tasks 3, 5 and 6. Put the full-scale case in the nextest full-scale group.
- [ ] **Step 2: Run it.** A failure is a bug to fix in the task that owns the rule (name it in that fix's commit), not a number to tune. If it cannot pass without changing a placeholder, stop and bring the Planner the week, the node and the figure.
- [ ] **Step 3: Decisions.** Add one decision each for: the harvest calendar and the forecast; spoilage by good and the end of `market.decay`; fresh first and the three food groups (with fish at `base_demand` 4); grain offered until the next harvest. Each names the spec, this plan, the departures and Planner decisions that apply and what is deferred. Update the GDD pages the decisions change.
- [ ] **Step 4: Run the full default suite** (**[Planner 2026-12-22]** was "Re-record the fixtures, then run the full suite": nothing is re-recorded) from `engine/`, `cargo nextest run --workspace --all-features` with `CARGO_TARGET_DIR` on D:, and the package gate on that final tree, after every edit of Step 3. The pinned-fixture and hash tests that move are listed once in the package report with the reason and are not gates; name the checked tree in the report. The full-scale case of Step 1 and anything over 10 minutes run only with the user's yes.
- [ ] **Step 5: Commit** after the builder's commit-batch check (**[Planner 2026-12-22]** was: Copilot's); the other side reviews. Do not push: Antigravity reads the range before a push, and the push and the join need the user's yes.

---

## Planner checks (not builder tasks)

- After Task 1: the climate map by continent is shown to the user before Task 2 starts.
- After Task 3: the opening grain stock and farm cash per continent against `check_supply`'s limit.
- After Task 5: run F12 on the base's data and compare with the spec's F5 table.
- After Task 6: F10 against the grain price path of a 1-year run (**[Planner 2026-12-22]** once Task 8 is built, after the formula-checks join).
- After Task 9: the produce price over the three years is shown to the user, who decides F6 (keep produce at 12 or lower it).
- After Task 9: the spec's section 10 is rewritten with what is now known; the deferred table above and stages 2 and 3 are offered to the user.
