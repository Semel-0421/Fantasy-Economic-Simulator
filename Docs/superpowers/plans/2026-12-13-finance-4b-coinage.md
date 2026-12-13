# Plan 4b: National Coins, the k% Path and the Bullion Reserve — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first.

**Goal:** Make each continent's coin supply follow a fixed k% path, with nations mining their own metal, minting into the path's room, keeping the rest as bullion, and a ledger of coins by issuer and fineness.

**Architecture:** A new component `Coinage` holds metal by nation, the path target by continent and the coin ledger. A new `CoinageSystem` runs once a year right after `CurrencySystem`, which keeps only the rates. The split of room and the choice of metal are pure functions in their own file, tested without a world. The minting policy and the hand-out of new coins through the international bank are removed.

**Tech Stack:** Rust (`engine/fes-sim`, `engine/fes-data`), fixed-point `Fx`, the journal in `stats/journal.rs`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-13-finance-4b-coinage-design.md` (Korean: `.ko.md`). Rule ids below (M4, K2, C2a ...) are the spec's.

## Global Constraints

- Base: the commit at which Plan 4a is finished. Task 0 fixes it. Nothing starts before it.
- Only minting creates coins (DEC-061): `transfer(world, Account::Genesis, Account::BankReserve(nation), coins, TransferKind::Mint)`.
- Prices, ledgers and statistics stay in the continental unit. `node_currency` is not changed.
- No rule, event, command or rounding may put a continent's coin supply over its path target.
- Gates for every task, run in `engine/`: `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings` with no diagnostic beyond the known baseline list; `cargo test --all-features` with no failure beyond `.superpowers/sdd/plan3/known-baseline-failures.md`; `cargo check -p fes-sim --target wasm32-unknown-unknown`; `bash scripts/check_file_length.sh`.
- Golden-hash equality is not a gate. Fixtures are re-recorded only in Task 5. Byte-pinned tests are updated in the task that changes the bytes, and the report lists them.
- Behaviour changes start from a failing focused test (agent rule 15). Bench after each engine task (agent rule 16), reported, not gated.
- Values marked [Draft] change only in Task 5, with the user's approval.
- Do not touch `Assets/`, `Packages/`, `ProjectSettings/`. C# parity ended on 2026-11-15.
- One commit per task, by path (`git commit -- <paths>`), with the co-author trailer. No push without Copilot's gate and the user's yes.
- Reports: `.superpowers/sdd/plan4b/task-N-report.md`. A question for the user goes to the Planner first.

## Review Focus

1. **A continent with no nation.** Nothing is mined or minted there, its path target does not step, its start coins are booked to issuer −1, and nothing divides by zero. Test in Task 1 (`continent_without_nations_mints_nothing`) and Task 2 (`nationless_continent_is_booked_to_issuer_minus_one`).
2. **A nation with only gold and an odd share.** A share of 7 coins and no silver mints nothing and passes nothing on; the supply ends under the path while bullion remains. Test in Task 1 (`gold_only_nation_leaves_the_odd_coins_unminted`).
3. **Deposits run out.** When every nation mines 0 and all bullion is used, the year mints 0, the path target still steps, and no weight total of 0 is divided by. Test in Task 1 (`exhausted_metal_mints_nothing_and_does_not_panic`).
4. **A continent with one nation.** It gets min(room, mined) and then min(room left, bullion). Test in Task 1 (`single_nation_takes_what_its_metal_allows`).
5. **International bank refill when no wallet can spend.** Every nation's spendable is 0: nothing is taken, nothing panics. Test in Task 1 (`refill_with_empty_wallets_takes_nothing`).

---

## File map

| File | Responsibility |
|---|---|
| `engine/fes-sim/src/economy/coinage.rs` (new) | `Coinage` component, its save section, `coin_value`, `mined_this_year` (the one place a nation gets metal) |
| `engine/fes-sim/src/economy/coinage_split.rs` (new) | Pure functions: `split_room`, `metal_for`, `split_deposit` |
| `engine/fes-sim/src/economy/coinage_system.rs` (new) | `CoinageSystem`: yearly mine, path step, mint; `NationMinted` |
| `engine/fes-sim/src/economy/currency.rs`, `currency_system.rs` | Lose the metal reserves, the multiplier and `mint_year`; keep rates |
| `engine/fes-sim/src/agents/banks.rs`, `bank_system.rs` | Lose `distributed_supply` and `distribute_minted`; refill pro rata |
| `engine/fes-sim/src/agents/policy.rs`, `policy_system.rs`, `commands/licenses.rs`, `event_record.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts` | Lose the minting policy |
| `engine/fes-sim/src/agents/seeding.rs`, `agents/mod.rs` | Set up coinage after `seed_money` |
| `engine/fes-data/src/config/{fields,defaults,prices_and_currency,parity}.rs` | Three new keys |
| `engine/fes-sim/src/views.rs`, `stats/publications.rs`, `stats/office.rs` | Figures of spec section 6 |
| `engine/fes-sim/tests/coinage_*.rs`, `tests/common/coinage.rs` (new) | Tests named per task |

Config keys:

| Key | Value | Source |
|---|---|---|
| `currency.k_permille` | 30 | [Draft] |
| `currency.nation_endowment_spread_permille` | 300 | [Draft] |
| `currency.standard_fineness_permille` | 1000 | spec L4 |

Shared names:

```rust
// economy/coinage.rs — component key "economy.coinage", version 1
pub struct Coinage {
    // per nation index
    pub start_gold: Vec<i64>,   pub start_silver: Vec<i64>,
    pub deposit_gold: Vec<i64>, pub deposit_silver: Vec<i64>,
    pub bullion_gold: Vec<i64>, pub bullion_silver: Vec<i64>,
    pub minted_gold: Vec<i64>,  pub minted_silver: Vec<i64>,
    // per continent
    pub unassigned_gold: Vec<i64>, pub unassigned_silver: Vec<i64>, // continents with no nation
    pub path_target: Vec<i64>,
    // coin ledger rows (Task 2)
    pub ledger_continent: Vec<i32>, pub ledger_issuer: Vec<i32>, pub ledger_fineness: Vec<i32>, pub ledger_coins: Vec<i64>,
}
pub const NO_ISSUER: i32 = -1;
```

---

### Task 0: Fix the base and record the baseline

**Goal:** Know the exact commit this plan starts from and how money grows there, so that the effect of the path can be measured. Done when the base commit, the baseline failure list and the baseline report (with zero columns for what 4b adds) are written down.

**Files:**
- Create: `.superpowers/sdd/plan4b/baseline.md`, `engine/fes-sim/examples/coinage_report.rs`, `engine/fes-sim/tests/common/coinage.rs`

**Interfaces:**
- Produces: `cargo run --release --example coinage_report -- --data ../data/free --seeds 1,2,3 --years 30` prints per seed, continent and year: coin supply, growth over the year, published inflation, and each nation's wallet (`BankReserve`) at the year's end. Columns added in Task 4 (path target, gap, bullion, coins by issuer) print 0 for now.

- [ ] **Step 1:** Confirm with the Planner the commit where Plan 4a is finished. Create branch `codex/plan4b-impl` from it; write the commit id at the top of `baseline.md`.
- [ ] **Step 2:** Re-check every symbol of spec section 8 against that commit; write the corrected list into `baseline.md`. If a seam named in the File map is gone, stop and report to the Planner.
- [ ] **Step 3:** Write `coinage_report.rs` from existing state; run it and the gates; paste the tables and gate result lines into `baseline.md`.
- [ ] **Step 4:** Commit the example and the empty helper module.

### Task 1: Metal by nation, the path and the mint

**Goal:** Replace discretionary minting by a fixed path: a continent's coin supply may grow by k a year and no faster, from metal each nation mines itself. Done when the mint runs once a year, mints only up to the path target and the bullion on hand, and the new coin enters the minting state's wallet.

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
/// C3, C4. Returns (gold units, silver units) with gold*per_gold + silver*per_silver <= share.
pub fn metal_for(share: i64, gold: i64, silver: i64, per_gold: i64, per_silver: i64) -> (i64, i64);
/// M1. Shares sum exactly to `total`; remainder to index 0.
pub fn split_deposit(total: i64, spreads: &[Fx]) -> Vec<i64>;

// coinage.rs
impl Coinage {
    pub fn new(nation_count: usize, continent_count: usize) -> Self;
    /// M2: the one place a nation gets metal. Returns (gold, silver) moved from deposit to bullion.
    pub fn mined_this_year(&mut self, nation: usize, rate: Fx) -> (i64, i64);
    pub fn bullion_value(&self, nation: usize, per_gold: i64, per_silver: i64) -> i64;
}
/// Called from agent setup right after `seed_money`: splits the deposits (stream
/// det_hash::of("economy.currency.nation_endowment")) and sets path_target[c] = coin_supply[c].
pub fn set_up_coinage(world: &mut WorldState, config: &SimulationConfig, seed: u64);

// coinage_system.rs — id "economy.coinage", SimPhase::Finance, order sim_order::DEFAULT + 1
pub struct CoinageSystem;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NationMinted { pub nation: i32, pub continent: i32, pub year: i32, pub coins: i64, pub gold: i64, pub silver: i64 }
// CurrencyMinted gains `pub coins: i64` (the continent's total for the year) and is published by CoinageSystem.

// tests/common/coinage.rs
pub fn assert_metal_identity(sim: &Simulation, what: &str);   // M4, every nation and metal
pub fn assert_on_or_under_path(sim: &Simulation, what: &str); // K4, every continent
```

- Yearly order inside `CoinageSystem` (new year, turn > 0), per continent with at least one nation: mine every nation (M2); step the target (K2); room (K3); `split_room` by mined coin value with caps = mined coin value (C1); `split_room` on the room left by bullion coin value after C1 with caps = that value (C2); per nation `metal_for` on its total share, then in one function: take the metal from bullion, add it to `minted_*`, raise `coin_supply`, journal the transfer (C7), publish `NationMinted`.
- Removed here: `CurrencyState.gold_reserve`, `silver_reserve`, `mint_rate_multiplier` stays until Task 3 but is no longer read; `CurrencyModel::mint_year`; `BankState.distributed_supply`; `BankSystem::distribute_minted`. `CurrencyState` and `BankState` get new section versions.
- `refill_international`: the need is taken from the continent's nations in proportion to `BankState::spendable`, each capped by its spendable; the remainder of the division from the nation with the largest spendable, lowest number on a tie.

- [ ] **Step 1: Write the failing pure-function tests** (`tests/coinage_split.rs`)

```rust
#[test] fn split_follows_weights_when_no_cap_binds()   { assert_eq!(split_room(100, &[60, 40], &[60, 40]), vec![60, 40]); }
#[test] fn freed_room_goes_to_the_uncapped()           { assert_eq!(split_room(100, &[90, 10], &[30, 100]), vec![30, 70]); }
#[test] fn remainder_goes_to_largest_weight_lowest_id(){ assert_eq!(split_room(10, &[1, 1, 1], &[9, 9, 9]), vec![4, 3, 3]); }
#[test] fn zero_weights_get_nothing()                  { assert_eq!(split_room(10, &[0, 0, 0], &[5, 5, 5]), vec![0, 0, 0]); }
#[test] fn room_beyond_all_caps_is_left()              { assert_eq!(split_room(100, &[1, 1], &[10, 20]), vec![10, 20]); }
#[test] fn single_entry_is_capped()                    { assert_eq!(split_room(50, &[20], &[20]), vec![20]); }
#[test] fn gold_only_cannot_make_odd_coins()           { assert_eq!(metal_for(7, 5, 0, 10, 1), (0, 0)); }
#[test] fn silver_covers_a_small_share()               { assert_eq!(metal_for(27, 5, 100, 10, 1), (0, 27)); }
#[test] fn gold_then_silver_then_nothing()             { assert_eq!(metal_for(25, 5, 3, 10, 1), (2, 3)); }
#[test] fn more_gold_when_silver_runs_out()            { assert_eq!(metal_for(45, 5, 3, 10, 1), (4, 3)); }
#[test] fn deposit_split_sums_exactly()                // total 1_000_001, three equal spreads → sum == total, index 0 holds the remainder
```

- [ ] **Step 2:** Run `cargo test --test coinage_split`; all fail to compile. Implement `coinage_split.rs`; all pass.
- [ ] **Step 3: Write the failing world tests** (`tests/coinage_mint.rs`)

```rust
#[test] fn nation_deposits_sum_to_the_continents_deposit()
#[test] fn path_starts_at_the_seeded_supply_not_the_config_value()      // path_target[c] == coin_supply[c] at turn 0
#[test] fn target_steps_by_k_each_year()                                // k 30‰, start T: after year 1 == T + T*30/1000 (floor); year 2 likewise from that
#[test] fn supply_never_passes_the_path()                               // 30 years, seeds 1..=3: assert_on_or_under_path each turn
#[test] fn metal_identity_holds_every_year()                            // 30 years, seeds 1..=3: assert_metal_identity each new year
#[test] fn new_coins_land_in_the_minting_nations_wallet()               // BankReserve(n) rises by NationMinted.coins; InternationalReserve gets none from Genesis
#[test] fn metal_without_room_stays_as_bullion()                        // year 1 with defaults: bullion value > 0 for every nation that mined
#[test] fn bullion_is_drawn_when_mining_falls_short()                   // deposits set to 0, bullion worth 2×room: supply reaches the target
#[test] fn exhausted_metal_mints_nothing_and_does_not_panic()           // deposits and bullion 0: minted 0, target still steps
#[test] fn gold_only_nation_leaves_the_odd_coins_unminted()             // one nation, silver 0, room 7: supply unchanged, bullion unchanged
#[test] fn single_nation_takes_what_its_metal_allows()
#[test] fn continent_without_nations_mints_nothing()                    // target does not step; unassigned metal unchanged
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
#[test] fn ledger_equals_supply_every_turn()                             // 30 years, seeds 1..=3
#[test] fn minted_coins_are_booked_to_their_issuer()                     // row(issuer n) grows by NationMinted.coins
#[test] fn every_row_has_the_standard_fineness()
#[test] fn every_coin_is_worth_one_unit()                                // coin_value(i, f) == Fx::ONE for every row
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
#[test] fn mining_rate_is_the_config_value_every_year()     // 10 years: mined == rate × deposit at the year's start, for every nation
```

- [ ] **Step 2–4:** Fail, implement (delete, then fix every user the compiler names), gates including the web type check (`npm run typecheck` in `web/`), report. Commit.

### Task 4: Statistics and views

**Goal:** Show the path, the supply and each nation's metal to the statistics office and to the screens. Done when `CoinageView` matches the coinage state and the issued rows of a continent sum to its supply.

Spec: 6.

**Files:**
- Modify: `views.rs`, `stats/publications.rs`, `stats/office.rs`, `examples/coinage_report.rs`
- Test: `tests/coinage_views.rs`, extend `tests/serde_roundtrip.rs`

**Interfaces:**
- Produces:

```rust
pub struct CoinageView {
    pub continents: Vec<ContinentCoinage>,  // path_target, coin_supply, gap (target − supply), issued: Vec<IssuedRow { issuer, fineness, coins }>
    pub nations: Vec<NationCoinage>,        // nation, continent, deposit_gold/silver, bullion_gold/silver, mined_gold/silver (last year), minted_coins (last year)
}
```

- Published each year: per continent the path target, supply, gap and coins by issuer; per nation deposit left, bullion, metal mined and coins minted.
- `coinage_report` fills its Task 0 zero columns and prints, per continent, the first year that ends under the path.

- [ ] **Step 1:** Failing tests: `view_matches_the_coinage_state`, `issued_rows_sum_to_the_supply`, `view_round_trips_through_serde`.
- [ ] **Step 2–4:** Fail, implement, gates, report. Commit.

Web screens are not in this plan; they go into the UI plan shared with 4a.

### Task 5: Measurement, tuning, fixtures, documents

**Goal:** Prove that supply stays on or under the path for 30 years and give the user the numbers for k and the endowment spread. Done when the long test passes on three seeds, the measurement report is with the user, approved values are applied, fixtures are re-recorded and the documents are updated.

Spec: 7.

**Files:**
- Modify: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/systems/SYS_INTEREST_GROUPS.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, fixtures under `engine/fixtures`
- Create: `.superpowers/sdd/plan4b/measurement.md` (+ `.ko.md` for the user), `engine/fes-sim/tests/coinage_long.rs`

- [ ] **Step 1:** `tests/coinage_long.rs`: 30 years, seeds 1, 2, 3; every turn `assert_conserved`, `assert_ledger_matches_supply`, `assert_on_or_under_path`; every new year `assert_metal_identity`. It must pass before the rest of this task.
- [ ] **Step 2:** Run `coinage_report` and 4a's `finance_report` on the three seeds. Write `measurement.md` beside the Task 0 baseline: path and supply by year, bullion by nation, the first year under the path, inflation, each nation's wallet and wallet excess (how far nations drift apart), and the yearly growth of real output (goods produced, valued at year-1 prices; `coinage_report` gains this column) beside k. Observations, not pass marks.
- [ ] **Step 3: User gate.** The Planner takes the measurement to the user, with any proposed change of k, the endowment spread, or the even-share targets of spec 5.6. Apply only what the user approves; re-run Steps 1 and 2 after a change.
- [ ] **Step 4:** Re-record fixtures (`fes-golden record`); list every file and the reason.
- [ ] **Step 5:** Write the new decision (DEC number after 4a's) for 4b with [Draft] on k and the spread; mark DEC-042's mint distribution and the minting parts of DEC-058 and DEC-060 as replaced; update the two system documents, the data formats (new section, three keys, removed policy kind) and the CHANGELOG.
- [ ] **Step 6:** Full gates of agent rules section 4, bench, Copilot's pre-push gate. The Planner writes `.superpowers/sdd/plan4b/review.md` against the spec.
- [ ] **Step 7:** Commit. Push only with the user's yes.
