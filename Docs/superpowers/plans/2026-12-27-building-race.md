> **Built right before the balance patch stage, and not before (user, 2026-12-27).** Until then this is a document only. The user confirmed this plan on 2026-12-27.

# The building race and works that buy their stone: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Roles, reviews and gates: `AGENTS.md`, `Docs/superpowers/agent-rules.md`.

**Goal:** every public work buys its material on the market and hires hands week by week, and lords build temples, walls, checkpoints, villas and castles by their character.

**Architecture:** a work under way carries a small site: what has been delivered and how many weeks of work are done. One system in the production phase lets every site buy, order, pay and move on. The five buildings are new kinds of today's works, so tiles, holder, level and condition are there already. What a building does is a small pure function of the summed condition of its levels, read at the one place where the figure, the tax, the gate or the splendour is worked out. Coins move only by `transfer`.

**Tech stack:** Rust, `engine/` (fes-data for keys and the table of buildings, fes-sim for rules). No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-27-building-race-design.md` (approved 2026-12-27). Rule names such as BM2 are its names. The spec holds the rule; this plan holds files, names, values left open there, and tests. Read both.

Korean copy: `2026-12-27-building-race.ko.md`.

## Global constraints

- Three plans go before parts of this one: `2026-12-27-participant-dispositions.md` ("the dispositions plan"), `2026-12-27-regional-guilds-opinion-hedge.md` ("the guild plan") and `2026-12-27-splendour-and-voice.md` ("the splendour plan"). The table of packages says which part.
- The global constraints of the dispositions plan hold here too: names looked up before the first task, placeholders in both `config.csv`, reactions read only stored figures, fixed point and ordered maps, no coin made or lost, no style for rows of the player, limits of `engine/clippy.toml`, a failing test first, short tests, one commit a task, one pull request a package.
- Names below were read on 2026-12-27 on `6dbac7c4`.
- Every key and value stands in section 8.9 of the spec. Keys become `config.buildings: BuildingRules` in `fes-data/src/config/buildings.rs`, one `i64` a key. Refused: weeks under 1, `building.royal_scale` under 1, `site.price_cap_permille` under 1000, any other `_permille` outside 0 to 1000.
- Money growth, base rate, minting, debasement, bond limit and order of service read no building (D10).
- `world.works` goes from version 1 to 2 once for the whole stage; new sections keep version 1 until this plan is joined.
- The pantheon mod (8.10) is not built, and no field or switch is made for it. All that a temple does stands in `agents/buildings/temple.rs`.

**Gates** as in the dispositions plan. A task's own run is `cargo nextest run -p fes-sim --all-features <name>` from `engine/`, with the name of its test file. Tests that state an old rule are changed in the task that changes the rule, and named in its report.

## Packages

| Package | Tasks | Spec | Needs |
|---|---|---|---|
| A The site | K1, K2 | BM1-BM4 | dispositions plan 1-8; **goes before its Tasks 9 and 10** |
| B Orders of a site | K3 | BM2, RB3, RB5 | A; guild plan R3-R6 |
| C Buildings that serve | K4-K7 | BK1-BK4, BM5, BM6, BC1, BC5 | B; dispositions plan 9, 10; guild plan R9-R12; splendour plan S1-S3 |
| D Buildings that show | K8, K9 | BK5, BK6, BC2, BC3 | C; splendour plan S4 |
| E Views | K10 | 8.7 | D |
| F Whole world and texts | K11 | 9, 10 | all built |

A stands alone: nothing new is built, but stone gets a customer. It goes early so that the roads and farms of lords are written once. B makes the site a customer far away. C without D is a world of temples, walls and checkpoints and may stay so. The whole order of the stage: dispositions 1-8, **A**, dispositions 9-11, guild A, dispositions 12-14, the rest of the guild plan, **B**, the splendour plan, **C to F**.

## New files and shared state

| File | Holds |
|---|---|
| `buildings.csv` in both data sets, `fes-data/src/buildings.rs` | price, weeks, levels, weight and bill of each kind |
| `fes-data/src/config/buildings.rs` | the other keys of 8.9 |
| `fes-sim/src/world/works/site.rs` | `Site`, `Bill` and their arithmetic |
| `fes-sim/src/agents/sites.rs`, `sites/orders.rs` | the weekly system; the orders |
| `fes-sim/src/agents/buildings.rs` | section `agents.buildings`, strength, where a kind may stand, upkeep |
| `fes-sim/src/agents/buildings/{temple,wall,checkpoint,show}.rs` | what each kind does |
| `fes-sim/src/agents/local_rule/lists.rs` | the lists of BC1 and BC2 |
| `fes-sim/src/views/buildings.rs` | buildings, sites, chest, a house's next work |

| Struct | Column | Index | Task |
|---|---|---|---|
| `Work` | `site: Option<Site>` | - | K2 |
| `BuildingState` | `wages_week: Vec<i64>` | node | K2 |
| | `chest`, `chest_given`, `chest_paid: Vec<i64>` (the last two for the year) | account node | K5 |
| | `untolled_year`, `untolled_last: BTreeMap<u32, i64>` | tile | K6 |
| | `state_tax_year`, `state_tax_last: Vec<i64>` | node | K7 |
| `Request` | `poster: Poster::Site(i32)`; `chest_part: i64` | - | K3; K5 |

## Decided in this plan

The spec left these to the builder, or they came up while reading the code.

| # | Point | Decision |
|---|---|---|
| K-a | When the site acts | system `agents.sites`, production phase, `LATE - 1`: after production, before `RequestSystem`. The harvest is on the shelves, prices are not set yet, and the bid it leaves is read the same week |
| K-b | How far it progresses | in whole weeks of work. A week is done when the material for it lies there and its wages are paid whole; else what was bought stays and the week is tried again. So half its stone is at most half done, and no site is ready sooner than its weeks. After a rest it asks for one week's part, not for all it missed |
| K-c | Where it buys | as a workshop of the place does (`input_sources`): own market, then the markets above it, haul paid. Villages carry no lumber today, so with its own market alone no village could build. Any grade serves, the cheapest first, haul counted. Price and haul together stay under the cap; over it the site neither buys nor bids |
| K-d | What it orders | only what is missing in this reach: the part of the next four weeks of work, less what is on order. Reward by RB5. **Where the least reward is over the cap it orders nothing** and waits for a better price: the cap bounds every way to pay |
| K-e | Kind of payment | wages of a site `Construction`; material a new kind `SiteGoods`: a sale for the seller, no line of its own in the product. The product is counted from output here, and the stone is in the output of the yard already. Under `Construction` it would count twice. In the books of the builder both kinds are investment, not consumption. The kind also tells a house's stone from its silk (P-m of the dispositions plan) |
| K-f | Coins of the state | leave the treasury week by week. `raw_state_excess` takes off what open sites still need, so everybody who reads it sees what he sees today after the whole payment |
| K-g | Coins of the player | the command asks for the whole price on top of what his open sites still need, then he pays weekly, from his deposit or his coins like road upkeep. If he spends them elsewhere, the site rests |
| K-h | Coins of a house | what is above its keep. `set_aside` falls by what is paid and rises by what an order gives back |
| K-i | Hands | the week's wages of sites and buildings at a place, divided by its income per head: as many people as live on them. A resting site has none |
| K-j | Where nothing can come from | a kind is no candidate where a good of its bill has no market in reach. Else the coins would lie there for a year for nothing |
| K-k | Data sets whose tiles hold no roads | have no `Work` and so no site: paid whole as today |
| K-l | Bills | shares of the material half, in permille. Temple 500 cut stone, 300 brick, 200 lumber. Wall 800, 200 lumber. Checkpoint 600 brick, 400 lumber. Villa 500 brick, 300 lumber, 200 furniture. Castle 600 cut stone, 250 lumber, 150 furniture. Farmland and mine 600 lumber, 400 hand tools. Harbour 700 cut stone, 300 lumber. Road, paving, highway 1000 cut stone. Units rounded to nearest, at least 1 |
| K-m | One version for `world.works` | **correction of 8.8**, which speaks of version 3: the site comes first, so version 2 holds site, house holder and the five kinds. An open work of version 1 was paid whole; it gets no site and ends in its week |
| K-n | Newest level first | the oldest levels are paid first. Where nothing is paid all fall together, in about four years. **Added:** a paid week gives back what an unpaid week took (5 permille). Else a house short for a year would keep a damaged temple for ever |
| K-o | Condition and effect | temple, wall and splendour read the sum of the conditions of the finished levels, so half a wall keeps half. A checkpoint watches as long as it stands |
| K-p | Whose chest | of the account of the households. Villages that share one purse share one chest; the levels of their temples add up, to three at most |
| K-q | How the need of the poor is read with a chest | `necessity_budget_factor` takes the chest's coins as a fourth argument. The three readers call the same function and so agree. Coins move once, when the week's purchases are paid, and only for what own coins and alms did not cover |
| K-r | Going round a checkpoint | the search for open ways looks a second time, without entering over watched tiles, and takes that way when it is at most `road.entry_detour_permille` (250) longer. Else the old way stays and pays. Only for ways that meet a watched tile |
| K-s | Untolled cargo | counted by the tile of entry, in the coins the toll would have been, at every departure over an open way. Only tiles that were really crossed have a row |
| K-t | Turns of an extractor | read from his works: if the last one he finished pays, the next one shows. No new state. The first one pays |
| K-u | Payback | `cost / (gain - upkeep)`, in years, at most 8 (`lord.payback_years`): P-h of the dispositions plan, for every kind alike. A wall's gain is worked out from last year's tax by the formula of BK3 |
| K-v | Help for the state before show | in the yearly step the house gives its help (G14) first; the share for villa or castle is taken of what is left |

## Review focus

Inputs the spec implies and that would hurt a player most. Each has its test in the task named.

1. The player orders two roads with coins for one, or spends the coins of a road he ordered: the second is refused, the first rests and goes on; no coin is counted twice (K2).
2. A cart with ordered stone arrives after the site was given up or got its stone elsewhere: nobody loses coins, the carrier keeps his goods (K3).
3. The figure is 0, the tax is 0, a place lost its people, or a temple stands where nobody is rich: no division by zero, no negative gift (K4, K5).
4. A checkpoint is finished while a trip is under way or the player stands on a watched tile: no toll twice, no toll for a border already behind him (K6).
5. Save and load in the middle of a site with an order on the board and a merchant on the way (K3, K11).

---

## A. The site

### Task K1: The bill (BM1)

**Files:** create both `buildings.csv`, `fes-data/src/buildings.rs`, `fes-data/src/config/buildings.rs`, `world/works/site.rs`, `fes-data/tests/buildings.rs`, `tests/site_bill.rs`; modify `fes-data/src/database.rs` (`db.buildings`, read after `harvest.csv`), the file lists in `fes-data/tests/{catalogue,database}.rs`, both `config.csv`.

**Interfaces, produced:**

```rust
pub struct BuildingDef { pub key: String, pub price: i64, pub weeks: i32, pub levels: i32, pub weight_permille: i64,
    pub bill: Vec<(i32, i64)> }                                       // base good, permille of the material half
impl Buildings { pub fn get(&self, key: &str) -> &BuildingDef; }
pub struct Bill { pub goods: Vec<(i32, i32)>, pub price: i64, pub wages: i64, pub weeks: i32 }  // base good, units
pub struct Site { pub id: i32, pub steps: i32, pub got: Vec<i32>, pub idle: i32 }               // `got` in the order of the bill
pub fn bill_of(db: &GameDatabase, def: &BuildingDef, price: i64, weeks: i32) -> Bill;
impl Bill {
    pub fn needed(&self, i: usize, steps: i32) -> i32;                // units x steps / weeks, rounded up
    pub fn wage(&self, step: i32) -> i64;                             // the parts add up to `wages`
    pub fn promised(&self, site: &Site) -> i64;                       // price x (weeks - steps) / weeks
    pub fn can_step(&self, site: &Site) -> bool;                      // material for steps + 1 is there
}
```

- Columns `key,price,weeks,levels,weight,bill`, the bill as `cut_stone:500|brick:300|lumber:200`. Rows: the eleven kinds of BK1 and BM1. For the six old kinds price and weeks are empty: their keys of today hold. `levels` 0: no limit.
- Refused: shares that do not add up to 1000, an unknown good, a good twice, a missing kind, a price under 1 for a new kind.
- Units count at the base price of the Mid grade; for roads over all tiles together.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_bill_of_a_temple()      // 500_000 in 16 weeks: 96, 38, 28 and wages 250_000
#[test] fn the_other_bills()           // wall 246, 44; checkpoint 9, 7; villa 38, 25, 2; castle 138, 42, 3; farmland 83, 8; mine 133, 13; harbour 269, 83
#[test] fn three_tiles_of_paving()     // 15_000: 6 cut stone, wages 7_500
#[test] fn a_step_never_outruns_its_stone() {
    // temple: needed(0, 1) == 6, needed(0, 8) == 48, needed(0, 16) == 96; 47 stones: can_step from 7 to 8 is false
}
#[test] fn the_wages_add_up()          // 250_001 over 16 weeks: the sum of all steps is 250_001
#[test] fn promised_falls_to_nothing() // 500_000; after 4 of 16 steps 375_000; at the end 0
#[test] fn bad_rows_are_refused()      // each line of "Refused" above
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `catalogue` and `database` of fes-data. **Step 5:** commit "Every work has a bill of materials".

### Task K2: The site in the week (BM2-BM4)

**Files:** create `agents/sites.rs`, `agents/buildings.rs` (section with `wages_week`), `tests/site_week.rs`; modify `world/works.rs` (`Work.site`), `world/works/save.rs` (version 2, K-m), `agents/state_projects.rs` and `on_tiles.rs` (`start_next`, `finish`, `begin_work`), `agents/road_works.rs`, `commands/places.rs` (`BuildRoad`), `agents/roads.rs` (`finish_player_works`), `agents/money_ledger.rs`, `agents/migration_system.rs`, `agents/module.rs`, and for `SiteGoods`: `stats/{journal,save,cash_tables,aggregate,disclosure}.rs`, `stats/macro_accounts/lines.rs`, `economy/{fiscal,settlement}.rs`.

**Interfaces, produced:**

```rust
pub const ORDER: i32 = sim_order::LATE - 1;                                              // SimPhase::Production
pub fn bill(db: &GameDatabase, work: &Work) -> Bill;                                     // price and weeks by kind, tiles and holder
pub(crate) fn open_site(world: &mut WorldState, work: Work);                             // lowest free id, then `TileWorks::begin`
pub fn is_ready(db: &GameDatabase, work: &Work, turn: i32) -> bool;                      // turn >= finished_by, and all steps done or no site
pub fn purse_left(world: &WorldState, s: &Services, work: &Work) -> i64;                 // K-f, K-g; Task 9 adds the house (K-h)
pub fn promised(world: &WorldState, db: &GameDatabase, holder: WorkHolder) -> i64;       // sum over its open sites
pub fn can_supply(world: &WorldState, s: &Services, place: i32, kind: WorkKind) -> bool; // K-j
pub fn hands(world: &WorldState, node: i32) -> i64;                                      // K-i
pub struct WorkGivenUp { pub kind: u8, pub from: i32, pub turn: i32 }                    // event
```

- A site buys and hires at `Work.from`. Order of the sites: serving kinds before showing ones (BB1), then the lower node, then the lower id. Goods in the order of the bill.
- Buying: `quote_open_where`, `consume_owned`, `settle_site_purchase` beside `settle_metal_purchase`. Haul is paid as `pay_haul` pays it. What the next step still lacks after buying is added to `input_bid` of the first cell in reach, clamped as in `production/job.rs`.
- `idle` counts weeks with neither a unit nor a step; at `site.idle_weeks` the work is given up and the event published.
- `finished_by` stays the earliest week while the site is open and becomes the real one at the end. The states and the road keeper finish works as today, once `is_ready` holds. A project whose site was given up leaves the list; `projects_fit` still holds.
- What a state must have to begin stays: the whole price (`spendable`).

- [ ] **Step 1: failing tests** on `common::on_tiles::build`:

```rust
#[test] fn a_harbour_buys_its_part_and_pays_its_hands()  // week 1: 17 cut stone, 6 lumber, wages 31_250
#[test] fn no_stone_no_wages_no_step()                   // coins only for what was bought; idle stays 0 while lumber comes, then counts
#[test] fn over_the_cap_it_neither_buys_nor_bids()       // cut stone 1_950 with haul: bought; 1_951: not, input_bid unchanged
#[test] fn what_the_reach_lacks_is_a_bid()               // 10 of 17: the bid of the cell rises by 7
#[test] fn a_village_fetches_lumber_from_its_city()      // haul goes to the households of the village
#[test] fn it_is_never_ready_before_its_weeks()          // all goods in plenty: week 16; one week without coins: 17
#[test] fn after_a_rest_it_asks_for_one_part()           // 10 weeks without coins, then 17 stones, not 170
#[test] fn after_a_year_without_progress_it_is_given_up() // idle 52: gone, event, the project too, nothing more promised
#[test] fn the_treasury_looks_as_before()                // raw_state_excess after the start == reserve - target - price
#[test] fn the_player_cannot_promise_a_coin_twice()      // Review focus 1: coins for one road, two orders: the second refused; coins spent: rests, later goes on
#[test] fn hands_have_a_job()                            // wages 31_250, income per head 125: 250 more jobs; at rest 0
#[test] fn stone_stands_once_in_the_product()            // product with and without the site differs by the wages, not by the stone
#[test] fn an_open_work_of_version_1_ends_in_its_week()
#[test] fn coins_are_conserved_every_week()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `tile_works`, `state_projects`, `roads::tile_tests`, `fiscal_state`, `player_commands`. **Step 5:** commit "Works buy material and hire week by week".

---

## B. Orders of a site

### Task K3: A site orders (BM2)

**Files:** create `agents/sites/orders.rs`, `tests/site_orders.rs`; modify `agents/requests/{mod,settle}.rs`, `agents/sites.rs`, `stats/{account,aggregate}.rs` (readers of `poster_for_request_id`), `views.rs` (`RequestView`).

**Interfaces, produced:**

```rust
// Poster gains Site(i32), by site id; request_id = (id * 3 + kind) * ID_GOODS + good
pub fn wanted_on_order(bill: &Bill, site: &Site, i: usize, outstanding: i64) -> i64;  // needed(steps + 4) - got - outstanding, at least 0
pub(crate) fn order_missing(ctx: &mut SimContext, at: usize);
pub(crate) fn withdraw(world: &mut WorldState, site: i32);    // at the end of a site; coins back to the builder
```

- One order for each good, lowest grade, through `open_entry`, paid from `purse_left`, deadline as for a place. [Lead 12-30] The grade is the lowest that a recipe makes, by the same helper as for a place. Its reward rises weekly like that of a place, never over the cap.
- A delivery goes to `got`, not to the market. The site buys on the market only `units - got - reserved`, and the open part of an order shrinks to what is still missing, so nothing comes twice.
- A place's order for the same good is a want of its own: each counts its own lack less its own order.
- Escrow of a site stands in the sector of its builder.

- [ ] **Step 1: failing tests:** `it_orders_four_weeks_of_what_is_missing` (temple at step 0, no stone in reach: 24), `the_reward_is_above_the_prices_around`, `no_order_when_the_least_reward_is_over_the_cap` (dearest market around 1_780 at a tenth above it: 1_958: none), `a_delivery_goes_to_the_site`, `never_more_than_the_bill` (order taken, then the market fills: nothing bought twice), `a_given_up_site_gets_its_coins_back`, `a_late_cart_keeps_its_stone` (Review focus 2), `the_player_can_supply_a_site`, `a_place_and_a_site_order_the_same_good`, `save_with_an_order_and_a_cart_on_the_way` (Review focus 5), `ids_of_three_posters_never_meet`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `requests_post`, `requests_town`, `requests_player`, `one_board`, `coin_conservation`. **Step 5:** commit "A site orders what the market lacks".

---

## C. Buildings that serve

### Task K4: Kinds, upkeep, temple and wall (BK1-BK3, BM5, BM6)

**Files:** create `agents/buildings/{temple,wall}.rs`, `tests/buildings.rs`; modify `world/works.rs`, `agents/buildings.rs`, `agents/roads.rs` (`pay_upkeep` takes the sum), `agents/road_works.rs`, `agents/state_projects/on_tiles.rs` (`free_land`), `agents/discontent.rs` (`causes`, `close_quarter`, `collected`) and the callers of `collected` (R10), `views/trails.rs`.

**Interfaces, produced:**

```rust
// WorkKind: Temple 6, Wall 7, Checkpoint 8, Villa 9, Castle 10
impl WorkKind { pub fn is_building(self) -> bool; pub fn takes_a_tile(self) -> bool; pub fn key(self) -> &'static str; }
pub fn strength(works: &TileWorks, place: i32, kind: WorkKind) -> i64;                  // sum of the conditions of finished levels
pub fn may_stand(world: &WorldState, s: &Services, place: i32, kind: WorkKind) -> Option<u32>;  // its tile
pub fn upkeep_week(price: i64, permille: i64) -> i64;                                    // a 52nd part, to the nearest
pub fn calmed(target: i32, strength: i64, calm_permille: i64) -> i32;                    // temple.rs
pub fn collected(due: i64, figure: i32, cut_permille: i64, kept_permille: i64) -> i64;   // changed from R10; one division, rounded down
```

- `is_on_road` and `is_paved` become `matches!`: today they compare numbers, and a temple would count as a road.
- `takes_a_tile`: farmland, mine, checkpoint, villa; one of them a tile, a road may cross it as today. Temple, wall and castle stand on the tile of the place. `may_stand`: levels of both holders together, wall only in a city, checkpoint on a free tile at the edge of the territory (K6 picks which), villa on the free tile nearest to the place, then the lower one; `can_supply`.
- `target` first, then `calmed`. The wall adds `wall.burden x strength / 1000` to the burden, a checkpoint `checkpoint.burden` in every city of its territory, both before the cap of 1000.
- Upkeep in the finance phase, right after road upkeep: `Wage` to the households of `Work.from`, state-held ones under the mark of road wages, added to `wages_week`. K-n for order and mending. A level at 0 is gone and publishes `BuildingLost`.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_table_of_the_spec() {
    // (want, burden, work) of the figure 410 and of 60; rows nothing, temple 1, temple 3, wall 2, both full:
    // 410/795, 369/815, 287/856, 460/885, 322/919; quiet: 970, 973, 979, 972, 980
}
#[test] fn half_a_wall_keeps_half()             // strength 500 against 1_000
#[test] fn a_temple_is_no_road()                // is_on_road, is_paved, land and harbour level unchanged
#[test] fn upkeep_goes_to_the_place()           // 500_000: 192 a week
#[test] fn the_newest_level_goes_first()        // coins for two of three: after 200 weeks two stand at 1_000, the third is gone
#[test] fn paid_again_it_mends()                // 40 weeks unpaid: 800; 40 paid: 1_000
#[test] fn house_and_state_levels_count_together()
#[test] fn a_wall_needs_a_city_and_no_kind_passes_its_levels()
#[test] fn who_holds_the_place_holds_the_temple()
#[test] fn an_empty_place_divides_by_nothing()  // Review focus 3
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `discontent`, `tax_collection`, `works`, `tile_works`. **Step 5:** commit "Temples calm and walls collect".

### Task K5: The chest for the poor (BK2, D25)

**Files:** create `tests/poor_chest.rs`; modify `agents/buildings/temple.rs`, `economy/household_cash.rs`, its callers (`economy/pricing/mod.rs`, `agents/demand_forecast.rs`, `agents/demand_forecast/bid_pass.rs`), `agents/purses_systems.rs` (`settle_spending`), `agents/requests/{mod,town,settle}.rs`, and for `Account::PoorChest(node)`: `stats/{account,journal,save}.rs`, `stats/save/validation.rs`, `stats/macro_accounts/lines.rs`, `agents/intermediation/state.rs`, `agents/seeding.rs` (`other_money`).

**Interfaces, produced:**

```rust
pub fn room(levels: i64, week_of_the_poor: i64, weeks: i64) -> i64;                       // levels in permille (strength, 3_000 at most)
pub fn gift(top: i64, alms_limit: i64, alms_used: i64, gift_permille: i64, room_left: i64) -> i64;  // smallest of three, at least 0
pub fn necessity_budget_factor(&self, node: usize, budget_weeks: i32, alms_raw: i64, chest: i64) -> i64;
pub fn split_back(coins: i64, parts: [i64; 3]) -> [i64; 3];   // households, chest, lord; replaces the pair of R5; rest of the rounding to the households
impl HouseholdCash { pub fn take_from_top(&mut self, node: usize, coins: i64); pub fn give_to_short(&mut self, node: usize, coins: i64); }
```

- `HouseholdHoard` shows every place a new account must enter. Sector S15, money class outside the households. Both ways `Transfer`.
- `week_of_the_poor`: four fifths of the place's wished necessities at base prices, summed where `desired_necessity` is.
- Order within a week: purchases are paid, the chest adding what own coins and alms did not cover; then the gift, out of the top fifth alone; then what is over the room goes to the four lower fifths.
- In `post_for_cell` the chest pays after the households and before the lord, for necessities, with at most `temple.order_permille` of what it held at the start of the week. Its part comes back to it.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_example_of_the_spec()  // poor need 1_000 and have 500, rich 100_000: 500 a week, 4_000 after 8 weeks, then no gift;
                                      // bread x 3: factor whole for 8 weeks, chest 0 after them, then short by 500
#[test] fn the_rich_never_give_more_than_the_limit()    // alms used 1_900 of 2_000: gift 100
#[test] fn without_a_temple_nobody_gives()
#[test] fn nobody_rich_nobody_gives()                   // Review focus 3
#[test] fn only_the_top_fifth_pays_and_only_the_short_receive()
#[test] fn the_three_readers_agree()                    // pricing, forecast and bid pass: same share
#[test] fn an_order_takes_at_most_half()                // chest 4_000, 3_000 missing: chest 2_000, lord 1_000
#[test] fn three_payers_get_their_parts_back()          // 1_500, 500, 2_000; 600 left of 1_000 units: 900, 300, 1_200
#[test] fn a_decayed_temple_gives_its_surplus_to_the_poor()
#[test] fn villages_with_one_purse_have_one_chest()
#[test] fn coins_are_conserved_and_the_ledger_loads_again()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `household_orders`, `start_demand`, `credibility_hoards`, `coin_conservation`. **Step 5:** commit "A temple keeps a chest for the poor".

### Task K6: The checkpoint (BK4)

**Files:** create `agents/buildings/checkpoint.rs`, `tests/checkpoint.rs`; modify `world/{tile_costs,land_tables,entries,routes}.rs`, `commands/walk/rules.rs` (`stride`), `agents/tile_works.rs` (rebuild, `prepare_load` reads `TileWorks` ahead), and where a departure is paid: `agents/merchants/job_trip.rs`, `agents/merchants/job_freight/payments.rs`, `agents/merchants/flow_job.rs`, `commands/travel.rs`, `commands/walk.rs`.

**Interfaces, produced:**

```rust
pub fn watched(works: &TileWorks, map: &TileMap, holders: &TileHolders) -> Vec<bool>;  // its tile and the six around, own territory only
impl TileCosts { pub fn has_gate(&self, from: usize, to: usize) -> bool; }             // by road, or `to` is watched
// LandEntry gains untolled: Vec<(u32, Levy)>: entries without a gate, by tile
pub fn gain_at(state: &BuildingState, map: &TileMap, holders: &TileHolders, watched: &[bool], tile: usize) -> i64; // last year's coins it would catch
```

- `has_gate` stands where the two callers of `LastRegion::step` pass `is_road` today. Paving, fee and speed go on reading `is_road`.
- `TileCost.danger` of a watched tile is multiplied by `(1000 - checkpoint.safety_permille) / 1000` where the table is made.
- Tables are made anew when a checkpoint is finished or lost, on the path of a changed road. K-r in `open_ways`.
- A trip under way keeps what it paid at departure.

- [ ] **Step 1: failing tests** on a small map with one border and two back ways: `a_watched_back_way_pays_what_the_road_pays`, `beside_it_nothing`, `two_watched_tiles_one_toll`, `at_a_border_the_licence_is_checked`, `it_watches_only_its_own_land`, `the_danger_is_a_quarter_lower_on_and_off_the_road` (0.200: 0.150; 0.050: 0.0375), `merchants_go_round_when_it_is_near` (a free way 20 percent longer: taken, no toll; 30 percent: the watched one, with toll), `the_player_walks_round_it`, `no_toll_for_a_border_already_crossed` (Review focus 4: standing on the tile, and a trip under way), `untolled_cargo_is_counted_where_it_entered`, `no_checkpoint_no_second_search`, `loading_gives_the_same_ways`, `one_and_eight_workers_count_the_same`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `tile_tolls`, `trails_back_way`, `trails_routes`, `walk`, `trip_quote`. **Step 5:** commit "Checkpoints watch the back ways".

### Task K7: Who builds what (BC1, BC4, BC5)

**Files:** create `agents/local_rule/lists.rs`, `tests/lord_lists.rs`; modify `agents/local_rule/works.rs` (`choose`, `year`), `agents/state_projects.rs` (`plan`, `site`, `cost_of`), `agents/development.rs` and `agents/places.rs` (three more project kinds), `agents/road_works.rs` (`is_of`), `agents/nobles.rs` (state's part of the tax by place).

**Interfaces, produced:**

```rust
// LocalWork gains Building { kind: WorkKind, tile: u32 }
pub fn payback_years(cost: i64, upkeep_year: i64, gain_year: i64) -> Option<i64>;    // rounded up; None when it never pays or takes over 8
pub fn wall_gain(tax_last: i64, figure: i32, strength: i64, rules: &GameRules) -> i64;  // K-u; 0 when the wall loses more than it keeps
pub fn finished_last(works: &TileWorks, by: impl Fn(WorkHolder) -> bool, since: i32) -> Option<WorkKind>;
pub fn next_is_show(works: &TileWorks, house: i32) -> bool;                           // K-t
```

- A house runs its list once a year when it has no site. Improver, by the first that applies: farm (supply under `lord.relief_need_permille`, 900), temple (figure over `discontent.answer_permille`), road. Extractor, a paying turn: smallest payback of wall, checkpoint, farm, road. Matcher: what a neighbour (Task 9 of the dispositions plan) or its rival (`rivals`, S3) finished last within 52 weeks, if `may_stand`; else nothing.
- A checkpoint stands on the edge tile with the largest `gain_at`, for the holder of the territory only; the lord gets his part of the toll, the treasury all of it in the king's land. No gain: no candidate.
- `plan` of the state: three candidates more, by the king's type, scored like today's kinds, within the same budget and number. Royal houses build no wall and no checkpoint.
- The showing turn has no candidate before K9, so the paying one gets it.
- Several candidates equal: the cheaper, then the lower kind, then the lower tile.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn an_improver_feeds_then_calms_then_paves()   // supply 899: farm; 900 and figure 301: temple; 300: road
#[test] fn three_temples_and_no_fourth()
#[test] fn a_wall_pays_in_an_angry_town_only()         // tax 3_000_000: at 410 gain 158_018, 6 years; at 60 no gain, no candidate
#[test] fn an_extractor_takes_the_soonest_return()     // four candidates with 7, 3, 5 and 9 years: the second; the last never
#[test] fn the_checkpoint_stands_where_most_slips_by() // two tiles, 90_000 and 40_000 a year untolled
#[test] fn four_checkpoints_a_territory()
#[test] fn a_matcher_copies_the_last_one_within_the_year() // week 51 ago: copied; 53: nothing; a wall in a village: nothing
#[test] fn each_king_plans_by_his_type()
#[test] fn three_works_a_year_as_before()
#[test] fn a_call_for_help_stops_the_site_and_it_goes_on()
#[test] fn a_house_has_one_site()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `lord_works`, `lord_farm`, `state_projects`. **Step 5:** commit "Lords build by their character".

---

## D. Buildings that show

### Task K8: What stands shows (BK5, BK6, BB4)

**Files:** create `agents/buildings/show.rs`, `tests/building_show.rs`; modify `agents/splendour.rs` (`figure`), `agents/sites.rs` (`bill`: the king's size).

**Interfaces, produced:** `pub fn shown(world: &WorldState, services: &Services, host: Host) -> i64; // sum of price x weight x condition, over its finished works`

- Price: that of the data for the kind, the tiles and the holder, never what was paid. House: works held by it. King: those of the royal house, villa and castle `building.royal_scale` times in price, bill and splendour, same weeks. Player: his roads, on the row of the nation where they start. State-held: nobody. Owners and places: 0.
- A site under way shows nothing.

- [ ] **Step 1: failing tests:** `the_weights_of_the_spec` (castle 600_000, villa 300_000, temple 250_000, wall 200_000, checkpoint 15_000, three paved tiles 3_750), `twice_the_price_paid_the_same_splendour`, `what_decays_shows_less` (condition 500: half; gone: 0), `the_kings_castle_is_four_times_as_large` (2_400_000 and 554 cut stone), `what_the_state_paid_shows_for_nobody`, `a_new_lord_shines_with_what_he_found`, `the_player_shines_for_his_road`, `a_site_shows_nothing_yet`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `splendour_figure`, `splendour_ladder`, `splendour_voice`. **Step 5:** commit "Buildings are part of splendour".

### Task K9: Building against a rival (BC2, BC3)

**Files:** create `tests/building_race.rs`; modify `agents/local_rule/{lists,works}.rs`.

**Interfaces, produced:**

```rust
pub fn villa_or_castle(missing: i64, villa: Option<i64>, castle: Option<i64>) -> Option<WorkKind>; // splendour each would add; None: may not stand
pub fn saving_share(base_permille: i64, pace: i32, shows: bool) -> i64;                              // base x pace / 1000 for a show, at most 1000
```

- `missing` is that of the house's `Rung`; without a rival 0, so the villa comes first.
- Extractor: showing turn. Matcher: only when it copies a villa or castle. Royal house: extractor king always shows, the paying turns are the state's; matcher king copies a show; improver king never.
- For a show: K-v, then the share. The king saves nothing while the treasury is under its target (S-h of the splendour plan).
- When the kind of the next work changes, `set_aside` stays and counts for the new one.

- [ ] **Step 1: failing tests:** `the_share_of_the_spec` (400 at pace 1_900: 760; serving: 400; 800 at 2_000: 1_000), `villa_when_it_is_enough` (missing 250_000: villa; 350_000: castle; 900_000: castle; castle full: villa; both full: none), `pays_then_shows_then_pays`, `no_show_candidate_gives_the_turn_back`, `an_improver_never_builds_one` (30 years of turns, figure 0 to 1_000), `a_purse_at_its_keep_starts_nothing`, `the_king_waits_for_his_treasury`, `help_for_the_state_comes_first`, `two_extractors_build_in_turns` (sample map, 5 years of yearly steps without markets).
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `lord_lists`, `splendour_houses`. **Step 5:** commit "Villas and castles against the rival".

---

## E. Views

### Task K10: What the player sees (8.7)

**Files:** create `views/buildings.rs`, `tests/building_views.rs`; modify `views.rs`, `views/{trails,settlement,splendour,dispositions}.rs`, `tests/web_fixtures.rs`.

**Interfaces, produced:**

```rust
pub enum Rest { Coins, Material, None }
pub struct SiteView { pub kind: u8, pub place: i32, pub holder: MapWorkHolder, pub steps: i32, pub weeks: i32, pub lacks: Vec<(i32, i32)>, pub rest: Rest }
pub struct ChestView { pub coins: i64, pub room: i64, pub given: i64, pub paid: i64 }       // in the settlement view; None without a temple
pub enum Why { Hunger(i64), Discontent(i32), Payback(i64), Copies(i32), Rival(i64), Road }
pub struct NextWork { pub kind: u8, pub saved: i64, pub price: i64, pub why: Why }          // on the page of a house
// MapWorkView gains level and condition; Rung gains buildings: i64
```

- The view of a house runs the same `choose` as the year does, read-only, so page and deed agree.
- The list of kinds in `MapWorkView` names 6 to 10. Pictures come from the client's design session.

- [ ] **Step 1: failing tests:** `a_site_says_what_it_lacks_and_why_it_rests`, `the_page_of_a_house_says_what_it_does_next_year` (compared with the year itself, all three types), `the_chest_is_on_the_page_of_the_town`, `the_ladder_shows_the_part_of_buildings`, `the_map_shows_level_and_condition`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `settlement_view`, `tile_view`, `web_fixtures`. **Step 5:** commit "Buildings and sites in the views".

---

## F. The whole world

### Task K11: All rules together, texts

**[Lead 12-30]** Built as one package with Task S9 of the splendour plan, at the very end, after building race F. No test and no text of either task is dropped; what both ask for is written once, and the report of the package lists for each step of both where it went. Until it joins, this plan counts as open.

**Files:** create `tests/building_world.rs`; modify `Docs/GDD/03_Decisions.md` (numbers by the lead), the texts of section 9 of the spec, the research log.

- [ ] **Step 1: tests:**

```rust
#[test] fn two_years_conserve_every_coin()                 // sample map, 104 weeks, houses with coins for a site; assert_conserved each week
#[test] fn one_and_eight_workers_give_the_same_world()     // 26 weeks with sites, orders and a checkpoint: equal save bytes
#[test] fn save_load_and_go_on_gives_the_same_week()       // at step 0, in the middle, in the week before the end, at the turn of the year (Review focus 5)
#[test] fn the_money_rules_read_no_building() {
    // same books, no building and every building at full: base rate, statutory rate, pledge_cap, should_debase,
    // state_spread, state_service_due and the year's coinage are equal
}
#[test] fn without_temples_walls_and_checkpoints_the_week_is_that_of_package_b()  // calm, keep, burden, gift and weights 0
```

- [ ] **Step 2:** the run passes; a failure is repaired in the task that owns the rule. If one test takes over a minute, shorten its weeks and say so in the report.
- [ ] **Step 3:** the package gate over the whole workspace. One look at the time of a week on the full map, before and after, by `probe`; more than a tenth slower is reported with the step that costs it.
- [ ] **Step 4:** the lead enters the DEC numbers; the texts of section 9 are changed to the built rule; one log entry lists the rules, the placeholders and this plan's K-a to K-v.
- [ ] **Step 5:** commit "The building race: whole-world checks and texts".

## Handed to the balancing

Not part of this plan; long runs need the user's word first. The lines to watch are in section 10 of the spec. Added by this plan: how many weeks a site rests for stone and how many for coins; how often the least reward stands over the cap, so that no order is made; how much haul villages pay for lumber; whether mending (K-n) makes neglect too cheap; and the toll a checkpoint brings against what merchants save by going round.

**Found while writing.** At figure 410 the first level of a wall brings back its 800,000 within eight years only where the house's tax from the place is over about 2.2 million a year. If no city pays that much, no extractor builds a wall: then its price comes down first.

**Known and left as it is.** A site may cost up to a quarter more than its price when material is dear, since the cap is half above the base price for half of the bill. A new price level at the balancing changes the prices in `buildings.csv`, and with them all splendour of buildings at once.

## Where each rule is built

| Rule | Task | Rule | Task |
|---|---|---|---|
| BK1 | K1, K4 | BM1 | K1 |
| BK2 | K4, chest in K5 | BM2 | K2, orders in K3 |
| BK3 | K4 | BM3, BM4 | K2 |
| BK4 | K6 | BM5, BM6 | K4 |
| BK5, BK6 | K8 | BB1 | K2 |
| BC1, BC4, BC5 | K7 | BB2 | K7 |
| BC2, BC3 | K9 | BB3, BB5, BB6 | K4, K11 |
| 8.7 | K10 | BB4 | K8 |
