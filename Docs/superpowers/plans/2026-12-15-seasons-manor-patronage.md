# Seasons, Manor and Patronage Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the world a harvest calendar with spoilage and fresh-first eating, let lords run village farms on corvée, and let a party earn or buy standing with a house and be paid in privileges.

**Architecture:** One build, twelve tasks, one commit each. Data and a pure calendar come first; then the engine in the order goods move (grow, release, spoil, eat, price, hold); then the manor on the wage path; then standing and privileges on the tax, fee and licence paths; then views, formulas and the acceptance run. New rules live in new files (`seasons/`, `pricing/fresh.rs`, `agents/manor.rs`, `agents/standing/`); existing systems get one call each.

**Tech Stack:** Rust workspace under `engine/` (`fes-core`, `fes-data`, `fes-sim`, `fes-wasm`, `fes-forecast`), CSV data under `data/free` and `data/fullscale`.

**Spec:** `Docs/superpowers/specs/2026-12-15-seasons-manor-patronage-design.md` (Korean copy beside it). Read it first; rule ids (C1, G3, R2, F2, M5, P4) below are its.

## Global Constraints

- **Base.** Built after Plan 3, Plan 4 and the aid redesign, on their accepted commit (spec section 6). Do not start before the user names that commit.
- **Names.** Every file, function and field below was read from `codex/plan3-impl` at `aa11298` (Plan 3 step 12). Plan 3's last steps, Plan 4 and the aid redesign will have moved some. Task 0 re-reads them; a renamed one is replaced and named in the commit body; if the behaviour it had is gone, stop and ask the Planner.
- **Departures from the spec** are listed in the next section. Build those, not the spec's wording, where they differ.
- Determinism: only `DetRandom` and `det_hash` keyed by the world seed. Integers only in `fes-sim`. No hash-map iteration order.
- Markets reprice by level cadence. Anything weekly inside the pricing pass uses the level's elapsed turns (`ctx.schedule.elapsed_turns`), as the decay it replaces does.
- Old saves load: no standing crop, no price history, no standing, no grants, every lot as it was. A new component is created empty when its section is missing; a changed component bumps its version and reads the old one.
- Money is conserved: every new payment is a `transfer` between existing accounts or an `Accrual`.
- Golden hashes change; equality is not a gate. Fixtures are re-recorded once, in Task 12.
- File and function limits of the refactoring standards hold; split a file before it crosses them.
- Gates before each commit, from `engine/`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` for the crates touched, the unit tests of the files touched and every test file the task names. The full suite runs in Task 12.
- Commit by path only (`git commit -m "..." -- <paths>`). Never commit `Packages/` or `ProjectSettings/`. Do not push.
- Placeholder numbers are copied from the spec as written. Do not tune them.

## Scope by stage (user, 2026-12-15: reduce the scope first)

Codex's review of this plan (`.superpowers/sdd/seasons-manor-patronage/codex-plan-review.md`, 32 findings) showed the one build is too wide. It is now three stages. **Only stage 1 is to be built.** Stages 2 and 3 keep their tasks below as drafts; each gets its own plan revision and the user's go-ahead before it starts. Nothing in the spec is dropped; rules not in stage 1 are deferred.

| Stage | What | Tasks | Spec rules |
|---|---|---|---|
| 1 Seasons core | calendar, standing crop and release, spoilage on shelves and in input stores, fresh first, the kept-stock offer, calendar and crop views, two formulas, the 3-year run | 0, 1, 2, 3, 4, 5, 6 (R5 only), 10 (calendar, forecast, crop), 11 (F10, F16), 12 | C1, C2, C3 (nation and region), C4, C5, G1-G4, G6 (as a view), G8, R1-R3, R5, R7, F1-F6, D6 |
| 2 Manor | houses run village farms on the wage mix, arrears ledger, lord habits | 7, 11 (F13, F14) | M1-M10 |
| 3 Patronage | standing, gifts, then privileges | 8, 9, 10 (standing, privileges), 11 (F15) | P1-P8 |

Cut from stage 1 and why (each is a later stage's or a follow-up's):

| Cut | Rule | Why |
|---|---|---|
| Village offset of ±1 week | C3 | a village's own offset puts villages of one region in different harvest years (finding 24); villages use their region's calendar |
| Seasonal home output | G7 | per-village crop state under absorbed markets (finding 5); home produce stays weekly |
| Named drought and bumper news | G5 | saved news tags and subjects (finding 23); the yield still applies and the forecast view shows the band |
| Spoilage on the road and in the player's cart | R2 | double spoilage across holders (finding 14); shelves and input stores only |
| Warehouse capacity and the 25% share | R4 | the storage charge already exists (D3); no dealer hoards without R6 |
| Price history and the dealer's time arbitrage | R6 | undefined for non-seasonal goods and long projections (finding 25); R5's offer alone keeps the harvest price up |
| F11, F12 from data | 5.7 | follow with their rules |

Simplifications taken from how other games do it (web search, 2026-12-15): spoilage as an independent chance per unit, so lot size and splitting do not matter (Vintage Story forum, Factorio's average rate `n ÷ t`); one rate per good with storage as the only modifier; standing as one value with a few thresholds, flat gains and mild decay (Vagrus, Starsector). For stage 3 this means: standing, gifts and the three lord and city privileges first; house loans, sponsorship and the two crown privileges after.

Findings that stage 1 must still fix before it is built: 1, 2, 6, 13, 15, 16, 18, 19, 20, 23 (loss tag only), 26, 27 (G6, F5, F6), 28-32. The stage 1 tasks below are not yet revised for them.

## Where the plan departs from the spec

The engine differs from what the spec assumed in these places. Each was the Planner's call; the user approved all eleven on 2026-12-15.

| # | Spec | Engine as read | What is built |
|---|---|---|---|
| D1 | M5: bound people fill jobs; free people fill the rest | A facility has no workers. Its wage bill is `upkeep × level`, scaled by output, paid to the node's households | A house's facility pays `wage × (bound share × 250‰ + free share)`. As a village is freed the wage rises to full. A corvée grant gives a party the same mix on one facility level's wage bill (the "20 jobs" of P5 are `policy.jobs_per_facility_level`) |
| D2 | M7: a bound household's cash | One household body per node | Bound and free households of a village share one cash; M7 holds for the village as a whole |
| D3 | R4: a new warehouse rent | Plan 3 already charges storage on titled lots (`market.storage_permille_per_week`) to the market's operator | That charge is the rent. The capacity and the 25% share limit only what a dealer buys to hold, never a producer's release or a household's surplus |
| D4 | F3: one curve for the group | Demand is computed per market cell | Each good keeps its own curve at its own price; the group only moves weight between its members |
| D5 | R5, M8: a holder offers part of its stock | All stock sits on the shelf as lots | The offer changes what the price reads as supply. Everything on the shelf can still be bought |
| D6 | M4: quarterly entry and exit read 52 weeks | Plan 3's quarterly rule is for trading companies. A facility closes after 5 weeks of unpaid wages, or after loss years (off) | A seasonal facility keeps 52 weeks of costs before it pays dividends. A house's facility never goes bankrupt; its unpaid wages are arrears |
| D7 | R6: merchants trade across time | The market's dealer (`WholesaleBids`) already buys shelf stock against projected weeks of sale, storage and spoilage | The dealer's projection values a future week at last year's price for that week. Travelling merchants are unchanged |
| D8 | M4: lords build facilities | NPC founding is one path for all NPC owners | Houses get their facilities at world start only. They do not found new ones in this build |
| D9 | P1: parties are the player, companies, merchant groups | Accounts are `Player`, `Group`, `Merchant`, `Facility` | A party is `Account::Player` or `Account::Group`. A lone merchant or an ungrouped NPC facility earns no standing. NPC groups earn by contribution and never buy |
| D10 | G6: a row on the region's screen | — | The engine exposes views and commands (Task 10). Web screens belong to the pixel UI plan |
| D11 | G8: markets start as if they had run | `start.stock_weeks` seeds shelves | Only goods of R5 (grain) get the even-sale stock; other shelves start as today |

## Review Focus

1. **A village with no bound people** (free share 1000‰) and a house's farm: full wage, no division by zero. Test in Task 7.
2. **A market that reprices every N turns:** spoilage over N elapsed turns is within one unit per lot of N weekly steps, and the fresh share is computed from the prices of that pass. Test in Task 4.
3. **A season that crosses the calendar new year** (southern grain: start 58 → week 6; its harvest year begins at week 48): the harvest index does not change at week 0 and nothing is drawn there. Test in Task 2.
4. **A food group with a member missing:** no preserved stock on the shelf, no fresh cell in the market, `canned_food` absent before era 3. The share is defined in each case and nothing divides by zero. Test in Task 5.
5. **A house with an empty purse in the lean months:** wages accrue, the facility does not go bankrupt, the arrears are paid from the first harvest sales before anything is swept to the purse. Test in Task 7.
6. **A save written before this build**, loaded in the middle of a season: no double release, crops start from the next harvest year, a year runs. Test in Task 3.

---

## Task 0: Re-read the anchors (stage 1)

**Files:** none changed.

- [ ] **Step 1:** On the base commit, confirm each anchor exists and does what is written here. Record the result in `.superpowers/sdd/seasons-manor-patronage/anchors.md` (local, not committed).

  | Anchor | What it must still do |
  |---|---|
  | `economy/pricing/reprice.rs` `step`, `Reprice::step_cell` | reads `stock × stock_pressure` as supply; calls `decay_loss` then `spoil_with_owners` and pushes `MarketSpoilage` |
  | `economy/pricing/consumption.rs` `Scratch::wish`, `consume_cell` | one wish per cell from `good_base_demand`; home-grown units eaten first |
  | `economy/pricing/mod.rs` `grow_at_home`, `close_spoilage` | home output into `HouseholdCash.home_grown`; spoilage booked with owners |
  | `agents/production/job/output.rs` `emit_costed`, `consign_to_market`, `plan_storage` | the only path from a run to stock |
  | `agents/production/upkeep.rs` `wages_due`, `settle_wages`, `Upkeep::run` | wages to `Account::Households`, away share to the towns, unpaid wages as `Accrual`, bankruptcy counter |
  | `agents/nobles.rs` `NobleState`, `tax_shares`, `fief_purse` | one purse per node; royal, city and village shares |
  | `agents/income_tax.rs` `collect_tax` call in `pay` | tax by payer and node |
  | `economy/markets.rs` `WholesaleBids::for_capacity`, `WholesaleProjection` | the dealer's bid from projected weeks |
  | `agents/intermediation/agency/offer.rs` `MarketTerms::sales` | shelf decay from `market_decay_permille` |
  | `economy/markets/storage.rs` `assess_storage_week`; `markets/commissions.rs` | storage and commission charged by the operator |
  | `agents/migration.rs` `MigrationState.free_share` | per node, raw Fx |
  | `agents/facilities.rs` `OWNER_NPC`, `OWNER_PLAYER`, `OWNER_BANK` | owner codes; −3 unused |
  | `agents/start/demand.rs`, `start/spawn.rs`, `start/balances.rs` | the living start sizes facilities from `base_demand` |
  | `agents/requests/settle.rs` `deliver_to_poster` | a town request is met |
- [ ] **Step 2:** Find every place that reads `market_decay_permille` or `market_decay_cover_weeks`, every place goods are held (market lots, `InputStore`, cargo, the player's cart) and where `LossCause::Spoilage` is decided. List them in the same file; Task 4 uses the list.
- [ ] **Step 3:** If an anchor's behaviour is gone, stop and ask the Planner.

---

## Task 1: Data and loaders (stage 1)

**Files:**
- Modify: `engine/fes-core/src/enums.rs` (`Climate`, `Hemisphere`)
- Modify: `engine/fes-data/src/map.rs`, `defs.rs`, `database.rs`, `goods_tags.rs`
- Create: `engine/fes-data/src/harvest.rs`, `engine/fes-data/src/food_groups.rs`, `engine/fes-data/src/config/seasons.rs` (replaces `config/market_decay.rs`), `engine/fes-data/src/config/manor_and_patronage.rs`
- Modify: `engine/fes-data/src/config/fields.rs`, `defaults.rs`, `mod.rs`, `parity.rs`
- Modify: `data/free/` and `data/fullscale/`: `map_nodes.csv`, `goods.csv`, `events.csv`, `config.csv`; create `harvest.csv`, `food_groups.csv` in both
- Test: `engine/fes-data/tests/seasons_data.rs` (new), `tests/config.rs`, `tests/database.rs`

**Interfaces (produces):**
- `fes_core::Climate { Warm, Temperate, Cold }`, `fes_core::Hemisphere { North, South }`.
- `MapNodeDef.climate: Option<Climate>`, `MapNodeDef.hemisphere: Option<Hemisphere>` (a blank column is `None`); both enter `compute_hash`.
- `GoodTraits.spoil_permille: i32` (column `spoil_permille`, blank = 0, 0 to 1000).
- `HarvestDef { base_good: i32, climate: Climate, start_week: i32, length_weeks: i32 }`; `GameDatabase.harvests: Vec<HarvestDef>`; `GameDatabase::harvest(base_good, climate) -> Option<&HarvestDef>`; `GameDatabase::is_seasonal(base_good) -> bool`.
- `FoodGroupDef { key: String, fresh: i32, preserved: Vec<i32> }` (base-good indices); `GameDatabase.food_groups`.
- Config fields (key → field, value):
  `households.fresh_premium_permille` 1500; `seasons.harvest_year_lead_weeks` 10; `seasons.forecast_lead_weeks` 8; `seasons.drought_permille` 880; `seasons.bumper_permille` 1130; `seasons.keep_spoil_permille` 5; `seasons.min_offer_weeks` 4; `storage.city_units`, `storage.village_units` (Step 6); `storage.party_share_permille` 250; `storage.favoured_share_permille` 400; `manor.corvee_wage_permille` 250; `manor.pressed_weeks` 8; `manor.habit_calculating_permille` 500; `manor.habit_customary_permille` 300; `patronage.keep_permille` 900; `patronage.tax_coins` 100; `patronage.jobs` 10; `patronage.request_points` 20; `patronage.gift_coins` 50; `patronage.loan_years` 5; `patronage.loan_coins_per_point` 200; `patronage.sponsor_multiple` 3; and per privilege `privilege.<key>.threshold`, `privilege.<key>.per_house` for `corvee_grant` 400/1, `tax_relief` 300/2, `guild_favour` 300/3, `royal_favour` 500/2, `trade_priority` 600/1; `privilege.tax_relief_permille` 500; `privilege.guild_favour_permille` 300; `privilege.licence_permille` 500.
- `market.decay_permille` and `market.decay_cover_weeks` are removed; a config file that still has them is an error naming `goods.csv spoil_permille`.

- [ ] **Step 1: Write the failing tests** in `tests/seasons_data.rs`, each for both data sets unless it builds its own source:
  - `harvest_rows_are_the_specs`: `grain` warm (32, 8), temperate (36, 6), cold (38, 4); `produce` warm (14, 30), temperate (24, 16), cold (28, 10); nothing else is seasonal.
  - `a_harvest_row_needs_a_raw_good_and_all_three_climates`: a row for `bread`, a good with two climates, `start_week` 52 and `length_weeks` 0 or 27 each fail with a message naming `harvest.csv` and the good.
  - `spoilage_is_the_specs`: `grain` 1, `produce` 80, `meat` 150, `fish` 250, `flour` 2, every other good 0.
  - `preserved_goods_are_tagged`: exactly `pickles`, `salt_fish`, `sausage`, `cheese`, `canned_food`.
  - `food_groups_are_the_specs`: greens (`produce` | `pickles`, `canned_food`), meat (`meat` | `sausage`), fish (`fish` | `salt_fish`); at era 1 `canned_food` is not loaded and the greens group has one preserved good.
  - `a_food_group_member_must_be_a_household_necessity`, `a_good_sits_in_one_group`, `a_preserved_member_needs_the_tag`: each fails with a message naming `food_groups.csv`.
  - `fish_is_bought_by_households`: `fish` has class necessity, tag `consumer` and the four grades' `base_demand` sum to 15; `salt_fish` still sums to 20.
  - `every_continent_has_a_climate_and_a_hemisphere`; `a_continent_without_one_is_rejected` (message names `map_nodes.csv` and the key).
  - `drought_and_bumper_harvest_are_gone`: `events.csv` has neither key; `mine_collapse` and `festival` remain.
  - `the_old_decay_keys_are_rejected`.
- [ ] **Step 2: Run** `cargo test -p fes-data --test seasons_data`; all fail.
- [ ] **Step 3: Build the loaders** to the interfaces above. `harvest.csv` and `food_groups.csv` are optional files: missing means no seasonal good and no group (so old test sources still load).
- [ ] **Step 4: Edit both data sets.** `harvest.csv` header `good,climate,start_week,length_weeks`; `food_groups.csv` header `group,fresh,preserved` with `|` between preserved goods. `goods.csv`: the new column, the four new `preserved` tags, `fish` as above. `events.csv`: delete the two rows. `config.csv`: delete the two decay keys, add the new keys each with a one-line comment naming the spec rule.
- [ ] **Step 5: Climate and hemisphere in `map_nodes.csv`.** Columns `climate`, `hemisphere`. If the map file is written by a generator in the repository, make the generator write them from the continent's mean latitude (below 16° warm, below 32° temperate, else cold; south of the equator `south`) and regenerate. If it is hand-kept, set them on continent rows only, in key order: temperate north, warm north, cold north, temperate south, warm south, then again. Say which in the commit body.
- [ ] **Step 6: Storage capacity.** Build a world from each data set, count titled units on the shelf per city and per village at turn 0, and set `storage.city_units` and `storage.village_units` to four times the median of each. Write the medians in the commit body.
- [ ] **Step 7: Run** `cargo test -p fes-data`, fix what else read the removed keys or the event rows, commit.

---

## Task 2: The calendar (stage 1)

**Files:**
- Create: `engine/fes-sim/src/seasons/mod.rs`, `engine/fes-sim/src/seasons/calendar.rs`, `engine/fes-sim/src/seasons/calendar_tests.rs`
- Modify: `engine/fes-sim/src/lib.rs`, `engine/fes-sim/src/world/nodes.rs` (resolved climate and hemisphere per node)

**Interfaces (produces):**
- `NodeTable.climate: Vec<Climate>`, `NodeTable.hemisphere: Vec<Hemisphere>`: a node's own value, else its parent's (C1).
- In `seasons::calendar`:
  ```rust
  pub struct Harvest { pub index: i32, pub start_turn: i32, pub length: i32, pub shift: i32, pub yield_permille: i32 }
  pub struct Calendar { /* built once per world: seed, lead weeks, per node × seasonal good the base start and length */ }
  impl Calendar {
      pub fn new(seed: u64, nodes: &NodeTable, db: &GameDatabase) -> Self;
      /// The harvest whose year holds `turn`. `None` when the good has no season at the node.
      pub fn harvest(&self, node: i32, base_good: i32, turn: i32) -> Option<Harvest>;
      /// 0-based week inside the season, or `None` outside it.
      pub fn week_in_season(&self, node: i32, base_good: i32, turn: i32) -> Option<i32>;
      /// Weeks until the next season starts at the node (0 in its first week).
      pub fn weeks_to_next_season(&self, node: i32, base_good: i32, turn: i32) -> Option<i32>;
  }
  pub fn place_offset(seed: u64, nodes: &NodeTable, node: i32, length: i32) -> i32;
  pub fn released(target: i64, length: i32, weeks_done: i32) -> i64;
  ```
- Rules the signatures do not fix:
  - Base start of a node and good: `start_week + 26 if south + place_offset`. Harvest year `h` begins at turn `base − lead + 52 × h`; `index = (turn − (base − lead)).div_euclid(52)`. The season of `h` starts at `base + 52 × h + shift` and lasts `length`.
  - `place_offset` (C3): a nation draws −1 to 1, a region −2 to 2, a village −1 to 1, each `det_hash::hash(seed, 0, of("seasons.place"), node, 0)` reduced to its range; the node's own level and its ancestors are summed; for `length < 8` the sum is divided by 2 toward zero.
  - `shift` (C4): continent draw + region draw, each −1 to 1, from `DetRandom::for_key(seed, index, of("seasons.shift"), node, base_good as u32)`.
  - `yield_permille` (G4): continent factor × region factor ÷ 1000, each `900 + (a + b) / 2` with `a`, `b` = `next_int(201)` from `DetRandom::for_key(seed, index, of("seasons.yield"), node, base_good as u32)`.
  - `released` (C5, G3): `target × Σ_{i<weeks_done} min(i + 1, length − i) ÷ Σ_{i<length} min(i + 1, length − i)`, rounded down; `released(target, length, length) = target`.
  - A facility's region is its node's `WorldLevel::Region` ancestor; a node with none uses its nation for both draws.

- [ ] **Step 1: Write the failing tests** in `calendar_tests.rs`:
  - `released_follows_the_triangle`: `released(100, 4, k)` for k = 0..=4 is 0, 16, 50, 83, 100; `released(72, 16, 8) = 36`; `released(7, 6, 6) = 7`.
  - `place_offsets_stay_in_range_and_follow_the_parents`: over a generated map, a village's offset for `length` 16 lies in −4..=4 and for `length` 4 in −2..=2; two villages under one region differ by at most 2.
  - `shift_and_yield_stay_in_range`: over 10,000 `(index, region)` pairs, shift in −2..=2 and yield in 810..=1210; the mean yield is within 5 of 1000.
  - `a_harvest_is_the_same_all_year`: for every turn of one harvest year `harvest()` returns the same `index`, `shift` and `yield_permille`; the next turn returns `index + 1`.
  - `a_season_that_crosses_the_new_year_keeps_its_index` (Review Focus 3): a southern temperate grain node; the index changes only at `base − lead` modulo 52, never at week 0 unless they coincide.
  - `south_is_half_a_year_later`: two nodes alike but for the hemisphere have base starts 26 apart.
  - `weeks_to_next_season_counts_down`: 0 in the first week of a season, 51 or 52 ± the change of shift a week later.
  - `a_good_without_a_row_has_no_season`.
- [ ] **Step 2: Run** `cargo test -p fes-sim seasons::`; all fail.
- [ ] **Step 3: Build** to the interfaces. `Calendar` is a service (not saved): every value is a function of the seed, the map and the turn.
- [ ] **Step 4: Run** the tests, commit.

---

## Task 3: Standing crop, release, home output, the start and the forecast (stage 1)

**Files:**
- Create: `engine/fes-sim/src/seasons/crops.rs` (component), `engine/fes-sim/src/seasons/harvest_system.rs` (system `seasons.harvest`), `engine/fes-sim/src/seasons/forecast.rs`
- Modify: `engine/fes-sim/src/agents/production/job.rs`, `production/job/output.rs`, `production/mod.rs` (a seasonal facility's output goes to its crop)
- Modify: `engine/fes-sim/src/economy/pricing/mod.rs` (`grow_at_home`), `economy/household_cash.rs` (home crop columns, version +1)
- Modify: `engine/fes-sim/src/agents/start/balances.rs` (G8), `engine/fes-sim/src/agents/module.rs` (register)
- Modify: `engine/fes-sim/src/stats/news.rs` (two news kinds)
- Test: `engine/fes-sim/tests/seasons_harvest.rs` (new), `tests/old_save.rs`

**Interfaces:**
- Consumes: `Calendar` (Task 2), `GameDatabase::is_seasonal`.
- Produces:
  ```rust
  /// `agents.standing_crops`, version 1. Rows follow the facility index.
  pub struct StandingCrops { /* per facility: growing lots and the harvest in progress */ }
  impl StandingCrops {
      pub fn grow(&mut self, facility: usize, good: i32, units: i64, cost: i64);
      pub fn growing(&self, facility: usize, good: i32) -> i64;
      /// Fixes the target of every growing lot (`units × yield ÷ 1000`, rounded down) and empties the crop.
      pub fn begin(&mut self, facility: usize, harvest: i32, yield_permille: i32);
      /// Units and cost of each good due by the end of season week `weeks_done`, less what was released.
      pub fn take_due(&mut self, facility: usize, length: i32, weeks_done: i32) -> Vec<(i32, i64, i64)>;
  }
  pub struct HarvestNamed { pub region: i32, pub base_good: i32, pub harvest: i32, pub yield_permille: i32 }   // event
  pub struct HarvestForecast { pub region: i32, pub base_good: i32, pub harvest: i32, pub shift: i32, pub band: Band } // event
  pub enum Band { Poor, Fair, Good }   // yield under 950, 950 to 1050, over 1050
  ```
- A facility is seasonal when any output of its recipe is a seasonal good; its calendar is that good's at the facility's node.

- [ ] **Step 1: Write the failing tests** in `tests/seasons_harvest.rs`:
  - `a_seasonal_farm_puts_nothing_on_the_market_outside_its_season`: over the weeks before the season its market lots do not grow, its crop does, and it pays the same wages and upkeep as an unseasonal copy of itself (G1, G2).
  - `the_harvest_is_the_crop_times_the_yield`: the units released over a season sum to `crop × yield ÷ 1000` rounded down per good and grade, week by week as `released` gives (G3).
  - `what_grows_in_the_season_waits_for_the_next_harvest`: units grown during the season are in the crop after it, not in this harvest.
  - `an_unaided_week_grows_less`: with the aid redesign's rule, a week without the aid adds less (or a lower grade) to the crop (G2).
  - `production_is_counted_in_the_week_of_release`: `production_evidence` has no output observation for the farm in a growing week and has one in a release week (G3).
  - `a_crop_is_not_stock`: a bankruptcy seizure, a bank's collateral count and the spoilage pass do not see the crop (G2).
  - `home_produce_follows_the_calendar`: a village's `home_grown` of `produce` rises only in its season; cheese rises every week (G7).
  - `a_new_world_starts_mid_year`: at turn 0 each seasonal farm holds `weekly output × weeks since its last season began` (0 to 51 weeks), a farm inside its season has a harvest in progress with the right units already released, and every grain market holds `yearly harvest × weeks to the next season ÷ 52` of the farms that sell there (G8, D11).
  - `a_bad_year_is_named_and_forecast`: a region whose yield is under 880 gets one `HarvestNamed` news of kind drought in the week its harvest year begins; 8 weeks before its earliest season a `HarvestForecast` carries the exact shift and the band (G5, G6).
  - In `tests/old_save.rs`, `a_save_from_before_seasons_runs_a_year` (Review Focus 6): a fixture save loads with empty crops, releases nothing until its first full harvest year, and runs 52 turns.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Crop component and the production hook.** In `emit_costed` a seasonal facility's units and their cost go to `StandingCrops::grow`; nothing is consigned or stored, the output-room check is skipped, and the wage basis (`handed`, `output_capacity`) counts the grown units as handed.
- [ ] **Step 4: `seasons.harvest`**, phase `Production`, order `sim_order::EARLY`: for each seasonal facility, `begin` in the first week of its season, then `take_due` and send the units through the same consign-or-store path a run's output takes, with the cost as its basis, and record the production observation.
- [ ] **Step 5: Home output.** `HouseholdCash` gains `home_crop`, `home_target`, `home_released` per cell; `grow_at_home` adds to `home_crop` for a seasonal home good and releases into `home_grown` as Step 4 does, with the village's calendar.
- [ ] **Step 6: The start, the news and the forecast.** One forecast and one name per region, good and harvest.
- [ ] **Step 7: Run** the tests and `cargo test -p fes-sim --test systems_production --test living_start --test start_spawn`, commit.

---

## Task 4: Spoilage everywhere (stage 1)

**Files:**
- Create: `engine/fes-sim/src/seasons/spoilage.rs`
- Delete: `engine/fes-sim/src/economy/pricing/decay.rs`; replace `engine/fes-sim/tests/stock_decay.rs` with `tests/spoilage.rs`
- Modify: `engine/fes-sim/src/economy/pricing/reprice.rs`, `economy/markets.rs` (`good_spoil` in place of `good_raw` for loss), `agents/input_store.rs`, `agents/intermediation/agency/offer.rs`, the carriage and cart sites of Task 0's list, `stats/losses.rs` (one new cause)

**Interfaces (produces):**
- `pub fn spoil_loss(units: i64, permille: i32, elapsed: i32, rng: &mut DetRandom) -> i64`: applies `elapsed` weekly steps; each step loses `units × permille ÷ 1000` rounded down, plus one more unit with a chance of the remainder in permille.
- `InputStore::spoil(&mut self, facility: usize, good: i32, units: i64) -> Vec<InputLot>` (oldest lots first).
- `CarryingLossCause::StoreSpoilage`.
- Random keys: `DetRandom::for_key(seed, turn, of("seasons.spoil"), entity, good as u32)` with the cell, the facility or the load as `entity`.

- [ ] **Step 1: Write the failing tests** in `tests/spoilage.rs` and beside `spoil_loss`:
  - `whole_lots_lose_the_rate`: 1000 units at 80‰ lose 80; at 250‰ over 2 turns lose 437 or 438 (250, then 187 or 188).
  - `small_lots_lose_the_rate_on_average`: 5 units at 80‰ over 10,000 keys lose 0 or 1, with a mean of 0.4 ± 0.02.
  - `a_good_at_zero_never_spoils`; `grain_loses_a_thousandth`.
  - `there_is_no_cover`: a market with one week of demand in fish still loses a quarter.
  - `a_slow_market_loses_as_much_as_a_weekly_one` (Review Focus 2): the same stock in a market repricing every 4 turns and in one repricing weekly differs by at most one unit per lot after 4 turns.
  - `what_is_bought_this_week_does_not_spoil` (R7): units households take in a pass are not in that pass's loss.
  - `the_input_store_spoils`: a salter's stored fish loses 250‰ a week, booked as `StoreSpoilage` against the facility; its stored salt loses nothing.
  - `a_load_on_the_road_spoils_by_the_week`: fish carried for 2 turns arrives with 437 or 438 of 1000 lost, booked on the path Task 0 found.
  - `a_crop_does_not_spoil` (G2).
  - `the_seller_expects_the_loss`: `MarketTerms::sales` for fish with 1 week on the shelf plans 750 of 1000 units sold.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.** In `step_cell` the loss is `spoil_loss` on the cell's physical units by the good's rate, booked exactly as the decay it replaces. The input store spoils once a week after the production job has drawn its inputs. Each site of Task 0's list takes its rate from `spoil_permille` and nothing else; a rate key that a site had of its own is removed from config and data.
- [ ] **Step 4: Run** the tests and `cargo test -p fes-sim --test systems_pricing --test input_store --test bulk_carriage`, commit.

---

## Task 5: Fresh first (stage 1)

**Files:**
- Create: `engine/fes-sim/src/economy/pricing/fresh.rs`, `engine/fes-sim/src/economy/pricing/fresh_tests.rs`
- Modify: `engine/fes-sim/src/economy/pricing/consumption.rs` (`Scratch.group_mul`, `wish`), `economy/pricing/mod.rs` (`scratch`)
- Test: `engine/fes-sim/tests/fresh_first.rs` (new), `tests/requests_town.rs`, `tests/start_demand.rs`

**Interfaces (produces):**
```rust
/// F2: 1000 while `ratio ≤ 1000`, 0 from `premium`, a straight line between.
pub fn fresh_share_permille(ratio_permille: i64, premium_permille: i64) -> i64;
/// The fresh good's price over its anchor, divided by the same of the preserved goods averaged by shelf units.
/// `None` when no preserved unit is on the shelf.
pub fn price_ratio_permille(fresh: (i64, i64), preserved: &[(i64, i64, i64)]) -> Option<i64>;
/// Multipliers (permille) for the fresh and the preserved members: `need × share ÷ fresh weight` and `need × (1000 − share) ÷ preserved weight`.
pub fn group_mul_permille(fresh_weight: i64, preserved_weight: i64, share_permille: i64) -> (i64, i64);
```
- `Scratch.group_mul: Vec<i64>` per cell, raw Fx, `Fx::ONE` for a good in no group; `wish` multiplies `weekly_base` by it.
- A base good's price ratio in a market is its grade cells' `price ÷ anchor` averaged by shelf units (the lowest grade's when the shelf is empty). A weight is the sum of `base_demand` over the grades loaded in the era.
- Cases: no preserved unit on the shelf → share 1000; no fresh cell in the market → share 0; preserved weight 0 (no preserved good loaded) → the fresh good keeps multiplier `Fx::ONE`.
- `demand_forecast::at_anchor` and the start solver keep every multiplier at `Fx::ONE`: the start is sized from the data's weights (F5, F6).

- [ ] **Step 1: Write the failing tests:**
  - `fresh_tests.rs`: `the_share_is_a_straight_line` (800 → 1000, 1000 → 1000, 1250 → 500, 1500 → 0, 2000 → 0); `multipliers_keep_the_need` (weights 15 and 20: share 1000 → (2333, 0); 500 → (1166, 875); 0 → (0, 1750); in each case `15 × fresh + 20 × preserved` is within 20 of 35,000); `the_ratio_weighs_preserved_goods_by_the_shelf` (fresh 12 over 10; preserved (8, 10, 30) and (11, 10, 10) → 1200 × 1000 ÷ 875 = 1371).
  - `tests/fresh_first.rs`: `cheap_fresh_fish_empties_the_salt_fish_wish` (fresh at its anchor, salt fish at its anchor: households wish 35 a village of fish and none of salt fish, scaled as today's wishes are); `dear_fresh_fish_moves_the_wish_to_salt_fish` (fresh at 1.5 times: the other way round); `each case of a missing member` (Review Focus 4, three tests); `a_good_outside_the_groups_is_untouched` (bread, cheese); `home_produce_is_eaten_before_bought_greens` (F4).
  - `tests/requests_town.rs`: `a_town_does_not_ask_for_a_preserved_good_nobody_wishes_for`.
  - `tests/start_demand.rs`: `the_start_counts_fish_at_fifteen_and_salt_fish_at_twenty`.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.** `scratch` fills `group_mul` per market from the prices and shelves at the start of the pass.
- [ ] **Step 4: Run** the tests and `cargo test -p fes-sim --test systems_pricing --test household_reach --test economy_health`, commit.

---

## Task 6: Price history, the offer and the dealer (stage 1, R5 only)

**Files:**
- Create: `engine/fes-sim/src/seasons/price_history.rs`, `engine/fes-sim/src/seasons/offer.rs`
- Modify: `engine/fes-sim/src/economy/pricing/reprice.rs` (`step` takes the offer), `economy/markets.rs` (`WholesaleProjection`, `WholesaleBids::for_capacity`)
- Test: `engine/fes-sim/tests/seasons_offer.rs` (new), `tests/opening_wholesaler.rs`

**Interfaces (produces):**
```rust
/// `economy.price_history`, version 1: per cell the price of each of the last 52 weeks.
pub struct PriceHistory { /* ring per cell, weeks filled */ }
impl PriceHistory {
    pub fn record(&mut self, cell: usize, turn: i32, price: i32);
    pub fn a_year_before(&self, cell: usize, turn: i32) -> Option<i32>;   // the price at `turn − 52`
    /// R6: last year's price for that week; without a year of history, the anchor raised by
    /// `(storage + spoil) permille` for each week since the node's last season ended.
    pub fn expected(&self, cell: usize, turn: i32, fallback: Fallback) -> i32;
}
pub struct Fallback { pub anchor: i32, pub storage_permille: i32, pub spoil_permille: i32, pub weeks_since_season: i32 }
/// R5: `stock ÷ max(weeks_to_next_season, min_weeks)`.
pub fn kept_offer(stock: i64, weeks_to_next_season: i32, min_weeks: i32) -> i64;
```
- `reprice::step` gains `offer: Option<i64>`: when `Some`, the supply read is `supply + offer` instead of `supply + stock × stock_pressure`.
- A cell uses the offer when its good is seasonal and its `spoil_permille` is at most `seasons.keep_spoil_permille`. The cell's offer is the sum over its lots of each owner's offer; an owner that is not a house uses `kept_offer`. Houses are Task 7's.
- The dealer's projected price for a clearing week `w` in a cell of a seasonal good or of a food group is `expected(cell, w, …)`.
- A dealer's room at a market is also at most `capacity − titled units there` and `capacity × storage.party_share_permille − the dealer's own titled units` (D3).

- [ ] **Step 1: Write the failing tests:**
  - Unit: `kept_offer(1200, 30, 4) = 40`; `kept_offer(1200, 2, 4) = 300`; `expected` returns the recorded price after 52 records and the fallback before (anchor 100, storage 3, spoil 1, 10 weeks → 104).
  - `tests/seasons_offer.rs`: `a_grain_glut_does_not_crash_the_price` (a market given a year's grain at once, 46 weeks before the next season: after 4 price steps the price is above 0.8 of the anchor; the same test with the offer off falls below it); `produce_is_priced_on_its_whole_stock` (R5 does not apply); `history_is_saved_and_loaded`.
  - `tests/opening_wholesaler.rs`: `a_dealer_pays_more_at_harvest_when_last_year_rose` (history with the price 13 weeks on at twice today's: the bid for grain is higher than with a flat history); `a_dealer_does_not_hold_fish` (at 250‰ a week the same history does not raise the bid for more than one week of sales); `a_dealer_stops_at_its_share_of_the_warehouse`.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.** `PriceHistory::record` is called once per cell per price step, for each elapsed week.
- [ ] **Step 4: Run** the tests and `cargo test -p fes-sim --test systems_pricing --test wholesaler_settlement --test price_gap_band`, commit.

---

## Task 7: The manor (stage 2)

**Files:**
- Create: `engine/fes-sim/src/agents/manor.rs`, `engine/fes-sim/src/agents/manor_tests.rs`
- Modify: `engine/fes-sim/src/agents/facilities.rs` (`OWNER_HOUSE`), `agents/production/upkeep.rs`, `production/mod.rs`, `agents/start/spawn.rs` (or `facilities.rs::spawn`), `seasons/offer.rs` (a house's offer), views that print an owner
- Test: `engine/fes-sim/tests/manor.rs` (new), `tests/coin_conservation.rs`

**Interfaces (produces):**
```rust
pub const OWNER_HOUSE: i32 = -3;   // operated by the house seated at the facility's node (`fief_purse`)
/// D1: permille of the full wage a house's facility pays, split as (corvée part, free part).
pub fn wage_mix(wage: i64, bound_permille: i64, corvee_permille: i64) -> (i64, i64);
/// M4: how many of a village's `primary` facilities its lord operates.
pub fn manor_count(primary: usize, bound_permille: i64) -> usize;
pub enum Habit { Calculating, Customary, OpenHanded }
pub fn habit(seed: u64, house: i32, config: &SimulationConfig) -> Habit;   // det_hash, stream "manor.habit"
/// M8: units of `stock` a house offers this week.
pub fn house_offer(habit: Habit, pressed: bool, stock: i64, kept: i64, later_beats_today: bool) -> i64;
```
- `wage_mix(50, 800, 250) = (10, 10)`; `wage_mix(50, 0, 250) = (0, 50)`; `wage_mix(50, 1000, 250) = (12, 0)`.
- `manor_count(n, b)` is `n × b ÷ 1000` rounded half up, at least 1 when `n > 0` and `b > 0`: `(3, 800) = 2`, `(2, 800) = 2`, `(1, 200) = 1`, `(4, 0) = 0`.
- `house_offer`: pressed or open-handed → `stock`; customary → `kept`; calculating → 0 when `later_beats_today`, else `stock`. `later_beats_today` is `PriceHistory::expected` for some later week before the next season, less storage and spoilage to that week, above today's price. A house is pressed when its purse is under `manor.pressed_weeks` times this week's wage bill of its facilities plus its weekly spending.
- In the wage path, for a facility with `OWNER_HOUSE`:
  1. Before wages, accrued wages of that facility are paid oldest first from its cash (M5 arrears).
  2. A shortfall for this week's wages is drawn from `Account::Noble(house)` as far as the purse goes.
  3. The wage is `wage_mix` of the bound share of its node; DEC-077's away share is taken from the free part only (M9).
  4. What is still unpaid accrues as today. The bankruptcy counter stays 0.
  5. Cash above the dividend buffer goes to `Account::Noble(house)` as `TransferKind::Dividend`.
- For a seasonal facility of any owner the dividend buffer is `max(dividend_buffer_weeks, 52)` weeks (D6).
- At world start, after facilities are placed and before balances: in each village, of its `IndustryTier::Primary` facilities that are NPC-owned, ungrouped and not `state_owned`, the first `manor_count` in facility order become `OWNER_HOUSE`.

- [ ] **Step 1: Write the failing tests:**
  - `manor_tests.rs`: the vectors above; `habits_follow_the_shares` (over 10,000 houses: 50 ± 2%, 30 ± 2%, 20 ± 2%); `house_offer` for each habit and for a pressed house.
  - `tests/manor.rs`: `a_lord_runs_most_of_a_bound_village` (free share 200‰: of 3 primary facilities 2 are the house's; in a city none); `a_house_farm_pays_the_corvee_mix` (the wage the households get is 40% of the same farm's in other hands, and none of the corvée part leaves for the towns); `a_freed_village_pays_in_full` (Review Focus 1); `the_purse_carries_the_lean_months` (a grain farm with no cash pays its wages from the purse for 40 weeks and is not bankrupt); `an_empty_purse_owes_arrears_and_harvest_pays_them_first` (Review Focus 5); `harvest_money_reaches_the_purse`; `a_house_farm_pays_tax_like_any_other` (M3); `a_pressed_house_sells_everything`; `a_calculating_house_waits_for_a_better_week`; `a_seasonal_farm_in_private_hands_keeps_a_year_of_costs`.
  - `tests/coin_conservation.rs`: the existing year-long conservation test passes with manors on.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.** Keep the corvée arithmetic in `manor.rs`; `upkeep.rs` calls it. The influence count of DEC-058 treats a house's facility as it treats an NPC's.
- [ ] **Step 4: Run** the tests and `cargo test -p fes-sim --test systems_production --test utilisation_wages --test start_spawn --test start_money`, commit.

---

## Task 8: Standing (stage 3)

**Files:**
- Create: `engine/fes-sim/src/agents/standing/mod.rs` (component and arithmetic), `standing/system.rs` (system `agents.standing`), `standing/money.rs` (gift, loan, sponsorship), `standing/tests.rs`
- Modify: `engine/fes-sim/src/agents/income_tax.rs` (note the tax), `agents/requests/settle.rs` (note a request met), `agents/module.rs`, `commands/player_command.rs`, `commands/mod.rs`, new `commands/patronage.rs`, `scenario/script.rs` (one action)
- Test: `engine/fes-sim/tests/standing.rs` (new), `tests/serde_roundtrip.rs`

**Interfaces (produces):**
```rust
/// `agents.standing`, version 1. A row per (house node, party) that ever gained.
pub struct StandingTable { /* BTreeMap<(i32, Account), Row>; per house: last year's tax receipts */ }
impl StandingTable {
    pub fn standing(&self, house: i32, party: Account) -> i32;          // 0..=1000
    pub fn average(&self, house: i32, party: Account) -> i32;           // mean of the last 52 weekly samples (P4)
    pub fn note_tax(&mut self, house: i32, party: Account, coins: i64); // before any relief
    pub fn note_job_weeks(&mut self, house: i32, party: Account, jobs: i64);
    pub fn note_request(&mut self, house: i32, party: Account);
    pub fn adjust(&mut self, house: i32, party: Account, delta: i32);   // gifts and the scenario action (P7)
}
pub fn party_of(world: &WorldState, account: Account) -> Option<Account>;   // D9
pub fn yearly_gain(tax: i64, job_weeks: i64, requests: i64, loan: i64, c: &SimulationConfig) -> i64;
pub fn after_a_year(standing: i64, gain: i64, keep_permille: i64) -> i64;
pub enum PlayerCommand { /* … */ Donate { house: i32, coins: i64 }, LendToHouse { house: i32, coins: i64 }, Sponsor { house: i32, privilege: PrivilegeKind }, EndSponsorship { house: i32, privilege: PrivilegeKind } }
```
- `yearly_gain = tax ÷ 100 + job_weeks ÷ 52 ÷ 10 + 20 × requests + loan ÷ 200`, each division rounded down; `after_a_year = (standing + gain) × 900 ÷ 1000`, kept in 0..=1000.
- Dominion: tax paid at a node counts in full for each house of that node's `tax_shares` (village lord, city holder, crown). Job-weeks are `level × policy.jobs_per_facility_level` of the party's facilities at nodes under the house, added each week. A request counts for the house that paid for it.
- `agents.standing`, phase `Finance`, after `agents.income_tax`: every week it stores one sample per row and adds job-weeks; at the new year it applies `after_a_year` and clears the year's notes, then pays loan interest and due principal.
- Gift: `transfer(Player → Noble(house))`, then `adjust(+coins ÷ patronage.gift_coins)`.
- Loan: at most the house's tax receipts of last year less what it already owes this way; `patronage.loan_years` years; interest each new year at half the base rate NPC facility loans pay; a house that cannot pay accrues the amount.
- Sponsorship: Task 9 prices and uses it; this task stores the pledge and collects it each new year, and ends it when it is not paid.

- [ ] **Step 1: Write the failing tests:**
  - `standing/tests.rs`: `yearly_gain(3333, 0, 0, 0) = 33`; `yearly_gain(0, 52 × 333, 0, 0) = 33`; `yearly_gain(0, 0, 2, 1000) = 45`; `after_a_year(0, 50) = 45`, `(45, 50) = 85`; fifty years at a gain of 50 end at 441; `after_a_year(990, 500) = 1000`; the 52-week average of a row that jumps from 0 to 520 is 10 a week later.
  - `tests/standing.rs`: `tax_counts_for_every_house_above_the_node` (a player facility in a village pays 1,000 of tax: the village lord, the city holder and the crown each note 1,000; a house elsewhere none); `jobs_count_by_level`; `a_met_request_counts_for_the_house_that_paid`; `a_gift_moves_coins_and_standing` (2,500 coins → +50, the purse +2,500, the player −2,500); `a_gift_does_not_win_a_privilege_at_once` (the average lags, P4); `a_loan_is_limited_and_repaid` (limit, yearly interest, principal after 5 years, +1 per 200 a year while it stands); `a_house_that_cannot_repay_owes_it`; `an_npc_group_earns_by_the_same_rules`; `a_lone_merchant_earns_none`; `the_scenario_action_moves_standing_and_free_play_never_does` (P7); `standing_is_saved_and_loaded`; `an_old_save_has_no_standing`.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.**
- [ ] **Step 4: Run** the tests and `cargo test -p fes-sim --test player_commands --test scenario_script --test requests_town --test serde_roundtrip`, commit.

---

## Task 9: Privileges (stage 3)

**Files:**
- Create: `engine/fes-sim/src/agents/standing/privileges.rs`, `standing/privileges_tests.rs`
- Modify: `agents/standing/system.rs` (the yearly grant), `agents/production/upkeep.rs` (corvée grant), `agents/income_tax.rs` or where `collect_tax` splits the shares (tax relief), `economy/markets/commissions.rs`, `economy/markets/storage.rs`, `agents/intermediation/agency/offer.rs` (guild favour), `commands/licenses.rs` (licence price), the carriage dispatch order and Plan 4m's sale of mining rights (see Step 4)
- Test: `engine/fes-sim/tests/privileges.rs` (new)

**Interfaces (produces):**
```rust
pub enum PrivilegeKind { CorveeGrant, TaxRelief, GuildFavour, RoyalFavour, TradePriority }
pub struct Grant { pub house: i32, pub kind: PrivilegeKind, pub party: Account, pub sponsored: bool }
impl StandingTable {
    pub fn holds(&self, house: i32, kind: PrivilegeKind, party: Account) -> bool;
    pub fn grants(&self) -> impl Iterator<Item = &Grant>;
}
/// Which house grants a kind at a node: the village lord, the city holder or the crown (P5).
pub fn grantor(nobles: &NobleState, nodes: &NodeTable, node: i32, kind: PrivilegeKind) -> Option<i32>;
/// P3: what a sponsorship costs a year.
pub fn sponsor_price(world: &WorldState, house: i32, kind: PrivilegeKind, party: Account, c: &SimulationConfig) -> Option<i64>;
pub struct PrivilegeGranted { pub grant: Grant }   // event
pub struct PrivilegeLapsed { pub grant: Grant }    // event
```
- Yearly grant, after standing is updated: for each house and kind it can grant, the parties whose 52-week average is at the threshold, highest first (ties by `Account` order), up to `per_house`; a grant lasts until the next new year. A sponsored grant is beside that count, one per kind and house, only for the first three kinds.
- Effects:
  - **Corvée grant:** in a village whose lord granted it, the party's first facility in facility order pays `wage_mix` on one level's share of its wage bill (`1 ÷ level`), full wage on the rest.
  - **Tax relief:** the granting house's own share of the party's tax at its nodes is multiplied by `privilege.tax_relief_permille`; the rest of that share stays with the payer. `note_tax` gets the amount before relief.
  - **Guild favour:** in the granting city the party's commission and storage rates are multiplied by `1000 − privilege.guild_favour_permille`, in the projection and in the charge; its warehouse share limit is `storage.favoured_share_permille`.
  - **Royal favour:** the party pays `privilege.licence_permille` of the price of that nation's licences; it is served first when Plan 4m sells mining rights.
  - **Trade priority:** the same for international and intercontinental licences; when carriage across that nation's border is short, the party's loads are dispatched first.
- `sponsor_price` is `patronage.sponsor_multiple ×` last year's saving had the party held it: corvée grant, `52 ×` the corvée saving on one level's wage bill; tax relief, the relieved part of last year's tax; guild favour, the cut part of last year's commission and storage there. `None` for the two crown kinds.

- [ ] **Step 1: Write the failing tests:**
  - `privileges_tests.rs`: `the_highest_average_wins_the_last_place`; `ties_break_by_account_order`; `a_sponsored_grant_is_beside_the_count`; `the_crown_kinds_cannot_be_sponsored`; `grantor` for a village, a city and a nation node.
  - `tests/privileges.rs`: `a_corvee_grant_cuts_one_levels_wages` (a level-2 player farm in a village at 800‰ bound: wage bill 100 → 50 × 0.4 + 50 = 70); `tax_relief_halves_only_the_grantors_share` (tax 1,000, shares 100 each: the granting village lord gets 50, city and crown 100 each, the payer keeps 50, the standing note is 1,000); `guild_favour_cuts_fees_in_that_city_only`; `a_favoured_party_may_hold_forty_percent`; `royal_favour_halves_a_licence`; `trade_priority_halves_an_international_licence`; `a_grant_ends_when_the_average_falls` (`PrivilegeLapsed`); `a_sponsor_pays_three_years_of_saving_each_year`; `an_unpaid_sponsorship_ends`; `grants_are_saved_and_loaded`.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build** the grant and the first four effects.
- [ ] **Step 4: The two hooks that depend on other plans.** If the base has a queue or an order in which mining rights are sold, put royal-favour holders first, with a test `a_favoured_party_is_first_for_a_mining_right`. If the carriage dispatch has an order among loads competing for capacity on a lane, put trade-priority holders first on lanes that cross the nation's border, with a test `a_priority_load_goes_first_when_carriage_is_short`. If either is absent, do not invent one: name the gap in the commit body and tell the Planner.
- [ ] **Step 5: Run** the tests and `cargo test -p fes-sim --test policy_commands --test supply_dispatch --test tax_books_sites`, commit.

---

## Task 10: Views and commands for the web (stage 1 for calendar and crop; 3 for the rest)

**Files:**
- Modify: `engine/fes-sim/src/views.rs` (or a new `views/seasons.rs`, `views/patronage.rs`), `engine/fes-wasm/src/lib.rs`
- Test: `engine/fes-sim/tests/views_web.rs`, `tests/js_safe_integers.rs`, `engine/fes-wasm/tests/node.rs`

**Interfaces (produces):**
- `calendar_view(sim, node) -> Vec<SeasonRow { good, start_week, length, weeks_to_start, in_season }>`
- `forecast_view(sim, region) -> Vec<ForecastRow { good, shift, band }>`: rows exist from the forecast week to the end of that season.
- `crop_view(sim, facility) -> Vec<CropRow { good, growing, target, released }>` for the player's own facilities.
- `standing_view(sim) -> Vec<StandingRow { house, standing, average, gain_this_year }>` for the player.
- `privilege_view(sim) -> Vec<PrivilegeRow { house, kind, threshold, held, sponsored, sponsor_price, places, holders }>`.
- The four commands of Task 8 through the wasm command path, with the same preview-equals-applied behaviour as other player commands.

- [ ] **Step 1: Write the failing tests:** one per view asserting the fields above against a world set up as in Tasks 3 and 9; every number is JS-safe; `preview_equals_applied` covers `Donate`, `LendToHouse` and `Sponsor`.
- [ ] **Step 2: Run, build, run again,** then `cargo test -p fes-wasm`, commit.

---

## Task 11: Forecast checks (stage by formula)

**Files:**
- Create: `engine/fes-forecast/src/season_price.rs` (F10, F11, F16), `engine/fes-forecast/src/manor_cash.rs` (F13, F14)
- Modify: `engine/fes-forecast/src/fresh_share.rs`, `standing.rs` (read the placeholders from the data), `report.rs`, `lib.rs`
- Modify: `Docs/superpowers/specs/2026-12-12-formula-checks-design.md` and `.ko.md` (sections 5.15 to 5.19)
- Test: `engine/fes-forecast/tests/season_price.rs`, `tests/manor_cash.rs`

Needs the formula-check branch (`claude/formula-checks-f8`) merged into the base; if it is not, stop and ask the Planner.

**Interfaces (produces), each printed per era by `fes-forecast check` with a CSV section of its own:**
- **F10** `price_path(climate, good) -> [f64; 52]`: the price ratio to the anchor when a holder is indifferent between selling now and a week later: it rises by `storage + spoil` a week from the season's end to the next season's start, and its level is set so that the year's sales at those prices equal the harvest (demand by F1's curve). Prints the low, the high and their ratio.
- **F11** `preserving_margin(recipe, climate)`: the recipe's margin when it buys fresh at F10's seasonal low and sells at the mean of F10's lean weeks, against the margin at base prices.
- **F13** `purse_low(climate)`: a house with one grain farm and one produce farm at the data's wages: the lowest purse between harvests in weeks of outgoings, starting from `start.noble_purse_weeks`.
- **F14** `village_cash(bound_share)`: a village household's yearly income (wage mix, plot sales at F10's prices, DEC-077) against the cost of its necessities at base prices; prints the ratio for bound shares 800, 500 and 0‰.
- **F16** `weather()`: the share of harvests under 880‰ and over 1130‰ (exact, from the distribution of G4) and the isolated price in a drought year from F1's curve.
- **F12, F15:** the placeholders hard-coded in the tool are read from `goods.csv`, `harvest.csv`, `food_groups.csv` and `config.csv`.

- [ ] **Step 1: Write the failing tests** with hand-computed cases: a path with storage 3‰ and spoil 1‰ over 46 lean weeks rises by `1.004^46 = 1.2016`; with spoil 80‰ and a 16-week season it rises by `1.083^36`; `weather()` gives the two shares from the 201 × 201 grid of G4 (compute them in the test by enumeration and compare with the closed form the module uses); `village_cash(0)` equals the unbound income; `purse_low` of a house with no farm is its starting purse less spending.
- [ ] **Step 2: Run, build, run again.**
- [ ] **Step 3: Run** `fes-forecast check` on both data sets, paste the new sections' lines into the commit body, add the five spec sections, commit. Do not change any placeholder.

---

## Task 12: The acceptance run and the records (stage 1)

**Files:**
- Create: `engine/fes-sim/tests/seasons_three_years.rs`
- Modify: fixtures re-recorded by `fes-golden`; `Docs/GDD/03_Decisions.md` and the GDD pages that describe harvest, storage, nobles and influence

- [ ] **Step 1: Write the test** `three_years_of_seasons_hold_together`, for `data/free` and `data/fullscale`, 156 turns, asserting each week: no money residual (the check of `tests/coin_conservation.rs`); no negative stock, crop, store or purse other than through an `Accrual`; and at the end: no city market had the lowest grade of `grain`, `flour`, `bread` or `porridge` sold out for more than 8 weeks in a row; every seasonal farm released a harvest in each full harvest year; no house facility is bankrupt. Put the full-scale case in the nextest full-scale group.
- [ ] **Step 2: Run it.** A failure is a bug to fix in the task that owns the rule (name it in that fix's commit), not a number to tune. If it cannot pass without changing a placeholder, stop and bring the Planner the week, the node and the figure.
- [ ] **Step 3: Run the full suite** from `engine/` and the package gate. Re-record the fixtures; list every changed expectation in the commit body.
- [ ] **Step 4: Decisions.** Add one decision each for: the harvest calendar and forecast; spoilage by good and the end of `market.decay`; fresh first and the three food groups (with fish at 15); the manor (house as operator, the corvée wage mix, DEC-077 on the free part only); standing; the five privileges. Each names the spec and this plan and the departures D1 to D11 that apply. Update the GDD pages that the decisions change.
- [ ] **Step 5: Commit.** Do not push.

---

## Planner checks (not builder tasks)

- After Task 1: the climate map by continent is shown to the user before Task 2 starts.
- After Task 5: run F12 on the base's data with the tool reading the data (Task 11 may be pulled forward for this) and compare with the spec's F5 table.
- After Task 7: F13 and F14 before the acceptance run. If F14 says a bound village cannot buy its necessities, the user decides the corvée wage before Task 12.
- After Task 9: F15 with the tax and jobs of a typical operator measured from a 1-year run.
- After Task 12: the spec's section 10 is rewritten with what is now known, and the on-hold list is offered to the user again.
