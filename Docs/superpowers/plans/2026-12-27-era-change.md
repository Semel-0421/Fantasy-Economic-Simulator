> **When:** packages A and B change no rule of era 1 and are best built before the four plans that wait (dispositions, regional guilds, splendour, building race); packages C to F right before the balance patch, after them. The lead sets the day. Until then this is a document only.
>
> **Draft, waiting for three answers of the user** (section 15 of the spec). It is written for the recommended ones. Another answer changes only: Q1 (aether by the state) Task 14 and one cell of `facilities.csv` in Task 1; Q2 (left behind only close, or stay) Task 15; Q3 (state money for machines) the state's part of Task 10. The Korean copy follows the answers.

# Era change during play: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Roles, reviews and gates: `AGENTS.md`, `Docs/superpowers/agent-rules.md`.

**Goal:** one game lives through eras 1 to 4: knowledge opens by a rule, each owner changes its workshop when it pays and machines are to be had, new goods enter the wish of households once they exist, and prices follow the cost of making.

**Architecture:** all eras are loaded at once. A type keeps up to four recipes, its *methods*; each workshop row says which one it runs. One saved table (`EraState`) says what is known where and what is in trade; everything that founds, plans, prices or lists asks it. The profit of a recipe at a site becomes one type that investor, yearly review and player preview share. Machines are bought like a farm's first seed.

**Tech stack:** Rust, `engine/` (fes-data for data, fes-sim for rules); the client part is `Tools/v44`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-27-era-change-design.md` (approved by the user on 2026-12-27). Rule names such as M5 are its names. The spec holds the rule; this plan holds files, names, values left open there, and tests. Read both, section 16 of the spec included.

## Global constraints

- Start on the then-current `rust-port`. Names and lines below were read on 2026-12-27 on `7d0c898e`. **Before Task 1:** look up every path and function named here, write the changed ones into the task report, and stop only where a rule no longer fits.
- `S/` stands for `engine/fes-sim/src/`, `D/` for `engine/fes-data/src/`.
- Every number is a placeholder in a data file, in `data/free` and `data/fullscale` alike. No number in code but 4 grades, 13 and 52 weeks.
- **With eras (1, 1) nothing changes**, in numbers, order of ids or results. The one exception is Task 6 (N2).
- Fixed point only (`Fx`, `i64`, `i128` for sums), ordered maps, no float, no new random draw. Same result with 1 and with 8 workers: openings, reviews, doors and figures run on one thread in index order.
- No rule creates or destroys a coin. Money growth, base rate, minting and the bond limit read nothing of this plan (P5, D10).
- A decision, its payment and its change happen in one call. No save ever holds half a change.
- Limits of `engine/clippy.toml` (cognitive complexity 15, 80 lines a function, 7 arguments, nesting 4) and 1,000 lines a file. `S/agents/investment.rs` is near its limit: Task 5 makes room.
- Each behaviour starts with a failing test. Tests check rules, never recorded numbers of the economy. Every test here is short; no multi-year run without the user's word.
- A save made between two tasks need not load, nor does one from before the plan (another data hash; `tests/old_save.rs`). No converter is written.
- Do not touch `S/agents/production/bankruptcy.rs`, `S/agents/share_capital/*`, `S/agents/bank_system.rs`, `S/agents/bank_seizure.rs`, `S/commands/bank.rs`, `S/economy/markets/lots*` unless their package has been joined by then.
- Stage by path, one commit a task, the agent's own co-author trailer. One pull request a package.

**Gate of every task**, from `engine/`: the task's own tests, then `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`. **Gate of every package:** `cargo nextest run --workspace --all-features`.

**Check of "nothing changes"** (end of Tasks 1, 2, 4, 5, 7): build the sample world on the parent commit and on the task's commit, run 26 weeks, compare the bytes of every save section but those whose layout the task changes; name them in the report. The helper for it is thrown away.

Integration tests go into new files under `engine/fes-sim/tests/`, each added as a `mod` line in `tests/main.rs`. Helpers: `common::{build_sample, sample_config, assert_conserved, assert_saved_and_loaded}`; new in Task 2, `tests/common/eras.rs`: `build_in((start, last), seed)`, `know(sim, nation, era)`, `shelve(sim, node, good, units)`, `fund(sim, group, coins)`.

## Packages

| Package | Tasks | Spec | Needs | Weight |
|---|---|---|---|---|
| A Loading | 1-3 | 7.1, 7.3 | - | data and saves: strongest reviewer |
| B Methods | 4-7 | 7.4 (M3, M8), N2, N3, C1, C2 | A | rules: strongest reviewer |
| C The change | 8-13 | 7.2-7.6, 7.9, 7.11 | A, B | money: strongest reviewer |
| D Aether, left behind | 14, 15 | 7.7, 7.8 | C | as C |
| E Statistics, client | 16, 17 | 7.10, 7.12 | C | 17 is Codex |
| F Balancing | 18 | 10 | all | runs need the user's word |

After Task 3 there is a stop: the measurement decides whether free mode holds two eras or four. A and B may be merged without C: nothing opens. C must be merged whole. Builder and reviewer are picked per package when the time comes; the opposite side reviews.

**For the plans that wait:** in `2026-12-27-regional-guilds-opinion-hedge.md`, Q-s, "a recipe of the loaded era" becomes "a method known in the nation" (`EraState::known_at`). The sentence of `2026-12-27-building-race.md` that a mod's switch stands in the save "as the era does" becomes true with Task 2.

## New files and shared state

| File | Holds |
|---|---|
| `D/config/eras.rs` | the keys below as `config.eras: EraRules` |
| `S/agents/eras.rs`, folder `eras/` | `EraState`, `EraSystem`; `opening.rs` (K1, K2), `doors.rs` (U1), `shares.rs` (`MethodShares`), `change.rs` (`MethodChange`), `review.rs` (M1-M9), `left_behind.rs` (X1-X3) |
| `S/agents/recipe_profit.rs` | `RecipeSite`: the profit of a recipe at a place |
| `S/agents/production/machines.rs` | quote and purchase of machines |
| `S/economy/usual_prices.rs` | P1, P2 |
| `S/commands/method.rs`, `S/views/eras.rs` | C1; C2 and the curve of T1 |
| `engine/fes-sim/examples/era_report.rs` | measurement (Task 3) and balancing (Task 18) |

| Struct | Column | Index | Task |
|---|---|---|---|
| `EraState`, section `agents.eras`, version 1 | `opened: Vec<i32>` (turn; -1 not yet; 0 for the eras of the start) | era - 1 | 2 |
| | `known: Vec<u8>` | nation index | 2 |
| | `leader: Vec<i32>` (nation index, -1 none) | era - 1 | 8 |
| | `in_trade: Vec<u8>` | base good | 2 |
| | `figure: Vec<i32>` (1000 at the start of era 1) | base good | 12 |
| | `wishes: BTreeMap<i32, i64>` (machines looked for in vain this quarter) | market cell | 11 |
| | `years: Vec<EraYear>` (the curve) | - | 16 |
| `FacilityTable`, version 6 | `method: u8`, `method_turn: i32`, `left_since: i32` | facility | 4, 15 |
| `MarketStore`, not saved, set from `EraState` | `good_in_trade: Vec<u8>`, `good_usual_price: Vec<i32>`; static `good_full_demand: Vec<i32>` | graded good | 2, 12 |

New keys in `config.csv`: `era.changes_per_place,2` · `era.change_rest_years,3` · `era.customary_share_permille,250` · `era.customary_years,10` · `era.thrifty_payback_years,2` · `era.figure_step_permille,300` · `era.figure_floor_permille,100` · `era.basket_years,2` · `era.left_loss_years,3` · `era.left_use_permille,300` · `era.left_close_years,2`.

New columns in `eras.csv`: `known_after_years,used_permille,lead_years,machine_good,machine_units`: era 1 `0,0,0,,0`; era 2 `10,0,4,mill_gear,26`; era 3 `20,500,4,rune_gears,26`; era 4 `20,500,4,precision_runetools,13`.

## Decided in this plan

The spec left these to the builder, or they came up while reading the code. P-c, P-g and P-h add something a reader of the spec would not expect; they stand in its section 16 too.

| # | Point | Decision |
|---|---|---|
| P-a | Which eras a load means | `EraSpan { start, last }`: the era in use in week 0 and the last one held. `load(source)` is (1, 1); `load_at_era(source, e)` stays and is (e, e), so today's tests of later eras keep their meaning. Hash: (1, 1) plain; else `combine(hash, last)` as today, and once more with `start` when it differs from `last` |
| P-b | What a method is | `methods` lists only the eras with an entry of their own in `facilities.csv`; an empty column goes on with the older recipe and is no new method. `method: u8` is the era of the entry. Outputs of a type keep their first good in every method, so what asks only "what does it dig, grow or sell first" reads the first method |
| P-c | Goods made to order (cart, furniture, wagon) | they never stand on a shelf first, so U1 would keep them shut for ever. They are in trade the week after the first open workshop whose method makes them exists |
| P-d | Order within the week | `agents.eras` at `LATE + 13`: at a new year figures, then openings; every week the doors. `agents.method_review` at `LATE + 14`. Both before tax (15) and the investor (21), who acts once a year and would otherwise hear of an era a year late. If 13 or 14 is taken by then, any free order after shorts and before tax |
| P-e | A workshop's week | `(turn + f) % 52 == 0` |
| P-f | Which method is picked | by gain a week, largest first; then the lower cost, then the older one. The first in that order that passes every condition is taken, so an owner without rune gears still takes mill gears |
| P-g | What gain counts on | today's prices, and no more sales than the market takes: runs of the new method are 1 when the plan of its cell is at least `investment.min_plan_permille`, else `min(1, plan * old quantity / new quantity)` of the first output. The present method counts at its plan. Without this, farms of a full market would all change for a harvest nobody buys |
| P-h | Machines that are not there | an owner who would change but finds too few adds the missing units to `input_bid` of the nearest market in reach that carries the good, and to `wishes` of that cell, which the next forecast adds to industry demand and clears. Otherwise the makers of gears never see who is waiting |
| P-i | A failed input | the reach (markets and own store) holds less than `INPUT_WEEKS_AT_HAND` (4) weeks of an input that is no aid. The present method then counts as gain 0. The way back to an older method is never refused for rest (M7) or room (M5), but it is counted at the place |
| P-j | Who pays and from what | works: payer to the households of the node (`Construction`); machines: payer to the facility (`Seeding`), which buys. Reserve of a group: `group_start_cash` of its kind. Without a group: the facility's cash above `credit_system::working_cash_need`. The state's ore mines: their enterprise group, no bonds |
| P-k | Machines in the books | no `PurchasedInput` row: they are built in, so GDP keeps them as final. What was paid goes to `facility_basis.add` |
| P-l | Founding and change of use | an owner takes the best method open there; the state the type's first one (Q3). A method newer than the type's first one needs machines and a free place under M5 and sets `method_turn`; the type's first method needs neither |
| P-m | Trade of a workshop (M6, X1) | open workshops of the same type in the same nation |
| P-n | Share of output (T1) | capacity at base prices: `output_scale(level) * sum(quantity * good_base_price)` of the method |
| P-o | Cost figure for several outputs (P2) | one figure for the whole run: cost over the sum of the outputs at base prices; each good made gets it, weighted by its own quantity |
| P-p | Which readers get the usual price | everything but the question "how much is wanted at this price". List in Task 12 |
| P-q | Which span a save has | the client tries the ten spans against the hash in the save, without loading any: `EraSpan::of_hash` |
| P-r | News | two kinds appended at the end of `ArticleKind`, since its byte is saved. `of_money` then needs an upper bound (`Debasement..=EmergencyEnded`) |
| P-s | `transmutation_works` (era 4, solith from reagents) | as in today's data. Whether it should make a coin metal is asked in the balancing of era 4 |
| P-t | Makers of machines (N3) | `GameDatabase::machine_output(recipe)` names the output that is a machine good of an era held; `None` for every recipe at (1, 1). Plan, gate and P-g look at that output alone; `unit_margin` counts the other outputs only while their cell passes today's test of `STOCK_WEEKS_ENOUGH` |
| P-u | Gain of a coin-metal mine (M2) | the units of a week are capped by `rights.share / 52` of the mine as it stands; no right: no gain |
| P-v | A place outside every nation | knows the least of what the nations know |

## Review focus

Inputs the spec implies and that would hurt a player most. Each has its test in the task named.

1. A farm changes its method while a crop stands, and the game is saved in that week: crop, seed and harvest go on, and the loaded world equals the one that went on (Task 7).
2. The last toolsmith of the leading nation is closed or bankrupt before the first gear: a new one can be founded on the new method without gears, so the era does not stand still (Task 10).
3. A nation without people or without workshops at an opening: no division by zero, and an era still gets a leader (Task 8).
4. Two owners want the last 26 gears in the same week: the first in row order gets them, the second starts nothing, pays nothing and leaves a bid (Task 11).
5. A save opened with other eras than it was made with, or from before this plan: refused with a message, never a panic or a shifted world (Task 13).

---

## Package A: Loading

### Task 1: Methods and eras in the data (L1, L2)

**Files:** modify `D/database.rs`, `D/defs.rs`, `D/parity_defs.rs`, `D/era_scales.rs`, `D/config/*`, `data/free` and `data/fullscale` (`eras.csv`, `config.csv`, and `facilities.csv`: `aether_mine` `state_owned` 0 when Q1 is answered so); every reader of `FacilityDef.recipe` in `S/`; create `D/config/eras.rs`; tests `engine/fes-data/tests/{facility_eras,eras}.rs`.

**Interfaces, produced:**

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EraSpan { pub start: u8, pub last: u8 }          // 1 <= start <= last <= 4, else DataError
impl EraSpan { pub const FIRST: Self; pub fn of_hash(source: &dyn DataSource, hash: u64) -> Option<Self>; }
impl GameDatabase {
    pub fn load_eras(source: &dyn DataSource, span: EraSpan) -> Result<Self, DataError>;
    pub fn era(&self) -> u8;                                 // span.start, as today
    pub fn last_era(&self) -> u8;
    pub fn machine_need(&self, era: u8) -> Option<(GoodId, i64)>;   // None for era 1
}
pub struct Method { pub era: u8, pub recipe: usize }
impl FacilityDef {                                           // `recipe` is gone, `methods: Vec<Method>` is there
    pub fn method(&self, era: u8) -> Method;                 // newest with entry <= era; the first one if era is older
    pub fn methods_to(&self, era: u8) -> &[Method];
}
```

- In this task every reader in `S/` takes `def.method(db.era())`; the compiler lists them (39 places in 27 files). Types whose `era` is above `db.era()` are left out by every loop over `db.facilities` in Task 2; until then nothing loads a span with `start < last`.
- `machine_good` must be a good of `goods.csv` with era at most the row's; the error names file, row and key. A row above `last` is read but not resolved.
- `to_parity_json` writes the recipe of `method(era())`, so its text for (1, 1) stays.
- All data edits of the whole plan are made here, so the data hash changes once.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_type_keeps_every_recipe_up_to_the_last_era()      // mill1,,mill3: methods [(1,mill1),(3,mill3)] at (1,4); [(1,mill1)] at (1,2)
#[test] fn the_newest_known_method_is_picked()                 // method(1)=method(2)=mill1, method(3)=method(4)=mill3
#[test] fn goods_and_types_of_later_eras_are_held()            // (1,4): `machine` is a good, `era()` == 1, `last_era()` == 4
#[test] fn one_era_loads_as_before()                           // load == load_eras(1,1): same good ids, same parity text; load_at_era(3) == load_eras(3,3)
#[test] fn every_span_has_its_own_hash_and_is_found_by_it()    // ten spans: ten different hashes, of_hash gives each back; another hash: None
#[test] fn a_span_out_of_order_is_refused()                    // (3,2), (0,1), (1,5): DataError
#[test] fn an_unknown_machine_good_names_its_row()
#[test] fn shipped_data_loads_in_every_span()                  // both data folders, ten spans
```

- [ ] **Step 2:** `cargo nextest run -p fes-data --all-features` fails to compile.
- [ ] **Step 3:** implement. **Step 4:** it passes; `cargo nextest run -p fes-sim --all-features` passes; the check of "nothing changes".
- [ ] **Step 5:** commit "Eras: a type keeps its methods, a load names two eras".

### Task 2: What is known and what is in trade; everything else stays shut (U1 to U3, L4, C3, T3)

**Files:** create `S/agents/eras.rs`, `S/agents/eras/doors.rs`, `tests/eras_shut.rs`, `tests/common/eras.rs`; modify `S/builder.rs`, `S/agents/module.rs`, `S/world/mod.rs` (`read_sections`), `S/economy/{layout,markets}.rs`, `S/economy/pricing/{reprice,consumption,fresh}.rs`, `S/agents/{demand_forecast,order_system,facilities,groups,subsidies,state_projects,investment,merchant_vehicles}.rs`, `S/agents/start/{demand,spawn,balances}.rs`, `S/agents/merchants/{mod,needs}.rs`, `S/agents/requests/town.rs`, `S/commands/facility.rs`, `S/stats/{prices,price_index}.rs`, `S/views.rs`.

**Interfaces, produced:**

```rust
impl EraState {
    pub fn at_start(db: &GameDatabase, nations: usize) -> Self;   // known = db.era() everywhere; in_trade = goods of era <= db.era()
    pub fn known_at(world: &WorldState, nodes: &NodeTable, node: i32) -> u8;
    pub fn known_in(&self, nation: i32) -> u8;
    pub fn anywhere(&self) -> u8;
    pub fn may_found(world: &WorldState, nodes: &NodeTable, def: &FacilityDef, node: i32) -> bool;   // def.era <= known_at
}
impl MarketStore { pub(crate) fn apply_eras(&mut self, eras: &EraState); }   // good_in_trade; good_base_demand = full or 0
pub(crate) fn open_doors(world: &mut WorldState, db: &GameDatabase);          // doors.rs, weekly
impl SimulationBuilder { pub fn from_data_in(source: &dyn DataSource, span: EraSpan, seed: u64) -> Result<Self, SimError>; }
```

- `apply_eras` runs at build, at the end of `read_sections` (after the other `restore_*`), and after a door opens. `good_full_demand` is what `fill_goods` writes today; it is static.
- Doors: a good that is not in trade and whose era is known somewhere opens when any cell of any grade of it has stock or owned lots; made to order: P-c. `Ask.units` of `order_system` asks `in_trade` instead of `made`.
- Asleep: `reprice`, `consumption`, `fresh` and `demand_forecast::measure_markets` skip a cell whose good is not in trade; its price stays as filled. A preserved good not in trade is no member of its food group.
- The four direct readers of `good.base_demand` go through the store (`order_system` 545, `demand_forecast` 49, `merchants/needs` 115, `requests/town` 65).
- `price_cells` filters by `good_full_demand`, so the length of the price history is fixed (T3). A good out of trade in the base period weighs 0 and needs no quote; today one cell without a quote ends the index of its scope.
- Start and founding: every loop over `db.facilities` that places, founds or offers a type asks `def.era <= db.era()` (start) or `may_found` (play): `start/demand`, `start/spawn`, `facilities` (`defs_by_tier`, `spawn_missing`, `spawn_exclusive`), `subsidies` (`dearest_good`, `producer_of`), `state_projects`, `investment` (`new_types`, `uses_of`), `commands/facility` ("That use is not known here."). `village_sale_goods` takes the goods of all methods.
- The era start vehicle is the best one whose good's era is at most `known_at` (U3). `GoodView` gets `known: bool` (C3).

- [ ] **Step 1: failing tests** in `eras_shut.rs`, world (1, 4):

```rust
#[test] fn nothing_of_a_later_era_stands_at_the_start()        // every facility def.era == 1; every good with stock has era 1
#[test] fn a_shut_good_keeps_its_price_and_nobody_asks_for_it() // 26 weeks: price of every shut cell == base (x specialty); demand, weekly_demand, input_bid, requests, orders 0
#[test] fn no_investor_state_or_player_founds_an_unknown_type() // fund all groups richly, 53 weeks; RepurposeFacility to paper_mill: refused
#[test] fn the_first_unit_on_any_shelf_opens_the_door_for_all() // know era 2, shelve 1 soap: this week demand 0, next week demand > 0 on another continent
#[test] fn an_unknown_good_on_a_shelf_opens_nothing()           // shelve 1 soap with era 2 known nowhere: still shut
#[test] fn a_good_made_to_order_opens_with_its_first_workshop() // know era 2, one open wagon maker: wagons orderable next week
#[test] fn canned_food_does_not_weigh_on_fresh_greens_before_it_exists() // forecast of fresh greens equal to the same world at (1, 1)
#[test] fn the_price_index_lives_with_shut_goods()              // years 2 and 3 of a hand-filled price evidence: index is Some
#[test] fn doors_and_knowledge_come_back_from_a_save()          // in the week a door opens: assert_saved_and_loaded, next week equal
#[test] fn four_eras_start_as_soundly_as_one()                  // 13 weeks: assert_conserved each week, no facility bankrupt that is not at (1, 1) +- 2
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features eras_shut` fails to compile. **Step 3:** implement. **Step 4:** passes, with the whole `fes-sim` suite; "nothing changes".
- [ ] **Step 5:** commit "Eras: what is known and what is in trade".

### Task 3: Measurement, and the stop (L3)

**Files:** create `engine/fes-sim/examples/era_report.rs`; report `.superpowers/sdd/2026-12-27-era-change/task-3-report.md`.

- `era_report load <data dir> <weeks> <last>` prints market cells, save bytes, milliseconds a week (mean, longest) and the process's highest memory (`VmHWM`). One process per span.
- Run once on `data/fullscale`, 8 weeks, `last` 1, 2 and 4, seed 1. The user approved this measurement with the design; nothing longer.

- [ ] **Step 1:** write the example; `cargo run --release --example era_report --features testing -- load ../data/free 8 4` prints four lines.
- [ ] **Step 2:** the three large runs, one after the other; the table goes into the report.
- [ ] **Step 3:** commit "Eras: a report of size and time". **Then stop.** Proposal: four eras when a week takes at most 1.25 times and memory at most 1.3 times that of one era; else two. The planner tells the user the result; Task 13 uses the answer.

---

## Package B: Methods

### Task 4: Each workshop runs its own method (M1, M8, S1, S3)

**Files:** modify `S/agents/facilities.rs`, `S/agents/production/{lines,lines_cache,mod,seed}.rs`, `S/agents/{input_store,demand_forecast,credit_system,asset_prices,contract_system,policy_system,groups}.rs`, `S/agents/start/{crops,balances}.rs`, `S/agents/start/history/effects.rs`, `S/economy/mining_rights.rs`; create `tests/methods.rs`.

**Interfaces, produced:**

```rust
// native_table!, version 6: since 6 { method: u8 = 1 } since 6 { method_turn: i32 = -1 } since 6 { left_since: i32 = -1 }
pub struct NewFacility { /* today's fields */ pub method: u8, pub method_turn: i32 }
impl FacilityTable {
    pub fn recipe_of<'d>(&self, db: &'d GameDatabase, f: usize) -> &'d RecipeDef;      // the one way to a workshop's recipe
    pub fn set_method(&mut self, f: usize, era: u8, turn: i32);
    pub fn change_use(&mut self, f: usize, def_index: i32, method: u8);
}
pub struct SeedSite { /* today's fields */ pub method: u8 }  // new_at takes it; standing reads the row
```

- Every reader that has a facility `f` takes `recipe_of`: lines, cache, seed, input store, forecast, cash need, worth, contracts, aid place, `site_capacity`. A reader that has only a type keeps `method(..)` with the era known at the place.
- The method joins the cache key (`facility_method: Vec<u8>` in `LinesKey` and `KeyView`), the key of twins (`first_of: IntMap<(i32, i32, u8), _>`), `add_facility` and `lines_of_one`; `database_inputs` lists every method.

- [ ] **Step 1: failing tests** in `methods.rs`, world (1, 2), era 2 known, methods set by hand:

```rust
#[test] fn a_changed_bakery_bakes_by_its_new_recipe_next_week() // output units a run: bread of bakery_e2 / bakery_e1, inputs likewise
#[test] fn twins_of_two_methods_do_not_share_lines()            // two bakeries at one node, one changed: each uses its own inputs
#[test] fn a_kept_line_table_notices_the_change()               // set_method between two weeks: rebuilt; testing builds compare with a fresh build anyway
#[test] fn worth_cash_need_and_aid_follow_the_method()          // weekly_earnings, working_cash_need, aid_place differ as the recipes do
#[test] fn a_crop_stands_through_a_change()                     // grain farm in week 20: units standing unchanged, harvest comes
#[test] fn methods_come_back_from_a_save()
```

- [ ] **Steps 2-4:** `cargo nextest run -p fes-sim --all-features methods` fails, implement, passes; the whole suite; "nothing changes". **Step 5:** commit "Eras: a workshop runs its own method".

### Task 5: The profit of a recipe at a place

**Files:** create `S/agents/recipe_profit.rs`; modify `S/agents/investment.rs` (`unit_margin` 851, `wanted` 897, `facility_gain`, `Site`), its test modules.

**Interfaces, produced:**

```rust
pub enum AidUse { Best, Never }                                // Never: the thrifty owner
pub(crate) struct RecipeSite<'a> { pub node: i32, pub sold_at: OutputMarkets, /* world, services, db, turn */ }
impl RecipeSite<'_> {
    pub fn unit_margin(&self, recipe: &RecipeDef, aids: AidUse) -> i64;
    pub fn wanted(&self, recipe: &RecipeDef, scale: Fx) -> bool;
    pub fn inputs_at_hand(&self, recipe: &RecipeDef, scale: Fx, store_of: Option<usize>) -> bool;   // INPUT_WEEKS_AT_HAND; seed 1 week
    pub fn weekly_gain(&self, def: &FacilityDef, recipe: &RecipeDef, level: i32, aids: AidUse) -> i64;   // today's facility_gain
}
```

- A move, not a change: `Investor` builds a `RecipeSite` where it built a `Site`. `wanted` calls `inputs_at_hand`.

- [ ] **Step 1: failing tests** (unit tests of the new file): `thrifty_owners_count_no_aid` (margin with `Never` equals the unaided one even where the aid pays); `an_input_out_of_reach_makes_no_profit`; `the_own_store_counts_as_at_hand`.
- [ ] **Steps 2-4:** fail, implement, pass; all of `investment` passes unchanged; "nothing changes". **Step 5:** commit "Investment: the profit of a recipe is a type of its own".

### Task 6: A plan for each recipe of a cell (N2), and for the makers of machines (N3)

**Files:** modify `S/agents/{demand_forecast,orders,investment}.rs`, `S/agents/recipe_profit.rs`, `S/agents/production/{job,seed,mod}.rs`; tests in `S/agents/demand_forecast` and `tests/methods.rs`.

**Interfaces, produced:**

```rust
pub struct DemandForecast { /* today's columns */ pub by_recipe: BTreeMap<(i32, u32), RecipePlan> }   // (cell, recipe); version 3
pub struct RecipePlan { pub plan: i64, pub used: i64 }        // raw Fx; `used` is target / capacity before the least plan
impl DemandForecast { pub fn plan_of(&self, cell: usize, recipe: usize) -> i64; }   // the pair's own, else plan[cell]
impl GameDatabase { pub fn machine_output(&self, recipe: usize) -> Option<usize>; } // P-t: index into outputs
```

- `plan[cell]` stays for investors and for a recipe that is new at the cell: the largest plan among its makers, no longer the last written. The investor asks `plan_of(cell, recipe)`.
- `plan_makers` counts target and capacity of the machine output alone where there is one. A maker of machines new to its cell starts at `START_PLAN`, not at the plan of the hand tools.
- Production reads the plan per facility (`facility_plan: &[i64]` in the job instead of `cell_plan`).
- **This changes era 1**, where hunting lodge and butchery sell meat into one cell. Its own commit; the report shows both plans before and after in the sample world.

- [ ] **Step 1: failing tests:** `two_recipes_of_one_cell_keep_their_own_plans` (lodge with an unsold second good, butchery without: different plans, and each facility runs at its own); `row_order_does_not_change_a_plan`; `a_recipe_new_to_a_cell_starts_with_the_cells_plan`; `the_use_of_a_glutted_maker_is_seen_below_the_least_plan` (target 5% of capacity: `plan` 100‰, `used` 50‰); `a_toolsmith_runs_for_the_gears` (era 2 method, gears wanted in full, hand tools not at all: plan 1000‰, where the average gives 333‰); `no_recipe_of_era_one_makes_a_machine` (both data folders at (1, 1): `machine_output` is `None` everywhere).
- [ ] **Steps 2-4:** fail, implement, pass; the scenario tests pass. **Step 5:** commit "Forecast: a plan for each recipe of a market".

### Task 7: Machines, the change itself, the player's command (M3, M4, M5, M8, C1, C2)

**Files:** create `S/agents/production/machines.rs`, `S/agents/eras/change.rs`, `S/commands/method.rs`, `S/views/eras.rs`, `tests/method_change.rs`; modify `S/agents/production/{first_costs,job}.rs`, `S/commands/{mod,player_command}.rs`, `S/preview.rs`; `Tools/v44/native` only where a new command must be listed to compile.

**Interfaces, produced:**

```rust
pub(crate) struct Machines { pub good: GoodId, pub units: i64 }
impl Machines {
    pub fn needed(db: &GameDatabase, def: &FacilityDef, to: Method, from: Option<u8>, level: i32) -> Option<Self>;   // None: M4
    pub fn quote(self, world: &WorldState, services: &Services, buyer: (usize, i32)) -> Result<i64, i64>;   // coins with haul, or Err(units missing)
    pub fn buy(self, world: &mut WorldState, services: &Services, f: usize) -> i64;      // coins; the goods are used up
}
pub struct MethodChange { pub facility: usize, pub to: Method, pub works: i64, pub machines: Option<(Machines, i64)> }
pub enum NoChange { Closed, SameMethod, NotKnown, Resting { until: i32 }, PlaceFull, Busy, NoMachines { good: GoodId, units: i64, missing: i64 } }
impl MethodChange {
    pub fn quote(world: &WorldState, services: &Services, f: usize, to: u8) -> Result<Self, NoChange>;
    pub fn total(&self) -> i64;
    pub fn carry_out(self, ctx: &mut EraCtx, payer: Account) -> i64;   // coins paid; never fails after a quote of the same moment
}
pub(crate) fn changes_at(facilities: &FacilityTable, node: i32, turn: i32) -> i32;   // rows with method_turn in the last 52 weeks
PlayerCommand::ChangeMethod { facility: i32, method: u8 }
pub struct MethodView { pub era: u8, pub known: bool, pub running: bool, pub gain: i64, pub cost: Option<i64>, pub blocked: Option<NoChange> }
```

- `works` = `repurpose_cost(def, config) * level`. Machines are bought like seed: `input_sources` from the node, own lots first, the road charge on top, `buy_input` for the payment; all grades count.
- `needed` is `None` when the new method makes the machine good, when `to.era` is older than `from`, or when `to` is the type's first method.
- `carry_out`: works, machines, `set_method`, `consign_unused_store`, `withdraw_facility`, `facility_basis.add`, event `MethodChanged { facility, method }`. The level stays; a standing crop stays.
- `Busy`: closing, under auction or seized (`is_closing`, `closing::has_open_commitments` and today's title check). P-i for the way back.
- `FirstCosts` gets `machines: i64`; `total` holds it; `quote` gets the method and answers `None` when machines are missing. Until Task 10 callers pass the type's first method.

- [ ] **Step 1: failing tests** in `method_change.rs`, world (1, 2), era 2 known:

```rust
#[test] fn a_change_costs_half_a_building_a_level_and_its_machines()  // level 2 bakery, 60 gears on the shelf at p: works = 2 * repurpose_cost, machines = 52 * p + haul; 8 gears left
#[test] fn the_toolsmith_needs_no_gears()
#[test] fn going_back_needs_no_gears()
#[test] fn without_gears_nothing_changes_and_nothing_is_paid()        // 25 on the shelf: NoMachines { missing: 1 }
#[test] fn two_at_a_place_and_no_third()                              // third: PlaceFull; 52 weeks later: open again
#[test] fn three_years_of_rest_unless_an_input_failed()               // turn + 155: Resting; fuel off every shelf: way back open at once and counted at the place
#[test] fn what_the_new_way_does_not_use_goes_on_sale()               // input store of the old recipe: consigned; open requests withdrawn
#[test] fn a_farm_saved_in_the_week_of_its_change_goes_on_the_same()  // crop stands, assert_saved_and_loaded, 8 weeks equal (review focus 1)
#[test] fn the_player_pays_what_the_preview_said()                    // preview total == coins gone; households and sellers have them; assert_conserved
#[test] fn the_player_is_told_what_is_missing()                       // MethodView.blocked for era 2: NoMachines with good, units, missing; era 3: NotKnown
```

- [ ] **Steps 2-4:** fail, implement, pass; the package gate; "nothing changes". **Step 5:** commit "Eras: machines, the change of a method, the player's command".

---

## Package C: The change

### Task 8: Knowledge opens (K1 to K5)

**Files:** create `S/agents/eras/{opening,shares}.rs`, `tests/era_opening.rs`; modify `S/agents/{eras,module}.rs`, `S/stats/{news,news_hook,news_save}.rs`.

**Interfaces, produced:**

```rust
pub struct EraSystem;                                          // "agents.eras", Finance, LATE + 13
pub(crate) fn open_year(world: &mut WorldState, services: &Services, turn: i32) -> Vec<EraHeard>;   // first learning at home, then a new opening
pub struct EraHeard { pub era: u8, pub nation: i32, pub first: bool }                                // event
pub struct MethodShares { /* open workshops and levels by (nation, def, method) */ }
impl MethodShares {
    pub fn of(world: &WorldState, services: &Services) -> Self;
    pub fn used_permille(&self, nation: i32, def: usize, at_least: u8) -> i64;       // P-m; 0 of 0 is 0
    pub fn newest_permille(&self, db: &GameDatabase, nation: i32, era: u8) -> i64;   // K1 (b): over types with a method of `era`
    pub fn industry(&self, db: &GameDatabase, nation: i32, era: u8) -> i64;          // K2: levels on methods of `era`, no primary types
}
```

- K1 (a): years since `opened` of the era before, or since week 0. (b) for era 2 is met by all (`used_permille` 0). Not past `last_era()`. One opening a year; the learning of the others is checked first, so both may fall in one year.
- K2 compares `industry * 1000 / people` as a fraction (cross multiplication in `i128`); a nation without people is last; if none has people, the lowest index leads. In era 2 `industry` counts era 1 methods, the newest known.
- News: `ArticleKind::EraOpened` (all papers name the leading nation) and `EraKnown` (papers of the nation's continent, naming it).

- [ ] **Step 1: failing tests:**

```rust
#[test] fn era_two_opens_after_ten_years_in_one_nation()        // week 519: none; week 520: exactly one nation knows 2, opened[1] == 520
#[test] fn the_others_learn_it_four_years_later()               // week 727 no, week 728 yes
#[test] fn era_three_waits_for_its_years_and_for_use()          // 20 years after era 2, 499 of 1000 on era 2: no; 500: yes
#[test] fn the_most_industrious_nation_learns_first()           // 12 levels per 6,000 people beat 15 per 9,000; tie: lower index; farms and mines do not count
#[test] fn a_nation_without_people_or_workshops_is_no_trouble() // review focus 3
#[test] fn nothing_opens_beyond_the_last_loaded_era()           // (1, 1) and (1, 2), hand-set clock at year 60
#[test] fn the_papers_tell_it()                                 // kinds and nation; a saved article byte of an old kind reads as before
```

- [ ] **Steps 2-4:** `… era_opening` fails, implement, passes. **Step 5:** commit "Eras: knowledge opens".

### Task 9: New goods come into trade in a running world (U1, U2)

**Files:** modify `S/agents/eras.rs` (the weekly doors move into `EraSystem`), `S/agents/recipe_profit.rs`; tests in `tests/eras_shut.rs`.

- The first maker of a good nobody makes is founded on today's rule: price at the usual price, plan of an empty cell full. Nothing is added for it; the task proves it.

- [ ] **Step 1: tests:** `a_first_paper_mill_is_founded_by_an_ordinary_investor` (know 2, fibre and timber on the shelves, one rich group: founded at the next new year, paper in trade the week after its first batch); `a_known_good_nobody_makes_stays_at_its_usual_price` (52 weeks); `households_begin_with_the_basic_wish` (demand of the first week equals `own_wish` at the usual price); `the_lines_are_built_once_more_when_a_door_opens` (probe counter +1).
- [ ] **Steps 2-4:** run, repair what fails, pass. **Step 5:** commit "Eras: the first maker and the first wish".

### Task 10: New workshops take the best known way (N1, N3, M5)

**Files:** modify `S/agents/investment.rs`, `S/agents/{subsidies,state_projects}.rs`, `S/agents/production/first_costs.rs`, `S/commands/facility.rs`; tests `tests/era_founding.rs`.

**Interfaces, produced:**

```rust
/// The best method open to a new workshop of `def` at the site: P-f, P-l.
pub(crate) fn best_founding(site: &RecipeSite, def: &FacilityDef, founder: Founder) -> Option<(Method, FirstCosts)>;
```

- Used by the investor (new types and new uses) and the player's change of use. The subsidised producer, farmland and mine projects take the type's first method and buy no machines (Q3): they call it with `Founder::Nation`, which looks at that one only. `Project` and `Founding` carry the method.
- `wanted` asks price, plan and stock of the machine output alone where there is one (P-t).

- [ ] **Step 1: failing tests:** `a_new_bakery_buys_its_gears_or_starts_the_old_way` (26 gears: method 2, gears gone; 25: method 1, no gears bought, `method_turn` -1); `a_new_kind_needs_no_gears` (paper mill); `a_full_place_founds_the_old_way`; `a_nation_that_does_not_know_founds_the_old_way` (same week, a foreign owner in the leading nation: method 2, K3); `a_new_toolsmith_starts_without_gears_when_all_others_are_gone` (review focus 2); `state_money_founds_the_first_way` (era 2 known, 100 gears on the shelf: subsidised bakery and state farm on method 1, all gears still there); `a_second_toolsmith_is_founded_while_hand_tools_lie_unsold` (hand tools for 100 weeks on the shelf, no gears: founded on method 2); coins conserved in each.
- [ ] **Steps 2-4:** fail, implement, pass; `investment` passes. **Step 5:** commit "Eras: new workshops take the best known way".

### Task 11: The yearly look at the method (M1, M2, M5 to M7, M9)

**Files:** create `S/agents/eras/review.rs`, `tests/method_review.rs`; modify `S/agents/{module,demand_forecast,bond_desk}.rs`.

**Interfaces, produced:**

```rust
pub struct MethodReviewSystem;                                 // "agents.method_review", Finance, LATE + 14
pub(crate) enum Habit { Calculating, Customary, Thrifty }      // HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL of groups.rs
pub(crate) fn runs(plan: Fx, min_plan: Fx, old_qty: i32, new_qty: i32) -> Fx;                        // P-g
pub(crate) fn repays(habit: Habit, gain_a_week: i64, cost: i64, rules: &EraRules, payback_years: i32) -> bool;   // M6: gain * 52 * years >= cost, in i128
pub(crate) fn customary_follows(shares: &MethodShares, eras: &EraState, at: (i32, usize), to: u8, turn: i32, rules: &EraRules) -> bool;
```

- Which rows: this week's (P-e), open, not the player's, not `Busy`. Order: row index. Each review quotes on the shelves as the one before left them.
- Candidates: methods the nation knows other than the present one, whose inputs are at hand (P-i). Gain: P-g on `weekly_gain`, thrifty with `AidUse::Never`. Pick: P-f.
- Money: own coins above the reserve, then company bonds as the investor raises them (`offered`, `CompanyRooms::room`, `raise`), not for the thrifty and not for the state. Not whole: nothing happens.
- Too few machines: P-h. `demand_forecast` adds `wishes` to `industry` of the cell and clears them.
- `MethodShares` is built once a quarter and kept in the system; a load builds it anew in the same week the world that went on does (`turn % 13 == 0`, and on the first call), so both agree.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn every_workshop_is_looked_at_once_a_year()             // 52 weeks: each open row once, in week (turn + f) % 52 == 0
#[test] fn a_calculating_owner_changes_when_it_repays_in_eight_years() // gain 1_000 a week: cost 416_000 yes, 416_001 no
#[test] fn a_thrifty_one_wants_two_years_and_its_own_coins()     // 104_000 yes, 104_001 no; own coins one short with bonds on offer: no
#[test] fn a_customary_one_waits_for_a_quarter_or_ten_years()    // 249: no; 250: yes; 0 but known for 520 weeks: yes
#[test] fn a_full_market_gives_no_gain_from_more_of_the_same()   // plan 500, quantity 8 -> 12: runs 0.333...; plan 800: 1
#[test] fn no_gears_no_change_but_a_bid()                        // input_bid + 26, wishes + 26; next forecast: industry of the cell + 26, wishes empty
#[test] fn two_owners_and_the_last_gears()                       // review focus 4
#[test] fn an_owner_without_fuel_goes_back()                     // (3, 3) world, fuel off every shelf: method 2 within the year, no machines, inside its rest
#[test] fn a_workshop_without_group_keeps_its_working_cash()
#[test] fn the_states_mines_pay_from_their_enterprise()          // no bond, no treasury
#[test] fn the_players_workshop_is_left_alone()
#[test] fn the_players_command_goes_first()                      // one place left under M5, command and a due review in the same week: the player changes, the owner does not
#[test] fn a_solith_mine_under_a_full_quota_sees_no_gain()       // share == today's yearly output: no change; share twice that: change
#[test] fn one_and_eight_workers_agree()                         // 60 weeks from an opened era 2, equal save bytes; assert_conserved each week
#[test] fn a_save_between_two_reviews_goes_on_the_same()         // at weeks 5 and 13 of a quarter
```

- [ ] **Steps 2-4:** `… method_review` fails, implement, passes. **Step 5:** commit "Eras: owners look at their method once a year".

### Task 12: Usual prices follow the cost of making (P1 to P5, S2)

**Files:** create `S/economy/usual_prices.rs`, `tests/usual_prices.rs`; modify `S/economy/markets.rs` and the readers below.

**Interfaces, produced:**

```rust
/// Permille of the base price: ((inputs + aids at usual prices) + margin of the type's first recipe at base prices) * 1000
/// / outputs at base prices. The margin may be negative.
pub fn method_figure(db: &GameDatabase, usual: &[i32], def: &FacilityDef, method: Method) -> i64;
pub fn close_year(world: &mut WorldState, db: &GameDatabase);  // every figure from the usual prices of the year before
pub fn at_start(db: &GameDatabase) -> Vec<i32>;                // figures when every workshop runs method(db.era())
```

- World average for a base good: figures of the open workshops making it, weighted by `output_scale(level) * quantity`. New figure = `old + (average - old) * step / 1000`, at least the floor. A good nobody makes keeps its figure. Goods of `METAL_KEYS` stay at 1000 for ever (P6), and count at their base price as an input. `at_start` repeats without the step until nothing moves, at most 64 rounds; (1, 1) gives 1000 for every good, exactly.
- `good_usual_price = max(LEAST_GOOD_PRICE, base * figure / 1000)`, set by `apply_eras`.

| Takes the usual price | Keeps the base price |
|---|---|
| `pricing/reprice` 402 (pull); `production/job` 816 and `job/crop` 142 (wage), `requests/post` 124 (the same wage foretold); `recipe_profit` (investor's gate and wage); `asset_prices` 203; `places::add_prices` 50, `subsidies` 247, `state_projects` 421 (dear or not); `contract_system` 393; `requests/town` `anchor_price`; `merchants/system` 797 (rumours, freight); `custody/freight` 115, `relocation/assets` 95 (value without a market); start price of a cell | `pricing/consumption` 320, `pricing/fresh` 210, `demand_forecast` 49, 592, 625, `bid_pass` 722, `merchants/needs` 118 (how much is wanted at a price); `licenses`, `policy_system` 501 (S2); statistics |

- [ ] **Step 1: failing tests:**

```rust
#[test] fn era_one_costs_one_thousand()                          // both data folders: every type, every good, exactly 1000
#[test] fn more_from_the_same_is_cheaper()                       // in 10 at 10, out 8 at 15 (margin 20); second recipe out 12: 120 * 1000 / 180 == 666
#[test] fn two_outputs_share_one_figure()
#[test] fn cheaper_inputs_pass_on()                              // flour at 700: bread's figure falls by the flour's share
#[test] fn the_figure_moves_three_tenths_a_year_and_not_below_its_floor()  // 1000 -> 666: 900 after a year (integer division towards zero), then 830
#[test] fn the_market_is_pulled_to_the_usual_price()             // empty demand and supply: price settles at usual * index
#[test] fn wages_a_run_stay_when_a_batch_grows()                 // quantity x 1.5, figure 667: wage within 1 of before
#[test] fn households_eat_more_of_cheaper_bread()                // same coins, price at 700: units wanted above those at 1000
#[test] fn coin_metals_keep_their_price_and_their_quota()        // every mine on method 4: figure of solith and argen 1000; next year's quota is not lower than at method 1
#[test] fn money_does_not_move_the_figure()                      // price index doubled: figures equal
#[test] fn figures_come_back_from_a_save()
```

- [ ] **Steps 2-4:** fail, implement, pass; package gate; "nothing changes" at (1, 1). **Step 5:** commit "Eras: usual prices follow the cost of making".

### Task 13: Starting in a later era; free mode holds the eras (B1, B2, L2)

**Files:** modify `S/agents/start/{spawn,demand,balances,crops}.rs`, `S/simulation.rs`, `Tools/v44/native/src/{trade,session}.rs`; tests `tests/era_start.rs`, native tests beside `trade.rs`.

- `EraState::at_start` for start era e: known and in trade up to e, `opened` 0 for them, method of every workshop `method(e)` with `method_turn` -1, figures `at_start`; the years of K1 count from week 0. A workshop whose method needs an input that no workshop of its continent makes starts on the newest method without it. Aether mines get their right in `set_up_rights`.
- Native: `const FREE_LAST: u8` (the answer after Task 3); `free_world(large, start)`; a save is opened with `EraSpan::of_hash`; no span fits: today's message for a save of other data. Scenarios stay at `load`.
- The start menu's choice of era is in Task 17; until then `start` is 1.

- [ ] **Step 1: failing tests:** `a_start_in_era_three_is_whole` ((3, 4): every workshop on its era 3 method or the newest below, soap in trade, canned food in its group, no aether cell known; every aether mine with a right; 13 weeks conserved); `a_continent_without_fuel_starts_without_it` (no refinery there: its workshops on method 2 or 1); the report names how many of the 47 fuel users had fuel after 13 weeks; `its_next_era_comes_twenty_years_after_the_start`; `a_save_finds_its_own_eras` (three spans, same file name); `a_save_of_other_eras_is_refused_with_a_message` (review focus 5: a (1, 2) save in a (1, 4) world and a save without `agents.eras`: `Err`, no panic); `scenarios_hold_era_one`.
- [ ] **Steps 2-4:** fail, implement, pass; package gate; `cargo test` of the native client. **Step 5:** commit "Eras: free mode holds the later eras".

---

## Package D: Aether, and those left behind

### Task 14: The first aether (A1 to A4; waits for Q1)

**Files:** modify `S/economy/mining_rights.rs`, `S/agents/state_projects.rs`, `S/agents/investment.rs`; tests `tests/metals_rights.rs`, `tests/aether_start.rs`.

- `METAL_KEYS` stays with two entries; it is what the state buys (`metal_purchases` 44, 318) and what a quota is for. New: `MINERALS: [&str; 3]` (`solith`, `argen`, `aether_stone`) for rights, `mined_mineral(db, def_index) -> Option<usize>`, `has_quota(mineral) -> bool` (`mineral < 2`). `row`, `quote`, `grant`, `sell`, `close_year` and renewal take a mineral; `weekly_allowances`, `step_quota` and the views of metals ask `has_quota`. Without quota an allowance is the mine's capacity.
- `fee_of` for aether: `units * good_usual_price * mining_right_fee_permille / 1000`, in `i128`.
- `is_farm` leaves the aether mine out, so neither kind of state project builds one (A4). `is_mine` is `Primary && state_owned`, which is the ore mine alone since Task 1.

- [ ] **Step 1: failing tests:** `an_aether_right_costs_its_share_of_a_year` (capacity 100 a week, usual price 40, 100‰: 20,800); `aether_has_no_quota` (many mines, none cut); `a_metal_right_costs_and_is_cut_as_before`; `the_state_neither_buys_nor_digs_aether`; `a_private_owner_opens_the_first_vein` ((2, 3) world, era 3 known, one rich group at a vein: mine at the next new year); `then_a_refinery_then_a_workshop_on_fuel` (stone on the shelf, then fuel: each founded or changed without help); `without_a_vein_nothing_is_founded`.
- [ ] **Steps 2-4:** fail, implement, pass, with all `metals_*`. **Step 5:** commit "Eras: aether is dug by right".

### Task 15: Those left behind (X1 to X4; waits for Q2)

**Files:** create `S/agents/eras/left_behind.rs`, `tests/left_behind.rs`; modify `S/agents/income_tax.rs` (`close_after_losses` 459), `S/agents/{facilities,investment}.rs`, `S/commands/facility.rs`.

**Interfaces, produced:**

```rust
pub(crate) enum Fate { Fine, MayChangeUse, MustClose }
pub(crate) fn judge(world: &mut WorldState, services: &Services, shares: &MethodShares, f: usize, turn: i32) -> Fate;
```

- Asked in `close_after_losses` after `loss_years` is counted, for private NPC workshops only. Left behind: `loss_years >= 3`, and more than half of its trade is on a newer method, or `used` of its plan (Task 6) is under 300‰. First time: `left_since = turn`, `repurposable = 1` unless it is 2. No longer left behind: `left_since = -1`, `repurposable` back to 0 if it was 1. Two years after `left_since`: `MustClose`, which joins the `lost` condition there; everything after it is today's path (`can_close`, crop, desk).
- `change_use` sets `repurposable` to 2 when `left_since >= 0` (it has had its one change), else 0, and clears `loss_years` and `left_since`. A bankruptcy still sets 1. Readers ask `may_change_use(f)`, which is `== 1`.
- `facility.close_loss_years` stays 999: the general rule stays off.

- [ ] **Step 1: failing tests:** `three_bad_years_alone_close_nobody` (newest method, plan full, 10 years of loss: open); `left_behind_by_its_trade_it_may_change_its_use` (old method, 501‰ newer: repurposable; a better use at the new year is taken); `a_farm_nobody_needs_may_too` (`used` 299‰); `it_changes_its_use_once`; `two_years_later_it_closes_and_its_goods_go_to_its_owner`; `better_times_end_it` (one year of gain: `left_since` -1); `a_state_mine_and_the_players_workshop_stay`; `at_era_one_alone_only_the_glut_counts`; coins and goods conserved.
- [ ] **Steps 2-4:** fail, implement, pass; package gate. **Step 5:** commit "Eras: those left behind change their use or close".

Note for the reviewer: with (1, 1) the second half of X1 could reach the scenarios. The rule asks `db.last_era() > 1` first; the test above that names era 1 pins it.

---

## Package E: Statistics and client

### Task 16: The curve, and a new basket (T1, T2)

**Files:** modify `S/agents/eras.rs`, `S/views/{eras,statistics}.rs`, `S/stats/{prices,price_index,price_save,series}.rs`, `S/stats/macro_accounts/{real,close}.rs`, `S/stats/save/{series,rollback}.rs`; tests beside `price_index.rs` and `real.rs`, `tests/era_statistics.rs`.

**Interfaces, produced:**

```rust
pub struct EraYear { pub year: i32, pub nation: i32, pub method: u8, pub workshops_permille: i32, pub output_permille: i32 }
pub struct BasketYear { pub year: i32, pub period: PricePeriod, pub link: BTreeMap<Scope, i64> }     // the old index of that year, base 10,000
PriceEvidence.baskets: Vec<BasketYear>                                                              // instead of second_year
pub struct ReferencePrices { pub year: i32, /* today's */ pub link: BTreeMap<Scope, (i64, i64)> }    // old over new real output of that year
StatsSeries.references: Vec<ReferencePrices>
```

- A new basket and new reference prices are taken at the close of the year that is `era.basket_years` after the world's first opening of an era. A year up to the link year uses the older one, a later year the newest; index = own index * link / 10,000. A scope without an old value in the link year starts again at 10,000.
- `EraYear` rows are added each new year, only when `last_era() > 1`.

- [ ] **Step 1: failing tests:** `the_curve_counts_workshops_and_output` (3 of 4 bakeries on method 2: 750); `a_new_basket_joins_without_a_step` (index of the link year equal from both sides); `a_new_good_counts_after_the_link` (soap falls by half: index moves after, not before); `real_output_joins_too`; `without_an_opening_year_two_stays` (index equal to today's formula).
- [ ] **Steps 2-4:** fail, implement, pass. **Step 5:** commit "Statistics: the curve of the eras and a new basket".

### Task 17: The client (C2 to C4, K4) — Codex

**Files:** `Tools/v44/native/src/{business,session,trade}.rs`, `commands.csv`, `locale/data/name-data/ko.ts`, the screens that show a workshop, the start menu, the papers and the statistics.

- Workshop page: running method; for each known newer one gain a year, cost, and what is missing, from `MethodView` ("방아 톱니 26개가 필요합니다. 이곳에서 살 수 있는 것은 9개입니다."); the command `ChangeMethod` with the preview of Task 7.
- Lists take goods with `known`. Papers: the two texts of K4. Statistics: the curve of `EraYear`. Start menu: era of the start, 1 to `FREE_LAST`, only for a free game.
- `transmutation_works` gets its Korean name from `web/src/data/name-data/ko.ts:47`.

- [ ] **Step 1:** native tests: the command goes through quote and queue; `commands.csv` lists it; every good and type up to era 4 has a Korean name. **Step 2:** screens. **Step 3:** screenshots of the workshop page (known, unknown, missing gears) and the curve in the report. **Step 4:** commit "Client: eras".

---

## Package F: Balancing

### Task 18: Runs and levers

**Files:** `engine/fes-sim/examples/era_report.rs` (mode `era <data dir> <years> <start> <last> <seed>`: per year and nation the curve, openings, gears made, bought and wished for, consumer price index, supply of necessities, closed, bankrupt and founded workshops, aether stock), `data/*/eras.csv`, `data/*/config.csv`, `recipes.csv`.

**Every run here is over years and needs the user's word first.** The table of section 10 of the spec says what is wanted.

| Order | Run | Decides |
|---|---|---|
| 1 | small, (1, 4), no opening before year 5, one seed | sound with shut goods |
| 2 | small, (1, 2), 40 years, seeds 1 to 3 | pace, prices, food (spec 10) |
| 3 | small, (3, 4) and (1, 4) by play | aether, era 4 (its cell costs twice the fuel), `transmutation_works` |
| 4 | large, a few weeks around an opening set by hand | time of a week with reviews |

- Levers, in this order: `era.changes_per_place`, `machine_units`, `known_after_years`. Not money.
- Questions to answer in the report: are there enough gears, at which price do they go into changes instead of daily use, and how many hand tools pile up (lever: the outputs of `toolsmith_e2`); what happens to the value of jewellery and plate kept as treasure; where do people of farm villages go; does the same nation win every era; does an opening set off a rush of foundings.

- [ ] **Step 1:** the mode, with a test that a 2-year run prints 2 rows a nation. **Step 2:** run 1 and 2 after the user's word; report in Korean. **Step 3:** one lever at a time, one commit each with before and after. **Step 4:** runs 3 and 4 likewise. **Step 5:** GDD (`Docs/GDD/03_Decisions.md`: DEC-137 superseded for free mode, DEC-055 and DEC-125 as the user answered) and the decision log get the built rules with P-a to P-v.

## Where each rule is built

| Rule | Task | Rule | Task |
|---|---|---|---|
| L1, L2 | 1, 13 | N1, N2 | 10, 6 |
| L3 | 3 | N3 | 6, 10 |
| - | - | P1-P6 | 12 |
| L4 | 2 | A1-A4 | 1 (data), 14 |
| K1-K5 | 8 (K3 also 10) | X1-X4 | 15 |
| U1-U3 | 2, 9 | S1, S3 / S2 / S4 | 4 / 12 / nothing to build |
| M1, M2, M6, M7, M9 | 11 | T1, T2 / T3 | 16 / 2 |
| M3, M4, M8 | 7 (M8 also 4) | B1, B2 | 13 |
| M5 | 7, 10, 11 | C1 / C2 / C3 / C4 | 7 / 7, 17 / 2, 17 / 17 |
