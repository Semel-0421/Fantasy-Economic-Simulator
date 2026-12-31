> **Built right before the balance patch stage, and not before (user, 2026-12-27).** Until then this is a document only.

# Participant dispositions: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Roles, reviews and gates: `AGENTS.md`, `Docs/superpowers/agent-rules.md`.

**Goal:** every kind of participant with an open decision gets 2 or 3 strategies that answer what the other side did last, houses consume, invest and rule, and the coins of the wholesaler and the crown have a way on.

**Architecture:** one byte per row says the strategy, drawn once from the seed. Each strategy is a small pure function from stored figures to a step or an amount; the systems that exist today call it. New memory lives in three save sections; coins move only by `transfer`.

**Tech stack:** Rust, `engine/` (fes-data for keys, fes-sim for rules). No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-27-participant-dispositions-design.md` (approved 2026-12-27). Rule names such as G11 are its names. The spec holds the rule; this plan holds files, names, values left open there, and tests. Read both.

Korean copy: `2026-12-27-participant-dispositions.ko.md`.

## Global constraints

- Start on the then-current `rust-port`. The names below were read on 2026-12-27 on `6432c27e`. **Before Task 1:** look up every path and function named here, write the changed ones into the task report, and stop only where a rule no longer fits.
- Every number is a placeholder from section 7.15 of the spec and lives in `data/free/config.csv` and `data/fullscale/config.csv`. No number in code but 13 and 52 weeks.
- A reaction reads only what was stored at the last review (C3). A rule never reads another row's move of the same week.
- Fixed point only (`Fx`, `i64`), ordered maps, no float. Same result with 1 and with 8 workers.
- No rule creates or destroys a coin (C6). Money growth, base rate, statutory rate, minting, debasement, bond limit, order of service and default read neither a disposition nor the ledger of Task 5 (D10, D11).
- A row the player controls has no disposition (C5).
- Limits of `engine/clippy.toml` (cognitive complexity 15, 80 lines a function, 7 arguments, nesting 4) and 1,000 lines a file.
- Each behaviour starts with a failing test. Tests check rules and technical faults, never recorded numbers of the economy. Every test here is short; no multi-year run without the user's word.
- The three new sections stay version 1 until this plan is joined. A save made between two tasks need not load, nor does one from before the plan: the engine already refuses those with a message (`tests/old_save.rs`: a missing section, an older contract section, another data hash). No converter is written.
- Stage by path, one commit a task, the agent's own co-author trailer. One pull request a package, pushed when the package is finished.

**Gate of every task**, from `engine/`: the task's own tests, then `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`. **Gate of every package:** `cargo nextest run --workspace --all-features`.

Integration tests go into new files under `engine/fes-sim/tests/`, each added as a `mod` line in `tests/main.rs`. Helpers: `common::{build_sample, sample_config, assert_conserved, assert_saved_and_loaded}`, `common::fiscal::{fill_purse, set_short, crown_of, wallet_of}`, `common::banks`, `common::on_tiles::build`.

## Packages

| Package | Tasks | Spec | Needs |
|---|---|---|---|
| P1 Types, houses as consumers and investors | 1-3 | 7.1-7.3 | - |
| P2 Wholesaler | 4 | 7.5 | 1 |
| P3 King, treasury, voice | 5, 6 | 7.4 G8-G15 | 1-3 |
| P4 Toll, relief, works | 7-10 | 7.4 G1-G7 | 1-3, 6 |
| P5 Banks, lobbying | 11 | 7.6, 7.8 | 1 |
| P6 Insurance, carriers | 12, 13 | 7.7, 7.9 | 1; Task 12 also package A of `2026-12-27-regional-guilds-opinion-hedge.md` |
| P7 Whole world and texts | 14 | 8, 9 | all built |

P1 to P4 carry what the user asked for by name. P2, P5 and P6 touch different files and may run beside P3 and P4, but Task 12 waits for package A of the regional guilds plan (user, 2026-12-27: guilds belong to a region). The order is: Tasks 1-8, package A of `2026-12-27-building-race.md` (works buy their material week by week), Tasks 9-11, package A of the regional guilds plan, Tasks 12-14, the rest of that plan. P5 and P6 may be dropped without harm to the others. Builder and reviewer are picked per package when the time comes; the opposite side reviews.

## New files and shared state

| File | Holds |
|---|---|
| `fes-data/src/config/dispositions.rs` | all keys of 7.15 as `config.dispositions: DispositionRules` |
| `fes-sim/src/agents/dispositions.rs` | the types, the draws, section `agents.dispositions` |
| `fes-sim/src/agents/investing.rs` | `fund_move`, a house's quarter, the crown's quarter |
| `fes-sim/src/economy/house_demand.rs` | what a house buys on its market |
| `fes-sim/src/agents/trade_books.rs` | section `agents.trade_books` |
| `fes-sim/src/agents/local_rule.rs`, folder `local_rule/` | section `agents.local_rule`; `toll.rs`, `relief.rs`, `works.rs`, `farm.rs`; the yearly system |
| `fes-sim/src/economy/state_loans.rs` | what the state owes the crown and the houses |
| `fes-sim/src/views/dispositions.rs` | V1, V2 |

All place columns are indexed by node, so the king is the row of the nation's node (his house is `Account::Noble(nation node)`), and a territory is the row of its region node.

| Struct | Column | Index | Task |
|---|---|---|---|
| `Dispositions` | `household`, `house`, `ruling: Vec<u8>` | node | 1 |
| | `style: Vec<u8>` | group | 1 |
| `LocalRule` | `income_year`, `income_last: Vec<i64>` | node | 2 |
| | `stable_weeks: Vec<i32>`, `short_after_king: Vec<i64>` | nation | 5 |
| | `loans: Vec<StateLoan>` | - | 5 |
| | `placed_sum: Vec<i64>` (weekly sums for the year's average), `gifts_year: Vec<i64>` | node | 6 |
| | `gate_income_year`, `gate_income_last: Vec<i64>`, `vote_dir: Vec<i8>` | nation | 6 |
| | `toll_step`, `toll_dir: Vec<i8>`, `toll_year`, `toll_last`, `toll_week: Vec<i64>` | node | 7 |
| | `relief_step: Vec<i8>` | node | 8 |
| | `set_aside: Vec<i64>` | node | 9 |
| `TradeBooks` | `margin_step: Vec<i8>`, `bought`, `bought_before`, `bought_coins: Vec<i64>`, `unserved: Vec<bool>` | group | 4 |
| | `premium_step: Vec<i8>`, `premiums`, `claims`, `claims_last: Vec<i64>` | group | 12 |
| | `loads`, `faults: Vec<i32>` | group | 13 |

## Decided in this plan

The spec left these to the builder, or they came up while reading the code. None changes a rule of the spec.

| # | Point | Decision |
|---|---|---|
| P-a | Holder id of a house in the bond and share tables | one id for both: `house_holder(node) = -(1 << 30) + node`. Free of groups, nations, funds (near `i32::MIN`) and the player. Every branch on `holder < 0` must ask for a house first. The crown purse, for company bonds only: `crown_holder(nation) = -(1 << 30) - 1 - nation` |
| P-b | How a loan of the king shows in the journal | a new `TransferKind::CrownLoan` for the principal, both ways, class `ReceiptClass::Debt`, so that statistics do not call it a gift. Interest is `Interest`. A transfer stays `CrownGrant` |
| P-c | How a territory's toll is counted | by the place in the payment: `ancestor_at(place, Region)`. Toll and specialty surcharge both count. A toll paid late counts for no territory and stays with the treasury whole |
| P-d | How the lord gets his part | one weekly transfer from the treasury, new `TransferKind::TollPart`; `is_tax_outflow` names it, so that net tax and the bond limit lose it (A2) |
| P-e | Which journal kinds are income of a house | tax (also `CompanyTaxDistribution`, off in today's data), every `Transfer` from a vassal or from households (aid, and what villagers pay for their freedom, `emancipate`), toll part, dividend, interest. Not: fund units sold, bonds redeemed, loans repaid, treasure sold |
| P-f | What a house wants on its market | base goods of class `luxury`, then `semi`, then `necessity` when N3 allows; an equal part of the budget for each; the best grade first. A part too small for one unit goes on to the next base good; coins that meet an empty shelf do not, they leave a bid |
| P-g | Which road a house paves | the first route by row that starts at its place, leads to a town and still has an unpaved tile in the land of its place; of it, the first 3 such tiles |
| P-h | When a road pays for an extractor | cost and 8 years of upkeep are at most 8 times (last year's toll part x the share of the route's charge that the paving saves). **[Lead 12-29]** The charge, not the travel weeks: by W16 of the tile design paving lowers the charge and the danger of a tile, never its time. Danger is not counted |
| P-i | A bank's own policy | the existing column `PrivateBanks.policy` holds the type's policy of a bank run by an NPC. No new state; a player who takes the bank over starts from it |
| P-j | How a trip remembers its insurer | premium and raid fall in the same call today (`job_trip.rs`), so the insurer is passed on as a value; a claim still owed already names its debtor |
| P-k | Personality of a firm's founder | `personality_*` order is cautious, normal, aggressive; "bold" in the spec is aggressive. The style byte of a firm is that index |
| P-l | Where a firm's record enters | `CarriageFaultForecast` raises the least freight that a faulty firm can offer; the customer still takes the lowest freight |
| P-m | What the treasure tenth of a house reads | `treasure::noble_outflow` sums every payment out of the purse. With this plan that would buy treasure for a tenth of each investment. It leaves out: units and bonds bought, loans and gifts to the state, the price of works. Goods, wages, upkeep and aid stay in |
| P-n | When a year is closed | The national review runs in the first week of the new year. The guilds' and firms' year closes at the end of the last week. A house's income closes at the end of the first week of the new year, after that week is added: household tax is paid once a year, in that week and before the review, so an earlier close would leave the first year with no income at all. Toll and gate income move from `year` to `last` one week later, after the review has compared two whole years and before that week is added. `placed_sum` and `gifts_year` are cleared then too |
| P-o | Relief where the data split the tax by allotment | `tax_state_allotment_permille` is set in no data file today. Where it is set, companies pay through `collect_allotted_tax`, which knows no share of the place's house; relief then reaches households only |
| P-p | The player's tolls | the player pays tolls as `Tax` today (`commands/travel.rs` 454, `commands/walk.rs` 204), so nothing can tell them from other tax. They become `RoadToll`, the kind of a merchant's own tolls. Territory (Task 7) and gate income (Task 6) then count them like any other |
| P-q | When a house is short | `needs = keep * (52 - week of the year) / 52`: what it still has to last for until the next tax. It buys above `keep` and gives back only under `needs`. With `keep` as both lines, a purse filled once a year would buy units in spring and sell most of them back in autumn, every year |
| P-r | A house's income before its first year is over | 52 weeks of its tax shares, worked out as `opening_purses` does, whatever `start.noble_purse_weeks` says. The full map starts houses with an empty purse (0 weeks), which would make their first keep 0 |

## Review focus

Inputs the spec implies and that would hurt a player most. Each has its test in the task named.

1. A place that lost all its people: last year's income 0, purse 0. No division by zero, keep 0, no toll or relief change out of nothing (Task 2, 7).
2. A save made in the middle of a quarter: types and steps come back as they were, and the next week equals that of the world that went on (Task 1, 14).
3. The player buys control of a bank, or loses it, in the middle of a quarter: the player's setting holds at once and the type returns at the next quarter (Task 11).
4. The lord's farm fails, is auctioned or closes while the house holds its row: the row goes with it, no share is left without a facility (Task 10).
5. A nation held or in arrears that owes its king: nothing is repaid, nothing is counted as late, service of bonds is untouched (Task 5).

---

## P1. Types, consumers, investors

### Task 1: Types, draws, keys

**Files:** create `fes-data/src/config/dispositions.rs`, `fes-sim/src/agents/dispositions.rs`, `fes-sim/src/views/dispositions.rs`, `fes-sim/tests/dispositions_types.rs`; modify `fes-data/src/config/{mod,fields,defaults,parity}.rs`, both `config.csv`, `fes-sim/src/agents/{mod,module}.rs`, `agents/production/mod.rs` (line 150, beside `draw_habits`), `agents/intermediation/hiring/succession.rs` (`form_company`).

**Interfaces, produced:**

```rust
// fes-data: shares are whole permille; a field is its key without the prefix where that is unique
pub struct DispositionRules { pub household_investing: [i64; 3], pub house_investing: [i64; 3],
    pub ruling: [i64; 3], pub wholesaler: [i64; 2], pub bank: [i64; 3], pub guild: [i64; 2],
    pub bank_policy: [[i64; 3]; 3], /* + one i64 per single key of 7.15 */ }
// fes-sim
pub enum Investing { Trend, Value, Safe }          // 0, 1, 2
pub enum Ruling { Improver, Extractor, Matcher }   // 0, 1, 2
pub const NO_TYPE: u8 = u8::MAX;
pub fn draw(seed: u64, stream: &str, row: i32, shares: &[i64]) -> u8;
impl Dispositions {
    pub fn households(&self, node: i32) -> Investing;
    pub fn house(&self, node: i32) -> Investing;
    pub fn ruler(&self, node: i32) -> Ruling;
    pub fn style(&self, group: i32) -> Option<u8>;           // None: NO_TYPE
    pub fn set_style(&mut self, group: i32, style: u8);
    pub fn fit(&mut self, seed: u64, nodes: usize, groups: &GroupTable, rules: &DispositionRules);
}
```

- Style by kind: wholesaler 0 thin, 1 stock; trade bank 0 expander, 1 prudent, 2 matcher; guild 0 undercutter, 1 cartel (from the regional guilds plan on, merchant guilds only); trading company and carrier 0 cautious, 1 normal, 2 aggressive (P-k), drawn 333/334/333 at the start of the world, taken from the founder in `form_company`. Every other kind, and any row with `is_player`, has `NO_TYPE`.
- Streams: `agents.dispositions.` + `households`, `house`, `ruling`, `wholesaler`, `bank`, `guild`, `firm`. `fit` draws rows added since the last call, as `draw_habits` does; `set_style` may write a row before `fit` has seen it, and marks the rows it skips as `UNDRAWN` (254), which `fit` then draws.
- Keys of 7.6: `bank.<type>_loan_offset_permille`, `bank.<type>_term_margin_permille`, `bank.<type>_invest_share_permille`; the matcher has no offset key. Refuse shares that do not sum to 1000, a negative share, and a bank value outside `POLICY_MIN..=POLICY_MAX`.
- The view starts with `DispositionsView { houses: Vec<HouseLine>, groups: Vec<GroupLine> }`: node or group, and the type as `Option<u8>`. Later tasks add their step. Owners' habits, founders' styles and merchants' types are never in it (V2): the line of a firm has `None`.

- [ ] **Step 1: failing tests.** In `dispositions.rs` (unit) and `dispositions_types.rs`:

```rust
#[test] fn draws_keep_their_shares() {
    let shares = [300, 200, 500];
    let mut seen = [0i64; 3];
    for row in 0..10_000 { seen[draw(7, "agents.dispositions.households", row, &shares) as usize] += 1; }
    for (n, share) in seen.iter().zip(shares) { assert!((n / 10 - share).abs() <= 20, "{seen:?}"); }
}
#[test] fn a_draw_hangs_on_seed_stream_and_row_only()       // same call twice equal; another order of rows equal
#[test] fn shares_that_do_not_sum_to_1000_are_refused()     // rule.improver_permille,500 -> load error names the key
#[test] fn types_come_back_from_a_save_and_are_not_drawn_again()  // set_style on one row, save in week 6, load: same bytes
#[test] fn the_view_hides_styles_of_firms()                 // carrier and trading company: type None; bank, guild, wholesaler: Some
#[test] fn a_firm_keeps_its_founders_style_when_rows_are_drawn_later()  // set_style, then fit: unchanged
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features dispositions` fails to compile.
- [ ] **Step 3:** implement the interfaces above. `fit` runs when the world is built and each week after rows were added.
- [ ] **Step 4:** the same command passes; `cargo nextest run -p fes-data` passes.
- [ ] **Step 5:** commit "Dispositions: types, draws and keys".

### Task 2: Houses as consumers (N1-N4)

**Files:** create `economy/house_demand.rs`, `agents/local_rule.rs`, `tests/houses_consume.rs`; modify `agents/nobles.rs` (`NobleSystem::execute`; `opening_purses` takes the weeks), `agents/start/balances.rs` (its caller), `pipeline.rs` (line 341, after `fiscal::close_week`), `agents/module.rs`.

**Interfaces, produced:**

```rust
pub fn buy_for_house(world: &mut WorldState, services: &Services, house: i32, budget: i64) -> i64; // coins paid
pub(crate) fn close_week(ctx: &mut SimContext);            // local_rule: adds the week's income; closes the year as P-n says
pub fn keep(world: &WorldState, config: &SimulationConfig, house: i32) -> i64;
// keep = income_last * house.keep_weeks / 52, in i128, at least 0
pub fn needs(world: &WorldState, config: &SimulationConfig, house: i32) -> i64;  // P-q
```

- `income_last` starts as P-r says. `income_year` adds the week's journal records of the kinds in P-e whose payee is the house.
- Of the week's `spent`, `budget = spent * goods_permille / 1000`; wages are `spent - budget`; what `buy_for_house` does not pay stays in the purse. The treasure tenth still reads goods and wages together (P-m).
- Market and account come from `treasure::location(world, Holder::Noble(house))`; buying follows `treasure_demand::buy` (`quote_open_where`, `consume_owned`, `settle_market_purchase`). Order and split: P-f. Within a grade the cheaper good first, then the lower id.
- N3 at the house's place: necessities only when `necessity_met[place] >= necessity_wanted[place]`.
- N4: what is left of a base good's part, divided by the price of its best grade on this market, is added to `MarketStore.input_bid` of that cell, clamped as in `production/job.rs`. The houses act in the Finance phase, so the next week's pricing reads it.

- [ ] **Step 1: failing tests** in `houses_consume.rs`:

```rust
#[test] fn a_house_splits_its_week_between_goods_and_wages()
    // purse 10_000 at 2%: outflow 200; goods budget 120; wages exactly 80; purse falls by 80 + paid
#[test] fn it_takes_no_necessity_while_the_place_lacks_them()   // met 899 of 1000: no necessity bought; met == wanted: allowed
#[test] fn it_buys_the_better_grade_first()
#[test] fn a_small_part_goes_on_to_the_next_good()             // 600 for two goods at 700 and 550: one of the second
#[test] fn an_empty_market_leaves_a_bid_and_the_coins()         // input_bid rises, purse falls by wages only
#[test] fn the_royal_house_buys_in_the_capital()
#[test] fn a_place_without_people_keeps_nothing_and_does_not_panic()  // income_last 0: keep == 0
#[test] fn coins_are_conserved_over_a_quarter()                 // assert_conserved each week
#[test] fn an_empty_opening_purse_still_has_a_keep()            // start.noble_purse_weeks 0: income_last == 52 weeks of its tax shares
#[test] fn the_year_closes_with_its_tax_in_it()                 // tax 1_000 in week 52: income_last 1_000 at the end of that week
#[test] fn what_is_needed_falls_to_the_next_tax()               // keep 780: needs 780 in week 0, 390 in week 26, 15 in week 51
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features houses_consume` fails.
- [ ] **Step 3:** implement. **Step 4:** passes, with `scenario` (a house's purse backs the opening bid of a chapter, `scenario/rules.rs`). **Step 5:** commit "Houses buy goods on their own market".

### Task 3: Investing (I1-I7)

**Files:** create `agents/investing.rs`, `tests/investing_types.rs`; modify `economy/treasure.rs` (`noble_outflow`), `agents/private_banks/fund.rs` (`step`, `FundUnits` index), `agents/bond_desk.rs` (`BondOffers`, `Buyer`), `agents/asset_markets.rs` (line 291, beside `short_flow`), `agents/securities.rs`, `agents/share_capital/companies.rs` (`pay_share_holder`), `agents/debt_service.rs` and every other reader of a bond holder's id.

**Interfaces, produced:**

```rust
pub enum FundMove { Buy, Hold, Sell }
pub fn fund_move(kind: Investing, expectation: Fx, premium: Fx, rules: &DispositionRules) -> FundMove;
pub fn house_holder(node: i32) -> i32;                 // P-a
pub fn holder_house(holder: i32) -> Option<i32>;
pub(crate) fn step(ctx: &mut SimContext);              // houses and crown purses of the week; called after fund::step
// Buyer gains House(i32) and Crown(i32); BondOffers gains nobles: Vec<i64> by node and crown: Vec<i64> by nation; AssetMarkets gains invest_flow: Vec<i64>
```

- `expectation` and `premium` are `AssetMarkets.expectation` and `quarter_premium` of the continent's stock market: both are written at the quarter's close (C3).
- Trend: buy above 0, sell below 0, hold at 0. Value: buy at or under 1000, sell at or over 1200. Safe: always sell.
- Households: `fund::step` subscribes only on `Buy`. In week `turn % 13 == node % 13`, `Sell` redeems `sell_permille` of the units, rounded up. Redemption when short stays as it is, whatever the type.
- Houses, in the same week: under `needs` (P-q), redeem for the gap whatever the type; above `keep`, `invest_permille` of what is above keep, `set_aside` (Task 9; 0 until then) and the state's help (Task 6) goes by `fund_move`. A safe house puts that amount into `BondOffers.nobles` for this week, and offers its bonds for resale when it is under `needs`. A noble house buys state and company bonds. A royal house and the crown purse buy company bonds only: `bond_buyers` lets them in when `issuer >= 0`, at an issue and at a resale (I7). No house appears in `bond_desk::depositors`.
- Crown purse, in week `nation % 13`: keep is the treasury's target; half of what is above goes by the king's investing type; safe puts it into `BondOffers.crown`. It gives units back, and offers its bonds for resale, only when the treasury needs the coins (Task 5). It does not sell to refill itself: it spends 5% a week on treasure (`crown_purchases`), so that would turn units into treasure quarter by quarter.
- The bid of a nation's households for shares that a player sells (order U, `HouseholdBid`, if it is in by then) is not filtered by type.
- `noble_outflow` leaves out what this task buys (P-m); Tasks 5, 6, 9 and 10 add their payments to the same test.
- I4: coins put in less coins taken out by these rules, times `flow_weight_permille`, add to `invest_flow`; `week` adds it to `net` and clears it, as it does with `short_flow`. **[Lead 12-29]** This flow is divided by the market value plus the value of the continent's funds (units times unit price, before the week's buying and selling), because the money goes into the funds, which the market value does not count, so that against the market value alone the result hung on the size of the world.
- `FundUnits` gets a `BTreeMap<(i32, Account), usize>` of rows, rebuilt on load, not saved. `units_row`, `units_held` and `held_by` read it. `funds_are_sound` checks it.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn each_type_answers_the_stored_figures() {
    use {FundMove::*, Investing::*};
    for (kind, expectation, premium, want) in [
        (Trend, 1, 1500, Buy), (Trend, 0, 900, Hold), (Trend, -1, 900, Sell),
        (Value, -50, 1000, Buy), (Value, 50, 1100, Hold), (Value, 50, 1200, Sell),
        (Safe, 50, 900, Sell)] { /* permille -> Fx; assert_eq!(fund_move(..), want) */ }
}
#[test] fn a_quarter_of_the_units_goes_in_one_week_of_the_quarter()   // 100 units: 25 in week node % 13, 0 in the other 12
#[test] fn a_short_house_redeems_whatever_its_type()
#[test] fn a_safe_house_is_paid_interest_on_its_bonds()               // coins reach Account::Noble(node), not a nation's households
#[test] fn a_yearly_tax_is_placed_once_and_not_sold_back()            // tax in week 0 only, 3 years, trend type: no redemption in the third
#[test] fn no_royal_purse_buys_its_states_bonds_and_no_house_holds_a_term_deposit()
#[test] fn a_safe_kings_purses_buy_company_bonds()                    // both holders on the bond table; interest reaches Noble(nation node) and CrownPurse
#[test] fn the_crown_sells_for_the_treasury_and_not_for_treasure()    // purse under its keep, treasury at target: no unit moves
#[test] fn buying_lifts_and_selling_presses_the_next_price()
#[test] fn an_investment_buys_no_treasure()                            // same week with and without 1_000 into units: same treasure budget
#[test] fn the_unit_index_equals_a_scan()                              // after 200 random subscribe/redeem calls
#[test] fn house_ids_meet_no_other_holder()                            // all nodes against all groups, nations, funds, player
#[test] fn national_credibility_ignores_what_houses_hold()             // same books, purse moved into units: count_entrusted equal
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features investing` fails.
- [ ] **Step 3:** implement. **Step 4:** passes, with `fund`, `bond_desk` and `asset_markets` tests. **Step 5:** commit "Households, houses and the crown invest by type".

---

## P2. Wholesaler

### Task 4: Margin, reaction, no hoard (W1-W4)

**Files:** create `agents/trade_books.rs`, `tests/wholesaler_types.rs`; modify `economy/markets.rs` (`dealer_offer` and the three uses of `LEAST_DEALER_MARGIN` at 445, 485, 615), its callers `agents/bank_seizure.rs`, `agents/ventures.rs`, `commands/trade/resale.rs`, `views.rs`; `pipeline.rs` (beside `local_rule::close_week`).

**Interfaces, produced:**

```rust
pub fn dealer_margin(retail: i32, permille: i64) -> i32;   // max(LEAST_DEALER_MARGIN, retail * permille / 1000 rounded up)
pub fn dealer_offer(retail: i32, margin_permille: i64) -> i32;
pub fn margin_permille(world: &WorldState, rules: &DispositionRules, dealer: i32) -> i64; // type's margin >> margin_step
pub(crate) fn close_week(ctx: &mut SimContext);             // sums the week from the journals; at a quarter's end reaction, then W3
```

- `bought` and `bought_coins` sum the goods records of the week whose buyer is the dealer. No trade path is touched for it.
- `weeks_thin/stock`: the dealer bids on a cell only while its own stock there is under that many weeks of sales. A week of sales is `RetailProjection.funded_sales` over `period`. `WholesaleProjection.capacity` stays the outer limit.
- Reaction: `bought < bought_before && unserved` -> `margin_step + 1`, at most 2; else `- 1`, at least 0. `unserved`: in some week of the quarter a cell of its market had unmet demand (`wanted` over supply in `pricing/reprice.rs`).
- W3: `keep = max(opening coins, bought_coins * keep_weeks / 13)`. Of `cash - keep`: company tax at `config.tax_company` by `collect_tax` at its place, then the rest to `Account::Households(market)`, kind `Dividend`. A dealer with a debt or `blocks_new_business` pays nothing out. **[Lead 12-29]** In a quarter in which a dealer bought nothing it pays nothing out, neither tax nor to the households: opening coins are 0 in the code, so the floor of the draft does not exist, and an idle dealer with an empty shelf could never buy again.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_type_sets_the_margin()          // retail 10_000: thin 200 -> offer 9_800, stock 800 -> 9_200; retail 1_000, thin: LEAST_DEALER_MARGIN (100) -> 900
#[test] fn the_margin_halves_twice_and_returns()   // 80 -> 40 -> 20 -> 20, then 40
#[test] fn every_path_to_the_dealer_asks_the_same_margin()  // projection, seizure, venture, player's sale quote
#[test] fn the_stockpiler_stops_at_twelve_weeks_and_thin_at_four()
#[test] fn the_hoard_goes_to_the_market_it_serves()  // cash 1_000 over keep, tax 10%: 100 tax, 900 to the households, cash == keep
#[test] fn an_indebted_dealer_pays_nothing_out()
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features wholesaler_types` fails.
- [ ] **Step 3:** implement; the old tests that name `dealer_offer(price)` pass the permille 0. **Step 4:** passes, with `partnership`, `liquidation`, `resale`. **Step 5:** commit "Wholesalers: margin by type, gain back to the market".

---

## P3. King, treasury, voice

### Task 5: Three ways to fill the treasury (G10-G13)

**Files:** create `economy/state_loans.rs`, `tests/state_loans.rs`; modify `economy/fiscal.rs` (`give_from_purse`, `grant_from_purse`, `close_week`, `receipt_class`), `economy/emergency.rs` (183), `stats/journal.rs`, `stats/save.rs`, `stats/cash_tables.rs`, `stats/macro_accounts/lines.rs` and the other exhaustive matches the compiler names.

**Interfaces, produced:**

```rust
pub struct StateLoan { pub nation: i32, pub lender: Account, pub principal: i64, pub interest: i64,
    pub bears_interest: bool, pub asked: bool }
pub(crate) fn fill_treasury(world: &mut WorldState, nation: i32, wanted: i64) -> i64;  // replaces give_from_purse
pub(crate) fn lend(world: &mut WorldState, nation: i32, lender: Account, coins: i64, bears_interest: bool) -> i64;
pub(crate) fn repay(world: &mut WorldState, nation: i32, coins: i64) -> i64;
pub fn owed(world: &WorldState, nation: i32) -> (i64, i64);                             // (to the crown's two purses, to nobles)
```

- One row per nation, lender and `bears_interest`. Form by the king's ruling type: improver `CrownGrant`, matcher free loan, extractor loan. The crown purse first; before it falls short it gives fund units back and resells its company bonds (Task 3); then the royal house, only above its keep (G13), as its own lender.
- Interest: each week `BondRate::of(world, config, !nation).weekly(principal)` is added to `interest`. It is owed, never late.
- `crown_granted` counts the coins of every form, as it does now. The matcher's free loan and the extractor's loan leave `Fiscal` otherwise alone.
- Stable: `raw_state_excess >= 0`, arrears 0 and the nation not held: `stable_weeks + 1`, else 0. From 13 on, `repay(excess * 500 / 1000)` each week, after the week's grants.
- Order in `repay`: rows with `asked` first, then the others; inside a group interest first, then principal, split by the sums, the rest of the rounding to the first rows. Empty rows go.
- `short_after_king[nation]` is what is still lacking after `fill_treasury`; 0 when nothing is.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn the_kings_type_sets_the_form()          // set_short 1_000: improver owes 0; matcher owes 1_000 free; extractor bears interest
#[test] fn the_treasury_gets_the_same_coins_from_every_king()
#[test] fn the_second_purse_gives_only_above_its_keep()
#[test] fn thirteen_good_weeks_then_half_the_excess()  // week 12: 0; week 13 with excess 400: 200, interest before principal
#[test] fn a_bad_week_starts_the_count_again()
#[test] fn a_held_nation_repays_nothing_and_nothing_is_late()
#[test] fn the_money_rules_do_not_see_the_debt() {
    // same books, owed 0 and owed 1_000_000: pledge_cap, should_debase, debt ratio, state_spread,
    // state_service_due, base rate, statutory rate, loan rates and the year's coinage are equal
}
#[test] fn coins_are_conserved_and_the_ledger_loads_again()
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features state_loans` fails.
- [ ] **Step 3:** implement. **Step 4:** passes, with `fiscal_` and `credibility_` tests. **Step 5:** commit "The king fills the treasury by his type".

### Task 6: Nobles' capital, voice and the king's vote (G8, G9, G14, G15)

**Files:** create `tests/royal_vote.rs`; modify `agents/investing.rs`, `agents/bond_desk.rs`, `agents/policy_system.rs` (`weigh`), `agents/state_projects.rs` (`plan`, the line of `state_project_share`), `economy/state_loans.rs`, `agents/local_rule.rs`.

**Interfaces, produced:**

```rust
pub(crate) fn help_state(world: &mut WorldState, config: &SimulationConfig, house: i32) -> i64; // G14, in the house's week
pub struct Stance { pub tolls: i64, pub licences: i64 }            // -1, 0 or 1 each
pub fn stance(kind: Ruling, facts: VoteFacts) -> Stance;
pub struct VoteFacts { pub treasury_at_target: bool, pub gate_income: (i64, i64), pub last_dir: i8,
    pub own_step: i32, pub other_steps: (i64, i64) /* sum, count */ }
// BondOffers gains nobles_state: Vec<i64>, counted only when the issuer is a state
```

- G14 runs when `short_after_king > 0`: at most `lend_permille` of what is above keep and `set_aside`. Extractor: `nobles_state`. Matcher: free loan if `NobleState.contract_holds[house]`. Improver: free loan if Task 9 has nothing to build; until Task 9 is in, always.
- Asking back: in its week a house under `needs` (P-q) and without fund units or bonds sets `asked` on its rows; otherwise it clears it.
- `gate_income_year[nation]`: `ShipperToll`, `RoadToll` and the licence `Fee` paid to the treasury, summed from the week's journal. `vote_dir[nation]` is one direction for every extractor of the nation, king or noble, since they read the same figures; it starts at +1.
- `stance`: improver -1/-1 at target, else +1/+1. Extractor `last_dir` while this year's toll and licence income is over last year's, else the other way; the first is +1; both policies. Matcher: the sign of the mean step of the continent's other nations less its own, tolls only; no other nation: 0.
- In `weigh`, after groups and lobbying: a house's voice is its year's average of `owed` principal and state bonds, plus gifts of the year, times `influence_lobby_weight`, added to `total`, `tolls` and `prices` and `all_goods` by its stance. Then the king: `total * weight_permille / 1000`, added the same way. Neither votes on the company tax or on single goods.
- G9: the share is `state_project_share` +200, -200 or 0 permille by the king's type, within 0 to 1.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn alone_the_king_reaches_step_three()        // others abstain: five yearly reviews give 1, 2, 3, 3, 3
#[test] fn two_thirds_of_the_others_turn_him_back()   // at step 0, others 1000: 670 against, 0 for: net against him moves one step
#[test] fn each_king_votes_by_his_facts()             // the table of `stance`, eight rows
#[test] fn the_matcher_reads_last_years_steps_only()  // two nations reviewed in either order give the same steps
#[test] fn a_house_that_placed_nothing_has_no_voice()
#[test] fn a_noble_helps_last_and_only_above_its_keep()
#[test] fn asking_changes_the_order_not_the_sum()     // repay(200) with and without `asked`: 200 both times, asked house first
#[test] fn the_tilt_moves_the_share_of_royal_works()  // share 300: 500 / 100 / 300
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features royal_vote` fails.
- [ ] **Step 3:** implement. **Step 4:** passes, with `policy_system` and `state_projects`. **Step 5:** commit "Houses place capital and vote".

---

## P4. Toll, relief, works

### Task 7: The lord's toll (G1, G2)

**Files:** create `agents/local_rule/toll.rs`, `tests/lord_toll.rs`; modify `world/extras.rs` (`NodeTolls::apply_steps`, `scale_nation`), `agents/policy_system.rs`, the two callers that rebuild the tolls after a load (`agents/merchants/system.rs` `refresh_tolls`, `replay_services.rs` `tolls_differ`), and the places a toll is paid: `agents/merchants/job_trip.rs` (`pay_trip_tolls`), `job_freight/payments.rs` (257, 299, 340), `flow_job.rs` (`pay_toll`), `flow_requests.rs` (470), and the player's two, `commands/travel.rs` (454) and `commands/walk.rs` (204, P-p).

**Interfaces, produced:**

```rust
pub const ORDER: i32 = sim_order::LATE + 31;                 // system "agents.local_rule", one after the national review
pub fn holder_of(nodes: &NodeTable, nobles: &NobleState, region: i32) -> Option<i32>; // city_holder of core[region]
pub fn toll_move(kind: Ruling, facts: TollFacts) -> i8;       // -1, 0, 1
pub struct TollFacts { pub covers_keep: bool, pub income: (i64, i64), pub last_dir: i8, pub own: i8, pub neighbours: (i64, i64) }
impl NodeTolls { pub fn apply(&mut self, nodes: &NodeTable, banks: &NodeBanks, nation: (&[i32], Fx), lord: (&[i8], Fx)); }
// rate = base * (1 + nation step) * (1 + lord step of the node's region)
```

- Counting: every payment adds its coins to `toll_week[region]` in the same buffer as its journal record, so that workers merge it in the same order. `local_rule::close_week` pays 300 permille of it to a noble holder (P-d), adds the whole to `toll_year`, and clears it; the year closes as in P-n. A king's territory pays nothing. The part comes after the treasury was paid, so it is always covered; a held nation pays it too.
- `covers_keep` for a king: his treasury is at its target.
- Improver: down when covered, else up. Extractor: `last_dir` if this year's income is over last year's, the other way if under, 0 if equal; `toll_dir` starts at +1, so the first move is up. Matcher: the sign of the neighbours' mean less its own; none: 0. Steps stay within -2 to 2. All moves are worked out first, then applied.
- Neighbours: regions other than its own of the far ends of routes that start in the region.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn each_ruler_moves_by_his_facts()             // ten rows of `toll_move`, with equal incomes and no neighbour
#[test] fn steps_stay_within_two()                     // property: 200 years of random facts
#[test] fn the_rate_is_map_times_nation_times_lord()   // base 40 permille, nation +1 (its scale), lord +2: x 1.2
#[test] fn three_tenths_go_to_the_house_and_none_to_the_king()   // week's toll 1_000: 300 / 700; king's land 0 / 1_000
#[test] fn the_lords_part_is_no_tax_of_the_state()     // week_receipts.net_tax falls by 300
#[test] fn every_toll_path_is_counted()                // sum of toll_week == sum of RoadToll and ShipperToll records less late ones; with a trip and a walk of the player
#[test] fn a_loaded_world_charges_the_lords_tolls()    // lord step 2, save, load: same tariff and surcharge, `tolls_differ` finds nothing
#[test] fn a_territory_without_people_or_roads_stands_still()
#[test] fn one_and_eight_workers_count_the_same()
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features lord_toll` fails.
- [ ] **Step 3:** implement. **Step 4:** passes, with `gates`, `on_tiles`. **Step 5:** commit "The house of the core town sets its territory's toll".

### Task 8: Relief (G3)

**Files:** create `agents/local_rule/relief.rs`, `tests/lord_relief.rs`; modify `agents/nobles.rs` (`collect_tax`).

**Interfaces, produced:** `pub fn relief_move(kind: Ruling, facts: ReliefFacts) -> i8; pub fn relieved(share: i64, step: i8, rules: &DispositionRules) -> i64;` with `ReliefFacts { supply_permille: i64, covers_keep: bool, own: i8, neighbours: (i64, i64) }`.

- In `collect_tax` the share of the house seated at `node` (`shares[2]` for a village, `shares[1]` for a city) is paid less its relief, while `rest` still falls by the whole share: the state and the lords above get what they got. `collect_allotted_tax` stays.
- Improver: +1 when supply is under 900 and the keep is covered, else -1. Extractor: -1 (down to 0). Matcher: the sign toward the mean of its road neighbours. Steps 0 to 2.

- [ ] **Step 1: failing tests:** `the_payer_keeps_what_the_house_forgoes` (tax 1_000, village share 200, step 2: payer pays 900, village 100, others unchanged), `relief_leaves_no_debt`, `the_kings_share_everywhere_is_untouched`, `each_ruler_moves_by_need` (six rows), `trading_companies_pay_as_before`.
- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features lord_relief` fails. **Step 3:** implement. **Step 4:** passes, with `income_tax`. **Step 5:** commit "A house may forgo part of its tax".

### Task 9: Roads of a house (G4, G5, G7)

**Files:** create `agents/local_rule/works.rs`, `tests/lord_works.rs`; modify `world/works.rs` (`WorkHolder::House(i32)`), `world/works/save.rs` (code `-1000 - node`), `agents/roads.rs` (`pay_upkeep` from the purse), `agents/road_works.rs`, `views/trails.rs`, `agents/state_projects/on_tiles.rs` (`free_land`, `plan_on` made usable by both).

**Interfaces, produced:**

```rust
pub enum LocalWork { Road { route: i32, tiles: Vec<u32> }, Farm { tile: u32, def: i32 } }
pub fn choose(world: &WorldState, s: &Services, house: i32) -> Option<(LocalWork, i64)>;   // the work and its price
pub(crate) fn year(ctx: &mut SimContext, house: i32);    // sets aside, frees or begins; after toll and relief
```

- After toll and relief, set aside once a year: the type's share (800/400/500) of what is above the keep, added to `set_aside` up to the price; `choose` returning `None` frees the sum. A town's request may still take the whole purse, as today; so the year begins with `set_aside = min(set_aside, max(0, purse - keep))`. When `set_aside` covers the price and the house has no work under way, use `sites::open_site`. The site pays for materials and wages week by week as in Tasks K1 and K2 of the [building race plan](2026-12-27-building-race.md). Payments reduce `set_aside` and order refunds restore it (K-h). The road finishes when it meets the site's time and progress requirements. Its upkeep begins after completion.
- Improver: farm when supply is under `lord.relief_need_permille` (900) and a tile is free, else road. Extractor: farm or road by payback, the shorter one (P-h). Matcher: the kind of the latest work a neighbour finished within the last 52 weeks; two in one week: the lower node.
- Without tile roads (`TileGround::of` is `None`) a house builds nothing.
- Until Task 10 `choose` returns no farm.
- Tasks K1 and K2 come first. They already bring `world.works` to version 2, so add the holder's code to that format. The selection rules above are for this stage, before K7 and K9 expand the candidates.

- [ ] **Step 1: failing tests** on `common::on_tiles::build`: `a_house_saves_until_it_can_pay_and_then_builds`, `a_request_that_took_the_coins_puts_the_work_off`, `three_tiles_at_most_all_in_its_own_land`, `the_house_pays_the_upkeep_to_the_place`, `an_unpaid_road_decays_and_is_lost`, `the_state_plans_first_and_only_a_road_may_cross_a_farm_tile`, `an_extractor_paves_only_where_it_takes_the_toll`, `no_work_frees_the_sum`, `a_work_of_a_house_loads_again`, `without_tiles_nothing_is_built`.
- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features lord_works` fails. **Step 3:** implement. **Step 4:** passes, with `works` and `roads::tile_tests`. **Step 5:** commit "Houses pave their own roads".

### Task 10: Farms of a house (G6)

**Files:** create `agents/local_rule/farm.rs`, `tests/lord_farm.rs`; modify `agents/state_projects.rs` (`open_facility`: its middle part becomes shared), `agents/share_capital/companies.rs` (`listing_room`), `agents/asset_markets.rs` (`list`, `buy_back`), the closing, auction and bankruptcy of a facility.

**Interfaces, produced:** `pub(crate) fn open_farm(ctx: &mut SimContext, house: i32, tile: u32, def: i32) -> i32; pub fn is_lords_farm(world: &WorldState, f: usize) -> bool; // a share row held by a house`

- The house sets aside the cost of preparing the field and the cost of opening the farm. It pays for field materials and wages weekly through the site as in Task 9. Once the field is ready, opening cash, seed and, where `family_at_node` finds none, the opening stake of a new private enterprise are due when the farm opens. Opening requires enough coins above the keep and reduces the sum set aside by the amount paid. Owner of the facility: that enterprise, `OWNER_NPC`. One share row: `house_holder(house)`, 400 permille of the outstanding shares.
- `listing_room` is 0 and `buy_back` skips the house's row while `is_lords_farm`. The house never sells the row. When the facility closes or goes to a new owner by auction, the row is removed; what is left for shareholders is paid by `pay_share_holder` as to any holder.
- Payback of a farm (extractor): the field and opening costs together are at most 8 times 400 permille of the yearly profit that `agents/investment.rs` expects of the same type at the same place.

- [ ] **Step 1: failing tests:** `the_family_owns_and_the_house_holds_four_tenths`, `a_place_without_a_family_gets_one`, `dividends_reach_the_house` (distributed 1_000: 400 to `Account::Noble`), `the_farm_lists_no_shares_and_buys_none_back`, `a_failed_farm_takes_the_row_with_it` (closing, auction and bankruptcy), `the_house_loses_no_more_than_it_put_in`, `coins_are_conserved_when_a_farm_opens`.
- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features lord_farm` fails. **Step 3:** implement. **Step 4:** passes, with `share_capital` and `state_projects`. **Step 5:** commit "Houses found farms with a family of the place".

---

## P5. Banks and lobbying

### Task 11: Bank policy, fund, lobbying (B1-B3, O1)

**Files:** create `tests/bank_types.rs`; modify `agents/private_banks/shares.rs` (`policy`, `rate_offset`), `agents/private_banks/system.rs`, `agents/private_banks/invest.rs`, the fund's purchase of new shares, `agents/policy_system.rs` (`gather_groups`), `agents/policy.rs` (section version + 1: `last_group_influence: Vec<i64>`).

**Interfaces, produced:** `pub fn type_policy(style: u8, own_rate: Fx, postal_rate: Fx, config: &SimulationConfig) -> BankPolicy; pub(crate) fn set_type_policies(world: &mut WorldState, config: &SimulationConfig); // at the start of each quarter`

- `policy` and `rate_offset` read the bank's row for every trade bank; the postal bank keeps the defaults. `set_type_policies` skips a bank the player controls.
- Matcher: the largest whole permille in -200..=200 for which `own * (1000 + offset) / 1000 < postal`, both rates as they stood when the last quarter closed; none: -200. The dividend and the fund fee stay the defaults.
- B2: the fund of a prudent bank buys no new shares while `quarter_premium` is over 1100.
- O1: in `gather_groups` the aid habit decides: customary pays as today; calculating only when `last_group_influence * 1000 >= 50 * last_influence[nation]`; frugal nothing.

- [ ] **Step 1: failing tests:** `each_type_has_its_policy` (-100/150/40, 50/250/10), `the_matcher_ends_just_under_the_postal_rate` (own rate 1000 raw; postal 900, 1000, 1500, 600 raw: offset -101, -1, 200, -200), `the_postal_bank_and_the_base_rate_do_not_move`, `a_player_who_takes_the_bank_over_sets_it_and_the_type_returns_next_quarter`, `a_prudent_fund_waits_in_a_dear_market`, `a_free_rider_pays_from_fifty_permille_on`, `frugal_owners_pay_nothing`, `full_reserves_hold` (`common::banks::assert_full_reserve` over a quarter).
- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features bank_types` fails. **Step 3:** implement. **Step 4:** passes, with `private_banks` and `policy_system`. **Step 5:** commit "Trade banks and owners act by type".

---

## P6. Insurance and carriers

### Task 12: Merchant guilds compete for insurance (U1-U3, MG3)

Built after package A of the regional guilds plan: one merchant guild stands in every region (`GuildIndex::merchants`). The rivals of a trip are the guild of the region where it starts, that of the region where it ends, and the merchant's own.

**Files:** create `tests/guild_insurance.rs`; modify `agents/groups.rs` (`insurance_guild`), `agents/merchants/system.rs` (`refresh_insurers`), `agents/merchants/job.rs` (`JobPlaces`), `agents/merchants/job_trip.rs` (`buy_protection`, `roll_encounter`, `insurer`), `agents/trade_books.rs`, and for the player `commands/travel.rs` (`premium`, `pay_premium`, `TripRisk`, `settle_trip_claim`), `commands/journey.rs`, `commands/walk.rs`.

**Interfaces, produced:**

```rust
pub struct Insurer { pub account: Account, pub premium_permille: i64 }
pub fn trip_insurer(world: &WorldState, services: &Services, from: i32, to: i32, own: Option<i32>) -> Option<Insurer>;  // lowest rate, then own, then lower row
pub fn premium_move(style: u8, step: i8, covered: bool, undercut_by: Option<i8>) -> i8;
```

- A guild is able when its cash is at least `claims_last`. Rate: `insurance_premium` times (1000 - 100 x step) / 1000. The member discount applies on top in the merchant's own guild, wherever the trip goes. The merchant takes the lowest; on a tie its own guild. Where none is able, the households of the start insure, as today.
- `trade_books::close_week` sums `Premium` and `Claim` records by guild and, in the last week of the year, works out all moves first, then writes them, sets `claims_last` and clears the year.
- Undercutter: step + 1 up to 3 while the year's premiums are at least its claims, else - 1 down to 0. Cartel: 0; when a merchant guild of a region that its own region's roads lead into stood under it last year, the lowest such step; back to 0 after a year in which nobody did. Only an undercutter's step counts here, never another cartel's: two cartels keep the standard premium, as the table of the design says **[Lead 12-29, from Task 12]**.
- Rate and ability of every merchant guild are worked out once a week, before the merchants act; a trip then compares at most three. `buy_protection` returns the insurer it paid and `roll_encounter` takes it (P-j).
- The player buys by the same rule, discount included: the quote names the insurer, `pay_premium` pays that one, and `TripRisk` carries it to `settle_trip_claim` in place of its `insurance` flag. Today each of the two looks the guild up for itself, so with several guilds one could take the premium and another owe the claim. For the player the own guild is a membership of a merchant guild.

- [ ] **Step 1: failing tests:** `the_cheapest_of_start_end_and_own_insures`, `a_guild_of_neither_end_does_not`, `a_member_stays_on_a_tie`, `a_poor_guild_is_passed_over`, `without_an_able_guild_the_households_insure`, `the_guild_that_took_the_premium_pays_the_claim`, `so_it_is_for_the_player_by_road_and_on_foot`, `undercutter_and_cartel_move_by_the_year` (eight rows of `premium_move`), `one_and_eight_workers_insure_the_same`.
- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features guild_insurance` fails. **Step 3:** implement. **Step 4:** passes, with `merchants`. **Step 5:** commit "Merchant guilds of both ends compete for a trip".

### Task 13: Carriers' markup and record (T1, T2)

**Files:** create `tests/carrier_record.rs`; modify `agents/intermediation/carriage/quote.rs` (`freight_forecast`, `CarriageQuote`), its callers that pass `CarriageFaultForecast::default()` (`quote.rs`, `quote/prospect.rs`, `facilities/remote_sale/quotes.rs`), the settlement of a carriage (`carriage/settlement.rs`).

**Interfaces, produced:**

```rust
pub fn marked_up(least: i64, style: Option<u8>, rules: &DispositionRules) -> i64;   // rounded up; None: least
impl CarriageQuote { pub fn least(&self) -> i64; pub(crate) fn come_down_to(&mut self, most: i64) -> bool; } // false: under least
pub fn fault_forecast(books: &TradeBooks, carrier: i32, cargo_value: i64) -> CarriageFaultForecast;
```

- Markup: cautious 100, normal 50, aggressive 0 permille on `minimum_freight`. Where the customer's test says the marked freight gains nothing, the caller tries `come_down_to` with the most that still gains, then drops the offer as today.
- Record: `loads + 1` when a carriage ends, `faults + 1` when it ended late or lost by the carrier's own fault. Raids are no fault. Both are halved when the year closes (P-n). `damages = cargo_value * faults / max(loads, 1)`, `weeks_late` 0; an entrant without a load has none.

- [ ] **Step 1: failing tests:** `the_founders_character_sets_the_markup` (1_000: 1_100, 1_050, 1_000), `a_firm_comes_down_before_it_loses_the_load_but_not_under_its_least`, `a_clean_dearer_firm_beats_a_faulty_one`, `a_raid_is_no_fault`, `the_record_halves_each_year`, `an_entrant_starts_clean`.
- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features carrier_record` fails. **Step 3:** implement. **Step 4:** passes, with `carriage`, `remote_sale`, `contract`. **Step 5:** commit "Carriers ask by character and pay for their record".

---

## P7. The whole world

### Task 14: All rules together, texts

**[Lead 12-30]** Task 14 is built together with task R17 of the regional guilds plan, as one package after its package G. The three checks both tasks name are written once, on the world with the rules of both plans on; no test of either is dropped.

**Files:** create `tests/dispositions_world.rs`; modify `views/dispositions.rs`, `Docs/GDD/03_Decisions.md`, the texts named in section 8 of the spec, the decision log.

- The view now holds, for the house of a place and the king: both types, toll step, relief step, work under way; for a bank, guild and wholesaler: type and step; for a nation: what it owes the crown and the nobles (`state_loans::owed`); for a carrier: its record.

- [ ] **Step 1: tests:**

```rust
#[test] fn a_year_with_all_rules_conserves_every_coin()        // sample map, 52 weeks, assert_conserved each week
#[test] fn one_and_eight_workers_give_the_same_world()         // 26 weeks, equal save bytes
#[test] fn save_load_and_go_on_gives_the_same_week()           // at weeks 6, 13 and 51
#[test] fn swapping_the_kings_type_moves_no_money_rule()       // the comparison of Task 5, on this world after 26 weeks
#[test] fn every_type_is_shown_and_no_hidden_one()
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features dispositions_world` passes; a failure is repaired in the task that owns the rule. If one test takes over a minute, shorten its weeks and say so in the report.
- [ ] **Step 3:** the package gate over the whole workspace.
- [ ] **Step 4:** the lead enters the DEC numbers; the texts of section 8 are changed to the built rule; one log entry lists the rules, the placeholders and this plan's P-a to P-r.
- [ ] **Step 5:** commit "Dispositions: whole-world checks and texts".

## Handed to the balancing

Not part of this plan; long runs need the user's word first. The lines to watch are in section 9 of the spec. Four questions come up there again: how many markets have no dealer, how large the first payout of the dealers' hoards is, whether a house can afford a road or a farm, and whether coins pile up in the funds. A fund offers all its coins for bonds and new shares every week, but with houses and kings among its customers there may be less to buy than there are coins.

**Known and left as it is:** a fund buys state bonds, so coins that a king puts into a fund can reach his own state's bonds indirectly. The bond limit and the spread do not change by it: the limit follows expected tax, the spread follows the state's own record. It only makes a sale within the limit more likely to find buyers.

## Where each rule is built

| Rule | Task | Rule | Task |
|---|---|---|---|
| C1-C6 | 1, checked in 14 | G8, G9, G14, G15 | 6 |
| I1-I7 | 3 | W1-W4 | 4 |
| N1-N4 | 2 | B1-B3, O1 | 11 |
| G1, G2 | 7 | U1-U3 | 12 |
| G3 | 8 | T1, T2 | 13 |
| G4, G5, G7 | 9 | V1, V2 | 1, each task's step, 14 |
| G6 | 10 | G10-G13 | 5 |
