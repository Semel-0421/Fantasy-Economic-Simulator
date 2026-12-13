# Plan 4c: Credibility, Debasement, Hoarding and Recoinage — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first.

**Goal:** Give each nation a coin credibility and a separate fiscal credit, press nations with emergencies they must pay for, let a pressed nation debase and remint its coin for real gain at real cost, let households and the player hoard good coin, let a sound nation recoin, and report all of it in the newspaper.

**Architecture:** A new component `Credibility` holds per-nation coin credibility, fiscal credit, fineness and fiscal history and per-continent standard coin, quality, trust and counters. The yearly steps run inside 4b's `CoinageSystem` in the fixed order of spec D0; a small year-end system takes the fiscal snapshot in the last week. Formulas are pure functions in one file, tested without a world. Hoards are two new account kinds plus a hoarded column in 4b's coin ledger.

**Tech Stack:** Rust (`engine/fes-sim`, `engine/fes-data`), fixed-point `Fx`, the journal in `stats/journal.rs`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md` (Korean: `.ko.md`). Rule ids below (V3, D3, H5 ...) are the spec's.

## Global Constraints

- Base: the commit at which Plan 4b is finished. Task 0 fixes it. Nothing starts before it.
- Only the mint creates coins (DEC-061). Extra pieces of a remint are `transfer(world, Account::Genesis, Account::BankReserve(nation), extra, TransferKind::Mint)`. Recoinage and hoard moves create none.
- Standard-fineness minting happens only into room on the path. Coin supply = start supply + standard coins minted + extra pieces, every year.
- No rule takes coins out of a wallet without a journal transfer its owner's rule asked for; a recoinage changes no wallet.
- State bond rules change only by spec T1 (targets and limits on the path target) and X3 (a sale for the emergency bill). The shipped `credit.state_debt_permille` (300) is not changed.
- No lobby or command on debasement or recoinage.
- Gates for every task, run in `engine/`: `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings` with no diagnostic beyond the known baseline list; `cargo test --all-features` with no failure beyond `.superpowers/sdd/plan3/known-baseline-failures.md`; `cargo check -p fes-sim --target wasm32-unknown-unknown`; `bash scripts/check_file_length.sh`.
- Golden-hash equality is not a gate. Fixtures are re-recorded only in Task 7. Byte-pinned tests are updated in the task that changes the bytes and listed in its report.
- Behaviour changes start from a failing focused test (agent rule 15). Bench after each engine task (agent rule 16), reported, not gated.
- Every config value below is [Draft]: it changes only in Task 7, with the user's approval.
- One commit per task, by path (`git commit -- <paths>`), with the co-author trailer. No push without Copilot's gate and the user's yes.
- Reports: `.superpowers/sdd/plan4c/task-N-report.md`. A question for the user goes to the Planner first.

## Review Focus

1. **A row that is wholly hoarded.** A remint calls in 20% of circulating coins; with 0 circulating it calls 0, pays 0 and no count goes negative. Test in Task 3 (`remint_skips_hoarded_coins`).
2. **The player holds a row that is recoined.** The holding moves one for one to the nation's standard row and can still be sold. Test in Task 5 (`players_hoard_follows_the_recoinage`).
3. **The bank cannot pay.** A hoard purchase or sale the trade bank cannot fund is refused whole: no coin moves either way. Test in Task 4 (`refused_trade_moves_nothing`).
4. **A nation at the lowest fineness, still pressed.** It does not debase again and nothing panics. Test in Task 3 (`no_debasement_below_the_floor`).
5. **A continent with no nation.** Quality 1.0, standard row issuer −1, no credibility rows read, no division by zero. Test in Task 2 (`nationless_continent_has_quality_one`).

---

## File map

| File | Responsibility |
|---|---|
| `engine/fes-sim/src/economy/credibility.rs` (new) | `Credibility` component and its save section |
| `engine/fes-sim/src/economy/credibility_math.rs` (new) | Pure formulas listed in Task 1 and later tasks |
| `engine/fes-sim/src/economy/fiscal_year.rs` (new) | `FiscalYearEndSystem`: the year-end snapshot (V0, V2) |
| `engine/fes-sim/src/economy/emergency.rs` (new) | Emergencies: start, weekly bill, sources of payment (X1–X6) |
| `engine/fes-sim/src/economy/debasement.rs` (new) | Decision (D1), minting at lower fineness (D2), reminting (D3) |
| `engine/fes-sim/src/economy/standard_coin.rs` (new) | Standard coin, quality, premiums (S1–S5) |
| `engine/fes-sim/src/economy/hoards.rs` (new) | Hoard accounts, households' rule, ledger moves (H1–H4, H7) |
| `engine/fes-sim/src/economy/recoinage.rs` (new) | R1–R7 |
| `engine/fes-sim/src/commands/hoard.rs` (new) | The player's two commands (H5) |
| `economy/coinage.rs`, `coinage_system.rs` | Hoarded column, counters, the yearly order D0 |
| `economy/currency.rs` | `update_rates` takes quality (S4) |
| `agents/credit_system.rs`, `agents/money_ledger.rs` | Bond spread (V5); targets and limits on the path target (T1); the emergency bond sale (X3) |
| `agents/finance_system.rs` | Hoards left out of the published money total (H1) |
| `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs` | Two account kinds |
| `stats/news.rs`, `news_hook.rs`, `news_save.rs`, `web/src/sim/types.ts` | Six article kinds (N1, N2) |
| `views.rs`, `stats/publications.rs` | Figures of spec section 6 |
| `engine/fes-sim/tests/credibility_*.rs`, `tests/common/credibility.rs` (new) | Tests named per task |

Config keys (all [Draft]):

| Key | Value | Rule |
|---|---|---|
| `coinage.deep_deficit_permille` | 500 | V0 |
| `credibility.rise_permille` | 20 | V3 |
| `credibility.fall_permille` | 200 | V3 |
| `credibility.bonus_step_permille` | 5 | V4 |
| `credibility.bond_spread_permille` | 100 | V5 |
| `coinage.standard_min_share_permille` | 50 | S1 |
| `coinage.standard_margin_permille` | 50 | S2 |
| `coinage.debase_step_permille` | 100 | D1 |
| `coinage.debase_deficit_years` | 2 | D1 |
| `coinage.min_fineness_permille` | 400 | D1 |
| `coinage.remint_share_permille` | 200 | D3 |
| `hoard.household_permille` | 500 | H2 |
| `hoard.release_years` | 2 | H4 |
| `hoard.fee_permille` | 10 | H5 |
| `hoard.bank_share_permille` | 100 | H5 |
| `hoard.risk_permille` | 100 | H5 |
| `hoard.risk_debt_permille` | 800 | H5 |
| `emergency.chance_permille` | 50 | X1 |
| `emergency.years` | 3 | X1 |
| `emergency.cost_permille` | 300 | X2 |
| `recoin.sound_years` | 2 | R1 |
| `recoin.min_cover_permille` | 250 | R1 |
| `recoin.restored_permille` | 700 | R5 |

Shared names:

```rust
// economy/credibility.rs — component key "economy.credibility", version 1
pub struct Credibility {
    // per nation index
    pub base: Vec<Fx>, pub bonus: Vec<Fx>,   // coin credibility (V1)
    pub fiscal: Vec<Fx>,                     // fiscal credit (V1)
    pub fineness: Vec<i32>,            // current minting fineness, permille
    pub deficit_years: Vec<i32>, pub sound_years: Vec<i32>, pub clean_years: Vec<i32>,
    pub recoining: Vec<u8>,
    pub emergency_kind: Vec<u8>,       // 0 none, 1 war, 2 disaster
    pub emergency_weeks_left: Vec<i32>,
    pub behind_at_year_end: Vec<u8>,   // V2a
    pub year_end_excess: Vec<i64>, pub year_end_target: Vec<i64>, pub year_end_debt_ratio: Vec<Fx>, // the snapshot
    pub remint_gain: Vec<i64>, pub recoin_metal: Vec<i64>,   // cumulative, for statistics
    // per continent
    pub standard_issuer: Vec<i32>, pub standard_fineness: Vec<i32>,
    pub quality: Vec<Fx>,
    pub trust: Vec<Fx>,                // S3b, for exchange rates
    pub risk_markup: Vec<u8>,          // H5, fixed for the year
    pub start_supply: Vec<i64>, pub standard_minted: Vec<i64>, pub extra_pieces: Vec<i64>,
}
impl Credibility { pub fn coin(&self, nation: usize) -> Fx; /* base + bonus */ }

// stats/account.rs — next two free wire tags, in this order
Account::HouseholdHoard(i32 /*node*/)
Account::PlayerHoard(i32 /*continent*/)
// both Sector::S14

// economy/coinage.rs
pub ledger_hoarded: Vec<i64>   // per ledger row; circulating = ledger_coins − ledger_hoarded
```

---

### Task 0: Fix the base and record the baseline

**Goal:** Know the exact commit this plan starts from and how each nation's money and budget stand there. Done when the base commit, the baseline failure list and the baseline report (with zero columns for what 4c adds) are written down.

**Files:**
- Create: `.superpowers/sdd/plan4c/baseline.md`, `engine/fes-sim/tests/common/credibility.rs`
- Modify: `engine/fes-sim/examples/coinage_report.rs`

**Interfaces:**
- Produces: `coinage_report` gains, per nation and year: wallet excess at the year's end, state bonds ÷ limit, deficit years in a row (computed in the example from existing state). Columns added in Task 6 print 0 for now.

- [ ] **Step 1:** Confirm with the Planner the commit where Plan 4b is finished. Create branch `codex/plan4c-impl`; write the commit id at the top of `baseline.md`.
- [ ] **Step 2:** Check against that commit and write into `baseline.md`: `state_room` and `service_bond` in `agents/credit_system.rs`; `state_excess` in `agents/money_ledger.rs`; `update_rates` in `economy/currency.rs`; `MoneyTotals::recompute` in `agents/finance_system.rs`; the households' keep-weeks rule (`bond_keep_weeks`); `Article` and `ArticleKind` in `stats/news.rs`; 4b's `Coinage`, `CoinageSystem`, `coin_value`. If one is gone, stop and report to the Planner.
- [ ] **Step 3:** Extend the example; run it on seeds 1, 2, 3 for 30 years and the gates; paste the tables into `baseline.md`. State how many nation-years are deficit years and how many meet D1's condition before any 4c rule exists.
- [ ] **Step 4:** Commit.

### Task 1: Credibility, the value function and the bond spread

**Goal:** Give each nation two reputations that move for different reasons: coin credibility from its fineness record, fiscal credit from debt, deficits and missed payments. Done when both move by yearly steps toward their targets, a coin is worth its fineness ratio times coin credibility, the bond spread comes from fiscal credit alone, and a nation's targets are measured on the path target.

Spec: V0–V6, V2a, T1.

**Files:**
- Create: `economy/credibility.rs`, `economy/credibility_math.rs`, `economy/fiscal_year.rs`
- Modify: `economy/mod.rs`, `economy/coinage.rs` (`coin_value`), `economy/coinage_system.rs`, `agents/credit_system.rs`, system registration, config files
- Test: `tests/credibility_math.rs`, `tests/credibility_state.rs`

**Interfaces:**
- Produces:

```rust
// credibility_math.rs
pub fn fiscal_score(debt_ratio: Fx, deficit_years: i32, behind: bool) -> Fx;   // 0 when behind (V2a); else 1 − ½·debt_ratio.min(1) − ½·deficit_years.min(4)/4
pub fn coin_target(fineness: i32, standard: i32) -> Fx;                   // fineness/standard; the fiscal credit's target is fiscal_score
pub fn step_base(base: Fx, target: Fx, rise: Fx, fall: Fx) -> Fx;         // toward target, capped each way
pub fn bond_spread(fiscal: Fx, spread: Fx) -> Fx;                         // (1 − fiscal).max(0) × spread, in yearly rate
// coinage.rs — replaces 4b's constant
pub fn coin_value(credibility: &Credibility, issuer: i32, fineness: i32, standard: i32) -> Fx; // fineness/standard × coin credibility; issuer −1 → fineness/standard
// fiscal_year.rs — id "economy.fiscal_year_end", SimPhase::Finance, after every system that pays from the wallet; runs in the year's last week
pub struct FiscalYearEndSystem;
// credibility.rs
pub fn update_credibility(world: &mut WorldState, config: &SimulationConfig);   // V3, V4; first step of the yearly order D0
```

- The snapshot stores the wallet's excess and target and the debt ratio (face of the nation's state bonds ÷ its limit, 0 when the limit is 0). `update_credibility` raises `deficit_years` when `year_end_excess < 0`, else sets it to 0 and raises `sound_years`.
- T1: `state_excess` (wallet target), `state_room` (debt limit) and the bill floor read `Coinage::path_target[continent]` where they read `coin_supply[continent]` today. The snapshot also stores `behind_at_year_end` from `state_behind`; V2a sets the bonus to 0.
- `service_bond` accrues `(state_bond_interest + bond_spread(fiscal credit of the issuer)) × face / 52` on state bond rows only.

- [ ] **Step 1: Write the failing pure tests** (`tests/credibility_math.rs`)

```rust
#[test] fn sound_nation_scores_one()        { assert_eq!(fiscal_score(Fx::ZERO, 0, false), Fx::ONE); }
#[test] fn worst_nation_scores_zero()       { assert_eq!(fiscal_score(Fx::ONE, 4, false), Fx::ZERO); }
#[test] fn score_mixes_debt_and_deficits()  { assert_eq!(fiscal_score(Fx::from_permille(900), 2, false), Fx::from_permille(300)); }
#[test] fn deficits_beyond_four_count_as_four() { assert_eq!(fiscal_score(Fx::ZERO, 9, false), Fx::from_permille(500)); }
#[test] fn a_nation_behind_scores_zero()    { assert_eq!(fiscal_score(Fx::ZERO, 0, true), Fx::ZERO); }
#[test] fn target_scales_with_fineness()    { assert_eq!(coin_target(900, 1000), Fx::from_permille(900)); }
#[test] fn base_falls_fast()                { assert_eq!(step_base(Fx::ONE, Fx::from_permille(270), Fx::from_permille(20), Fx::from_permille(200)), Fx::from_permille(800)); }
#[test] fn base_rises_slowly()              { assert_eq!(step_base(Fx::from_permille(500), Fx::ONE, Fx::from_permille(20), Fx::from_permille(200)), Fx::from_permille(520)); }
#[test] fn base_stops_at_the_target()       { assert_eq!(step_base(Fx::from_permille(990), Fx::ONE, Fx::from_permille(20), Fx::from_permille(200)), Fx::ONE); }
#[test] fn spread_is_five_points_at_half()  { assert_eq!(bond_spread(Fx::from_permille(500), Fx::from_permille(100)), Fx::from_permille(50)); }
#[test] fn full_credit_pays_no_spread()     { assert_eq!(bond_spread(Fx::ONE, Fx::from_permille(100)), Fx::ZERO); }
```

- [ ] **Step 2:** Run; fail. Implement `credibility_math.rs`; pass.
- [ ] **Step 3: Write the failing world tests** (`tests/credibility_state.rs`)

```rust
#[test] fn every_nation_starts_fully_credible()                 // base 1.0, bonus 0, fiscal credit 1.0, fineness 1000
#[test] fn snapshot_is_taken_before_the_new_years_mint()        // wallet set to target − 10 in the last week: deficit_years == 1 after the new year even though the mint then fills the wallet
#[test] fn deficit_run_resets_on_a_sound_year()
#[test] fn clean_years_earn_the_bonus_up_to_a_tenth()           // 30 sound years: bonus == min(30 × 5‰, 100‰)
#[test] fn coin_value_is_fineness_times_credibility()           // fineness 900, base 0.8 → 0.72
#[test] fn bond_interest_carries_the_spread()                   // face 5200, fiscal credit 0.5: weekly accrual 9 (4% + 5 points)
#[test] fn company_bonds_carry_no_spread()
#[test] fn targets_follow_the_path_not_the_supply()             // coin_supply raised by 10% in set-up, path unchanged: state_excess and state_room of every nation unchanged
#[test] fn missed_payment_zeroes_the_fiscal_score()             // state_behind at the year's end: fiscal credit falls by 0.2; coin credibility unchanged
#[test] fn debt_alone_leaves_the_coin_at_full_value()            // debt ratio 1.0, 4 deficit years, fineness 1000: coin credibility 1.0, coin_value 1.0, fiscal credit below 1
#[test] fn debasement_alone_leaves_the_spread_at_zero()          // fineness 900, no debt, no deficit: fiscal credit 1.0, weekly accrual at the plain 4%
#[test] fn credibility_is_saved_and_loaded()
```

- [ ] **Step 4:** Run; fail. Implement the component, the year-end system, `update_credibility`, the spread. Gates, bench, report. Commit.

### Task 2: Standard coin, quality and the exchange rate

**Goal:** Name each continent's standard coin, measure how good its money is, and let lost trust show in the exchange rate. Done when the standard coin, quality and trust are fixed once a year, and exchange rates use the price index over trust with fineness left out.

Spec: S1–S5, S3b.

**Files:**
- Create: `economy/standard_coin.rs`
- Modify: `economy/currency.rs`, `economy/currency_system.rs`, `economy/coinage_system.rs`, `economy/credibility_math.rs`
- Test: `tests/credibility_standard.rs`

**Interfaces:**
- Produces:

```rust
// credibility_math.rs
pub fn quality(rows: &[(i64 /*circulating*/, Fx /*value*/)]) -> Fx;   // weighted average; Fx::ONE when no coins circulate
pub fn premium(value: Fx, quality: Fx) -> Fx;                          // (value / quality).max(Fx::ONE)
// standard_coin.rs
pub fn refresh_standard(world: &mut WorldState, config: &SimulationConfig); // S1, S2, S3, S3b and the risk mark-up flag of H5; last minting step of the year (S3a); publishes StandardCoinChanged
pub struct StandardCoinChanged { pub continent: i32, pub issuer: i32, pub fineness: i32, pub year: i32 }
// currency.rs
pub fn trust(rows: &[(i64 /*circulating*/, Fx /*issuer's coin credibility*/)]) -> Fx;   // credibility_math.rs; weighted average, capped at Fx::ONE; Fx::ONE when no coins circulate
pub fn update_rates(state: &mut CurrencyState, trust: &[Fx]);          // effective index = price_index / trust; rate = average(effective) / effective
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn quality_is_the_weighted_value()          { /* (600, 1.0), (400, 0.72) → 0.888 */ }
#[test] fn empty_circulation_has_quality_one()
#[test] fn premium_never_under_one()                { /* value 0.72, quality 0.888 → 1.0; value 1.0, quality 0.9 → 1.111 */ }
#[test] fn standard_starts_at_the_lowest_numbered_nation()
#[test] fn standard_needs_a_minimum_share()         // a row with value 1.1 and 4% of circulating coins is not chosen
#[test] fn standard_changes_only_past_the_margin()  // rival value higher by 40‰: no change; by 60‰: change and event
#[test] fn trust_is_the_weighted_credibility()     { /* (600, 1.0), (400, 0.5) → 0.8; (100, 1.1) → 1.0 */ }
#[test] fn lost_trust_weakens_the_exchange_rate()   // two continents, price index 1.0 both, trust 1.0 and 0.8 → rates 1.125 and 0.9
#[test] fn fineness_alone_does_not_move_the_rate()  // a row at fineness 900 whose issuer has coin credibility 1.0, same coin count: rates unchanged
#[test] fn full_trust_leaves_rates_as_before()      // trust 1.0 everywhere: rates equal the pre-4c formula
#[test] fn nationless_continent_has_quality_one()
#[test] fn standard_and_quality_hold_for_the_year() // a mid-year change of a row's hoarded count does not move them
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report. Commit.

### Task 2A: Emergency spending

**Goal:** Create real fiscal need, so that debasement has a cause: wars and disasters whose bills the state must pay. Done when an emergency starts by chance and lasts its years, and each year's bill is paid from excess, then from bonds, then from the wallet, with the rest dropped and recorded.

Spec: X1–X6.

**Files:**
- Create: `economy/emergency.rs`
- Modify: `economy/coinage_system.rs` (the yearly draw), `agents/credit_system.rs` (the sale), `agents/state_spending.rs` (order), system registration, config files, `tests/common/credibility.rs`
- Test: `tests/credibility_emergency.rs`

**Interfaces:**
- Produces:

```rust
// emergency.rs
pub const EMERGENCY_STREAM: &str = "economy.emergency";
pub fn weekly_bill(target: i64, cost: Fx) -> i64;                              // target × cost / 52, rounded down
pub fn split_bill(bill: i64, excess: i64, room: i64, wallet: i64) -> (i64, i64, i64, i64);
//   (from excess, from bonds, from the wallet under target, dropped); excess and room are taken as max(_, 0);
//   from wallet <= wallet − from excess; the four parts sum to bill
pub fn draw_emergencies(world: &mut WorldState, config: &SimulationConfig, year: i32);   // X1, at the new year before credibility; publishes EmergencyStarted
pub fn pay_emergency_bills(...);                                               // X2–X4, weekly, before ordinary state spending; publishes EmergencyEnded when weeks_left reaches 0
pub struct EmergencyStarted { pub nation: i32, pub kind: u8, pub year: i32 }
pub struct EmergencyEnded { pub nation: i32, pub kind: u8, pub year: i32 }
// tests/common/credibility.rs
pub fn start_emergency(sim: &mut Simulation, nation: usize, weeks: i32);       // test set-up: sets kind 1 and weeks_left
```

- The bond part is raised by the call `sell_state_bonds` uses (`raise` into `BankReserve(nation)`); what the offer does not raise falls to the wallet part. When sales are blocked (credit crunch, `state_behind`) room counts as 0. All three paid parts leave by `transfer_to_nation_town_wages`.
- Statistics per nation: bill paid from excess, from bonds, from the wallet, and dropped (cumulative).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn bill_examples()               { assert_eq!(weekly_bill(52_000, Fx::from_permille(300)), 300); }
#[test] fn split_examples() {
    assert_eq!(split_bill(300, 500, 0, 900), (300, 0, 0, 0));
    assert_eq!(split_bill(300, 100, 500, 900), (100, 200, 0, 0));
    assert_eq!(split_bill(300, 100, 50, 900), (100, 50, 150, 0));
    assert_eq!(split_bill(300, -40, 0, 120), (0, 0, 120, 180));
    assert_eq!(split_bill(300, 0, 0, 0), (0, 0, 0, 300));
}
#[test] fn rich_nation_pays_from_excess_and_sells_no_bond()
#[test] fn bonds_are_sold_before_the_wallet_goes_under_target()
#[test] fn blocked_sale_sends_the_bill_to_the_wallet()        // state_behind set: bonds part 0
#[test] fn bill_reaches_the_towns_and_conserves_coins()       // towns' wage cash rises by what was paid; assert_conserved
#[test] fn emergency_ends_after_its_weeks_and_publishes_both_events()
#[test] fn no_second_emergency_while_one_lasts()
#[test] fn draws_use_their_own_stream()                       // same seed, emergency.chance 0 vs 50: every other stream's draws identical for the first year
#[test] fn sound_nation_survives_an_emergency_without_debasing()   // full wallet, no debt, 3 years: fineness stays 1000 (uses Task 3 once built; until then asserts deficit_years == 0)
#[test] fn poor_nation_reaches_deficit_years_and_full_debt()  // start_emergency with an empty wallet: after 2 years deficit_years == 2 and its state debt is higher than at the start
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report (with how often an emergency starts in 30 years on seeds 1, 2, 3). Commit.

### Task 3: Debasement and reminting

**Goal:** Let a state in fiscal trouble lower its coin's fineness for extra pieces, at a lasting cost to its coin credibility. Done when a debasement happens only under the conditions of D1 and never below the floor, a share of the old coin is reminted each year into the wallet, and the supply identity holds after every step.

Spec: D0–D8.

**Files:**
- Create: `economy/debasement.rs`
- Modify: `economy/coinage_system.rs`, `economy/coinage.rs`, `economy/credibility_math.rs`, `tests/common/credibility.rs`
- Test: `tests/credibility_debasement.rs`

**Interfaces:**
- Produces:

```rust
// credibility_math.rs
pub fn should_debase(deficit_years: i32, debt_ratio: Fx, limit_is_zero: bool, last_year_deep: bool, need_years: i32) -> bool;
//   deficit_years >= need_years && (debt_ratio >= 0.9 || (limit_is_zero && last_year_deep))
pub fn extra_pieces(coins: i64, old_fineness: i32, new_fineness: i32) -> i64;   // coins × old / new − coins, rounded down
pub fn metal_value_for(share: i64, fineness: i32, standard: i32) -> i64;        // share × fineness / standard, rounded up
// debasement.rs
pub fn decide(world: &mut WorldState, config: &SimulationConfig, year: i32);    // D1, D7; sets bonus to 0 (V4)
pub fn remint(world: &mut WorldState, config: &SimulationConfig, year: i32);    // D3, D6
pub struct Debased { pub nation: i32, pub old_fineness: i32, pub new_fineness: i32, pub year: i32 }
// tests/common/credibility.rs
pub fn assert_supply_accounts(sim: &Simulation, what: &str);  // D4: supply == start + standard_minted + extra_pieces, per continent
pub fn press_nation(sim: &mut Simulation, nation: usize);     // test set-up: empties the wallet and calls start_emergency (Task 2A) for 3 years
```

- `CoinageSystem` runs the yearly steps in the order of D0. 4b's minting adds to `standard_minted`; a nation below standard fineness spends metal worth `metal_value_for(share, fineness, standard)` for its share (D2). 4b's `assert_on_or_under_path` is replaced in the long tests by `assert_supply_accounts` plus "standard minting only into room".

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn extra_pieces_examples()          { assert_eq!(extra_pieces(1000, 1000, 900), 111); assert_eq!(extra_pieces(1000, 900, 800), 125); assert_eq!(extra_pieces(5, 1000, 900), 0); }
#[test] fn debased_share_uses_less_metal()  { assert_eq!(metal_value_for(100, 900, 1000), 90); assert_eq!(metal_value_for(7, 900, 1000), 7); }
#[test] fn debase_rule_examples()           // (2, 0.9, false, false, 2) → true; (1, 1.0, ..) → false; (2, 0.89, false, true, 2) → false; (2, 0, true, true, 2) → true; (2, 0, true, false, 2) → false
#[test] fn pressed_nation_debases_one_step()                 // press_nation, 2 years: fineness 1000 → 900, Debased published once
#[test] fn sound_nation_never_debases()                      // 30 years, no pressing: every fineness stays 1000 (seed 1; if the seed debases unaided, report it and use a wallet top-up in set-up)
#[test] fn no_debasement_below_the_floor()                   // pressed for 20 years: fineness stops at 400
#[test] fn remint_pays_the_extra_into_the_wallet()           // own row 10_000 circulating at 1000, fineness 900: 2_000 called in, wallet +222, new row +2_222, old row −2_000
#[test] fn remint_skips_hoarded_coins()                      // same row, all hoarded: 0 called, wallet unchanged
#[test] fn remint_leaves_other_nations_rows_alone()
#[test] fn supply_passes_the_path_only_by_extra_pieces()     // 10 years with one pressed nation: assert_supply_accounts every year
#[test] fn nobody_mints_standard_coin_over_the_path()        // while supply > target: standard_minted unchanged, every nation's bullion grows by what it mined
#[test] fn debasement_drops_the_bonus_and_then_the_base()    // bonus 0.1, base 1.0, one step to 900: bonus 0 at once; base 0.9 at the next new year; fiscal credit untouched by the step itself
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report (with `coinage_report` on a pressed-nation script). Commit.

### Task 4: Hoarding

**Goal:** Let households and the player keep good coin out of circulation when money turns bad, and make that a trade with a price. Done when hoards sit in their own accounts (counted in coin conservation, left out of the money total), households hoard before they save, and the player buys and sells at the trade bank at the year's premium with the fee and the risk mark-up.

Spec: H1–H6. May split: households (Codex) and the player's commands (Claude); `economy/hoards.rs` belongs to the integrator.

**Files:**
- Create: `economy/hoards.rs`, `commands/hoard.rs`
- Modify: `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs`, `economy/coinage.rs`, `economy/coinage_system.rs`, `agents/finance_system.rs`, `agents/ledger.rs` (conservation total), `commands/player_command.rs`, `tests/common/credibility.rs`
- Test: `tests/credibility_hoards.rs`

**Interfaces:**
- Produces:

```rust
// hoards.rs
pub fn idle_money(world: &WorldState, config: &SimulationConfig, node: i32) -> i64;      // (households' cash − bond_keep_weeks × desired).max(0)
pub fn household_hoarding(world: &mut WorldState, config: &SimulationConfig);            // H2–H4, weekly, before the households' time-deposit and fund placing of 4a
pub fn hoard_in(world: &mut WorldState, from: Account, to: Account, continent: i32, row: (i32, i32), coins: i64) -> i64;  // journal transfer + ledger_hoarded += ; capped by the row's circulating coins
pub fn hoard_out(world: &mut WorldState, from: Account, to: Account, continent: i32, row: (i32, i32), coins: i64) -> i64;
pub struct PlayerHoards { continent: Vec<i32>, issuer: Vec<i32>, fineness: Vec<i32>, coins: Vec<i64> }   // "economy.player_hoards", version 1
pub struct HouseholdHoards { node: Vec<i32>, issuer: Vec<i32>, fineness: Vec<i32>, coins: Vec<i64> }     // "economy.household_hoards", version 1
// commands
PlayerCommand::BuyHoard { bank: i32, coins: i64 }                                   // the continent's standard coin
PlayerCommand::SellHoard { bank: i32, issuer: i32, fineness: i32, coins: i64 }
// tests/common/credibility.rs
pub fn assert_hoard_identity(sim: &Simulation, what: &str);   // H1a: per continent Σ ledger_hoarded == Σ hoard account balances == Σ holdings
```

- `BuyHoard` at a trade-bank branch on the player's node: price = coins × premium × (1 + risk mark-up when `risk_markup[continent]` is set), both fixed for the year; fee = price × fee permille; refused whole when the row's circulating coins < coins, when coins > `hoard.bank_share_permille` of the bank's free capital less what it sold this week, or when the player cannot pay. Transfers: `Player → Group(bank)` price + fee; then `hoard_in(Group(bank) → PlayerHoard)`.
- `SellHoard`: refused whole when the bank's free capital < payout. Transfers: `hoard_out(PlayerHoard → Group(bank))`; then `Group(bank) → Player` coins × premium − fee.
- `MoneyTotals::recompute` skips both hoard accounts; `continent_money` (conservation) counts them.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn households_hoard_when_quality_is_low()          // idle 1000, quality 0.9, 500‰ → 50 moved to HouseholdHoard(node)
#[test] fn hoarding_runs_before_deposits_and_funds()       // same week: time-deposit and fund placing see idle money less the hoarded part
#[test] fn hoarding_lowers_new_lending_money()             // quality 0.8 vs 1.0, one year: term-bucket inflow from households is lower
#[test] fn no_hoarding_at_full_quality()
#[test] fn best_rows_are_hoarded_first()
#[test] fn hoard_never_exceeds_a_rows_circulating_coins()
#[test] fn short_households_take_coins_back()              // cash under the keep level by 30, hoard 50 → 30 returns, lowest-value row first
#[test] fn hoards_empty_within_two_years_of_recovery()
#[test] fn hoards_are_conserved_but_not_published()        // assert_conserved; published money total falls by the hoarded amount
#[test] fn hoard_identity_holds_every_turn()               // 10 years with a pressed nation
#[test] fn player_buys_standard_coin_at_the_premium()      // premium 1.111, 900 coins, fee 10‰: pays 999 + 9; PlayerHoard +900, row hoarded +900
#[test] fn near_debasement_adds_the_risk_markup()          // a nation with a deficit year, debt ratio 0.8, fineness 1000: buy price × 1.1, sell price unchanged
#[test] fn no_markup_when_nobody_can_debase()              // the only pressed nation is at the lowest fineness: no mark-up
#[test] fn buy_and_sell_in_one_year_loses_two_fees()
#[test] fn hoard_keeps_value_through_a_debasement()        // bought at premium 1.0; after a debasement the sale pays more than was paid
#[test] fn refused_trade_moves_nothing()                   // bank capital 0: SellHoard → Err, PlayerHoard and ledger unchanged
#[test] fn bank_sells_at_most_its_weekly_share()
#[test] fn hoard_trade_never_touches_the_guarantee_reserve()
#[test] fn player_without_a_company_may_hoard()
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report. Commit.

### Task 5: Recoinage

**Goal:** Give a state a way back: it restores its coin by buying in the bad pieces at its own cost. Done when a recoinage starts only after sound years with enough cover, exchanges the recoined rows one for one (hoards included), and ends with coin credibility at the restored level.

Spec: R1–R7, H7.

**Files:**
- Create: `economy/recoinage.rs`
- Modify: `economy/coinage_system.rs`, `economy/credibility_math.rs`, `economy/hoards.rs`
- Test: `tests/credibility_recoinage.rs`

**Interfaces:**
- Produces:

```rust
// credibility_math.rs
pub fn metal_needed(coins: i64, fineness: i32, standard: i32) -> i64;          // coins × (standard − fineness) / standard, rounded up
pub fn coins_covered(metal_value: i64, fineness: i32, standard: i32) -> i64;   // metal_value × standard / (standard − fineness), rounded down
// recoinage.rs
pub fn recoin(world: &mut WorldState, config: &SimulationConfig, year: i32);   // R1–R6; third yearly step (D0)
pub struct RecoinageStarted { pub nation: i32, pub year: i32 }
pub struct RecoinageCompleted { pub nation: i32, pub year: i32 }
```

- Metal is taken from bullion by 4b's `metal_for` and added to the nation's `minted_*` counters, so 4b's metal identity holds. Coins move from the debased row to the nation's standard row, hoarded coins and the matching holdings included (H7). `standard_minted` and `extra_pieces` do not change.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn metal_examples()                         { assert_eq!(metal_needed(1000, 900, 1000), 100); assert_eq!(metal_needed(7, 900, 1000), 1); assert_eq!(coins_covered(100, 900, 1000), 1000); assert_eq!(coins_covered(99, 900, 1000), 990); }
#[test] fn recoinage_waits_for_two_sound_years()
#[test] fn recoinage_waits_for_a_quarter_of_the_metal()
#[test] fn fineness_returns_to_standard_at_the_start()
#[test] fn lowest_fineness_is_recoined_first()
#[test] fn recoinage_changes_no_wallet_and_no_supply()       // every account balance and coin_supply equal before and after the step
#[test] fn metal_identity_holds_through_a_recoinage()         // 4b assert_metal_identity
#[test] fn short_bullion_spreads_the_recoinage_over_years()
#[test] fn completion_restores_coin_credibility_to_seven_tenths()  // base 0.4 → 0.7; base 0.8 stays; clean_years 0
#[test] fn deficit_pauses_the_recoinage()
#[test] fn players_hoard_follows_the_recoinage()              // holding of (nation, 900) becomes (nation, 1000), same count, and sells
#[test] fn pressed_then_sound_nation_goes_full_circle()       // script of spec section 7: Debased → wallet gain → base falls → households hoard → StandardCoinChanged → RecoinageStarted → RecoinageCompleted, in this order
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report. Commit.

### Task 6: Newspapers, statistics and views

**Goal:** Tell the player what is happening to money: news in the month it happens and figures for the screens. Done when each money event makes one article of its own kind that names the nation, and one view carries every figure the money card and the hoard counter show.

Spec: N1, N2, 6.

**Files:**
- Create: `views/credibility.rs`
- Modify: `stats/news.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts`, `views.rs`, `economy/credibility.rs`, `stats/publications.rs`, `examples/coinage_report.rs`
- Test: `tests/credibility_news.rs`, `tests/credibility_views.rs`, extend `tests/serde_roundtrip.rs`

**Interfaces:**
- Produces:
  - `ArticleKind::Debasement`, `RecoinageStarted`, `RecoinageCompleted`, `StandardCoinChanged`, `EmergencyStarted`, `EmergencyEnded`, appended after the existing kinds so saved numbers keep their meaning. Sentiment: negative, positive, positive, neutral, negative, positive. `Article` gains `nation: Option<i32>`; the six kinds set it (the issuer for a standard change), other kinds leave it `None`.
  - The view the money card and the hoard counter read. Figures are those of spec section 6; `Fx` for ratios.

```rust
// views/credibility.rs
pub struct CredibilityView {
    pub nations: Vec<NationCredibility>,
    pub continents: Vec<ContinentMoney>,
    pub player_hoards: Vec<HoardRow>,
    pub hoard_fee_permille: i32,
    pub risk_permille: i32,              // the size of the mark-up where `risk_markup` is true
}
pub struct NationCredibility {
    pub nation: i32, pub continent: i32,
    pub coin: Fx, pub coin_target: Fx,   // coin credibility (base + bonus) and its target
    pub bonus: Fx,
    pub fiscal: Fx, pub fiscal_score: Fx,
    pub bond_spread: Fx,
    pub fineness: i32,
    pub deficit_years: i32, pub clean_years: i32,
    pub debased_this_year: bool,
    pub recoining: bool,
    pub emergency_kind: u8,              // 0 none, 1 war, 2 disaster
    pub emergency_year: i32,             // 1 in its first year; 0 when there is none
    pub bill_from_excess: i64, pub bill_from_bonds: i64, pub bill_from_wallet: i64, pub bill_dropped: i64,   // the last year's emergency bill by source (X3–X6)
    pub remint_gain: i64, pub recoin_metal: i64,   // cumulative
}
pub struct ContinentMoney {
    pub continent: i32,
    pub standard_issuer: i32, pub standard_fineness: i32,
    pub standard_premium: Fx,            // the standard row's premium of the year (H5)
    pub quality: Fx, pub trust: Fx,
    pub risk_markup: bool,
    pub rows: Vec<MoneyRow>,
    pub over_path: i64,                  // supply − path target, 0 when on or under the path
}
pub struct MoneyRow { pub issuer: i32, pub fineness: i32, pub circulating: i64, pub hoarded: i64, pub premium: Fx }
pub struct HoardRow { pub continent: i32, pub issuer: i32, pub fineness: i32, pub coins: i64, pub premium: Fx, pub value: i64 }   // value = what a sale pays this year before the fee
pub fn credibility(ctx: ViewContext) -> CredibilityView;   // the context type the other views take
```

  - `Credibility` gains what the view needs and the state lacks: `debased_this_year: Vec<u8>` and the four bill parts of the last year, per nation; the section version stays 1 because 4c creates it.
  - Published each year: the per-nation and per-continent figures of spec section 6.
  - `coinage_report` fills its Task 0 zero columns: coin credibility, fiscal credit, fineness, extra pieces, hoards, standard coin, quality.

- [ ] **Step 1:** Failing tests: `each_money_event_makes_one_article_of_its_kind`, `article_names_the_nation`, `old_article_kinds_keep_their_numbers`, `view_matches_the_state`, `hoard_value_uses_the_years_premium`, `emergency_year_counts_from_one`, `over_path_is_zero_on_or_under_the_path`, `view_round_trips_through_serde`.
- [ ] **Step 2–4:** Fail, implement, gates including the web type check (`npm run typecheck` in `web/`), report. Commit.

Web screens are not in this plan; they go into the UI plan shared with 4a and 4b.

### Task 7: Measurement, tuning, fixtures, documents

**Goal:** Prove that 4c holds over long runs, show that a sound nation is not punished and a pressed one is, and give the user the numbers the 23 [Draft] values need. Done when the long test and the scripted case pass, the measurement report is with the user, approved values are applied, fixtures are re-recorded and the documents are updated.

Spec: 7.

**Files:**
- Modify: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, fixtures under `engine/fixtures`
- Create: `.superpowers/sdd/plan4c/measurement.md` (+ `.ko.md` for the user), `engine/fes-sim/tests/credibility_long.rs`

- [ ] **Step 1:** `tests/credibility_long.rs`: 30 years, seeds 1, 2, 3; every turn `assert_conserved`, 4b's `assert_ledger_matches_supply`, `assert_hoard_identity`; every new year `assert_supply_accounts` and 4b's `assert_metal_identity`. It must pass before the rest of this task.
- [ ] **Step 2:** Run `coinage_report` and 4a's `finance_report` on the three seeds, unscripted. Write `measurement.md` beside the Task 0 baseline: emergencies, debasements and recoinages per seed and nation, and emergencies that ended without a debasement; the fall in households' time-deposit and fund placing while they hoard; inflation, quality and exchange rates around each; years a continent's standard minting stood still; households' hoards; trade banks' gain or loss on hoard trades; state bond spreads paid. Observations, not pass marks.
- [ ] **Step 3: User gate.** The Planner takes the measurement to the user with any proposed change of a [Draft] value or of `credit.state_debt_permille`. Apply only what the user approves; re-run Steps 1 and 2 after a change.
- [ ] **Step 4:** Re-record fixtures (`fes-golden record`); list every file and the reason.
- [ ] **Step 5:** Write the new decision for 4c (DEC number after 4b's) with [Draft] on every value; note in it that 4b's "never over the path" now holds for standard minting only; update the system document, the data formats (new sections, two account kinds, six article kinds, twenty-three keys) and the CHANGELOG.
- [ ] **Step 6:** Full gates of agent rules section 4, bench, Copilot's pre-push gate. The Planner writes `.superpowers/sdd/plan4c/review.md` against the spec. Plan 4 is then complete: the Planner raises the Plan 2 baseline list (6 tests, 81 Clippy errors) with the user.
- [ ] **Step 7:** Commit. Push only with the user's yes.
