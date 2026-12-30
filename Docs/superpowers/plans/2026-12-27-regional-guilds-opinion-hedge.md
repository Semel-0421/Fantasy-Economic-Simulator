> **Built right before the balance patch stage, and not before (user, 2026-12-27).** Until then this is a document only.

# Regional guilds, one board, discontent, hedging merchants: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Roles, reviews and gates: `AGENTS.md`, `Docs/superpowers/agent-rules.md`.

**Goal:** makers of one trade and region share a guild, households can order goods on one public board where every entry pays more than the prices around, a squeezed city pays less tax, merchants use the private banks, and a region can earn a name for a good.

**Architecture:** the rows and systems of today stay; guild rows move from the city to the region. Two new save sections hold the memory (guild books, discontent). Each rule is a small pure function from stored figures to a number; the present systems call it. Coins move only by `transfer`.

**Tech stack:** Rust, `engine/` (fes-data for keys, fes-sim for rules). No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-27-regional-guilds-opinion-hedge-design.md` (approved 2026-12-27). Rule names such as RB9 are its names. The spec holds the rule; this plan holds files, names, values left open there, and tests. Read both.

Korean copy: `2026-12-27-regional-guilds-opinion-hedge.ko.md`.

## Global constraints

- Comes after Task 11 of `2026-12-27-participant-dispositions.md` ("the dispositions plan"). Its global constraints hold here too: names looked up before the first task, placeholders in both `config.csv`, reactions read only stored figures, fixed point and ordered maps, no coin made or lost, no style for rows of the player, limits of `engine/clippy.toml`, a failing test first, short tests, one commit a task, one pull request a package.
- Names below were read on 2026-12-27 on `ea205196`.
- Every key and value stands in section 8.11 of the spec. Keys become `config.regional: RegionalRules` in `fes-data/src/config/regional.rs`, one `i64` a key, refused outside 0 to 1000 where the name ends in `_permille` and is a share.
- Money growth, base rate, minting, debasement, bond limit and order of service never read the discontent figure (DC8).
- New sections and changed ones keep one version until this plan is joined. No save from before this stage is converted (Q-c).

**Gates** as in the dispositions plan. A task's own run is `cargo nextest run -p fes-sim --all-features <name>` from `engine/`, with the name of its test file. Tests of today that state an old rule are changed in the task that changes the rule, and named in its report.

## Packages

| Package | Tasks | Spec | Needs |
|---|---|---|---|
| A Guild rows of the region | R1, R2 | 8.1, 8.2 | dispositions plan 1-11 |
| B Insurance, carriers, first whole-world check | 12, 13, 14 of the dispositions plan | MG3 | A |
| C Orders and the one board | R3-R6 | 8.3 | A |
| D Dues and types of craft guilds | R7, R8 | CG5, CG6 | C |
| E Discontent and villages | R9-R12 | 8.5, 8.6 | dispositions plan 7, 8 |
| F Merchants and the banks | R13, R14 | 8.7 | C, R9 |
| G Protected names | R15, R16 | 8.4 | D |
| H Whole world and texts | R17 | 9, 10 | all built |

E touches other files than C and D and may run beside them. D, E, F and G may each be dropped without harm to the rest; without E, R13 makes `agents/discontent.rs` with its own column only. C carries what the user asked for most.

## New files and shared state

| File | Holds |
|---|---|
| `fes-data/src/config/regional.rs` | all keys of 8.11 |
| `fes-sim/src/agents/regional_guilds.rs`, folder `regional_guilds/` | which guild a place, trade or facility belongs to; `books.rs` section `agents.regional_guilds`; `names.rs` |
| `fes-sim/src/agents/requests/least.rs` | the least reward, topping up, "on order" |
| `fes-sim/src/agents/discontent.rs` | section `agents.discontent`, the figure, the pace, the swing |
| `fes-sim/src/agents/merchants/coins_at_bank.rs` | what a group leaves in the vault before a trip |
| `fes-sim/src/economy/name_demand.rs` | what households buy for a name |

| Struct | Column | Index | Task |
|---|---|---|---|
| `GuildBooks` | `entries: Vec<[i32; 3]>` (made, ended, run out with units open), `units: Vec<[i64; 3]>` (ordered, filled, left open) | group | R6 |
| | `sales_year`, `dues_year: Vec<i64>` | facility | R7 |
| | `spent_year: Vec<i64>` | group | R7 |
| | `right_off: Vec<bool>` | group | R8 |
| | `made: BTreeMap<(i32, i32), i64>` (guild, base good), `names: Vec<Name>` | - | R15 |
| `Discontent` | `figure: Vec<i32>`, `met_seen`, `wanted_seen: Vec<i64>` | node | R9 |
| | `pull: Vec<i32>` | node | R12 |
| | `swing: Vec<i64>` (raw `Fx`) | nation x base good | R13 |
| `Request` | `guild: i32`, `members_until: i32` | - | R4, R8 |
| | `purse_part: i64` (coins of the account that are the households') | - | R5 |
| `LocalRule` (dispositions plan) | `tax_year`, `tax_last: Vec<i64>` | node | R11 |
| `CargoLot` | `on_order: bool`; `mark: Option<LotMark>` | - | R3; R15 |
| `InputLot` | `regional: bool` | - | R15 |
| `LotBook` | `marks: BTreeMap<u64, LotMark>`, by lot sequence, like `custody` | - | R15 |

## Decided in this plan

The spec left these to the builder, or they came up while reading the code.

| # | Point | Decision |
|---|---|---|
| Q-a | How the two kinds are told apart | both are `KIND_GUILD`, `node` is the region. `category >= 0` is a craft guild, `-1` a merchant guild. No new kind: balance sheets, sectors, bonds and lobbying go on as they are. A place outside every region uses its nation in place of the region |
| Q-b | Opening coins (MG4) | today's start coins are added up for every city and category as today. Of each region's sum 300 permille go to the merchant guild; the rest of each category goes to the craft guild of that trade. A category that is only a by-product has no guild, and its part goes to the merchant guild |
| Q-c | Old saves | **Correction of the spec.** Its first text wanted guild rows merged when an old save is loaded. The engine refuses all such saves today (`tests/old_save.rs`): a missing section, an older contract section or another data hash ends the load with a message. This stage changes the data and adds sections, so they stay refused. Nothing is merged |
| Q-d | Halls (MG2) | the holder id counts the city, not the guild: `(3 << 28) + city`. Goods stay where they were left. The owner of every hall is the merchant guild of the region |
| Q-e | What "the same good" is for goods on order | the base good, whatever the grade. An entry counts until it is filled, closed or run out |
| Q-f | The least reward and the ceiling of a facility | the least reward wins there too, as the start reward does today (`reward_stays_at_the_start_when_break_even_is_lower`). An aid that does not pay is still not ordered |
| Q-g | Two payers on one entry | the account notes which part is the households'. Payment for goods takes both parts in proportion, and so does a refund. The lord gets the coin that does not divide |
| Q-h | Four orders a place (RB3) | the fourth is kept for a necessity, so other goods get at most `order.max_open - 1`. Else four orders for cloth would shut out bread |
| Q-i | "This week's output" on the shelf | lots with a sequence from the start of `ProductionSystem` on. `MarketStore` notes that number each week; it is not saved |
| Q-j | How far an order lifts the plan (RB6) | by what is still open, divided by the weeks left and by what the members of the guild that sell this good can make in a week; at most full output. Worked out from the board each week, so nothing is saved, and a small order does not set a whole trade to full output |
| Q-k | A maker brings goods itself (RB6) | its own load that arrives at a place with an open entry fills that entry first, the rest goes to the shelf. It sends no load because of an entry |
| Q-l | Sales and output of a year | no such figure exists for a facility. The books add up the week's goods records whose seller is the facility, and what it handed to the shelf |
| Q-m | When a quarter is read | in the last week of the quarter, after consumption. The stored sums of necessities run from the new year on, so the books keep where the quarter began |
| Q-n | "Work" in a village (VF1) | migration notes each new year how much better the best town pays: `(best - here) * 1000 / best`. The figures of that year read it; in the first year it is 0 |
| Q-o | What an extractor reads as tax (DC6) | the tax that reached the purse of this house in the year. The year closes as its income does (P-n) |
| Q-p | Which coins stay at the bank (MH2) | with goods aboard: all but tolls, upkeep and loan payments of the trip; the sale brings new coins. Without goods: the group needs its coins there, so they go by money order when that pays, else in hand. Only at a branch, only inside the nation. Whoever stands at a branch takes all back first. A group with an overdue loan keeps its coins in hand, where the lender finds them |
| Q-q | When the bank is booked | trips are worked out in parallel. The coins leave the group's cash before the encounter is drawn; the vault and the orders are booked after the job, in row order |
| Q-r | A name on goods | a mark with the name and the maker, so that PN6 can pay the maker also when a dealer sells. Ordinary buyers take unmarked units first and marked ones after, at the ordinary price. The wish for the name comes after that. No necessity can have a name (PN1), so PN7 needs no check |
| Q-s | "Every ingredient" (PN1, PN3) | two tests. **For the good**, from tags and recipes: it is a specialty of the region, or a recipe of the loaded era makes it there from goods that pass the same test. All lines with role `in` count, barrels and charcoal too; goods with tag `power` and the `aid` line do not. **For the batch**, from the maker's books: `InputLot.regional` is set when the seller was a facility of the region or the maker itself; households and dealers do not count, since both also sell goods from elsewhere. The supplier's own inputs are not examined |
| Q-t | Charter fee | 0 in the data until the new price level stands. The payment is built and tested with a value |

## Review focus

Inputs the spec implies and that would hurt a player most. Each has its test in the task named.

1. The player buys goods at a place, and the place orders the same good afterwards: the goods still fill entries elsewhere. Bought while it was on order there, they do not, and the refusal says why (R3).
2. A region without a maker of the trade, or a place that lost all its people: the merchant guild receives the entry, the figure is 0, nothing divides by zero (R4, R9).
3. The house that paid part of an order loses its place before the order runs out: both parts still find their owner (R5).
4. A merchant with coins in a vault goes bankrupt, or its nation's bank does: the claim joins the estate, or is paid as the player's is (R14).
5. A guild loses its name while sealed goods are on the road and on shelves: they sell as ordinary goods, no price jumps, no lot is lost (R15).

---

## A. Guild rows of the region

### Task R1: One guild per region and trade (CG1-CG3, MG1, MG4)

**Files:** create `config/regional.rs`, `agents/regional_guilds.rs`, `tests/regional_guilds.rs`; modify `agents/groups.rs` (founding, `insurance_guild`), `agents/subsidies.rs` (`guild_of`, `open_producer`), `agents/credit/secured.rs` (`first_guilds`, `first_guild_by_scan`, `lends_bills_in`), `agents/merchant_membership.rs` (`find`, `list_open_groups`), `agents/policy_system.rs` (`guild_index`, `guild_speaks`), `views/settlement.rs`, `stats/disclosure.rs`.

**Interfaces, produced:**

```rust
pub const MERCHANT_TRADE: i32 = -1;
pub fn guild_region(nodes: &NodeTable, node: i32) -> i32;                       // Q-a
pub fn trade_of(db: &GameDatabase, def_index: i32) -> i32;                      // category of the first output line
pub struct GuildIndex(BTreeMap<(i32, i32), i32>);                               // (region, trade); rebuilt when rows were added
impl GuildIndex {
    pub fn craft(&self, region: i32, trade: i32) -> Option<i32>;
    pub fn merchants(&self, region: i32) -> Option<i32>;
}
pub fn member_of(world: &WorldState, services: &Services, facility: usize) -> Option<i32>;  // its craft guild (CG2)
```

- Every region has a merchant guild. A craft guild is founded at the start for each trade of a facility there, later in `open_producer`. Rows are never removed, as today.
- `member_of`: None for a facility of a state enterprise; for the player's, only while `GuildMembershipTable` has a valid row for that guild.
- Who asks whom from now on: bills of a trade, recommendation, lobbying and founding ask the craft guild; trip insurance (until Task 12) and the membership of merchants ask the merchant guild. Without a region a merchant falls back to the company of the nation, as today.
- `contacted_groups` compares regions for guild rows. `settlement` shows the guilds of the place's region.

- [ ] **Step 1: failing tests** in `regional_guilds.rs`:

```rust
#[test] fn one_craft_guild_a_region_and_trade_and_one_merchant_guild()
#[test] fn the_opening_sum_stays()   // start coins 1_000; city A trades 1 and 2, city B trade 1: merchants 900, trade 1 1_400, trade 2 700
#[test] fn makers_are_members_state_enterprises_are_not()
#[test] fn the_players_facility_is_a_member_while_the_fee_runs()
#[test] fn a_new_trade_founds_its_guild_once()                 // two facilities in two cities of the region: one row
#[test] fn a_bill_goes_to_the_guild_of_its_trade_and_region()
#[test] fn merchants_join_the_merchant_guild()
#[test] fn a_place_outside_every_region_uses_its_nation()
```

- [ ] **Step 2:** the run fails to compile. **Step 3:** implement. **Step 4:** passes, with `systems_credit`, `systems_finance_a`, `policy_commands`, `settlement_view`. **Step 5:** commit "Guilds belong to a region and a trade".

### Task R2: The merchant guild's halls and members (MG2)

**Files:** create `tests/merchant_guild.rs`; modify `agents/cargo.rs` (`guild_hall_holder`), `commands/places.rs` (`guild_check`, the hall commands), `commands/travel.rs` (`member_here`), `commands/licenses.rs` (`member_of_trade`), `agents/balance_sheet.rs`, `agents/bank_seizure.rs`, `stats/inventory.rs`, `agents/intermediation/carriage/dispatch.rs` (line 885).

**Interfaces, produced:** `pub fn guild_hall_holder(city: i32) -> i32; pub fn halls_of(nodes: &NodeTable, guild: i32, groups: &GroupTable) -> Vec<i32>; // cities of its region, empty for a craft guild`

- The player joins either kind of guild in any city of its region. Hall room, fee and rent are today's.
- Travel insurance discount and hall need the merchant guild. For licences a membership of the merchant guild covers every good for which the region has a craft guild; a craft guild covers its own trade.

- [ ] **Step 1: failing tests:** `goods_left_in_one_hall_are_not_in_another`, `every_city_of_the_region_has_the_hall`, `the_player_joins_in_any_city_of_the_region`, `a_member_is_a_member_in_the_whole_region_and_not_beyond`, `the_merchant_guild_recommends_for_the_trades_of_its_region`, `a_seized_guild_answers_with_all_its_halls`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `player_commands`, `player_commands_b`. **Step 5:** commit "Halls stand in every city, members count in the region".

---

## B. Insurance, carriers, first whole-world check

Tasks 12, 13 and 14 of the dispositions plan, in its text of today. Task 12 is already written for the regional form (MG3).

---

## C. Orders and the one board

### Task R3: No entry without a reward above the prices around (RB5, RB9, CG4)

**Files:** create `agents/requests/least.rs`, `tests/requests_reward.rs`; modify `agents/requests/{mod,post,town,lookup}.rs`, `agents/merchants/job_requests.rs` (`weigh_request`), `agents/merchants/flow_requests.rs` (`source_at`), `agents/cargo.rs`, `commands/trade.rs` (`BuyGoods`), `agents/requests/player.rs`.

**Interfaces, produced:**

```rust
pub fn best_price_around(markets: &MarketStore, routes: &RouteTable, node: i32, good: i32) -> Option<i64>;
pub fn least_reward(db: &GameDatabase, markets: &MarketStore, routes: &RouteTable, node: i32, good: i32) -> Option<i64>;
pub struct TopUp { pub reward: i64, pub open: i64, pub pay_in: i64, pub back: i64 }
pub fn top_up(open: i64, reward: i64, least: i64, coins: i64) -> TopUp;
pub(crate) fn open_entry(world: &mut WorldState, new: NewRequest, paid: &[(Account, i64)]) -> Option<usize>;
impl RequestBoard { pub fn on_order(&self, node: i32, good: i32) -> bool; }     // Q-e
```

- `best_price_around`: own market and the ends of all roads out of the node (`RouteTable::out_of`, no `is_water`); a market without a cell for the good is skipped. `least_reward` is `start_reward` of it.
- `open_entry` is the only way to make an entry, for facilities, places and tests. It transfers first and refuses when the payments are not exactly reward times units, or the reward or the units are under 1. Reading a save refuses the same.
- Each week, for an entry with nothing taken: `top_up` against the new least reward; then the weekly rise up to the ceiling, never under the least reward. An entry left with 0 units ends and pays back.
- `weigh_request` and `source_at` skip a market where `on_order` holds. A lot the player buys is marked `on_order` when it holds at the market of purchase; only unmarked units fill an entry, and they leave the cart first when one is delivered. The mark stays through a warehouse and a hall.

- [ ] **Step 1: failing tests** in `requests_reward.rs` (unit vectors in `least.rs`):

```rust
#[test] fn the_reward_starts_above_the_dearest_market_around()  // own 1_400, roads to 1_600 and 1_800, a sea way to 9_000: 1_980
#[test] fn a_market_without_the_good_is_skipped()
#[test] fn topping_up() // (100, 20, 25, 0) -> 25, 80, 0, 0; coins 1_000 -> 25, 100, 500, 0; coins 200 -> 25, 88, 200, 0; (1, 20, 25, 0) -> open 0, back 20
#[test] fn a_taken_part_holds_the_reward()                      // reserved 5: unchanged; after delivery: least reward again
#[test] fn the_ceiling_gives_way_to_the_least_reward()          // facility and place
#[test] fn an_entry_without_coins_cannot_be_made_or_loaded()    // no payment, one coin short, reward 0, units 0
#[test] fn goods_bought_where_the_good_is_on_order_fill_nothing()  // merchant, flow, player; own market and a hungry neighbour
#[test] fn goods_bought_before_the_order_still_fill()           // Review focus 1; and the refusal names the reason
#[test] fn two_hungry_neighbours_lose_no_coins_to_carriers()    // goods only in their two markets, 12 weeks: both accounts whole
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `requests_post`, `requests_town`, `requests_merchants`, `requests_player`, `requests_aggregate`. **Step 5:** commit "Every request pays more than the prices around it".

### Task R4: One board for all (RB1, RB2)

**Files:** create `tests/one_board.rs`; modify `agents/requests/{mod,lookup}.rs`, `agents/merchants/job_requests.rs`, `agents/merchants/flow_requests.rs`, `commands/requests.rs`, `views.rs` (`requests`, `RequestView`).

**Interfaces, produced:**

```rust
pub enum Take { Now, MembersFirst(i32), TooFar(i32), NoWay }            // weeks; turns
impl RequestBoard {
    pub fn seen_from<'a>(&'a self, nodes: &'a NodeTable, node: i32, turn: i32, sea_weeks: i32) -> impl Iterator<Item = usize> + 'a;
    pub fn take_from(&self, r: usize, roads: &RoadDistances, node: i32, turn: i32, reach: i32) -> Take;
}
// RequestView gains `guild: i32` and `take: Take`; `turns_away` stays, -1 without a way
```

- `guild` is set in `open_entry`: craft guild of the good's trade in the region of the place, else the merchant guild there.
- Seen: from the week after posting on the same continent, `board.sea_weeks` after posting elsewhere. Taken: within `request.reach_turns`, by merchants, flows and the player alike. `visible_from` stays as the short list within reach that merchants and flows search, now with the same week of waiting; nobody searches the whole board for each merchant.
- `views::requests` lists every entry the player sees, the player's own continent first, then by deadline, then by id. On a trip or on a tile without a settlement the list stays, and every line is `NoWay`. The player's own entries stay out of it, as today.
- `MembersFirst` never comes up before Task R8.

- [ ] **Step 1: failing tests:** `an_entry_is_seen_on_the_continent_the_next_week`, `across_the_sea_after_four`, `seen_from_seven_turns_away_and_not_taken_from_there` (`Take::TooFar(7)`, the command refuses with that reason), `going_there_makes_it_takeable`, `it_names_the_guild_that_received_it`, `without_a_maker_in_the_region_the_merchant_guild_receives_it`, `the_board_lists_facilities_and_places_alike`, `on_the_road_it_is_read_and_nothing_can_be_taken`, `one_and_eight_workers_take_the_same`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with the request tests and `web_fixtures`. **Step 5:** commit "One board that everybody reads".

### Task R5: Households order and pay (RB3, RB4)

**Files:** create `tests/household_orders.rs`; modify `agents/requests/town.rs` (`is_necessity_cell`, `scan_cells`, `post_for_cell`, `raise_reward`), `agents/requests/settle.rs` (payment, refund), `agents/requests/mod.rs` (`Refund`), `agents/merchants/needs.rs` (caller).

**Interfaces, produced:**

```rust
pub fn order_coins(cash: i64, desired: i64, permille: i64) -> i64;      // (cash - desired).max(0) * permille / 1000
pub fn split_back(coins: i64, purse_part: i64, account: i64) -> (i64, i64); // households, lord (Q-g)
```

- Every good with a base demand counts, in the lowest grade its market carries. [Lead 12-30] Of the grades the market carries it is the lowest that a recipe makes; where nobody makes any of them, the lowest. Test, weeks and wanted amount (four weeks of the gap less what is on order) are today's. [Lead 12-30] Of a treasure item the wanted amount is one week of the gap less what is on order, and what is delivered joins the treasure of the households (4m W2): it is not used up, so four weeks ordered again every week would buy more than they demand.
- Order of a place's wants: necessities, then the larger gap as a share of the wish, then the lower good. Slots by Q-h. A top-up of an open entry needs no slot.
- Payer: the purse of `household_account_node(node)` up to what is left of `order_coins` this week; for a necessity the lord adds the rest as he pays today. The same order pays rises and top-ups of R3.
- Refunds go back in the two parts. When the house no longer holds the place, its part goes where its refund goes today.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_hungry_town_without_a_rich_lord_orders_bread()     // cash 3_000, desired 1_000: at most 1_000 coins, all purse_part
#[test] fn the_lord_adds_what_is_missing_for_bread_only()
#[test] fn cloth_is_ordered_too()
#[test] fn the_fourth_order_is_kept_for_a_necessity()           // three cloth-like orders open; bread comes in, a fourth other good does not
#[test] fn necessities_first_then_the_larger_gap()
#[test] fn who_cannot_pay_one_unit_orders_nothing()
#[test] fn both_payers_get_their_part_back()                    // account 2_000, households 1_500; 40 of 100 delivered; run out: 900 and 300
#[test] fn the_house_lost_its_place_and_nothing_is_lost()       // Review focus 3
#[test] fn villages_that_share_a_purse_order_once()
#[test] fn the_order_is_paid_before_deposits_and_fund_units()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `requests_town`, `coin_conservation`. **Step 5:** commit "Households order goods with their own coins".

### Task R6: Makers answer (RB6-RB8, CG3)

**Files:** create `agents/regional_guilds/books.rs`, `tests/makers_answer.rs`; modify `agents/requests/mod.rs` (`RequestSystem`), `economy/markets.rs` (Q-i), `agents/production/mod.rs`, `agents/production/job.rs` (`market_output`), `agents/merchants/job_facility.rs` (arrival), `pipeline.rs` (beside `fiscal::close_week`), `stats/office/` (yearly publication).

**Interfaces, produced:**

```rust
pub(crate) fn fill_from_output(ctx: &mut SimContext);                    // first step of RequestSystem
pub fn lifted(plan: Fx, open: i64, weeks_left: i32, weekly: i64) -> Fx;  // Q-j
pub(crate) fn close_week(ctx: &mut SimContext);                          // books
pub struct RegionOrders { pub region: i32, pub ordered: i64, pub filled: i64, pub left: i64 }
```

- `fill_from_output`: for each open entry in board order, members of its guild that sell at that very market, lower facility first; units from their lots of this week (Q-i) in the wanted grade or better, paid at the reward through `deliver_to_poster`. The rest stays on the shelf.
- The lift is added to `DemandForecast.plan` in `market_output`; the player's facilities do not read it (RB7). It is worked out at the start of `ProductionSystem`.
- Arrival of a facility's own load: Q-k.
- Once a year the statistics office publishes one `RegionOrders` a region, then the year's columns are cleared.

- [ ] **Step 1: failing tests:** `a_member_fills_the_order_before_the_shelf` (output 50, order 30 at 20: 30 paid at 20, 20 on the shelf), `last_weeks_stock_does_not_count_as_output`, `state_enterprises_and_strangers_do_not_fill_from_output`, `an_order_lifts_the_plan_at_once` (`lifted` 0.4 with 160 open, 8 weeks, 100 a week: 0.6; 1_000 open: 1; weekly 0: unchanged), `the_players_plant_keeps_its_own_plan`, `a_makers_own_load_fills_the_entry_where_it_arrives`, `a_maker_paid_by_its_own_order_is_not_paid_twice` (a facility that posts and makes the same good), `the_year_is_published_by_region`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `systems_production`, `forecast_output_market`. **Step 5:** commit "Makers of the region answer the board".

---

## D. Dues and types of craft guilds

### Task R7: Dues, no hoard (CG5)

**Files:** create `tests/guild_dues.rs`; modify `regional_guilds/books.rs`, `pipeline.rs`.

**Interfaces, produced:** `pub fn dues(sales: i64, permille: i64) -> i64; pub fn returned(cash: i64, spent: i64, dues: &[(usize, i64)]) -> Vec<(usize, i64)>; // rounded down; the rest stays`

- In the last week of the year, in this order: what the guild holds above `spent_year` goes back by the dues paid in that year; then each member pays `guild.dues_permille` of its `sales_year`, at most what it has above its upkeep floor (`request.facility_upkeep_floor_weeks`, as in `post.rs`); then the year is cleared. Lending on bills is no spending. Without dues in the year nothing goes back, so the opening coins stay for the first year.

- [ ] **Step 1: failing tests:** `a_member_pays_two_permille_of_its_sales` (500_000: 1_000), `the_surplus_goes_back_by_dues_paid` (cash 10_000, spent 4_000, dues 300 and 100: 4_500 and 1_500), `the_first_year_returns_nothing`, `a_poor_member_pays_what_it_can_and_owes_nothing`, `state_enterprises_and_former_members_pay_nothing`, `coins_are_conserved_over_the_new_year`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes. **Step 5:** commit "Craft guilds live on dues and keep no hoard".

### Task R8: Open and closed guilds (CG6)

**Files:** create `tests/guild_types.rs`; modify `agents/dispositions.rs` (style of craft guilds: 0 open, 1 closed, stream `agents.dispositions.craft`; merchant guilds keep undercutter and cartel), `agents/requests/*` (`members_until`), `regional_guilds/books.rs`, `views/dispositions.rs`.

**Interfaces, produced:** `pub fn members_until(style: Option<u8>, right_off: bool, necessity: bool, posted: i32, weeks: i32) -> i32; // 0: open to all; pub fn seals_from(style: Option<u8>) -> QualityGrade`

- While it runs, only members take the entry: `Take::MembersFirst(weeks)` for everyone else, merchants and flows skip it. The player counts as a member with a facility in the guild.
- At the year's close a closed guild sets `right_off` when `run out * 2 > ended`, else clears it.
- A row without a style (the player's) is treated as open.
- `seals_from`: open `High`, closed `Best` (D20). No guild seals Low or Mid.

- [ ] **Step 1: failing tests:** `a_closed_guild_keeps_an_order_three_weeks_for_its_members`, `a_necessity_is_open_at_once_under_both_types`, `an_open_guild_has_no_first_right`, `it_gives_the_right_up_after_a_bad_year_and_takes_it_back` (3 of 5 run out: off; 2 of 5: on), `craft_shares_and_merchant_shares_are_drawn_apart`, `an_open_guild_seals_high_and_best_a_closed_one_best_only`, `the_view_shows_the_type`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `one_board`, `dispositions_types`. **Step 5:** commit "Craft guilds are open or closed".

---

## E. Discontent and villages

### Task R9: The figure (DC1, DC2, DC7)

**Files:** create `agents/discontent.rs`, `tests/discontent.rs`; modify `agents/module.rs`, `pipeline.rs`, `agents/migration_system.rs` (its count of jobs becomes shared), `views/settlement.rs`.

**Interfaces, produced:**

```rust
pub struct Causes { pub want: i64, pub burden: i64, pub work: i64 }                // each 0..=1000
pub fn target(c: Causes, relief_steps: i64, rules: &RegionalRules) -> i32;         // 0..=1000
pub fn moved(figure: i32, target: i32) -> i32;   // a quarter of the way, at least 1 while they differ
pub fn causes(world: &WorldState, services: &Services, node: i32) -> Causes;
pub(crate) fn close_quarter(ctx: &mut SimContext);   // Q-m
```

- Want: twice what is missing in the quarter's own supply. Burden: `discontent.lord_step` for each step of the holder of the territory above 0, `discontent.nation_step` for each of the nation. Work: twice the share of people without a job, jobs counted as migration does. Each is capped at 1000.
- Every place gets a figure, villages too; what a village's figure does is Task R12. No people: 0.
- The settlement view shows the figure, the three causes and what share of tax is collected.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_example_of_the_spec()        // want 500, burden 500, work 200: 410; one step of relief: 310
#[test] fn it_moves_a_quarter_of_the_way()  // 0 -> 102 -> 179 towards 410; 3 -> 2 -> 1 -> 0 towards 0
#[test] fn the_quarter_reads_its_own_weeks()  // supplied fully for 13 weeks, then at 750: want 0, then 500; also over the new year
#[test] fn steps_under_normal_do_not_please()  // toll step -2: burden 0
#[test] fn a_place_without_people_has_none()   // Review focus 2
#[test] fn it_reads_no_treasury_and_no_collection()  // same world, another treasury and other collected tax: same figure
#[test] fn one_and_eight_workers_and_a_save_give_the_same_figure()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes. **Step 5:** commit "Every place has a figure of discontent".

### Task R10: Collection (DC3-DC5, DC8)

**Files:** create `tests/tax_collection.rs`; modify `agents/nobles.rs` (`collect_tax`, `collect_allotted_tax`), `agents/intermediation/tax/weekly.rs` (`assess_pending`, `survey_profit`, `pending_assessment`), `agents/purses_systems.rs` (`settle_spending`).

**Interfaces, produced:** `pub fn collected(due: i64, figure: i32, cut_permille: i64) -> i64; pub fn collected_at(world: &WorldState, services: &Services, node: i32, due: i64) -> i64; // a village that is not wholly free: due`

- In the two functions of `nobles.rs` before the shares are cut and before relief (dispositions plan, Task 8), so all shares fall alike. The company tax and its weekly advances use the figure of the city of the headquarters. The luxury rate is cut per place, before `apportion_tax`.
- What is not collected leaves no arrear, no interest, no note in the tax books. Severance-tax debts from before are paid whole. Tolls, licences and mining rights do not come here.

- [ ] **Step 1: failing tests:** `the_vectors` (due 1_000: 795 at 410, 845 at 310, 500 at 1_000, 1_000 at 0), `all_shares_fall_alike` (crown, lord, state), `the_rest_stays_with_the_payer_and_is_no_debt`, `company_tax_and_its_advances_agree_over_a_quarter`, `luxury_tax_of_the_place_is_cut_and_the_seller_keeps_it`, `a_village_that_is_not_free_pays_whole`, `money_rules_do_not_read_the_figure` (two worlds with equal books and figures 0 and 1_000: same money growth, base rate, minting, debasement, order of service).
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `tax_books_sites`, `fiscal_state`, `coin_conservation`. **Step 5:** commit "A discontent city pays less tax".

### Task R11: Rulers answer (DC6)

**Files:** create `tests/rulers_answer.rs`; modify `local_rule/{toll,relief}.rs`, `agents/policy_system.rs` (`stance`), `agents/local_rule.rs`.

**Interfaces, changed:** `TollFacts` and `VoteFacts` gain `restless: bool` (the plain mean of the cities of the territory or nation is over `discontent.answer_permille`) and read `income` as toll or gate income plus tax, this year and last; `ReliefFacts` gains `figure: i32`.

- Improver: a step of relief also when the figure of the place is over 300, within the steps he has; no higher toll and no vote for one while `restless`, also with an empty purse. Lowering stays allowed.
- Extractor: the sum decides whether last year's move paid. Matcher: unchanged.

- [ ] **Step 1: failing tests:** `an_improver_relieves_a_discontent_place` (300: no; 301: yes), `an_improver_holds_the_toll_while_his_cities_are_restless`, `an_improver_king_votes_for_no_higher_toll_then`, `an_extractor_turns_when_tax_falls_more_than_the_toll_brings` (toll + 200, tax - 300: turns; tax - 100: goes on), `so_does_an_extractor_king`, `a_matcher_is_as_before`, `a_territory_without_a_city_is_not_restless`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with the toll, relief and vote tests of the dispositions plan. **Step 5:** commit "Rulers answer discontent by their type".

### Task R12: The pace of the villages (VF1-VF3)

**Files:** create `tests/village_opinion.rs`; modify `agents/migration_system.rs` (`emancipate`, `move_from`), `agents/discontent.rs`.

**Interfaces, produced:** `pub fn pace(figure: i32, rules: &RegionalRules) -> i64; // permille: least + (most - least) * figure / 1000`

- For a village that is not wholly free "work" is `pull` (Q-n). `emancipate` multiplies the yearly share, `move_from` the share that runs away. Redemption payments follow the people freed, as today.
- `free_share` at one whole: the place counts as a city in R9 and R10 from the next quarter on.

- [ ] **Step 1: failing tests:** `the_pace_runs_from_half_to_double` (0: 500; 333: 999; 1_000: 2_000), `a_squeezed_village_is_free_sooner` (10% a year at 1_000: 20 points a year), `before_the_law_more_run_away` (1%: 2%; broken contract 3%: 6%), `the_villages_figure_cuts_no_tax`, `a_free_village_counts_like_a_city`, `without_a_town_there_is_no_pull`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `agents_society`. **Step 5:** commit "Villages show their opinion by leaving bondage".

---

## F. Merchants and the banks

### Task R13: Price risk from real swings (MH1, MH3)

**Files:** create `tests/price_risk.rs`; modify `agents/discontent.rs` (`swing`), `agents/merchants/job_sales.rs` (`buy_cover`), `agents/merchants/job_trip.rs`, `agents/merchants/job_search.rs`, `agents/merchants/system.rs`.

**Interfaces, produced:** `pub fn week_swing(price: &[i32], prev: &[i32]) -> Fx; // mean of |change| / prev; pub fn fall_chance(swing: Fx, weeks: i32, factor: i64, most_permille: i64) -> Fx`

- `swing` moves a thirteenth of the way each week to the mean over the nation's markets that trade the base good; it starts at 10 permille, which gives today's 60 for three weeks. `merchants.hedge_chance_permille` goes.
- `buy_cover` takes the chance by the goods aboard, weighted by their value. The rest of its test stays.
- In `took_a_request` the free load loses its price risk from the profit before the two scores are compared: the fear of `buy_cover`, or the fee where cover is sold and costs less. A request loses nothing: its reward is fixed. The choice among free loads stays as it is.

- [ ] **Step 1: failing tests:** `the_chance_follows_the_swing` (10 permille, 3 weeks: 60; 40, 6 weeks: 480; 50, 6 weeks: 500), `a_wild_market_sells_cover_to_a_bold_merchant`, `a_calm_one_sells_none`, `a_cautious_merchant_takes_the_order_a_bold_one_the_free_load` (profit 1_000 against 850; fear 240 and 80 a point of caution, no cover for sale), `where_cover_is_sold_the_fee_is_the_risk`, `a_market_without_a_last_price_counts_for_nothing`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `systems_merchants`, `requests_merchants`, `private_banks_products`. **Step 5:** commit "Merchants read real price swings".

### Task R14: Coins stay at the bank (MH2, MH4)

**Files:** create `agents/merchants/coins_at_bank.rs`, `tests/merchant_vaults.rs`; modify `agents/private_banks/deposits.rs` (index, `is_full`, `change_claim`), `agents/private_banks/postal.rs` (`is_there` for merchants), `agents/merchants/{job_trip,system}.rs`, every reader of a group's wealth (`agents/income_tax.rs`, `bank_npc.rs`, `credit/secured.rs`, `contract_system.rs`, `merchants/exits/`, `intermediation/partnership/*`, `intermediation/hiring/*`, `intermediation/relocation/forecast.rs`).

**Interfaces, produced:**

```rust
pub enum Leave { Vault(i64), Order(i64), Hand }
pub fn leave_before_trip(cash: i64, road: i64, laden: bool, branch_here: bool, branch_there: bool,
    risk: Fx, caution: i64, fee_permille: i64, loss_permille: i64) -> Leave;    // Q-p; take a struct if clippy asks
pub fn own_coins(world: &WorldState, merchant: usize) -> i64;                   // cash and vault
```

- `road` is tolls, two times upkeep and the loan payments of the trip. An order pays when `risk / 2 * loss * caution` is over the fee. The bank is the trade bank of the nation.
- Order in a week: before the job each group that stands at a branch takes its coins back; in `depart_with_owner` the coins leave the cash before `roll_encounter`; after the job deposits and orders are booked (Q-q). A money order waits until the group is there.
- Only rows that decide for themselves: not the player's, not hired or owned rows.
- `CustodyTable` keeps an ordered index (holder, bank), rebuilt when loaded; a vault equals the sum of its claims. Claims of merchants are not booked as deposits in the evidence that national credibility reads (MH4).
- An estate takes the claim before it pays (`own_coins`). A failed bank pays merchants as it pays the player.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_laden_group_leaves_what_the_road_does_not_need()   // cash 5_000, road 400: 4_600 in the vault, robbers find 400
#[test] fn an_empty_one_sends_an_order_when_it_fears_the_road() // loss 300, fee 10: risk 30: caution 3 sends, 2 carries; risk 70: 1 sends
#[test] fn it_takes_all_back_at_any_branch_of_the_nation()
#[test] fn abroad_without_a_branch_or_with_an_overdue_loan_it_carries_its_coins()
#[test] fn the_vault_holds_what_all_may_claim()                 // player and 100 merchants at one bank; save and load
#[test] fn a_bankrupt_merchants_claim_joins_the_estate()        // Review focus 4
#[test] fn a_failed_bank_pays_merchants_like_the_player()
#[test] fn coins_in_the_vault_are_taxed_and_valued()
#[test] fn national_credibility_does_not_move()                 // same world, merchants with and without vaults
#[test] fn one_and_eight_workers_book_the_same()
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `private_banks_wallet`, `private_banks_postal`, `merchant_exits`, `credibility_custody`. **Step 5:** commit "Merchants keep coins at the private bank".

---

## G. Protected names

### Task R15: Names and seals (PN1-PN3, PN6, PN8)

**Files:** create `agents/regional_guilds/names.rs`, `tests/protected_names.rs`; modify `economy/markets/lots.rs` and `lots/*` (marks, order of a quote), `agents/cargo.rs`, `agents/production/job/output.rs` (`emit`), `agents/production/job/purchase.rs` and `agents/input_store.rs` (`InputLot.regional`), `agents/merchants/{job_trip,flow_job,flow_requests,job_facility}.rs`, `commands/travel.rs`, `agents/facilities/remote_sale.rs`.

**Interfaces, produced:**

```rust
pub struct Name { pub region: i32, pub good: i32, pub guild: i32, pub since: i32, pub weak_years: i32, pub lost: i32 } // -1: held
pub struct LotMark { pub name: u16, pub maker: i32 }                     // name: row in GuildBooks.names, never removed
pub fn may_be_named(db: &GameDatabase, statics: &NodeSpecialties, nodes: &NodeTable, region: i32, base: i32) -> bool; // PN1 points 1 and 3, Q-s
pub fn seals(units: i64, regional: &[(i64, i64)]) -> i64; // (regional, used) per ingredient; units x the least share, rounded down
pub(crate) fn review_names(ctx: &mut SimContext);                        // yearly, with the national review
```

- Export of a year: the four closed quarters of `merchant_freight` and `venture_freight` from a market of the region to one outside, High and Best only (the books are kept by item); a facility's own loads are added where those books leave them out. Granted at 200 permille of `made`, which counts High and Best only, larger export first, then lower good, two names a region held at once. The guild pays the fee to its nation's treasury; without the coins, no name that year. Lost after two years under half the line; a new grant is a new row.
- `may_be_named` asks for class luxury or semi, without the tags `capital` and `treasure` (coin metals carry the second), and for Q-s.
- `emit` marks units of the guild's members from `seals_from` on, at most `seals(..)` of each output line; the rest stays unmarked. In the input store lots with different `regional` do not merge, and stored inputs are used in today's order. The mark goes with the goods through carts, holds, shelves and flows; when a lot is split both parts keep it, lots with different marks do not merge.
- `quote` gives unmarked units first, then marked, each by sequence. A mark of a lost name counts as none.
- When marked units leave the region the carrier pays the maker `name.maker_permille` of the shelf price at which they were bought; to the guild if the maker is gone. The maker itself and goods on an order pay nothing extra.
- The engine shows region and good; the client makes the words (PN8).

- [ ] **Step 1: failing tests:** `only_luxuries_of_the_region_may_be_named` (ale, furniture and silk from regional goods: yes; bread, bricks, coin metal, plate: no; ale where the barrels' timber does not grow: no), `a_quarter_of_foreign_malt_costs_a_quarter_of_the_seals` (100 units, malt 75 of 100: 75; one ingredient at 0: 0; no ingredient, a raw specialty: 100), `a_dealer_proves_no_origin`, `a_guild_earns_a_name_by_its_exports` (High and Best: 199 of 1_000: no; 200: yes; Mid exports count nowhere), `two_names_a_region_the_larger_exports_first`, `the_fee_goes_to_the_treasury_and_a_poor_guild_waits`, `two_weak_years_end_it_one_does_not`, `only_good_enough_units_are_sealed`, `the_mark_survives_cart_hold_shelf_split_and_save`, `ordinary_buyers_take_unmarked_units_first`, `the_maker_gets_its_part_when_goods_leave` (10 units at 50: 50 coins; through a dealer too), `a_lost_name_turns_goods_into_ordinary_ones` (Review focus 5), `one_and_eight_workers_mark_the_same`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `owned_lots`, `receipt_tags`, `flow_capacity`. **Step 5:** commit "Guilds earn names and seal their goods".

### Task R16: Demand and premium (PN4, PN5, PN7)

**Files:** create `economy/name_demand.rs`, `tests/name_demand.rs`; modify `agents/purses_systems.rs` (after `settle_spending`), `economy/house_demand.rs` (N2), `views/settlement.rs`.

**Interfaces, produced:** `pub fn premium(highest: i64, stock: i64, weekly_wish: i64, cover_weeks: i64) -> i64; // permille, 0..=highest; pub(crate) fn buy_names(ctx: &mut SimContext);`

- Outside the region of the name, for each name on the shelf: wish `name.want_permille` of the ordinary weekly wish for that base good, coins `cash - desired` of the purse, cheaper names first. Price: the shelf price; the premium goes to the owner of the lot in the same payment. Several names of one good share the one wish.
- A noble house takes a marked unit before an unmarked one of the same grade and pays the premium.
- The market view shows name, stock and premium.

- [ ] **Step 1: failing tests:** `the_premium_falls_with_the_stock` (300, 20, 20, 4: 225; 80: 0; 200: 0; wish 0: 0), `households_buy_a_name_from_what_is_left` (cash 1_200, desired 1_000: at most 200 coins), `it_comes_on_top_of_the_ordinary_wish`, `not_in_its_own_region`, `two_named_ales_share_one_wish`, `a_house_prefers_the_name`, `coins_are_conserved_over_a_quarter`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `houses_consume`. **Step 5:** commit "A name is worth a premium".

---

## H. The whole world

### Task R17: All rules together, texts (V3)

**[Lead 12-30]** Task 14 of the participant dispositions plan is built with this task, as one package after package G. The three checks both tasks name are written once, on the world with the rules of both plans on; no test of either is dropped.

**Files:** create `tests/regional_world.rs`; modify `views.rs`, `views/{settlement,dispositions}.rs`, `Docs/GDD/03_Decisions.md`, the texts of section 9 of the spec, the decision log.

- The views now hold everything V3 lists: for a guild also region, trade, members, orders open and filled, names; for a village the pace.

- [ ] **Step 1: tests:**

```rust
#[test] fn a_year_with_all_rules_conserves_every_coin()     // sample map, 52 weeks, assert_conserved each week
#[test] fn one_and_eight_workers_give_the_same_world()      // 26 weeks, equal save bytes
#[test] fn save_load_and_go_on_gives_the_same_week()        // at weeks 6, 13 and 51
#[test] fn every_entry_pays_more_than_every_price_around_it()  // each week, every entry with nothing taken
#[test] fn every_account_holds_reward_times_units()         // each week
#[test] fn the_views_show_all_that_v3_lists_and_no_hidden_type()
```

- [ ] **Step 2:** the run passes; a failure is repaired in the task that owns the rule. If one test takes over a minute, shorten its weeks and say so in the report.
- [ ] **Step 3:** the package gate over the whole workspace. One look at the time of a week on the full map, before and after, by `probe`; more than a tenth slower is reported with the step that costs it.
- [ ] **Step 4:** the lead enters the DEC numbers; the texts of section 9 are changed to the built rule; one log entry lists the rules, the placeholders and this plan's Q-a to Q-t.
- [ ] **Step 5:** commit "Regional guilds: whole-world checks and texts".

## Handed to the balancing

Not part of this plan; long runs need the user's word first. The lines to watch are in section 10 of the spec. Added by this plan: how many regions lack a trade, whether dues and the return of hoards leave the guilds enough to lend on bills and to pay the charter fee, and whether the reward for one member's output (R6) keeps goods from ordinary shelves for long.

**Known and left as it is.** The least reward reads one road far. A market two roads away may still pay more. An empty place whose neighbours do not trade a good gets the ordinary 10% above its own price, and where it has none itself no entry can be made.

## Where each rule is built

| Rule | Task | Rule | Task |
|---|---|---|---|
| CG1, CG2 | R1 | DC1, DC2, DC7 | R9 |
| CG3 | R1, R4, R6, R15 | DC3-DC5, DC8 | R10 |
| CG4 | R3 | DC6 | R11 |
| CG5 | R7 | VF1-VF3 | R12 |
| CG6 | R8, seals in R15 | MH1, MH3 | R13 |
| MG1, MG4 | R1 | MH2, MH4 | R14 |
| MG2 | R2 | PN1-PN3, PN6, PN8 | R15 |
| MG3 | Task 12 of the dispositions plan | PN4, PN5, PN7 | R16 |
| RB1, RB2 | R4 | V3 | R4, R8, R9, R16, R17 |
| RB3, RB4 | R5 | | |
| RB5, RB9 | R3 | | |
| RB6-RB8 | R6 | | |
