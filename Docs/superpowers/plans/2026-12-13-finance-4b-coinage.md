# Plan 4b: National Coins, the k% Path and the Bullion Reserve — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first.

**Goal:** Make each continent's coin supply follow a fixed k% path, with nations holding solith and argen as bullion, minting it into the path's room, keeping the rest, and a ledger of coins by issuer and fineness.

**Architecture:** A new component `Coinage` holds metal by nation, the path target by continent and the coin ledger. A new `CoinageSystem` runs once a year right after `CurrencySystem`, which keeps only the rates. The split of room and the choice of metal are pure functions in their own file, tested without a world. The minting policy and the hand-out of new coins through the international bank are removed. Metal enters a nation's bullion through one function, `Coinage::add_bullion`; in 4b only world set-up gives metal, and Plan 4m adds the mines, the crown's pre-emption and the purchases that call it.

**Tech Stack:** Rust (`engine/fes-sim`, `engine/fes-data`), fixed-point `Fx`, the journal in `stats/journal.rs`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-13-finance-4b-coinage-design.md` (Korean: `.ko.md`). Rule ids below (M4, K2, C2a ...) are the spec's. Amended by `Docs/superpowers/specs/2026-12-13-finance-4m-precious-metals-design.md` (rules U1, U2, P4, P5, Y1, Y4): the metal is solith and argen.

## Global Constraints

- **[User 12-14]** `2026-12-14-plan4-execution.md` governs the order of work, the grouping of tasks into packages, the gates, the long tests and what is cut or moved. Where a line of this plan differs, that file holds.
- Base: package A1 of the execution file (4a's wallet split). 4b and 4m are built on one branch beside the rest of 4a. Task 0 fixes the commit.
- 4b has no source of metal after the start bullion: that is Plan 4m. A test that needs minting to go on sets bullion in its set-up; shipped data is not changed for it.
- Only minting creates coins (DEC-061): `transfer(world, Account::Genesis, Account::BankReserve(nation), coins, TransferKind::Mint)`.
- Prices, ledgers and statistics stay in the continental unit. `node_currency` is not changed.
- No rule, event, command or rounding may put a continent's coin supply over its path target.
- Arithmetic: k, the bullion years and every other rate are whole permille (`i64`). A formula multiplies in `i128` and divides once, rounding down. No `Fx` in `coinage_split.rs`: `Fx::from_permille` is rounded to 1/65536 and `Fx::mul_int` rounds to the nearest, so a floor taken after them is off by one (45,000 becomes 44,997).
- Gates: the package gate of `2026-12-14-plan4-execution.md` section 1 before each package's commit; the full suite, the long tests at its milestones. Test failures are judged against the list in `Docs/superpowers/testing.md`; Clippy has no baseline list any more.
- Golden-hash equality is not a gate. Fixtures are re-recorded only at the milestones of the execution file. Byte-pinned tests are updated in the task that changes the bytes, and the report lists them.
- Behaviour changes start from a failing focused test (agent rule 15). The bench is run only when the user asks (agent rule 16), also where a step below says "bench".
- Values marked [Draft] change only in Task 5, with the user's approval.
- Do not touch `Assets/`, `Packages/`, `ProjectSettings/`. C# parity ended on 2026-11-15.
- One commit per package, by path (`git commit -- <paths>`), with the co-author trailer. No push without Antigravity's review and the user's yes.
- Reports: `.superpowers/sdd/plan4b/task-N-report.md`. A question for the user goes to the Planner first.

## Review Focus

1. **A continent with no nation.** Nothing is minted there, it holds no bullion, its path target does not step, its start coins are booked to issuer −1, and nothing divides by zero. Test in Task 1 (`continent_without_nations_mints_nothing`) and Task 2 (`nationless_continent_is_booked_to_issuer_minus_one`).
2. **A nation with only solith and a share under one unit.** A share of 70 coins and no argen mints nothing and passes nothing on; the supply ends under the path while bullion remains. Test in Task 1 (`solith_only_nation_leaves_the_odd_coins_unminted`).
3. **Bullion runs out.** When every nation's bullion is used, the year mints 0, the path target still steps, and no weight total of 0 is divided by. Test in Task 1 (`exhausted_metal_mints_nothing_and_does_not_panic`).
4. **A continent with one nation.** It gets min(room, the coin value of its bullion). Test in Task 1 (`single_nation_takes_what_its_metal_allows`).
5. **International bank refill when no wallet can spend.** Every nation's spendable is 0: nothing is taken, nothing panics. Test in Task 1 (`refill_with_empty_wallets_takes_nothing`).

---

## File map

| File | Responsibility |
|---|---|
| `engine/fes-sim/src/economy/coinage.rs` (new) | `Coinage` component, its save section, `coin_value`, `add_bullion` (the one place a nation gets metal after world start) |
| `engine/fes-sim/src/economy/coinage_split.rs` (new) | Pure functions: `split_room`, `metal_for`, `bullion_target`, `start_bullion` |
| `engine/fes-sim/src/economy/coinage_system.rs` (new) | `CoinageSystem`: yearly path step and mint; `NationMinted` |
| `engine/fes-sim/src/economy/currency.rs`, `currency_system.rs` | Lose the metal reserves, the multiplier and `mint_year`; keep rates |
| `engine/fes-sim/src/agents/banks.rs`, `bank_system.rs` | Lose `distributed_supply` and `distribute_minted`; refill pro rata |
| `engine/fes-sim/src/agents/policy.rs`, `policy_system.rs`, `commands/licenses.rs`, `event_record.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts` | Lose the minting policy |
| `engine/fes-sim/src/agents/seeding.rs`, `agents/mod.rs` | Set up coinage after `seed_money` |
| `engine/fes-data/src/config/{fields,defaults,prices_and_currency,parity}.rs` | Five new keys; `mint_rate_per_year`, `initial_gold_reserve`, `initial_silver_reserve`, `coins_per_gold_unit`, `coins_per_silver_unit` removed, and `currency_endowment_spread_permille` if nothing else reads it |
| `engine/fes-sim/src/views.rs`, `views/publications.rs`, `stats/office.rs` | Figures of spec section 6 |
| `engine/fes-sim/tests/coinage_*.rs`, `tests/common/coinage.rs` (new) | Tests named per task |

Config keys:

| Key | Value | Source |
|---|---|---|
| `currency.k_permille` | 30 | [Draft] |
| `coinage.coins_per_solith` | 100 | [Draft], spec M1 |
| `coinage.coins_per_argen` | 80 | [Draft], spec M1 |
| `mint.bullion_years_permille` | 1500 | [Draft], spec M2 |
| `currency.standard_fineness_permille` | 1000 | spec L4 |

Shared names:

```rust
// economy/coinage.rs — component key "economy.coinage", version 1
pub struct Coinage {
    // per nation index; metal 0 = solith, 1 = argen
    pub start: [Vec<i64>; 2],      // bullion at world start (M2)
    pub bullion: [Vec<i64>; 2],
    pub received: [Vec<i64>; 2],   // metal that entered through add_bullion
    pub struck: [Vec<i64>; 2],     // metal struck into coins
    pub struck_last_year: [Vec<i64>; 2], pub minted_last_year: Vec<i64>,
    // per continent
    pub path_target: Vec<i64>,
    // coin ledger rows (Task 2)
    pub ledger_continent: Vec<i32>, pub ledger_issuer: Vec<i32>, pub ledger_fineness: Vec<i32>, pub ledger_coins: Vec<i64>,
}
pub const NO_ISSUER: i32 = -1;
pub const SOLITH: usize = 0;
pub const ARGEN: usize = 1;
```

---

### Task 0: Fix the base and record the baseline

> **[User 12-14]** Package B1, with Tasks 1 to 3. The example is written and run once as the package's first step, before any coinage code; the suite is not run.

**Goal:** Know the exact commit this plan starts from and how money grows there, so that the effect of the path can be measured. Done when the base commit, the baseline failure list and the baseline report (with zero columns for what 4b adds) are written down.

**Files:**
- Create: `.superpowers/sdd/plan4b/baseline.md`, `engine/fes-sim/examples/coinage_report.rs`, `engine/fes-sim/tests/common/coinage.rs`

**Interfaces:**
- Produces: `cargo run --release --example coinage_report -- --data ../data/free --seeds 1,2,3 --years 30` prints per seed, continent and year: coin supply, growth over the year, published inflation, and each nation's wallet (`BankReserve`) at the year's end. Columns added in Task 4 (path target, gap, bullion, coins by issuer) print 0 for now.

- [ ] **Step 1:** Confirm with the Planner the commit where Plan 4a is finished. Create branch `claude/plan4b-impl` from it (`codex/` if Codex builds); write the commit id at the top of `baseline.md`.
- [ ] **Step 2:** Re-check every symbol of spec section 8 against that commit; write the corrected list into `baseline.md`. If a seam named in the File map is gone, stop and report to the Planner.
- [ ] **Step 3:** Write `coinage_report.rs` from existing state; run it and the gates; paste the tables and gate result lines into `baseline.md`.
- [ ] **Step 4:** Commit the example and the empty helper module.

### Task 1: Metal by nation, the path and the mint

> **[User 12-14]** Package B1 builds Tasks 0 to 3 as one commit: `mint_rate_multiplier` goes in the commit that stops reading it.

**Goal:** Replace discretionary minting by a fixed path: a continent's coin supply may grow by k a year and no faster, from the bullion each nation holds. Done when the mint runs once a year, mints only up to the path target and the bullion on hand, and the new coin enters the minting state's wallet.

Spec: M1–M5, K1–K4, C1–C7, R3.

**Files:**
- Create: `economy/coinage.rs`, `economy/coinage_split.rs`, `economy/coinage_system.rs`
- Modify: `economy/mod.rs`, `economy/currency.rs`, `economy/currency_system.rs`, `agents/banks.rs`, `agents/bank_system.rs`, `agents/seeding.rs`, `agents/mod.rs`, `pipeline.rs` or the module that registers systems, the four `fes-data` config files
- Test: `tests/coinage_split.rs`, `tests/coinage_mint.rs`, `tests/common/coinage.rs`; rewrite `tests/systems_banks.rs` (distribution of minted coins) and `tests/start_money.rs` (`distributed_supply`)

**Interfaces:**
- Produces:

```rust
// coinage_split.rs
/// C2a. Returns one share per entry; Σ shares <= room; share[i] <= caps[i]; weight 0 gets 0.
pub fn split_room(room: i64, weights: &[i64], caps: &[i64]) -> Vec<i64>;
/// C3, C4. Returns (solith units, argen units) with solith*par_s + argen*par_a <= share, never more than held.
pub fn metal_for(share: i64, solith: i64, argen: i64, par_s: i64, par_a: i64) -> (i64, i64);
/// M2. path_target × k × years ÷ (1_000_000 × nations), in i128, rounded down once; k and years in permille; 0 when nations is 0.
pub fn bullion_target(path_target: i64, k: i64, nations: i64, years: i64) -> i64;
/// M2. (solith units, argen units): half the target's value in each metal, rounded down to whole units.
pub fn start_bullion(target: i64, par_s: i64, par_a: i64) -> (i64, i64);

// coinage.rs
impl Coinage {
    pub fn new(nation_count: usize, continent_count: usize) -> Self;
    /// M2: the one place a nation gets metal after world start. Raises bullion and received. Plan 4m replaces it with `add_fine` and splits `received` into `bought` and `melted`; 4b's tests that use either are rewritten there.
    pub fn add_bullion(&mut self, nation: usize, metal: usize, units: i64);
    pub fn bullion_value(&self, nation: usize, par: [i64; 2]) -> i64;
}
/// Called from agent setup right after `seed_money`: sets path_target[c] = coin_supply[c] and gives every
/// nation its start bullion (M2). No random stream is used.
pub fn set_up_coinage(world: &mut WorldState, config: &SimulationConfig, seed: u64);

// coinage_system.rs — id "economy.coinage", SimPhase::Finance, order sim_order::DEFAULT + 1
pub struct CoinageSystem;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NationMinted { pub nation: i32, pub continent: i32, pub year: i32, pub coins: i64, pub solith: i64, pub argen: i64 }
// CurrencyMinted gains `pub coins: i64` (the continent's total for the year) and is published by CoinageSystem.

// tests/common/coinage.rs
pub fn assert_metal_identity(sim: &Simulation, what: &str);   // M4, every nation and metal
pub fn assert_on_or_under_path(sim: &Simulation, what: &str); // K4, every continent
```

- Yearly order inside `CoinageSystem` (new year, turn > 0), per continent with at least one nation: step the target (K2); room (K3); `split_room` by the coin value of each nation's bullion with caps = that value (C1); per nation `metal_for` on its share, then in one function: take the metal from bullion, add it to `struck`, raise `coin_supply`, journal the transfer (C7), publish `NationMinted`.
- Removed here: `CurrencyState.gold_reserve`, `silver_reserve`, `mint_rate_multiplier` stays until Task 3 but is no longer read; `CurrencyModel::mint_year`; `BankState.distributed_supply`; `BankSystem::distribute_minted`. `CurrencyState` and `BankState` get new section versions. The config keys of the File map's config row go with them.
- `refill_international`: the need is taken from the continent's nations in proportion to `BankState::spendable`, each capped by its spendable; the remainder of the division from the nation with the largest spendable, lowest number on a tie.

- [ ] **Step 1: Write the failing pure-function tests** (`tests/coinage_split.rs`)

```rust
#[test] fn split_follows_weights_when_no_cap_binds()   { assert_eq!(split_room(100, &[60, 40], &[60, 40]), vec![60, 40]); }
#[test] fn freed_room_goes_to_the_uncapped()           { assert_eq!(split_room(100, &[90, 10], &[30, 100]), vec![30, 70]); }
#[test] fn remainder_goes_to_largest_weight_lowest_id(){ assert_eq!(split_room(10, &[1, 1, 1], &[9, 9, 9]), vec![4, 3, 3]); }
#[test] fn zero_weights_get_nothing()                  { assert_eq!(split_room(10, &[0, 0, 0], &[5, 5, 5]), vec![0, 0, 0]); }
#[test] fn room_beyond_all_caps_is_left()              { assert_eq!(split_room(100, &[1, 1], &[10, 20]), vec![10, 20]); }
#[test] fn single_entry_is_capped()                    { assert_eq!(split_room(50, &[20], &[20]), vec![20]); }
#[test] fn solith_only_cannot_make_odd_coins()         { assert_eq!(metal_for(70, 5, 0, 100, 80), (0, 0)); }
#[test] fn argen_covers_a_small_share()                { assert_eq!(metal_for(270, 5, 100, 100, 80), (0, 3)); }
#[test] fn both_metals_in_the_proportion_held()        { assert_eq!(metal_for(2500, 20, 10, 100, 80), (17, 10)); }
#[test] fn argen_running_out_leaves_the_rest()         { assert_eq!(metal_for(890, 5, 5, 100, 80), (4, 5)); }
#[test] fn solith_fills_what_argen_cannot()            { assert_eq!(metal_for(95, 5, 1, 10, 80), (5, 0)); }   // pars 10 and 80 only to reach the last step of C3
#[test] fn share_over_the_bullion_takes_all_of_it()    { assert_eq!(metal_for(9000, 20, 3, 100, 80), (20, 3)); }
#[test] fn bullion_target_example()                    { assert_eq!(bullion_target(5_000_000, 30, 5, 1500), 45_000); assert_eq!(bullion_target(1_000_001, 30, 7, 1500), 6_428); assert_eq!(bullion_target(5_000_000, 30, 0, 1500), 0); }
#[test] fn start_bullion_is_half_in_each_metal()       { assert_eq!(start_bullion(45_000, 100, 80), (225, 281)); }
```

- [x] **Step 2** (done on `claude/plan4-prep`)**:** `cargo test -p fes-sim --all-features --test integration coinage_split::` passes with `coinage_split.rs` in place.
- [ ] **Step 3: Write the failing world tests** (`tests/coinage_mint.rs`)

```rust
#[test] fn every_nation_starts_with_its_bullion_target()                // bullion == start_bullion(bullion_target(start supply, k, nations, 1500‰), 100, 80); start == bullion; received and struck 0
#[test] fn path_starts_at_the_seeded_supply_not_the_config_value()      // path_target[c] == coin_supply[c] at turn 0
#[test] fn target_steps_by_k_each_year()                                // k 30‰, start T: after year 1 == T + T*30/1000 (floor); year 2 likewise from that
#[test] fn supply_never_passes_the_path()                               // 30 years, seeds 1..=3: assert_on_or_under_path each turn   // [User 12-14] not a test of its own: an assertion of the long file (execution file, section 3)
#[test] fn metal_identity_holds_every_year()                            // 30 years, seeds 1..=3: start + received − struck == bullion, each new year   // [User 12-14] not a test of its own: an assertion of the long file (execution file, section 3)
#[test] fn new_coins_land_in_the_minting_nations_wallet()               // BankReserve(n) rises by NationMinted.coins; InternationalReserve gets none from Genesis
#[test] fn metal_without_room_stays_as_bullion()                        // year 1 with defaults: every nation still holds bullion after the mint
#[test] fn supply_reaches_the_target_while_bullion_lasts()              // bullion set to 2× the room in set-up: target − supply < nations × 100 after the mint
#[test] fn added_bullion_is_minted_at_the_next_mint()                   // bullion 0, then add_bullion(n, SOLITH, 10): the next mint strikes 1,000 coins for n; received == 10
#[test] fn exhausted_metal_mints_nothing_and_does_not_panic()           // bullion 0 everywhere: minted 0, target still steps
#[test] fn solith_only_nation_leaves_the_odd_coins_unminted()           // one nation, argen 0, room 70: supply unchanged, bullion unchanged
#[test] fn single_nation_takes_what_its_metal_allows()
#[test] fn continent_without_nations_mints_nothing()                    // target does not step; it holds no bullion
#[test] fn refill_is_pro_rata_to_what_wallets_can_spend()               // spendable 300 and 100, need 40 → 30 and 10
#[test] fn refill_with_empty_wallets_takes_nothing()
#[test] fn coins_are_conserved_and_saved()                              // assert_conserved each turn for 5 years; assert_saved_and_loaded
```

- [ ] **Step 4:** Run; all fail. Add the config keys, `Coinage`, `set_up_coinage`, `CoinageSystem`; strip minting from the currency model and the bank system; change the refill.
- [ ] **Step 5:** Rewrite the tests that pinned the old flow; list them in the report.
- [ ] **Step 6:** Gates and bench. Run `coinage_report` and put it beside the baseline in the report. Commit.

### Task 2: The coin ledger and the value function

**Goal:** Record who issued every coin and at what fineness, so that 4c can tell good coin from bad. Done when the ledger rows of a continent sum to its coin supply on every turn and the value function gives each row its value.

Spec: L1–L5.

**Files:**
- Modify: `economy/coinage.rs`, `economy/coinage_system.rs`
- Test: `tests/coinage_ledger.rs`, `tests/common/coinage.rs`

**Interfaces:**
- Consumes: `Coinage`, the single minting function of Task 1.
- Produces:

```rust
impl Coinage {
    pub fn book(&mut self, continent: i32, issuer: i32, fineness: i32, coins: i64); // adds to the row, creating it; rows stay sorted by (continent, issuer, fineness)
    pub fn issued(&self, continent: i32) -> i64;                                     // Σ coins of the continent's rows
    pub fn rows(&self, continent: i32) -> impl Iterator<Item = (i32, i32, i64)> + '_; // (issuer, fineness, coins)
}
/// L5: value of one coin in the unit of account. Returns Fx::ONE for every row in 4b.
pub fn coin_value(issuer: i32, fineness: i32) -> Fx;
pub fn assert_ledger_matches_supply(sim: &Simulation, what: &str);  // tests/common/coinage.rs, L2
```

- `set_up_coinage` books the start supply evenly to the continent's nations at the standard fineness, remainder to the lowest-numbered nation; to `NO_ISSUER` in a continent with no nation (L3). The minting function books each nation's new coins.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn start_supply_is_booked_evenly_to_the_nations()                // 3 nations, supply S: rows S/3 each, row 0 holds S % 3 more
#[test] fn nationless_continent_is_booked_to_issuer_minus_one()
#[test] fn ledger_equals_supply_every_turn()                             // 30 years, seeds 1..=3   // [User 12-14] not a test of its own: an assertion of the long file (execution file, section 3)
#[test] fn minted_coins_are_booked_to_their_issuer()                     // row(issuer n) grows by NationMinted.coins
#[test] fn every_row_has_the_standard_fineness()
#[test] fn every_coin_is_worth_one_unit()                                // coin_value(i, f) == Fx::ONE for every row. Plan 4c Task 1 replaces the function and rewrites this test
#[test] fn ledger_is_saved_and_loaded()
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report. Commit.

### Task 3: Remove the minting policy

**Goal:** Take the mint out of politics: no lobby and no policy can change how much is minted. Done when the minting policy, its lobby path and its events are gone from the engine, the saves and the web types, and the tests that pinned them are rewritten or deleted with the rule.

Spec: R1, R2, R4, R5.

**Files:**
- Modify: `agents/policy.rs`, `agents/policy_system.rs`, `commands/licenses.rs`, `economy/currency.rs`, `event_record.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts`, `tests/systems_finance_c.rs`, `tests/web_fixtures.rs`
- Test: `tests/coinage_policy.rs`

**Interfaces:**
- Removed: `POLICY_MINTING`, `PolicyState.mint_step`, `Votes.mint`, `Votes.mint_total`, `decide_minting`, `minting_opposition`, `MintingPolicyChanged`, `CurrencyState.mint_rate_multiplier`. `FinanceState.published_inflation` stays (the views read it).
- The remaining policy kinds keep their numbers; 3 is unused. The lobby command's upper bound is the highest remaining kind. `PolicyState` and `CurrencyState` get new section versions.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn lobbying_for_minting_is_an_unknown_policy()      // Lobby { policy: 3, .. } → the same error as policy 99; no coins leave the player
#[test] fn other_policies_keep_their_numbers()              // tolls 0.., licensed goods: a lobby on each still succeeds
#[test] fn policy_review_publishes_no_minting_event()       // 10 years: no event of the removed type in the record
#[test] fn no_metal_is_dug_as_a_number()                    // 10 years: received == 0 and no bullion figure rises, for every nation and metal
```

- [ ] **Step 2–4:** Fail, implement (delete, then fix every user the compiler names), gates including the web type check (`npm run typecheck` in `web/`), report. Commit.

### Task 4: Statistics and views

> **[User 12-14]** Package B4, with Task 5 Step 5, 4m Tasks 6 and 7, and the `coinage` view's way to the web (UI plan Task 6, engine part).

**Goal:** Show the path, the supply and each nation's metal to the statistics office and to the screens. Done when `CoinageView` matches the coinage state and the issued rows of a continent sum to its supply.

Spec: 6.

**Files:**
- Modify: `views.rs`, `views/publications.rs`, `stats/office.rs`, `examples/coinage_report.rs`
- Test: `tests/coinage_views.rs`, extend `tests/serde_roundtrip.rs`

**Interfaces:**
- Produces:

```rust
pub struct CoinageView {
    pub continents: Vec<ContinentCoinage>,  // path_target, coin_supply, gap (target − supply), issued: Vec<IssuedRow { issuer, fineness, coins }>
    pub nations: Vec<NationCoinage>,        // nation, continent, bullion_solith, bullion_argen, bullion_target, struck_solith, struck_argen (last year), minted_coins (last year)
}
```

- Published each year: per continent the path target, supply, gap and coins by issuer; per nation bullion and its target, metal struck and coins minted.
- `coinage_report` fills its Task 0 zero columns and prints, per continent, the first year that ends under the path.

- [ ] **Step 1:** Failing tests: `view_matches_the_coinage_state`, `issued_rows_sum_to_the_supply`, `view_round_trips_through_serde`.
- [ ] **Step 2–4:** Fail, implement, gates, report. Commit.

Web screens are not in this plan; they go into the UI plan shared with 4a.

### Task 5: Measurement, tuning, fixtures, documents

> **[User 12-14]** `coinage_long.rs` is not created: its assertions are in `tests/money_long.rs`, written in package B1. Steps 2 to 4 and 6 to 7 are not done for 4b alone; Step 5 is done in package B4.

**Goal:** Prove that supply stays on or under the path for 30 years and show the user how the path and the bullion behave before the mines are connected (Plan 4m). Done when the long test passes on three seeds, the measurement report is with the user, fixtures are re-recorded and the documents are updated.

Spec: 7.

**Files:**
- Modify: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/systems/SYS_INTEREST_GROUPS.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, fixtures under `engine/fixtures`
- Create: `.superpowers/sdd/plan4b/measurement.md` (+ `.ko.md` for the user), `engine/fes-sim/tests/coinage_long.rs`

- [ ] **Step 1:** `tests/coinage_long.rs`: 30 years, seeds 1, 2, 3; every turn `assert_conserved`, `assert_ledger_matches_supply`, `assert_on_or_under_path`; every new year `assert_metal_identity`. It must pass before the rest of this task. The same bound is also asserted mint by mint: Δ supply <= max(path target after its step − supply before the mint, 0). Plan 4c keeps that form for standard minting once the turn-by-turn bound no longer holds. Plan 4c runs this test with emergencies off and the ordinary debasement out of reach, since either would put pieces over the path.
- [ ] **Step 2:** Run `coinage_report` and 4a's `finance_report` on the three seeds. Write `measurement.md` beside the Task 0 baseline: path and supply by year, bullion by nation, the first year under the path, inflation, each nation's wallet and wallet excess (how far nations drift apart), and the yearly growth of real output (goods produced, valued at year-1 prices; `coinage_report` gains this column) beside k. Observations, not pass marks.
- [ ] **Step 3: User gate.** The Planner takes the measurement to the user. With 4b alone the supply leaves the path once the start bullion is used (about a year and a half); the report says so in its first lines. k, the pars and the bullion target are tuned after Plan 4m's measurement, not here. Apply only what the user approves; re-run Steps 1 and 2 after a change.
- [ ] **Step 4:** Re-record fixtures (`fes-golden record`); list every file and the reason.
- [ ] **Step 5:** Write the new decision (DEC number after 4a's) for 4b with [Draft] on k, the pars and the bullion target; mark DEC-042's mint distribution and the minting parts of DEC-058 and DEC-060 as replaced; update the two system documents, the data formats (new section, the new and removed keys, removed policy kind) and the CHANGELOG.
- [ ] **Step 6:** Full gates of agent rules section 4, Antigravity's pre-push review. The Planner writes `.superpowers/sdd/plan4b/review.md` against the spec.
- [ ] **Step 7:** Commit. Push only with the user's yes.
