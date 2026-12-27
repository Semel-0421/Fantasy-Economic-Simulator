# Plan 4m: Precious Metals — Mines, Mining Rights, Pre-emption, Treasure and Alchemy — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first.

**Goal:** Feed each nation's bullion reserve from the solith and argen that mines dig: nations grant mining rights and set quotas, the crown pre-empts the metal of its soil, mints buy the rest they need on the market, raw metal, jewellery and plate are kept as treasure and can be sold to a mint, and era-4 alchemy makes solith.

**Architecture:** Three new components hold the new state: `MiningRights` (rights and quotas), `Treasure` (metal and pieces kept by households, nobles and the crown) and `MetalFlows` (world counters of the physical balance); 4b's `Coinage` gets more columns. Metal reaches a nation's bullion only through `Coinage::add_fine`, called from two places: the pre-emption step of the production job and a weekly `MintBidSystem` that buys on the capital's market. Market lots can be owned by a noble and by a nation, so that both can sell. All formulas are pure functions in one file, in whole permille, tested without a world. No step creates or destroys a coin.

**Tech Stack:** Rust (`engine/fes-sim`, `engine/fes-data`), the journal in `stats/journal.rs`, data in `data/fullscale` and `data/free`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-13-finance-4m-precious-metals-design.md` (Korean: `.ko.md`). Rule ids below (G4, P3a, W5 ...) are the spec's. Rules U1, U2, P4, P5 and Y1 are built by Plan 4b as amended; rules C1–C4 by Plan 4c as amended.

## Global Constraints

- **[User 12-14]** `2026-12-14-plan4-execution.md` governs the order of work, the grouping of tasks into packages, the gates, the long tests and what is cut or moved. Where a line of this plan differs, that file holds.
- Base: the commit at which 4b's packages are done, on the same branch (lane B of the execution file). Plan 4c starts from milestone M2, where this lane and Plan 4a are merged.
- Only the yearly mint creates coins (DEC-061). Every payment here is a journal transfer between existing accounts; coin conservation holds every turn.
- A continent's coin supply never passes its path target (4b K4). More metal lowers the price of metal, never the limit.
- Metal appears only as the output of a mine or a transmutation works. It leaves only as a recipe's input, in the loss of melting, by being struck, or by a loss the engine already has for goods (Task 0 lists them). The metal identity of spec Y4 holds for every nation and metal at every new year, the physical balance of spec Y5 for every metal. Each batch of a smith and each melt loses zero or more, checked batch by batch before any sum.
- Working and melting never give back more metal than went in, in any era, with any grade and after every rounding: a smith's batch is cut to the metal it really used (Task 4).
- Par is a count of coins for one fine unit (`coinage.coins_per_solith` 100, `coinage.coins_per_argen` 80). A unit's par is par × its grade's factor (spec U2a). Par is never multiplied by a price index.
- Arithmetic: every rate is a whole permille (`i64`). A formula multiplies in `i128` and divides once, rounding down unless it says otherwise. No `Fx` in `metals_math.rs`: `Fx::from_permille` is rounded to 1/65536 and `Fx::mul_int` rounds to the nearest, so a floor taken after them is off by one (45,000 becomes 44,997). Grade factors are read as the config file's whole permille (600, 1000, 1800, 3500), not as the rounded `Fx` of `grade_price_multiplier`.
- A function below that needs the node table, a recipe or the config takes the context (`&SimContext` or `&mut SimContext`) where its signature shows `world`: those tables are services, not parts of `WorldState`. Names and results stay as written. What the production job needs while it holds its column borrows is prepared before the job: per facility its right's row and this week's allowance, per good its metal and grade factor.
- A world test that asserts an exact output first pins production (`pin_production` in `tests/common/metals.rs`): throughput 1, no variance, aids present, the demand plan at 1, the market's multiplier (`modifier_mul`) at 1, the chance of a higher grade at 0 so that a week's output is one grade, storage off, market room and the buyers' funds enough, and the node's detail mode named by the test. The specialty multiplier (`output_mul`, 1,250‰ on a mine) is not a modifier and stays: a pinned mine at level 1 puts out 50 mid units a week. A test of payment or counting that names a week's output by grade ("30 mid and 10 high") does not produce it: it stages it with `stage_output`.
- A test of an earlier plan that assumes what a task here ends is scoped or rewritten in that task and listed in its report; none is left failing or deleted.
- **[User 12-13d]** Three decisions of 2026-12-13 after Codex's third review: the argen of a fitting is nominal (its metal is not followed and counts as working loss; fittings are never cut); coins a nation receives for metal and pieces it sold are plain wallet money (Plan 4c keeps no separate tag); lots of a noble, the crown or a nation are bought only by the main buyers of Task 3A.
- Sovereign lots. A lot owned by `Account::Noble` or `Account::BankReserve` is left out of every purchase form of the lot book, of `MarketStore` and of `LotBook` alike: the selections (`quote`, `quote_before`, `quote_owned`, `quote_owned_where`, `quote_shelf`, `take_purchase`) and the counts of buyable units (`units`, on its fast path and off it, `owned_units`, which is `units`, `units_before`, `eligible_owned_units`). The test sits in the predicate each purchase form passes, in the filter of `units_before` and in the guard of the fast path of `units`; it does not sit in `select` or `units_where` themselves, which the owner's own forms also use. Only the open forms of Task 3A admit such a lot, each with the same tests of buyer, holds, local sale, agency and arrival cutoff as the form it stands in for. So a buying route that was not taught to pay such an owner never sees its lots, whether it asks the store or holds the book detached, and none can size or consume one it cannot pay. The owner's forms and the physical counts see a sovereign lot as any stock: `owned_by`, `withdraw_owned` and `withdraw_owned_with_basis`, `titled_lots`, `title_units` and `physical_units`. A route that ranks or picks a cell to buy from uses a count of buyable units; a statistic of what lies on the shelf uses `physical_units`.
- **[User 12-13f]** Two decisions of 2026-12-13 after Codex's fifth review. A lot of a noble, the crown or a nation is sold in the first rank, with the households' lots and in arrival order among them; the other sellers follow in arrival order, as today. And the crown's pieces are offered ahead of an emergency bill only for what the bullion itself cannot cover: metal the market had no room for is not replaced by pieces (Plan 4c X3a).
- A sale of a sovereign lot is paid where it is consumed: every route that buys one pays the seller in the same system call (the households' route consumes in `pricing/reprice.rs` and pays in `settle_spending`, which the pricing system calls before it returns). Only the booking of title in `Coinage` comes later: `LotBook::consume` writes a row to a queue and `settle_sovereign_sales` books each row once. The queue lives within a turn: it is emptied at the end of the Markets phase, before every function that moves bullion or an offer, and as the last system of the Cleanup phase. So it is empty between turns. It is part of the lot book and is written with the market section, because the world is hashed and its sections are read after every system when a turn is recorded step by step (`replay.rs` 147–157); a record, a replay and a preview so carry the rows with the lots they belong to. A save file holds none: `Simulation::load` refuses a file with a row in the queue.
- The households' demand for raw metal, jewellery and plate is not changed; only what happens to what they bought.
- Data changes are only the rows named in Tasks 2, 4 and 5.
- Gates: the package gate of `2026-12-14-plan4-execution.md` section 1 before each package's commit; the full suite, the long tests at its milestones. Test failures are judged against the list in `Docs/superpowers/testing.md`; Clippy has no baseline list any more.
- Golden-hash equality is not a gate. Fixtures are re-recorded only at the milestones of the execution file. Byte-pinned tests are updated in the task that changes the bytes and listed in its report.
- Behaviour changes start from a failing focused test (agent rule 15). The bench is run only when the user asks (agent rule 16), also where a step below says "bench".
- Every config value and recipe number below is [Draft]: it changes only in Task 7, with the user's approval.
- Do not touch `Assets/`, `Packages/`, `ProjectSettings/`.
- One commit per package, by path (`git commit -- <paths>`), with the co-author trailer. No push without Antigravity's review and the user's yes.
- Reports: `.superpowers/sdd/plan4m/task-N-report.md`. A question for the user goes to the Planner first.

## Review Focus

1. **A right that lapses in the middle of a year.** The mine digs nothing from that week on, its unused share is not handed to other mines before the next new year, and no cap goes below 0. Test in Task 1 (`lapsed_right_stops_the_mine_at_once`).
2. **A nation whose wallet is at its floor.** It pre-empts nothing and bids for nothing, all the metal goes to the market, and the wallet never goes under the floor through a metal purchase. Test in Task 3 (`nation_at_the_wallet_floor_takes_nothing`).
3. **A continent with no nation.** Its sites stand idle, it has no quota and no bid, and nothing divides by zero. Test in Task 1 (`sites_of_a_nationless_continent_stand_idle`).
4. **A player's mine that stores its output.** The crown takes its part before the output is stored. Test in Task 3 (`players_stored_output_is_pre_empted_first`).
5. **A lot that is offered and only partly sold.** The part sold is paid once and leaves its owner's wealth once; the rest stays the owner's and can be taken back; bullion on offer is never struck. Tests in Task 3A (`partly_sold_lot_settles_once`, `offered_bullion_cannot_be_struck`) and Task 4 (`sale_is_capped_by_the_stock`).

---

## File map

| File | Responsibility |
|---|---|
| `engine/fes-sim/src/economy/metals_math.rs` (new) | Pure formulas of every task |
| `engine/fes-sim/src/economy/mining_rights.rs` (new) | `MiningRights` component, its save section, grant, renewal and lapse, the yearly quota, the weekly cap |
| `engine/fes-sim/src/commands/mining.rs` (new) | The player's command `BuyMiningRight` |
| `engine/fes-sim/src/economy/metal_purchases.rs` (new) | The pre-emption budget and its booking, `MintBidSystem` (bid and standing bid), `purchases_suspended`, a nation's offers of bullion |
| `engine/fes-sim/src/economy/treasure.rs` (new) | `Treasure` component, its save section, keeping, offers, wealth |
| `engine/fes-sim/src/economy/treasure_demand.rs` (new) | Purchases of nobles and of the crown (W2a) |
| `engine/fes-sim/src/economy/metal_flows.rs` (new) | `MetalFlows`: the world counters of the physical balance (Y5) |
| `economy/coinage.rs` | `add_fine`, the offer functions, cost and gain; a new section version |
| `economy/markets/lots.rs` | Lots owned by a noble and by a nation; a new section version |
| Every place that pays, taxes, pledges, reserves or stores a lot by its owner (Task 3A lists them) | The two new owners: paid, or refused before any title moves |
| `agents/production/job.rs`, `agents/production/job/output.rs` | The weekly cap, the gross output counted once, the pre-emption step, the cap on a smith's supply multiplier and the cut of a smith's batch to the metal it used |
| `agents/defense.rs` | The defence purchase skips coin metal and pieces |
| `economy/pricing/reprice.rs`, `economy/pricing/consumption.rs`, `economy/household_cash.rs` | What households buy of a treasure item is kept |
| `agents/nobles.rs` | The noble's purchase and sale of pieces |
| `engine/fes-data` (goods tags, config files, `database.rs`) | `GoodTags::TREASURE`; twelve new keys; the grade factors as whole permille; the exclusive-goods check exempts a facility that is not Primary (Task 5) |
| `data/fullscale/*.csv`, `data/free/*.csv` | Added veins (Task 2), the `treasure` tag and the smiths' recipes of eras 2 to 4 (Task 4), the transmutation works and its recipe (Task 5) |
| `views.rs`, `views/publications.rs`, `web/src/sim/types.ts` | `MetalsView` and the yearly figures |
| `engine/fes-sim/examples/metals_report.rs` (new) | The measurement report's tables |
| `engine/fes-sim/tests/metals_*.rs`, `tests/common/metals.rs` (new) | Tests named per task |

Config keys:

| Key | Value | Spec |
|---|---|---|
| `mining.right_fee_permille` | 100 | G3 |
| `mining.right_years` | 5 | G3 |
| `mining.quota_step_permille` | 100 | G4 |
| `mining.quota_low_permille` | 800 | G4 |
| `mining.quota_min_permille` | 300 | G4 |
| `mint.preempt_permille` | 800 | P1 |
| `mint.wallet_floor_permille` | 500 | P2 |
| `mint.market_bid_permille` | 950 | P3 |
| `treasure.melt_permille` | 900 | W4a |
| `treasure.noble_permille` | 100 | W2a |
| `treasure.crown_permille` | 50 | W2a |
| `treasure.noble_keep_weeks` | 8 | W6 |

`coinage.coins_per_solith`, `coinage.coins_per_argen` and `mint.bullion_years_permille` come from Plan 4b. The grade factors are the existing `grade_price_multiplier` rows.

Shared names:

```rust
// economy/coinage.rs (4b): SOLITH = 0, ARGEN = 1, Coinage::bullion_value, coinage_split::bullion_target

// economy/coinage.rs — this plan, section version 2. Bullion stays in whole fine units; `carry` holds the thousandths.
pub enum MetalSource { Bought, Melted }
// Coinage: `received` is replaced by
pub bought: [Vec<i64>; 2], pub melted: [Vec<i64>; 2],   // per nation, fine thousandths, cumulative
pub sold: [Vec<i64>; 2], pub offered: [Vec<i64>; 2],    // per nation, whole fine units: sold is cumulative; offered mirrors the nation's own raw-metal lots standing on a market now (Task 3A), it is not a second stock
pub carry: [Vec<i64>; 2],                               // per nation, 0..=999 thousandths that do not yet make a unit: no coin value, never spent, struck or offered; it carries its share of `cost`
pub cost: [Vec<i64>; 2],                                // per nation, coins: what the bullion held and offered cost, at its average
pub spent_on_metal: Vec<i64>, pub mint_gain: Vec<i64>,  // per nation, coins, this year
pub sale_proceeds: Vec<i64>,                            // per nation, coins paid to it for lots it offered, cumulative
impl Coinage {
    /// Replaces 4b's add_bullion. bullion += (carry + mils) / 1000, carry keeps the rest, the source's counter += mils, cost += coins.
    pub fn add_fine(&mut self, nation: usize, metal: usize, mils: i64, coins: i64, source: MetalSource);
    /// bullion −, offered +. Returns the units moved, never more than bullion.
    pub fn offer_bullion(&mut self, nation: usize, metal: usize, units: i64) -> i64;
    /// offered −, bullion +.
    pub fn withdraw_offer(&mut self, nation: usize, metal: usize, units: i64);
    /// offered −, sold +, cost − take_cost. Title only: the coins are counted by `nation_sale_paid` where the wallet is credited.
    pub fn settle_offer(&mut self, nation: usize, metal: usize, units: i64);
    /// The cost that leaves with `units`: cost × units × 1000 / (1000 × (bullion + offered) + carry), rounded down, read before the units leave; all of it only when no metal is left, carry included. Lowers `cost`.
    pub fn take_cost(&mut self, nation: usize, metal: usize, units: i64) -> i64;
}

// economy/mining_rights.rs — component key "economy.mining_rights", version 1
pub struct MiningRights {
    // one row per mine that holds or held a right
    pub facility: Vec<i32>, pub nation: Vec<i32>, pub metal: Vec<u8>,
    pub expires_turn: Vec<i32>,                // the right is valid while turn < expires_turn
    pub share: Vec<i64>,                       // this year's share of the quota, in units of any grade
    pub share_weeks: Vec<i32>, pub share_from_week: Vec<i32>,   // the weeks the share covers (52, or the weeks left for a right granted during the year) and the week of the year it starts in
    pub dug: Vec<i64>,                         // units dug so far this year
    // per nation × metal, index nation * 2 + metal
    pub quota: Vec<i64>, pub open_quota: Vec<i64>, pub open_capacity: Vec<i64>,   // this year's quota; the quota and the capacity as fixed at the new year, which every grant of the year uses (G5)
    pub capital_cell: Vec<i32>, pub price_sum: Vec<i64>, pub price_weeks: Vec<i32>,   // the mid grade's cell on the capital's market, fixed at set-up (−1 without one); the weekly price there, summed for the year's average; a week without a price is not counted
}

// economy/treasure.rs — component key "economy.treasure", version 1
pub enum Holder { Households(i32 /*market node*/), Noble(i32), Crown(i32 /*nation*/) }
pub struct Treasure {
    pub items: Vec<i32>,                                    // items (good × grade) of goods tagged `treasure`, in id order
    pub metal: Vec<u8>, pub content: Vec<i64>, pub melts: Vec<u8>,   // per item: its metal, the fine thousandths in one unit, and 1 for a worked piece (melting loses a part), 0 for raw metal
    pub household: Vec<i64>,                                // market node × item
    pub noble: Vec<i64>,                                    // noble × item
    pub crown: Vec<i64>,                                    // nation × item
}

// economy/metal_flows.rs — component key "economy.metal_flows", version 1; world totals per metal, fine thousandths, cumulative
pub struct MetalFlows {
    pub start: [i64; 2],                                    // fine metal outside coins at world start
    pub dug: [i64; 2], pub made: [i64; 2],                  // by mines, by transmutation
    pub worked_in: [i64; 2], pub pieces_out: [i64; 2],      // raw metal recipes really used, each unit at its own grade; the metal in the jewellery and plate they made, after the cut of Task 4. Metal that went into any other good (fittings) is not followed: it is working loss
    pub melt_loss: [i64; 2], pub other_out: [i64; 2],       // lost in melting; lost by any path of Task 0's list
}

// tests/common/coinage.rs — 4b's helper, changed in Task 3. There is one helper; every earlier test goes on calling it.
pub fn assert_metal_identity(sim: &Simulation, what: &str);
//   Y4, every nation and metal: 1000 × start + bought + melted − 1000 × sold − 1000 × struck == 1000 × (bullion + offered) + carry
// tests/common/metals.rs
pub fn assert_physical_balance(sim: &Simulation, what: &str);
//   Y5, every metal: fine_outside_coins == start + dug + made − (worked_in − pieces_out) − melt_loss − other_out − 1000 × Σ struck
//   and for every production batch and every melt on its own: worked_in − pieces_out >= 0, melt_loss >= 0 (asserted where they are booked)
//   fine_outside_coins counts each unit once where it lies; a nation's bullion on offer is its lots, so `offered` is not added
pub fn set_metal_price(sim: &mut Simulation, node: usize, item: i32, price: i64);   // test set-up
pub fn pin_production(sim: &mut Simulation, facility: usize);                       // test set-up: throughput 1, no variance, aids present, demand plan 1, market multiplier 1, higher-grade chance 0, storage off, room and funds enough
pub fn idle_week(sim: &mut Simulation, facility: usize, week: i32);                 // test set-up: the facility puts out nothing in that week
pub fn stage_output(sim: &mut Simulation, facility: usize, week: i32, outputs: &[(i32 /*item*/, i64 /*units*/)]);   // test set-up: the facility's finished outputs of that week, in place of what the recipe would plan; inputs, wages and the steps after planning run as usual
```

---

### Task 0: Fix the base and record the baseline

> **[User 12-14]** Package B2, with Tasks 1, 3 and 3A. Steps 2 to 4 are read when package B1 is done; `metals_report` is written and run once as the package's first step, and the suite is not run.

**Goal:** Know the exact commit this plan starts from, check the seams it builds on, and record how metal and pieces move today. Done when the base commit, the checked seams, the site counts and the baseline tables are written down.

**Files:**
- Create: `.superpowers/sdd/plan4m/baseline.md`, `engine/fes-sim/examples/metals_report.rs`, `engine/fes-sim/tests/common/metals.rs`

**Interfaces:**
- Produces: `cargo run --release --example metals_report -- --data ../data/fullscale --seeds 1,2,3 --years 30` prints per seed, continent and year: coin supply, path target, price index, the average market price of solith and argen (mid grade), units of each dug by grade, units of raw metal and pieces of jewellery and plate bought by households; and per nation: bullion value and wallet at the year's end. Columns added in Task 6 print 0 for now.

- [ ] **Step 1:** Confirm with the Planner the commit where Plan 4b is finished. Work on the branch of lane B; write the commit id at the top of `baseline.md`.
- [ ] **Step 2:** Record these facts of that commit in `baseline.md`, with file and line. The Planner read them on `codex/plan3-impl` at 3c5661e; say where the base differs.
  - A lot's owner: `economy/markets/lots.rs` `owner_key` takes households, a merchant, a facility, a group and the player, and refuses a noble and a nation. How and in which currency the owner is paid when a lot is bought, and what a partial purchase leaves. Also every place that reads a lot's owner to pay, tax, pledge, reserve, store or carry it: Task 3A's list was read at c7e828f; add what the base has more. Repeat this read at the commit 4b ends on. Also list: every caller of an unfiltered quote (`quote_owned`, `take_purchase`, `quote_household`) and of `owned_units` that sizes a purchase it then asserts; order holds (`reserve_order` and `lots/reservations.rs`); the commission and its carry (`markets/commissions.rs`); storage and pledges; where households' purchases are consumed and where they are paid (`pricing/reprice.rs`, `agents/purses_systems.rs`). Read again by the Planner at b1a3eef (line numbers of this plan updated to cc94211 on 2026-12-19; `owned_by`, `units_before` and `units_where` are in `lots/queries.rs` now, and `lots/cursor.rs` is one more shelf walk of the households): `quote_household` is gone; households and settlement quote through `quote_shelf` where a cell holds agency stock or an exchange pair is open (`lots.rs` 433, `pricing/foreign.rs` `shelf` 251 to `quote_stock` 321, `pricing/consumption.rs` `domestic_offer` 147, `pricing/reprice.rs` `buy` 116, `economy/settlement.rs` `quote_settling_shelf` 281), and a lot now names its custodian beside its owner (`LotFill::agency`). List both branches, and every caller that holds the lot book itself: `merchants/job_search.rs` 273, 281 and 489–492, `merchants/flow_job.rs` 287, 312, 435 and 500, `merchants/job_freight/replacement.rs` 174, 230 and 247.
  - Mines: every solith and argen site is a specialty site, so output is the recipe's × 1250‰ and 200‰ of it comes out one grade higher: the whole line of a week with that chance where a node is simulated in detail, that share where it is aggregated (`agents/production/lines.rs` `add_upgrade`, `job/output.rs` `plan_output`).
  - Order in the production job: the outputs of a facility are planned, then `plan_storage` for a player's facility, then the wage on output, then `emit_costed` (`agents/production/job.rs`). Whether facilities run in parallel, and in what order.
  - Whether a market's multiplier (`modifier_mul` in `job/output.rs` `output`) can be above 1 for a facility's output. The order in which a line's units are made, each step rounded on its own: the recipe's quantity × the week's output (`units` in `job.rs`), then the specialty multiplier (`output_mul`), the unaided cut, the split into a higher grade (the whole line by one draw where the node is simulated in detail, a share of it where it is aggregated), the cap of the grade at the lowest input's (`capped_output`), and last the market's multiplier of each target. So a recipe's outputs and inputs do not keep their ratio in a short week.
  - Every way a unit of a good leaves the world other than as a recipe's input: household use, loss in carriage (a lost shipment, the bankruptcy of a merchant or a facility), any decay or spoiling. This is the list `MetalFlows::other_out` must cover; recipe inputs are `worked_in` and are not on it. Say whether raw solith and argen can decay (their decay is 0 in both config files today) and whether a lot on offer can spoil.
  - Households served from a market further up: where the purchase is booked (`economy/pricing/reprice.rs`).
  - What a function called with the world alone can read: the node table, the recipe definitions and the config are services of the context.
- [ ] **Step 3:** Stop and report to the Planner if one of these does not hold.
  - A recipe's output is never of a higher grade than its lowest input (`capped_output`).
  - `agents/defense.rs` is the only place a state buys goods.
  - The outputs of NPC and player facilities alike pass the step of Step 2's third point.
- [ ] **Step 4:** Record in `baseline.md`, for both data sets: the solith and argen sites per continent and nation, and which of them carry a mine at world start.
- [ ] **Step 5:** Write `metals_report.rs` from existing state; run it and the gates; paste the tables and gate result lines into `baseline.md`.
- [ ] **Step 6:** Commit the example and the empty helper module.

### Task 1: Mining rights and quotas

**Goal:** Let a nation decide how much metal comes out of its soil. Done when a solith or argen mine digs only under a valid right, never more than its weekly part of the nation's quota, and the quota moves once a year with last year's price of the metal.

Spec: G2–G6.

**Files:**
- Create: `economy/metals_math.rs`, `economy/mining_rights.rs`, `commands/mining.rs`
- Modify: `economy/mod.rs`, `commands/mod.rs`, `agents/production/job.rs`, `agents/production/job/output.rs`, agent set-up, system registration, config files, `stats/journal.rs` (one transfer kind)
- Test: `tests/metals_math.rs`, `tests/metals_rights.rs`

**Interfaces:**
- Produces:

```rust
// metals_math.rs — rates are whole permille
/// G4. Dear when price_sum > par × weeks: + quota × step / 1000. Cheap when price_sum × 1000 < par × weeks × low: − the same. With weeks 0 there is no step. In every case the result is then kept within [capacity × min / 1000, capacity].
pub fn step_quota(quota: i64, capacity: i64, price_sum: i64, weeks: i64, par: i64, step: i64, low: i64, min: i64) -> i64;
/// G5. Shares in proportion to capacity; they sum to min(quota, Σ capacity); the remainder goes one by one to the largest capacity, lowest index on a tie.
pub fn mine_share(quota: i64, capacities: &[i64]) -> Vec<i64>;
/// G5. share / weeks, plus 1 in the first share % weeks weeks; `week` counts from the share's first week; 0 outside 0..weeks.
pub fn weekly_cap(share: i64, weeks: i64, week: i64) -> i64;
/// G5. The share of a right granted during a year: capacity × open_quota × weeks_left / (open_capacity × 52); capacity × weeks_left / 52 when open_capacity is 0. open_quota and open_capacity are the nation's figures fixed at the new year, so every grant of one year gets the same ratio, whatever their order.
pub fn part_year_share(capacity: i64, open_quota: i64, open_capacity: i64, weeks_left: i64) -> i64;
/// G3. share × par × preempt × fee / 1_000_000.
pub fn right_fee(share: i64, par: i64, preempt: i64, fee: i64) -> i64;

// mining_rights.rs
pub fn yearly_capacity(world: &WorldState, facility: usize) -> i64;   // G4: the recipe's output at the mine's level and expansion, aids present, no variance, × the specialty multiplier of its site, × 52; units of any grade
pub fn set_up_rights(world: &mut WorldState, config: &SimulationConfig);   // world start: a free right for every solith and argen mine, expires_turn = right_years × 52; the first quotas
pub fn allowed_this_week(world: &WorldState, facility: usize) -> Option<i64>;   // None for any other facility; Some(0) without a valid right; else what is left of this week's cap
pub fn record_dug(world: &mut WorldState, facility: usize, units: i64);   // every grade counts
pub fn grant(world: &mut WorldState, config: &SimulationConfig, facility: usize) -> Result<i64 /*fee*/, RightRefused>;   // buys or renews
pub struct MiningRightsSystem;   // weekly: NPC grants and renewals, the price sample; at the new year: quotas and shares
pub struct MiningRightGranted { pub facility: i32, pub nation: i32, pub metal: u8, pub expires_turn: i32, pub fee: i64 }
pub struct MiningRightLapsed { pub facility: i32, pub nation: i32, pub metal: u8 }
// commands/mining.rs
// command BuyMiningRight { facility: i32 }
```

- The fee is paid by the mine's owner to the nation's wallet: `transfer(world, <owner's account>, Account::BankReserve(nation), fee, TransferKind::MiningRight)`. An NPC mine pays from its own cash.
- A grant sets `expires_turn` to now + `right_years` × 52. A renewal is allowed in the last 52 weeks of a right and adds `right_years` × 52 to the old expiry. An NPC mine buys a right when it is built. **[User 2026-12-26]** It saves the fee of the next term over the running one: each week its dividend leaves in its cash, on top of the dividend buffer, the part of the fee that the passed weeks of the term make (the fee as quoted that week × weeks passed / weeks of the term; no new saved value), and it renews in the first of its last 52 weeks in which its cash covers the fee. A mine that could not pay by the end stands idle and tries again every week. The player uses the command. **[Lead 12-27]** In the last year its dividend leaves at least what that renewal asks, the whole fee and the dividend buffer at the costs of a full week, so a mine refused only for the buffer does not pay the fee out. Why: the renewal was asked only in the week the right ends, with the fee of five years due at once, so 435 of 457 mines of the large set and every mine of the small set lapsed for good at turn 260 and the coin supply stood still (`.superpowers/sdd/m3-after/long-runs.md`, 2026-12-25). Paying the fee in yearly parts was the other choice and was not taken; fee, term and the player's rule stay.
- A right belongs to its mine and follows it to a new owner for the rest of its term; no fee is due when a mine changes hands.
- At the new year, per nation and metal: capacity = Σ `yearly_capacity` of mines with a valid right; the first quota of a nation is its capacity; later quotas come from `step_quota` with last year's `price_sum` and `price_weeks` of the capital's market; `mine_share` gives each right its share with `share_weeks` 52 and `share_from_week` 0; `dug` is set to 0. `open_quota` and `open_capacity` are set to the new quota and capacity. A capital with no market cell for the metal, or a week with no price there, gives no sample; a year with no sample is not stepped, only kept within the bounds.
- A right granted during a year gets `part_year_share` from `open_quota` and `open_capacity` at once, with `share_weeks` = the weeks left in the year and `share_from_week` = the week of the grant. The nation's quota for that year rises by this share. Its fee is counted on the full-year share. The weekly cap of every right is `weekly_cap(share, share_weeks, week of the year − share_from_week)`.
- The cap is applied where output is planned for NPC mines and where output is finalised for every mine, so a player's mine is capped too. The cap counts the units of every grade together. A week's unused cap is lost. **[Proposal]** The cap is applied to the mine's finished outputs, after every step of Task 0's order: while their units together are above the week's allowance, one unit is taken from the output with the lowest fine content, the last such output on a tie. So a capped mine keeps its best ore, and the fine metal under one cap depends only on the outputs.
- A nation with no site has no row and no quota. A site in a continent with no nation gets no right.

- [ ] **Step 1: Write the failing pure tests** (`tests/metals_math.rs`)

```rust
fn q(quota: i64, capacity: i64, price: i64) -> i64 { step_quota(quota, capacity, price * 52, 52, 100, 100, 800, 300) }
#[test] fn quota_rises_when_metal_is_dear()  { assert_eq!(q(1000, 2000, 110), 1100); }
#[test] fn quota_falls_when_metal_is_cheap() { assert_eq!(q(1000, 2000, 75), 900); }
#[test] fn quota_holds_between_the_marks()   { for price in [80, 90, 100] { assert_eq!(q(1000, 2000, price), 1000); } }
#[test] fn quota_stays_within_capacity()     { assert_eq!(q(1950, 2000, 110), 2000); assert_eq!(q(620, 2000, 75), 600); assert_eq!(q(500, 0, 110), 0); }
#[test] fn quota_without_a_price_holds()     { assert_eq!(step_quota(1000, 2000, 0, 0, 100, 100, 800, 300), 1000); assert_eq!(step_quota(1000, 600, 0, 0, 100, 100, 800, 300), 600); }
#[test] fn shares_follow_capacity() {
    assert_eq!(mine_share(1000, &[900, 300]), vec![750, 250]);
    assert_eq!(mine_share(10, &[10, 10, 10]), vec![4, 3, 3]);
    assert_eq!(mine_share(900, &[300, 100]), vec![300, 100]);   // the quota is above what the mines can dig
    assert_eq!(mine_share(500, &[]), Vec::<i64>::new());
}
#[test] fn weekly_cap_spreads_the_remainder() {
    assert_eq!(weekly_cap(105, 52, 0), 3); assert_eq!(weekly_cap(105, 52, 1), 2);
    assert_eq!(weekly_cap(51, 52, 50), 1); assert_eq!(weekly_cap(51, 52, 51), 0);
}
#[test] fn part_year_cap_divides_by_the_weeks_left() {
    assert_eq!(weekly_cap(260, 26, 0), 10); assert_eq!(weekly_cap(260, 26, 25), 10); assert_eq!(weekly_cap(260, 26, 26), 0);
    assert_eq!(weekly_cap(265, 26, 4), 11); assert_eq!(weekly_cap(265, 26, 5), 10);
    assert_eq!((0..26).map(|w| weekly_cap(265, 26, w)).sum::<i64>(), 265);
}
#[test] fn part_year_share_examples() {
    assert_eq!(part_year_share(520, 1040, 1040, 26), 260);
    assert_eq!(part_year_share(520, 520, 1040, 26), 130);
    assert_eq!(part_year_share(520, 0, 0, 26), 260);
}
#[test] fn fee_examples() { assert_eq!(right_fee(1000, 100, 800, 100), 8000); assert_eq!(right_fee(0, 100, 800, 100), 0); }
```

- [x] **Step 2** (done on `claude/plan4-prep`)**:** `cargo test -p fes-sim --all-features --test integration metals_math::` passes with the five functions in place.
- [ ] **Step 3: Write the failing world tests** (`tests/metals_rights.rs`)

```rust
#[test] fn start_mines_hold_a_free_right()                      // every solith and argen mine at turn 0: a row with expires_turn == 5 × 52; no coin moved
#[test] fn first_quota_is_what_the_mines_can_dig()              // quota[nation, metal] == Σ yearly_capacity, the specialty multiplier included
#[test] fn mine_digs_no_more_than_its_share()                   // quota set to half the capacity in set-up: after one year every mine's dug <= its share, and the nation's total dug <= quota
#[test] fn quota_counts_every_grade()                           // a year in which part of the output comes out one grade higher: dug == Σ units of every grade the mine put out
#[test] fn mine_without_a_right_stands_idle()                   // right removed in set-up: output 0 for 10 weeks
#[test] fn lapsed_right_stops_the_mine_at_once()                // expires_turn set to week 20: output 0 from week 20; the other mines' shares unchanged until the new year; MiningRightLapsed published once
#[test] fn missed_week_is_lost()                                // a mine that puts out nothing in week 5 (`idle_week`; a missing aid would only lower output to 700‰): the year's dug <= share − that week's cap
#[test] fn npc_mine_renews_when_it_can_pay()                    // cash above the fee: expiry + 260 weeks, cash − fee, the nation's wallet + fee
#[test] fn npc_mine_saves_the_fee_and_renews_in_its_last_year() // [User 2026-12-26] the dividend leaves the saved part; renewed inside the last 52 weeks; no MiningRightLapsed
#[test] fn npc_mine_waits_when_it_cannot_pay()                  // cash 0: idle; cash set above the fee later: a right the next week
#[test] fn player_buys_and_renews_a_right()                     // BuyMiningRight: coins − fee, wallet + fee, MiningRightGranted; refused with a reason when coins are short, when the facility is not a solith or argen mine, and when more than 52 weeks of the right are left
#[test] fn right_follows_the_mine_to_a_new_owner()              // owner changed in set-up: the row and its expiry are unchanged, no fee moves
#[test] fn right_bought_mid_year_digs_its_part_of_the_year()    // production pinned; granted in week 26 to a mine whose yearly_capacity is 2,600 (40 × 1,250‰ × 52), the nation's quota == its capacity: share 1,300, a cap of 50 in each of the 26 weeks left, 1,300 dug by the year's end
#[test] fn two_rights_granted_in_one_year_get_the_same_ratio()  // two equal mines granted in weeks 13 and 26 of a year that opened with quota == half the capacity: their shares are capacity × 1/2 × 39/52 and × 26/52, whichever is granted first
#[test] fn cap_cuts_the_lowest_grade_first()                    // staged output of 40 mid and 10 high solith, an allowance of 40: 30 mid and 10 high remain (48,000 thousandths), in a detailed and in an aggregated node
#[test] fn quota_is_clamped_when_capacity_fell_and_no_price_was_seen()   // a year with no price sample in which a mine lost its right: the new quota <= the new capacity
#[test] fn quota_follows_last_years_price()                     // quota set to half the capacity in set-up; the capital's price held at 110 for a year: quota + 10%; at 75: − 10%; at 90: unchanged
#[test] fn nation_without_a_site_has_no_quota()                 // no row, quota 0, nothing published
#[test] fn sites_of_a_nationless_continent_stand_idle()         // no row, no quota, no panic through a new year
#[test] fn other_mines_are_not_capped()                         // allowed_this_week is None for an iron mine and its output equals the baseline run's
#[test] fn rights_are_saved_and_loaded_and_fees_conserve_coins()
```

- [ ] **Step 4:** Run; all fail. Add the config keys, the component, set-up, the system, the two hooks in the production job and the command.
- [ ] **Step 5:** Gates and bench. Put `metals_report` beside the baseline in the report (units dug per year should match the baseline in year 1, since the first quota is the capacity). Commit.

### Task 2: Added veins

> **[User 12-14]** Package B3, with Tasks 4 and 5: every data row of this plan is changed in one package.

**Goal:** Give every continent some metal of its own, so that none depends wholly on trade. Done when each continent of the full-scale map has at least two sites of solith and two of argen, and the free map has what the user approved for it, on nodes the user approved.

Spec: G1.

**Files:**
- Read: `.superpowers/sdd/plan4m/veins-proposal.md` (+ `.ko.md`), written and approved on 12-14 (U4m-2)
- Modify: `data/fullscale/map_nodes.csv`, `data/free/map_nodes.csv`, whatever seeds the start facilities of a site; `engine/fes-data/tests/catalogue.rs`, `tests/metals_rights.rs`, `tests/metals_purchases.rs` (the three tests of Step 4 that the new rows break)
- Test: `tests/metals_veins.rs`

- [x] **Step 1** (done on 12-14)**:** Write the proposal. For each continent that has no site of a metal, propose two village nodes for it: terrain `mountain` or `hills`, no speciality site today, in two different nations where the continent has them, at least one of the two within the capital's region of its nation. For the full-scale map that is two solith and two argen sites each on continents 2, 3 and 5 and two solith sites on continent 4: eight solith and six argen sites. List node id, nation, terrain, nearest city, the path length to the nation's capital, and what stands on the node today. Where a map has no such node in a capital's region, the proposal says so and names the nearest eligible nodes outside it: Codex's re-review found none in the capital's region of either continent of the free map (`data/free/map_nodes.csv`).
- [x] **Step 2** (done on 12-14)**:** Add the free map to the proposal as a question. It has two continents with one nation each, one solith site on the first and one argen site on the second. Spec G1 would give each continent two sites of the metal it lacks, more than the one site of the metal it has. Put both choices before the user: two sites of the missing metal (the rule as written), or one (no more than the metal the continent already has). The place is part of the question: where no eligible node lies in the capital's region, the user chooses between a node outside it and no added site.
- [x] **Step 3: User gate** (done on 12-14)**.** The Planner takes the proposal to the user. Change the data only for nodes the user approved.

> **[User 12-14]** Decision U4m-2: 14 vein nodes at full scale; on the free map 2 argen sites in `aur` (`aur_n1_r2_c2_v2`, `aur_n1_r2_c1_v1`) and 1 solith site in `bor` (`bor_n1_r2_c1_v1`); all outside capital regions. The node list is in `.superpowers/sdd/plan4m/veins-proposal.md`.
- [ ] **Step 4: Write the failing tests**

```rust
#[test] fn every_continent_has_two_sites_of_each_metal()   // full-scale map: every continent >= 2 sp_solith and >= 2 sp_argen; 28 sp_solith and 28 sp_argen in all
#[test] fn free_map_has_the_approved_sites()               // the counts the user approved in Step 3
#[test] fn added_sites_are_seeded_like_the_old_ones()      // a mine stands on an added site at world start exactly when the seeding rule puts one on an old site of the same kind, and that mine holds a free right
#[test] fn old_sites_are_unchanged()                       // the 20 + 22 sites of the full-scale baseline and the 1 + 1 of the free map keep their node, terrain and nation
```

**[Planner 12-20]** The new rows break three existing tests, which this task rewrites: `each_specialty_tag_on_one_village` (`fes-data/tests/catalogue.rs`) to the counts of U4m-2; `nation_without_a_site_has_no_quota` (`tests/metals_rights.rs`), moved to a set-up with a site removed or to the full-scale map, since after U4m-2 every nation of the free map has both metals; `nation_without_mines_buys_on_its_capitals_market` (`tests/metals_purchases.rs`), with `aur`'s argen mines idled or removed in set-up, since `aur` gets argen sites. Task 2 changes the free map that the test worlds use, so Task 4's tests, written before it, are run again after it.

- [ ] **Step 5:** Run; fail. Change the data. Gates, and the bench only if the user said yes when asked (execution file, section 4, B3); `metals_report` in the report, with units dug per continent before and after. Commit.

### Task 3: Pre-emption and the mint's purchases

> **[User 12-14]** Package B2 builds Tasks 0, 1, 3 and 3A as one commit.

**Goal:** Bring the metal of the mines into the nations' bullion: the crown takes first at a fixed price, and a mint that is short buys on the market. Done when a nation under its bullion target takes its mines' metal at the pre-emption price before it is stored or sold, a nation without mines buys on its capital's market up to its bid, a nation at its target buys only cheap metal from its excess, every grade is paid and booked by its fine content, and the metal identity holds with all of it.

Spec: U2a, P1–P3, P2a, P3a, Y2, Y4. (P3b is switched on by Plan 4c; P4 and P5 are 4b's.)

**Files:**
- Create: `economy/metal_purchases.rs`
- Modify: `economy/coinage.rs`, `economy/coinage_system.rs` (the gain), `economy/metals_math.rs`, `agents/production/job.rs`, `agents/production/job/output.rs`, `agents/defense.rs`, `engine/fes-data` (grade factors as permille), system registration, `stats/journal.rs` (one transfer kind), `tests/common/coinage.rs`
- Test: `tests/metals_math.rs`, `tests/metals_purchases.rs`

**Interfaces:**
- Consumes: `Coinage::bullion_value`, `coinage_split::bullion_target` (4b); the wallet target and `state_excess` (4a).
- Produces:

```rust
// metals_math.rs
pub fn unit_par(par: i64, grade: i64) -> i64;                      // U2a: par × grade / 1000
pub fn fine_mils(units: i64, grade: i64) -> i64;                   // U2a: units × grade, in thousandths of a fine unit
pub fn preempt_price(par: i64, grade: i64, preempt: i64) -> i64;   // P1: par × grade × preempt / 1_000_000
/// P1, P2. min(offered, gap_value / par, spendable / price), not below 0. `par` is the unit's par.
pub fn preempt_units(offered: i64, price: i64, gap_value: i64, par: i64, spendable: i64) -> i64;
/// P3, P3a. 0 when price > cap; else min(available, gap_value / par, spendable / price). `par` is the unit's par.
pub fn bid_units(available: i64, price: i64, cap: i64, gap_value: i64, par: i64, spendable: i64) -> i64;

// metal_purchases.rs
pub fn purchases_suspended(world: &WorldState, nation: usize) -> bool;   // P3b. Always false in this plan; Plan 4c makes it true during an emergency.
/// What each nation may still take by pre-emption this week. Set once before production; both columns fall as metal is taken.
pub struct PreemptBudget { pub gap_value: Vec<i64>, pub spendable: Vec<i64> }
pub fn preempt_budget(world: &WorldState, config: &SimulationConfig) -> PreemptBudget;   // zeros for a nation that is suspended
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preempted { pub nation: i32, pub facility: i32, pub item: i32, pub units: i64, pub coins: i64 }
/// After the job: the fine metal of every row into bullion with its cost (`add_fine`, MetalSource::Bought); spent_on_metal rises.
pub fn book_preempted(world: &mut WorldState, taken: &[Preempted]);
pub struct MintBidSystem;   // weekly, before the state's ordinary spending
```

- gap_value = bullion target − coin value of bullion, not below 0. Spendable for P1 and P3 = wallet − wallet target × `mint.wallet_floor_permille` / 1000, not below 0. For the standing bid (P3a) the gap is unlimited and spendable = `state_excess`, not below 0. Bullion is valued in whole units: `carry` is under one unit, is worth nothing in the gap or in any other value, and is never spent.
- The pre-emption step sits in the production job, in the step that builds a facility's outputs: after the weekly cap of Task 1 and before `plan_storage`. For each output of solith or argen, lowest grade first, `preempt_units` against the budget of the nation of the facility's node, with that grade's `unit_par` and `preempt_price`. The units stay in the list of outputs, marked as taken. In the same step the coins move from `bank_reserve[nation]` to the account that takes the facility's sales today, with a journal transfer of kind `MetalPurchase`, and a `Preempted` row is kept. The job already borrows `bank_reserve`, the owners' cash columns and the journal. A unit that is not paid in that step is not taken. The job's room check (`has_output_room`) runs before the recipe uses its inputs and today asks, for every cell a line could reach, for room for the line's upper bound. For a facility with an output of solith or argen it instead plans the week's batch as the job will finish it (the grade draw, the multipliers and Task 1's cap, by the function the job then uses, or the staged batch of a test), runs the pre-emption on that batch against one copy of the budget, lowest grade first as the real step does, adds up per cell what is left, and asks for room for that. The real step reuses this plan and its takings, so the check and the act cannot differ, and a grade is never counted against money a lower grade has already used. Where the base cannot know the batch before the inputs are used (Task 0 says whether a mine's or the works' grade depends on an input), the check takes each possible batch and asks for the largest need of each cell. So a mine whose market is full still produces what the crown takes, and a cell the week's batch does not reach needs no room. What the crown does not take is put through `plan_storage` once, on the facility's one store load, and only what that plan would consign is asked of the cells: two units left over do not each count the same free slot. The mines' batch is known before the inputs are used, since their recipes have aids only (`recipes.csv` 1012–1029 in both data sets); the works is checked in its own task. Where a batch is not known, each possible batch is planned whole, with its own copy of the budget and its own storage plan, and the check asks of each cell the largest consignment among them. That is the safe side and can refuse a week the batch that then falls would have fitted (a gap worth 100 and 80 coins: a mid unit would be taken whole, a possible high unit needs one slot, and a full high cell stops the week). So the promise that a cell the batch does not reach needs no room holds for a known batch only. The real step pays for the batch that fell and for no other. Storage is the player's only: the job stores for a facility of the player and for no other (`production/job.rs` 376, 613), and the check keeps that. For any other owner the storage plan is empty, so all that the crown does not take must find room in the cells.
- Units taken stay in the batch: `Output` gets a `taken` count beside `stored`, so a batch's gross output is one number. From that gross output, once, before storage and pre-emption split it: the wage on output and the payroll (taken units count as handed, exactly as if they had been sent to market), Task 1's `record_dug`, and Task 4's `dug` and `made`. `emit_costed` spreads the batch's cost over every unit, taken ones included; the cost of the taken units is booked against the sale to the crown, which is the facility's revenue at the pre-emption price, also in a week when the whole batch is taken. Taken units carry no haul and take no market room. "Handed" is taken + sent, never stored, in both places that use it: the job's own payroll and the upkeep system's wage estimate (`wages_due` in `production/upkeep.rs`). With capacity 50, a base wage of 100, 30 units stored, 10 taken and 10 sent, the fixed wage is 100 × 20 / 50 = 40 in both.
- Facilities are handled in index order, so the budget is used in the same order on every run. If the job runs facilities in parallel, the taking is a sequential pass over the planned outputs before storage; the report says where it sits.
- Nothing is taken where the node has no nation, or when `purchases_suspended`. What is not taken goes on as today (P2a). `purchases_suspended` is read as the week begins: a change made later in that week (Plan 4c draws an emergency in the Finance phase, after production) holds from the next week's production on. The week's value is read once, before production, into `PreemptBudget` and into a per-week flag; the mint's bids and the crown's purchases of pieces later in the week read that flag, never the live state.
- `MintBidSystem`, per nation that is not suspended, on the market of its capital. Under target (P3): it buys lots of solith and argen of any grade whose price is at or under `unit_par` × `mint.market_bid_permille` / 1000, the lot with the lowest price ÷ unit par first, and pays the market's price to the lot's owner. At or over target (P3a): it buys lots whose price is at or under their `preempt_price` and pays the pre-emption price, from its excess. It never buys a lot the nation itself owns. Every purchase goes through `add_fine` with the coins paid. It quotes only lots whose owner it can pay, and it books what the wallet really paid, the market's charges and taxes included, in `cost` and `spent_on_metal`. In this task it quotes with `quote_owned_where`; Task 3A moves it to `quote_open_where`, by which it can buy a noble's lot and never the nation's own.
- Cost and gain (Y2): at world start `cost` is the par value of the start bullion. 4b's minting function calls `take_cost` for the units it strikes and adds coins minted − that cost to `mint_gain[nation]`. `spent_on_metal` and `mint_gain` are set to 0 at each new year after the views have read them. `take_cost` reads the fine thousandths held before the units leave, carry included, so metal bought in fractions keeps its cost: 3 low solith bought at 48 each are 1,800 thousandths at a cost of 144; striking 1 unit takes 80 of it and leaves 64 with the carry of 800.
- The defence purchase skips every item of `solith`, `argen`, `solith_jewellery` and `argen_plate`.
- `Coinage` gets its section version 2 here. `add_bullion` becomes `add_fine`; `received` splits into `bought` and `melted`. 4b's `assert_metal_identity` is rewritten in place to the formula of Shared names. These 4b tests are rewritten in the same commit and listed in the report: `every_nation_starts_with_its_bullion_target` (bought and melted 0), `added_bullion_is_minted_at_the_next_mint` (`add_fine(n, SOLITH, 10_000, 0, MetalSource::Bought)`, bought == 10,000), `no_metal_is_dug_as_a_number` (it now asserts that bullion rises only by what `bought` and `melted` record, which is the identity, since mines feed the reserve from here on), and every test that set `received`.

- [ ] **Step 1: Write the failing pure tests** (added to `tests/metals_math.rs`)

```rust
#[test] fn a_units_par_follows_its_grade() { assert_eq!(unit_par(100, 1000), 100); assert_eq!(unit_par(100, 1800), 180); assert_eq!(unit_par(80, 600), 48); assert_eq!(fine_mils(3, 1800), 5400); }
#[test] fn pre_emption_price_is_four_fifths_of_the_units_par() {
    assert_eq!(preempt_price(100, 1000, 800), 80); assert_eq!(preempt_price(80, 1000, 800), 64);
    assert_eq!(preempt_price(100, 1800, 800), 144); assert_eq!(preempt_price(80, 600, 800), 38);
}
#[test] fn crown_takes_what_it_needs_and_can_pay() {
    assert_eq!(preempt_units(40, 80, 3000, 100, 10_000), 30);   // the gap binds
    assert_eq!(preempt_units(40, 80, 3000, 100, 800), 10);      // the wallet binds
    assert_eq!(preempt_units(5, 80, 3000, 100, 10_000), 5);     // the offer binds
    assert_eq!(preempt_units(40, 144, 3000, 180, 10_000), 16);  // high grade: fewer units fill the gap
    assert_eq!(preempt_units(40, 80, 0, 100, 10_000), 0);
    assert_eq!(preempt_units(40, 80, 3000, 100, 0), 0);
}
#[test] fn bid_examples() {
    assert_eq!(bid_units(50, 90, 95, 2000, 100, 900), 10);
    assert_eq!(bid_units(50, 90, 95, 2000, 100, 100_000), 20);
    assert_eq!(bid_units(3, 90, 95, 2000, 100, 100_000), 3);
    assert_eq!(bid_units(50, 96, 95, 2000, 100, 100_000), 0);
    assert_eq!(bid_units(50, 80, 80, i64::MAX, 100, 1000), 12);   // the standing bid pays its posted 80
}
```

- [ ] **Step 2:** Run; fail. Implement; pass.
- [ ] **Step 3: Write the failing world tests** (`tests/metals_purchases.rs`)

```rust
// A week's output named by grade is staged with `stage_output`. Market charges and taxes are 0 in these fixtures unless a test names them.
#[test] fn crown_takes_metal_at_the_pre_emption_price()        // nation under target, a mine's week of 40 mid solith: bullion + taken, wallet − taken × 80, the mine's owner + taken × 80, bought + taken × 1,000
#[test] fn high_grade_ore_is_paid_and_booked_by_its_fine_content()   // 10 units of high-grade solith taken: the owner + 10 × 144, bought + 18,000, bullion + 18
#[test] fn low_grade_is_taken_before_high()                    // a week of 30 mid and 10 high, a gap worth 20 mid units: 20 mid taken, no high
#[test] fn pre_empted_units_are_paid_counted_and_not_delivered()   // output == taken + stored + consigned; the quota's dug counts all of it; the owner's receipt equals the journal transfers of kind MetalPurchase; the wage on output equals that of the same week with pre-emption off; no haul on what was taken; the cost of goods sold covers the taken units, also in a week when all 40 are taken
#[test] fn crown_takes_a_whole_week_when_the_market_is_full()   // the cell's consign room 0, staged output of 40 mid solith, a budget for all 40: the mine produces, 40 taken, 0 sent; with a budget for 10 and room 0 the week is not produced, as today (30 would need room); with a budget for 10 and room 30 it is produced, 10 taken and 30 sent; the mine's store takes nothing in any of the three (storage room 0)
#[test] fn room_check_spends_one_budget_across_grades()         // staged 1 mid and 1 high solith, a gap worth 180 and 144 to spend: the mid unit is taken (a gap of 80 and 64 coins are left), the high unit is not; with room 0 in the high cell the week is not produced, with room 1 it is, and the wallet pays 80; the store takes nothing (storage room 0)
#[test] fn room_is_asked_only_where_the_batch_lands()           // a pinned mine's 50 mid solith, a gap worth 5,000 and 4,000 to spend, the mid cell and the high cell both full: the mine produces and all 50 are taken
#[test] fn room_check_plans_storage_once()                     // the player's mine, 1 mid and 1 high solith left untaken, one free slot in its store, both cells full: the week is not produced (two separate checks would each have found the slot); with two free slots it is produced and both are stored; an NPC mine with 1 unit left untaken, market room 0 and the same free slot is not produced
#[test] fn possible_batches_are_each_planned_whole()            // a facility whose batch is staged as unknown, 1 mid or 1 high solith, a gap worth 100 and 80 coins, storage room 0, the high cell full: the week is not produced; with room 1 in the high cell it is, and only the batch that fell is paid for
#[test] fn fixed_wage_counts_taken_and_sent_units()             // capacity 50, base wage 100, the player's mine storing 30 of 50, 10 taken, 10 sent: the fixed wage is 40 in the job's payroll and in the upkeep estimate; with pre-emption off and the same 30 stored it is also 40
#[test] fn released_metal_reaches_the_market()                 // 40 − taken is consigned or stored as before
#[test] fn nation_at_its_target_takes_nothing_by_pre_emption() // all 40 go to the market
#[test] fn nation_at_the_wallet_floor_takes_nothing()          // wallet == wallet target × 500‰: nothing taken, nothing bid; the wallet is not lowered by any metal purchase
#[test] fn pre_emption_is_paid_before_ordinary_state_spending() // wallet over the floor by the price of 10 units: 10 taken, and the week's ordinary spending starts from what is left
#[test] fn players_stored_output_is_pre_empted_first()         // the player's mine set to store: the store gets output − taken, the player is paid taken × 80
#[test] fn nation_without_mines_buys_on_its_capitals_market()  // argen lots at 70 on the capital's market, nation under target: bullion rises, the lots' owners are paid 70 a unit
#[test] fn mint_pays_no_more_than_its_bid()                    // mid solith at 96: nothing bought; at 95: bought; high solith at 171: bought, at 172: not
#[test] fn standing_bid_pays_the_posted_price_from_excess_only() // nation at target, excess 1,000: solith lots priced 75 → 12 units at 80 each; priced 85 → none; with excess 0 → none
#[test] fn mint_does_not_buy_its_own_lots()
#[test] fn defence_purchase_never_buys_metal_or_pieces()       // a year of defence buying: no solith, argen, jewellery or plate in what it took
#[test] fn gain_is_booked_when_the_metal_is_struck()           // bullion and cost 0 in set-up, 10 solith bought at 80 in year 1: spent_on_metal 800 and mint_gain 0 that year; the next mint strikes 1,000 coins: mint_gain 200, spent_on_metal 0
#[test] fn cost_follows_metal_at_its_average()                 // 10 bought at 80 and 10 at 90, 5 struck: 425 of cost leaves, mint_gain 75
#[test] fn cost_stays_with_a_fraction()                        // 3 low solith bought at 48 each: bullion 1, carry 800, cost 144; 1 unit struck: 80 of cost leaves, 64 stays, mint_gain 20
#[test] fn start_bullion_shows_no_gain()                       // year 1 with defaults and purchases off: mint_gain == 0 for every nation
#[test] fn payments_match_the_journal()                        // per nation and year: spent_on_metal == Σ journal transfers of kind MetalPurchase out of its wallet
#[test] fn metal_identity_holds_with_purchases()               // 30 years, seeds 1..=3: assert_metal_identity each new year   // [User 12-14] not a test of its own: an assertion of the long file (execution file, section 3)
#[test] fn supply_stays_on_or_under_the_path_with_mines()      // 30 years, seeds 1..=3: 4b's assert_on_or_under_path each turn   // [User 12-14] not a test of its own: an assertion of the long file (execution file, section 3)
#[test] fn metal_purchases_conserve_coins_and_are_saved()      // assert_conserved each turn for 5 years; assert_saved_and_loaded
```

- [ ] **Step 4:** Run; fail. Implement the columns, the step in the job, the system, the gain in the minting function and the defence skip; rewrite the 4b tests named above.
- [ ] **Step 5:** Gates and bench. `metals_report` in the report: per continent the supply against the path, per nation metal pre-empted and bought by grade. Commit.
- [ ] **Step 6 [User 12-20]:** G5a. `crown_shares` splits what each nation wants of coin metal this week over its mines, in proportion to their weekly allowances. `open_metal_week` freezes the shares in `MetalWeek`, beside the budget, before the job plans in parallel; they are not saved. `planned_output` adds a mine's share to the market's plan, at most its capacity and its allowance; the player's mine plans as before. Tests first; `metals_report` before and after. Commit.

### Task 3A: Lots of nobles and nations, and a nation's offer of bullion

**Goal:** Let a noble and a nation sell on a market, and let a nation put bullion up for sale without the mint using it meanwhile. Done when both can own a lot and are paid when it is bought, a nation's offered bullion is set apart, a sale is settled once however it is filled, and all of it survives a save.

Spec: W6, Y4, C1. Plan 4c's emergency (X3a) is the only caller of the offer in the shipped game; this task builds and tests the interface.

**Files:**
- Modify: `economy/markets/lots.rs` and whatever pays a lot's owner, `economy/coinage.rs`, `economy/metal_purchases.rs`, save validation of the market section
- Test: `tests/metals_lots.rs`

**Interfaces:**
- Produces:

```rust
// economy/markets/lots.rs — owner_key and decode_owner gain tag 5 for Account::Noble and tag 6 for Account::BankReserve (the sovereign owners); commissions.rs and storage.rs read the same pair; lots/pledges.rs and lots/reservations.rs keep tags 0–4 and refuse the rest, also on load; the market section gets a new version. `LotBook::deposit` and the consign calls refuse a sovereign owner: its lots enter only through `consign_sovereign`. Both stand on one private checked insertion, so no caller reaches the book past them, and a refused call changes no reserve. `consign_agency` and the signing of an agency contract refuse a sovereign owner, and `agency::validate_shelf` refuses one on load. The custodian of an agency contract is held to the same rule as the consignor: `agency.rs` 116 asks `lot_owner_currency` of the custodian too, and the resolver now answers for a noble and a nation, so signing, `consign_agency` and load each refuse a sovereign account in either role by name
/// True for Account::Noble and Account::BankReserve. Every purchase form leaves such lots out: `quote`, `quote_before`, `quote_owned`, `quote_owned_where`, `quote_shelf`, `take_purchase`, `units`, `owned_units`, `units_before`, `eligible_owned_units`. `units_before` gets the test in its own filter. `units` takes its fast path (physical units less holds) only for a cell with no sovereign lot: the book keeps `sovereign_cells` as it keeps `agency_cells`. `select` and `units_where` are not changed for this, so `owned_by` and `withdraw_owned*` still reach the owner's lots. Order of sale [User 12-13f]: `select` walks the households' and the sovereign owners' lots first, in arrival order, then the others in arrival order. `sovereign_cells` is marked after an insertion succeeded, cleared when the cell's last sovereign lot leaves, derived again when the book is read, and travels with the book in a preview.
pub fn is_sovereign(owner: Account) -> bool;
pub fn quote_open_where(&self, cell: usize, buyer: Account, units: i32, eligible: impl Fn(Account) -> bool) -> Vec<LotFill>;   // as quote_owned_where with sovereign lots included; open_units_where(cell, buyer, eligible) is its count. `eligible` admits a sovereign owner only when the caller holds that owner's cash slot
pub(crate) fn quote_open_shelf(&self, cell: usize, buyer: Account, units: i32, eligible: impl Fn(&LotFill) -> bool) -> Vec<LotFill>;   // as quote_shelf (agency stock and open exchange pairs), with sovereign lots included when `eligible` admits them; the count that sizes it uses the same test; the order is that of `select`: households' and sovereign lots first, then the others, each in arrival order
// LotBook, for a job that holds the book detached: quote_open_before(cell, buyer, units, cutoff, eligible) and open_units_before(cell, cutoff, eligible), as quote_before and units_before with the same arrival cutoff
/// The one way a sovereign lot enters a market. `sovereign_seat` must answer for the owner and the cell's market must lie in that continent; a nation's lot of raw solith or argen must also be of the mid grade and lie on the nation's own capital's market. Then it deposits. False, with nothing changed, otherwise.
pub fn consign_sovereign(ctx: &mut SimContext, cell: usize, owner: Account, units: i32, intake_price: i32) -> bool;
/// One row for each sale of a sovereign lot, written inside `LotBook::consume`, which every purchase passes (a withdrawal removes lots without it). Kept in the lot book in order of sale and written with the market section; a row holds the units of one fill, so one fill of 4 units is one row. Removed only by `settle_sovereign_sales`.
pub struct SovereignFill { pub owner: Account, pub cell: u32, pub units: i32 }
// sovereign_seat(world, nodes, owner) -> Option<(node, continent)>: a noble's seat is its city, a nation's its capital; None for an id outside its table. `lot_owner_currency` answers from it for the two owners, and admission (`consign_sovereign`), the refresh of foreign sales (`pricing/foreign.rs` `pair` 228), pricing and the check on load all ask this one function, so a lot that was admitted is domestic on its market and loads again
// metal_purchases.rs
/// Puts up to `units` of the nation's bullion on its capital's market as mid-grade lots owned by Account::BankReserve(nation) (`Coinage::offer_bullion`). Returns the units offered: less when bullion or the market's room is short.
pub fn offer_bullion_lots(ctx: &mut SimContext, nation: usize, metal: usize, units: i64) -> i64;   // settles the queue first; the lots enter by `consign_sovereign`. It returns what the market really accepted; what it refused stays in `bullion`
/// Runs `settle_sovereign_sales` first, then takes the nation's unsold lots of solith and argen back and passes the count the market really returned to `withdraw_offer`. Returns the units.
pub fn withdraw_bullion_lots(ctx: &mut SimContext, nation: usize) -> i64;
/// Empties the queue of sovereign fills, each row once and in order. A row of a nation's raw metal: `Coinage::settle_offer` (offered − units, sold + units, the cost leaves by `take_cost`), also when the seller received 0 coins. Any other row needs no counter. It moves no coins: the sale was paid where it was consumed. Runs as the last system of the Markets phase, as the last system of the Cleanup phase, and at the start of every function that moves bullion or an offer (an offer, a withdrawal, the mint's strike, a recoinage, a purchase into bullion). A read does not run it.
pub fn settle_sovereign_sales(ctx: &mut SimContext);
/// Called where a nation's wallet is credited for a lot it sold, with the coins it really received after the market's charges and taxes: `sale_proceeds` + coins. A statistic; no rule reads it.
pub fn nation_sale_paid(world: &mut WorldState, nation: usize, coins: i64);
```

- A noble's lot is paid into the noble's purse, a nation's into its wallet, with the charges, the taxes and the commission a household's lot bears on the same route, the commission's carried remainder included (`markets/commissions.rs` keys it by market and owner; an ordinary seller's carry is untouched). Both sell only on a market of their own continent. The lot book's `deposit` has no geography, so it refuses a sovereign owner outright and `consign_sovereign` is the only door: it checks the owner and the market's continent before it deposits. The seller's currency is therefore always the market's, and no exchange is needed on either side.
- **[User 12-13d]** Who buys a sovereign lot, and how each route asks. Households: `pricing/reprice.rs` buys and `agents/purses_systems.rs` pays in the same system. Where the cell has agency stock or an exchange pair is open the route quotes the shelf (`quote_shelf`); there it uses `quote_open_shelf`, which keeps the ordinary and foreign lots it selects today and adds a sovereign lot only when the seller's currency is the market's, and the same test counts the offer (`domestic_offer` and `quote_stock` in `pricing/consumption.rs` and `pricing/foreign.rs`); elsewhere it uses `quote_open_where`. A facility buying its inputs (`agents/production/job.rs`): `eligible_owner` and the payment gain the two owners, and the job borrows the nobles' purses beside the `bank_reserve` it already holds. The aggregated merchants (`agents/merchants/flow_requests.rs` and `flow_job.rs`): the domestic flow holds the lot book detached, so it asks by `quote_open_before` and `open_units_before` with its arrival cutoff, and a lot that arrived in this pass is still not resold in it; its `unreachable!` arm becomes a paid arm that credits the nobles' purses, taken with the other cash columns, and the national reserve the flow already holds detached, never a second copy; what each nation received is passed to `nation_sale_paid` once, when the balances are put back. The player's own market purchase (`commands/trade.rs`): the order carries a flag that `clear_market_order` passes on, and both the check and the execution admit a sovereign lot only for a direct order paid in the market's currency. And this plan's buyers: the mint, a noble and the crown, none of which buys its own lot. No other route asks: defence buying, contracts, standing orders and their holds, ventures, and the detailed merchants' purchases, carriage and vehicle replacement (`merchants/job_search.rs`, `job_freight/replacement.rs`, which read the lot book directly) keep their forms and so never see these lots, in a cell of mixed stock as in one of sovereign stock only. Contract selection and venture ranking pick a cell by a filtered count. Task 0's list of callers is the check. One test serves the count and the purchase on the shelf: `owner != buyer && listed_at(lot) && route_eligible(lot) && (!is_sovereign(owner) || (allowed_buyer && seller_currency == market_currency))`. A lot in agency is listed only under an open contract and at a converted price at or above its floor, as today (99 against a floor of 100 is not listed, 100 is); an ordinary household seller need not be of the market's currency. The flow's count before the carrier is known (`flow_job.rs` 435, 500) is an upper bound; the quantity is taken again once the buyer is known (`move_owned` 532). The job's 500 and 508 and `flow_requests.rs` 147 and 160 change quote and count together, since 302–304 assert that they agree. Imports (`flow_job/imports.rs`) keep the closed forms.
- A route that asks for sovereign lots settles its quote in two passes. First, with nothing changed: for every fill the payee's currency, its cash slot, the charges and what the buyer can afford; a fill that fails is left out and the quote is taken again without that owner. Only then the lots are consumed and the coins move. A buyer never consumes a lot it then cannot pay.
- A sovereign lot cannot be pledged, held for a standing order or put in storage: `lots/pledges.rs`, `lots/reservations.rs` and `storage.rs` refuse it, and a save that holds such a pledge, hold or stored row is refused on load. On load the market also checks, for each sovereign lot, that the owner's id is in its table, that the market is in the owner's continent, and that a nation's lot of raw metal is of the mid grade. If Task 0 finds a decay or spoiling that can reach a lot on offer, lots of treasure items are left out of it. No sovereign lot bears spoilage: the other owners of the cell bear the whole loss. [Builder, accepted by the Planner 12-20] A request or a forecast is sized by `post::fillable_units`: the closed count plus the sovereign lots that pass the continent test of `flow_requests`, the route that fills it, so the shipped postings are unchanged. [Builder, accepted by the Planner 12-20] `validate_lot_owners` checks the lots, the stored rows, the holds, the pledges and the keys of the commission carry. The pledge candidates (`lots/pledges.rs`) leave a sovereign lot out before they value it, the storage charge skips a sovereign entry before it accrues, not only on load, and succession does not rewrite a sovereign owner's lots. A nation's raw-metal lot must also lie on its own capital's market, on load as at admission.
- Bullion on offer exists once, as the nation's lots. `Coinage::offered` mirrors them for the identity of Y4: within a turn it equals the units of raw solith and argen in lots owned by `Account::BankReserve(nation)` plus the units of such lots still in the queue of sovereign fills; between turns the queue is empty and it equals the lots. One sale runs (lots, queued, offered, sold) = (10, 0, 10, 0) → (4, 6, 10, 0) at the consumes → (4, 0, 4, 6) at the settling → (0, 0, 0, 6) with 4 back in bullion at a withdrawal. A save is taken between turns and is checked on load: `offered` must equal the nation's raw-metal lots. The market section carries the queue, so a step record taken inside a turn holds the rows and a replay that loads that section gets them back with the lots; a save file with a row in the queue is refused by `Simulation::load`, in every build. A preview restores the queue with the lot book on both of its paths. The physical balance (Y5) counts the lots and the buyers' stocks where they lie and never adds `offered` or the queue. A raw-metal lot of a nation is always bullion on offer: the crown's treasure is pieces only (Task 4). The set of foreign sales (`foreign_sales`) is derived and is not in the section (`lots.rs` 939 starts it empty). So after a replay step or a preview that loaded the market section, the currencies are refreshed, as a full load and the start of a turn do, before any local count is asked.
- V44 purchases (section 9 of the execution plan): a player's order takes its units at the order, pays at the close of the window and can be cancelled in between, and a save may hold one. For that order the sale happens at the close: the fill is queued in `settle_open`, not in `hold_owned`. Until then the units held by an open receipt still count as the nation's lots, in the `offered` mirror and in the check at load. `restore_held` marks the sovereign cells again, and the settle path quotes with the open form of a direct order.
- One fine unit of bullion is offered as one unit of the mid grade.
- The yearly mint and Plan 4c's recoinage read `bullion` only, so metal on offer cannot be struck.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn noble_and_nation_can_own_a_lot()                    // a deposit for Account::Noble and for Account::BankReserve succeeds; a negative id is still refused
#[test] fn owner_is_paid_on_every_route_that_asks()             // a noble's lot and a nation's lot, each bought by a household, a facility's input purchase, the aggregated merchants and the player, and the noble's lot by the mint (a mint is never offered a nation's lot: a nation sells on its own capital's market only, and the mint does not buy its own): the purse or the wallet rises by what a household seller would have received, one journal transfer each, in the market's currency, no panic. The noble's lot is a lot of raw metal put there by the fixture (pieces come in Task 4)
#[test] fn other_routes_never_see_a_sovereign_lot()            // a cell whose only stock is a noble's and a nation's lot: defence buying, a contract, a standing order, a venture, a detailed merchant's purchase and its vehicle replacement each find 0 units, take nothing and do not panic; `physical_units` still counts the stock and `owned_by` gives each owner its own. Then the same cell with 1 ordinary unit beside 1 sovereign unit at a price of 25: each of those routes sizes and buys exactly 1 and spends 25; with the ordinary unit alone `units` and `physical_units` are 1 and 1 on the fast path, with the sovereign unit beside it 1 and 2 off the fast path, and 1 and 1 on it again once the last sovereign unit has left; a partial removal, a reload and both preview restores keep 1 and 2 while the cell is mixed; an import at its cutoff counts 1 by `units_before` and takes 1
#[test] fn owner_sees_and_withdraws_what_buyers_cannot()        // 10 offered, 6 sold: `owned_by` 4 and `physical_units` 4, a closed quote and count 0, `withdraw_owned_with_basis` returns 4 and writes no row; an ordinary owner's held and agency stock are counted and withdrawn as before
#[test] fn sovereign_lots_sell_in_the_first_rank()              // a merchant's lot arrived first, then a nation's, then a household's, 1 unit each, a buyer that may buy all three: a demand of 1 takes the nation's, of 2 the nation's and the household's, of 3 the merchant's last; a route that does not ask takes the household's, then the merchant's   [User 12-13f]
#[test] fn household_buys_a_sovereign_lot_where_exchange_is_open()   // a cell with 1 sovereign unit of the market's own currency and 1 unit of a foreign merchant, the merchant's pair funded and a second, unrelated pair open: the household buys the sovereign unit first and the merchant's through exchange, and the count offered both; in a cell with 1 agency lot of a merchant consignor priced at its floor and 1 sovereign lot both are bought, the sovereign one first, each paid to its own seller; an agency lot priced under its floor is neither counted nor bought
#[test] fn aggregated_flow_buys_once_and_respects_its_cutoff()  // 10 offered, the domestic flow buys 4: lots 6, 4 units in the queue, the wallet up by the receipt once and `nation_sale_paid` called once; a sovereign lot that arrived during the pass is not bought in it
#[test] fn unpayable_fill_is_dropped_before_anything_moves()   // a quote of one payable lot and one whose owner's cash slot the job does not hold: only the first is bought; the second lot, its owner and every balance are unchanged
#[test] fn seller_bears_the_markets_charges()                  // 4 units at 25, a tax of 10 and a commission of 40‰ on the 90 left: the seller receives 87, the commission is 3 with 600 carried, `sale_proceeds` + 87; a fill whose net is 0 still moves title and retires its cost
#[test] fn title_is_booked_after_the_sale_is_paid()            // a household buys 4 of 10 offered units and then 2 more in the same pricing system: when that system returns the wallet is up by both payments, lots 4, 6 units in the queue, offered 10, sold 0; after the phase offered 4, sold 6 and the wallet unchanged by the settling; a withdrawal then returns 4
#[test] fn sovereign_lots_cannot_be_pledged_held_or_stored()   // a pledge, a standing order's hold, storage, a plain `deposit` and `consign_sovereign` on another continent's market: each refused; a save with such a pledge, hold or stored row, with a sovereign lot on a market outside its owner's continent, with an owner id out of range, or with a nation's raw lot of another grade is refused on load; a nation's high-grade raw unit on its own continent, and a mid unit on another nation's capital, are refused by `consign_sovereign` and on load alike; an agency contract for a sovereign owner is refused at signing and on load; a refused call leaves bullion, `offered` and the stock as they were; a merchant's contract that names a noble or a nation as custodian is refused at signing, at `consign_agency` and on load, tested apart from the sovereign consignor
#[test] fn partly_sold_lot_settles_once()                      // charges 0; 10 solith offered, 4 bought: offered 6, sold 4, sale_proceeds == 4 × price, cost down by 4/10 of it; the other 6 bought a week later: offered 0, sold 10, nothing counted twice
#[test] fn offered_bullion_cannot_be_struck()                  // all bullion offered before the new year: the mint strikes 0 for that nation; withdrawn afterwards: it is minted at the next mint
#[test] fn withdrawn_lots_return_to_bullion()                  // no buyer: after withdraw_bullion_lots bullion is what it was, offered 0, sold 0; 10 offered and 4 consumed but still in the queue: the 4 are settled first, 6 return
#[test] fn offer_is_capped_by_bullion_and_by_market_room()
#[test] fn sovereign_lots_are_saved_and_loaded()               // saved between turns before the fill, after a partial fill and after the withdrawal: each resumed run equals the unbroken one in lots, bullion, offered, sold, cost, carry, wallet, sale_proceeds and journal; a turn in which a Finance purchase (the mint buying a noble's lot) consumed a lot after the Markets phase still ends with an empty queue, and so does one with the player's order, which runs before Markets; a save file with a row in the queue is refused; a save whose `offered` differs from the nation's raw-metal lots is refused
#[test] fn step_records_and_previews_carry_the_queue()          // a turn recorded step by step in which a household buys 6 of 10 offered: the record after the pricing system holds lots 4 and 6 queued units and its hash is taken without a panic; replayed step by step, with the pricing system run and with its sections loaded instead, the turn ends with offered 4, sold 6 and an empty queue; a preview in which the player buys a sovereign lot leaves lots, queue, offered and sold as they were, on the cloning path and on the reloading path. No hash is compared with a stored one. The test is local to the crate and reads the fields before the resync, with the drain step run in both variants, so a missing drain shows as sold 0 and is not covered by the recorded section. In the same record a domestic sovereign unit beside a foreign merchant's unit gives a closed local count of 0 before the reload and after it, before the next turn
#[test] fn metal_identity_holds_with_offers()                  // assert_metal_identity (Y4) after each step of the tests above, and the nation's raw-metal lots counted directly: lots + queued units == offered. `fine_outside_coins` does not exist yet; Task 4 checks it against offers
#[test] fn nothing_is_offered_in_this_plan()                   // 30 years unscripted: offered == 0 and sold == 0 for every nation   // [User 12-14] not a test of its own: an assertion of the long file (execution file, section 3)
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report. Commit.

### Task 4: Treasure

**Goal:** Make raw metal, jewellery and plate a store of wealth: kept when bought, never worn, sold when money is short, and worth at least their metal to a mint. Done when what households buy of them goes into a stock, nobles and the crown buy pieces, households and nobles short of money offer treasure on the market, a mint buys and melts a piece priced at or under its bid for the metal in it, no smith or mint gives back more metal than went in, and the physical balance holds.

Spec: W1–W7, W2a, W4a, Y5.

**Files:**
- Create: `economy/treasure.rs`, `economy/treasure_demand.rs`, `economy/metal_flows.rs`
- Modify: `economy/metals_math.rs`, `economy/metal_purchases.rs` (pieces in the bid), `agents/production/job/output.rs` (the cap on a smith's multiplier; the cut in `split_outputs`), `agents/production/job.rs` (the fine metal a batch used, for the cut), `economy/pricing/reprice.rs`, `economy/pricing/consumption.rs`, `economy/household_cash.rs`, `agents/nobles.rs`, `engine/fes-data` (the tag), `data/fullscale/goods.csv`, `data/free/goods.csv`, `data/fullscale/recipes.csv`, `data/free/recipes.csv`, system registration, config files
- Test: `tests/metals_math.rs`, `tests/metals_treasure.rs`

**Interfaces:**
- Data. The tag `treasure` on `solith`, `argen`, `solith_jewellery` and `argen_plate`. The smiths' recipes take 2 units of metal a piece in every era and 1 argen a fitting (spec W4), in both data sets:

| Recipe | Metal today | Metal from now | Output (unchanged) |
|---|---|---|---|
| `goldsmith_e1` | 6 solith | 6 | 3 jewellery |
| `goldsmith_e2` | 6 | 10 | 5 |
| `goldsmith_e3` | 6 | 16 | 8 |
| `goldsmith_e4` | 6 | 24 | 12 |
| `silversmith_e1` | 8 argen | 8 | 4 plate |
| `silversmith_e2` | 8 | 15 | 6 plate, 3 fittings |
| `silversmith_e3` | 8 | 25 | 10 plate, 5 fittings |
| `silversmith_e4` | 8 | 40 | 16 plate, 8 fittings |

- The output column is the sum of a recipe's grade lines (the era-4 goldsmith: 5 low, 6 mid, 1 high). A line above the grade of the metal used comes out at that grade (`capped_output`): mid metal gives 5 low and 7 mid pieces, 20,000 thousandths from 24,000.
- Produces:

```rust
// fes-data: GoodTags::TREASURE, read from the tag `treasure`
// metals_math.rs
/// W4. Fine thousandths in one unit of an item: metal_in × grade / pieces_out. Raw metal: content_mils(1, 1, grade).
pub fn content_mils(metal_in: i64, pieces_out: i64, grade: i64) -> i64;
/// W4a. pieces × content × melt / 1000 over the whole batch, in thousandths.
pub fn melt_yield(pieces: i64, content: i64, melt: i64) -> i64;
/// W5. The most a mint pays for one piece: content × par × melt × bid / 1_000_000_000. Raw metal is bid for by Task 3's unit_par.
pub fn piece_bid(content: i64, par: i64, melt: i64, bid: i64) -> i64;

// treasure.rs
pub fn set_up_treasure(world: &mut WorldState);                                  // the tagged goods' items; a piece's content from its good's era-1 recipe and its grade; all stocks 0
pub fn keep(world: &mut WorldState, holder: Holder, item: i32, units: i64);      // W2
/// W6. Consigns the holder's treasure to the holder's market as lots owned by the holder's account: raw metal first, then plate, then jewellery, the lowest grade first within a good, until their value at the market's price covers `value_wanted`, the stock is empty or the market has no room. Returns the units offered. The crown holds and offers pieces only. The crown's market is its nation's capital.
pub fn offer(world: &mut WorldState, holder: Holder, value_wanted: i64) -> i64;
/// Takes the holder's unsold lots of treasure items back into its stock. Returns the units. Plan 4c uses it for the crown. For the crown these are lots of jewellery and plate; a nation's raw-metal lots are bullion on offer (Task 3A) and are not touched.
pub fn take_back(world: &mut WorldState, holder: Holder) -> i64;
/// W7. Σ over items of (stock + the holder's unsold lots) × the price on the holder's market. The crown's wealth counts pieces only.
pub fn wealth(world: &WorldState, holder: Holder) -> i64;
pub struct TreasureSystem;   // weekly: the sales of households and nobles (W6)
// treasure_demand.rs
pub fn noble_purchases(world: &mut WorldState, config: &SimulationConfig, noble: usize, outflow: i64);   // W2a
pub fn crown_purchases(world: &mut WorldState, config: &SimulationConfig, nation: usize);               // W2a
// metal_flows.rs
pub fn fine_outside_coins(world: &WorldState, metal: usize) -> i64;   // every unit of the metal and the content of every piece of jewellery and plate, counted once where it lies: market lots (a nation's bullion on offer is among them), stores, input stores, cargo, treasure stocks, bullion and carry; never `Coinage::offered`; thousandths. [Planner 12-20] Also every other place a unit can lie, from Task 0's list in `baseline.md`: the fills held by an open V44 receipt (consumed at the order, out of the book until the close), market storage rows and custody in transit
```

- Households: where the market serves a node's households, units of a treasure item go to `keep(Holder::Households(node), ..)` instead of being used up, raw solith and argen included. The node is the buyers' node, also when they are served from a market further up. The wish is computed as today; no term reads the stock.
- Nothing wears (spec W3). A stock falls only by `offer`.
- A noble's budget for the week is its outflow from the purse that week × `treasure.noble_permille` / 1000, paid from what the purse still holds; it buys whole pieces of jewellery and plate on its city's market, cheapest item first, and what is left of the budget is not carried. The crown's budget is `state_excess` × `treasure.crown_permille` / 1000, only while the nation's bullion is at or over its target and purchases are not suspended, on the capital's market. Neither buys raw metal as treasure. **[Planner 12-20]** `NobleState` keeps no outflow: a noble's outflow of a week is the journal's transfers out of `Account::Noble(node)` in that turn; last week's, which the sale rule reads, is kept in a saved column of `Treasure` (one per noble). A purchase of pieces by a noble or the crown is paid as a `TransferKind::Purchase`, not `MetalPurchase`, so `payments_match_the_journal` (Task 1) still holds.
- Sales: a node's households offer treasure worth their shortfall when their cash is under `bond_keep_weeks` of desired spending; a noble when the purse is under `treasure.noble_keep_weeks` × its outflow of last week, for that shortfall. What is offered leaves the stock and becomes a lot owned by the seller (Task 3A), who is paid when it is bought; an unsold lot stays the seller's and stays in the seller's wealth.
- The mint: after its metal purchases `MintBidSystem` buys lots of jewellery and plate on the capital's market. Under target it takes lots priced at or under `piece_bid` with `mint.market_bid_permille` and pays the market's price; at or over target it takes lots priced at or under `piece_bid` with `mint.preempt_permille` and pays the posted price (spec P3a, Task 3), from its excess. The metal they yield counts toward the gap. Bought pieces are melted at once: `add_fine(nation, metal, melt_yield(batch), coins paid, MetalSource::Melted)`, and `melt_loss` rises by the content less the yield. Raw metal a household or noble offers is bought by Task 3's rules at its full content. The coins paid for pieces are `MetalPurchase` transfers and count in `spent_on_metal`. It reaches lots through `quote_open_where`, as do `noble_purchases` and `crown_purchases`; a noble never buys its own lot and the crown never a lot of its nation.
- A smith's batch: for an output line of jewellery or plate the market's multiplier is capped at 1. Then, with every line finished as the job finishes it (Task 0's order, the grade cap included), the batch is cut to its metal, before storage, the wage on output, valuation and the spreading of cost. I = the fine thousandths of solith or argen the batch really used: units from the input store, from the facility's own lots and bought, each at its own grade. P = Σ pieces × content over the finished lines, each at its final grade. While P is above I, one piece is taken from a line that still has pieces and has the highest content, the last such line in output order on a tie. A line cut to 0 is dropped; its units are not given to another line. So `worked_in − pieces_out` is 0 or more for every batch, whatever throughput, modifiers and rounding did. **[User 12-13d]** Fittings are not cut and their metal is not followed: the argen of a fitting is nominal, so in a short week the plate may hold all the metal used and the fittings still come out. The cut itself is a pure function in `metals_math.rs`, `cut_to_metal(used: i64, lines: &mut [(i64 /*content*/, i64 /*pieces*/)])`, which the job calls with the finished lines. **[Planner 12-20]** The job calls it in `split_outputs` (`job/output.rs`), before `plan_seed`. `plan_outputs` knows only the lowest input grade, so I is passed from the input use in `job.rs` (`use_input`), where the grade mix consumed is known.
- `MetalFlows` is fed once per batch from its gross output, before pre-emption and storage split it (Task 3): `dug` from a mine's, `made` from the transmutation works'. `worked_in` is the solith and argen each recipe really used, each unit at its own grade; `pieces_out` the content of the jewellery and plate after the cut. `melt_loss` comes from the mint. `other_out` is booked once, when a unit is destroyed, on each path of Task 0's list, named in the report: a lost part of a shipment is not also counted as cargo. `start` is `fine_outside_coins` at world start.
- The player's metal and pieces are goods in the player's stores, as today.

- [ ] **Step 1: Write the failing pure tests** (added to `tests/metals_math.rs`)

```rust
#[test] fn a_piece_holds_two_units_at_the_mid_grade() {
    assert_eq!(content_mils(6, 3, 1000), 2000); assert_eq!(content_mils(8, 4, 1000), 2000);
    assert_eq!(content_mils(6, 3, 1800), 3600); assert_eq!(content_mils(8, 4, 600), 1200); assert_eq!(content_mils(1, 1, 1800), 1800);
}
#[test] fn melting_loses_a_tenth() {
    assert_eq!(melt_yield(10, 2000, 900), 18_000); assert_eq!(melt_yield(1, 2000, 900), 1800);
    assert_eq!(melt_yield(3, 2000, 900), 5400); assert_eq!(melt_yield(1, 3600, 900), 3240); assert_eq!(melt_yield(0, 2000, 900), 0);
}
#[test] fn melting_gives_back_less_than_the_smith_took() { assert!(melt_yield(12, 2000, 900) < 24 * 1000); assert!(melt_yield(16, 2000, 900) < 40 * 1000); }
#[test] fn a_piece_is_worth_its_metal_to_a_mint() {
    assert_eq!(piece_bid(2000, 100, 900, 800), 144);   // jewellery, standing bid
    assert_eq!(piece_bid(2000, 80, 900, 800), 115);    // plate, standing bid
    assert_eq!(piece_bid(2000, 80, 900, 950), 136);    // plate, a mint that is short
    assert_eq!(piece_bid(3600, 100, 900, 800), 259);   // high-grade jewellery, standing bid
}
```

- [ ] **Step 2:** Run; fail. Implement; pass.
- [ ] **Step 3: Write the failing world tests** (`tests/metals_treasure.rs`)

```rust
#[test] fn treasure_items_come_from_the_tag()                   // every grade of solith, argen, solith_jewellery and argen_plate; content 2,000 for a mid piece of jewellery or plate, 3,600 for a high one, 1,000 for a unit of mid raw metal
#[test] fn every_era_takes_the_metal_its_pieces_hold()          // both data sets: the table above, row by row; for every era metal in × 1,000 >= Σ pieces × 2,000
#[test] fn pieces_never_hold_more_metal_than_went_in()          // every era in turn; a smith fed mid, then low, then high metal, then one mix; inputs from the store, from its own lots and bought; throughput 1, 0.9 and 0.5; the market's multiplier 1 and 1.5; a detailed and an aggregated node: for every single batch worked_in − pieces_out >= 0. The rule holds for every mixture; the test runs these combinations
#[test] fn a_short_week_does_not_round_metal_into_being()       // era 1 at throughput 0.9 with low solith: 5 units go in (3,000 thousandths), the three lines round to 1 piece each (3,600); one piece is cut and 2 low pieces come out (2,400)
#[test] fn a_batch_can_be_cut_to_nothing()                     // the cut on its own: `cut_to_metal(600, [(3_600, 1)])` leaves 0 pieces and a working loss of 600; `cut_to_metal(600, [(3_600, 1), (1_200, 0)])` leaves both lines at 0, so no piece of another grade appears. Not staged in a world: `stage_output` leaves the recipe's inputs running, and an era-1 smith at throughput 1 uses 6 units
#[test] fn fittings_come_out_when_the_plate_took_all_the_metal()   // era 2 at throughput 0.5 with low argen: 8 units go in (4,800 thousandths); plate is cut from 2, 3 and 1 to 1, 2 and 1 (4,800) and the three lines of fittings come out as planned
#[test] fn melting_never_returns_more_than_the_smith_took()     // era 4, production pinned: 24 mid solith worked into 5 low and 7 mid pieces (20,000 thousandths), all bought and melted by a mint: bullion + 18, carry 0, melt_loss 2,000, under the 24 used; 12 mid pieces put on the market by the fixture instead: bullion + 21, carry 600
#[test] fn bought_pieces_are_kept_not_eaten()                   // a node's households are served 5 plate: stock + 5
#[test] fn raw_metal_bought_by_households_is_kept()             // served 4 solith: stock + 4, other_out unchanged; next week's wish is what it is in a run without the stock
#[test] fn offers_do_not_change_the_metal_outside_coins()       // fine_outside_coins before an offer of 10 units, after it, after a household bought 4 of them (4 in its stock, 6 in lots, the queued rows' units sum to 4), after the settling and after a withdrawal: the same number until a mint strikes; the count never adds `offered` or the queue
#[test] fn noble_and_crown_buy_sovereign_lots_but_not_their_own()   // a noble's lot of plate and the crown's lot of plate on the capital's market: the noble buys the crown's, the crown buys the noble's, each seller is paid once; a noble alone with its own lot buys nothing, and so the crown
#[test] fn piece_bought_up_the_chain_is_kept_by_the_buyers_node()   // a village served from its city's market: the village's stock rises, the city's does not
#[test] fn other_luxuries_are_still_used_up()                   // a luxury without the tag: no stock anywhere
#[test] fn the_wish_does_not_read_the_stock()                   // two worlds, stock 0 and stock 1,000 at one node: the same pending wish for plate after one week
#[test] fn noble_spends_a_tenth_of_its_outflow_on_pieces()      // outflow 1,000, plate at 100 on the city's market: 1 piece kept, purse − 100, the lot's owner + 100; no raw metal bought
#[test] fn crown_buys_pieces_only_at_its_bullion_target()       // under target: none; at target with excess 2,000 and plate at 100: 1 piece
#[test] fn treasure_does_not_wear()                             // a stock of 30 through 5 new years with no sale: 30
#[test] fn short_household_offers_treasure()                    // cash under the keep level by 500, stock 3 solith and 5 plate, both priced 100: 3 solith and 2 plate become lots of the node's households, who are paid when a buyer takes them
#[test] fn sale_is_capped_by_the_stock()                        // shortfall 5,000, stock 3: 3 offered, stock 0
#[test] fn wealth_counts_stock_and_unsold_lots_at_the_market_price()   // 10 plate at price 400: 4,000; 4 of them offered: 4,000; 3 of those sold: 2,800; the price moved to 300: 2,100
#[test] fn noble_short_of_money_offers_pieces()                 // the lots are the noble's (Task 3A) and the purse is paid
#[test] fn unsold_lots_can_be_taken_back()                      // 4 plate offered, 1 sold, take_back: stock + 3, no lot left, wealth unchanged by the call
#[test] fn crown_treasure_and_offered_bullion_do_not_overlap()  // a nation with 10 mid solith on offer and 4 plate in the crown's stock: the crown's wealth counts the plate only, take_back(Crown) leaves the solith lots, fine_outside_coins counts the 10 units once
#[test] fn lost_cargo_is_counted_once()                         // 10 high solith shipped, 2 lost on the way: other_out + 3,600; assert_physical_balance at a new year that falls while the rest is in transit
#[test] fn mint_buys_and_melts_a_cheap_piece()                  // nation at target with excess, plate priced 115 on the capital's market: bought at 115, bullion and carry + melt_yield, melted and melt_loss up; priced 116: not bought
#[test] fn short_mint_pays_more_for_a_piece()                   // nation under target: plate priced 136 is bought at 136, priced 137 is not
#[test] fn mint_takes_household_metal_at_its_full_content()     // a household's lot of 5 mid solith bought by the standing bid: bought + 5,000, melt_loss unchanged
#[test] fn players_pieces_stay_goods()                          // a player's purchase of plate lands in the player's store; no stock changes
#[test] fn treasure_is_saved_and_loaded_and_identities_hold()   // 10 years: assert_conserved every turn, assert_metal_identity and assert_physical_balance every new year, no stock below 0
```

- [ ] **Step 4:** Run; fail. Add the tag and the recipe rows to the data and `fes-data`, the components, the keeping hook, the two demands, the system, the pieces in the bid, the cap on the smith's multiplier and the counters.
- [ ] **Step 5:** Gates, and the bench only if the user said yes when asked (execution file, section 4, B3). `metals_report` in the report, as it prints today. **[Planner 12-20]** Its new columns (stocks by holder kind and metal per year, units offered and pieces melted, the physical balance per metal with every term, and what the dearer recipes did to the smiths' output and to the metals' prices) are added by package B4 (execution file, section 3 item 4 and section 4). Commit.

### Task 5: Alchemy

**Goal:** Give alchemy its old promise in era 4: metal made without a vein. Done when a transmutation works turns reagent and copper into solith from era 4, needs no mining right, has its metal pre-empted like a mine's, and the path still bounds the coin supply.

Spec: A1, A2.

**Files:**
- Modify: `data/fullscale/facilities.csv`, `data/fullscale/recipes.csv`, the same two files under `data/free`, the facility's text and icon keys wherever the reagent works has them: a name in each of the 20 files `web/src/data/name-data/*.ts` and an entry in `web/src/assets/manifest.json`. **[Planner 12-20]** Also `engine/fes-data/src/database.rs` (`check_exclusive_good`), `engine/fes-data/tests/catalogue.rs`, `web/tests/assets.test.ts`, `tests/common/metals.rs` (the era helper)
- Test: `tests/metals_alchemy.rs`; a failing `fes-data` test for the loader

**Interfaces:**
- Data: facility `transmutation_works`: Tertiary, core only, private, no terrain need, a recipe only in era 4. Recipe `transmutation_e4`: 40 `alchemic_reagent` and 10 `copper` give 40 `solith` (mid grade) a week at level 1; **[Planner 12-20]** no aid; labour as the reagent works of era 4; upkeep by its own tier (Tertiary). At base prices: output 40 × 100 = 4,000; inputs 40 × 66 + 10 × 68 = 3,320 and upkeep 50, under it; at the pre-emption price 40 × 80 = 3,200, a loss, which is what spec A1 wants. `every_facility_profits_at_base_prices` must pass.
- **[Planner 12-20]** The loader: `check_exclusive_good` in `fes-data/src/database.rs` refuses any facility that makes an exclusive good off its tag, and solith is exclusive to `sp_solith`. This task changes it to exempt a facility that is not Primary (spec A1: the works needs no vein), with a failing `fes-data` test first, and rewrites `specialty_raws_are_exclusive` (`catalogue.rs`) to the new rule: the mine is the one Primary maker on the tag.
- **[Planner 12-20]** Rule G5a does not apply to the works: it holds no mining right and has no allowance (spec A1).
- **[Planner 12-20]** What a new facility breaks, rewritten here: `facility_count_never_falls_with_the_era` (`catalogue.rs`, pins 81, becomes 82), the facility count of `web/tests/assets.test.ts`, a name in all 20 language files and a manifest entry. The icon is the reagent works' icon, a placeholder until the UI stage. So B3 runs the web gate (execution file, section 1).
- **[Planner 12-20]** Era. Shipped runs load era 1 and nothing advances the era; a facility of a later era is not loaded at all. The tests build an era-4 world with a helper this task adds to `tests/common/metals.rs`, `world_at_era(era, seed)`: `GameDatabase::load_at_era` and `SimulationBuilder::new`. Whether works stand at world start in a world that starts in era 4 is not decided and not needed now: shipped runs start in era 1.
- **[Planner 12-20]** A risk to test: `assert_eq!(paid, coins)` in `sell_to_crown` (`job/output.rs`) is safe for a mine; for a facility that has inputs, a pre-empted batch must still be paid in full (test `transmuted_solith_is_pre_empted`).
- NPC groups consider it wherever they consider other Tertiary facilities; no rule of its own.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn transmutation_recipe_is_in_the_data()            // inputs 40 alchemic_reagent + 10 copper, output 40 solith mid; eras 1 to 3 have no recipe
#[test] fn works_runs_only_from_era_4()                     // a world loaded with the era-3 data has no transmutation_works; in an era-4 world (world_at_era) with its inputs and production pinned: 40 a week
#[test] fn works_needs_no_mining_right()                    // allowed_this_week(works) is None; no row in MiningRights
#[test] fn transmuted_solith_is_pre_empted()                // era-4 world, nation under target: taken at 80 a unit before the rest reaches the market; the batch had inputs and is paid in full
#[test] fn transmuted_solith_is_counted_as_made()           // MetalFlows.made + 40,000 a week, dug unchanged; assert_physical_balance
#[test] fn path_bounds_coins_with_transmutation()           // era-4 world, 20 works in one nation with inputs supplied, 10 years: on or under the path every turn; assert_metal_identity every new year
```

- [ ] **Step 2:** Run; fail. Add the data rows and the loader change. Gates, and the bench only if the user said yes when asked (execution file, section 4, B3), and `cargo nextest run -p fes-data`. In the report the works' weekly profit at base prices (3,320 coins of inputs and 50 of upkeep for 3,200 at the pre-emption price and 4,000 at par) and, in an era-4 set-up, whether an NPC builds one within the run of that test or report; the shipped 30-year run loads era 1 and cannot show it. Commit.

### Task 6: Statistics and views

> **[User 12-14]** Package B4, with 4b Task 4 and Task 7.

**Goal:** Show where the metal goes: to the statistics office and to the screens. Done when one view carries every figure of spec section 6 and matches the state.

Spec: 6.

**Files:**
- Modify: `views.rs`, `views/publications.rs`, `stats/office.rs`, `examples/metals_report.rs`, `web/src/sim/types.ts`, `tests/web_fixtures.rs`
- Test: `tests/metals_views.rs`, extend `tests/serde_roundtrip.rs`

**Interfaces:**
- Produces:

```rust
pub struct MetalsView {
    pub nations: Vec<NationMetals>,
    pub continents: Vec<ContinentMetals>,
    pub treasure: Vec<TreasureTotal>,
    pub world: Vec<WorldMetal>,
}
pub struct NationMetals {       // arrays are [solith, argen]; flows are last year's and are fine thousandths, `sold` and `struck` included (the state's whole units × 1000, converted once when the view is built); the stocks `bullion` and `offered` are whole fine units; rights, quota and dug are physical units of any grade
    pub nation: i32, pub continent: i32,
    pub rights: [i32; 2], pub quota: [i64; 2], pub dug: [i64; 2], pub dug_fine: [i64; 2],   // dug_fine: the same output in fine thousandths
    pub preempted: [i64; 2], pub released: [i64; 2], pub bought: [i64; 2], pub melted: [i64; 2], pub sold: [i64; 2], pub struck: [i64; 2],
    pub opening: [i64; 2], pub bullion: [i64; 2], pub offered: [i64; 2], pub carry: [i64; 2], pub bullion_target: i64,   // opening: 1000 × (bullion + offered) + carry at the last new year, so that Y4 can be checked from one row
    pub spent_on_metal: i64, pub minted_coins: i64, pub mint_gain: i64,
}
pub struct ContinentMetals { pub continent: i32, pub price_sum: [i64; 2], pub price_weeks: [i32; 2], pub par: [i64; 2], pub brought_in: [i64; 2], pub taken_out: [i64; 2] }   // price_sum and price_weeks are summed over the capitals of the continent's nations, each metal on its own; a metal's average is price_sum / price_weeks and is shown as none when its price_weeks is 0
pub struct TreasureTotal { pub nation: i32, pub holder_kind: u8 /*0 households, 1 nobles, 2 crown*/, pub metal: u8, pub units: i64, pub fine: i64, pub wealth: i64 }
pub struct WorldMetal { pub metal: u8, pub start: i64, pub outside_coins: i64, pub dug: i64, pub made: i64, pub working_loss: i64, pub melt_loss: i64, pub other_out: i64, pub struck: i64 }   // cumulative since world start, fine thousandths: start + dug + made − working_loss − melt_loss − other_out − struck == outside_coins
```

- `preempted` and `bought` together are the year's rise of the `bought` counter of `Coinage`, split where they are counted: a unit is in one of the two, never in both. `mint_gain` is the counter of Task 3, not minted coins less the year's spending. `brought_in` and `taken_out` count fine thousandths of the metal that crossed the continent's border in a shipment during the year. A household stock is counted under the nation of its node; `nation` is −1 where the node has none. `wealth` counts unsold lots too.
- The view is served under the key `"metals"`. Web screens are not in this plan.

- [ ] **Step 1:** Failing tests: `view_matches_the_metals_state`, `flows_are_last_years`, `gain_is_reported_in_the_year_of_the_mint` (metal bought in one year and struck in the next: `spent_on_metal` in the first, `mint_gain` in the second), `treasure_totals_sum_the_stocks_by_nation_and_metal`, `nation_rows_balance` (the row's own fields satisfy Y4 for the year: opening + preempted + bought + melted − sold − struck == 1000 × (bullion + offered) + carry; with opening 0, 10 mid units pre-empted and 1 struck: 0 + 10,000 − 1,000 == 1000 × 9), `world_rows_balance` (the row's terms satisfy Y5), `view_round_trips_through_serde`. A mixed year, in thousandths: opening 1,250 (1 unit and a carry of 250), 10 mid units pre-empted, 1 low unit bought (600), 1 mid piece of jewellery melted at 900‰ (1,800), 5 offered of which 2 sold and 3 still listed, 4 struck: 1,250 + 10,000 + 600 + 1,800 − 2,000 − 4,000 == 7,650 == 1000 × (4 + 3) + 650.
- [ ] **Step 2–4:** Fail, implement, gates, report. Commit.

### Task 7: Measurement, tuning, fixtures, documents

> **[User 12-14]** Part of package B4. `metals_long.rs` is not created: its assertions are in `tests/money_long.rs`, and the two scripted cases of Step 1 go to `tests/metals_purchases.rs` and `tests/metals_treasure.rs`. The measurement and the user gate cover 4b as well. Steps 4, 6 and 7 are milestone M2.

**Goal:** Prove that the metal economy holds for 30 years and give the user the numbers the [Draft] values need. Done when the long test and the two scripted cases pass, the measurement report is with the user, approved values are applied, fixtures are re-recorded and the documents are updated.

Spec: 7.

**Files:**
- Create: `.superpowers/sdd/plan4m/measurement.md` (+ `.ko.md` for the user), `engine/fes-sim/tests/metals_long.rs`
- Modify: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, the GDD page of the goods catalogue, fixtures under `engine/fixtures`

- [ ] **Step 1:** `tests/metals_long.rs`: 30 years, seeds 1, 2, 3; every turn `assert_conserved`, 4b's `assert_ledger_matches_supply` and `assert_on_or_under_path`; every new year `assert_metal_identity`, `assert_physical_balance`, no treasure stock below 0, no right row for a facility that is gone. Two scripted cases:

```rust
#[test] fn metal_poor_nation_mints_from_bought_metal()   // a nation with no site, bullion 0, argen lots on its capital's market under its bid: it buys, and the next mint strikes coins for it
#[test] fn plate_goes_from_a_household_to_a_mint()        // a node's households hold plate and fall under the keep level: they offer it, the price set to 115 in set-up, a mint at target with excess buys and melts it
```

- [ ] **Step 2:** Run `metals_report`, 4b's `coinage_report` and 4a's `finance_report` on the three seeds. Write `measurement.md` beside the Task 0 baseline and 4b's measurement, as observations: per continent and year the coin supply against the path and the price level, with the first year a continent's prices fall for three years running; the metals' average prices against par; metal brought in and taken out by trade; per nation metal dug by grade, pre-empted, bought and struck, the mint's gain beside 4b's, the wallet and its excess; quotas and how often they moved; treasure by holder kind and metal and its growth by year, since nothing wears it; units offered and pieces melted; the smiths' output and the metal they used by era; the physical balance per metal; whether a transmutation works was built. End with a table of every [Draft] value of this plan and of 4b (k, the pars, the bullion target) and what the runs say about it.
- [ ] **Step 3: User gate.** The Planner takes the measurement to the user with any proposed change. If a continent's prices keep falling, more veins (spec G1) is the first remedy to propose. Apply only what the user approves; re-run Steps 1 and 2 after a change.
- [ ] **Step 4:** Re-record fixtures (`fes-golden record`); list every file and the reason.
- [ ] **Step 5:** Write the new decision (the number after 4b's; 4c's follows it) for the metals, with [Draft] on its numbers; amend 4b's decision (metal as a number, the deposits) and the catalogue decision on precious goods, their recipes and specialties; update `SYS_BANKING.md`, the data formats (three new sections, new section versions of coinage and of the market, the keys, the tag, the recipe rows, the facility and its recipe) and the CHANGELOG.
- [ ] **Step 6:** Full gates of agent rules section 4, Antigravity's pre-push review. The Planner writes `.superpowers/sdd/plan4m/review.md` against the spec.
- [ ] **Step 7:** Commit. Push only with the user's yes.
