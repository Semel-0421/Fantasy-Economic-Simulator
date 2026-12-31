> **Built right before the balance patch stage, and not before (user, 2026-12-27).** Until then this is a document only. The user confirmed this plan on 2026-12-27.

# Splendour, the luxury race and voice by share: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Roles, reviews and gates: `AGENTS.md`, `Docs/superpowers/agent-rules.md`.

**Goal:** whoever consumes fine goods and owns treasure gains splendour, rivals spend their spare coins to keep up, and the yearly review hears each by its share of the nation's splendour.

**Architecture:** one new save section holds a row per house, owner, place and player. Purchases that exist today add to it; once a quarter the rows are ranked and each gets a pace; the present purchases and the present review read pace and share. Every rule is a small pure function from stored figures to a number. Coins move only by `transfer`.

**Tech stack:** Rust, `engine/` (fes-data for keys and the tag, fes-sim for rules). No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-27-splendour-and-voice-design.md` (approved 2026-12-27). Rule names such as SR4 are its names. The spec holds the rule; this plan holds files, names, values left open there, and tests. Read both.

Korean copy: `2026-12-27-splendour-and-voice.ko.md`.

## Global constraints

- Comes after `2026-12-27-participant-dispositions.md` ("the dispositions plan") and after R15 and R16 of `2026-12-27-regional-guilds-opinion-hedge.md` ("the guild plan"). If the guild plan drops its package G, `named` is always false here and nothing else changes.
- The global constraints of the dispositions plan hold here too: names looked up before the first task, placeholders in both `config.csv`, reactions read only stored figures, fixed point and ordered maps, no coin made or lost, no style for rows of the player, limits of `engine/clippy.toml`, a failing test first, short tests, one commit a task, one pull request a package.
- Names below were read on 2026-12-27 on `b344ffe5`.
- Every key and value stands in section 8.8 of the spec. Keys become `config.splendour: SplendourRules` in `fes-data/src/config/splendour.rs`, one `i64` a key. Refused: weeks under 1, `named_permille` under 1000, any other `_permille` outside 0 to 1000.
- Money growth, base rate, minting, debasement, bond limit and order of service never read the section (SV6).
- The new section keeps version 1 until this plan is joined. No save from before this stage is converted.

**Gates** as in the dispositions plan. A task's own run is `cargo nextest run -p fes-sim --all-features <name>` from `engine/`, with the name of its test file. Tests that state an old rule are changed in the task that changes the rule, and named in its report.

## Packages

| Package | Tasks | Spec | Needs |
|---|---|---|---|
| A The figure and the ladder | S1-S3 | 8.1, 8.6, SR1-SR3 | dispositions plan 1, 2; guild plan R15, R16 |
| B The race | S4-S6 | SR4, 8.4 | A; dispositions plan 3, 5, 6 |
| C The voice | S7 | 8.3 | A; dispositions plan 6 |
| D The player's show | S8 | SR5 | A |
| E Whole world and texts | S9 | 9, 10 | all built |

A only counts: nothing in the world reacts to it, so it may go in early and show how much there is to compare. B and C do not need each other. D without C shows a figure that gives no voice yet.

## New files and shared state

| File | Holds |
|---|---|
| `fes-data/src/config/splendour.rs` | all keys of 8.8 |
| `fes-sim/src/agents/splendour.rs` | section `agents.splendour`, counting, fading, the close of week and quarter |
| `fes-sim/src/agents/splendour/ladder.rs` | peers, rival, zeal, pace |
| `fes-sim/src/agents/splendour/owners.rs` | the owners' year and their purchases |
| `fes-sim/src/agents/splendour/voice.rs` | the pot and its parts |
| `fes-sim/src/commands/show.rs` | the player's two commands |
| `fes-sim/src/views/splendour.rs` | the ladder and the view of a place |

| Struct | Column | Index | Task |
|---|---|---|---|
| `Splendour` | `houses`, `places: Vec<Row>` | node | S1 |
| | `owners: Vec<Row>` | group | S1 |
| | `player: Vec<Row>` | nation | S1 |
| | `costs: Vec<[i64; 5]>` (this quarter, then the last four), `closed: Vec<u8>` | group | S5 |
| `ConsumptionSale` | `named: bool` | - | S2 |

## Decided in this plan

The spec left these to the builder, or they came up while reading the code.

| # | Point | Decision |
|---|---|---|
| S-a | What a quarter's figure is | the mean of its 13 weekly figures, not the last one. Else goods shown in the last week of each quarter and taken back a week later would count in full |
| S-b | Rounding | worth is rounded to the nearest whole; a stock loses `(stock + weeks - 1) / weeks` a week, so the last unit goes too. Counted first, faded at the end of the week |
| S-c | Which goods show | High and Best, luxury share above 0, without the tag `capital`. **Narrower than SP1:** cut stone and brick are semi-luxuries in the data. With them the race would bid for the stone of works and workshops. The guild plan leaves them out of names for the same reason. In the building race loose stone and brick still show nothing. The finished work counts under SP2 |
| S-d | Tag `lasting` | clothes, shoes, pottery, cookware, furniture, fine_clothes, books, glassware, mirrors, aether_stove, aether_lamp, rune_clock, rune_cutlery, resonance_horn, stitching_engine, gear_cycle, luneth_silk, varn_cloth, keshite, dravine, mythar. All other goods that show are used up, treasure apart |
| S-e | Goods with tag `treasure` | never counted as a purchase, whoever buys them. Their worth is read each week from the stock at base prices, so a unit offered for sale is gone from the figure by itself |
| S-f | A place's figure | per thousand heads at the quarter's close; 0 without people. Counts sales to its households wherever they bought. What they grew at home is Low grade and what they own on a shelf is no purchase: neither counts |
| S-g | "Before the fund" | the banks act before the houses in a week (`LATE + 1` and `LATE + 16`). So `investing::step` leaves the extra of the coming purchase aside in the house's own week; in the other twelve the race is alone |
| S-h | "While the treasury is short" | the king adds nothing in a week in which the treasury is under its target (`treasury_at_target` of Task 6 of the dispositions plan) |
| S-i | A part too small for one unit | goes on to the next base good. With many dear goods and an equal part for each, a house would else buy nothing. It holds for every purchase of a house, so it now stands in P-f of the dispositions plan and is tested in its Task 2. Coins that meet an empty shelf do not go on: they leave a bid and stay in the purse |
| S-j | The extra and the treasure tenth | the extra stays out of `noble_outflow` (P-m). Else a loud week would buy treasure on top |
| S-k | A year of a firm's costs | from the week's journal: what the group, its facilities and its merchants paid to others for goods, wages, rent, taxes, tolls, fees, carriage, upkeep, interest, premiums, penalties and loan instalments. Not: dividends and profit shares, shares, bonds, deposits, building, payments inside the group, its own show. An owner buys only once four quarters are closed, so nobody races in the first year |
| S-l | An owner's purchase for the tax | paid as a new kind `OwnerConsumption`, booked the way `settle_metal_purchase` books its own kind. A sale for the seller, a drawing by the owner: never a cost that lowers company tax. Owners buy no treasure, since a firm has no place that keeps it |
| S-m | Where the race of a place is read | in the three readers of the wealth effect, by one function that replaces their three copies. **Correction of section 12 of the spec:** order and contract systems do not read the wealth effect today, so they do not read the pace either |
| S-n | A firm's vote | in the nation of its seat, cast by the same function as its holdings. Without holdings there it takes its part of the pot and abstains, as a firm without trade does today |
| S-o | The player | one row per nation, for he may show anywhere. His company row stays empty and never buys by itself. Without a company he stands on the ladder but has no voice and takes no share, as he cannot lobby without one today |
| S-p | Treasure on show | lies in `CargoTable` under the holder id `(6 << 28) + place`. **Correction of 8.7:** nothing of it is in the new section. So saving, coin metal in circulation, balance sheet and seizure go on as for a guild hall |
| S-q | What the ladder hides | pace and zeal. A firm's pace would tell its hidden habit (V2) |
| S-r | Switches | `race_permille` 0 makes every pace 1000, `owner_permille` 0 keeps owners from buying, `voice_permille` 0 makes every pot 0. All three at 0: the world of package A |

## Review focus

Inputs the spec implies and that would hurt a player most. Each has its test in the task named.

1. A nation where nobody shines, where all others have no influence, or a place that lost its people: no pot, figure 0, nothing divides by zero (S1, S7).
2. A firm is closed or goes bankrupt between the last quarter and the review: it is off the ladder, its share goes to the others, and nobody chases a dead rival (S3, S7).
3. The player shows treasure and then leaves, goes into arrears, or saves and loads: it stays on show, the lender can take it, no unit is lost or doubled (S8).
4. The player shows goods bought in the same turn and then cancels the purchase: refused, so no coins come back for goods that are used up (S8).
5. A rich house beside an empty shelf, week after week: the coins stay, the bid stays bounded, the price does not run away in one step (S4).

---

## A. The figure and the ladder

### Task S1: The figure (SP1, SP2)

**Files:** create `config/splendour.rs`, `agents/splendour.rs`, `tests/splendour_figure.rs`; modify `fes-data/src/defs.rs` (`GoodTags::LASTING`, bit 10), `fes-data/src/goods_tags.rs`, both `goods.csv` (tag and header comment), both `config.csv`, `economy/treasure.rs`, `agents/module.rs`, `pipeline.rs` (after `local_rule::close_week`), `tests/fullscale_tags.rs`.

**Interfaces, produced:**

```rust
pub enum Host { House(i32), Owner(i32), Place(i32), Player(i32) }     // node, group, node, nation
pub struct Row { pub used: i64, pub lasting: i64, pub sum: i64, pub quarters: [i64; 4], pub pace: i32 } // newest quarter first; pace starts at 1000
pub fn shows(db: &GameDatabase, good: i32) -> bool;                                  // S-c
pub fn worth(units: i64, base_price: i64, share: Fx, named_permille: i64) -> i64;    // units x price x named / 1000, then x share
pub fn faded(stock: i64, weeks: i64) -> i64;                                         // S-b
pub(crate) fn count(world: &mut WorldState, db: &GameDatabase, host: Host, good: i32, units: i64, named: bool);
pub fn figure(world: &WorldState, services: &Services, host: Host) -> i64;           // used + lasting + treasure part, now
pub(crate) fn close_week(ctx: &mut SimContext);   // adds the figure to `sum`, fades, closes the quarter in week 13
pub fn base_worth(world: &WorldState, db: &GameDatabase, h: Holder) -> i64;          // economy/treasure.rs
```

- `base_price` is the price of the graded item (`GoodDef.base_price`), so Best is worth more than High.
- `owners` grows with `GroupTable` as `sync_group_claims` does.

- [ ] **Step 1: failing tests** in `splendour_figure.rs`:

```rust
#[test] fn ten_high_ales()                // worth(10, 900, share of semi High, 1000) == 8_100; named 1500: 12_150
#[test] fn low_and_mid_count_nothing()    // ten Mid ales, ten Low silks: figure stays 0
#[test] fn building_stone_shows_nothing() // High brick, Best cut_stone: 0
#[test] fn it_fades_to_nothing()          // faded(8_100, 52) == 7_944; faded(1, 208) == 0; faded(0, 52) == 0
#[test] fn silk_lasts_longer_than_ale()   // equal worth: after 52 weeks silk keeps over 700, ale under 400 of 1_000
#[test] fn treasure_counts_a_quarter_and_never_wears()  // base worth 1_000: 250, and 250 again after a year
#[test] fn treasure_offered_for_sale_is_gone()
#[test] fn a_quarter_is_the_mean_of_its_weeks()         // 1_300 in one week of 13: 100 (S-a)
#[test] fn a_place_without_people_is_zero()             // Review focus 1
#[test] fn one_and_eight_workers_and_a_save_give_the_same_rows()
```

  `fullscale_tags` checks that both data sets carry `lasting` on exactly the goods of S-d.
- [ ] **Step 2:** the run fails to compile. **Step 3:** implement. **Step 4:** passes, with `fullscale_tags`, `metals_treasure`. **Step 5:** commit "Fine goods and treasure add up to splendour".

### Task S2: Who shows (SP3)

**Files:** create `tests/splendour_hosts.rs`; modify `economy/household_cash.rs` (`ConsumptionSale.named`), `economy/pricing/reprice.rs` (`buy`), `agents/purses_systems.rs` (`settle_spending`, beside `treasure::keep`), `economy/name_demand.rs` (`buy_names`), `economy/house_demand.rs`.

- `named`: the lot has a mark in `LotBook.marks` whose name is still held.
- The place is `household_account_node(sale.buyer)`. A house's row is that of its node. The king is the row of the nation's node: his two treasures are `Holder::Noble(nation node)` and `Holder::Crown(nation)`; the state's treasure is not his.

- [ ] **Step 1: failing tests:** `a_place_counts_what_its_people_buy_near_and_far` (own market and a market it reaches: both on the buyer's row, none on the market's), `twice_the_price_the_same_splendour`, `a_named_good_counts_half_as_much_again`, `an_expired_name_counts_as_none`, `a_house_counts_its_purchases`, `the_king_is_house_and_crown_together` (base worth 600 and 400: 250), `jewellery_counts_once` (bought by households: only the treasure part), `guilds_banks_wholesalers_and_state_enterprises_stay_at_zero`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `houses_consume`, `name_demand`, `household_reach`. **Step 5:** commit "Places, houses and the king show what they buy".

### Task S3: The ladder and the pace (SR1-SR3, SV7)

**Files:** create `agents/splendour/ladder.rs`, `views/splendour.rs`, `tests/splendour_ladder.rs`; modify `agents/splendour.rs` (close of the quarter), `views.rs`, `views/settlement.rs`.

**Interfaces, produced:**

```rust
pub fn pace(mine: i64, rival: i64, zeal: i64, race_permille: i64) -> i32;   // 1000 + race x zeal / 1000 x smaller / larger, in i128
pub fn zeal(world: &WorldState, host: Host) -> i64;                         // 1000, 500 or 0 (SR3); player 0; no type or habit drawn: 0
pub fn peers(world: &WorldState, services: &Services) -> Vec<Vec<Host>>;    // SR1, living hosts only
pub fn rivals(figures: &[i64]) -> Vec<Option<usize>>;                       // peers in id order; next above, first looks at second
pub fn voiced(world: &WorldState, services: &Services, nation: i32) -> Vec<Host>; // houses, king, owners; the player when he has a company
pub struct Rung { pub host: Host, pub figure: i64, pub share_permille: i32, pub rival: Option<Host>, pub missing: i64 }
pub fn ladder(world: &WorldState, services: &Services, nation: i32) -> Vec<Rung>;       // highest first
pub struct PlaceShow { pub per_thousand: i64, pub rank: i32, pub peers: i32 }
```

- A house: a village's node, a city that is its own `city_holder`, a nation's node. An owner: kinds company, private enterprise, trading company and carrier, `is_player == 0`, not `blocks_new_business`. In one nation the peers are the owners in id order, then the player.
- Rank, rival and pace read `quarters[0]`; `share_permille` reads the sum of the four quarters. Between two closes nothing changes.
- `missing` is what is lacking to stand above the rival; 0 for the first. The settlement view gets `PlaceShow`.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_pace_of_the_spec() {
    for (mine, rival, zeal, want) in [(900, 1_000, 1_000, 1_900), (100, 1_000, 1_000, 1_100), (900, 1_000, 500, 1_450),
        (900, 1_000, 0, 1_000), (0, 0, 1_000, 1_000), (0, 1_000, 1_000, 1_000), (1 << 60, 1 << 60, 1_000, 2_000)] {
        assert_eq!(pace(mine, rival, zeal, 1_000), want);
    }
}
#[test] fn one_looks_one_rung_up()          // 500, 900, 900, 100: 3rd looks at 2nd, 2nd at 3rd (first looks at second), 1st at 3rd, 4th at 1st
#[test] fn who_stands_alone_does_not_race()
#[test] fn peers_are_of_the_same_kind()     // houses by level and nation, kings by continent, owners and player by nation, villages by region, cities by nation
#[test] fn a_closed_firm_leaves_the_ladder()             // Review focus 2: the next one up is a living firm
#[test] fn the_pace_holds_for_a_quarter()                // a purchase in week 3 changes no pace before the close
#[test] fn the_ladder_shows_no_pace_and_no_type()        // S-q
#[test] fn the_player_without_a_company_has_no_voice()   // on the ladder, share 0, not in `voiced`
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `settlement_view`. **Step 5:** commit "A public ladder of splendour".

---

## B. The race

### Task S4: Houses and the king (SR4, SB1, SB2)

**Files:** create `tests/splendour_houses.rs`; modify `economy/house_demand.rs`, `agents/nobles.rs` (`NobleSystem::execute`), `agents/investing.rs`, `economy/treasure.rs` (`noble_outflow`).

**Interfaces, produced:**

```rust
pub struct Table { pub payer: Account, pub kind: TransferKind, pub host: Host, pub market: usize, pub budget: i64, pub fine_only: bool }
pub fn buy_for_table(world: &mut WorldState, services: &Services, table: &Table) -> i64;   // buy_for_house becomes a call of it
pub fn extra(spent: i64, cash_after: i64, reserve: i64, pace: i32) -> i64;                 // spent x (pace - 1000) / 1000, at most cash_after - reserve, at least 0
pub(crate) fn race_extra(world: &WorldState, services: &Services, house: i32, spent: i64) -> i64; // reserve = keep + set_aside; 0 by S-h
```

- `fine_only` leaves out every good that does not show and goes Best before High. N3 decides about necessities as before.
- `NobleSystem` buys the extra right after the week's ordinary goods and wages. `investing::step` takes `race_extra` of the coming week off what is above keep (S-g).

- [ ] **Step 1: failing tests:** `a_house_in_a_race_spends_more` (`extra(200, 9_800, reserve, 1_900)`: reserve 5_000: 180; 9_700: 100; 9_900: 0; pace 1_000: 0), `the_extra_buys_best_then_high_and_nothing_else`, `an_empty_shelf_leaves_one_bid_and_the_coins` (Review focus 5: three weeks in a row, the bid of a week is no larger than one budget buys), `no_best_bread_while_the_place_is_short` (met 899 of 1_000), `the_king_waits_for_the_treasury`, `the_fund_leaves_the_extra_alone`, `an_improver_does_not_race`, `the_extra_buys_no_treasure` (same treasure budget next week with and without it), `a_race_never_goes_under_the_keep` (two equal extractors, 26 weeks), `a_house_pays_no_luxury_tax`, `coins_are_conserved_over_a_quarter`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `houses_consume`, `investing_types`. **Step 5:** commit "Houses and the king race for splendour".

### Task S5: Private owners (SR4, SB1, SB2)

**Files:** create `agents/splendour/owners.rs`, `tests/splendour_owners.rs`; modify `agents/splendour.rs`, `agents/module.rs` (a system `agents.splendour`, Finance, right after `agents.nobles`), `stats/journal.rs` and `stats/save.rs` (`OwnerConsumption`), `economy/fiscal.rs` (`receipt_class`: a sale), `stats/{aggregate,disclosure}.rs` (`closing_sales`, `sales`), `agents/intermediation/tax_books/`, and the other matches the compiler names.

**Interfaces, produced:**

```rust
pub fn owner_budget(cash: i64, year: i64, pace: i32, rules: &SplendourRules) -> i64;
// spare = cash - year x owner_keep_weeks / 52; spare x owner_permille / 1000 x pace / 1000, at most spare, at least 0
pub fn may_show(world: &WorldState, group: i32) -> bool;   // an owner of S3, four closed quarters, nothing overdue
```

- In week `turn % 13 == group % 13`, on the market of `nodes.core[groups.node[group]]`, paid by `Account::Group(group)` with `fine_only`.
- Overdue: a row of `NpcLoanTable` with `overdue_weeks > 0` whose borrower is the group or a merchant of it, or a bond of the group with `overdue > 0`.
- `close_week` adds the week's costs (S-k) in one pass over `journal.week_records`; `owner_group` tells whose payment it is.

- [ ] **Step 1: failing tests:** `five_percent_of_what_is_spare_times_the_pace` (`owner_budget`: 10_000, 2_000, 1_000: 400; 1_500: 600; year 10_000: 0; cash 0: 0), `nobody_races_in_the_first_year`, `only_running_costs_make_the_year` (wages 100, dividend 500, shares 300, own show 50, a payment to its own facility 70: 100), `a_firm_in_arrears_buys_nothing` (its own loan; a loan of its merchant; its bond), `it_buys_at_its_seat_once_a_quarter`, `it_buys_no_treasure_and_no_bread_in_a_short_place`, `the_company_tax_stays_the_same` (same week with and without the purchase), `the_players_company_never_buys_by_itself`, `an_estate_and_a_closed_company_buy_nothing`, `coins_are_conserved_over_a_quarter`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with the tests of `tax_books` and `stats_series`. **Step 5:** commit "Owners spend what lies idle to be seen".

### Task S6: The rich of a place (SR4)

**Files:** create `tests/splendour_places.rs`; modify `economy/pricing/mod.rs` (346-363), `economy/pricing/consumption.rs` (`own_wish`), `agents/demand_forecast.rs` (634), `agents/demand_forecast/bid_pass.rs` (`NodeDemand::of` and its reader).

**Interfaces, produced:**

```rust
pub struct LuxuryWeights { pub ordinary: i64, pub fine: i64 }   // raw Fx; fine = ordinary x pace
pub fn luxury_weights(cash: &HouseholdCash, households: &HouseholdState, node: usize, level: usize, pace: i32,
    config: &SimulationConfig) -> LuxuryWeights;                // today's wealth effect in it, its cap untouched
```

- A good that shows reads `fine`, any other `ordinary`. Pricing keeps one `bool` a good beside `good_luxury_share`; the cell loop gets one choice and no second pass.

- [ ] **Step 1: failing tests:** `an_even_pace_changes_no_wish` (pace 1_000: every cell of the sample map bit for bit as before), `only_fine_goods_feel_the_race` (pace 1_900: the luxury part of High and Best 1.9 times, Low, Mid and brick the same), `the_necessity_part_stays` (`met` equal), `the_race_comes_on_top_of_the_wealth_effect` (wealth at its cap of 4: weight 7.6 times), `nobody_spends_what_is_not_left` (sales of luxuries at most the spare coins), `the_three_readers_agree` (pricing, forecast and bids: same wish for every fine good of three places).
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `household_reach`, `fresh_first`, the unit tests of `pricing` and `demand_forecast`. One look at the time of the pricing step by `probe`, before and after; more than 3% slower goes into the report. **Step 5:** commit "The rich of a place keep up with the next town".

---

## C. The voice

### Task S7: The pot (SV1-SV6)

**Files:** create `agents/splendour/voice.rs`, `tests/splendour_voice.rs`; modify `agents/policy_system.rs` (`weigh`, `count_holding`), `tests/royal_vote.rs`.

**Interfaces, produced:**

```rust
pub fn pot_parts(influence: i64, shown: &[i64], voice_permille: i64) -> Vec<i64>;
// pot = influence x voice / 1000; each pot x own / sum, in i128, rounded down; all 0 when the sum is 0
fn cast(&self, h: &Holding, influence: i64, votes: &mut Votes);   // the second half of count_holding
```

- Order in `weigh`: holdings, lobbying, placed capital, **pot**, king's weight on the sum with the pot. `total` grows by the parts given out, not by the pot.
- `shown` is the sum of the four closed quarters of each host in `voiced`. Houses and king cast by `stance`, owners and the player's company by `cast` with their holding in that nation (S-n). `last_group_influence` (O1) includes the part.
- The test `a_house_that_placed_nothing_has_no_voice` becomes `a_house_that_placed_and_showed_nothing_has_no_voice`.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_pot_of_the_spec()     // pot_parts(1_000, [400, 250, 150, 200], 300) == [120, 75, 45, 60]
#[test] fn nobody_shines_no_pot()    // shown [0, 0]; influence 0; no host; voice 0: all zero, total unchanged (Review focus 1)
#[test] fn the_brightest_king_reaches_step_four_and_never_five()
    // others 1_000_000 and abstaining, five reviews: 433 permille of the splendour: step 3; 434: 4; 1_000: 4
#[test] fn an_outshone_king_reaches_step_three()        // 0 permille: 3, as without a pot
#[test] fn a_house_that_shines_is_heard()               // placed nothing, showed all: its stance moves the toll total by the whole pot
#[test] fn the_people_of_a_place_never_enter()          // a place with a thousand times the splendour: same parts
#[test] fn a_show_in_the_last_quarter_counts_a_quarter()
#[test] fn a_closed_firms_share_goes_to_the_others()    // Review focus 2
#[test] fn a_firm_without_trade_here_abstains()         // total grows, tolls, prices and goods do not
#[test] fn the_same_bribe_weighs_less()                 // net over total falls to 1_000 / 1_300 of what it was
#[test] fn the_money_rules_do_not_read_splendour() {
    // same books, all rows 0 and all rows 1_000_000_000: base rate, statutory rate, pledge_cap, should_debase,
    // state_spread, state_service_due and the year's coinage are equal
}
```

- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `royal_vote`, `policy_commands`, `bank_types`. **Step 5:** commit "Voice in the review by share of splendour".

---

## D. The player's show

### Task S8: Goods and treasure on show (SR5)

**Files:** create `commands/show.rs`, `tests/splendour_player.rs`; modify `agents/cargo.rs` (holder id, `holder_owns`), `agents/balance_sheet.rs`, `agents/bank_seizure.rs`, `agents/intermediation/carriage/dispatch.rs` (881-890), `stats/inventory.rs` (240), `stats/losses.rs` (a cause `Shown`), `agents/splendour.rs` (`figure`), `commands/player_command.rs`, `views/splendour.rs`, `tests/{serde_roundtrip,web_fixtures}.rs`.

**Interfaces, produced:**

```rust
pub struct ShowGoods { pub good: i32, pub quantity: i32 }
pub struct TakeBackTreasure { pub good: i32, pub quantity: i32 }
pub fn show_holder(place: i32) -> i32;             // (6 << 28) + place
pub fn show_place_of(holder: i32) -> Option<i32>;
pub struct GoodsShown { pub node: i32, pub good: i32, pub quantity: i32, pub counted: i64, pub turn: i32 }  // event
```

- Both commands need the player at a place inside a nation, not on the way. `ShowGoods` takes from the cart what `untagged_quantity` allows: no goods of another owner, none with an open receipt. A good that is neither treasure nor shows is refused with the reason.
- Fine goods leave the cart as `LeaveGoods` removes them, with cause `Shown`, and count lot by lot, a sealed lot as named. Treasure of any grade moves to `show_holder(place)` with its cost basis; back only at that place and within the room of the cart, as `MoveGuildHallCargo` does it.
- Every place that asks `guild_hall_of` today asks `show_place_of` too; the five are in the list of files. The view lists what is on show and where.

- [ ] **Step 1: failing tests:** `silk_is_used_up_and_counts_at_once`, `plate_stays_his_and_counts_a_quarter`, `taken_back_it_no_longer_counts`, `only_where_it_stands_and_only_what_the_cart_holds`, `goods_of_this_turn_and_goods_of_others_are_refused` (Review focus 4: buy, show: refused; cancel still works), `mid_silk_and_bricks_are_refused_with_the_reason`, `not_on_the_way`, `a_show_abroad_counts_abroad`, `the_show_stays_when_he_leaves_and_after_loading`, `the_lender_can_take_it` (Review focus 3: seized once, off the figure), `his_wealth_does_not_change_by_showing_treasure`, `coin_metal_on_show_is_still_counted` (metal ledger equal before and after), `the_commands_round_trip`.
- [ ] **Step 2:** the run fails. **Step 3:** implement. **Step 4:** passes, with `serde_roundtrip`, `web_fixtures`, `metals_flows`, `systems_finance_a`. **Step 5:** commit "The player puts goods on show".

---

## E. The whole world

### Task S9: All rules together, texts

**[Lead 12-30]** Built as one package with Task K11 of the building race plan, at the very end, after building race F. No test and no text of either task is dropped; what both ask for is written once, and the report of the package lists for each step of both where it went. Until it joins, this plan counts as open.

**Files:** create `tests/splendour_world.rs`; modify `Docs/GDD/03_Decisions.md`, the texts of section 9 of the spec, the decision log.

- [ ] **Step 1: tests:**

```rust
#[test] fn a_year_and_a_quarter_conserve_every_coin()      // sample map, 65 weeks, assert_conserved each week, so that owners race too
#[test] fn one_and_eight_workers_give_the_same_world()     // 26 weeks, equal save bytes
#[test] fn save_load_and_go_on_gives_the_same_week()       // at weeks 6, 12, 13 and 51
#[test] fn with_all_switches_off_nothing_reads_the_figure()  // S-r: rows all 0 against rows all 1_000_000_000 at the start: same coins, prices and steps after 53 weeks
#[test] fn no_pace_leaves_its_bounds()                     // each week, every row: 1_000..=2_000
#[test] fn parts_never_exceed_the_pot()                    // the review of week 52, every nation
```

- [ ] **Step 2:** the run passes; a failure is repaired in the task that owns the rule. If one test takes over a minute, shorten its weeks and say so in the report.
- [ ] **Step 3:** the package gate over the whole workspace. One look at the time of a week on the full map, before and after, by `probe`; more than a tenth slower is reported with the step that costs it.
- [ ] **Step 4:** the lead enters the DEC numbers; the texts of section 9 are changed to the built rule; the setting text of section 3 goes to the client with the ladder; one log entry lists the rules, the placeholders and this plan's S-a to S-r.
- [ ] **Step 5:** commit "Splendour: whole-world checks and texts".

## Handed to the balancing

Not part of this plan; long runs need the user's word first. The lines to watch are in section 10 of the spec. Added by this plan: whether a place's higher wish makes its households hold back more coins and sell treasure sooner (both read the sum they wish to spend), how many base goods share a house's part before one unit is affordable, and whether a first year without owners in the race leaves a jump at its end.

**Known and left as it is.** The race of a place mostly moves its spending from Low and Mid to High and Best: it adds coins only where some are left after necessities. A figure counts base prices of the data, so a new price level at the balancing moves all figures together and changes no share.

## Where each rule is built

| Rule | Task | Rule | Task |
|---|---|---|---|
| SP1, SP2 | S1, names in S2 | SV1-SV5 | S7 |
| SP3 | S2, player in S8 | SV6 | S7 |
| SR1-SR3 | S3 | SV7 | S3, S8 |
| SR4 | S4, S5, S6 | SB1, SB2 | S4, S5 |
| SR5 | S8 | SB3 | S1, S7 |
| | | SB4, SB5 | S4, S5, S9 |
