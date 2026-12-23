# Statistics history and GDP: build report

Branch `claude/stats-history-build`, draft PR https://github.com/Semel-0421/Fantasy-Economic-Simulator/pull/25.

## Base and method

- Started from `origin/claude/plan4a-impl` at `50378375`. On the lead's message the branch was merged with
  `origin/claude/plan4a-impl` at `6e50253c` (fxmath) after Task 1, commit `31338bb`; from then on Tasks 7 and 14 are built.
- Scratch comparison (in place of the golden gate): a record of the base written with `fes-golden record` outside the
  repository, then `fes-golden check --fixtures <record> --runs --run <name> --until 53` on the branch for
  `Default_Seed1_Living` and `Default_Seed2`. The records of `50378375` and `6e50253c` are byte-identical (`diff -rq`).
  Expected and found after every task unless a section says otherwise:
  `53 comparisons match (stopped early)` and `54 comparisons match (stopped early)`.
- After every task: `cargo fmt --all --check`, `cargo clippy --workspace --all-features --all-targets -- -D warnings`
  (both clean unless noted) and the focused `cargo nextest run` named in the section.
- Not run, by the order: the full default suite, the long gate, replay and committed golden runs, 10/30-year runs, benches.
  So the plan's Task 1 Step 0 (list the base's failing tests and committed fixture checks) was **not** run, and the
  committed fixtures that fail on `STATS_VERSION` 25 are not listed.
- Tests of the tasks were written together with the code; a separate failing run before the code was not recorded.

## Task 1: container, period ring, save version 25 (`19db82c`)

- Built: `StatsSeries` on `WorldState.stats_series`, `PeriodSeries<K, V>` (4 quarters, 10 years), the section after the
  metal years, `STATS_VERSION` 24 -> 25, memory keys `statistics_memory_week/quarter/year` (948/841/794, 1..=999).
- Tests: `cargo nextest run -p fes-sim --all-features -E 'test(/series|sections_before|rollback_leaves|rollback_keeps|old_save|merchant_ownership|production_accounts|journal_archive/)'`
  -> `31 tests run: 31 passed, 1954 skipped`.
- Scratch comparison: 53 / 54 match.
- Departures: `fes-data/src/config/defaults.rs` not touched (the statistics keys take their defaults in `read`, as the
  existing ones do). Version pins 24 -> 25 followed in `tests/old_save.rs`, `aggregate/merchant_ownership.rs`,
  `production_accounts_tests.rs`, `save/journal_archive.rs`.

## Task 2: share price rings and the share index (`14752ad`)

- Built: `series/shares.rs` (`Ring`, `ShareHistory`, 20 quarters, index base 10000), closed in `finish_turn` after the
  statement history under the label `stats/series/shares`; `views::is_listed` made crate-visible and reused.
- Tests: `-E 'test(/series|shares::|rollback_leaves|rollback_keeps|stock_market/)'` -> `42 tests run: 42 passed (4 slow), 1948 skipped`.
- Scratch comparison: 53 / 54 match.
- Departure: the four unit tests of the ring stand inline in `series/shares.rs`, not in a `*_tests.rs` file.

## Task 3: wage rate as a read function (`ef4fb4e`)

- Built: `series/labour.rs` (`WageRate`, `wage_rate`), `office::is_wage` shared with the employment table.
- Tests: `-E 'test(/labour/)'` -> `3 tests run: 3 passed`; with the office tests 7 passed.
- Scratch comparison: 53 / 54 match.
- Departure: the equality with the employment table was checked for the world and every nation only. The reason first
  given here was wrong for regions: a household reads its own region. Final review 1 added every region; a continent has
  no reader the office lets through (`can_receive_scope`), so continents are not compared.

## Task 4: money aggregates per scope (`cd2f564`)

- Built: `MoneyClass` and `Account::money_class`; `MoneyTotals::recompute` takes its skip list from it; twelve new
  fields of `RegionalTotals` with `m1_mean_q16`/`m2_mean_q16`; `finish_week` classes every entry of
  `Account::balances`; term and fund claims come from `views::bank_figures` per private bank (`regional::bank_claims`,
  label `stats/series/money`) and are handed to `finish_week`; `valid_for` checks the new fields.
- Tests: `-E 'test(/regional::|money::|series|office_tests|rollback_leaves/) - test(fullscale)'`
  -> `47 tests run: 47 passed, 1955 skipped` (the nine tests the plan names are in `regional_tests.rs`, `mod money`).
- Scratch comparison: 53 / 54 match.
- Shared files: `agents/finance_system.rs` (the inline list replaced by `money_class`); `credit_system.rs` not touched.
- Statements of the plan that are not so:
  - "the `RegionalTotals` wire in `src/stats/save.rs`": the wire is in `src/stats/price_save.rs`.
  - `finish_week(world, nodes)` has no services, and `bank_figures` needs `Refs`; the claims are therefore computed by
    the caller (`aggregate.rs`) and passed in as a third argument.
- Note: a household's seat is below the region level in the fixture, so the debt test reads the region above it.

## Task 5: the idle log (`b4be94b`)

- Built: `series/idle.rs` (`Outcome`, `IdleTotals`, `IdleWeek`, `IdleLog`); the single and the surveyed job log every
  facility; `close_production` folds the week by (region or node, facility definition); `StatsSeries::finish_week`
  closes the periods in the weekly evidence step.
- Tests: `-E 'test(/production::|input_reach|metal_year|old_save|stats::save::|idle|series|every_capacity/) - test(fullscale)'`
  -> `149 tests run: 149 passed, 1862 skipped`.
- Scratch comparison: 53 / 54 match.
- Departures:
  - The three columns of the job are one struct, `ProductionJob::idle: &mut IdleWeek { outcome, capacity, made }`, not
    three fields: with three the job builders pass clippy's 80-line limit.
  - The generic array wire (`[T; 2]` in `save/metal_year.rs`) became `[T; N]`; its bytes for two items are the same.
  - `ProductionJob::output_worth` existed already in `job/aid.rs`; both paths now use it.
- `idle_permille`: "the last share takes the rounding" is read as the last reason that has idle weeks, so a reason
  without a week is never shown with a share.

## Task 6: seller units in the fold, the input matrix (`0a507d0`)

- Built: `aggregate/sellers.rs` (`Sold`, `SellerUnits`, `hhi`, `Fold::add_seller`), `QuarterStats::seller_units` merged
  in `add_flows`; `OwnerChange::goods` with its wire and range check; `group_row` takes a `Lane`;
  `series/inputs.rs` (`InputMatrix`, `input_matrix`).
- Tests: `-E 'test(/sellers|series|merchant_ownership|reconciliation|aggregate_tests|production_accounts|statement|journal_archive|old_save|rollback|every_capacity/) - test(fullscale)'`
  -> `101 tests run: 101 passed, 1921 skipped`.
- Scratch comparison: 53 / 54 match.
- Departures:
  - The seller units are added in a second pass over the same goods records, not inside `add_goods`: a timer on each
    record would cost more than the work, and the pass is what `quarter_close/seller_units` measures.
  - `seller_units_equal_the_goods_records` reads the closed quarter's records from the journal archive (the live journal
    is cleared inside the step that closes the quarter).
  - `ProductionPeriod::rows_in` was taken out of `by_industry`, so both read one scope rule.
- For the lead: the production accounts give the households the industry -1 (`production_accounts.rs`, `HomeOutput`),
  and the plan gives -1 to goods nobody in the scope made. In the matrix these two share one row. A good is matched by
  its exact graded id.

## Task 7: H1 price and H6 demand moments (`254f8a3`)

- Built: `series/moments.rs` (`step`, `product`, `ln` in Q32), `series/price_moments.rs`, `series/demand_moments.rs`;
  `StatsSeries::observe_week` runs in the weekly evidence step after the price evidence, the quarterly demand close in
  `close_quarter`; `Journal::recorded_node` taken out of the fold with `Lane` moved to `journal.rs`.
- Tests: `-E 'test(/moments_tests|series|rollback|relocation::|merchant_ownership|sellers/) - test(fullscale)'`
  -> `84 tests run: 84 passed, 1954 skipped`; `moments_tests` again after its last edit: `16 passed`.
- Scratch comparison: 53 / 54 match.
- Market cells of the full-scale world (seed 1, build only): 148,442. At 17 bytes a cell the price moments take
  about 2.5 MB of memory and of the uncompressed section.
- Departures:
  - The pair wires `(i32, i32)`, `(i32, i64)`, `(i32, Paper)` became one generic `(A, B)` wire; the bytes are the same.
  - `Scope::exists` is the scope check of `save/validation.rs`, now shared with the series.
- Statement of the plan that is not so: `an_alternating_price_has_positive_variance_and_near_zero_mean` asks for
  `|mean| < 2^-8` with a price that doubles and halves. The mean of moves of +-ln 2 swings for good between
  +-(1 - l)/(1 + l) x ln 2 = +-0.0185 (l = 0.948), and 2^-8 is 0.0039. The rule is built as written; the test starts
  from a steady week and checks the mean against 1.2 times that swing. For the lead: confirm the bound.
- Not covered by a rule: the step of a first observation of a cell whose level has a period above 1 stores `d / n`
  cut toward zero to a raw Q32 step.

## Task 8: H3, the accrual rate and the spread of the issuer (`0bdf137`)

- Built: `BondRate` in `credit_system.rs`; `series/rates.rs` (`RateHistory`), closed with the quarter
  (label `stats/series/rates`); `Ring::closing_quarter` shared with the share series.
- Tests: `-E 'test(/rates_tests|series|rollback|bond|systems_credit|credit_system|credibility_/) - test(fullscale)'`
  -> `185 tests run: 185 passed, 1860 skipped`.
- Scratch comparison: 53 / 54 match.
- Shared file `credit_system.rs`: `BondRate` added; `weekly_accrual` stays as a one-line function over it, because
  C1b's branch calls it from new places (`debt_service.rs`, `fiscal_service.rs`). `service_bond` is unchanged.
  C1b changes `weekly_accrual`'s surroundings, so expect a small textual conflict there.
- Reading of the plan: a ring has no gaps, so an issuer without a bond at a quarter end leaves the table and starts a
  new ring when it borrows again.

## Lead's answers to Tasks 6 and 7

- Task 6: goods from outside the scope have the row `IMPORTS` (-2), the households keep `HOUSEHOLDS` (-1); test
  `home_output_and_imports_have_rows_of_their_own`. The matrix is computed on demand, so no saved layout changes.
- Task 7: the swing bound is confirmed and derived in the test's comment; the cut toward zero of `d / n` is in the doc
  comment of `PriceMoments::observe`.
- Merges left for the end of the build: `plan4a-impl` (merchant facility demand, e8eda355), then C1b when it has joined.

## Task 8b: the road toll has a kind of its own (`035ee21`)

- Built: `TransferKind::RoadToll`, the last variant, **save tag 48**. 47 stays free for the state bond package's
  `CrownGrant` (its branch had not used it yet when this was written). The three posting sites, `leg_issue` and the cash table line
  `상인 통행세` as the plan lists them.
- Failing run first: `a_road_toll_leg_is_no_reconciliation_issue` failed (1 for 0) before `leg_issue` knew the kind.
- Tests: `-E 'test(/payment_tests|aggregate_tests|cash_tables|reconciliation|postings|series|merchant_ownership|severance|lifecycle_tests|succession_tests|toll|arrears|request|disclosure|company_filings|office/) - test(fullscale)'`
  -> `192 tests run: 192 passed, 1858 skipped`. In `payment_tests.rs` only the kind changed, seven times.
- Scratch comparison: 53 / 54 match, world hash included: a pure relabel.

## Task 9: the boundary tables in code (`dacc3cc`)

- Built: `stats/macro_accounts.rs`, `macro_accounts/lines.rs` (`production_role`, `boundary_line`), both exhaustive;
  `ProductionClass::ALL` is `pub(crate)`.
- Tests: `-E 'test(/macro_accounts/)'` -> `4 tests run: 4 passed`.
- Scratch comparison: 53 / 54 match.

Survey of the posting sites (at Task 8b; payer's account and purpose):

| Kind | Site (under `fes-sim/src/`) | Payer | Purpose |
|---|---|---|---|
| `Wage` | `agents/state_spending.rs:39,54` | `BankReserve` | excess to all households; to towns |
| `Wage` | `agents/credit_system.rs:559` | `BankReserve` | a state bond issue passed on to towns |
| `Wage` | `commands/bonds.rs:155` | the payee of the purchase, `BankReserve` for a state | the same for the player's purchase |
| `Wage` | `agents/roads.rs:130` | `BankReserve` | upkeep of a nation's road |
| `Wage` | `agents/roads.rs:146,153` | `Player` | upkeep of the player's road |
| `Wage` | `agents/nobles.rs:312,323` | `Noble` | household service |
| `Wage` | `agents/production/upkeep.rs:201` (unpaid: accrual at 203) | `Facility` | production wages, a part to other nodes |
| `Wage` | `agents/merchants/job.rs:755` | `Merchant` | upkeep of a merchant of its own |
| `Wage` | `agents/merchants/flow_job.rs:705` | flow job's payer | freight wage |
| `Wage` | `agents/merchants/flow_requests.rs:471` | `RequestEscrow` | freight wage of a request |
| `WeeklyWage` | `agents/intermediation/hiring.rs:234,261,356`, `custody/payment.rs:203` | `Merchant`, `Group` | payroll, its arrears and carriage wages |
| `Upkeep` | `agents/merchants/job.rs:752`, `job_freight/payments.rs:185`, `merchants/aggregate/carriage.rs:319`, `intermediation/arrears.rs` (`operating_cost_kind`), `intermediation/relocation/schedule.rs:409` | `Merchant`, `Group` | vehicle upkeep |
| `SurplusLevy` | `agents/labor_market.rs:133,215` | `Merchant` | levy to households |
| `Construction` | `agents/investment.rs:339,898` | `Group` or the founder | expansion and founding |
| `Construction` | `commands/facility.rs:374,443` | the player's account | expansion and change of use |
| `Dividend` | `agents/production/upkeep.rs:106` | `Facility` | to its group, or to households |
| `Dividend` | `agents/production/upkeep.rs:309` | `Group`, or `Households` for an ungrouped facility | to outside holders |
| `Dividend` | `agents/production/upkeep.rs:347` | `Group` | to households or the state |
| `Dividend` | `agents/ventures.rs:76,84,85` | `Venture` | to bank funds, households, the player |
| `Dividend` | `agents/private_banks/shares.rs:638` | `Group` (the bank) | to the bank's holders |
| `Dividend` | `scenario/script.rs:529,537` | `Facility`, `Group` | to the player |
| `Tax` | `agents/nobles.rs:201,211,233,241` (called by the income and share taxes) | the caller's payer | state and noble shares |
| `Tax` | `agents/purses_systems.rs:94`, `economy/pricing/foreign.rs:442` | `Households` | luxury tax |
| `Tax` | `agents/share_income.rs:160` | `NationalCustody`, `BankVault`, `Player` | the player's share income |
| `Tax` | `agents/income_tax.rs:273,312` | `Merchant` | severance tax |
| `Tax` | `commands/travel.rs:411` | `Player` | customs |
| `ShipperToll` | `agents/merchants/job_trip.rs:179`, `job_freight/payments.rs:226,259,267,300,308`, `flow_job.rs:740`, `intermediation/arrears.rs:122` | `Merchant`, `Group`, `Facility` and the flow job's payer | cargo toll |
| `RoadToll` | the three sites of Task 8b | `Merchant`, `RequestEscrow` | |
| `Subsidy` | `agents/strategic_subsidy.rs:84`, `subsidies.rs:378,408`, `state_projects.rs:553,579`, `production/job/{output.rs:625,aid.rs:127}` | `BankReserve` | grants, start cash, product and aid subsidies |
| `Subsidy` | `agents/merchant_membership.rs:163` | `Group` (an association) | support of a member |
| `Subsidy` | `commands/trade/resale.rs:315` | the bid's sponsor | premium |

- No dividend is posted through the exchange.
- For the lead: a state project pays its builders with `Purchase` (`agents/state_projects.rs:156`), and a facility the
  state founds for a subsidy pays its plot with `Purchase` (`agents/subsidies.rs:390`). By the boundary table
  `Purchase` never enters production, so what the state builds is in neither side of GDP. Built as the table says.

## Task 9b: the weekly boundary record (`28286e9`)

- Built: `stats/macro_accounts/record.rs` (`BoundaryFlows`, `record_week`, `line_total`, `PublicWageMarks`); called beside
  `record_carriage_week`, before the week closes. The five posting sites of the reserve's wages mark their records.
- Shared code: `Journal::rates(lane, index, closing)` is the one rate lookup (fold, carriage, record);
  `aggregate::{value_in, region_place}` and `Scope::holds` replace copies in `production_accounts.rs`.
- Tests: focused run with the neighbours -> `217 tests run: 217 passed, 1850 skipped`. The three agreement tests hold exactly.
- Scratch comparison: 53 / 54 match.
- Departures:
  - The lookup is a method of `Journal`, not a `pub(super)` function: it reads the journal's own spans.
  - The marks are checked against the journal in `save.rs`, not in `StatsSeries::valid_for`: the loaded journal is not in the
    world yet at that point.
  - `agents/state_spending.rs`: the two shares go through one helper (`pay_wages`), as clippy forbids the deeper nesting.
- `construction_agrees_with_the_quarter_fold`: the fixture's first quarter has no `Construction` record, so there both sides
  are 0; the quarter made by hand has them, a foreign one too.
- For the merge with C1b: `credit_system.rs` changes in one call only (the bond wages are wrapped in `PublicWageMarks::pay`).

CI: the `engine` check is red on this branch and on `claude/state-bond-c1b` and `claude/merchant-facility-demand` with the same
four tests of `fes-data/tests/config.rs`: the recorded C# config fixture lacks base keys (`bank.deposit_interest_permille`
first). Fixtures are not re-recorded by order; said once on the pull request.

## Task 10: GDP by production and by income (`5de96af`)

- Built: `stats/macro_accounts/gdp.rs` (`production`, `by_industry_value_added`, `income`, `memo`), read functions only.
- Tests: all twelve of the plan, in `stats/macro_accounts_tests/gdp.rs`; `-E 'test(macro_accounts)'` ->
  `29 tests run: 29 passed`.
- Scratch comparison: 53 / 54 match.
- Departure: the tests of Tasks 10 to 12 are child modules of `macro_accounts_tests.rs`, one per source file, so that the
  file does not grow past reading.
- Step 4 (the lines of a 3-year free run) was not run: it is a long run that needs the user's yes.

## Task 11: real GDP and the deflator (`1b26005`)

- Built: `stats/macro_accounts/real.rs` (`ReferencePrices`, `real`, `real_goods_output`), saved as `StatsSeries::reference`
  and set in `close_quarter` when the year ring's newest year is year 2.
- Tests: all twelve of the plan (`macro_accounts_tests/real.rs`), the 3-year one included (30 s); the focused run with the
  neighbours -> `140 tests run: 140 passed, 1950 skipped`, the two runs over a year apart from it, both passed.
- Scratch comparison: 53 / 54 match.
- Choices the plan leaves open:
  - A good whose mean price is below one raw unit counts as one without a reference price: a price of 0 would drop it.
  - The lines that are deflated by the ratio are converted as two sums (output, intermediate), so each side is divided once.
  - A deflator below zero (nominal GDP below zero with a real one above) gives no real figure, as a deflator of zero does.

## Task 12: money, velocity, real balances and real interest (`654b5dd`)

- Built: `stats/macro_accounts/money.rs` (`money`, `published_inflation`, `real_rates`);
  `price_index::second_year_index` gives the year-2 basket index as a number, and the price table reads it.
- Tests: all twelve of the plan (`macro_accounts_tests/money.rs`) with the office and price-index tests ->
  `19 tests run: 19 passed`.
- Scratch comparison: 53 / 54 match.
- Note: the identity checks run on the fixture's scopes with a GDP of 0 or more. A division cuts towards zero, so the
  plan's one-sided bound cannot hold for a negative GDP.

## Task 13: the store, the read function, the office tables and the view (`4d20298`)

- Built: `MacroStore`, `close_period` and `published` in `stats/macro_accounts.rs`; the close in `macro_accounts/close.rs`;
  the lines of the tables and the view in `macro_accounts/release.rs`; `Table::Gdp`, `Table::MoneyVelocity`;
  `views/statistics.rs` (`macro_release`). `Period::{key, released}` hold the release arithmetic for both read paths.
- Tests: the eight of the plan in `tests/stats_series.rs`, the rollback test with a hand-made figure, and the office, price,
  visibility and series tests -> `60 tests run: 59 passed, 1 failed`; the failure was the hand-made period of the rollback
  test, dated before a period the fixture had closed. After the fix `-E 'test(rollback)'` -> `13 tests run: 13 passed`.
- Scratch comparison: 53 / 54 match.
- Choices and departures:
  - The close splits the rows by scope once, and prices the basket for all scopes in one pass. Calling the per-scope
    functions on the whole period would read every row once per scope.
  - A period of which a part was not observed (a save of an older version, loaded in mid-period) gets no figures.
  - The world's loan rate is the mean of all nations by M1 in reference coins at the closing exchange rates; the plan names
    the reference coins only for inflation and the bond rate, and a sum of M1 in different coins has no meaning.
  - `MacroLineView::unit` has a fourth value, `units`, for the two counts of units without a price: they are neither coins,
    permille nor a ratio. **For the client's type in `web/src/sim/types.ts`.**
  - No actor may read the tables of some continents (an actor must work in one continent only), so there the test compares
    the view alone.

## Task 14: the quantity check and the Okun moments (H9) (`56d04a4`)

- Built: `money::quantity_check`, called by the close for every scope with real figures in this period and the one before;
  `stats/series/okun.rs` (`OkunMoments`, `close_year`), stepped at the yearly close; the check rows in the money table and
  view; `moments::pair_step`, shared by the demand moments (H6) and H9.
- Tests: `macro_accounts_tests/quantity.rs` with the series, rollback, moments, office and view tests ->
  `69 tests run: 69 passed`.
- Scratch comparison: 53 / 54 match.
- Note: the tolerance of the closing residual is the error of eight logarithms plus what cutting the stored velocity and
  deflator to `Fx` moves their logarithms; a small velocity makes the second part the larger one.

## Task 16: gate and documents (`f23b746`)

- Built: `no_float_in_the_new_statistics_code`, `two_runs_of_one_seed_publish_the_same`,
  `figures_are_equal_with_one_and_four_workers`; `02_Data_Formats.md` (version 25 and its parts); `SYS_BANKING.md`
  (the two tables, the boundary tables, what GDP leaves out).
- Tests: `-E 'test(stats_series)'` -> `14 tests run: 14 passed`.
- Scratch comparison: 53 / 54 match.
- Step 2: only formatting, clippy, the focused tests and the scratch comparison were run. The full default suite was not
  run, by order; so there is no list of fixture failures yet.
- Step 3, sizes in bytes (seed 1; base = `6e50253`):

| Section `stats.history` | Free world, 156 turns | Full scale, turn 0 |
|---|---|---|
| Before this package | 4,332,722 | 73,607,086 |
| After | 4,705,715 (+8.6%) | 80,896,133 (+9.9%) |
| of it H1, price moments | 55,330 | 2,523,526 |
| of it H8, seller rows in the quarter and year records | 124,527 (4,443 rows) | 3,831,619 (136,823 rows) |
| of it H6, demand moments | 22,625 (387 rows) | 174,263 (2,957 rows) |
| of it H5, idle reasons | 70,192 | 282,274 |
| of it H2, shares | 25,732 | 355,516 |
| of it published figures | 39,853 | 42,553 |
| of it boundary, rates, Okun and the rest | 22,071 | 48,582 |
| rest of the growth (other records) | 12,663 | 30,714 |

  Market cells at full scale: 148,442, of which 115,250 are priced. Turn 0 is after the prehistory; the rings are not full
  there. H8 is the largest part at full scale and H6 is small: the lead decided that both keep the region scope.
- Steps not run, moved to the M3 join by the lead: Step 5 (an instrumented full-scale year) and Task 10 Step 4 (the 3-year report).
- `coinage_report`, `finance_report` and `metals_report` were not touched.

## Merge of `claude/plan4a-impl` at `584eba0` (merchant facility demand and state bonds C1b)

Conflicts, all with both sides kept:

| File | Resolution |
|---|---|
| `agents/credit_system.rs` | The A3 check of a sale stands before the marked public wage |
| `agents/finance_system.rs` | `money_class` stays the one list of accounts that are no loose cash |
| `agents/production/job.rs`, `production/mod.rs` | `idle` and `facility_lack` side by side; `bid_for_inputs` takes the output value and notes the lacks |
| `stats/journal.rs`, `stats/save.rs` | `CrownGrant` keeps tag 47, `RoadToll` 48 |

Where each new case was placed:

| Case | Place | Why |
|---|---|---|
| `CrownGrant` | no line | a move between two purses of the state |
| The pledge (`InternalFunding`) | no line, as before | the same |
| `DebtFund`, `CrownPurse` as payer of a wage | company wages, with the other accounts that pay none | no code posts one; only the wallet's wages are government output |
| `CrownPurse` as payee of a dividend | dividends (final) | the crown now receives the state enterprises' dividends that went to the wallet before |
| `DebtFund` as payee of a dividend | company dividends, with the accounts that receive none | no code posts one |
| `DebtFund`, `CrownPurse` in the money totals | `MoneyClass::BankOwn`, as the wallet | the state's own coins are in neither M1 nor M2 |
| `RoadToll` in `fiscal::receipt_class` | `Tax`; the set in `every_kind_has_a_decided_class` has it | the plan's "Other lanes" |

- `money_class` had a `_` arm that would have counted both new purses as money without a compile error. The arm now names
  every account.
- Tests changed for the new rules: the state bond of `macro_accounts_tests.rs` gets expected tax to borrow against (A3),
  and `rates_tests.rs` runs `DebtServiceSystem`, which now accrues a state bond. New test:
  `a_crown_grant_has_no_line_and_the_states_purses_hold_no_money`. Two test helpers lost a line for clippy's limit.
- Checks: format and clippy pass. Statistics, fiscal, debt, credit, finance and preview tests -> `408 tests run: 404 passed,
  4 failed`, the four being those bond tests; after the fix the macro account, rate, production job, input reach, fiscal
  state and series tests -> `186 tests run: 186 passed`.
- Scratch comparison against a new record of `584eba0`: 53 / 54 match, so the package changes no behaviour on the merged base.
- The full default suite was not run; it waits for the lead's order.

## Open questions for the lead

None.

## Final review 1

Every finding was reproduced on the code of `b279f51` before a line of it was changed. The new tests were run there
first: `127 tests run: 106 passed, 21 failed`. "Failed before" below means in that run. All eleven findings are taken
as the lead called them; none is refused.

| # | Taken | Change | Tests, and what they did before |
|---|---|---|---|
| 1 | yes | `shares.rs` reads `share_capital::outstanding` | `a_facility_founded_after_the_counts_were_fitted_has_the_starting_count`: failed (index 343 of 343) |
| 2 | yes | `money_valid`: no negation, bound `MAX_SUM_Q16`, the four classes sum to the coins held | `money_classes`: failed (negate overflow, 5 cases loaded) |
| 3 | yes | `IdleTotals::valid`: sums in `i128`, counts leave room for the annual sum and the permille, no count without a week, no output without a run | `idle_weeks`: failed (add overflow, 3 cases loaded) |
| 4 | yes | see below | `published_figures` (11 cases loaded), `boundary_flows` (6), `public_wage_marks` (1), `bond_rates` (3), `price_moments` (4), `demand_moments` (4), `okun_moments` (5), `seller_units` (3): all failed |
| 5 | yes | `year.complete()` | `an_incomplete_reference_year_sets_no_prices` (starts at turn 91): failed |
| 6 | yes | velocity `None` below zero GDP; `real_rates` in `i128`, `None` when a rate does not fit | `velocity_and_k_are_absent_when_gdp_is_negative`, `a_real_rate_that_does_not_fit_is_absent`: failed |
| 7 | yes, both | see below | two equality tests; they compare old and new figures, so they passed before |
| 8 | yes | tests only | see below |
| 9 | as called | documents only | - |
| 10 | yes | the weight keeps Q32 coins; checked product and sum in `mean` | `money_under_one_coin_still_weighs`, `a_mean_past_the_range_is_absent`: failed |
| 11 | yes | checked product; splits restated | `an_index_past_the_range_is_held_at_its_end` (overflow), `a_bonus_issue_alone_leaves_the_index` (4999), `a_consolidation_alone_leaves_the_index` (20001): failed |

**Finding 4, the validators.** One bound for stored sums, `aggregate::MAX_SUM_Q16` (2^111; whole coins have it over
again 16 bits lower), and one for the moments, `moments::valid_moments` (no logarithm of an `Fx` reaches 64). Rules added:
- published figures: every amount within the bound, GDP by income equals GDP by production, real GDP and deflators above
  zero, M2 not below M1, M0 only for a continent or the world, no rates on a region, no negative velocity, k or units;
- boundary flows: no row before a week is counted, no negative row but the company tax (a refund), totals in bound;
- public wage marks: every marked record is a public wage record of the journal;
- bond rates: rate and spread start in the same quarter, have the same length, and the spread is not above the rate;
- price, demand and Okun moments: in bound, zero when nothing was observed; unemployment within 0 to 1;
- real balances within the bound (a case added after the failing run, so it was not seen to fail);
- seller units: value not negative, units and value leave room for the annual sum.
The tests are table-driven in `src/stats/save/refusal_tests.rs`. `shares_and_reference_prices` and the control
`a_negative_company_tax_loads` passed before: those cases were already right.
`a_save_with_an_overdrawn_account_loads` was changed: its hand-made debt now moves the coins held with it, as the
partition rule requires.

**An additional defect, found while testing finding 3.** Production logs its week before the week is counted. A hiring
rollback in the first week of a quarter therefore reads idle rows with zero counted weeks, and the validator refused
them: the restore returned an error and the turn would have failed. `read_section` now takes `mid_turn`, true for rollback
points and false for saves, and only saves are held to "no count without a week".
Test: `a_rollback_in_the_first_week_of_a_quarter_restores_the_idle_log`, failed before.

**Finding 7, cost.** `second_year_indices` keeps two running sums per scope in one pass over the price cells.
`bank_claims` is one pass over the tables with each share priced once (`fund::fund_values`, about 40 lines, and about
15 in `regional.rs`). Tests: `the_indices_of_one_pass_are_those_of_each_scope` and `claims_are_the_figures_of_each_bank`
(equal to `views::bank_figures` for every private bank, a short sale included). The time saved was not measured.

**Finding 8, tests.** `check_release` now also covers quarter 2 of year 3, with all four units and every line of
`Table::MoneyVelocity`. `why_a_facility_stood_idle` covers `Unprofitable`, `NoCash`, `NoDemand` on both job paths.
The wage bill test includes every region. `a_nation_without_markets_has_figures_of_zero_and_no_ratio` adds an empty
nation to the map and plays 105 weeks. Its first form failed on a wrong expectation of mine, not on the code: where such
a scope holds coins, velocity is 0 (no output over some money) and not absent; it is absent when there is no money.

**Finding 9, documents.** `SYS_BANKING.md` now says that velocity and k have no figure below zero GDP, and that state
building and plot costs paid as a purchase stay outside construction, and why. `web/` is not touched: for the refit after
M3, `MacroLineView::unit` has a fourth value, `"units"`. H6 and H8 keep the region scope.

**Finding 11, splits.** The engine tells them apart: `ShareCapital.records` marks `BonusIssue` and `Consolidation`. The
index values last quarter's shares, restated by the split factor, at this quarter's prices. A paid issue, a buy-back or a
write-off in the same quarter does not count as a split. The tests use the real desk and allow 1 percent, since a price
is a whole coin.

**"53 of 54".** No comparison fails. The two numbers belong to two runs: `Default_Seed1_Living` has 53 comparisons and
`Default_Seed2` has 54 (it also records turn 0). All 53 and all 54 match, again after this change.

**Checks.** `cargo fmt --all --check` and clippy clean; package tests `484 tests run: 484 passed, 1806 skipped`; both
scratch comparisons match.

**Full default suite: not run.** It was started once on `41fbf36` and stopped on the lead's order after about 200 of
2315 tests, none failed up to there; there is no summary line. It waits for the second review. By the user's new rule the
scratch comparison is run once more, right before the join, on the lead's word, against a base recorded anew from
`origin/claude/plan4a-impl` as merged into this branch; the matches above are from before that merge.
CI on `41fbf36`: `engine` fails on the four C# fixture tests in `fes-data/tests/config.rs` only
(`effective_values_match_csharp`, `fields_match_csharp`, `hash_matches_csharp`, `missing_key_takes_default`), as before.

## Final review 2

Code `304e7a3`, then the merge of `claude/plan4a-impl` at `17fac48` (bond desk rounding) `877679b`. The new tests were run
on the code of review 1 first: "before" is that run.

| No | Done | What changed | Tests, and what they did before |
|---|---|---|---|
| 1 | yes | a week that made a unit is a run week (`IdleTotals::record`) | `a_unit_made_without_capacity_is_a_run_week`, through the real job on both paths: failed (47 units, no run week, refused) |
| 2 | yes | `Since::read` and `back`: checked, ends at a record whose count before or after is not above zero; sums saturate; a value that does not fit leaves the facility out of the index | `records_no_desk_wrote_neither_panic_nor_turn_the_index`: failed (subtract overflow; its later cases were therefore not seen to fail) |
| 2 | yes | `ShareCapital.records` had no check at load. Added: known issuer kind, issuer not negative, known change, amounts within `i64::MAX / 4` | `a_record_no_desk_wrote_is_refused`: failed |
| 3 | yes | `Since::Cancelled`: a write-off in the quarter drops the old price and count; the facility starts a new ring and is in the index from its second point | `a_write_off_makes_a_new_listing` (both orders, and a write-off alone): failed (index 20000) |
| 4 | yes | one factor in `i128`, in lowest terms, checked, applied once | `splits_that_cancel_out_leave_no_rounding`: failed |
| 5 | yes | checked sums in `real`; no figure outside `Real::HELD` | `real_gdp_past_the_bound_is_absent`: failed (add overflow; its second case, past the bound, was not reached) |
| 6 | yes | both rules added, see the table | `idle_weeks`, two new cases: loaded |
| 7 | not taken | waits for the lead's word | - |
| 8 | partly, as called | `r.turn <= turn`; the tighter assertion in `money.rs` | `a_split_outside_the_quarter_is_not_applied`: failed (turn 26); the assertion passed before |
| 9 | yes | the engine can produce it, so both `held` rules are gone; the partition bounds `held` | `a_region_in_net_debt_for_a_week_is_accepted`, `finish_week` twice: failed |

**Why a run week (1).** The alternative, allowing units without a run week, would leave output that no week explains.
A facility that made goods ran. The week counts as a capacity week and as a run week, so utilisation, which counts weeks,
stays within 1000 permille; its capacity units add 0.

**On 8.** The reason given for not adding a `RealRates` rule does not hold: when the bond's real rate does not fit,
`real_rates` gives `None` for all of `RealRates`, so `bond_nominal: Some, bond_real: None` is never written. No rule was
added, as ordered.

**The validator rules, each asked "can the running engine break it?"**

| Rule | Can the engine break it? | Now |
|---|---|---|
| idle: units made need a run week | yes, capacity rounded to 0 | kept, true by construction after 1 |
| idle: capacity units need a capacity week | no, `record` adds both together | new |
| idle: no rows in a period of 0 weeks | only at a rollback point inside a turn | new, not asked there (`mid_turn`) |
| idle: capacity weeks = run + idle weeks; counts not negative and in bound | no, one step adds both sides | kept |
| boundary flows: no rows in a period of 0 weeks | no, rows are written in `finish_turn` just before the week is counted | kept |
| boundary flows: only the company tax is negative | no, a record's amount is above zero and only refunds are negated | kept |
| boundary flows, production rows: totals in bound | not in practice; it takes more than 2^26 records a week, each at the end of `i64` | bound now per week counted; production rows use `MAX_SUM_Q16` too, so that loaded rows cannot give a figure that will not load |
| wage marks: every marked record is a public wage | no, all three callers post `Wage` from the national wallet and `transfer` writes that one record | kept |
| money classes: not negative, debts not positive, close not above the sum | no, balances and debts are classed one by one | kept, bound per week counted |
| `held` = the classes together | no, integers throughout | kept |
| `held` not negative, close not above the sum | yes, net debt | dropped |
| figures: every amount in bound | a figure adds up several sums, so it could pass the old bound | widened to `MAX_FIGURE_Q16`, 16 times a stored sum |
| figures: GDP by income = by production | no, the closing line is the difference | kept |
| figures: M2 not below M1, M0 only with an issuer, no rates on a region, no negative units, velocity or k | no, by construction of the writers | kept |
| figures: real balances in bound | yes, a very small CPI | kept, the writer now leaves such a figure out |
| figures: real GDP above zero and in bound, deflators above zero | the upper bound, yes | kept, the writer now filters by the same range |
| rates: both rings start together and have one length | no, pushed and dropped together | kept |
| rates: spread within 0 to the rate | yes, an interest setting below zero | widened: spread not negative |
| moments: means within the logarithm's range | no, a step is a weighted mean of values in it | kept |
| price moments: greatest variance | yes, a changed cadence | dropped, only "not negative"; `step` holds any value |
| demand and Okun: covariance and variance in bound | no, one deviation is under 128 and the steps are weighted means | kept |
| price, demand: zero when nothing was observed | no, the counter grows with the first observation | kept |
| Okun: at least one year | yes, `close_year` makes the row before real GDP is found not to fit | widened: or an untouched row |
| Okun: unemployment within 0 to 1 | yes, an employment setting above everyone | widened to the logarithm's range |
| seller units: value not negative, room for the annual sum | no | kept |
| share prices above zero, index not negative, reference prices above zero | no, `share_price` gives at least 1 coin and `Priced::price` leaves out what is not above zero; the index is held in range | kept |
| share counts within 0 to `i32::MAX` | no, the engine's own counts are `i32` | kept |
| share records at load | no, the desk writes only these kinds, and coins and shares far below the bound | new |

`unusual_states_of_the_engine_load` holds the four widened cases (all four refused before). The cases of
`refusal_tests.rs` that asked for the dropped rules are gone or changed. `every_week_of_a_played_world_is_accepted` asks
all validators in each of 110 weeks and loads the saves around the quarter ends; it passed before too, as the fixture
does not reach the odd states.

**Checks.** After the merge: `cargo fmt --all --check` and clippy clean; package tests
`494 tests run: 494 passed, 1823 skipped`. No full suite and no scratch comparison, as ordered.

## Final review 3 and closing checks

Code `5537eb0`, then the merge of `claude/plan4a-impl` at `00ddbdb` (`b334887`, the two decision logs only).

| No | Done | What changed | Tests, and what they did before |
|---|---|---|---|
| 1 | yes | `labor.base_/min_/max_employment_permille` are refused outside 0 to 1000, and min above max; Okun unemployment is 0 to 1 again | `employment_settings_are_shares_of_the_people` (`fes-data/tests/config.rs`): failed at 1100, the first case; `okun_moments`: two cases loaded |
| 2 | yes | `Since::read` gives `Cancelled` when the count after or before a change is 0; it still ends at a negative count | `shares_that_are_all_gone_make_a_new_listing`, with the case of the review: failed; `the_desk_consolidates_a_company_to_no_shares`, through the desk: fails with the new rule taken out |
| 3 | yes | the two tests set last quarter's price to one coin and expect the index to follow today's price in full, with two points in the ring | they pass before and after, as the code was right; both fail when the facility is left out of the index |
| 4 | yes | comment on `utilisation_permille` | - |

**One setting more than ordered (1).** `labor.response_permille` is held to 0 to 1000 as well. The rate moves by
`response * (target - rate)`; above 1 it steps past its target, so employment could still pass everyone with the other
three in range, and the same rule would refuse the save. The helper for bounded permilles reads an `i32` and records the
plain number, which would change the recorded value and so the config hash. `share` in `labor_tax_and_defense.rs`
therefore reads with `Reader::permille` and checks the range after it.

**Correction of the table in "Final review 2".** The rule `0 <= employed_sum_q16 <= population_sum * ONE` of
`RegionalEvidence::valid_for` was missing there. Could the engine break it: yes, with employment settings above everyone.
Now: kept, and true because the settings are bounded where they are read. The row "Okun: unemployment within 0 to 1" is
back to the same answer: kept.

**For the lead.**
- *A company can be consolidated to 0 shares.* The weekly step calls `Desk::regroup_due`, which calls `regroup` for each
  facility. When the holders outside have any value and the price times `share.regroup_ratio` (default 10) is not above
  the reference price, it calls `consolidate`. `consolidation_plan` floors each holding on its own and adds up what is
  kept; nothing asks for `plan.after > 0`. With 51 own and 49 household shares two consolidations give 9 and then 0. The
  test drives `Desk::consolidate` directly with a company that has the coins; I did not play a world into that state
  through `regroup_due`. The desk is not changed.
- *Balancing list: utilisation of a facility whose capacity rounds to 0.* It is counted only in the weeks it makes
  something, so it reads 1000 permille (in the test 47 run weeks of 180 facility weeks) and lifts a row it shares with
  others.

**Closing checks**, all on `b334887` (later commits change this report only).

- a. `cargo fmt --all --check` and clippy clean; package tests `495 tests run: 495 passed, 1823 skipped`.
- b. `origin/claude/plan4a-impl` at `00ddbdb` merged: decision logs only.
- c. Scratch comparison, once, base recorded anew from a scratch checkout of `00ddbdb`, to week 53:
  `Default_Seed1_Living` 53 comparisons match, `Default_Seed2` 54 comparisons match.
- d. `cargo nextest run --workspace --all-features --no-fail-fast`, once, default profile:
  `Summary [ 650.508s] 2344 tests run: 2343 passed (4 slow), 1 failed, 113 skipped`.

The one failure:
`fes-sim agents::bank_system::statistics_tests::foreign_foreclosure_requires_funded_exchange_for_each_sale`,
`assertion left == right failed: Venture funding 1, left: 3, right: 2` (`bank_statistics_tests.rs:419`).

It is not from this package and not a fixture hash. The same test fails with the same message on `00ddbdb` without this
branch, and passes on `742ff2f`, `584eba0` and `5037837`. The only engine change between `742ff2f` and `00ddbdb` is the
bond desk rounding (`5d17ab3`). It is not repaired here: it belongs to that package. Whether the rounding or the
expectation of the test is wrong was not looked into.

No fixture hash test failed in this run: the C# parity tests are outside the default profile. CI runs them without
nextest, and `engine` fails there on the same four of `fes-data/tests/config.rs` as before.
