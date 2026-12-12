# Formula Checks Stage 2 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A command `fes-forecast compare` that sets the formulas' predictions beside what a simulation run measured, and a probe that measures it.

**Architecture:** Two parts joined by one CSV file. Part A (buildable now) adds `compare` to `fes-forecast`: it reads the data directory and an `actuals.csv`, and writes `forecast_vs_actual.csv`. Part B (after Plan 3 merges) adds one ignored test to `fes-sim` that runs the simulation and writes `actuals.csv`. `fes-forecast` still does not depend on `fes-sim`.

**Tech Stack:** Rust, no new external dependencies.

**Spec:** `Docs/superpowers/specs/2026-12-12-formula-checks-design.md`, section 6 "Stage 2" and sections 5.3 to 5.6.

Korean version of this plan: `2026-12-12-formula-checks-stage2.ko.md`.

## Global Constraints

- Part A: base branch `Semel-0421/formula-checks` (stage 1). Edit only `engine/fes-forecast/**` and `Docs/GDD/CHANGELOG.md`. No dependency on `fes-sim`.
- Part B: start only after Plan 3 is merged into `rust-port` and the Planner says so. Edit only `engine/fes-sim/tests/forecast_actuals.rs` and files under `engine/fes-sim/tests/common/`. No change to any file under `engine/fes-sim/src`.
- Seeds `623546`, `875438`, `73057`. Years 1 to 10 are measured. The Benchmark form reports years 2 to 10.
- `error_pct = (actual − predicted) / predicted × 100`. When `predicted` is 0 the CSV field is empty.
- Workspace lints and `bash scripts/check_file_length.sh` apply. Golden hashes are not a gate. Do not re-record fixtures.
- Commit by path only: `git commit -m "<message>" -- <paths>`. Do not push.
- Copilot CLI is refused by account policy. Do not call it. Before each commit run the task's tests and `git diff --cached --check`, confirm only permitted paths are staged, and put that in the report. The Planner reviews the commits.
- All commands run from `engine/`.

## The actuals file (contract between Part A and Part B)

Header, fixed: `seed,year,continent,metric,key,value`. One row per measurement. `key` is a base good key or empty. `value` is a decimal number.

| metric | key | value |
|---|---|---|
| `money_total` | | `CurrencyState.money_total` at the end of the year |
| `coin_supply` | | `CurrencyState.coin_supply` at the end of the year |
| `price_index` | | `CurrencyState.price_index` at the end of the year |
| `cash_turnover` | | coins paid in the year, all sectors (statistics office, yearly cash flows) |
| `final_consumption_base` | | household units bought in the year × base price |
| `wage_bill` | | wages paid by facilities in the year |
| `output_value` | | facility output of the year at local prices |
| `facilities` | | facilities alive at the start of the year |
| `bankruptcies` | | `FacilityBankrupt` events in the year |
| `price_ratio` | good | mean over the year and the continent's cells of price ÷ anchor, weighted by units traded |
| `min_ratio` | good | lowest price ÷ anchor of any cell and week |
| `demand_supply` | good | year's demand ÷ year's supply, both taken just before each price step |
| `unmet_share` | good | (demand − traded) ÷ demand over the year |

The anchor of a cell is `good_base_price × anchor_mul` as the pricing system computes it (price index and specialty multiplier included).

## Review Focus

1. An actuals file with a bad header, a missing field or a non-number: error naming the line number, exit 2. (Task A1)
2. A metric missing for some seed and year: that comparison row is left out and counted in a `skipped` line of the summary. No panic, no zero filled in. (Task A2)
3. `demand_supply` of 0 or `money_total` of 0: the row is skipped the same way. No division by zero, no `NaN` or `inf` in the CSV. (Task A2)
4. A good in the actuals that the data does not know: skipped and named once in the summary. (Task A2)
5. A probe run where a continent has no trade in a good for a whole year: the probe writes no row for it rather than a zero. (Task B1)

---

## Part A: `compare` (buildable now)

### Task A1: Read the actuals file

**Files:**
- Create: `engine/fes-forecast/src/actuals.rs`, `engine/fes-forecast/tests/fixtures/actuals_small.csv`
- Modify: `engine/fes-forecast/src/lib.rs`
- Test: `engine/fes-forecast/tests/actuals.rs`

**Interfaces:**
- Consumes: `ForecastError` (stage 1).
- Produces:

```rust
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot { pub seed: u64, pub year: u32, pub continent: u32 }
pub struct Actuals { /* private */ }
impl Actuals {
    pub fn parse(text: &str) -> Result<Actuals, ForecastError>;      // ForecastError::Data("actuals line N: ...")
    pub fn slots(&self) -> Vec<Slot>;                                 // sorted, unique
    pub fn value(&self, slot: &Slot, metric: &str) -> Option<f64>;    // key empty
    pub fn by_good(&self, slot: &Slot, metric: &str) -> Vec<(String, f64)>; // sorted by key
}
```

`actuals_small.csv` (the fixture every Part A test uses):

```csv
seed,year,continent,metric,key,value
1,1,0,money_total,,5600000
1,1,0,coin_supply,,5600000
1,1,0,price_index,,1.10
1,1,0,cash_turnover,,9000000
1,1,0,final_consumption_base,,4000000
1,1,0,wage_bill,,300000
1,1,0,output_value,,1000000
1,1,0,facilities,,200
1,1,0,bankruptcies,,20
1,1,0,price_ratio,bread,1.30
1,1,0,min_ratio,bread,0.10
1,1,0,demand_supply,bread,1.20
1,1,0,unmet_share,bread,0.04
1,2,0,money_total,,6000000
1,2,0,cash_turnover,,12000000
1,2,0,final_consumption_base,,5000000
1,2,0,facilities,,180
1,2,0,bankruptcies,,54
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn reads_values_and_goods() {
    let a = Actuals::parse(include_str!("fixtures/actuals_small.csv")).unwrap();
    let s = Slot { seed: 1, year: 1, continent: 0 };
    assert_eq!(a.slots().len(), 2);
    assert_eq!(a.value(&s, "price_index"), Some(1.10));
    assert_eq!(a.by_good(&s, "price_ratio"), vec![("bread".to_string(), 1.30)]);
    assert_eq!(a.value(&Slot { seed: 1, year: 2, continent: 0 }, "price_index"), None);
}
#[test]
fn a_bad_header_names_line_1() {
    assert!(matches!(Actuals::parse("seed,year\n"), Err(ForecastError::Data(m)) if m.contains("line 1")));
}
#[test]
fn a_bad_number_names_its_line() {
    let text = "seed,year,continent,metric,key,value\n1,1,0,price_index,,abc\n";
    assert!(matches!(Actuals::parse(text), Err(ForecastError::Data(m)) if m.contains("line 2")));
}
#[test]
fn infinite_and_nan_values_are_rejected() {
    let text = "seed,year,continent,metric,key,value\n1,1,0,price_index,,inf\n";
    assert!(Actuals::parse(text).is_err());
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p fes-forecast --test actuals`
Expected: does not compile.

- [ ] **Step 3: Implement `actuals.rs`**

Plain comma split (no quoted fields in this format). Blank lines are skipped.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p fes-forecast --test actuals`
Expected: 4 passed.

- [ ] **Step 5: Commit**

```bash
git add engine/fes-forecast
git commit -m "Forecast: read the actuals file" -- engine/fes-forecast
```

---

### Task A2: Compare predictions with actuals

**Files:**
- Create: `engine/fes-forecast/src/compare.rs`
- Modify: `engine/fes-forecast/src/lib.rs`
- Test: `engine/fes-forecast/tests/compare.rs`

**Interfaces:**
- Consumes: `Actuals`, `Slot` (Task A1). From stage 1: `PriceRules`, `resting_price`, `floor_ratio`, `MintRules`, `mint_path`.
- Produces:

```rust
pub struct Row { pub slot: Slot, pub metric: String, pub key: String, pub predicted: f64, pub actual: f64, pub error_pct: Option<f64> }
pub struct Inputs<'a> {
    pub price: &'a PriceRules,
    pub mint: &'a MintRules,
    pub turnover_multiplier: f64,                 // stage 1, for the data's era
    pub elasticity: &'a dyn Fn(&str) -> Option<f64>, // by good key; None = good unknown
    pub choke: f64,
}
pub struct Comparison { pub rows: Vec<Row>, pub skipped: usize, pub unknown_goods: Vec<String>, pub v_max: Option<f64>, pub tightness_bankruptcy_corr: Option<f64> }
pub fn compare(inputs: &Inputs, actuals: &Actuals) -> Comparison;
pub fn pearson(x: &[f64], y: &[f64]) -> Option<f64>; // None under 3 points or zero variance
```

Rows per slot, in this order. A row whose inputs are missing, zero where it divides, or not finite is skipped and counted.

| `metric` | `key` | predicted | actual |
|---|---|---|---|
| `price_index` | | `mint_path(mint, year)[year]` (F3) | `price_index` |
| `money_total` | | `coin_supply` (all issued coin circulates) | `money_total` |
| `velocity` | | `turnover_multiplier × final_consumption_base ÷ mint.baseline_money` (F4 `V_required`) | `cash_turnover ÷ money_total` |
| `price_ratio` | good | `resting_price(price, d0, 1.0, ε, choke).ratio` with `d0 = demand_supply × price_ratio^ε` (F1, F2) | `price_ratio` |
| `unmet_share` | good | the same call's `unmet_share` | `unmet_share` |
| `floor` | good | `floor_ratio(price)` | `min_ratio` |

`d0` is the demand at the anchor price, recovered from the observed demand and price through the demand curve.

Summary values:
- `v_max`: the largest `actual` of the `velocity` rows.
- `tightness_bankruptcy_corr`: `pearson` over all slots that have both, of `predicted ÷ actual` of the `velocity` row against `bankruptcies ÷ facilities`.

- [ ] **Step 1: Write the failing tests**

```rust
const RULES: PriceRules = PriceRules { adjust: 0.25, max_step: 0.15, anchor: 0.02, stock_pressure: 0.25 };
const MINT: MintRules = MintRules { baseline_money: 5e6, mintable_coins: 2e7, rate: 0.03 };
fn run() -> Comparison {
    let a = Actuals::parse(include_str!("fixtures/actuals_small.csv")).unwrap();
    compare(&Inputs { price: &RULES, mint: &MINT, turnover_multiplier: 1.5,
        elasticity: &|g| (g == "bread").then_some(1.0), choke: 5.0 }, &a)
}
fn row<'a>(c: &'a Comparison, year: u32, metric: &str) -> &'a Row {
    c.rows.iter().find(|r| r.slot.year == year && r.metric == metric).unwrap()
}
#[test]
fn price_index_is_set_against_the_mint_path() {
    let c = run();
    let r = row(&c, 1, "price_index");
    assert!((r.predicted - 1.12).abs() < 1e-9 && r.actual == 1.10);
    assert!((r.error_pct.unwrap() + 1.785_714).abs() < 1e-4);
}
#[test]
fn velocity_is_set_against_the_required_velocity() {
    let c = run();
    let r = row(&c, 1, "velocity");
    assert!((r.predicted - 1.2).abs() < 1e-9);              // 1.5 * 4e6 / 5e6
    assert!((r.actual - 9.0 / 5.6).abs() < 1e-9);
    assert!((row(&c, 2, "velocity").predicted - 1.5).abs() < 1e-9);
    assert_eq!(c.v_max, Some(2.0));                         // year 2: 12e6 / 6e6
}
#[test]
fn price_ratio_uses_demand_recovered_at_the_anchor() {
    let c = run();
    let want = resting_price(&RULES, 1.2 * 1.3, 1.0, 1.0, 5.0);
    assert_eq!(row(&c, 1, "price_ratio").predicted, want.ratio);
    assert_eq!(row(&c, 1, "unmet_share").predicted, want.unmet_share);
    assert_eq!(row(&c, 1, "unmet_share").actual, 0.04);
}
#[test]
fn a_price_under_the_floor_shows_as_a_negative_error() {
    let c = run();
    let r = row(&c, 1, "floor");
    assert!((r.predicted - 0.117_647).abs() < 1e-6 && r.actual == 0.10);
    assert!(r.error_pct.unwrap() < 0.0);
}
#[test]
fn missing_inputs_skip_the_row_and_are_counted() {
    let c = run();
    assert!(!c.rows.iter().any(|r| r.slot.year == 2 && r.metric == "price_index"));
    assert!(c.skipped >= 2);                                // year 2 has no price_index and no coin_supply
    assert!(c.rows.iter().all(|r| r.predicted.is_finite() && r.actual.is_finite()));
}
#[test]
fn an_unknown_good_is_named_once() {
    let text = format!("{}1,1,0,price_ratio,unobtainium,1.0\n1,1,0,demand_supply,unobtainium,1.0\n",
        include_str!("fixtures/actuals_small.csv"));
    let c = compare(&Inputs { price: &RULES, mint: &MINT, turnover_multiplier: 1.5,
        elasticity: &|g| (g == "bread").then_some(1.0), choke: 5.0 }, &Actuals::parse(&text).unwrap());
    assert_eq!(c.unknown_goods, vec!["unobtainium".to_string()]);
}
#[test]
fn pearson_of_a_straight_line_is_one_and_needs_three_points() {
    assert!((pearson(&[1.0, 2.0, 3.0], &[0.1, 0.2, 0.3]).unwrap() - 1.0).abs() < 1e-12);
    assert_eq!(pearson(&[1.0, 2.0], &[1.0, 2.0]), None);
    assert_eq!(run().tightness_bankruptcy_corr, None);      // the fixture has two slots
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p fes-forecast --test compare`
Expected: does not compile.

- [ ] **Step 3: Implement `compare.rs`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p fes-forecast --test compare`
Expected: 7 passed.

- [ ] **Step 5: Commit**

```bash
git add engine/fes-forecast
git commit -m "Forecast: compare predictions with actuals" -- engine/fes-forecast
```

---

### Task A3: The `compare` command

**Files:**
- Modify: `engine/fes-forecast/src/main.rs`, `engine/fes-forecast/src/report.rs`, `engine/fes-forecast/src/lib.rs`, `Docs/GDD/CHANGELOG.md`
- Test: `engine/fes-forecast/tests/compare_command.rs`

**Interfaces:**
- Consumes: `compare`, `Comparison`, `Inputs` (Task A2), `Actuals` (Task A1), stage 1's `check` internals for loading data, the turnover multiplier and the margins.
- Produces:

```rust
pub struct CompareOptions { pub data: PathBuf, pub actuals: PathBuf, pub era: Option<u8>, pub csv: Option<PathBuf> }
pub struct CompareOutcome { pub text: String, pub csv: String }
pub fn compare_command(options: &CompareOptions) -> Result<CompareOutcome, ForecastError>;
```

Command line: `fes-forecast compare --data <dir> --actuals <file> [--era <1-4>] [--csv <file>]`. Exit 0 on success, 2 on bad arguments or unreadable input. A large error is a finding, not a failure, so it never changes the exit code.

Decisions:
- `--era` defaults to the data's starting era (`GameDatabase::era()`).
- The elasticity of a good is `necessity_elasticity` for goods households buy as necessities and `luxury_elasticity` for other consumer goods. Goods households never buy return `None` from the lookup only if the data does not know the key. For known goods without household demand use `luxury_elasticity`.
- CSV header, fixed: `seed,year,scope,metric,key,predicted,actual,error_pct`. `scope` is `continent:<n>`. Numbers with 6 decimals.
- Text: per metric the mean absolute `error_pct` and the 10 rows with the largest absolute `error_pct`. Then `v_max`, the correlation, `skipped`, unknown goods. Then a wage section: `wage_share = Σ wage_bill ÷ Σ output_value` over all slots, and the goods whose stage 1 cost plus `wage_share × base_price` exceeds the base price.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn compares_the_small_fixture_against_free_data() {
    let out = compare_command(&CompareOptions { data: free_data_dir(), actuals: fixture("actuals_small.csv"), era: None, csv: None }).unwrap();
    assert!(out.csv.starts_with("seed,year,scope,metric,key,predicted,actual,error_pct\n"));
    // The mint rate is the Q16 value of 30 permille (1966/65536), so the index is 1.119995, not 1.12.
    assert!(out.csv.contains("\n1,1,continent:0,price_index,,1.119995,1.100000,-1.785286\n"));
    assert!(out.text.contains("wage share: 30.00%"));
    assert!(out.text.contains("skipped:"));
}
#[test]
fn a_missing_actuals_file_is_an_error_naming_the_path() {
    let err = compare_command(&CompareOptions { data: free_data_dir(), actuals: "no/such.csv".into(), era: None, csv: None }).err().unwrap();
    assert!(matches!(err, ForecastError::Data(m) if m.contains("no/such.csv")));
}
```

Add a test that runs the built binary (`env!("CARGO_BIN_EXE_fes-forecast")`) with `compare` and no `--actuals` and asserts exit code 2.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p fes-forecast --test compare_command`
Expected: does not compile.

- [ ] **Step 3: Implement the command and the report text**

- [ ] **Step 4: Run the gates**

Run: `cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test -p fes-forecast && bash scripts/check_file_length.sh`
Expected: all pass.

- [ ] **Step 5: Commit**

Add one `Docs/GDD/CHANGELOG.md` entry for the `compare` command.

```bash
git add engine/fes-forecast Docs/GDD/CHANGELOG.md
git commit -m "Forecast: compare command and report" -- engine/fes-forecast Docs/GDD/CHANGELOG.md
```

- [ ] **Step 6: Report to the planner**

Commit hashes, gate results, the text output for the small fixture, choices made.

---

## Part B: the probe (after Plan 3 merges)

### Task B1: Measure a run and write the actuals file

**Files:**
- Create: `engine/fes-sim/tests/forecast_actuals.rs`
- Modify: files under `engine/fes-sim/tests/common/` only if a helper is shared with `economy_health.rs`

**Interfaces:**
- Consumes: the public API `economy_health.rs` uses (`SimulationBuilder`, `Module`, `System`, `SimPhase::Markets` with orders 99 and 101 around pricing, `MarketStore`, `CurrencyState`, `FacilityTable`, `FacilityBankrupt`, the statistics office's yearly flows). Plan 3 may have renamed some of these. Use what the merged code offers and list every substitution in the report.
- Produces: the actuals file exactly as the contract section defines it.

The test `write_forecast_actuals` is `#[ignore]`. It reads the output path from the environment variable `FES_ACTUALS_OUT` (default `target/actuals.csv`), the data directory from `FES_ACTUALS_DATA` (default free), runs seeds `623546`, `875438`, `73057` for 10 years of play each (weeks counted from the player's arrival, as `economy_health.rs` does), and writes one file.

- [ ] **Step 1: Write the test with its probes**

Probe systems before and after pricing collect demand, supply, traded units and price ÷ anchor per cell. A subscriber counts `FacilityBankrupt`. Year-end values are read from `CurrencyState` and the statistics office.

- [ ] **Step 2: Check the file on a short run first**

Run: `FES_ACTUALS_YEARS=1 cargo test --release -p fes-sim --test forecast_actuals -- --ignored --nocapture` (add the `FES_ACTUALS_YEARS` override, default 10)
Expected: `target/actuals.csv` with the fixed header, 3 seeds, year 1 only, no empty `value`.

Run: `cargo run -q -p fes-forecast -- compare --data ../data/free --actuals target/actuals.csv`
Expected: exit 0 and a report.

- [ ] **Step 3: Commit**

```bash
git add engine/fes-sim/tests/forecast_actuals.rs
git commit -m "Test: probe that writes forecast actuals" -- engine/fes-sim/tests/forecast_actuals.rs
```

### Task B2: The full run

- [ ] **Step 1: Run 10 years for free and for fullscale**

Run: `cargo test --release -p fes-sim --test forecast_actuals -- --ignored --nocapture`, then `compare` with `--csv`, once per data directory. The CSV files are not committed.

- [ ] **Step 2: Report to the planner**

The two text reports, the two CSV paths, the run times, and every API substitution. The planner reads the result against spec section 7 and decides whether F4 holds.
