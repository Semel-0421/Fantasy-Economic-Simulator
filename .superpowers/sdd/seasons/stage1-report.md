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

---

# Built

Commands run from `engine/`. For Tasks 1 and 2 "shown failing" was a compile failure (missing types and imports); Task 4's likewise (11 errors), and `the_old_decay_keys_are_rejected` was written with its implementation and not run red. No full suite, bench, golden or measurement run was made. No test run of the untouched base exists, except the three files named under Task 4.

## Task 1: data (`fa7a5e9`)

Built: `Climate`, `Hemisphere`; `harvest.csv`, `food_groups.csv`, `spoil_permille`, `seasons.*` keys, loaders and checks, both data sets; `engine/fes-data/tests/seasons_data.rs`.
- `cargo nextest run -p fes-data`: `92 tests run: 92 passed, 5 skipped`
- `cargo nextest run -p fes-sim --all-features -E 'test(/^(world_module|credibility_standard|private_banks_founding)::/)'`: `41 tests run: 41 passed, 2080 skipped`
- Departure: `config/parity.rs` is not changed.

## Task 2: calendar (`2827af4`)

Built: `seasons/{mod,calendar}.rs`; climate, hemisphere and calendar place per node.
- `cargo nextest run -p fes-sim --all-features -E 'test(/seasons::/) | test(/^world_module::/) | test(/world::/)'`: `29 tests run: 29 passed, 2111 skipped`
- Departures: `Calendar` holds an optional seed (`None` = no draws, tests only); `year_start` is an added public method; `climate_is_inherited` cannot use a city without a region, because `build_nodes` refuses one; added `a_continent_without_a_climate_is_named`.

## Task 4: spoilage by good

Built: `seasons/spoilage.rs` (arithmetic, shelf pass, system `seasons.store_spoilage`, the 50th system); the old decay, its two config keys and their readers are gone, and a config that still has a key is an error naming `goods.csv spoil_permille`; dealers' bids, sellers' plans, the opening's shelf return and the merchants' consignment for facilities expect the good's own loss; `DemandForecast.spoiled` (component version 2; version 1 loads as zero); `LossClass::StoreSpoilage` (4) and `CarryingLossCause::StoreSpoilage` (saved tag 4); one week of store for perishable inputs; the three town delivery paths tell the loss evidence that the goods are not the village's harvest.

Checks:
- `cargo nextest run -p fes-data`: `93 tests run: 93 passed, 5 skipped`
- `cargo nextest run -p fes-sim --lib --all-features`: `690 tests run: 690 passed, 16 skipped` (before the last two tests were added and one was widened)
- `cargo nextest run -p fes-sim --lib --all-features -E 'test(/seasons::|shelf_tests/)'` with those: `53 tests run: 53 passed, 655 skipped`
- The plan's Step 4 files and the neighbours changed here (15 files of `tests/`): `113 tests run: 113 passed, 1337 skipped`
- A wider set of 669 neighbouring integration tests ran once before the last fixes: 662 passed, 7 failed, in `preview_equals_applied` (6) and `trade_receipts` (1). Both files pass since. The set was not run again as a whole.
- Clippy (workspace, all targets, all features, `-D warnings`) and fmt clean.

Existing tests changed because the rule changed. Spoilage was 0 in both data sets until now; `merchant_facility_demand`, `metals_lots` and `preview_equals_applied` all passed on the commit before this task (`35 tests run: 35 passed`).

| Test | Change | Why |
|---|---|---|
| `input_store::world_starts_with_four_weeks` | renamed `.._of_what_keeps`; perishables expect 1 week | S3 |
| `preview_equals_applied` | the scene runs without spoilage | the dealer takes 8% a week off its bid for produce (price 6) and no longer bids |
| `metals_lots`, `metals_treasure`, `metals_views` (`common::sovereign_lots::capital`) | the scene runs without spoilage | they count sold units of produce |
| `merchant_facility_demand::with_a_dealer_there_..` | also counts what facilities buy from the dealer | the merchant now sells to the dealer what it consigned before. Probable cause: a week of grain's 1‰ makes consigning worth slightly less than the dealer's bid; not traced |
| `trade_receipts::no_demand_control_is_refused` | looks for any good without resale room, not good 4 | it named a chance state of seed 1 |
| the seven files the plan lists | the removed keys became `testing::stop_spoilage` or a set rate | the keys are gone |

**For the lead's eye:** the second row is a real effect, not only a fixture matter. Cheap perishables can lose their dealer in a village altogether. It follows from the approved rule and placeholder rates, so nothing was tuned.

Departures from the plan:
- `spoil_shelves(ctx, markets, lost)` instead of six separate arguments.
- No `InputStore::spoil`: the system calls the existing `take_with_basis`.
- The home-surplus cap (`agents/purses_systems.rs`) keeps its configured weeks; the plan does not name it.
- `agents/merchants/system.rs` (`fill_consign_rooms`) is a reader the plan did not list.
- Three of the plan's named cases are covered in a narrower form: the town delivery tests let households eat nothing (the plan: 60 of 100 eaten); the mixed-owner test with an agency lot has a pledged lot, not a reserved or a foreign-sale lot; `old_stock_in_a_store_spoils_every_week` is part of `what_a_facility_bought_this_week_does_not_spoil`.

Not checked: the whole default suite (waits for the lead's order), any effect on prices or supply over time, and the tests that compare `engine/fixtures/data/` (outside the default profile; expected to differ).

## Task 7: calendar and forecast views (`crop_view` waits for Task 3)

Built: `seasons/forecast.rs` (`forecast`, `ForecastRow`, `YieldBand`), `views/seasons.rs` (`calendar_view`, `forecast_view`), both in `js_safe_integers.rs::views_max`; the `Calendar` is now a service of the world module, built from the world's seed. Shown failing: unresolved imports.
- `cargo nextest run -p fes-sim --all-features -E 'test(/seasons::/) | test(/^(views_web|js_safe_integers|world_module|save_load_run|old_save)::/) | test(/world::/)'`: `70 tests run: 70 passed, 2094 skipped`
- Clippy (workspace, all targets, all features) and fmt clean. The ignored 30-year test was not run; `a_new_worlds_views_hold_only_js_safe_integers` checks a new world instead.
- Departures: the views take `&SimContext` as their neighbours do, not the simulation; the arithmetic is in `seasons/`, so its tests can reach the test calendar; two small public reads were added to `Calendar` (`goods`, `usual_start_week`).

**Q3 for the lead.** `calendar_view.weeks_to_start` counts to the real next start, this year's shift included, as `Calendar::weeks_to_next_start` does. `start_week` is the usual week. A reader can therefore take the shift from the two numbers before the forecast publishes it (G6: 8 weeks before). If that is not wanted, the row should count to the usual start until the forecast is open. Built as the plan's fields read; nothing else depends on it.
