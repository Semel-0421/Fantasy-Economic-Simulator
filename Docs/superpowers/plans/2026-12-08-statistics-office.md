# Transfer Journal, Statistics Office and Group Disclosures Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Route every money movement through one recording `transfer`. From the journal, publish:
- the national statistics office's macro tables
- each interest group's financial statements

Investors then judge groups by those statements, and the player may falsify their own groups' statements.

**Architecture:**
- A new `stats` module in `fes-sim` owns:
  - `Account`
  - `TransferKind`
  - the per-quarter `Journal`
  - quarterly aggregation
- Every existing money mutation is moved to `stats::transfer`, in groups of call sites, with the balance identity test passing after each group.
- Office tables and group statements are read-only views built at quarter end on the engine clock. They extend the existing `FinanceState` quarterly cycle.

**Tech Stack:** Rust workspace `engine/` (`fes-sim`, `fes-data`, `fes-golden`).

**Spec:** `Docs/superpowers/specs/2026-12-08-statistics-office-design.md` (Korean `.ko.md`). Read both this plan and the spec. Spec section 13 settles the builder-check questions. Section 14 (final review) overrides sections 6–8 where they differ: disclosure scope, lag, depreciation, red flags, no direct fraud penalties, newspapers.

## Global Constraints

- Every node and agent is computed in full: no LOD, sampling or lumping. Turn time is not a reason to cut recording.
- **No golden-hash verification for now (user, 2026-12-08).** Making every payer and payee explicit will change results anyway. Re-record golden fixtures and pinned hashes whenever a task changes them; hash equality is not a gate. The balance identity test (Task 2) and each task's own tests are the gates.
- The journal and its aggregates never enter the golden hash.
- No old-save compatibility. Bump the save version and drop migration.
- Office tables are macro only, with no per-good or per-facility tables.
  - Scopes: world, continent, nation, region.
  - Quarterly and yearly from year 1.
- Statistics visibility: the player's party or a player facility is at a node of village size or larger inside the scope. World scope is visible from any such node.
- Only groups with shares or bonds outstanding publish statements. Group statement visibility: such a node holds a facility, branch or seat of the group. The player always sees their own groups' true figures.
- Publication appears `statistics.publish_lag_weeks` (default 2) after the period ends.
- NPC groups never falsify. Fraud is player-only, and off with `statistics.fraud_enabled,0`.
- No double books: the journal is never altered. Fraud changes only valuation and classification in the published layer.
- Tests (`engine/`):
  - `cargo test` (use `--release` if debug stalls)
  - `cargo fmt --check`
  - `cargo clippy --all-targets`
- Commits:
  - use `git commit -- <paths>`
  - never stage `Packages/`, `ProjectSettings/` or `Docs/GDD/INDEX.md`
  - another agent shares the checkout
- After editing a merchant job, compare the Burst-like and managed paths before recording hashes.
- Adding a config field means re-recording the fixtures in that task.
  - Tasks 1–6 add no config fields.
  - Task 7 and Task 8 do.

## Review Focus

1. **Partial payments.** "Pay up to what the payer has" must record only the amount moved; a zero amount records nothing. The test is in Task 1.
2. **Absorbed nodes.** `money_ledger::pay_households` redirects to `nodes.core[node]`. The journal must record the core node, or regional tables double-count. The test is in Task 2.
3. **Bankruptcy and seizure mid-quarter.** A group that vanishes still has a final quarter statement, and its seized cash is recorded with kind `Seizure`. The test is in Task 5.
4. **Cross-continent flows.** These are shown as rest of world in each continent's scope and cancel at world scope. The test is in Task 4.
5. **Turn 0.** Before the first quarter ends, `published(group)` returns the opening statement, never a missing value. The test is in Task 6.

---

### Task 1: Accounts, kinds, journal and `transfer`

**Files:**
- Create:
  - `engine/fes-sim/src/stats/mod.rs`
  - `engine/fes-sim/src/stats/account.rs`
  - `engine/fes-sim/src/stats/journal.rs`
- Modify: `engine/fes-sim/src/lib.rs` (add `pub mod stats;`)
- Test: `engine/fes-sim/src/stats/journal_tests.rs`

**Interfaces:**
- Produces:
  - `enum Account`. Variants:
    - `Households(i32 node)`
    - `Merchant(u32)`
    - `Facility(u32)`
    - `Group(i32)`
    - `Noble(i32)`
    - `StateTreasury(i32 nation)`
    - `StateReserve(i32 nation)`
    - `Town(i32 node)`
    - `Float(i32 purse)`
    - `BankReserve(i32 node)`
    - `InternationalReserve(i32 continent)`
    - `Venture(u32)`
    - `Player`
    - `Genesis`
  - `fn sector(&self) -> Sector`, with `Sector` one of S11, S12, S13, S14, S15.
  - `fn node(&self, world) -> i32`
  - `enum TransferKind`. Variants:
    - `Purchase`, `Wage`, `Rent`, `Tax`, `Subsidy`, `Interest`, `Dividend`
    - `ShareIssue`, `BondIssue`, `BondRedeem`, `Loan`, `Repay`, `Deposit`, `Withdraw`
    - `Premium`, `Claim`, `Fee`, `Seizure`, `Transfer`, `Seeding`, `Mint`, `WriteOff`
    - Extend the list during Task 2 when a call site fits none. Each variant carries a doc comment naming its workbook line.
  - `struct Record { payer: Account, payee: Account, amount: i64, kind: TransferKind, turn: i32 }`
  - `struct GoodsRecord { seller: Account, buyer: Account, good: i32, qty: i64, value: i64, turn: i32 }`
  - `Journal` (world resource) with methods:
    - `records()`
    - `goods()`
    - `clear()`
  - `fn transfer(world: &mut WorldState, payer: Account, payee: Account, want: i64, kind: TransferKind) -> i64`. It moves `min(want, payer balance)`, except that `Genesis` and `Mint` are unbounded. It returns the amount moved and records only when that is greater than 0.
  - `fn record_goods(world, GoodsRecord)`

- [ ] **Step 1: Write failing tests** in `journal_tests.rs`:
  - `transfer_moves_and_records`: households of node 0 hold 100; transfer 40 to `Group(0)` as `Wage`. Assert:
    - the households hold 60
    - the group's cash is +40
    - `journal.records().len() == 1`, with amount 40
  - `partial_transfer_records_moved_amount`: the payer holds 30 and wants 50. Assert that 30 is returned and recorded.
  - `zero_transfer_records_nothing`: the payer holds 0. Assert that 0 is returned and there are no records.
- [ ] **Step 2: Run** `cargo test -p fes-sim stats::` and expect FAIL (`stats` is not defined).
- [ ] **Step 3: Implement** the types and `transfer`.
  - Balance access is one private `fn balance_mut(world, &Account) -> &mut i64` per variant, pointing at today's fields (`HouseholdCash.cash`, `GroupTable` cash, `PurseState` float, and so on).
  - Households resolve absorbed nodes as `money_ledger::pay_households` does.
- [ ] **Step 4: Run** `cargo test -p fes-sim stats::` and expect PASS.
- [ ] **Step 5: Commit** `stats/`, `lib.rs`: "Stats: accounts, transfer kinds, journal and recording transfer".

### Task 2: Move every money mutation onto `transfer`

**Files:**
- Modify every money-moving call site. The survey of 2026-12-08 lists these:
  - `agents/production/{mod,job,upkeep,bankruptcy}.rs`
  - `credit_system.rs`, `bond_desk.rs`, `trader_loans.rs`, `bank_seizure.rs`
  - `purses_systems.rs`, `money_ledger.rs`, `contract_system.rs`
  - `merchants/{flow_requests,flow_job,system,aggregate,state,job*,bankrupt}.rs`
  - `ledger.rs` (seeding with `Genesis`/`Seeding`), `ventures.rs`, `subsidies.rs`, `labor_market.rs`, `defense.rs`, `input_store.rs`, `bank_npc.rs`, `state_projects.rs`, `state_spending.rs`, `migration_system.rs`, `investment.rs`, `finance_system.rs`
  - `commands/{trade,travel,bonds}.rs`
  - any other site found by searching for writes to `cash`, `float`, `reserve` and `HouseholdCash`
- Test: `engine/fes-sim/src/stats/identity_tests.rs`

**Interfaces:**
- Consumes: Task 1's `transfer`, `record_goods` and `Account`.
- Produces:
  - Money fields are reachable for writing only through `stats::transfer`. Either make them `pub(crate)` inside `stats`, or add a crate-wide test that searches the source for direct writes. Builder's call; state which in the commit.
  - `record_goods` is called wherever goods change owner: market sale, input delivery, contract delivery and merchant purchase.

- [ ] **Step 1: Write the failing identity test.** `balances_match_journal_every_turn` runs the standard 2-year fixture scenario. For every account and every turn, assert:
  - opening + inflows − outflows == closing
  - the only creation or destruction comes through `Genesis`, `Mint` and `WriteOff`
- [ ] **Step 2: Run it.** Expect FAIL: unrecorded changes are reported with the account named.
- [ ] **Step 3: Move the call sites over in groups:**
  1. production
  2. credit and banks
  3. merchants
  4. state and nobles
  5. contracts and ventures
  6. commands and seeding

  After each group, run `cargo test`. Re-record golden fixtures if they change. Commit each group separately ("Stats: route <group> money through transfer").
  - Map each call to its `TransferKind`.
  - Pay absorbed households to their core node.
- [ ] **Step 4: Check the merchant paths.** Where `transfer` runs inside parallel or job code, use per-worker buffers merged by (account index, sequence). Compare the Burst-like and managed paths.
- [ ] **Step 5: Run the full suite.** The identity test PASSES.
- [ ] **Step 6: Commit** the identity test and any remaining sites.

### Task 3: Quarterly aggregation and saves

**Files:**
- Create: `engine/fes-sim/src/stats/aggregate.rs`
- Modify:
  - `agents/finance_system.rs`: call the fold at `is_quarter_end`
  - save serialisation: bump the version, with no migration
- Test: `stats/aggregate_tests.rs`

**Interfaces:**
- Produces:
  - `enum Scope { World, Continent(i32), Nation(i32), Region(i32) }`
  - `struct Flows`: totals by (payer `Sector`, payee `Sector`, `TransferKind`), plus goods value by (good category, seller sector, buyer sector)
  - `struct QuarterStats { year: i32, quarter: u8, by_scope: HashMap<Scope, Flows>, by_group: Vec<GroupFlows> }`
  - `StatsHistory` (world resource): last 4 `QuarterStats` and ≥10 yearly sums
  - `fn fold_quarter(world) -> QuarterStats`, which clears the `Journal`

Rules:
- Within a continent scope, a flow whose other side is on another continent is counted under the rest-of-world pseudo-sector `S2`.
- Group lines go to the facility node, or to the seat node for group-level kinds (`Dividend`, `BondIssue`, `BondRedeem`, `ShareIssue`).

- [ ] **Step 1: Write failing tests:**
  - `fold_sums_by_scope`
  - `cross_continent_is_rest_of_world_and_cancels_at_world`
  - `group_lines_split_facility_vs_seat`
  - `history_keeps_four_quarters_and_years`
- [ ] **Step 2: Run** and expect FAIL.
- [ ] **Step 3: Implement** the aggregation and save fields.
- [ ] **Step 4: Run** and expect PASS.
- [ ] **Step 5: Commit**.

### Task 4: Statistics office tables

**Files:**
- Create: `engine/fes-sim/src/stats/office.rs`
- Create: `engine/fes-sim/src/stats/visibility.rs`
- Modify: `views.rs` (expose the tables to the UI)
- Test: `stats/office_tests.rs`

**Interfaces:**
- Consumes: `StatsHistory`, `Scope`.
- Produces:
  - `enum Table { GdpProduction, GdpExpenditure, SectorCashFlow, SectorFinancial, Sfc, MoneyVelocity, PriceIndex, Employment, ExternalBalance, GovernmentBalance }`
  - `fn office_table(world, scope: Scope, period: Period, table: Table) -> TableView`, where `Period { Quarter(y, q), Year(y) }`
  - `TableView { rows: Vec<(String, Vec<i64>)> }`, with row labels following the user's workbooks
  - `fn can_see_scope(world, scope) -> bool`: true when a player party or facility is at a node of village size or larger inside the scope; for `World`, at any such node

- [ ] **Step 1: Write failing tests:**
  - `sfc_rows_and_columns_sum_to_zero` (all scopes, one quarter)
  - `gdp_production_equals_expenditure_within_one_coin`
  - `no_table_before_first_quarter_end`
  - `scope_hidden_without_village_contact`
- [ ] **Step 2: Run** and expect FAIL.
- [ ] **Step 3: Implement.** Map the workbook lines (`경제주체별_현금흐름표_오늘설정.xlsx`, `업종원장_부가가치_IO_오늘설정.xlsx`, both at the repo root) to kinds. Write the gaps list into a doc comment at the top of `office.rs`.
- [ ] **Step 4: Run** and expect PASS.
- [ ] **Step 5: Commit**.

### Task 5: Group statements

**Files:**
- Create: `engine/fes-sim/src/stats/disclosure.rs`
- Test: `stats/disclosure_tests.rs`

**Interfaces:**
- Consumes: `QuarterStats.by_group`, `input_store`, bills and contracts receivable, ventures, facility build cost.
- Produces:
  - `struct Statement`, with:
    - `balance`: cash, inputs, receivables, ventures, facilities; bonds, loans, claims due; equity
    - `income`: lines by kind
    - `cash_flow`: operating, investing, financing
    - `period`
  - `GroupStatements` (world resource): per group, the latest quarterly statement, the latest yearly statement and the opening statement
  - `fn true_statement(world, group, period) -> Statement`, with valuations as in spec section 13.1
  - `fn can_see_group(world, group) -> bool`
  - `fn must_disclose(world, group) -> bool`: true when shares or bonds are outstanding
  - `struct RedFlags { receivables_outrun_revenue: bool, input_turnover_falling: bool, quarter_end_spike: bool }` on each `Statement`
  - facilities depreciate straight-line over `statistics.facility_life_years` (default 20), in statements only

- [ ] **Step 1: Write failing tests:**
  - `equity_is_assets_minus_liabilities`
  - `opening_statement_at_turn_zero_counts_seeding_as_capital`
  - `bankrupt_group_keeps_final_statement_and_seizure_is_recorded`
  - `cash_matches_journal_balance`
  - `visible_only_with_presence_or_ownership`
  - `only_groups_with_shares_or_bonds_publish`
  - `depreciation_lowers_facility_value_not_journal`
  - `red_flag_raised_when_receivables_outrun_revenue`
  - `statement_appears_after_publish_lag`
- [ ] **Step 2: Run** and expect FAIL.
- [ ] **Step 3: Implement.** Publish at each quarter end and year end.
- [ ] **Step 4: Run** and expect PASS.
- [ ] **Step 5: Commit**.

### Task 6: `published(group)` read path (still live-equivalent)

**Files:**
- Modify: `stats/disclosure.rs`
- Test: `disclosure_tests.rs`

**Interfaces:**
- Produces: `fn published(world, group) -> &Statement`. It returns the latest published statement, or the opening statement before the first quarter ends. In this task the readers are not switched yet.

- [ ] **Step 1: Write the test** `published_before_first_quarter_is_opening`. Expect FAIL, then implement it and expect PASS.
- [ ] **Step 2: List every reader** that judges a group's finances. Write the list into the doc comment of `published`:
  - share buying
  - `bond_desk` buyers
  - bank lending and seizure checks
  - `list_shares` and `raise` pricing
- [ ] **Step 3: Commit**.

### Task 7: Switch investors to published statements

**Files:**
- Modify the readers listed in Task 6.
- Modify: fixtures and pinned hashes:
  - web bench `expectedHash11`
  - `preview_fullscale`
  - web goldens
  - capture score
  - scenario warm-ups if needed

- [ ] **Step 1: Switch each reader** to `published(group)`. Add a risk premium per raised red flag (`statistics.red_flag_premium_permille`).
- [ ] **Step 2: Run** `cargo test` and re-record the fixtures and pinned hashes.
- [ ] **Step 4: Run the probe** (`.superpowers/sdd/2026-12-06-merchant-algorithm/probe`) on the 2026-12-08 A/B seed set, before and after. Report these, before and after:
  - household income
  - bond defaults
  - lending
  - velocity

  A worse result is reported, not a blocker (spec 13.8).
- [ ] **Step 5: Commit** in its own commit: "Stats: investors judge groups by published statements".

### Task 8: Player accounting fraud

**Files:**
- Create: `engine/fes-sim/src/stats/fraud.rs`
- Create: `engine/fes-sim/src/commands/disclosure.rs`
- Create: `engine/fes-data/src/config/statistics.rs`
- Test: `stats/fraud_tests.rs`

**Interfaces:**
- Consumes: `true_statement`, `published`, `GroupStatements`.
- Produces:
  - `enum FraudMethod { InputStock, BadBills, EarlyContractRevenue, FinancingAsOperating, InsuranceReserve, VentureAtCost }`
  - `PlayerCommand::SetDisclosure { group, method, amount }`, rejected for groups the player does not own
  - `FraudState`: hidden gap per group, carried forward
  - published = true + distortions, capped by the true figure
  - detection: certain on bankruptcy or seizure; a yearly audit chance rising with the gap; a chance from the regional macro mismatch
  - on detection: republish the true statement and emit a `FraudDetected { group }` event for the newspapers (Task 9). No fine, forced crash, credit penalty or guild loss (spec 14.5).
  - config keys, all with `statistics.` prefix:
    - `fraud_enabled` (default 0)
    - `audit_base_permille`
    - `audit_per_gap_permille`
    - `mismatch_permille`

    The builder proposes the values and lists them in the commit.

- [ ] **Step 1: Write failing tests:**
  - `npc_groups_publish_true_figures`
  - `command_rejected_for_npc_group`
  - `distortion_carries_forward_as_gap`
  - `bankruptcy_always_detects`
  - `detection_republishes_and_emits_event_without_penalty`
  - `disabled_equals_honest` (with `fraud_enabled,0`, every published statement equals `true_statement`)
  - `journal_untouched_by_fraud`
- [ ] **Step 2: Run** and expect FAIL.
- [ ] **Step 3: Implement.** Re-record the fixtures for the new config fields.
- [ ] **Step 4: Run** and expect PASS.
- [ ] **Step 5: Commit**.

### Task 9: Newspapers

**Files:**
- Create: `engine/fes-sim/src/stats/news.rs`
- Create: `engine/fes-data/src/config/news.rs`
- Test: `stats/news_tests.rs`

**Interfaces:**
- Consumes:
  - published office tables
  - `published`
  - `RedFlags`
  - `FraudState` gaps
  - `FraudDetected`
  - contract and bankruptcy events
- Produces:
  - `fn is_month_end(clock) -> bool`, with quarters split 4-4-5 weeks
  - `enum Paper { Gazette, Optimist, Pessimist }`, three per continent
  - `struct Article { paper, continent, subject: Option<group>, kind: ArticleKind, sentiment: i32 (−1000..1000), true_item: bool }`
  - `Newspapers` (world resource): the latest issue per paper and continent
  - Gazette: published facts only, `true_item` always true
  - Tabloids:
    - earlier signals
    - their leaning skews sentiment
    - a share `news.tabloid_error_permille` is false
    - a fraud rumour is rolled with chance rising with the hidden gap
  - NPC readers (share buyers, bond buyers, lenders) adjust their view of a group or market by article sentiment: gazette weight 1000, tabloids `news.tabloid_weight_permille` (small default)
  - `fn can_read(world, paper, continent) -> bool`: same rule as `can_see_scope(Continent)`
  - player reading choice stored in player state
  - config keys: `news.tabloid_error_permille`, `news.tabloid_weight_permille`, `news.rumour_per_gap_permille`, `news.leaning_skew_permille`
  - all rolls use the simulation RNG

- [ ] **Step 1: Write failing tests:**
  - `months_align_with_quarters_4_4_5`
  - `gazette_reports_only_published_facts`
  - `fraud_detection_appears_in_gazette`
  - `tabloid_leanings_skew_sentiment_opposite_ways`
  - `tabloid_weight_zero_means_no_market_effect`
  - `rumour_chance_rises_with_gap`
  - `same_seed_same_articles`
- [ ] **Step 2: Run** and expect FAIL.
- [ ] **Step 3: Implement.** Re-record the fixtures for the new config fields.
- [ ] **Step 4: Run** and expect PASS.
- [ ] **Step 5: Run the probe** before and after, with the default tabloid weight. Report the change in share-price and lending volatility.
- [ ] **Step 6: Commit**.

### Task 10: UI windows

**Files:**
- Unity/web UI per `Docs/GDD/08_Windows_Direction.md`:
  - a statistics window (scope → period → table)
  - a group statements window
  - a disclosure command panel for the player's own groups

**Interfaces:**
- Consumes:
  - `office_table`
  - `can_see_scope`
  - `published`
  - `can_see_group`
  - `PlayerCommand::SetDisclosure`
  - `Newspapers`
  - `can_read`

- [ ] **Step 1: Check the windows open.** Add a newspaper window with paper choice. Each window opens only when its visibility function is true. The disclosure panel appears only for owned groups.
- [ ] **Step 2: Verify in the web build** with the Browser pane, at the year 1 Q1 statistics table. Take a screenshot.
- [ ] **Step 3: Commit**.
