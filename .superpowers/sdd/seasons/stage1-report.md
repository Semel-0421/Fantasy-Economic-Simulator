# Seasons stage 1: build report

Branch `claude/seasons-stage1-build`, cut from `origin/claude/plan4a-impl` at `742ff2f`, with the two documentation commits of `claude/seasons-stage1` picked on top (`4f3e3c9`, `54b06ef`).
Paths below are under `engine/fes-sim/src/` unless they start with `engine/` or `data/`. Anchors are read from code; nothing was run for Step 0.

## Open questions for the lead

**Q1. Tasks 3, 5 and 6 are marked "not buildable as written" by the plan itself** (plan lines 15 and 17; Task 6 also at line 477). The plan's order is: Tasks 1 and 2, a throwaway spike that answers K1 to K13, Task 4 and Task 7's calendar and forecast views, then *the Planner's rewrite* of Tasks 3, 5 and 6. The order to build all tasks of stage 1 does not say whether the spike and the rewrite have happened. No spike report and no rewrite is on `claude/seasons-stage1`, `claude/plan4a-impl` or in the decision log.
- What does not wait: Tasks 1, 2, 4, Task 7 without `crop_view`, the spike.
- What waits: Tasks 3, 5, 6, `crop_view`, Task 9.
- Proposal: this session builds the first group, runs the spike on a local branch (never pushed, as the plan says), and writes its answers here as proposed interfaces. The lead then confirms or changes them, and that confirmation is the rewrite.

**Q2. Task 9's run.** `three_years_of_seasons_hold_together` steps 156 turns after the prehistory on both data sets. Standing orders forbid measurement runs without the lead's word, so it is read as waiting for the lead's order, as the baseline does. The test and its counter can be written without it.

## Step 0a. Anchors

Same = the name exists and does what the task says. "Moved" gives the present place.

| Task | Anchor | Present place | Result |
|---|---|---|---|
| 1 | `MapNodeDef`, `MapDef::load`, `compute_hash` | `engine/fes-data/src/map.rs:10`, `:52`, `:71` | same; three literals: `map.rs:130`, `engine/fes-sim/tests/world_module.rs:181`, the definition |
| 1 | `grade_demand` | `engine/fes-data/src/database.rs:303` | same |
| 1 | database `content_hash` | `engine/fes-data/src/database.rs:153` | same |
| 1 | tag `preserved`, `is_preserved` | `engine/fes-data/src/goods_tags.rs:15`, `defs.rs:24`, `:49` | same; `pickles` alone has it |
| 1 | `drought`, `bumper_harvest` | `data/free/events.csv:3-4`, `data/fullscale/events.csv:2` | as the task says; no engine source names either key |
| 2 | `build_nodes` | `world/nodes.rs:274` | same |
| 3 | `run_facility`, `survey.rs::apply` | `agents/production/job.rs:339`, `job/survey.rs:303` | same; both zero `facility_handed[f]` (`job.rs:349`, `survey.rs:312`) |
| 3 | `week_with_room`, `has_output_room`, `outputs_fit` | `job.rs:401`, `:420`, `job/output.rs:134` | same |
| 3 | `make_goods`, `ProductionCost`, `allocate` | `job.rs:692`, `:194`, `:256` | same |
| 3 | `plan_seed`, `plan_storage`, `emit_costed`, `emit`, `consign_to_market` | `job/output.rs:381`, `:406`, `:431`, `:514`, `:581` | same |
| 3 | `wages_due`, `Upkeep::run`'s dividend buffer | `agents/production/upkeep.rs:43`, `:158` | same; the stock market package is joined, so the file is free to change |
| 3 | `seed`, `distribute_opening_stock`, `check_supply` | `agents/start/balances.rs:15`, `:80`, `:108` | same |
| 4 | the decay | `economy/pricing/reprice.rs` `Reprice::stepped`, `apply_step`; `pricing/decay.rs` | as revised 12-22 |
| 4 | `PricingSystem::execute`, `close_spoilage` | `economy/pricing/mod.rs` | same |
| 4 | `price_band` | `economy/markets.rs:415` | same |
| 4 | `MarketTerms::sales` | `agents/intermediation/agency/offer.rs:705` | same |
| 4 | `shelf_return` | `agents/seeding/opening/opportunities.rs:721-745` | same (decay read at 733, 736) |
| 4 | `spoil_with_owners`, `owned_units` | `economy/markets/lots.rs:692`, `:334` | same |
| 4 | `DemandForecast` | `agents/orders.rs:206`, version 1 | same |
| 4 | `measure_markets`' fold | `agents/demand_forecast.rs:286` | same |
| 4 | second writer of `produced` | `economy/metal_purchases.rs:305`, `:322`, `:435` | moved (was 296, 313, 426) |
| 4 | `record_carrying_loss`, `loss_table` | `agents/intermediation/tax_books/stock.rs:161`, `stats/office.rs:184` | same |
| 4 | `post_for_line`, `deliver_to_poster`, `land_flights`, `deliver_lot` | `agents/requests/post.rs:423` (target at 451), `requests/settle.rs:151`, `:231`, `merchants/job_requests.rs:371` | same |
| 4 | the home surplus path's `loss_evidence.consign` | `agents/purses_systems.rs:299` | same; the only caller today |
| 5 | `household_wish`, `household_wish_parallel` | `agents/merchants/needs.rs:178`, `:143` | same |
| 5 | `weekly_order` | `agents/demand_forecast.rs:605` **and `agents/demand_forecast/bid_pass.rs:644`** | a second one, see 0b |
| 6 | `PriceCell` arithmetic | `Reprice::stepped` | same; also reached from `reprice/step_survey.rs` |
| 6 | `plan_makers`, `agree_terms` (K12) | `agents/demand_forecast.rs:410`, `agents/contract_system.rs:640` | same |
| 8 | `fes-forecast` | not in the workspace | Task 8 stays out, as the plan says |
| 9 | `bid_for_inputs`, `buy_up_chain` | `job.rs:650`, `reprice.rs` | same |

## Step 0b. What the code joined since 12-22 changes

1. **Merchant facility demand: a new reader of the decay key (Task 4).** `agents/merchants/system.rs:542` (`fill_consign_rooms`) lowers what a unit consigned for a facility's lack is worth by a week of `market.decay_permille` for a raw good. It is on no list of the plan. It must read the good's own `spoil_permille`; it charges one week, without a cover, so nothing else in it changes.
2. **Merchant facility demand: the lack book (Tasks 3 and 4).** Facilities publish the inputs they could not buy (`production/job/lack.rs`, `FacilityDemand`). It is measured where inputs are bought, before growth or release, so a farm that grows instead of selling reports its lacks as today. A perishable input held for one week (`store_weeks`) is asked for in smaller lots; the lack is a week's and does not read the store target.
3. **A fifth reader of household demand (Task 5).** `agents/demand_forecast/bid_pass.rs:644` holds a `weekly_order` of its own for the dealers' forked pass. The plan names four live readers; this one must call the same allocation or a dealer's bid differs with the way the pass runs. Added to K8 and K10.
4. **State bonds C1b.** It adds `agents.debt_service` in the phase `Commands`, before the player's commands, so the list of systems has 49 entries. `seasons.store_spoilage` makes it 50, and the pinned list (`quarterly_facility_sales_registered`) is already out of the default profile. No task of stage 1 reads or writes a bond, the wallet or the privy purse.
5. **Statistics, read from `origin/claude/stats-history-build` (`b279f51`), not joined.**
   - *Idle reasons* (`stats/series/idle.rs`; `Outcome` 0 to 6). The job writes one outcome a week for each facility in both paths, and `made` in `make_goods`. A growing week must be `Ran` with `made` = the units grown: the farm worked. Task 3 does not ask for market room before growing, so `NoDemand` is then left to a plan of zero. A release is not a run: it must not touch the outcome or `made`, or the units count twice.
   - *Production classes* (`stats/production_accounts.rs`). Output is observed in `emit`, so it lands in the week of release (G3) with the price of that week. Inputs are observed when used, in the growing weeks. GDP by production of a farming region is therefore negative or low between harvests and high in the season. The class of the output does not change. This is what G3 orders; it is named so nobody reads it as a fault.
   - *Loss evidence.* The branch edits `stats/price_save.rs` and `stats/office.rs`, which Task 4 also edits (saved tag 4, a loss row): the join has two small conflicts to expect.
   - *Shared files at the join:* `production/job.rs`, `job/survey.rs` (Tasks 3 and 9), `tests/main.rs`, `tests/old_save.rs`.
6. **The unified stock market is joined,** so the plan's condition on `production/upkeep.rs` is met and Task 3 may edit it in place.

## Step 0c. The baseline re-measure (Task 0 Step 5)

**Waits for the lead's order.** It is a 156-turn run of both data sets with recording code that is thrown away.
- What the tasks need from it: only Task 9's limit (`longest_sold_out` at most 8 weeks) is compared with it, to tell a sell-out the seasons cause from one that was there before. The plan also wants the figures brought to the Planner before Task 1 if the base already exceeds 8.
- Tasks 1 to 7 take no value from it and can be built without it. Every value they use is a placeholder of the spec behind a named key: `households.fresh_premium_permille`, `seasons.harvest_year_lead_weeks`, `seasons.forecast_lead_weeks`, `seasons.drought_permille`, `seasons.bumper_permille`, `seasons.keep_spoil_permille`, `seasons.min_offer_weeks`, and the columns of `harvest.csv`, `food_groups.csv` and `goods.csv`.
- Without it, a failure of Task 9 cannot be laid to the seasons.
