# Formula Checks Stage 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A command `fes-forecast check --data <dir>` that reads the data files, refuses production chains that cannot be sustained, and reports cost prices and the game's own price and money formulas.

**Architecture:** A new workspace crate `engine/fes-forecast` (library plus binary) that depends on `fes-data` and `fes-core` only. Pure `f64` functions per formula, one module each. A thin command line on top prints a report and writes a CSV. CI and the pre-commit hook call the command.

**Tech Stack:** Rust (workspace toolchain), no new external dependencies.

**Spec:** `Docs/superpowers/specs/2026-12-12-formula-checks-design.md` (Korean: `.ko.md`). Stage 2 of the spec is not in this plan.

Korean version of this plan: `2026-12-12-formula-checks-stage1.ko.md`.

## Global Constraints

- Do not add `fes-sim`, `fes-save`, `fes-golden` or `fes-wasm` as a dependency. Do not edit any file under `engine/fes-sim`. Plan 3 is rewriting it.
- No file under `engine/fes-forecast` may be linked from `fes-sim` or `fes-wasm`.
- `f64` is allowed in this crate only.
- Workspace lints apply (`cognitive_complexity`, `too_many_lines`, `excessive_nesting` are denied). `bash scripts/check_file_length.sh` must pass.
- Exit codes of `check`: 0 = viable (warnings allowed), 1 = a chain is not viable (L1), 2 = bad arguments or unreadable data.
- Golden hashes are not a gate. This plan changes no simulation result. Do not re-record fixtures.
- Commit by path only, because other agents share the checkout: `git commit -m "<message>" -- <paths>`.
- All commands below run from `engine/`.

## Review Focus

1. A recipe whose outputs sum to zero quantity: the tool reports the recipe by key and exits 2. It does not divide by zero. (Task 1)
2. A good that no recipe produces (raw goods, home output): it is a primary input with a zero column, not an error. (Task 1)
3. A chain that is not viable: L2 and L3 are skipped with one line saying why. The tool does not print negative or infinite prices. (Task 3)
4. `baseline money` of zero or a mint rate outside 0..1: `mint_path` returns an error, and the report prints it as a warning. (Task 4)
5. A data directory that lacks a file or an era: one line naming the file, exit 2, no panic. (Task 5)

---

### Task 1: Crate and technology matrix

**Files:**
- Modify: `engine/Cargo.toml` (add `"fes-forecast"` to `members`)
- Create: `engine/fes-forecast/Cargo.toml`, `engine/fes-forecast/src/lib.rs`, `engine/fes-forecast/src/technology.rs`
- Test: `engine/fes-forecast/tests/technology.rs`

**Interfaces:**
- Consumes: `fes_data::database::GameDatabase` (`goods`, `recipes`, `facilities`, `config.facility_upkeep`), `fes_data::defs::{RecipeDef, RecipeLine}`, `fes_core::GoodId::base_index()`.
- Produces:

```rust
pub struct Activity {
    pub key: String,
    pub inputs: Vec<(usize, f64)>,   // (base good index, weekly quantity)
    pub outputs: Vec<(usize, f64)>,
    pub upkeep: f64,                 // weekly coins at level 1
}
pub struct Technology {
    pub goods: Vec<String>,          // base good keys, by base index
    pub base_price: Vec<f64>,        // mid-grade price
    pub activities: Vec<Activity>,
}
pub struct Coefficients {
    pub a: Vec<Vec<f64>>,            // a[i][j] = units of good i per unit of good j
    pub upkeep: Vec<f64>,            // coins per unit of good j
    pub chosen: Vec<Option<usize>>,  // activity index used for good j; None = primary
    pub left_out: Vec<usize>,        // activity indexes not chosen for any good
}
pub enum ForecastError { ZeroOutput(String), Data(String), Domain(String) }
impl Technology {
    pub fn from_database(db: &GameDatabase, with_aid: bool) -> Result<Technology, ForecastError>;
    pub fn coefficients(&self) -> Coefficients;
}
```

Rules the signatures do not fix:
- Goods are collapsed to base goods (`GoodId::base_index`). Quantities of different grades of one base good add up.
- With `with_aid` true, a recipe's `aids` lines count as inputs.
- Only recipes that a facility of the loaded era points to (`FacilityDef::recipe`) become activities. `upkeep` is `config.facility_upkeep[tier as usize]`.
- Joint products: an activity's inputs and upkeep are split among its outputs by output value share (quantity times base price).
- A good with several activities uses the one with the lowest input cost per unit at base prices. The others go to `left_out`.

- [ ] **Step 1: Write the failing tests**

```rust
fn two_goods() -> Technology {
    // wheat: primary. bread: 2 wheat -> 4 bread, upkeep 8.
    Technology {
        goods: vec!["wheat".into(), "bread".into()],
        base_price: vec![10.0, 12.0],
        activities: vec![Activity { key: "bakery".into(), inputs: vec![(0, 2.0)], outputs: vec![(1, 4.0)], upkeep: 8.0 }],
    }
}
#[test]
fn coefficient_is_input_per_unit_of_output() {
    let c = two_goods().coefficients();
    assert_eq!(c.a[0][1], 0.5);
    assert_eq!(c.upkeep[1], 2.0);
    assert_eq!(c.chosen, vec![None, Some(0)]);
}
#[test]
fn cheaper_activity_wins_and_the_other_is_left_out() {
    let mut t = two_goods();
    t.activities.push(Activity { key: "mill_bakery".into(), inputs: vec![(0, 1.0)], outputs: vec![(1, 4.0)], upkeep: 8.0 });
    let c = t.coefficients();
    assert_eq!(c.a[0][1], 0.25);
    assert_eq!(c.left_out, vec![0]);
}
#[test]
fn joint_outputs_share_inputs_by_value() {
    // 6 wheat -> 2 bread (value 24) + 1 wheat-bran good priced 8 (value 8): shares 0.75 / 0.25
    let mut t = two_goods();
    t.goods.push("bran".into());
    t.base_price.push(8.0);
    t.activities[0] = Activity { key: "bakery".into(), inputs: vec![(0, 6.0)], outputs: vec![(1, 2.0), (2, 1.0)], upkeep: 0.0 };
    let c = t.coefficients();
    assert_eq!(c.a[0][1], 2.25); // 6 * 0.75 / 2
    assert_eq!(c.a[0][2], 1.5);  // 6 * 0.25 / 1
}
#[test]
fn free_data_loads_for_every_era() {
    for era in 1..=4u8 {
        let source = fes_data::FileDataSource::new(fes_core::testing::free_data_dir());
        let db = fes_data::database::GameDatabase::load_at_era(&source, era).unwrap();
        let t = Technology::from_database(&db, true).unwrap();
        assert_eq!(t.goods.len(), db.base_good_count());
        assert!(!t.activities.is_empty());
    }
}
```

Add a fifth test `zero_output_is_an_error_naming_the_recipe`: an in-memory `GameDatabase` is heavy to build, so test the private helper that converts one `RecipeDef` into an `Activity` with an empty `outputs` list and assert `Err(ForecastError::ZeroOutput(key))` with the recipe's key.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p fes-forecast --test technology`
Expected: does not compile (`fes_forecast` not found).

- [ ] **Step 3: Create the crate and implement `technology.rs`**

`Cargo.toml`: package `fes-forecast`, workspace edition, version, publish and lints. Dependencies `fes-data` and `fes-core` by path. Dev-dependency `fes-core` with feature `testing`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p fes-forecast --test technology`
Expected: 5 passed.

- [ ] **Step 5: Commit**

```bash
git add engine/fes-forecast engine/Cargo.toml engine/Cargo.lock
git commit -m "Forecast: crate and technology matrix from recipes" -- engine/fes-forecast engine/Cargo.toml engine/Cargo.lock
```

---

### Task 2: L1 chain viability

**Files:**
- Create: `engine/fes-forecast/src/viability.rs`
- Modify: `engine/fes-forecast/src/lib.rs`
- Test: `engine/fes-forecast/tests/viability.rs`

**Interfaces:**
- Consumes: `Coefficients` (Task 1).
- Produces:

```rust
pub struct Viability {
    pub radius: f64,          // spectral radius of A
    pub viable: bool,         // radius < 1.0 - 1e-9
    pub heaviest: Vec<usize>, // up to 5 good indexes with the largest weight in the dominant vector
}
pub fn viability(a: &[Vec<f64>]) -> Viability;
```

Algorithm (the tests do not fix it): power iteration on `A + I` from the all-ones vector, at most 10,000 steps, stop when the estimate changes by less than `1e-12`. The radius of `A` is the result minus 1. The shift removes the oscillation of periodic matrices. An empty matrix has radius 0.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_chain_that_uses_less_than_it_makes_is_viable() {
    let v = viability(&[vec![0.0, 0.5], vec![0.5, 0.0]]);
    assert!((v.radius - 0.5).abs() < 1e-9);
    assert!(v.viable);
}
#[test]
fn a_loop_that_eats_more_than_it_makes_is_not() {
    let v = viability(&[vec![0.0, 2.0], vec![1.0, 0.0]]);
    assert!((v.radius - 2f64.sqrt()).abs() < 1e-9);
    assert!(!v.viable);
    assert_eq!(v.heaviest.len(), 2);
}
#[test]
fn a_chain_with_no_loop_has_radius_zero() {
    let v = viability(&[vec![0.0, 3.0], vec![0.0, 0.0]]);
    assert!(v.radius.abs() < 1e-6);
    assert!(v.viable);
}
#[test]
fn shipped_data_is_viable_in_every_era() {
    // free and fullscale, eras 1..=4, with_aid true: assert viable, print the radius.
}
```

If `shipped_data_is_viable_in_every_era` fails, do not change data. Stop and report the era, radius and `heaviest` goods to the planner.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p fes-forecast --test viability`
Expected: does not compile (`viability` not found).

- [ ] **Step 3: Implement `viability`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p fes-forecast --test viability`
Expected: 4 passed.

- [ ] **Step 5: Commit**

```bash
git add engine/fes-forecast
git commit -m "Forecast: chain viability by spectral radius" -- engine/fes-forecast
```

---

### Task 3: L2 cost price and L3 demand shock

**Files:**
- Create: `engine/fes-forecast/src/leontief.rs`
- Modify: `engine/fes-forecast/src/lib.rs`
- Test: `engine/fes-forecast/tests/leontief.rs`

**Interfaces:**
- Consumes: `Coefficients`, `ForecastError` (Task 1).
- Produces:

```rust
/// Solves (I - A) x = f. Err(Domain) when the chain is not viable or the system is singular.
pub fn gross_output(a: &[Vec<f64>], final_demand: &[f64]) -> Result<Vec<f64>, ForecastError>;
/// Solves (I - A^T) p = value_added. Primary goods (chosen None) keep their base price as value added.
pub fn cost_price(c: &Coefficients, base_price: &[f64]) -> Result<Vec<f64>, ForecastError>;
pub struct Margin { pub good: usize, pub cost: f64, pub base_price: f64, pub margin_pct: f64 }
pub fn margins(cost: &[f64], base_price: &[f64]) -> Vec<Margin>; // margin_pct = (base - cost) / base * 100
/// Coins of gross turnover per coin of final consumption, at base prices.
pub fn turnover_multiplier(a: &[Vec<f64>], final_demand: &[f64], base_price: &[f64]) -> Result<f64, ForecastError>;
```

Solver: Gaussian elimination with partial pivoting on a dense copy (98 goods). A pivot below `1e-12` is `Domain("singular")`. Call `viability` first and return `Domain("chain not viable")` when it fails.

- [ ] **Step 1: Write the failing tests**

```rust
// wheat (primary, price 10) -> bread: a[0][1] = 0.5, upkeep[1] = 2
#[test]
fn bread_costs_its_wheat_plus_upkeep() {
    let p = cost_price(&coeffs(), &[10.0, 12.0]).unwrap();
    assert!((p[0] - 10.0).abs() < 1e-9);
    assert!((p[1] - 7.0).abs() < 1e-9); // 0.5 * 10 + 2
}
#[test]
fn margin_is_measured_against_base_price() {
    let m = margins(&[10.0, 7.0], &[10.0, 12.0]);
    assert!((m[1].margin_pct - 41.666_666_666).abs() < 1e-6);
}
#[test]
fn four_bread_need_two_wheat() {
    let x = gross_output(&coeffs().a, &[0.0, 4.0]).unwrap();
    assert!((x[0] - 2.0).abs() < 1e-9 && (x[1] - 4.0).abs() < 1e-9);
}
#[test]
fn turnover_counts_intermediate_sales() {
    // final demand 4 bread = 48 coins; gross = 2 wheat * 10 + 48 = 68
    let k = turnover_multiplier(&coeffs().a, &[0.0, 4.0], &[10.0, 12.0]).unwrap();
    assert!((k - 68.0 / 48.0).abs() < 1e-9);
}
#[test]
fn an_unviable_chain_gives_an_error_not_a_negative_price() {
    assert!(matches!(gross_output(&[vec![0.0, 2.0], vec![1.0, 0.0]], &[1.0, 1.0]), Err(ForecastError::Domain(_))));
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p fes-forecast --test leontief`
Expected: does not compile.

- [ ] **Step 3: Implement `leontief.rs`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p fes-forecast --test leontief`
Expected: 5 passed.

- [ ] **Step 5: Commit**

```bash
git add engine/fes-forecast
git commit -m "Forecast: Leontief cost price, gross output and turnover" -- engine/fes-forecast
```

---

### Task 4: F1 to F4, the game's own formulas

**Files:**
- Create: `engine/fes-forecast/src/price_rules.rs`, `engine/fes-forecast/src/money.rs`
- Modify: `engine/fes-forecast/src/lib.rs`
- Test: `engine/fes-forecast/tests/price_rules.rs`, `engine/fes-forecast/tests/money.rs`

**Interfaces:**
- Consumes: `fes_data::SimulationConfig` fields `price_adjust_rate`, `price_max_step`, `price_anchor_rate`, `stock_pressure`, `necessity_elasticity`, `necessity_choke`, `luxury_elasticity`, `mint_rate_per_year`, `initial_gold_reserve`, `initial_silver_reserve`, `initial_coin_supply`, `coins_per_gold_unit`, `coins_per_silver_unit` (all `Fx` or integers; `Fx` to `f64` is `raw() as f64 / 65536.0`).
- Produces:

```rust
pub struct PriceRules { pub adjust: f64, pub max_step: f64, pub anchor: f64, pub stock_pressure: f64 }
impl PriceRules { pub fn from_config(c: &SimulationConfig) -> PriceRules; }
pub struct Resting { pub ratio: f64, pub unmet_share: f64, pub runaway: bool }
/// F1 and F2 for constant-elasticity demand D(r) = d0 * r^(-elasticity), cut to zero at `choke`.
pub fn resting_price(rules: &PriceRules, d0: f64, supply: f64, elasticity: f64, choke: f64) -> Resting;
pub fn floor_ratio(rules: &PriceRules) -> f64;        // anchor / (anchor + max_step)
pub fn runaway_pressure(rules: &PriceRules) -> f64;   // anchor / adjust
/// The engine's price step in f64, for tests: returns the ratio after `turns` steps from ratio 1.
pub fn simulate_ratio(rules: &PriceRules, d0: f64, supply: f64, elasticity: f64, choke: f64, turns: usize) -> f64;

pub struct MintRules { pub baseline_money: f64, pub mintable_coins: f64, pub rate: f64 }
impl MintRules { pub fn from_config(c: &SimulationConfig) -> MintRules; }
pub fn mint_path(rules: &MintRules, years: usize) -> Result<Vec<f64>, ForecastError>; // index 0 = 1.0
pub fn price_level_ceiling(rules: &MintRules) -> f64; // 1 + mintable / baseline
```

Formulas are in spec sections 5.3 to 5.6. Rules the spec leaves to this plan:
- `resting_price` with `d0 > supply`: bisection on `r` in `[1, choke]` of `r * (anchor - clamp(adjust * pi(r), ±max_step)) - anchor`. No root in that range means `runaway: true` and `ratio: choke`. `unmet_share = (D(ratio) - supply) / D(ratio)`.
- `resting_price` with `d0 <= supply`: `ratio = max((d0 / supply)^(1 / elasticity), floor_ratio)`, `unmet_share = 0`.
- `simulate_ratio` copies `step` in `engine/fes-sim/src/economy/pricing/reprice.rs` (read it, do not import it): pressure with stock, clamped step, anchor pull, stock carried over. Leave out integer rounding and the one-coin minimum pull.
- `mint_path` returns `Err(Domain)` when `baseline_money <= 0` or `rate` is outside `0.0..=1.0`.
- F4 in stage 1 is `turnover_multiplier` (Task 3). `V_required` needs population and is stage 2.

- [ ] **Step 1: Write the failing tests**

```rust
const DEFAULT: PriceRules = PriceRules { adjust: 0.25, max_step: 0.15, anchor: 0.02, stock_pressure: 0.25 };
#[test]
fn thresholds_at_default_rules() {
    assert!((floor_ratio(&DEFAULT) - 0.117_647).abs() < 1e-6);
    assert!((runaway_pressure(&DEFAULT) - 0.08).abs() < 1e-12);
}
#[test]
fn shortage_rests_above_the_anchor_and_leaves_demand_unmet() {
    for (d0, want) in [(100.0, 1.0), (110.0, 1.0861), (150.0, 1.4296), (300.0, 2.7116)] {
        let r = resting_price(&DEFAULT, d0, 100.0, 1.0, 5.0);
        assert!((r.ratio - want).abs() < 1e-4 && !r.runaway);
    }
    let r = resting_price(&DEFAULT, 150.0, 100.0, 1.0, 5.0);
    assert!((r.unmet_share - 0.0469).abs() < 1e-3);
}
#[test]
fn stiff_demand_runs_away_to_the_choke() {
    let r = resting_price(&DEFAULT, 300.0, 100.0, 0.3, 5.0);
    assert!(r.runaway && r.ratio == 5.0);
}
#[test]
fn glut_clears_or_stops_at_the_floor() {
    assert!((resting_price(&DEFAULT, 100.0, 105.0, 1.0, 5.0).ratio - 0.952_381).abs() < 1e-6);
    assert!((resting_price(&DEFAULT, 1.0, 1000.0, 1.0, 5.0).ratio - floor_ratio(&DEFAULT)).abs() < 1e-12);
}
#[test]
fn the_closed_form_matches_the_price_step() {
    for (d0, s) in [(110.0, 100.0), (150.0, 100.0), (300.0, 100.0), (100.0, 105.0)] {
        let want = resting_price(&DEFAULT, d0, s, 1.0, 5.0).ratio;
        assert!((simulate_ratio(&DEFAULT, d0, s, 1.0, 5.0, 4000) - want).abs() < 1e-3);
    }
}
```

```rust
#[test]
fn free_mode_mint_path() {
    let r = MintRules { baseline_money: 5e6, mintable_coins: 2e7, rate: 0.03 };
    let p = mint_path(&r, 30).unwrap();
    assert_eq!(p[0], 1.0);
    assert!((p[1] - 1.12).abs() < 1e-9);
    assert!((p[30] - 3.396).abs() < 1e-3);
    assert_eq!(price_level_ceiling(&r), 5.0);
}
#[test]
fn fullscale_mint_path() {
    let r = MintRules { baseline_money: 5e7, mintable_coins: 2e7, rate: 0.03 };
    assert!((mint_path(&r, 30).unwrap()[30] - 1.2396).abs() < 1e-3);
}
#[test]
fn bad_money_rules_are_errors() {
    assert!(mint_path(&MintRules { baseline_money: 0.0, mintable_coins: 1.0, rate: 0.03 }, 5).is_err());
    assert!(mint_path(&MintRules { baseline_money: 1.0, mintable_coins: 1.0, rate: 1.5 }, 5).is_err());
}
#[test]
fn rules_come_from_the_shipped_config() {
    // free data: MintRules::from_config gives baseline 5e6, mintable 2e7, rate 0.03 (each within 1e-3 relative);
    // PriceRules::from_config gives 0.25, 0.15, 0.02, 0.25 (each within 1e-4).
}
```

If `rules_come_from_the_shipped_config` finds other values, the data has changed since the spec. Update the constants in that test only and tell the planner.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p fes-forecast --test price_rules --test money`
Expected: does not compile.

- [ ] **Step 3: Implement `price_rules.rs` and `money.rs`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p fes-forecast`
Expected: all tests of Tasks 1 to 4 pass.

- [ ] **Step 5: Commit**

```bash
git add engine/fes-forecast
git commit -m "Forecast: resting prices, price floor and mint path" -- engine/fes-forecast
```

---

### Task 5: Command, report, CSV, CI and pre-commit hook

**Files:**
- Create: `engine/fes-forecast/src/main.rs`, `engine/fes-forecast/src/report.rs`
- Modify: `engine/fes-forecast/src/lib.rs`, `.github/workflows/engine.yml`, `Tools/pre-commit.sh`, `Docs/GDD/CHANGELOG.md`
- Test: `engine/fes-forecast/tests/check.rs`

**Interfaces:**
- Consumes: everything from Tasks 1 to 4.
- Produces:

```rust
pub struct CheckOptions { pub data: PathBuf, pub era: Option<u8>, pub csv: Option<PathBuf> }
pub struct CheckOutcome { pub text: String, pub csv: String, pub viable: bool, pub warnings: usize }
pub fn check(options: &CheckOptions) -> Result<CheckOutcome, ForecastError>;
```

Command line: `fes-forecast check --data <dir> [--era <1-4>] [--csv <file>]`. Without `--era` it checks every era the data has. `main` maps `Ok(viable)` to 0, `Ok(!viable)` to 1, `Err` and bad arguments to 2 with the message on stderr.

Report text, per era: one `ERROR` line per chain that is not viable (radius and the `heaviest` good keys), then `WARN` lines (goods whose cost exceeds base price, with cost, base price and margin; recipes left out), then a summary line `era N: radius R, G goods, W warnings`. After the eras, once: price floor, runaway pressure, a table of resting ratios for demand over supply of 0.5, 0.9, 1.1, 1.5, 2, 3 at the necessity and luxury elasticities, the price index at years 1, 5, 10, 30 with the ceiling, and the turnover multiplier with final demand `base_demand` per good.

CSV columns, fixed: `section,era,key,year,value_a,value_b,value_c,flag`.
- `section=margin`: key = good, value_a = cost, value_b = base price, value_c = margin percent, flag = `warn` or empty.
- `section=viability`: key = `chain`, value_a = radius, flag = `error` or empty.
- `section=price_index`: year = 0..=30, value_a = predicted index.
- `section=resting`: key = `necessity` or `luxury`, value_a = demand over supply, value_b = ratio, value_c = unmet share, flag = `runaway` or empty.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn free_and_fullscale_pass() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let out = check(&CheckOptions { data: dir, era: None, csv: None }).unwrap();
        assert!(out.viable);
        assert!(out.text.contains("era 4: radius"));
        assert!(out.csv.starts_with("section,era,key,year,value_a,value_b,value_c,flag\n"));
        assert!(out.csv.lines().filter(|l| l.starts_with("price_index,")).count() == 31);
    }
}
#[test]
fn a_missing_directory_is_an_error_naming_the_path() {
    let err = check(&CheckOptions { data: "no/such/dir".into(), era: None, csv: None }).err().unwrap();
    assert!(matches!(err, ForecastError::Data(m) if m.contains("no/such/dir")));
}
#[test]
fn an_era_the_data_lacks_is_an_error() {
    let err = check(&CheckOptions { data: free_data_dir(), era: Some(9), csv: None }).err().unwrap();
    assert!(matches!(err, ForecastError::Data(_)));
}
#[test]
fn an_unviable_chain_fails_the_check() {
    // Copy the free data directory to a temp directory, raise one input quantity of a recipe on a loop
    // (pick it from the report's dependency output) until the radius passes 1, run check:
    // viable == false, text contains "ERROR", and the L2 section says it was skipped.
}
```

If the shipped data has no loop at all (radius 0 in every era), write `an_unviable_chain_fails_the_check` by adding a recipe pair that feeds each other in the copied `recipes.csv` and `facilities.csv`.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p fes-forecast --test check`
Expected: does not compile.

- [ ] **Step 3: Implement `report.rs` and `main.rs`**

Follow the argument-parsing style of `engine/fes-golden/src/main.rs`.

- [ ] **Step 4: Run the tests and the command**

Run: `cargo test -p fes-forecast`
Expected: all pass.

Run: `cargo run -q -p fes-forecast -- check --data ../data/free --csv ../forecast_static.csv; echo $?`
Expected: a report ending in the money section, then `0`. Delete `../forecast_static.csv` afterwards. It is not committed.

- [ ] **Step 5: Wire CI and the hook**

`.github/workflows/engine.yml`, after the `check_file_length.sh` step:

```yaml
      - run: cargo run -p fes-forecast -- check --data ../data/free
      - run: cargo run -p fes-forecast -- check --data ../data/fullscale
```

`Tools/pre-commit.sh`, before the final exit:

```sh
# A data change must leave every production chain sustainable (formula checks, spec 5.7 L1).
if echo "$staged" | grep -qE '^data/'; then
    for d in free fullscale; do
        (cd engine && cargo run -q -p fes-forecast -- check --data "../data/$d" >/dev/null) \
            || refuse "data/$d: a production chain cannot be sustained; run: cargo run -p fes-forecast -- check --data ../data/$d"
    done
fi
```

Add one entry to `Docs/GDD/CHANGELOG.md` in the file's existing form: the `fes-forecast check` command, what blocks and what warns.

- [ ] **Step 6: Run the full gates**

Run: `cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test -p fes-forecast && bash scripts/check_file_length.sh`
Expected: no output from fmt and clippy, tests pass, file-length check passes.

- [ ] **Step 7: Commit**

```bash
git add engine/fes-forecast .github/workflows/engine.yml Tools/pre-commit.sh Docs/GDD/CHANGELOG.md
git commit -m "Forecast: check command, report, CSV, CI and pre-commit hook" -- engine/fes-forecast .github/workflows/engine.yml Tools/pre-commit.sh Docs/GDD/CHANGELOG.md
```

- [ ] **Step 8: Report to the planner**

Paste the full text report for `data/free` and `data/fullscale`. The planner checks spec section 7 against it (free-mode money growth of 12% in year 1, the floor of 11.8%, the list of goods that cost more than their base price).
