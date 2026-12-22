# Statistics History and GDP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Date: 2026-12-22. Status: **draft; the lead answered its eight open questions on 2026-12-22 and they are written in (section "Settled by the lead"); not approved by the user.** Korean copy: `2026-12-22-statistics-history-and-gdp.ko.md`.

**Goal:** Record the new history H1 to H9 with one save step, and publish S1 to S6 (GDP by production, expenditure and income; real GDP and the deflator; M0, M1, M2, velocity and the quantity check; real balances and real interest) as integer figures that NPCs and the player read from the same place.

**Architecture:** New history is kept beside the existing evidence of the statistics section (`WorldState`, outside the world hash) in one container, `StatsSeries`. Where an existing record already carries the data, the series is a field or a read function on that record and no second copy is made. S1 to S6 are computed once per period by one function, on the turn the office releases the period, into a saved `MacroRelease`; the office table, the view and any NPC reader all go through one read function.

**Tech Stack:** Rust; crates `fes-core`, `fes-data`, `fes-sim`; `cargo nextest`.

**Spec:** `Docs/superpowers/specs/2026-12-22-statistics-and-forecast-formulas-design.md` (approved 2026-12-22), sections 1 to 6, 9, 10: build steps 2 and 3. The earlier design `Docs/superpowers/specs/2026-12-08-statistics-office-design.md` stays in force. A builder reads both.

**Base:** `origin/claude/plan4a-impl` at `64f948b9`. Every path is under `engine/fes-sim/` unless it starts with another folder. Line numbers were read at the base.

**Marks:** **[Planner]** is a choice of this plan where the spec is silent or wrong about the code; the lead or the user may correct it. **[Draft]** is a balancing value.

## Global Constraints

- **Purpose rule (spec section 7).** A figure an NPC may use is the published one, and the player sees the same figure in the same turn. This package publishes; it adds no decision use. No agent code reads `StatsSeries` or `MacroRelease` here.
- **Class G only in the engine.** Everything this package stores is `i64`, `i128` or raw `Fx` (Q47.16). No `f32` or `f64` in `src/stats/` or in a save. Display-only values (percent changes, formatted text) are made in `src/views/statistics.rs` or the client and are never read back.
- **Unit-free.** No constant assumes gold or silver. The move to silver pieces is spec section 12 and is not in this package.
- **No behaviour change.** No coin moves, no price changes, no RNG draw. `fes-golden check` must pass with the recorded fixtures unchanged after every task. If a task changes a fixture, stop and report.
- **Save.** `stats.history` goes from version 24 to 25 once (Task 1). Older sections are refused, as today (`src/stats/save.rs:226`, user 2026-12-16: no migration).
- **All computation is done.** No sampling, no skipped scope, no figure left out to save time (design of 12-08, anti-goals).
- **Tests are mechanical.** Identities, bounds, determinism. No recorded number is pinned. A new test file needs its `mod` line in `tests/main.rs` (`Docs/superpowers/testing.md`).
- **Shared files.** `src/agents/production/job.rs`, `src/agents/production/job/survey.rs`, `src/stats/save.rs`, `src/stats/aggregate.rs`, the config field and default files and both `config.csv` are written by other lanes too (seasons, seed founding). Tasks 1, 4 and 5 are committed and joined before a lane that writes the same file starts, or go to that lane as a patch.
- Gates and long tests follow `2026-12-14-plan4-execution.md` sections 1 and 2. Benchmarks, long runs, joins and pushes need the user's yes each time. One commit per task; report in `.superpowers/sdd/stats-history/task-N-report.md`.

## Review Focus

Inputs the spec implies and its section 9 does not test. Each has its test in the task named.

1. **A market that reprices every 4 weeks.** Three of the five levels do not reprice weekly (`fes-data/src/config/defaults.rs:7-27`: periods 4, 4, 2, 1, 1). A "weekly" price change read every week would be zero three weeks in four and the variance would be wrong. H1 is updated only on a cell's own price step and scaled to weeks. Task 6.
2. **A save made between the close of a quarter and its release.** The release is computed from saved evidence two weeks after the close; a save and load in between must give the same release. Task 10.
3. **Years 1 and 2, before the reference year exists.** Real GDP, the deflator and every line that needs them are absent (not zero) until the year-2 basket exists (`src/stats/price_index.rs:71`). Task 9.
4. **A scope without an issuer.** Nations and regions have no coin supply of their own (`src/stats/regional.rs:17,121-128`); M0 is absent there and M1, M2 and velocity are still published. Task 11.
5. **A period with zero money or zero output in a scope** (an empty region): velocity, `k`, the deflator and every ratio are absent, never a division by zero or a saturated number. Tasks 9 and 11.

---

## Spec corrections needed

What the spec says exists, checked in the code at the base. Where it is wrong, this plan follows the code and says so here.

| # | Spec says | Code | This plan |
|---|---|---|---|
| C1 | Section 3: goods flows by (good, sector, sector) | The lane key is the good's **category**, and it holds value only, no quantity (`src/stats/aggregate.rs:558,586`) | H6 and H8 need quantity and value by good. Task 5 adds them to the quarter fold |
| C2 | Section 3, S2: production accounts hold a "reference value", read as value at the reference price | `reference_q16` is the value **converted at the exchange rate** to reference coins (`src/stats/production_accounts.rs:283`). It is not a constant-price value | Real values are `quantity × reference price of the good`. Task 9 saves the reference prices of year 2 |
| C3 | Section 3: production accounts by (node, industry, good-grade) | Keyed by the posting **region** (or a higher node), `src/stats/production_accounts.rs:262-263` | Region is the finest scope everywhere in this plan |
| C4 | H1: weekly log price change per cell | A cell reprices on its level's cadence, every 1, 2 or 4 weeks | Review Focus 1, Task 6 |
| C5 | H4: per node, a new series | The wage bill (kinds `Wage`, `WeeklyWage`, `Upkeep`, `SurplusLevy`, `src/stats/office.rs:254-257`) and employed person-quarters (`src/stats/regional.rs:23`) both exist per scope for 4 quarters and 10 years | **No new state.** A read function joins them (Task 3). Region is the finest scope |
| C6 | H5 reasons: missing input, no cash, no demand, no labour, guard `input_cost >= output_value` | Production has **no labour input**: employment is a modelled rate per purse (`src/agents/labor.rs:8`). The guard does not stop a run by itself: it stops the **bid** for a missing input (`src/agents/production/job.rs:650`, `job/survey.rs:350`). A full destination stops a run (`job.rs:395-411`), and so does a block on the business or an empty mine (`production/mod.rs:449`) | Reasons recorded: `MissingInput`, `Unprofitable` (input missing and the guard withheld the bid), `NoCash`, `NoDemand` (no room, or a plan of zero), `Blocked`. "No labour" has no source and is dropped as an idle reason (lead 2026-12-22) |
| C7 | H7: a yearly input matrix kept 10 years | The yearly production accounts already keep input and output quantities by (region, industry, good, class) for 10 years (`src/stats/production_accounts.rs:288-292`) | **No new state.** A read function builds the matrix (Task 5) |
| C8 | S5: `V = GDP / mean(M1)` from the finance records | Finance records are quarter-end points, and `nation_deposits` adds demand, term and fund coins together (`src/agents/finance_system.rs:125`). No mean of M1 exists | A new weekly record of the money aggregates per scope, beside coins held (Task 4). It is the tenth series; the spec's table has no id for it |
| C9 | S5: `M0` = coin supply, per scope | Issued coins exist only per continent and the world (`src/stats/regional.rs:17,121-128`) | Review Focus 4 |
| C10 | S1: taxes on products | One `TransferKind::Tax` carries every tax (`src/stats/journal.rs:32`); `ShipperToll` is separate | Task 8 step 1 surveys the `Tax` call sites first; a mixed call site stops the task (lead's answer 2) |
| C11 | Section 2: published inflation in `finance_system.rs` `publish` | Confirmed (`src/agents/finance_system.rs:302-314`). It is published at the new year **with no lag**, while office tables lag 2 weeks | Not changed here; a later step ("Not in this package", lead's answer 4) |
| C12 | H3: quarter-end yield to maturity per issuer | **The bond rows were not read to the end.** I found the issue and redemption evidence (`src/stats/bond_evidence.rs`) and the offer tables (`src/agents/credit.rs:155`) but no secondary price of a bond, and no bond market is planned here | H3 is the rate the bond accrues now: the rate at issue plus the issuer's current spread. It is **not a market yield** (lead's answer 3). Task 7 step 1 reads the bond rows first |
| C13 | Section 4: "all are added to the statistics save section" | Confirmed as the right place: the section is outside the world hash (`src/world/mod.rs:69`, `src/stats/aggregate.rs:1004`), so fixtures do not move | Kept. The series are not in the world hash; Task 12's tests compare the section's bytes instead |

Confirmed as the spec says: `QUARTER_HISTORY` 4 and `YEAR_HISTORY` 10 (`src/stats/aggregate.rs:12-13`); 18 production classes (`production_accounts.rs:15-41`); price evidence with quote sums and settled demand per (outlet, good-grade) and the first-quarter and year-2 bases (`src/stats/prices.rs:14-28,131-137`); the Laspeyres index, base 10000 (`src/stats/price_index.rs:97-128`); coins held, population and employed person-quarters per scope (`regional.rs:13-24`); the money index and exchange rate (`src/economy/currency.rs:116-131`); 20 finance records (`fes-data/src/config/defaults.rs:351`); market cell price and previous price (`src/economy/markets.rs:54-55`); share price = fundamental × premium (`src/agents/asset_prices.rs:227-243`); the office's lag (`src/stats/office.rs:28-53`, `statistics.publish_lag_weeks`, default 2). `log2` and `sqrt` are private in `src/economy/pricing/demand.rs:250,349`, as section 5 says.

---

## File map

| File | Change | Task |
|---|---|---|
| `fes-data/src/config/{fields,defaults,statistics,parity}.rs`, `data/free/config.csv`, `data/fullscale/config.csv` | three memory keys | 1 |
| `src/stats/series.rs` (new), `src/stats/series/period.rs` (new) | `StatsSeries`, `PeriodSeries` | 1 |
| `src/stats/save.rs`, `src/stats/save/series.rs` (new), `src/stats/mod.rs`, `src/world/mod.rs` | version 25, wire, field | 1 |
| `src/stats/series/shares.rs` (new) | H2 | 2 |
| `src/stats/series/labour.rs` (new) | H4 read function | 3 |
| `src/stats/regional.rs`, `src/stats/regional_tests.rs` | money aggregates | 4 |
| `src/stats/series/idle.rs` (new), `src/agents/production/{mod.rs,job.rs,job/survey.rs}` | H5 | 4b |
| `src/stats/aggregate.rs`, `src/stats/save.rs`, `src/stats/series/inputs.rs` (new) | H8 in the fold; H7 read function | 5 |
| `src/stats/series/price_moments.rs` (new), `src/stats/series/demand_moments.rs` (new) | H1, H6 | 6 |
| `src/stats/series/yields.rs` (new) | H3 | 7 |
| `src/stats/macro_accounts.rs` (new), `src/stats/macro_accounts/{lines,gdp,real,money}.rs` (new) | S1 to S6 | 8 to 11 |
| `src/stats/series/okun.rs` (new) | H9 | 11b |
| `src/stats/office.rs`, `src/views/statistics.rs` (new), `src/views.rs` | tables and view | 10 |
| `tests/stats_series.rs` (new), `tests/macro_accounts.rs` (new), `tests/main.rs` | tests | all |
| `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/systems/SYS_BANKING.md` | section version, tables | 12 |

## Order and the dependence on `claude/fxmath`

`claude/fxmath` was not on the remote when this plan was written (2026-12-22). This plan assumes the names of spec section 5: `Fx::ln(self) -> Fx`, `Fx::powi(self, n: u32) -> Fx`, `fes_core::fxmath::ew_update(mean: Fx, var: Fx, x: Fx, lambda: Fx) -> (Fx, Fx)`. The builder uses the names that branch really has and notes any difference in the report.

| Task | Needs `fxmath` | May start before it |
|---|---|---|
| 1 Container, save step, config | no | yes |
| 2 H2 share history | no | yes |
| 3 H4 wage rate | no | yes |
| 4 Money aggregates | no | yes |
| 4b H5 idle log | no | yes |
| 5 H8 seller units, H7 input matrix | no | yes |
| 6 H1 and H6 moments | **yes** (`ln`, `powi`, `ew_update`) | no |
| 7 H3 accrual rates | no | yes |
| 8 S1, S4: lines, production, income | no | yes |
| 9 S2: real GDP, deflator; S3 expenditure | no | yes |
| 10 Release, office tables, view | no | yes |
| 11 S5, S6 | levels no; the quantity check lines **yes** (`ln`) | levels yes |
| 11b H9 | **yes** (`ln`, `ew_update`) | no |
| 12 Gate and documents | - | last |

Tasks 1 to 5 and 7 to 10 can be built and joined before `fxmath` lands. Tasks 6, 11 (second half) and 11b wait for it.

## Where each thing happens in the turn

All of it is in `stats::finish_turn` (`src/stats/aggregate.rs:1086`, called at `src/pipeline.rs:310`, after the last dispatch and before the clock advances), except H5.

| When | What | Where |
|---|---|---|
| Production phase, every week | H5 outcome of each facility | `production/job.rs` `run_facility`, folded in `close_production` (`production/mod.rs:489`) |
| Every week, `finish_week_evidence` | H1 on cells whose level is due; H6 weekly units; money aggregates | after `prices.observe_week` and inside `regional.finish_week` (`aggregate.rs:1011,1016`) |
| Quarter end, in the fold | H8 units and value by seller group | `Fold::add_goods` (`aggregate.rs:553`) |
| Quarter end, after `stats_history.push` | H2, H3 points; H6 quarterly moments | `aggregate.rs:1113` |
| Close of year 2 | reference prices | with `prices.second_year` |
| **Release turn**: the turn `t` with `(t − lag)` a quarter end | `MacroRelease` of that quarter (and of the year, after quarter 4); H9 at a year's release | `macro_accounts::release_due`, last in `finish_turn` |

A period closed at turn `E` is readable from turn `E + 1 + lag` (`Period::published`, `office.rs:44-49`). The release is computed in the finish of turn `E + lag`, so it is in the save before the first turn that may read it, and the cost does not fall on the quarter-close turn, which is already the slowest. With `lag = 0` it is computed in the close itself.

## Memory

| Series | Per cell | Cells |
|---|---|---|
| H1 | 17 bytes: `mean` and `var` (raw `Fx`, 8 + 8) and `weeks` (`u8`), three parallel `Vec`s | one per priced cell, the cells of `price_cells` (`src/stats/prices.rs:52`). Upper bound at full scale: 1,580 nodes × 99 goods × 4 grades = 625,680 cells = 10.6 MB; the builder records the real count in Task 6 |
| H6 | 50 bytes: six raw `Fx` and two `u8` counts; about 40 more in the map | one per (scope, base good) that had a sale |
| H9 | 57 bytes: seven raw `Fx` and one `u8` | one per scope |

None of the three grows with time. H2 and H3 are rings of 20 `i64` (160 bytes per listing or issuer). H5, H8 and the money aggregates follow the 4 quarters + 10 years rule.

## Expected cost per turn

No benchmark is run without the user's yes (rule 16). Each new block gets a probe label so one instrumented run can show it.

| Block | Work | Turn | Risk |
|---|---|---|---|
| H1 | one `ln` and one `ew_update` per due cell | weekly | low: the same pass as the price reading, which is already forked (`stats/prices`). Label `stats/series/prices` |
| H5 | one byte per facility in the job; one map add per facility after | weekly | low |
| Money aggregates | three more columns in the balance pass that `regional.finish_week` already makes; term deposits and fund value per bank | weekly | **fund value**: it prices each fund's holdings. Label `stats/series/money`. If it is over 5 ms at full scale, report; the fallback (quarter-end fund value) needs the lead's yes |
| H6 weekly | one pass over the week's goods records | weekly | **medium**: the count of goods records per week at full scale is not known to this plan. Label `stats/series/demand` |
| H8 | one map add per goods record inside the fold that already visits it | quarter close | **medium**: the map can be large (scope × good × group). It adds to the slowest turn. Label `quarter_close/seller_units` |
| H2, H3 | one share price per listing, one rate per issuer | quarter close | low to medium: `share_price` reads earnings per facility. Label `stats/series/shares` |
| S1 to S6 | sums over the period's production rows and lanes, per scope | release turn (2 weeks after a close) | low; off the close turn by design |
| Save size | H1 up to 10.6 MB, H8 by its map | - | reported in Task 12 |

---

### Task 1: Container, save step and config

**Files:** Create `src/stats/series.rs`, `src/stats/series/period.rs`, `src/stats/save/series.rs`. Modify `src/stats/mod.rs`, `src/stats/save.rs`, `src/world/mod.rs`, `fes-data/src/config/{fields,defaults,statistics,parity}.rs`, both `config.csv`. Test: in `src/stats/save.rs` and `tests/stats_series.rs`.

**Interfaces (produces):**

```rust
// src/stats/series/period.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PeriodRows<K: Ord + Copy, V: Copy + Default> {
    pub year: i32, pub quarter: u8, pub weeks: u32, pub rows: BTreeMap<K, V>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PeriodSeries<K: Ord + Copy, V: Copy + Default> {
    pub current: PeriodRows<K, V>,
    pub quarters: VecDeque<PeriodRows<K, V>>,   // at most QUARTER_HISTORY
    pub yearly: VecDeque<PeriodRows<K, V>>,     // at most YEAR_HISTORY
}
impl<K: Ord + Copy, V: Copy + Default> PeriodSeries<K, V> {
    pub(crate) fn finish_week(&mut self, clock: &SimClock, add: fn(&mut V, V));
    pub fn period(&self, year: i32, quarter: u8) -> Option<&PeriodRows<K, V>>; // quarter 0 = the year
    pub(crate) fn valid(&self) -> bool; // ordered keys, lengths, weeks, as `aggregate::valid_history`
}

// src/stats/series.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatsSeries { /* one field per later task; empty here */ }
impl StatsSeries { pub(crate) fn valid_for(&self, world: &WorldState) -> bool; }
```

`PeriodSeries::finish_week` is the body of `ProductionEvidence::finish_week` (`production_accounts.rs:296-322`) made generic, using `aggregate::add_totals` and `push_year`. `WorldState` gets `pub(crate) stats_series: StatsSeries` beside `production_evidence`. The section writes `stats_series` last, after `metal_years` (`save.rs:160`); `SectionTail` reads it and `validate_evidence` checks `valid_for`.

Config **[Draft]**: the three values are config keys left for the balancing pass (lead's answer 7). Read in `fes-data/src/config/statistics.rs` and left out of the file when at their default, as that file's other keys are:

| Key | Default | Field | Meaning |
|---|---|---|---|
| `statistics.memory_week_permille` | 948 | `statistics_memory_week: Fx` | `λ` per week (half-life 13 weeks): H1, H6 weekly |
| `statistics.memory_quarter_permille` | 841 | `statistics_memory_quarter: Fx` | `λ` per quarter (half-life 4 quarters): H6 quarterly |
| `statistics.memory_year_permille` | 794 | `statistics_memory_year: Fx` | `λ` per year (half-life 3 years): H9, the trend |

Each is refused outside 1..=999.

- [ ] **Step 1: Failing tests.** In `src/stats/save.rs`: add 24 to the versions of `pre_metal_year_sections_are_refused` (rename it `sections_before_the_series_are_refused`); it asserts `assert_refused(world, 24, &saved.bytes)`. In `src/stats/series/period.rs`: `a_year_is_the_sum_of_its_four_quarters` (52 `finish_week` calls with one row added each week: `yearly[0].rows[k] == Σ quarters[i].rows[k]`, `yearly[0].weeks == 52`, `quarters.len() == 4`); `the_rings_keep_four_quarters_and_ten_years` (11 years of weeks: lengths 4 and 10).
- [ ] **Step 2:** Run `cargo nextest run -p fes-sim series sections_before`; expected: fail to compile.
- [ ] **Step 3:** Implement the types, set `STATS_VERSION` to 25 with the comment "The statistics series after the metal years.", add the field, the wire and the config keys.
- [ ] **Step 4:** In `tests/stats_series.rs`: `the_section_is_the_same_after_save_and_load` (free world, seed 1, 30 turns; `save → load → save` gives equal bytes) and `two_runs_of_one_seed_give_one_section` (two builds of seed 1, 30 turns each; the `stats.history` sections from `fes_save::read_save` are byte-equal). Both stay through every later task and must keep passing.
- [ ] **Step 5:** Run the two test files and `fes-golden check` as rule 13; expected: pass, fixtures unchanged. Commit.

### Task 2: H2, share prices and the continent index

**Files:** Create `src/stats/series/shares.rs`. Modify `src/stats/series.rs`, `src/stats/aggregate.rs` (quarter block), `src/stats/save/series.rs`.

**Interfaces (produces):**

```rust
pub const RING: usize = 20;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ring { pub first_quarter: i32, pub values: VecDeque<i64> } // quarter index = (year-1)*4 + quarter-1
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareHistory {
    pub price: BTreeMap<i32, Ring>,   // by facility: coins per share at the quarter end
    pub shares: BTreeMap<i32, i64>,   // shares outstanding at the last quarter end
    pub index: Vec<Ring>,             // by continent, base 10000 at its first point
}
impl ShareHistory { pub(crate) fn close_quarter(&mut self, ctx: &SimContext); }
```

A listing is what `views::stock_market::exchange_of` lists (`src/views/stock_market.rs:46-53`), without its check of the player's trade place; move that filter into one `pub(crate) fn is_listed(..)` and use it in both. The price is `asset_prices::share_price`. Index **[Planner]**: `index_q = index_{q−1} × Σ p_q·n_{q−1} / Σ p_{q−1}·n_{q−1}` over listings present at both quarter ends, in `i128`; unchanged when the sum is empty. A listing that is no longer listed loses its ring.

- [ ] **Step 1: Failing tests** in `shares.rs`: `the_ring_keeps_twenty_quarters`; `the_index_does_not_move_when_a_listing_joins_or_leaves` (two closes with equal prices and one listing added: index equal); `the_index_follows_a_uniform_price_change` (every price doubled: index doubled).
- [ ] **Step 2:** Run; fail. **Step 3:** Implement; call `close_quarter` after `stats_history.push` (`aggregate.rs:1113`) inside a probe label `stats/series/shares`. **Step 4:** Run the task's tests and Task 1's two; pass. Commit.

### Task 3: H4, the wage rate (read function, no state)

**Files:** Create `src/stats/series/labour.rs`.

**Interfaces (produces):**

```rust
pub struct WageRate { pub wage_bill: i128, pub employed_q16: i128 } // local coins; Q16 person-quarters
pub fn wage_rate(history: &StatsHistory, regional: &RegionalEvidence, scope: Scope, period: Period) -> Option<WageRate>;
impl WageRate { pub fn per_person_quarter(&self) -> Option<Fx>; } // None when employed is 0
```

The wage kinds are those of `office.rs:254-257`; move that match into one `pub(super) fn is_wage(kind) -> bool` and use it in both.

- [ ] **Step 1: Failing test** `the_wage_bill_is_the_employment_tables_wage_line`: on the stats fixture after 2 quarters with lag 0, for every scope with an employment table, `wage_rate(..).wage_bill` equals the cash row "관측 임금 지급액" of `office_table(.., Table::Employment)`. **Steps 2 to 4:** fail, implement, pass. Commit.

### Task 4: Money aggregates per scope (C8)

**Files:** Modify `src/stats/regional.rs`, `src/stats/regional_tests.rs`, the `RegionalTotals` wire in `src/stats/save.rs`.

**Interfaces (produces):** new fields of `RegionalTotals`, each a weekly sum and a closing value in Q16 as `held_*`:

```rust
pub outside_sum_q16: i128, pub outside_close_q16: i128, // coins not in a bank's account
pub demand_sum_q16: i128,  pub demand_close_q16: i128,  // NationalCustody + BankVault + PostalTransit
pub term_sum_q16: i128,    pub term_close_q16: i128,    // what time depositors are owed
pub fund_sum_q16: i128,    pub fund_close_q16: i128,    // fund units at value
impl RegionalTotals {
    pub fn m1_mean_q16(&self, weeks: u32) -> i128; // (outside_sum + demand_sum) / weeks
    pub fn m2_mean_q16(&self, weeks: u32) -> i128; // m1 + (term_sum + fund_sum) / weeks
}
```

One classifier, shared with `MoneyTotals::recompute` (`finance_system.rs:86-121`), which today holds the same split inline:

```rust
// src/stats/account.rs
pub enum MoneyClass { Outside, Demand, BankOwn } // BankOwn: BankReserve, InternationalReserve, BankGuarantee, BankTerm, BankFund, a bank group's cash
impl Account { pub(crate) fn money_class(self, groups: &GroupTable) -> MoneyClass; }
```

Term deposits owed and fund value come from `views::bank_figures` per private bank, booked at the bank's seat node. Negative cash is no money (`finance_system.rs:144-147`).

- [ ] **Step 1: Failing tests** in `regional_tests.rs`: `every_coin_is_outside_on_demand_or_a_banks_own` (each week of 26, for each continent: `issued_close == outside_close + demand_close + own`, where `own` is summed in the test from `Account::balances` with `MoneyClass::BankOwn`; this is the spec's `M1 = M0 − coins that banks hold for themselves`); `the_classes_agree_with_the_finance_record` (at a quarter end, per nation: outside equals `FinanceRecord::nation_cash`); `a_scope_is_the_sum_of_its_children` (nation = Σ regions, continent = Σ nations plus the continent's own seats, for each new field).
- [ ] **Steps 2 to 4:** fail; implement in the existing loop of `finish_week` (`regional.rs:91-93`), under the label `stats/series/money`; pass, with Task 1's two tests. Commit.

### Task 4b: H5, the idle log

**Files:** Create `src/stats/series/idle.rs`. Modify `src/agents/production/job.rs`, `job/survey.rs`, `production/mod.rs`, `src/stats/series.rs`, `src/stats/save/series.rs`.

**Interfaces (produces):**

```rust
#[repr(u8)]
pub enum Outcome { NoCapacity = 0, Ran = 1, MissingInput = 2, Unprofitable = 3, NoCash = 4, NoDemand = 5, Blocked = 6 }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdleTotals {
    pub capacity_weeks: i64, pub run_weeks: i64,
    pub idle_weeks: [i64; 5],                    // MissingInput .. Blocked
    pub capacity_units: i64, pub made_units: i64, // output units at capacity and made [Planner]
}
impl IdleTotals {
    pub fn utilisation_permille(&self) -> Option<i64>;   // run_weeks / capacity_weeks
    pub fn idle_permille(&self) -> Option<[i64; 5]>;     // of idle weeks; the last share takes the rounding
}
pub type IdleLog = PeriodSeries<(i32, i32), IdleTotals>; // (region, facility definition)
```

`ProductionJob` gets `pub facility_outcome: &'a mut [u8]`, set at each exit of `run_facility` (`job.rs:333-368`) and of its twin in `job/survey.rs` (near line 330):

| Exit | Outcome |
|---|---|
| `may_produce(f)` false (`job.rs:309`) | `Blocked` |
| capacity output is zero (level 0, closed) | `NoCapacity` (not a capacity week) |
| `inputs_in_stock` is `None` and `input_cost > cash` | `NoCash` |
| `inputs_in_stock` is `None` and `input_cost >= output_value` | `Unprofitable` |
| `inputs_in_stock` is `None`, otherwise (it bid) | `MissingInput` |
| `spend.total() > cash` | `NoCash` |
| `week_with_room` is `None`, or the planned output is zero with capacity above zero | `NoDemand` |
| `make_goods` ran with `week.output > 0` | `Ran` |

`close_production` folds the column into `stats_series.idle.current` by (region of the node, `def_index`), with `capacity_units` from `facility_output_capacity` and `made_units` from the units handed over.

- [ ] **Step 1: Failing tests** in `idle.rs` and `tests/stats_series.rs`: `every_capacity_week_ran_or_has_one_reason` (free world, 26 turns: for every row of every closed quarter, `capacity_weeks == run_weeks + Σ idle_weeks`); `idle_shares_sum_to_1000` (for every row with an idle week, `idle_permille().iter().sum() == 1000`; spec section 9); `the_single_and_the_forked_job_log_the_same` (one world stepped with 1 and with 4 workers: the idle logs are equal); `made_units_never_exceed_capacity_units`.
- [ ] **Steps 2 to 4:** fail; implement; pass. `fes-golden check` unchanged (the job writes one more column and decides nothing from it). Commit.

### Task 5: H8 in the fold, H7 as a read function

**Files:** Modify `src/stats/aggregate.rs`, `src/stats/save.rs` (`QuarterStats` wire). Create `src/stats/series/inputs.rs`.

**Interfaces (produces):**

```rust
// QuarterStats gains
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sold { pub units: i64, pub value: i64 }      // value in the scope's coins; world in reference coins
pub seller_units: BTreeMap<(Scope, i32, i32), Sold>,    // (scope of the seller, base good, group row or -1)

// src/stats/series/inputs.rs
pub struct InputMatrix { pub industries: Vec<i32>, pub use_q16: Vec<i128>, pub output_q16: Vec<i128> } // row i, column j: use[i*n + j]
pub fn input_matrix(year: &ProductionPeriod, nodes: &NodeTable, scope: Scope, value: impl Fn(i32, i64) -> i128) -> InputMatrix;
impl InputMatrix { pub fn coefficient(&self, i: usize, j: usize) -> Option<Fx>; } // use_ij / output_j
```

`Fold::add_goods` (`aggregate.rs:553`) already has the seller, the scopes and the value; it adds `Sold` under `GoodId(entry.good).base_index()` and `group_row(entry.seller, index, false)` (−1 for a seller outside every group). `add_flows` merges it, so the year and the two rings come for free. `input_matrix` reads the input classes (`PurchasedInput`, `StoredInput`, `PurchasedAid`, `StoredAid`) of industry `j` and shares each good's use among the industries that made it in the same scope and year, by their output units of that good (`FacilityOutput`, `ConsignedOutput`); a good nobody in the scope made goes to row −1. `value` is the valuation (Task 9 passes the reference price).

- [ ] **Step 1: Failing tests**: `seller_units_of_a_year_are_the_sum_of_its_quarters`; `world_units_are_the_sum_of_continent_units` (per base good); `hhi_is_at_most_one_million` (for every (scope, good) of a 2-quarter run, `Σ (1000·units_g / Σ units)² ≤ 1_000_000`; spec section 9); `the_matrix_uses_every_input_once` (`Σ_i use_ij` equals industry `j`'s input value in `by_industry`).
- [ ] **Steps 2 to 4:** fail; implement under the label `quarter_close/seller_units`; pass. Commit.

### Task 6: H1 and H6, the moments (needs `fxmath`)

**Files:** Create `src/stats/series/price_moments.rs`, `src/stats/series/demand_moments.rs`. Modify `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/save/series.rs`.

**Interfaces (produces):**

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PriceMoments { pub mean: Vec<i64>, pub var: Vec<i64>, pub weeks: Vec<u8> } // raw Fx per priced cell; weeks <= 52
impl PriceMoments {
    pub(crate) fn observe_week(&mut self, nodes: &NodeTable, markets: &MarketStore,
        due: [bool; WorldLevel::COUNT], periods: [u32; WorldLevel::COUNT], lambda_week: Fx);
    pub fn of(&self, priced_cell: usize) -> Option<(Fx, Fx)>; // None under 13 weeks (spec section 13)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DemandMoments {
    pub mean_ln_q: i64, pub mean_ln_p: i64, pub cov: i64, pub var_ln_p: i64, pub quarters: u8,
    pub mean_units: i64, pub var_units: i64, pub weeks: u8,   // raw Fx
}
pub type DemandBook = BTreeMap<(Scope, i32), DemandMoments>; // (scope, base good)
pub(crate) fn observe_week(book: &mut DemandBook, units: &BTreeMap<(Scope, i32), i64>, lambda_week: Fx);
pub(crate) fn close_quarter(book: &mut DemandBook, stats: &QuarterStats, lambda_quarter: Fx);
```

H1 rule **[Planner]** (C4). On a week when the cell's level is due, with `n` its period in weeks, `price > 0` and `prev_price > 0`: `d = ln(price) − ln(prev_price)`; weekly observation `x = d / n`; `mean ← λⁿ·mean + (1 − λⁿ)·x`; `var ← λⁿ·var + (1 − λⁿ)·(d − n·mean_old)² / n`; `weeks ← min(52, weeks + n)`. `λⁿ` is `lambda_week.powi(n)`, computed once per level. With `n = 1` this is `ew_update`. A cell without a price is left as it is. The cells are those of `price_cells`, in its order.

H6 weekly: the units of the week per (scope of the seller, base good), counted from the goods records of this turn (the tail of `journal.goods()`, as `closing_sales` reads the tail of the records, `aggregate.rs:1031-1044`); `ew_update(mean_units, var_units, units, λ_week)`; a good with no sale in the week observes 0 once it has an entry. H6 quarterly: from `seller_units` of the closed quarter, `q = Σ units`, `p = Σ value / Σ units`; with `a = ln q`, `b = ln p`: the two means by `λ_quarter`, `cov ← λ·cov + (1 − λ)·(a − mean_a_old)·(b − mean_b_old)`, `var_ln_p` by `ew_update`. A quarter with `q = 0` is skipped.

- [ ] **Step 1: Failing tests**: `a_steady_price_has_zero_mean_and_variance`; `a_price_that_doubles_every_step_has_mean_ln2_per_period` (periods 1 and 4: `mean·n` within 2⁻¹⁰ of `ln 2`, the variance under 2⁻¹⁰); `a_four_week_cell_moves_only_on_its_step` (three non-due weeks leave the three vectors equal); `weeks_stop_at_52`; `no_figure_under_13_weeks`; `variances_are_never_negative` (seeded random prices, 500 steps); `the_demand_variance_of_constant_sales_is_zero`; `elasticity_inputs_have_var_at_least_zero`; `moments_do_not_overflow_at_the_price_limits` (prices 1 and `i32::MAX` alternating: no panic).
- [ ] **Steps 2 to 4:** fail; implement, calling `observe_week` in `finish_week_evidence` after `prices.observe_week` (label `stats/series/prices`) and the demand pass after it (label `stats/series/demand`); pass with Task 1's two tests. Record the priced-cell count of the full-scale world in the report (build only, no run). Commit.

### Task 7: H3, the rate a bond accrues now

**Files:** Create `src/stats/series/yields.rs`. Modify `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/save/series.rs`.

**Interfaces (produces):**

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct YieldHistory {
    pub rate: BTreeMap<i32, Ring>,    // by issuer (a group row, or !nation for a state, as bond_evidence::seat): raw Fx per year
    pub spread: BTreeMap<i32, Ring>,  // over the lowest rate of the issuer's continent that quarter
}
impl YieldHistory { pub(crate) fn close_quarter(&mut self, ctx: &SimContext); }
```

H3 is the rate the issuer's bonds accrue now: the rate at issue of its bonds outstanding, weighted by face, plus the issuer's current spread, so it moves when the spread moves. **It is not a market yield**: no bond market is planned in this package, and the office table and the view name the line "accrual rate", not "yield" (lead's answer 3).

- [ ] **Step 1: Read first.** Read the bond rows (`src/agents/bond_desk.rs`, `src/agents/credit.rs`, `src/agents/credit_system.rs`) and write in the report: the fields of a bond, where its rate at issue is kept, and where the issuer's current spread is computed (the risk premium a new issue of that issuer would pay today). If the engine has no current spread per issuer, stop and report.
- [ ] **Step 2: Failing tests**: `the_best_issuer_has_spread_zero`; `spreads_are_never_negative`; `an_issuer_without_bonds_has_no_point`; `the_rate_moves_when_the_issuers_spread_moves` (no new issue between two quarter ends, the spread raised: the second point is higher by the same amount).
- [ ] **Steps 3 to 4:** implement; pass. Commit.

### Task 8: S1 and S4, the lines, GDP by production and by income

**Files:** Create `src/stats/macro_accounts.rs`, `src/stats/macro_accounts/lines.rs`, `src/stats/macro_accounts/gdp.rs`. Test: `tests/macro_accounts.rs`.

**Interfaces (produces):**

```rust
// lines.rs
pub enum ProductionRole { Output, OwnAccount, Intermediate, ProductSubsidy, Comparator }
pub fn production_role(class: ProductionClass) -> ProductionRole;
pub enum CashRole { Wages, Dividends, ProductTax, OtherTax, Subsidy, FinalHousehold, FinalState, Capital, Intermediate, Financial, Other }
pub fn cash_role(kind: TransferKind, payer: Sector, payee: Sector) -> CashRole;

// gdp.rs: every value in Q16 of the scope's coins (the world in reference coins)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Production { pub output: i128, pub own_account: i128, pub intermediate: i128, pub product_taxes: i128, pub subsidies: i128 }
impl Production { pub fn gdp(&self) -> i128 } // output + own_account − intermediate + product_taxes − subsidies
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Income { pub wages: i128, pub dividends: i128, pub retained: i128, pub distribution: i128, pub net_taxes: i128 }
impl Income { pub fn gdp(&self) -> i128 }
pub fn production(period: &ProductionPeriod, flows: &Flows, nodes: &NodeTable, scope: Scope) -> Production;
pub fn by_industry_gva(period: &ProductionPeriod, nodes: &NodeTable, scope: Scope) -> BTreeMap<i32, i128>;
pub fn income(production: &Production, flows: &Flows, statements: &GroupStatements, scope: Scope, period: Period) -> Income;
```

Production roles **[Planner]**, from the header of `production_accounts.rs` ("list-price and cash-only lanes are workbook comparators and never extra production"):

| Role | Classes |
|---|---|
| Output | `FacilityOutput`, `ConsignedOutput`, `TransportOutput` |
| OwnAccount | `HomeOutput`: households' own-account production, as in the SNA. A line of its own in production and in consumption, at one value (lead's answer 5) |
| Intermediate | `PurchasedInput`, `StoredInput`, `PurchasedAid`, `StoredAid`, `FacilityHaul`, `TransportIntermediate` |
| ProductSubsidy | `ProductSubsidy`, `AidSubsidy` |
| Comparator (not in GDP) | `FacilityListOutput`, `TransportPaid`, `StoredDeliveryQuote`, `DeliveredOffer`, `DeliveryFloatCoins`, `DeliveryBillFace` |

Income **[Planner]**: `wages` and `dividends` are the lanes with `CashRole::Wages` and `Dividends`; `net_taxes = product_taxes − subsidies`, the same two numbers as in `Production`; `retained` is the profit of the scope's disclosing groups after dividends, from their statements; `distribution` is the value added that reached neither wages, dividends, the state nor a disclosing group: `distribution = GDP_prod − wages − dividends − retained − net_taxes`. This is the identity of DEC-142 and of the user's workbook ("output − intermediate use = pay + dividends + retained + distribution margin"): income closes on the distribution margin (lead's answer 1a). The income test therefore **proves the postings, not the margin**: it shows that wages, dividends, retained profit and net taxes are read from the right lanes and add up with the margin to production; it cannot show that the margin itself is right. The office table's note says the margin is the closing line.

- [ ] **Step 1: Survey, in the report.** A table of every `TransferKind` × payer sector × payee sector that occurs in a 2-year free run, with its `CashRole`; and every call site that posts `TransferKind::Tax`, with what the tax is on (C10). A tax on a sale, a purchase, a load or an import is `ProductTax`; a tax on income, profit or wealth is `OtherTax`. If one call site carries both, stop this task and report: no new `TransferKind` is added without the lead (lead's answer 2).
- [ ] **Step 2: Failing tests**: `every_production_class_has_one_role` (over `ProductionClass::ALL`, made `pub(crate)`); `every_transfer_kind_has_a_role_for_every_sector_pair` (no panic, exhaustive match without a wildcard arm in `cash_role`); `gdp_is_the_sum_of_industry_value_added_plus_net_taxes` (`production(..).gdp() == Σ by_industry_gva + product_taxes − subsidies`, every scope, 4 quarters); `world_output_is_the_sum_of_continent_output_at_reference_rates` (as `production_accounts_tests.rs:119-134` does for one class); `a_comparator_class_never_changes_gdp` (add a `FacilityListOutput` observation: `gdp()` equal).
- [ ] **Steps 3 to 5:** fail; implement; pass. Commit.

### Task 9: S2 and S3, real GDP, the deflator and GDP by expenditure

**Files:** Create `src/stats/macro_accounts/real.rs`. Modify `src/stats/macro_accounts/gdp.rs`, `src/stats/series.rs`, `src/stats/save/series.rs`, `src/stats/aggregate.rs`.

**Interfaces (produces):**

```rust
// real.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReferencePrices { pub good_q16: Vec<i64>, pub continent_rate: Vec<i64> } // per good-grade, reference coins; raw Fx
impl ReferencePrices {
    pub(crate) fn from_second_year(base: &PricePeriod, markets: &MarketStore, nodes: &NodeTable) -> Self;
    pub fn is_set(&self) -> bool;
}
pub struct Real { pub gdp: i128, pub deflator: Fx } // Q16 of the scope's reference-year coins; nominal / real
pub fn real(period: &ProductionPeriod, nominal: &Production, prices: &ReferencePrices, nodes: &NodeTable, scope: Scope) -> Option<Real>;

// gdp.rs
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Expenditure { pub households: i128, pub own_account: i128, pub state: i128, pub investment: i128, pub stocks: i128, pub exports: i128, pub imports: i128 }
impl Expenditure { pub fn gdp(&self) -> i128 } // without the valuation line
/// "Valuation and holding gains, spoilage and trade margin not in production".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Valuation { pub spoilage: i128, pub trade_margin: i128, pub holding: i128, pub holding_is_difference: bool }
impl Valuation { pub fn total(&self) -> i128 }
pub fn expenditure(flows: &Flows, production: &ProductionPeriod, stocks: StockChange, scope: Scope) -> Expenditure;
pub fn valuation(production: &Production, expenditure: &Expenditure, losses: &LossPeriod, flows: &Flows, nodes: &NodeTable, scope: Scope) -> Valuation;
```

Reference prices **[Planner]** (C2): the reference year is year 2, the year of the CPI's market basket. For each good-grade, the mean reference-coin quote of year 2 over its cells, weighted by `net_market_demand` (unweighted when no cell has demand; the good's base price at the year's mean rate when no cell was quoted). `continent_rate` is the continent's mean rate of year 2. Set once, when `prices.second_year` is set; saved in `StatsSeries`.

Real GDP: `output^ref − intermediate^ref` with each goods row valued at `(quantity − unpriced_quantity) × reference price`; the nominal value of the same rows gives the goods deflator of the scope and period; rows without a quantity (haul, transport, subsidies) and product taxes are divided by that goods deflator ("at the rates of the reference year"). A scope's real value is in its own reference-year coins (`/ continent_rate`). `deflator = nominal / real`, both over the same rows. `None` before the prices are set, or when real GDP is not above zero.

Expenditure: `households` = lanes with `FinalHousehold`; `own_account` = `HomeOutput`, the same number as `Production::own_account`; `state` = `FinalState` plus the wages the state pays; `investment` = `Capital` (`Construction`); `exports`, `imports` = the scope's lanes against `Sector::S2` with a goods role (zero at world scope); `stocks` = the change of stocks at cost over the period. `StockChange` is the closing less the opening `legal_cost` of `stats::inventory::market_inventory` plus the facilities' input stores, taken at the quarter end; it needs the opening value saved, one `i128` per scope in `StatsSeries` **[Planner]**.

The valuation line (lead's answer 1b). Expenditure is **not forced to zero**. Output is valued at the market price when it is made; a sale may come later at another price, at another node, or never. The office table shows one named line, "valuation and holding gains, spoilage and trade margin not in production", with its parts, built from recorded postings wherever they exist:

| Part | Source |
|---|---|
| `spoilage` | the period's losses at their value when they happened, `loss_evidence` (`LossPeriod::by_good`, the four classes of `office.rs` `loss_table`), negative |
| `trade_margin` | for goods sold by an account that is no producer of them (merchants, dealers, the wholesaler): sale value less purchase value of the units sold, from the goods records and the lots' book cost (`MarketInventory::legal_cost`, `evidenced_cost_of_sales` in `stats/inventory.rs`) |
| `holding` | the gain or loss between the value of a producer's output when made and when sold. Built from postings where a lot carries its value at production; **where it does not, it is the difference** `production.gdp() − expenditure.gdp() − spoilage − trade_margin`, `holding_is_difference` is true, and the table's note says "holding gains: taken as a difference" |

The builder reports in Step 4 which parts came from postings and how large the part taken as a difference is against GDP.

- [ ] **Step 1: Failing tests** in `tests/macro_accounts.rs`, on one free world built once and stepped 3 years, loaded from its save bytes per case (if the run is over 60 s, the tests go to the long gate as `testing.md` says and wait for the user's yes):
  - `gdp_three_ways_agree_at_world_scope`: for every released quarter and year at `Scope::World`, `production.gdp() == income.gdp()` exactly, and `production.gdp() == expenditure.gdp() + valuation.total()` exactly.
  - `the_valuation_line_is_built_from_postings`: `valuation.spoilage` equals the negated sum of the period's `loss_evidence` values, and `valuation.trade_margin` equals the sum computed in the test from the goods records of non-producers; neither is derived from `production.gdp()`.
  - `a_part_taken_as_a_difference_is_marked`: when `holding_is_difference` is true the office table's note holds the text "taken as a difference"; when false, `holding` equals the sum over the lots.
  - `own_account_is_one_value_on_both_sides`: `production.own_account == expenditure.own_account` for every scope.
  - `no_real_figure_before_the_reference_year` (Review Focus 3): every release of years 1 and 2 has `real == None`.
  - `real_gdp_is_the_sum_of_real_industry_value_added_plus_real_net_taxes`: the same identity as Task 8's, in reference prices.
  - `real_gdp_does_not_move_with_the_price_level`: two production periods with equal quantities and every value doubled give equal `real.gdp` and a doubled deflator.
  - `an_empty_scope_has_no_deflator` (Review Focus 5).
- [ ] **Step 2:** Run; fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4: Report the valuation line.** For the 3-year run: each part per year, which parts came from postings, and the part taken as a difference as permille of GDP. If `the_valuation_line_is_built_from_postings` cannot be made to pass (a part has no posting to read), write which posting is missing and **stop**: do not move that part into the difference without the lead.
- [ ] **Step 5:** Pass. Commit.

### Task 10: The release, the office tables and the view

**Files:** Modify `src/stats/macro_accounts.rs`, `src/stats/aggregate.rs`, `src/stats/office.rs`, `src/stats/series.rs`, `src/stats/save/series.rs`, `src/views.rs`. Create `src/views/statistics.rs`.

**Interfaces (produces):**

```rust
// macro_accounts.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroFigures {
    pub production: Production, pub expenditure: Expenditure, pub valuation: Valuation, pub income: Income,
    pub real: Option<Real>, pub money: Option<Money>, pub rates: Option<RealRates>, // Task 11
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroRelease { pub year: i32, pub quarter: u8, pub by_scope: BTreeMap<Scope, MacroFigures> }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroReleases { pub quarters: VecDeque<MacroRelease>, pub yearly: VecDeque<MacroRelease> } // 4 and 10
pub(crate) fn release_due(ctx: &mut SimContext);
/// The one read path: the office table, the view and every later NPC reader.
pub fn published(ctx: &SimContext, scope: Scope, period: Period) -> Option<&MacroFigures>;

// office.rs: Table gains Gdp and MoneyVelocity
// views/statistics.rs
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroView { pub year: i32, pub quarter: u8, pub lines: Vec<MacroLineView> }
pub struct MacroLineView { pub key: &'static str, pub value: String, pub unit: &'static str } // coins | permille | ratio_q16
pub fn macro_release(ctx: &SimContext, scope: Scope, period: Period) -> Option<MacroView>;
```

`release_due` runs last in `finish_turn`. On a turn `t` with `t − lag` a quarter end it computes the release of that quarter for every scope of `stats_history`, and after a fourth quarter the year's, from the yearly evidence. `published` applies `Period::published` (the lag) and nothing else; `office_table` keeps its `can_receive_scope` check for the player. `macro_release` formats the figures of `published` and adds nothing computed: a value is a decimal string of whole coins (Q16 rounded half up), following `tests/js_safe_integers.rs`. The client's type in `web/src/sim/types.ts` is written by Claude after this task, not by the builder.

- [ ] **Step 1: Failing tests** in `tests/macro_accounts.rs`:
  - `a_release_is_not_readable_before_the_lag` (lag 2: `published` is `None` on turns `E + 1` and `E + 2`, `Some` on `E + 3`).
  - `the_view_shows_what_was_published`: for every scope and released period, each line of `macro_release` parses back to the figure in `published`, and `office_table(.., Table::Gdp)` holds the same numbers.
  - `a_release_is_the_same_after_a_save_between_close_and_release` (Review Focus 2): save at `E + 1`, load, step to `E + 3`; the release equals that of the run without the save.
  - `the_release_is_in_the_save`: after `save → load`, `published` returns equal figures without any step.
  - `lag_zero_releases_in_the_closing_turn`.
- [ ] **Steps 2 to 4:** fail; implement; pass with Task 1's two tests. Commit.

### Task 11: S5 and S6, money, velocity, the quantity check, real balances and real interest

**Files:** Create `src/stats/macro_accounts/money.rs`. Modify `src/stats/macro_accounts.rs`, `src/stats/office.rs`, `src/views/statistics.rs`.

**Interfaces (produces):**

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Money {
    pub m0_mean_q16: Option<i128>,          // continents and the world only
    pub m1_mean_q16: i128, pub m2_mean_q16: i128,
    pub velocity: Option<Fx>,               // GDP_nominal / mean(M1); None when M1 is 0
    pub cambridge_k: Option<Fx>,            // mean(M1) / GDP_nominal; None when GDP is 0
    pub real_balances_q16: Option<i128>,    // mean(M1) × 10000 / CPI (year-2 basket)
    pub check: Option<QuantityCheck>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuantityCheck {                  // raw Fx; change on the period before
    pub dln_m: i64, pub dln_v: i64, pub dln_y: i64,
    pub dln_p_deflator: i64, pub residual_deflator: i64,          // dln_m + dln_v − dln_p − dln_y
    pub dln_p_cpi: Option<i64>, pub residual_cpi: Option<i64>,    // the gap of the two price measures
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RealRates { pub inflation: Fx, pub loan_nominal: Fx, pub loan_real: Fx, pub bond_nominal: Option<Fx>, pub bond_real: Option<Fx> }
pub fn money(totals: &RegionalTotals, weeks: u32, gdp_nominal: i128, cpi: Option<i128>) -> Money;
pub fn quantity_check(now: (&Money, &Real), before: (&Money, &Real), cpi: Option<(i128, i128)>) -> Option<QuantityCheck>;
pub fn real_rates(inflation: Fx, loan: Fx, bond: Option<Fx>) -> RealRates; // (1 + i) / (1 + π) − 1
```

Sources: the money means are Task 4's; the CPI is the year-2 basket row of `price_index::table`, through a `pub(super) fn` that returns the number instead of a table row; inflation is the published `π` of the continent (`FinanceState::published_inflation`); the loan rate is the nation's `FinanceState::loan_rate` (a continent and the world take the mean of their nations weighted by `nation_total`); the bond yield is Task 7's lowest of the continent. `RealRates` is published for nations, continents and the world. The quarter's velocity is quarterly (a quarter's GDP over the quarter's mean M1); the year's is yearly.

The first half (levels, `real_rates`) needs no `fxmath`. `quantity_check` needs `Fx::ln` and is built when it has landed; until then `check` is `None`.

- [ ] **Step 1: Failing tests**:
  - `velocity_times_money_is_nominal_gdp` (`velocity.mul` of `m1_mean` is within one coin per 2¹⁶ of GDP; integer rounding only).
  - `k_is_the_inverse_of_velocity` (`k × V` within 2⁻¹² of 1).
  - `m2_is_at_least_m1`, and `m0_is_at_least_m1` at continent and world scope (`M1 = M0 −` the banks' own coins).
  - `no_m0_below_a_continent` and `velocity_is_absent_when_money_is_zero` (Review Focus 4 and 5).
  - `the_quantity_check_closes_with_the_deflator`: for every scope and period with a check, `residual_deflator.abs() <= 256` raw (2⁻⁸: eight `ln` calls at 2⁻¹² each and the rounding of `V` and `P`). It is not asserted for the CPI line: that residual is the gap of the two price measures (spec S5).
  - `fisher_is_exact_at_zero_inflation` (`loan_real == loan_nominal`) and `the_real_rate_falls_as_inflation_rises`.
- [ ] **Steps 2 to 4:** fail; implement; pass. Commit.

### Task 11b: H9, the Okun moments (needs `fxmath`)

**Files:** Create `src/stats/series/okun.rs`. Modify `src/stats/series.rs`, `src/stats/macro_accounts.rs`, `src/stats/save/series.rs`.

**Interfaces (produces):**

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OkunMoments {            // raw Fx
    pub mean_du: i64, pub mean_gap: i64, pub cov: i64, pub var_gap: i64,
    pub last_unemployment: i64, pub trend_ln_y: i64, pub years: u8,
}
impl OkunMoments {
    pub(crate) fn observe_year(&mut self, unemployment: Fx, real_gdp_q16: i128, lambda_year: Fx);
    pub fn coefficient(&self) -> Option<Fx>; // cov / var_gap; None under 3 years or when var_gap is 0
}
pub type OkunBook = BTreeMap<Scope, OkunMoments>;
```

At a year's release, per scope with a real GDP: `u = 1 − employment_bps / 10000` (the year's regional totals); `gap = ln Y − trend_old`; `trend ← λ·trend + (1 − λ)·ln Y` (the first year sets `trend = ln Y`, `gap = 0`); from the second year `du = u − last_unemployment`, and the means, the covariance and `var_gap` are updated as H6's.

- [ ] **Step 1: Failing tests**: `a_steady_economy_has_zero_gap_and_no_coefficient`; `unemployment_that_rises_as_output_falls_gives_a_negative_coefficient` (a hand-made series of 6 years); `no_coefficient_under_three_years`.
- [ ] **Steps 2 to 4:** fail; implement; pass. Commit.

### Task 12: Gate and documents

- [ ] **Step 1:** `tests/stats_series.rs`: `no_float_in_the_statistics_engine`: reads every `.rs` file under `src/stats/` and fails on the tokens `f32` or `f64` outside a `#[cfg(test)]` item. This is the check that no display-only value can reach a save. `tests/macro_accounts.rs`: `two_runs_of_one_seed_publish_the_same` (two builds, 3 years: `MacroReleases` equal) and `releases_are_equal_with_one_and_four_workers`.
- [ ] **Step 2:** Run the pre-push gate of `agent-rules.md` section 4, with `fes-golden check` as rule 13. Record `all 1561 comparisons match; final hash match`.
- [ ] **Step 3:** Report the size of the `stats.history` section of the free world after 3 years before and after this package, and the priced-cell count and section size of the full-scale world at turn 0 (a build, no run).
- [ ] **Step 4:** `Docs/GDD/02_Data_Formats.md`: `stats.history` version 25 and its new parts. `Docs/GDD/systems/SYS_BANKING.md`: the two new office tables and the lines of S1 to S6, with the roles of Task 8.
- [ ] **Step 5 (only with the user's yes):** one instrumented full-scale year for the probe labels of "Expected cost per turn".

---

## Tests of spec section 9: where each runs

| Spec check | Test | Task |
|---|---|---|
| GDP three ways agree at world scope (income exactly; expenditure with the named valuation line) | `gdp_three_ways_agree_at_world_scope`, `the_valuation_line_is_built_from_postings` | 9 |
| Quantity check residual within rounding | `the_quantity_check_closes_with_the_deflator` | 11 |
| Idle reasons sum to 1000 permille | `idle_shares_sum_to_1000` | 4b |
| `HHI ≤ 1000000` | `hhi_is_at_most_one_million` | 5 |
| Equal after save and load | `the_section_is_the_same_after_save_and_load`, `the_release_is_in_the_save` | 1, 10 |
| Two runs of one seed equal | `two_runs_of_one_seed_give_one_section`, `two_runs_of_one_seed_publish_the_same` | 1, 12 |
| No class D value in a save | `no_float_in_the_statistics_engine` | 12 |
| Publication equals what a view shows | `the_view_shows_what_was_published` | 10 |
| SFC residual 0 | kept, not touched | - |
| Fisher index between Laspeyres and Paasche | S7, not in this package | - |

## Not in this package

S7 to S18, F1 to F17 and every decision use (spec build steps 3 second half, 4 and 5); `fxmath` itself (step 1, branch `claude/fxmath`); the move to silver pieces (spec section 12); the client's statistics window. **The two publication times stay** (lead's answer 4): `finance_system::publish` keeps publishing the yearly finance figures at the new year with no lag, while this package's releases follow the office's lag of 2 weeks; bringing `publish` under the office's lag is a later step. **No bond market**: H3 is an accrual rate, not a market yield.

## Self-review

- Spec coverage: H1 Task 6; H2 Task 2; H3 Task 7; H4 Task 3; H5 Task 4b; H6 Task 6; H7 and H8 Task 5; H9 Task 11b; the save step Task 1; S1 and S4 Task 8; S2 and S3 Task 9; S5 and S6 Task 11; publication and lag Task 10; section 9 in the table above.
- H4 and H7 add no state, and H8 and the money aggregates live in records that exist (C5, C7, C8). This departs from the letter of spec section 4 ("all are added") and follows its aim.
- Not verified by this plan: the bond rows (C12), and how much of the valuation line can be built from postings (lead's answer 1b). Both have a read-first or stop-and-report step.

## Settled by the lead, 2026-12-22

The eight open questions of the first draft (`ced8138a`), with the lead's answers as written into the plan. Spec corrections C1 to C13 are accepted; the lead corrects the spec from them.

| # | Question | Answer | Where |
|---|---|---|---|
| 1a | Does income close from recorded series? | It closes on the distribution margin, as DEC-142 and the user's workbook do. The income test proves the postings, not the margin | Task 8 |
| 1b | Does expenditure close? | Not forced to zero. One named line, "valuation and holding gains, spoilage and trade margin not in production", shown in the table; production = income exactly and production = expenditure + the line exactly at world scope; the line is built from postings wherever they exist, and a part that must be a difference is named so in the table's note | Task 9 |
| 2 | Taxes on products | The survey runs first. A call site that mixes a product tax with another tax stops the task; no new `TransferKind` without the lead | Task 8 step 1 |
| 3 | Bond yields | No bond market is planned here. H3 is the rate the bond accrues now (rate at issue plus the issuer's current spread). It is not a market yield | Task 7 |
| 4 | Two publication times | `publish` stays as it is; a later step | Not in this package |
| 5 | `HomeOutput` | In production and in consumption at one value, as a line of its own (own-account production, as in the SNA) | Tasks 8, 9 |
| 6 | Scope of H6 and H8 | Per scope down to the region. Regions are cut only with the lead's yes after Task 12's size report | Tasks 5, 6, 12 |
| 7 | The three `λ` | Config keys marked Draft for the balancing pass | Task 1 |
| 8 | `fxmath` names | Follow the names of `claude/fxmath` once it is pushed | Tasks 6, 11, 11b |

## Open questions for the lead

None.
