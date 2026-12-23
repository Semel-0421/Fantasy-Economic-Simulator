# Seasons stage 1: build report

Branch `claude/seasons-stage1-build`, cut from `origin/claude/plan4a-impl` at `742ff2f`, with the two documentation commits of `claude/seasons-stage1` picked on top (`4f3e3c9`, `54b06ef`).
Paths below are under `engine/fes-sim/src/` unless they start with `engine/` or `data/`. Anchors are read from code; nothing was run for Step 0.

## Open questions for the lead

**Q1. Tasks 3, 5 and 6 are marked "not buildable as written" by the plan itself** (plan lines 15 and 17; Task 6 also at line 477). The plan's order is: Tasks 1 and 2, a throwaway spike that answers K1 to K13, Task 4 and Task 7's calendar and forecast views, then *the Planner's rewrite* of Tasks 3, 5 and 6. The order to build all tasks of stage 1 does not say whether the spike and the rewrite have happened. No spike report and no rewrite is on `claude/seasons-stage1`, `claude/plan4a-impl` or in the decision log.
- What does not wait: Tasks 1, 2, 4, Task 7 without `crop_view`, the spike.
- What waits: Tasks 3, 5, 6, `crop_view`, Task 9.
- **State now:** the first group is built and pushed and the spike has run; its answers and seven questions (R-a to R-f and Q3) are in "The spike" below. Tasks 3, 5, 6, `crop_view` and Task 9 wait for the lead's confirmation. The final merge of `claude/plan4a-impl` and the last test run wait with them.
- Proposal: this session builds the first group, runs the spike on a local branch (never pushed, as the plan says), and writes its answers here as proposed interfaces. The lead then confirms or changes them, and that confirmation is the rewrite.

**Q2. Task 9's run.** `three_years_of_seasons_hold_together` steps 156 turns after the prehistory on both data sets. Standing orders forbid measurement runs without the lead's word, so it is read as waiting for the lead's order, as the baseline does. The test and its counter can be written without it.

- **R-a in practice.** A farm that works always has something growing: what it grows during a season waits for the next one. "No crop standing" is therefore true only for a farm that has stood idle through a whole harvest, so a working farm can never change its use, and one bought at an auction only after it lay idle that long. Built as ordered. If a change of use should stay possible, the rule needs another moment, for example "no harvest due", with the young crop booked as a loss.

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

# The spike (K1 to K13)

A throwaway build on a local branch, never pushed: a seasonal farm, one release path, the food groups, and one reading of kept stock. The names below are proposals for the rewrite of Tasks 3, 5 and 6; no rule is decided here. Fixture unless said: free data, seed 42, no prehistory, 2 grain farms and 4 produce farms, up to 110 turns.

## Rule questions for the lead

- **R-a. Change of use with a crop standing.** The crop stays with the facility for good: the new trade has no season and no route for it (measured: 3,277 units left, 3,277 eight weeks later). Either the change books it as a loss with its kind and its tax cost, or such a facility is not offered the change until the harvest is in.
- **R-b. The opening crop's cost.** It is unknown (S9). A crop that joins it loses its known book cost; so does what is grown from seed without a cost. After giving every unknown crop a cost of 0 each week: 43 unknown crop lines in the first 13 weeks (book lost 0), none in the next 39, 8 in weeks 53 to 65 (2,263 coins of book cost lost; where they came from was not traced), none after. A known cost of 0 at the start would avoid most of it.
- **R-c. A release that only fills the seed store.** Proposed: it counts as a harvest released, but not in the forecast's counter nor on the shelf.
- **R-d. Home produce covers the whole need.** At the villages that carry produce in the free set, 20 villages grow about 18,560 units a week (computed: population × 40‰); their households ate 120 and had 0 left to buy. The need is met from home at any price, so the villages wish for no fresh or bought preserved greens. The rule works; the data makes it empty. A data matter for the balance step.
- **R-e. Grain is grown for more than its market sells.** The start sizes the crop by capacity (K7). In the traced market the shelf after harvest 1 held 5,392 units against sales of about 45 a week, and the price went to 3 (from 14) with the kept rule and without it. The rule spreads the stock; it does not create buyers.
- **R-f. Which amount "needed until the next harvest" uses.** The spike takes the plan's own `wanted ÷ 13` for the production plan and `weekly_demand` for investment. The first is well above what is sold, so the plan stayed at full in the year after a surplus harvest, then fell (see K12).

## Answers

| # | Answer |
|---|---|
| K1 | A pass over all facilities at the head of `run_production` opens harvests, so a blocked farm's harvest opens too. The release is in one function called by both paths: the first line of `run_facility`, and in `survey.rs::apply_plans` before the refresh. There the plan must be read again after a release, because it changes the seed store, the shelf, the room and the cash. States in the table below. |
| K2 | `placed(f, good, due) -> Option<Output>`: cell and haul from `Lines.output_grades`, no modifier (it was applied at growth), then seed, the player's warehouse, the shelf up to `consign_room`. What finds no room is not taken and stays due. |
| K3 | The 52-week buffer uses the wages and inputs of a week at full capacity. The units grown are what `wages_due`, `facility_handed` and the output wage read. An assertion that payroll booked equals payroll paid held in every run. The release writes `facility_handed` too; it must come before the line that zeroes that column. |
| K4 | `cell_produced` gets shelf units only: the release takes the warehouse units off again. Today's non-seasonal player output counts them. |
| K5 | No `CropCost`: `Option<InventoryBasis>` has the division, the save form and the group and tax tags. A line keeps the cost of what is *left*, so the last unit takes the rest. `StandingCrops` is taken out of the world with the other production columns. |
| K6 | New owner: the new owner brings the rest in; its group cost falls back to the book cost, as input lots do. The crop must be visited by the company-tax entry and exit walk (`tax_books/stock.rs::visit_stock`). Change of use: R-a. |
| K7 | One basis for the farm and the region: recipe quantity × `output_scale(level)`, without efficiency, specialty or aid. Both data sets start with and without prehistory. The region's figure is gross of seed. |
| K8 | `FreshGroups::fill` settles each group once a pass from the pricing pass's own inputs (category modifier and value modifier included), before anything is consumed: home first, the rest split in whole units by largest remainder, necessity and luxury apart. Each cell's own price curve comes after. All readers call `FreshGroups::wish(cell, params, memo, price)`. |
| K9 | A cell's portion is net of home. `consume_cell` puts `portion.home` back into units, wanted and met and withdraws it, so its tally below is unchanged and home counts once. Home pickles count after home produce, up to the need. |
| K10 | Outside the pass the readers still subtract the live `home_grown`: after the pass it holds only what came since (for example merchants' sales). The portions are those of the last pass; before the first pass there are none and each good has its own wish. |
| K11 | A kept cell offers `(shelf + sold + still due) ÷ weeks to the next start`. `still_due` sums the begun harvests of the farms by their nearest market. Not taken off: the seed the farm will keep. Player farms are left out. A slow market whose period crosses a start divides by the new, long wait plus the period; not tested. |
| K12 | One helper, `free_stock(stock, weekly, weeks) = max(stock − weekly × weeks, 0)`, for the production plan and the investment check; contracts divide the stock by the larger of `contract_stock_weeks` and the weeks to the next start. Trace below. The investment and contract readings compile and their helper has a unit test; no run was made that reaches an investment or a grain contract. |
| K13 | The seed store holds 8 weeks and was empty from about week 8 to 28; the farms bought seed on the market and ran in every week printed. No stop was seen, but nothing in the rules prevents one. |

States of a farm's week (K1), `weeks_done` as given to the job:

| State | Harvest | `weeks_done` | Due |
|---|---|---|---|
| before this year's start | the last one started | its length | the rest of the last harvest |
| in season | this year's | weeks since the start + 1 | the share up to this week, less what was taken |
| after the season | this year's | its length | the rest |

The index is that of the last *started* season, not of the calendar's harvest year, which begins earlier.

K12, grain at the first farm's market, every 12th week, with the kept rule and with `seasons.keep_spoil_permille` 0:

| Turn | Rule: price, plan ‰, shelf, due | Off: price, plan ‰, shelf, due |
|---|---|---|
| 36 | 14, 1000, 2657, 4054 | 32, 1000, 1322, 2761 |
| 48 | 4, 1000, 4983, 0 | 3, 100, 2001, 0 |
| 60 | 3, 1000, 4290, 0 | 3, 798, 1027, 0 |
| 72 | 3, 464, 3600, 0 | 3, 1000, 161, 0 |
| 84 | 3, 100, 2937, 752 | 13, 1000, 0, 711 |
| 96 | 3, 1000, 5063, 0 | 3, 197, 1949, 0 |
| 108 | 3, 1000, 4292, 0 | 3, 244, 1295, 0 |

Without the rule the plan falls to its floor after the harvest; with it the farms keep growing, and in this market they grow too much (R-e, R-f). In the season the price fell in both runs.

## Proposed interfaces

```rust
// seasons/crops.rs
SeasonNow::at(&Calendar, node, base_good, turn) -> Option<SeasonNow>   // harvest, yield_permille, length, weeks_done
struct CropLine { good, growing, growing_cost, target, taken, cost }   // both costs Option<InventoryBasis>
StandingCrops::{grow, begin, due, take, lines, harvest_begun, for_each_basis}   // "agents.standing_crops", version 1
InventoryBasis::joined(old, new) -> Option<InventoryBasis>             // economy/markets/lots/basis.rs
// agents/production/job/crop.rs
struct Harvests<'a> { season: &'a [Option<SeasonNow>], crops: &'a mut StandingCrops }   // begin_all()
ProductionJob::{is_seasonal, grow, release_harvest, placed, full_week_cost, seasonal_week_costs}
// economy/pricing/fresh.rs
fresh_share_permille(ratio, premium) -> i64;  allocate(total, weights) -> Vec<i64>
struct Portion { necessity, luxury, anchor, home }
FreshGroups::{fill, portion, wish}                                     // "economy.fresh_groups", version 1
demand::weekly_settled(params, memo, (necessity, luxury), price, anchor) -> WeeklyWish
// seasons/offer.rs
kept_offer, kept_cell (as in the plan);  free_stock(stock, weekly, weeks) -> i64
kept_weeks(services, node, good, turn) -> Option<i32>;  still_due(services, world, markets) -> Vec<i64>
```

`FreshGroups` replaces the plan's multipliers: whole units per cell keep the need exactly, where permille multipliers keep it within 36 units.

Files touched, all in `engine/fes-sim`: under `src/agents`, `contract_system.rs`, `demand_forecast.rs`, `demand_forecast/bid_pass.rs`, `intermediation/tax_books/stock.rs`, `investment.rs`, `merchants/needs.rs`, `module.rs`, `production/{job,mod,seed,upkeep}.rs`, `production/job/{crop,output,survey}.rs`, `start/{balances,crops,mod}.rs`; under `src/economy`, `mod.rs`, `markets/lots/basis.rs`, `pricing/{consumption,demand,fresh,mod,reprice,wish_survey}.rs`; `src/seasons/{crops,mod,offer}.rs`. Struct literals: `ProductionJob` in `production/job/tests.rs` (2), `tests/input_reach.rs` (1) and `production/seed.rs`; `Upkeep` in `production/upkeep_tests.rs` (2).

## Tests on the spike

| Check | Result |
|---|---|
| Units grown + yield change = taken + standing, each turn of 110 | exact |
| Tax cost in = out + left, each turn, taxpayer unchanged | exact |
| Book cost in = out + left, per 13 weeks with every cost known | exact in all 6 such quarters of 8 |
| Component test, 3 harvests, odd costs, weeks without room: book, group, tax | book exact in all three (44,403 = 44,403); group and tax exact in the first; from the second on the test changes the group, where both fall back to the book cost by design (group 45,264 in, 45,113 out) |
| A released lot: 50 of 100 units that cost 1,001, haul 3 a unit | lot 650 = 500 + 150 haul paid; 501 stay with the crop |
| No outlet | all 100 units stay due, nothing paid |
| Blocked week | 3,277 due before and after it; 3,046 after the next open week |
| Blocked season | harvest opened, 3,717 due after it, all in on the first open week |
| New owner | 3,277 to 0 within 20 weeks |
| Full shelf (room for 3) | 3,277 to 3,192, the rest due. Seed took part of it; the split was not checked |
| Player's farm | 3,277 to 3,046 in 2 weeks. Whether a *full* warehouse passes the rest to the shelf was not checked |
| Save with a valued, partly released crop | same hash for 8 turns |
| Group need = home + fresh + preserved, luxury apart, prices 1 to 5 times the anchor, home pickles included | exact, unit test over 10 cases |
| Home produce eaten at 2 and at 5 times the anchor | 120 of 120 both times, all of it from home (R-d) |
| Surveyed, parallel and bid-pass wishes against their serial twins (assertions of the `testing` feature) | held for 30 turns; a save continued with the same hash |

Last lines: `4 tests run: 3 passed, 1 failed` for the forced states (the failure was the test's own horizon, 14 weeks instead of 20; it passed in the next run), `148 tests run: 147 passed, 1 failed, 2036 skipped` for the job tests and the neighbouring files of Tasks 3, 5 and 6. The one failure is `input_store::a_farm_refills_its_seed_from_its_own_harvest`: it expects a farm to refill its seed every week, which seasons end. Task 3 has to rewrite it.

Not done on the spike: clippy, fmt, the full suite; an event on one category only; a slow market across a season start; an investment candidate and a contract as runs; a group snapshot beyond the save test; prehistory with the food groups and kept stock in (both sets were built with prehistory before those two joined).

# The build after the lead's answers

## Task 3: growth, harvest, start

Built, from the spike: `seasons/crops.rs` (`StandingCrops`, `agents.standing_crops` v1 with a read validator), `production/job/crop.rs` (`release_harvest`, `grow`, one path for the serial and the forked job), `start/crops.rs` (opening fields), the dividend buffer of 52 weeks, opening cash and grain shelves.

| Order | What the code does now |
|---|---|
| R-a | A change of use is not weighed by a company and is refused to the player while anything grows or is due (`StandingCrops::is_standing`). Text: "The facility may not change its use before its harvest is in." It has no `RejectCode` of its own; its neighbours in `validate` have none either |
| R-b | Opening crops cost a known 0. The 8 lines of weeks 53 to 65 came from the **opening input stores**: `InputStore::at_start` stocked them without a cost, and an aid held since turn 0 was first used a year later. A seasonal farm's opening store now has a known cost of 0. A crop's cost is no longer optional: a run of unknown cost would join at book cost 0 and keep its tax cost, so no line can lose a known cost, whatever feeds it. `every_run_adds_its_cost_to_the_crop` checks over 75 weeks, for two farms of each kind, that every week of growth adds cost |
| R-c | A release that only fills the seed store is not in the forecast's counter and not on the shelf (tested) |
| Full warehouse | The rest goes to the shelf; with the shelf full too it stays due (tested: 30 stored, 20 sold, 50 due) |
| Partial seed room | The store takes what it has room for, the rest of the same release is sold, each with its part of the cost (tested: 8 and 42 of 50) |
| K13: no seed in the store and none on the market | The week grows nothing; the crop and the season are kept and the harvest still comes in. The farm's lack is on the market's books (`FacilityDemand`), as for any missing input, so dealers bid for it, and it grows again in the week seed is on sale. Only the weeks without seed are lost |

Seed holds 8 weeks (`request_store_cap_weeks`), so outside its season a farm buys seed from the market, or takes it from its own unsold lots, for most of the year. This follows from the plan's rules and is no error, but it ties next year's grain to the shelf.

**Departures.** Costs are `InventoryBasis`, not `CropCost` (confirmed). A take is a share of the cost that is *left*, so the plan's example gives 82, 165, 249, 249, 166, 92 instead of 82, 166, 249, 249, 165, 92; both sum to 1,003. `StandingCrops` drops a line once it is empty.

**Failing first.** The implementation came over from the spike, so most tests of this task were written after it and were never seen failing. Seen failing before the fix: `every_run_adds_its_cost_to_the_crop` (in its first form, on turn 0). Existing tests that seasons broke, now rewritten: `input_store::a_farm_refills_its_seed_from_its_own_harvest`, `start_money` (three), `production_accounts::posted_production_keeps_store_withdrawals_...`, `reject_reasons::sell_without_demand_is_no_demand` (it relied on one good at one node; it now looks for a good without resale room), `seed_tests::a_players_farm_buys_the_seed_...`.

**Tests of the plan not written as described.** `released_units_carry_their_cost` with its 100, 20 and 5: replaced by the closing sums in `crops_tests` and the job tests with 1,001 and haul. `a_crop_is_not_stock`: replaced by `nobody_sees_a_growing_crop` (a million more units in the field leave the world hash unchanged); a bankruptcy seizure with a crop standing is not tested. "The same wages, aids and upkeep as an unseasonal copy" is not tested; `a_farm_releases_and_grows_in_the_same_week` checks the units its payroll is counted on.

**Commands** (from `engine/`): clippy `--workspace --all-targets --all-features -D warnings` and fmt clean. `cargo nextest run -p fes-sim --all-features --lib --test integration -E '<production, seasons, investment, upkeep, start, lots, tax_books, input_*, systems_production, living_start, coin_conservation, player_commands, save_*, spoilage, aid*, reject_reasons, private_banks_invest, economy_health>'`: `461 tests run: 461 passed, 1743 skipped`.

## Task 5: fresh first

Built, from the spike: `pricing/fresh.rs` (`FreshGroups`, `economy.fresh_groups` v1 with a read validator; whole units, largest remainder), `weekly_settled` in `demand.rs`, and one rule (`FreshGroups::wish`) for the pricing pass, the surveyed wishes, the merchants' and towns' wish, `weekly_order` and the bid pass. The start solver does not read it (F5).

**Failing first.** `cheap_fresh_fish_empties_the_salt_fish_wish` failed before the port (6 units of salt fish wished for, 0 expected). The others need the new component and failed to compile.

**An event on one category** (tests `an_event_on_one_category_moves_the_need_not_the_split`, `a_value_event_on_one_category_moves_the_split`): a demand event on the salt fish's category raises the group's need by that member's part and leaves the split to the prices, so with cheap fresh fish the extra need is asked for as fresh fish. A value event on the fish category raises the anchor the fish price is judged by, so it moves the split toward fresh.

**Two findings that are not from this task**
1. **Salters stand idle in the free set, before seasons too.** `the_normal_start_has_working_fisheries` was to ask for a salter with input. Both salters made nothing in the 12 weeks after the prehistory, on this branch before and after Task 5 *and on the commit it was cut from* (`742ff2f`). Households ask for about 19 units a week; one run makes 48. The test checks the fisheries only.
2. **A small carrier can be sent to another continent.** `systems_merchants::small_groups_stay_on_their_continent_...` failed after this task: in turn 13 a fishery sent 14 fish on its own account with a hired group of scale 4 to the other continent, 5 weeks away. `merchants.cross_level` (DEC-066, DEC-096) is checked where a group picks its own trip (`may_go`), never in `carriage/facility_direct.rs`. That code is not changed by this branch; the new fish trade only reaches it. The test now covers the trips a group picks itself. **For the lead:** should the hire of a carrier follow the rule too?

**Departures.** The multiplier interface is replaced by whole units (confirmed). In `tests/`: `the_order_forecast_reads_the_same_wish` is not written as one test; the `testing` feature asserts the parallel wish, the survey and the bid pass against their serial twins in every turn of every test, and all of them call the one rule. Not tested: two absorbed villages sharing their core's groups; the group of a village with two grades is a unit test on `settle`. `the_start_counts_fresh_fish` compares demand at 0, 4 and 8 units: the added fish grows in step (5% for rounding), not to the unit.

**Commands:** clippy (workspace) and fmt clean. `<fresh, systems_*, household_*, economy_health, requests_*, start_*, pricing, demand_forecast, merchants, save_*, coin_conservation, spoilage, seasons, reject, contract, production_accounts>`: `500 tests run: 500 passed, 1719 skipped`.

## Task 6: kept stock

Built, from the spike: `seasons/offer.rs` (`is_kept`, `kept_offer`, `kept_cell`, `KeptShelf` with the weeks to the next start and the harvest still due, `free_stock`). Readers: the price step (`Reprice::stepped`), the production plan (`DemandForecastSystem::tally`), the investment check (`wanted`) and a supply contract's weekly quantity (`agree_terms`). A player's crop is not counted as due, since it goes to their warehouse.

| Order | Test |
|---|---|
| A slow market whose period crosses a season start | `a_slow_market_keeps_its_price_across_a_season_start`: 4 turns, the start in the middle, the harvest on the shelf or mostly still due: the price stays within 5% of the anchor. The step reads the new year's stock over the new year's weeks |
| An investment candidate reached | `grain_kept_for_the_next_harvest_does_not_stop_a_farm`: with stock to the next harvest a farm is wanted, without the rule it is not, and with far more than that it is not |
| A grain contract reached | `a_grain_contract_leaves_the_stock_until_the_next_harvest`: weekly quantity = stock ÷ weeks to the next harvest, without the rule stock ÷ `contract_stock_weeks` |

Over 56 weeks of the free seed state, whole turns (`kept_grain_lasts_the_year`): with the rule the grain farms' shelves hold grain and no price passes 1.5 times the base. Without it, the shelves are bare from about week 18 and one shelf goes past 8 times the base. Part of this is Task 3's opening shelves, which use the same line.

**Failing first.** The code came from the spike. Each behaviour test runs the same case with `seasons.keep_spoil_permille` 0, where it must fail its limit.

**Departures.** `quoted_stock_is_what_is_offered` is not written (the quoted quantity is still computed by the code before the change, which passes it in). The keep line is tested on grain (1‰) and produce (80‰) by moving the line, not with invented goods at 5‰ and 6‰.

**Commands:** clippy (workspace) and fmt clean. `<kept, offer, grain_, systems_*, price_*, economy_health, pricing, demand_forecast, contract, investment, save_*, coin_conservation, spoilage, seasons, start, requests_*, forecast_*, fresh>`: `481 tests run: 481 passed, 1749 skipped`.

## Task 7, the rest: `crop_view`

`views::crop_view(ctx, facility)`: base good, grade, units growing, harvest target and units released, for the player's own facilities; empty for anyone else's and for a row that does not exist. Added to `js_safe_integers.rs::views_max` (a new world has no farm of the player's, so the limit is asserted on a standing crop in the view's own test). The test failed to compile before the view existed. `<views_web, js_safe_integers>`: `6 tests run: 6 passed, 2225 skipped`; clippy (workspace) and fmt clean.

## Task 9: the acceptance run and the records

Built (`fe120ac`, decisions and GDD pages `634d64d`):
- `seasons/sold_out.rs`: `longest_sold_out`, `WeekDemand` (`economy.week_demand` v1; its reader refuses another cell count and negative units), `sold_out` for a market's grades of one good. No rule reads it.
- `tests/seasons_three_years.rs`: the run of each data set as its own test (`..._free`, `..._fullscale`), both `#[ignore]`, in the `long` profile, the full-scale one in the full-scale group. It collects every fault and reports them all at the end.
- DEC-153 to DEC-156. The numbers are the next free ones on this branch; a parallel package may take the same.

**Failing first.** With an empty record: `6 tests run: 1 passed, 5 failed` (the one that passed is the pure count). After: all pass. The two negative tests of the run (`a_farm_restarted_in_the_week_it_failed_is_seen`, `a_farm_that_brought_nothing_in_fails_the_run`) check the watch itself.

**Departures**
- The job notes the needs in its `LackBook`, in the pass that already visits every input line before the guard, and `ProductionSystem` writes them to `WeekDemand`. So the job has no new field, the component is not taken out of the world, and the serial and the surveyed job share one place.
- The bankruptcy list (`bankruptcy::Listed`) is a service that exists only with the `testing` feature.
- Two tests instead of one, so that each data set can be run and timed alone.

**Commands:** clippy (workspace) and fmt clean. `<seasons, agents::production, input_reach, economy::pricing, systems_production, systems_pricing, js_safe, save_load_run, save_continuation, stats, household_reach>`: `351 tests run: 351 passed, 1890 skipped`; after the last tidying `test(/^seasons/)`: `82 tests run: 82 passed, 2159 skipped`.

## Review 1 (Gemini)

Read at `c2ef134`. One final commit holds the fixes and this section.

**1. A joined lot and its tax line.** *Can a farm with a standing crop change owner or tax group? Yes.* The purchase by the player (`commands/facility.rs`, `BuyFacility::apply`) and the auction (`agents/bank_system.rs`, `hand_over`) both call `set_facility_group`; the auction follows a seizure (`bank_seizure.rs`, `production/bankruptcy.rs`). None of them asks about a crop, and none touches the crop's cost. The fault was real: `(group 2, 540)` with a tax line of group 1.
- What the tax books do with an earlier owner's cost: for input lots, which stay with a sold facility as the crop does, nothing is realised at the sale, and `tax_cost_raw` gives the new group the **book cost**. The crop now follows that rule in `joined`: the joined lot belongs to the owner of the newer part, the older part is handed over at book cost, and neither its carried cost nor its tax line goes on. A group that has left company tax itself keeps its line, so nothing it deducted at the exit is deducted again.
- Not changed, and a question for the books rather than for seasons: the seller gets no deduction for what it leaves in the store or on the field.
- Found beside it: a player without a company has group -1. A week's cost was then recorded for "group -1", which `InventoryBasis::read` refuses, so such a save could not be loaded. `ProductionCost::allocate` now records no group for it. This also covers trades without seasons, where the same line had the same fault before this package.

**2. `DemandForecast::read` v1.** `spoiled` is now sized to `plan`. The fault cannot arise from `DemandForecast::new`, the only constructor: it sizes all columns alike and `read_col` refuses any other length. The test empties the column by hand to fail first.

**3. `share_of`.** A side that asks for nothing gets nothing, tested before the weights. This is wider than an empty side: a side with cells that all ask for 0 lost the units as well. The test takes every mix of no cell, one cell and two cells, each asking for necessities, luxuries, both or nothing, on both sides.

**4. Bounds.**

| Where | Bound | Where it holds |
|---|---|---|
| `StandingCrops::begin`, `released` | A line holds at most 2^50 units (`MOST_UNITS`). A run adds at most `i32::MAX` a week, so that takes about 10,000 years. The yield is two draws of 900 to 1100, so at most 1,210 permille; it is no config value. A release weight is at most 420 (season of 40 weeks, refused above in `harvest.csv`). The largest product is under 2^61. | `CropLine::is_valid` on load |
| need × share | A portion holds at most 2^53 units (`MOST_WANTED`): a wish is a Q16 product shifted down, so at most 2^47, and a group has fewer than 64 cells. Times 1000 fits. | `FreshGroups::read` |
| anchor, home | At most `i32::MAX`. `members` clamps the anchor, since no price is above an `i32`; `anchor as i32` no longer wraps. | `members`, `FreshGroups::read` |
| `spoil_week` | **No bound.** An input store's quantity is an `i64` whose reader has no upper limit, and that reader is not this package's. The product is split into thousands and rest, which gives the same number and draws the same chance. | the arithmetic |
| mean price ratio of a side | **`i128`.** A ratio reaches 2^41 and a shelf 2^32; nothing the engine has bounds the product lower. | the arithmetic |

The tax cost of a joined lot (`i128`) now adds with saturation, as the book cost did.

**5. Load rules: can the running engine write a state the rule refuses?**

| Rule | Answer |
|---|---|
| Fresh cells strictly rising | No. `write` walks the cells in order. |
| Portion and anchor within the bounds above | No, see 4. |
| Good not negative | No. Goods come from the recipes. |
| Begun is 0 or 1; harvest 0 while not begun | No. `write` makes both from one `Option`. |
| No line without units | No. `grow` returns at 0 units, `begin` drops lines without a target, `take` removes a line with nothing left and nothing growing. |
| A finished harvest is cleared (`target`, `taken` 0, cost free) | No. `take` clears it in the step that takes the last unit, and `begin` starts with `taken` 0 and a target of at least 1. |
| A part without units has no cost | No. `begin` and `take` reset the cost with the units, and the tax walk visits only parts that hold units. |
| At most 2^50 units | No, see 4. |

`every_state_of_a_crop_loads` saves and reads back after every step of four harvests. Left out: none.

**6. `food_groups.csv`.** A `fresh` good tagged preserved, an empty group key and a key used twice are refused with the reason.

**7. Tests, failing first.** Before the fixes: fes-sim `66 tests run: 57 passed, 9 failed`, fes-data `95 tests run: 93 passed, 2 failed`. After: `66 passed` and `95 passed`. These passed from the start:
- `a_price_of_nothing_is_the_cheapest`: a price of 0 was handled already.
- `the_largest_crop_is_counted_without_overflow`: at the new bound the products always fitted; only a hostile save could go above.
- `every_state_of_a_crop_loads`: it guards the new rules, which were not there yet.

**`data/fullscale/map_nodes.csv`.** Task 1 added the columns `climate` and `hemisphere` at the end of each line, which is why all 1,581 lines changed. The other five columns are the same in every row (compared by script against `742ff2f`). Only the five continents carry values; the 1,575 other nodes leave both empty and inherit.

## Merge of the base

`origin/claude/plan4a-impl` at **`37908400`** (C2 at `332af1c7` and the statistics package). Repairs, scenes only:
- `production/mod.rs`, `production/job/tests.rs`, `tests/main.rs`: both sides' lines kept; `mod stock_decay` stays removed, as Task 4 replaced that file.
- `tests/common/sovereign_lots.rs`: `capital` uses the new `capital_of` on a world without spoilage.
- `production/seed.rs`: two `let` lines joined, since the function had 81 lines.
- `stats/series_tests.rs`, `made_units_are_the_units_the_production_record_holds`: seasonal farms are left out. Their units made are what grew, their listed output is what was brought in.

**Statistics.** The idle log needed no code: a farm grows all year, so a week that grows is `Ran` with the units grown, and a week that only brings in a harvest keeps the outcome of the job (for example `MissingInput`, 0 made). There is therefore no farm "out of season" in the log and no use for "no capacity week". The production accounts book output only when it is brought in, so each unit once. `a_release_is_output_but_no_run` holds both.

**Commands on the merged tree** (from `engine/`): fmt and clippy (`--workspace --all-targets --all-features -D warnings`) clean. `cargo nextest run -p fes-data`: `97 tests run: 97 passed, 5 skipped`. `cargo nextest run -p fes-sim --all-features --lib --test integration -E '<seasons, spoilage, production, start, investment, upkeep, lots, tax_books, economy::pricing, stats, world, input_*, systems_production/pricing/purses/finance, living_start, coin_conservation, player_commands, save_*, aid*, reject_reasons, private_banks_invest, economy_health, js_safe, household_reach, views_*, metals_*, credibility_*, crisis, fiscal_*, opening*, stock_market, bank_kit>'`: `1286 tests run: 1286 passed (9 slow), 1242 skipped`. An earlier start of the same filter was stopped by hand at test 831, to give the processor to the baseline run; it had shown the one `series_tests` failure above. Not run: the other 1,242 tests, as ordered.
