# Merchant algorithm: draft improvement plan

**Amended 2026-12-23** (approved by the user): section 4 of the [merchant exits design](../specs/2026-12-23-merchant-exits-design.md) changes the rules marked below. The last section lists them.

2026-12-06 · `rust-port` · base `5557bad` · **Draft, revision 3 (2026-12-07): the Grok review and Claude's adversarial check are folded in; decisions 7-9 taken. Waits for the user's approval to dispatch.**

## Background

- Analysis: `.superpowers/sdd/2026-12-06-merchant-review/analysis.md`. It names root problems R1-R7.
- Baseline: `.superpowers/sdd/2026-12-06-seed-sweep/` (20 seeds × 10 years) and `.superpowers/sdd/2026-12-06-fleet-decline/`.
- Reviews: `.superpowers/sdd/2026-12-06-grok-plan-review/report.md` (Grok, items G1-G10) and `adversarial.md` in the same folder (Claude, items A1-A6).
- R1 correction (G6): the cash gate is not what stops cart purchases. About 1,100 packs a year pass `price × 6`, and 95% of orders expire unreserved (R4). The wage skim matters for cash buffers and for class-2 replacements stuck near 100 coins.

## Goal

Merchant groups keep a positive, varied income. Fleets of carts (and wagons where the era has them) survive and grow by purchase. Bankruptcy is a minority outcome, not a coin flip.

**Targets** (20-seed sweep, year 10, against the baseline):
- yearly bankruptcies under 15% of groups (now 40-60%)
- carts at or above 60% of the start count (now 11%)
- unit-based delivered share of requests at or above 50%
- every `economy_health` criterion that passes now still passes
- bench: worst turn < 900 ms (`web/bench/ceiling.json`), average < 0.7 s

## Rules for every task

- Codex builds; Claude reviews. One commit per task. Reports go in `.superpowers/sdd/2026-12-06-merchant-algorithm/`.
- A behaviour change starts from a failing focused test.
- **Goldens.** Every task from Task 2 on changes results, so `fes-golden check` will fail.
  - Do **not** re-record per task. Tasks 2-8 are measured as one batch (Task 9) and recorded once (Task 10).
  - Between tasks, run `cargo test` excluding golden comparisons, plus a 3-seed smoke sweep.
  - From Task 3 on, every smoke also runs the web bench and records worst and average turn (G10). Task 9 stays the pass/fail.
- **Free mode.** Code changes move `data/free` fixtures as well as fullscale. Data-only changes to `data/fullscale` move only fullscale goldens.
- **New rules.** Each new rule gets a config key whose default reproduces today's behaviour, so that tests and scenarios can switch it off. The batch turns the new values on in `data/fullscale` and `data/free`.
- **Random draws.** A new draw uses a named `DetRandom` stream, and a share of 1000 permille skips the draw (so the default reproduces today exactly).

## Relation to the 1:3:10 data plan

The approved `2026-12-06-vehicle-capacity-spread.md` **merges into this plan as Task 7**. It is not run before this plan.

- Bigger capacity pays only if loads fill (R6), and a fleet survives only if bankruptcy, orders and earnings are fixed first (R1, R3, R4).
- Measured alone today, the data plan would show carts and wagons still dying. Its cost rise (cart 1.4, wagon 3.6) would make them die faster, and that result would be misleading.
- Its Task 1 (data and dependents) becomes Task 7 here. Its Task 2 (measure) and Task 3 (record) fold into Tasks 9 and 10, so the goldens are re-recorded once instead of twice.

## Tasks

### Task 1: Probe: measure what the analysis infers (no game change)

- Extend the fleet probe (`.superpowers/sdd/2026-12-06-fleet-decline/probe`), writing under `.superpowers/sdd/2026-12-06-merchant-algorithm/probe/`. Measure:
  - load factor by class, and which limit binds each load (budget, stock or capacity)
  - weekly cash flow by item: margin, spread lost, carriage, toll, upkeep (moving and idle) by vehicle class, wage skim, tax, encounters
  - share of `must_act` wandering trips, and the share of them that found work, by personality
  - request fulfilment in units, and outstanding quantity from top-ups (facilities and towns)
  - lane concentration
  - trader float at the cells that trade carts (sale cap, decision 8)
- Seeds: the 3 fleet-decline seeds, 10 years.
- **Effect:** confirms or changes the order of Tasks 3-6, and decides whether 6a and 6b run (result: 6a runs, 6b dropped).
- **Risk:** none. No engine change; the probe stays outside the workspace build.
- **Accept:** a `probe-report.md` with a table per item for years 1, 3 and 10. Claude reviews it and adjusts this plan before Task 2.

### Task 2: Era-consistent start vehicle (R5)

- **Change:** in `AgentTable::spawn_one` (`agents/merchants/mod.rs:147`), clamp the start vehicle to the best vehicle whose good is loaded (`vehicle_good` is `Some`). With wagons absent in era 1, class 0 starts on carts.
- **Start only** (user decision 2). Do not touch `go_bankrupt`: the replacement stays on a pack (decision 4). Do not edit `start/vehicles.rs`: once spawn is clamped, its maker-demand loop already skips a missing good.
- No mid-game clamp when the era advances. Groups upgrade by ordering, as today (A5).
- **Effect:** removes the 476 doomed wagons. Class 0 holds carts instead.
- **Golden risk:** fullscale start state and every fullscale golden. `data/free` too: its `config.csv:68` also starts class 0 on a wagon (A6).
- **Bench risk:** none. Start-up only.
- **Accept:**
  - focused test: a wagon class in era 1 spawns on a cart
  - probe year 0: 0 wagons, and carts = baseline year-0 carts + baseline class-0 wagons. From class shares (100 / 300 / 400 permille, classes 1 and 2 on carts) that is about 3,100 + 476 out of about 4,460 groups. Take the exact baseline numbers from the probe, not from this estimate.

### Task 3: No wage levy on merchants (R1)

- **Change:** remove the merchant wage skim in `labor_market.rs:58-95` (`employment rate × labor.merchant_wage_permille × cash above the buffer`). Do not replace it with a profit share (user decision 3). Merchants pay only the yearly income tax (`income_tax.rs`), unchanged.
- That loop covers merchant groups only. Facility wages are paid in production (`facility_output_wage`) and are not touched.
- **New key:** `labor.merchant_wage_levy`, 1 = today, 0 = off. The batch sets 0 in both config files.
- **Effect:**
  - Groups keep their cash buffer, and fewer class-2 replacements stay stuck near 100 coins.
  - It does **not** fix expired orders; that is Task 5.
  - Household wage income loses the merchant part. Watch household cash and demand, and the income-tax take, which rises as merchant profit is kept.
- **Golden risk:** high. Merchant cash, household cash, prices, everything downstream. Batch re-record.
- **Bench risk:** the levy loop goes away, but more solvent groups search and trade more. Measure it on the smoke run.
- **Accept:**
  - focused tests: with the key off, a merchant group's cash is not reduced by the levy; facility output wages are unchanged
  - 3-seed smoke, year 3: median group cash rises against the baseline (pass/fail)
  - bankruptcies at year 3: **reported, not pass/fail**. Encounters still steal a share of all cash, and upkeep is unchanged until Task 4.
  - household spending at least 95% of desired consumption (sum of weekly `desired`), as in the baseline (96-97%); if lower, report before Task 4
  - bottom-quintile household cash (`quintile_cash`, poorest row) at year 3 at least 85% of the baseline; if lower, report before Task 4
  - household income is **reported, not pass/fail**: the skim is 22-27% of it (probe, seed 623546), so income falls to about 73-78% by design, and saving takes the cut

### Task 4: Upkeep follows use, and downsizing before exit (R2, R3)

**4a. Idle upkeep**
- A group that did not move this week pays `merchants.idle_upkeep_permille` (proposed 500) of its upkeep.
- Historically feed is the fixed cost, so idle upkeep is reduced, not zero.
- `must_act` wandering counts as moving, as today. Who wanders is decided in 4d.

**Vehicle sale (shared by 4b and 4c)**
- Market: the vehicle's cell found by `find_nearest_market` from the group's home. If `vehicle_good` is `None` (era-1 wagons), no sale: the vehicle steps down or becomes a pack, and no stock or coins are created.
- **Payer:** the trader float of that cell's node pays `resale_permille` (proposed 500) × the cell price. The cell's stock rises by one. The later buyer pays the full price in `collect`; that is an ordinary second sale. **[Amended 12-23: A10]**
- **If the float cannot pay the full amount:** see decision 8. Coins are never created from nothing.
- The stock lands in cells that already trade carts. Task 5 is what lets orders elsewhere reach it.

**4b. Downsize**
- After `bankrupt_weeks − 2` negative weeks, a group with a cart or wagon sells it one step down through the vehicle sale. The group receives the proceeds. **[Amended 12-23: A24]**

**4c. Bankruptcy sells the vehicle**
- In `go_bankrupt`, before `write_off`: sell the cart or wagon through the vehicle sale. The proceeds go to that loan's own `nation` reserve and reduce the loan balance. `write_off` then drops only the remainder. With no loan, the proceeds go to the households of the home node, like the existing negative-cash path. **[Amended 12-23: A9]**
- Do **not** add the proceeds to `old_cash` before `fund_new_operator`.
- The replacement group starts on a pack, as today (user decision 4).
- Key `merchants.bankrupt_sells_vehicle`, default 0 = today (the vehicle vanishes).

**4d. Idle merchants by personality**
- Keys: `merchants.{cautious,normal,aggressive}.wander_permille`, default 1000 (user decision 5: personality, not the 9 traits).
- At 1000, call `set_off` exactly as `must_act` does now, with no draw. Below 1000, draw from the stream `agents.merchant_wander`. A group that does not wander waits at home and pays idle upkeep (4a).
- Arrival learning (`job.rs:345`, `rumors || must_act`) stays tied to the old flag, not to the wander roll.
- The batch sets cautious 500, normal 750, aggressive 1000. The Task 1 probe found little difference between personalities (an empty departure led to a loaded next trip 43-56% of the time for all of them), so these are design shares, tuned in Task 9. Desk estimate with equal personality shares: wandering trips fall 25%, about 9% of all trips.

**Effect:**
- Carts no longer vanish at bankruptcy: up to about 340 a year become market stock (fewer if decision 8 caps the sale).
- Idle groups that wait stop paying for wandering trips.
- Fewer bankruptcies, because the lower idle upkeep and the resale cash buy time.

**Golden risk:** high (batch).

**Bench risk:** low per call (a few groups a week, one ancestor-chain search). Measure it on the smoke run.

**Accept:**
- focused tests for 4a, 4b, 4c and 4d, including: a sale with no vehicle good creates nothing; total coins are conserved through a sale; a loan is reduced before `write_off`
- smoke at year 3:
  - bankruptcies under 30%
  - vehicles sold to market per year (a new counter): close to the bankrupt-cart count, or as decision 8 allows
  - group cart count is reported, not pass/fail: 4c alone does not raise it (the replacement is a pack)

### Task 5: Vehicle orders reach stock elsewhere (R4)

**Change**
- `OrderSystem::reserve`, for vehicle goods only: when the order's cell has no stock, reserve from the nearest cell with stock in the same nation (else continent), by road turns.
- The order **stores the reserved cell**. The reserve debits that cell. A failed collect restores that cell. A successful collect records supply and demand on that cell and credits **that cell's node** float.
- The same payee fix applies to every vehicle order: today `collect` credits `orders.node`, the group's home, even when the order's cell is at an ancestor node (A3).
- Lead: `order_lead_weeks` when the order's own cell has stock; `order_lead_weeks` + road turns only for a lateral fill.
- **Expiry:** split only the vehicle-order expiry check into a new system at LATE+20 (unused). It runs before `MerchantVehicleSystem` (LATE+22), so a lapsed order frees the group before the new-year decision. Wear and the decision stay at LATE+22 and `OrderSystem` at LATE+23. Pin the new system in `fes-golden/src/steps.rs`. (LATE+21 is `investment`, LATE+24 is `demand_forecast`.)

**Effect**
- Fills are bounded by about 1,100 eligible orders a year and by cart stock (160-850).
- Expected inflow is several hundred carts a year, up from about 50.

**Golden risk:** high (batch). The step order change is visible in the step goldens.

**Bench risk:**
- Low. It runs once a year per open order (about 1,000-2,000), plus weekly retries of unreserved orders, each over a bounded cell list.
- Cap the search to the vehicle-category cells, about 5-50 in all; precompute them per turn.

**Accept**
- Focused tests: an order in a stock-less cell reserves from a stocked cell in the same nation, with lead = 8 + turns; a failed collect restores the remote cell; the remote cell's node float is credited; a lapsed order frees the group the same turn.
- Probe year 3: at least 60% of orders filled (now 5%), and cart stock no longer sits in only 5-7 cells at year end.

### Task 6: Load budget (R6)

Task 1 decided this task (probe report, 2026-12-07): loads are stock- or margin-bound in 43-56% of loaded departures, budget-bound in about 20%, capacity-bound in about 27%, and mean fill is about 47%. There is no lane herding (busiest lane 0.5% of departures, top 10 lanes 3.5%). **6a runs; 6b is dropped.** 6a does not depend on Task 6c.

**6a. Budget**
- Change only the load budget in `job_search.rs:125-147`: the trait share of (cash − reserve), with the reserve rule as the probe suggests. **No loan is drawn here.**
- Key: `merchants.load_budget_rule`, default 0 = today.

**6b. Lane crowding: dropped.** The probe found nothing for it to act on, and it carried the bench risk. No key and no code.

**Effect**
- Budget-bound loads fill more. Desk estimate: a 50% larger budget lifts mean fill about 3.5 points, and no budget limit at all at most 12-13 points. Task 3 already raises cash, so 6a's own effect is likely 3 points or less.
- This does **not** make the 1:3:10 spread pay by itself: half the loads are bound by stock or margin, which 6a does not touch.

**Golden risk:** high (batch).

**Bench risk:** low. The budget rule is arithmetic on values already read.

**Accept**
- Focused tests for 6a.
- Probe (pass/fail): the budget-bound share of loaded departures falls by at least a third against the Task 3 smoke, and mean fill does not fall.
- Probe (reported): mean fill by vehicle class.

### Task 6c: Bank trade credit (spec first, own task)

User decision 6. Not part of the Task 6 commit, and not in the batch unless its spec is approved before Task 9.

- Write a spec first (`Docs/superpowers/specs/2026-12-06-trade-credit.md` and `.ko.md`). It must decide:
  - the yearly lending weight: which statistics (bankruptcy rate, default losses on trade loans, reserve ratio), the update rule and its bounds
  - the borrower id: a new id range, or an explicit exception to one loan per borrower (`bank_npc.rs`, `loans.rs`)
  - the order of money and goods: the bank pays the seller, the cargo is pledged after the purchase, the sale repays the balance
  - instalments or not, interest, term, and default (cargo seizure as in `seize_merchant_cargo`)
  - whether repayment goes through `move_merchant_capital` (it changes the income-tax profit base)
  - reserves never go negative, with the same cap as `lend`
- Key: `banks.trade_credit`, default 0 = off.
- The user approves the spec before any code. Its tests: the yearly weight moves the right way on a bad and a good year; reserves never go negative.

### Task 7: The 1:3:10 data plan, Task 1 (merged)

- As written in `2026-12-06-vehicle-capacity-spread.md` Task 1: capacity 0.5 / 1.5 / 5, cost 0.6 / 1.4 / 3.6, in both config files; dependents checked.
- **What the numbers do** (G9, A1):
  - Per-unit charge is cost ÷ capacity: pack 1.2, cart 0.93, wagon 0.72. A full wagon is cheaper per unit than the new cart, but **dearer** per unit than today's wagon (0.60).
  - Weekly upkeep is level × trait × **cost**, with no capacity term (`job.rs:397-404`). Cart upkeep rises 40% and wagon upkeep doubles, whether loaded or idle. Only 4a's idle discount softens it.
  - So the cost rise works against the fleet unless loads fill. See decision 7.
- **Golden risk:** high (batch).
- **Bench risk:** none expected.
- **Accept:** as in that plan's Task 1. Task 9 reports upkeep and net income by vehicle class, and may reject the cost rise against the cart-count target, even when 6a was skipped.

### Task 8: Requests: a fresh deadline on top-up, and a unit metric (R7)

**Change**
- In `post_for_line` (`requests/post.rs:248-265`) **and** the town top-up (`requests/town.rs:165-178`): when a top-up lands on a request whose deadline is less than half the window away, move that request's `deadline` to `turn + request_deadline_weeks`. Do not `push` a second request: the board keeps one live request per poster and good (`RequestBoard::find`).
- **Renewal cap** (A4): a request is extended at most `requests.max_renewals` times (proposed 1), and only when the top-up adds at least `requests.renew_min_permille` (proposed 250) of its outstanding units. Otherwise it expires as today.
- `raise_rewards` (facilities, `post.rs:170-180`) and `town::raise_reward` (`town.rs:205-215`): keep rising while open units remain, even after a lot is reserved. **Reserved lots keep the reward they were taken at.** Only the open units get the new reward, so escrow must cover open × new reward + reserved × old reward. See decision 9.
- The sweep's request metrics gain units delivered and units expired.

**Effect**
- The "ended at deadline" count reflects real misses.
- Big requests attract more groups.

**Golden risk:** high (batch). Check the web UI request panel tests.

**Bench risk:** low. The board does not grow, because no second request is pushed.

**Accept**
- Focused tests: a top-up near the deadline extends it once; a second near-deadline top-up does not; a small top-up does not extend it; a reserved lot is paid at its old reward; the same for towns.
- Probe: unit delivered share at least 50%, and the board size no more than 1.5 × the baseline.

### Task 9: Batch measure

- Rerun the 20-seed × 10-year sweep, `economy_health` (seeds 1-3) and the web bench, with Tasks 2-8 on (6c only if approved).
- Report against the baseline: every metric in the data plan's Task 2, plus the targets in the Goal above, plus the Task 1 probe tables, plus upkeep and net income by vehicle class.
- **Stop and report without tuning** if any of these happens:
  - an invariant breaks (including the coin total)
  - an `economy_health` criterion that passed now fails
  - the bench worst turn is ≥ 900 ms or the average is ≥ 0.7 s
- **Accept:** `batch-report.md` and `.ko.md`. The user accepts the numbers.

### Task 10: Record and document

- Only after the user accepts Task 9:
  - re-record the fixtures once
  - update the pinned hashes (web bench `expectedHash11`, `preview_fullscale`, web goldens, capture score)
- Add DEC entries in `Docs/GDD/03_Decisions.md`:
  - no wage levy on merchants
  - era-clamped start vehicle
  - upkeep by use
  - downsizing, vehicle sale on bankruptcy, idle by personality
  - order transshipment and the order payee fix
  - load budget (and bank trade credit, if built)
  - request top-up renewal
  - 1:3:10
- Update `CHANGELOG.md` and `SYS_MERCHANTS.md`.
- **Accept:** CI-equivalent `fes-golden check` passes, Copilot's full gate passes, and the user says yes before any push.

## Decisions (user, 2026-12-06)

The tasks above were revised to match these.

1. **1:3:10 data plan:** merged into this plan as Task 7 (the recommended option).
2. **Task 2, start vehicle:** clamp in code to the best vehicle the era can supply (the recommended option).
3. **Task 3, merchant wage levy:** the labour wage levy applies to facilities only. Travelling merchants and traders pay no wage levy and are taxed only (the yearly income tax). Remove the merchant branch of `labor_market.rs` and do not replace it with a profit share. **[Amended 12-23: A28]**
4. **Task 4c, vehicle on bankruptcy:** sell the vehicle to the market and pay the proceeds to the old group's creditors. The vehicle goes into market stock, so other merchants can buy it. The replacement group starts with a pack.
5. **Idle merchants (`must_act`):** split by merchant personality (trait). Some traits wander to look for work, others wait at home. Folded into Task 4 as 4d.
6. **Task 6, trade credit:** allow NPC banks to lend merchants money for cargo, through a new bank system. Its lending weight is adjusted once a year from the yearly statistics. Now its own task, 6c, with a spec before code.

## Decisions (user, 2026-12-07)

7. **Upkeep under 1:3:10** (A1): split the cost. Upkeep keeps today's scale (0.6 / 1.0 / 1.8) under a new key `merchants.vehicle<k>.upkeep_permille`; the 1:3:10 cost applies only to the per-unit charge. Task 7 adds the key, with a default equal to today's cost so that it reproduces today.
8. **Vehicle sale when the cell's trader float is short** (A2): the vehicle still enters stock, and the payment is capped at what the float can pay (it may be 0).
9. **Reward rise after a lot is reserved** (G4): only the open units get the higher reward; the reserved lot keeps its reward.

## Amendments of 2026-12-23: merchant exits

| # | Old text | New rule |
|---|---|---|
| A9 | "The proceeds go to that loan's own `nation` reserve and reduce the loan balance. … With no loan, the proceeds go to the households of the home node" | Vehicle proceeds are free coins of the bankrupt and follow 6.4. The vehicle is not the loan's collateral (the limit counts cargo only, `bank_npc.rs:473-475`), and V44 is later. |
| A10 | "the trader float of that cell's node pays" | The local wholesaler pays from its own coins, at the dealer price. |
| A24 | "goes bankrupt after 5 weeks below zero"; "cash exhausted"; "weeks below zero before bankruptcy"; "After `bankrupt_weeks − 2` negative weeks"; "its weeks below zero plus the route's turns reach merchants.bankrupt_weeks" | The age of the oldest unpaid debt decides, for bankruptcy, for the step down and for the test whether a row would last a trip (6.1). The key keeps its name. |
| A28 | "Travelling merchants and traders pay no wage levy and are taxed only (the yearly income tax)." | The levy stays and reaches members (A20). The old decision was never built: `labor_market.rs:82-125` still takes the levy and the planned key does not exist. |

Section numbers are those of the design.
