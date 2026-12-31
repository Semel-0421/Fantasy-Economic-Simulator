# Statistics History and GDP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Date: 2026-12-22. Status: **for the user's approval. Four independent code reviews were checked in the code and written in (sections "What the review changed", "Review 2: answers", "Review 3: answers", "Review 4: answers"), with the answers of the lead and the user. Not yet approved by the user.** Korean copy: `2026-12-22-statistics-history-and-gdp.ko.md`.

**Goal:** Record the new history H1 to H9 with one save step, and publish GDP by production and by income, real GDP and the deflator, M1, M2, velocity and the quantity check, real balances and real interest as integer figures that NPCs and the player read from the same place. GDP by expenditure (S3) is **not built here**: it cannot be built from what the engine records without a balancing line. It is named as a later package ("Not in this package").

**Architecture:** New history is kept beside the existing evidence of the statistics section (`WorldState`, outside the world hash) in one container, `StatsSeries`. Where an existing record already carries the data, the series is a field or a read function on that record and no second copy is made. The macro figures of a period are computed once, in the turn that closes the period, from evidence that is complete at that moment, and stored; one read function applies the office's lag, and the office table, the view and any NPC reader all go through it.

**Tech Stack:** Rust; crates `fes-core`, `fes-data`, `fes-sim`; `cargo nextest`.

**Spec:** `Docs/superpowers/specs/2026-12-22-statistics-and-forecast-formulas-design.md` (approved 2026-12-22), sections 1 to 6, 9, 10: build steps 2 and 3. The earlier design `Docs/superpowers/specs/2026-12-08-statistics-office-design.md` stays in force. A builder reads both.

**Base:** `origin/claude/plan4a-impl` at `50378375`, which holds Plan 4c C1. (The first three reviews read `64f948b9`.) Every path is under `engine/fes-sim/` unless it starts with another folder. Line numbers were read at the base.

**Marks:** **[Planner]** is a choice of this plan where the spec is silent or wrong about the code; the lead or the user may correct it. **[Draft]** is a balancing value.

## Global Constraints

- **Purpose rule (spec section 7).** A figure an NPC may use is the published one, and the player sees the same figure in the same turn. This package publishes; it adds no decision use. No agent code reads `StatsSeries` here, and the stored macro figures are private to `macro_accounts`: `published` is the only way out.
- **Class G only in the new code.** Everything this package stores is `i64`, `i128` or raw `Fx` (Q47.16). No `f32` or `f64` in `src/stats/series/` or `src/stats/macro_accounts/`. Display-only values are made in `src/views/statistics.rs` or the client and are never read back.
- **Unit-free.** No constant assumes gold or silver. The move to silver pieces is spec section 12 and is not in this package.
- **No behaviour change.** No coin moves, no price changes, no RNG draw. The proof is the scratch comparison of the next rule: if a hash moves, stop and report.
- **The scratch comparison, in place of the committed golden gate.** Hash equality against the committed fixtures is no gate (user, 2026-12-08), and they are already red at the base, so this plan does not use rule 13. Before Task 1 the builder records the runs of the base commit into a scratch folder outside the repository, which is never committed. After **every** task, before its commit, the world hash and every section hash of every turn equal that record; `stats.history` is in neither. It runs after every task because evidence outside the hash does feed behaviour: published employment is read by `src/agents/migration_system.rs:107-127`. **Runs and length:** `Default_Seed1_Living` (seed 1, the shipped start) and `Default_Seed2` (seed 2, the flat start), 53 turns each: 52 turns hold four quarter ends and one year end, and the 53rd is the first turn after the year's close.
  - Record, in `engine/` of a worktree of the base commit, with its own data: `cargo run --release -p fes-golden -- record --fixtures <scratch> --runs --run <name> --until 53 --data ../data/free`.
  - Compare, in `engine/` of the branch: `cargo run --release -p fes-golden -- check --fixtures <scratch> --runs --run <name> --until 53 --data ../data/free`; expected: no divergence, `54 comparisons match (stopped early)` for `Default_Seed2` (turn 0 included) and `53` for `Default_Seed1_Living`. `--until` must be given: without it the tool also compares the hash of the whole save, which holds `stats.history` and must differ.
- **Committed fixtures are not touched.** The files under `engine/fixtures/` that hold `stats.history` 24 (saves, step files) are re-recorded once, at the M3 join. Until then the report lists by name the fixture failures present at the base and those caused only by version 25. The three config keys move no fixture (Task 1). Any other failure stops the task.
- **One join, one save step (lead 2026-12-22).** The package is built on one branch and joins once. `stats.history` goes from version 24 to 25 in Task 1 and every later task adds to the wire under the same number; this is allowed only because no save of an unfinished branch leaves the builder's machine. Older sections are refused, as today (`src/stats/save.rs:226`, user 2026-12-16: no migration). Other lanes that write the same files (`src/agents/production/job.rs`, `job/survey.rs`, `src/stats/save.rs`, `src/stats/aggregate.rs`, the config files) are ordered by the lead around that one join.
- **All computation is done.** No sampling, no skipped scope, no figure left out to save time (design of 12-08, anti-goals).
- **Tests must be able to fail (lead 2026-12-22).** A test asserts something the code could get wrong: an identity between two paths that are computed apart, a bound that a bug would break, or a hand-made case with a known answer. A relation that is true by construction (`income.gdp() == production.gdp()` when one line closes it) is stated in the text and is not a test. No recorded number is pinned.
- **Where a test lives.** The crate's `tests/` folder sees `pub` items only. A test marked **(U)** is a unit test in a `*_tests.rs` file beside the code, registered with `#[cfg(test)] mod` in `src/stats/mod.rs`, as `office_tests.rs` is. A test marked **(I)** is in `tests/stats_series.rs` and uses only `pub` items; a new test file needs its `mod` line in `tests/main.rs` (`Docs/superpowers/testing.md`).
- Gates and long tests follow `2026-12-14-plan4-execution.md` sections 1 and 2. Benchmarks, long runs, joins and pushes need the user's yes each time. One commit per task; report in `.superpowers/sdd/stats-history/task-N-report.md`.

## Review Focus

Inputs the spec implies and its section 9 does not test. Each has its test in the task named.

1. **A market that reprices every 4 weeks.** Three of the five levels do not reprice weekly (`fes-data/src/config/defaults.rs:7-27`: periods 4, 4, 2, 1, 1). H1 is updated only on a cell's own price step and scaled to weeks. Task 7.
2. **A save made between the close of a quarter and the turn it may be read.** The figures are in the save from the close; the read function hides them until the lag has passed. A save and load in between must change neither. Task 13.
3. **Periods before the reference prices exist.** Real GDP, the deflator and every line that needs them are absent (not zero) for year 1 and for quarters 1 to 3 of year 2. Task 11.
4. **A scope without an issuer.** Nations and regions have no coin supply of their own (`src/stats/regional.rs:17,121-128`); M0 is absent there and M1, M2 and velocity are still published. Task 12.
5. **A period with zero money or zero output in a scope** (an empty region): velocity, `k`, the deflator and every ratio are absent, never a division by zero or a saturated number. Tasks 11 and 12.

---

## What the review changed

An independent reader checked the first draft (`4585b157`) against the base. Each finding was read again in the code for this rewrite. All seven blockers hold.

| # | Finding | In the code | This plan now |
|---|---|---|---|
| B1 | Consigned output counted twice | Holds. `consign_to_market` posts `FacilityOutput` and `ConsignedOutput` for the same units (`src/agents/production/job/output.rs:592-617`); the engine's own producer sum uses `FacilityOutput` only (`src/stats/office_tests.rs:155-157`) | `ConsignedOutput` is a comparator, in GDP and in H7's weights. Boundary table, Tasks 6 and 10 |
| B2 | Signs of spoilage and trade margin reversed | Holds (make 10, spoil 3, sell 7: production is expenditure **plus** the spoiled 3) | No valuation line is built. The right signs are in "Not in this package" |
| B3 | The valuation line had no sources | Holds. The journal is archived at the quarter close (`src/stats/aggregate.rs:1112`); `market_inventory` is keyed (group, continent), skips lots without a group (`src/stats/inventory.rs:123-143`) and has no nation or region | Expenditure is not built. Every figure is computed in the closing turn, from evidence complete at that moment (see S9) |
| B4 | Boundaries of the three sides differ | Holds. `Construction` is paid straight to households with no production row (`src/agents/investment.rs:338-345`, `898-904`, `src/commands/facility.rs:374-380`); the state pays wages from its reserve (`src/agents/state_spending.rs:39-62`); the home surplus is consigned and sold (`src/agents/purses_systems.rs:299-318`); freight a merchant pays is in `TransportOutput` (`src/stats/production_accounts/carriage.rs:31-43`) | The boundary table comes first. Government output and construction are counted at cost; home output once, at production (lead's decision 3). Task 9b records the lines the lanes cannot tell apart |
| B5 | Taxes and subsidies counted twice; the lane cannot split `Tax` | Holds. A lane is (payer sector, payee sector, kind) (`src/stats/aggregate.rs:55`); a merchant's toll is `Tax` (`src/agents/merchants/job_trip.rs:179`) and so is the merchant's severance tax (`src/agents/income_tax.rs:273`). The luxury tax is withheld out of the sale value (`purses_systems.rs:177-199`, `src/economy/pricing/foreign.rs:436-444`); the subsidy is paid on top of the list value (`output.rs:619-638`) | GDP is at market prices as posted, `O − I`, with no tax or subsidy adjustment. Taxes and subsidies are memo lines, by kind and payer account where that can be told (lead's decision 2). Tasks 9 and 10 |
| B6 | No per-issuer rate exists | Held at the first base. Since C1 a state bond also accrues a spread of its nation (`src/agents/credit_system.rs:86-114`); a company bond has none | H3 is the config rate plus the issuer's spread, read from the function the accrual uses. Task 8 |
| B7 | Order and types | Holds. `TableView` has columns and rows only (`src/stats/office.rs:92-95`) | Tasks are in dependence order; every type is defined before its first use; no table note is needed; each test is marked (U) or (I) |
| S1 | The income identity is true by construction | Holds | It is no longer a test. Wages and dividends are checked against the quarter fold, a path computed apart; the closing line is reported. Task 10 |
| S2 | Agreement with the finance record cannot pass | Holds. `recompute` places merchant and player cash by where they stand, in the home coin (`src/agents/finance_system.rs:101-110`); `regional` seats by `Account::node` and keeps negative balances (`regional.rs:91-93`) | Test dropped. Replaced by a partition of the same balances. Task 4, C14 |
| S3 | Output can exceed capacity | Holds. `full_output` draws a spread of `variance_permille` around capacity (`src/agents/production/job.rs:501-509`, `fes-core/src/det.rs:91-96`) | The bound carries the spread. Task 5 |
| S4 | The forked idle test is vacuous; `Blocked` missing in `apply_plans` | Holds. `Batching::RELEASE` never forks (`job/survey.rs:37-41`); a facility that may not produce has no plan (`src/agents/production/job/survey.rs:161`, `200`) | The test passes explicit batch sizes; `Blocked` is set where the plan is `None`. Task 5 |
| S5 | `no_real_figure_before_the_reference_year` contradicted the rule | Holds | One rule: a period has real figures if and only if the reference prices exist when it closes. Task 11 |
| S6 | Reference prices lacked a rate series; net demand can be negative | The price evidence has no mean rate (`src/stats/prices.rs:14-28`) | Reference prices and the year's rate are taken from the year-2 production evidence, which carries both coins per row. No price evidence, no demand weight. Task 11 |
| S7 | Net or gross deflator | Was unsaid | Gross: the deflator of the scope's goods **output** rows. Task 11 |
| S8 | One version, several layouts | Holds | "One join, one save step" in Global Constraints |
| S9 | `finish_turn` returns early off a quarter end | Holds (`aggregate.rs:1093-1098`) | Nothing runs at `E + lag`. The figures are computed in the closing turn and the lag is applied when reading, as `Period::published` does for every other table (`office.rs:28-53`) |
| S10 | Inflation and the loan rate must be taken at the close | Holds | Follows from S9. Task 12 |
| S11 | The float scan fails on existing code | Holds (`src/stats/save/deferred.rs:133-134`, `office_tests.rs:190-193`) | The scan covers the two new folders only. Task 16 |
| S12 | Carrier `Upkeep` is both an intermediate and a wage | Holds (`carriage.rs:54-59`, `office.rs:254-257`) | `TransportIntermediate` is not subtracted; `Upkeep` is a wage. This is the engine's own producer boundary (`office_tests.rs:150-156`). Boundary table |
| Minor | Tolerances; the HHI test; the weekly scope lookup | Hold | Tolerances are derived in Task 12; the HHI test is replaced by hand-made cases in Task 6; the weekly pass reads the seller's node and its ancestors, with no fold (Task 7) |

---

## Review 2: answers

The second reader checked `a0fffdfb` (`.superpowers/sdd/stats-history/plan-review-2.md`). Each item was read again in the code. All four blockers hold. One should-fix item holds in its finding but not in its remedy (the `made_units` bound); two items needed more than the review asked for (idle capacity, refunds).

| Item | In the code | This plan now |
|---|---|---|
| Blocker 1: a wage across a currency border counted twice | Holds. `post_fill` posts payer to `InternationalReserve(from)` and `InternationalReserve(to)` to payee with one kind and links them (`src/economy/settlement/exchange.rs:304-319`); the fold writes such legs to no world lane (`src/stats/aggregate.rs:444-455`, `188-196`) | A linked flow counts once, by the payer's leg, on every boundary line. Boundary section, Task 9 |
| Blocker 2: a dividend's payee sector does not tell final from passed on | Holds (`src/stats/account.rs:85,96-97`, `src/agents/production/upkeep.rs:97-118,314-320,331-354`, `src/agents/private_banks/deposits.rs:185-216`) | Classified by account; a dividend paid by `Households` is a memo line of its own. Boundary section, Tasks 9 and 10 |
| Blocker 3: real figures mix currencies below the world | Holds | Local coins throughout below the world, no final conversion. Task 11 |
| Blocker 4: a goods index compared with cash positions | Holds. `OwnerChange` has `cash` and `accruals` only (`src/stats/journal.rs:175-180`) | `OwnerChange` gets `goods`; `group_row` takes a `Lane`. Task 6 |
| World value in whole coins | Holds (`aggregate.rs:905`) | Said in Task 9 |
| Bound of the reference year | Holds | The bound is the priced quantity. Task 11 |
| A deflator of zero | Holds (`Fx` division by zero gives zero, `fes-core/src/fx.rs:157-165`) | No real figure; service lines by the exact ratio. Task 11 |
| Tolerance of the quantity check | Holds | The bound is scaled by `V` and `P`. The other remedy, `ln V = ln GDP − ln M1`, would drop M1 out of the residual, so the check could no longer notice a wrong M1. Task 14 |
| Real rates before the first publication | Holds (`src/agents/finance.rs:184`) | Absent; also when `1 + π` is not above zero, and `velocity` or `k` when it does not fit. Task 12 |
| `Fx` has no `mul_q16` | Holds | The `i128` expression is written out. Task 12 |
| H1 leaves out goods without base demand | Holds (`src/stats/prices.rs:62`) | H1 covers every market cell. The memory figure was already the count of all cells and stays. Task 7 |
| H6 with a value of zero; products in `Fx` | Holds | Such a quarter is skipped; products in `i128`. Task 7 |
| Capacity of a blocked facility | Holds, and the remedy needs care: `facility_output_capacity` must **not** be filled for it, because the week's wages are computed from that column (`src/agents/production/upkeep.rs:131-136`), so filling it would move coins | A column of its own for the idle log. Task 5 |
| `made_units` bound: one unit per output line | The finding holds (one unit per run is wrong). **The proposed bound does not hold either**: the rounded units are multiplied again by `output_mul` and the grade's modifier, `output_units` never reads the modifier of an upgraded grade (`up_modifier`), and a cell-less output takes no modifier at all (`src/agents/production/job.rs:377-390`, `job/output.rs:314-321,343-388`) | No bound. An exact check against a count the engine makes elsewhere (`FacilityListOutput`), and hand-made cases. Task 5 |
| Note: `the_closing_line_is_within_gdp` | Holds: an expectation, not a bound | Dropped as a test; the figure is reported. Task 10 |
| Note: region of a tax refund | Holds (`src/agents/intermediation/tax/weekly.rs:661-676`) | The payee's node; for a linked flow the payer's, as for every line. Task 9 |

---

## Review 3: answers

The third reader checked `076836ed` (`.superpowers/sdd/stats-history/plan-review-3.md`): review 2 is resolved, one blocker is left. All items hold in the code.

| Item | This plan now |
|---|---|
| Blocker: the golden gate cannot pass, at the base or after version 25 | The scratch comparison of the Global Constraints; C13 corrected. (What this row said about `fixtures/data/*.json` was wrong: N10 below) |
| A nation is more than its regions | "plus the nation's own seats". Task 4 |
| View against table | The view is compared with the rounded figure, the table with the raw one; column label "Q16 주화". Task 13 |
| `InternationalReserve` as payee of a dividend | Final when the record is unlinked. Boundary section, Task 9 |
| Tests that pin version 24 | Listed in Task 1 |
| `valid_for` and the sign of `overdrawn` | Task 4 |
| The wire of `MacroStore` | Beside the type. Task 13 |

---

## Review 4: answers

A fresh reader with no history checked `6ec51487` (`.superpowers/sdd/stats-history/plan-review-4-fresh.md`). Each item was read again at `50378375`. All hold but one line number of N9 and the reason given in S5.

| Item | In the code | This plan now |
|---|---|---|
| B1: the base moved | Holds. `state_spread` and `weekly_accrual` exist (`src/agents/credit_system.rs:86,101`); a company bond has no spread | The base is `50378375` and every cited line was compared with it. Task 15 is merged into Task 8; B6 and C12 corrected |
| S1: comparison after too few tasks | Holds | After every task. Global Constraints |
| S2: `credit_system.rs` missing | Holds | File map, Task 8 |
| S3: a facility is S11 | Holds (`src/stats/account.rs:85,90,102`) | Text and test corrected. Boundary section, Task 9 |
| S4: reserve wages hold handouts and bond proceeds | Holds. All use the kind `Wage`, so no record tells them apart | The boundary and the kinds stay as they are. Settled [User 12-23]: all are government output. A memo splits them by source (Task 9b) |
| S5: variances below their storage scale | Holds for the scale. The error of `Fx::ln` is in fact about half a raw step (it rounds once from Q56), not the documented 2⁻¹², so the scale is the whole problem | Log means, variances and covariances are kept in Q32, H9's too. The means as well: at the raw step a weekly mean stops moving while it is still up to 1.5 × 10⁻⁴ off, 0.8 percent a year. Computed by hand with the rule of Task 7: a 1 % alternating move is within 3 % at either scale, so it cannot show the fault; a 0.1 % move stores 0 at the old scale. Both are tests. Tasks 7 and 14 |
| S6: the deflator below the world | Holds | It contains the scope's relative price level. Said in the row label, tested per scope. Tasks 11 and 13 |
| S7: rollback | Holds. A capture copies the journal only; a restore writes and reads back the whole live section (`src/stats/save/rollback.rs:69-108`); the regions run at the quarter opening (`src/agents/intermediation/hiring/lifecycle.rs:197`), before any series is written that turn | The series are inside the restored section and outside the copy. Task 1 test, cost line |
| N1: the first step is shorter | Holds (`src/schedule.rs:50-55`) | Said in Task 7 |
| N2: `add_flows` and the forked fold | Holds (`src/stats/aggregate/collect.rs:69-87`) | Task 6 |
| N3: `CompanyTaxHold` | Holds | It is outside money, inside M1, on purpose. Task 4 |
| N4: several entries per account | Holds (`src/stats/account.rs:240-300`) | Overdrawn is per entry, as in `recompute`. Task 4 |
| N5: unpriced input raises value added | Holds (`src/agents/production/job/purchase.rs:33-40`) | Unpriced input and output units are two memo lines. Task 10 |
| N6: a seller that moves in the week | Holds | The weekly passes use the recorded node too. Tasks 7 and 9b |
| N7: a linked dividend | Holds, none exists | A debug assertion. Task 9b |
| N8: a facility without a market | Holds (`src/agents/production/job.rs:645-652`) | It is `MissingInput`, not `Unprofitable`. Task 5 |
| N9: stale lines | Two of three hold. `job/survey.rs:200` is right: it is where a missing plan is seen | Corrected |
| N10: config keys and fixtures | Holds. A key at its default is dropped from `effective` (`fes-data/src/config/statistics.rs:32-43`), and no `statistics` field is in `parity.rs` | No fixture moves, no `config.csv` changes. Task 1 |
| N11: Task 9 is the largest | - | Split into Task 9 (classification) and Task 9b (weekly record) |

---

## Spec corrections needed

What the spec says exists, checked in the code at the base. Where it is wrong, this plan follows the code and says so here. C1 to C13 were accepted by the lead on 2026-12-22; C14, with its seat rule, was accepted on 2026-12-23; C15 to C18 are new.

| # | Spec says | Code | This plan |
|---|---|---|---|
| C1 | Section 3: goods flows by (good, sector, sector) | The lane key is the good's **category**, and it holds value only, no quantity (`src/stats/aggregate.rs:558,586`) | H6 and H8 need quantity and value by good. Task 6 adds them to the quarter fold |
| C2 | Section 3, S2: production accounts hold a "reference value", read as value at the reference price | `reference_q16` is the value **converted at the exchange rate** to reference coins (`src/stats/production_accounts.rs:283`). It is not a constant-price value | Real values are `quantity × reference price of the good`. Task 11 |
| C3 | Section 3: production accounts by (node, industry, good-grade) | Keyed by the posting **region** (or a higher node), `src/stats/production_accounts.rs:262-263` | Region is the finest scope everywhere in this plan |
| C4 | H1: weekly log price change per cell | A cell reprices on its level's cadence, every 1, 2 or 4 weeks | Review Focus 1, Task 7 |
| C5 | H4: per node, a new series | The wage bill (kinds `Wage`, `WeeklyWage`, `Upkeep`, `SurplusLevy`, `src/stats/office.rs:254-257`) and employed person-quarters (`src/stats/regional.rs:23`) both exist per scope for 4 quarters and 10 years | **No new state.** A read function joins them (Task 3). Region is the finest scope |
| C6 | H5 reasons: missing input, no cash, no demand, no labour, guard `input_cost >= output_value` | Production has **no labour input**: employment is a modelled rate per purse (`src/agents/labor.rs:8`). The guard does not stop a run by itself: it stops the **bid** for a missing input (`src/agents/production/job.rs:650`, `job/survey.rs:350`). A full destination stops a run (`job.rs:395-411`), and so does a block on the business or an empty mine (`production/mod.rs:449`) | Reasons recorded: `MissingInput`, `Unprofitable` (input missing and the guard withheld the bid), `NoCash`, `NoDemand` (no room, or a plan of zero), `Blocked`. "No labour" is dropped (lead 2026-12-22) |
| C7 | H7: a yearly input matrix kept 10 years | The yearly production accounts already keep input and output quantities by (region, industry, good, class) for 10 years (`src/stats/production_accounts.rs:288-292`) | **No new state.** A read function builds the matrix (Task 6) |
| C8 | S5: `V = GDP / mean(M1)` from the finance records | Finance records are quarter-end points, and `nation_deposits` adds demand, term and fund coins together (`src/agents/finance_system.rs:125`). No mean of M1 exists | A new weekly record of the money aggregates per scope, beside coins held (Task 4) |
| C9 | S5: `M0` = coin supply, per scope | Issued coins exist only per continent and the world (`src/stats/regional.rs:17,121-128`) | Review Focus 4 |
| C10 | S1: `GDP = Σ(O − I) + taxes on products − subsidies` | Output is posted at the market's list price. The luxury tax is taken out of that sale value, so it is already inside `O`; the subsidy is paid on top, so it is not (B5). One `TransferKind::Tax` carries every tax but company tax and the toll on a company's cargo | `GDP = O − I` at market prices as posted. Taxes and subsidies are memo lines (lead's decision 2) |
| C11 | Section 2: published inflation in `finance_system.rs` `publish` | Confirmed (`src/agents/finance_system.rs:302-314`). It is published at the new year **with no lag**, while office tables lag 2 weeks | Not changed here ("Not in this package") |
| C12 | H3: quarter-end yield to maturity per issuer | A bond accrues at a config rate, and a state bond at its nation's spread on top (B6). There is no bond price | H3 is the accrual rate of the issuer, spread included. **It is not a market yield.** Task 8 |
| C13 | Section 4: "all are added to the statistics save section" | Confirmed as the right place: the section is outside the world hash (`src/world/mod.rs:69`, `src/stats/aggregate.rs:1004`), so no hash moves. **Saves must still load**: a save or step file holding version 24 is refused (`src/stats/save.rs:226`), so those committed fixtures fail until they are re-recorded at the M3 join | Kept; the gate is the scratch comparison |
| C14 | S5: `M1 = M0 −` the coins banks hold for themselves | Coins held are counted at the **seat** of the account, at face (`regional.rs:91-93`); issued coins are counted by **currency**. A merchant's seat is their home, also while they are abroad (`src/stats/account.rs:108-114`), so a coin is always seated on the continent that issued it, and on a continent and in the world `held = issued` (`src/stats/journal_tests.rs:26-38`, `tests/common/mod.rs:116-125`). The held total also contains negative balances (debts), which are no money | M1 and M2 are sums of balances by the seat of the account, at face; M0 stays by currency (lead 2026-12-23). On continents and the world `M0 − M1 = bank_own + overdrawn` is asserted; below a continent there is no M0. See the note below (Tasks 4, 12) |
| C15 | S1: output of producers includes consigned goods | `ConsignedOutput` repeats units already in `FacilityOutput` (B1) | Comparator |
| C16 | S3: GDP by expenditure from the goods lanes | The lanes hold value by category; no final-use quantity, no cost of goods sold, no stock by nation or region, no split of the home surplus between eaten and spoiled (B3, B4) | Not built here: a later package of its own [User 12-23] |
| C17 | S1 covers every industry | Trade, commission, storage and insurance have no output row. Freight a merchant pays is transport output with no user row | Accepted for now (lead 2026-12-22); said in the note under the boundary tables |
| C18 | S4: income closes from recorded series | Wages and dividends are recorded. **Retained profit is not**: a filed statement holds a balance, postings by kind and a cash flow, and no profit line (`src/stats/disclosure.rs:58-86`); its net assets also move with revaluation, loans and capital | One closing line, "retained profit and distribution margin", where DEC-142 and the user's workbook have two. It is reported, and neither bounded nor tested as an identity. Accepted by the lead |

**Note to C14: M0 and M1.** The two are counted by different rules: M0 by currency, from the issuer's record; M1 and M2 by the seat of the account, at face. No coin record per account is added. They cover the same coins in two scopes only: **each continent** and **the world** (converted week by week at the same continental rates). There the check is the exact form of `M0 ≥ M1`: `M0 − M1 = bank_own + overdrawn`, with `bank_own ≥ 0 ≥ overdrawn`. The plain `M0 ≥ M1` holds as long as debts are no larger than the banks' own coins, and is not asserted by itself. For **nations and regions** nothing is asserted against M0: they have none. An earlier version of this row said that a merchant abroad breaks the sum per continent; that was wrong, since it is true only of `MoneyTotals::recompute`, which places cash where its owner stands.

Confirmed as the spec says: `QUARTER_HISTORY` 4 and `YEAR_HISTORY` 10 (`src/stats/aggregate.rs:12-13`); 18 production classes (`production_accounts.rs:15-41`); price evidence with quote sums and settled demand per (outlet, good-grade) (`src/stats/prices.rs:14-28`); the Laspeyres index, base 10000 (`src/stats/price_index.rs:97-128`); coins held, population and employed person-quarters per scope (`regional.rs:13-24`); the money index and exchange rate (`src/economy/currency.rs:119-139`); 20 finance records (`fes-data/src/config/defaults.rs:351`); market cell price and previous price (`src/economy/markets.rs:54-55`); share price = fundamental × premium (`src/agents/asset_prices.rs:227-243`); the office's lag (`src/stats/office.rs:28-53`, `statistics.publish_lag_weeks`, default 2). `log2` and `sqrt` are private in `src/economy/pricing/demand.rs:250,349`, as section 5 says.

---

## The boundary of GDP

Every task from 9 on refers to this section. It says, for each production class and each journal kind, which side it enters and at what price. "Market price as posted" is the market cell's price at the moment of the posting: the luxury tax is inside it, the product subsidy is not.

### Production classes (`ProductionClass`, 18)

| Class | What the engine posts, and at what price | Production | Income | Expenditure (when it is built) |
|---|---|---|---|---|
| `FacilityOutput` | Units handed to the market, at the list price at handover (`output.rs:592-600`); kept seed and the whole output of a player's or a marketless facility, at the price at production (`output.rs:552-563`); metal the crown takes, at the coins paid (`output.rs:225-231`). Units put in a warehouse are not output until handed over | **+ market output** | inside the margin and the lines below | sold or in stock |
| `HomeOutput` | Units grown at home, at the market's price that week (`src/economy/pricing/mod.rs:388-400`) | **+ own-account output**, once | **+ own-account income**, the same number | the part eaten, once it can be told from the part spoiled or sold |
| `TransportOutput` | The haul charge of a facility's delivery, and freight accrued under a carriage contract, whoever pays it (`carriage.rs:31-43`) | **+ market output** | inside the margin | bought by households only as part of a price |
| `PurchasedInput`, `StoredInput`, `PurchasedAid`, `StoredAid` | Inputs and aids used, at their full price (the state's part of an aid is `AidSubsidy`) | **− intermediate** | - | - |
| `FacilityHaul` | The same haul charge as the `TransportOutput` row beside it (`production_accounts.rs:129-131`) | **− intermediate** | - | - |
| `TransportIntermediate` | Route fees, upkeep, escort, storage, premium and exchange fees a carrier pays under a contract (`carriage.rs:54-59`) | **not subtracted**: the sellers of these services have no output row, and `Upkeep` is a wage. The engine's producer sum does not subtract it either (`office_tests.rs:150-156`) | `Upkeep` is in wages | - |
| `ProductSubsidy`, `AidSubsidy` | Coins the state adds (`output.rs:619-638`) | memo | memo | memo |
| `ConsignedOutput` | The same units as `FacilityOutput`, at the intake quote (B1) | comparator | - | - |
| `FacilityListOutput`, `TransportPaid`, `StoredDeliveryQuote`, `DeliveredOffer`, `DeliveryFloatCoins`, `DeliveryBillFace` | List-price and cash-only lanes (`production_accounts.rs:1-2`) | comparator | - | - |

### Journal kinds (`TransferKind`)

**A linked foreign flow is counted once, by the payer's leg, on every boundary line** (lead 2026-12-23). A payment across a currency border is posted as two records of one kind, payer to `InternationalReserve` and `InternationalReserve` to payee, joined in `Journal::foreign_flows()`. The records in a flow's `received` list are left out of every row of this table; the amount is what the payer paid, in the payer's coins, and the place is the payer's.

**Accounts, not sectors, decide the wage and dividend rows.** For wages it is the payer: a state enterprise (`Account::Group`) and the state's reserve are both sector S13 (`src/stats/account.rs:85,102`), and only the reserve's wages are government output. A facility is always S11, a state enterprise's too (`account.rs:90`).

| Kinds | Payer | Production | Income | Expenditure (when it is built) |
|---|---|---|---|---|
| `Wage`, `WeeklyWage`, `Upkeep`, `SurplusLevy` (the office's wage kinds) | `Account::BankReserve` | **+ government output at cost** | **+ public wages**, the same number; a memo splits them by source (note below) | government consumption |
| the same four | a company account (S11, S12, S15, or S13 other than the reserve) | not again: it is inside value added | **+ wages**, on a cash basis: an unpaid wage enters when it is paid | - |
| the same four | `Account::Noble`, `Account::Player` (S14: `src/agents/nobles.rs:313-328`, `src/agents/roads.rs:138-153`) | none: no output row | memo, "household service wages" (lead 2026-12-22) | - |
| `Construction` | any | **+ own-account capital formation at cost** (the coins paid, after the seed and start cash the engine takes off) | **+ construction pay**, the same number | investment |
| `Dividend` | any but `Households`, to `Households`, `Player`, `Noble`, `BankReserve`, `BankVault` or `NationalCustody` (the last two hold the player's deposit), or to an `InternationalReserve` in an unlinked record (the state's account at a node without a nation, `src/agents/money_ledger.rs:71-78`) | - | **+ dividends** | - |
| `Dividend` | any but `Households`, to any other account: every `Group`, a state enterprise's too, and `BankFund` (`src/agents/ventures.rs:72-81`) | - | memo, "company dividends": the same profit would be counted twice when the holder pays it on | - |
| `Dividend` | `Households`, to anyone: households hand the outside holders of an ungrouped facility their part (`src/agents/production/upkeep.rs:262-320`) | - | memo, "dividends passed on": it was final when the households received it (lead 2026-12-23) | - |
| `Purchase`, `MetalPurchase` | any | not again: output is counted when made | - | final use by the buyer's sector |
| `Subsidy`, `ShipperToll`, `RoadToll` (new, Task 8b), `CompanyTax`, `CompanyTaxRefund` | any | memo | memo | - |
| `Tax` | households, a merchant, any other | memo, **three lines by payer account**. After Task 8b a merchant's `Tax` is the severance tax only. The player's customs on a journey stay `Tax` (`src/commands/travel.rs:411-417`) and fall under "other" | memo | - |
| `Rent`, `Interest`, `Fee`, `RouteFee`, `EscortFee`, `StorageFee`, `MarketCommission`, `FxFee`, `AgencyCommission`, `AgencyPenalty`, `Premium`, `Claim`, `LobbyFee`, `CarriageFreight`, `CarriageDamages`, `DelayPenalty`, `StorageReimbursement`, `MiningRight`, `CompanyTaxDistribution` | any | **none**: these services have no output row (C17) | inside the closing line | - |
| `ShareIssue`, `BondIssue`, `BondRedeem`, `Loan`, `Repay`, `Deposit`, `Withdraw`, `Transfer`, `InternalFunding`, `Seeding`, `Mint`, `WriteOff`, `Seizure`, `CollateralSeizure`, `StolenCash` | any | none (financial) | none | none |

So, in every scope and period:

- `GDP by production = market output + own-account output + government output + construction − intermediate`.
- `GDP by income = wages + public wages + construction pay + own-account income + dividends + retained profit and distribution margin`. Public wages, construction pay and own-account income equal their production lines by construction. The last line is the closing line: the market value added that reached neither wages nor final dividends (retained profit, rent, interest, taxes, fees). It can be negative: a merchant's wages are in wages while trade has no output row.
- **What the equality of the two sides proves.** Production equals income through the closing line, which is the residual. So a test of the equality proves that the postings add up, not that either side is right. The tests that carry weight are the agreement of each recorded line (wages, dividends, construction) with the quarter fold (Task 9b) and of the producer lines with the engine's own producer sum (Task 10).
- **Note: the boundary accepted for now (lead 2026-12-22).** Trade, commission, storage and insurance have no output row, so their value added is absent from production. Freight a merchant pays stays in transport output, as the engine's own producer sum has it (`office_tests.rs:150-156`). GDP is therefore too low by the trade margin and too high by that freight. Wages paid by nobles and the player are a memo line and in neither side of GDP.
- **Note: what the reserve's wages are.** The reserve posts `Wage` from four sources: a share of its excess to all households and a second share to towns (`src/agents/state_spending.rs:39-48,54-63`), the coins of a state bond issue passed on to towns (`src/agents/credit_system.rs:530-538`, `src/commands/bonds.rs:155-163`), and road upkeep (`src/agents/roads.rs:130-136`). **All of them are government output [User 12-23]:** every wage the wallet pays to households counts, whatever paid for it. The bond itself is a financial transaction outside GDP, and financing by a bond does not change whether a wage is output. So wages paid out of a bond issue raise GDP on both sides by their amount. The memo lines `wages_from_excess`, `wages_to_towns`, `wages_from_bonds` and `wages_for_roads` show how much of government output each source paid for, a bond issue among them. Nothing in the boundary depends on the memo.

---

## File map

| File | Change | Task |
|---|---|---|
| `fes-data/src/config/{fields,defaults,statistics}.rs` | three memory keys | 1 |
| `src/stats/series.rs` (new), `src/stats/series/period.rs` (new) | `StatsSeries`, `PeriodSeries` | 1 |
| `src/stats/save.rs`, `src/stats/save/series.rs` (new), `src/stats/mod.rs`, `src/world/mod.rs` | version 25, wire, field, `pub fn stats_series` | 1 |
| `src/stats/series/shares.rs` (new) | H2 | 2 |
| `src/stats/series/labour.rs` (new) | H4 read function | 3 |
| `src/stats/regional.rs`, `src/stats/regional_tests.rs`, `src/stats/account.rs`, `src/agents/finance_system.rs` | money aggregates | 4 |
| `src/stats/series/idle.rs` (new), `src/agents/production/{mod.rs,job.rs,job/survey.rs}` | H5 | 5 |
| `src/stats/aggregate.rs`, `src/stats/aggregate/{merchant_ownership,reconciliation}.rs`, `src/stats/journal.rs`, `src/stats/save.rs`, `src/stats/save/validation.rs`, `src/stats/series/inputs.rs` (new) | H8 in the fold; H7 read function | 6 |
| `src/stats/series/{moments,price_moments,demand_moments}.rs` (new), `src/stats/journal.rs`, `src/stats/aggregate/relocation.rs` | H1, H6, the Q32 step, the recorded node | 7 |
| `src/stats/series/rates.rs` (new), `src/agents/credit_system.rs` | H3 | 8 |
| `src/stats/journal.rs`, `src/stats/save.rs`, `src/stats/cash_tables.rs`, `src/stats/aggregate/reconciliation.rs`, `src/agents/merchants/{job_trip,flow_requests}.rs`, `src/agents/intermediation/arrears.rs` | the kind `RoadToll` | 8b |
| `src/stats/macro_accounts.rs` (new), `src/stats/macro_accounts/lines.rs` (new) | boundary roles and lines | 9 |
| `src/stats/macro_accounts/record.rs` (new), `src/stats/aggregate.rs`; the marks of public wages: `src/agents/{state_spending,credit_system,roads}.rs`, `src/commands/bonds.rs`, `src/preview.rs` | the weekly boundary record | 9b |
| `src/stats/macro_accounts/{gdp,real,money}.rs` (new) | production, income, real GDP, money | 10 to 12, 14 |
| `src/stats/office.rs`, `src/views/statistics.rs` (new), `src/views.rs` | store, read function, tables, view | 13 |
| `src/stats/series/okun.rs` (new) | H9 | 14 |
| `src/stats/series_tests.rs`, `src/stats/macro_accounts_tests.rs` (new), `tests/stats_series.rs` (new), `tests/main.rs` | tests | all |
| `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/systems/SYS_BANKING.md` | section version, tables | 16 |

## Order and the dependence on `claude/fxmath`

`origin/claude/fxmath` is on the remote and has not joined the base (read at `4d3f2801`). It has `Fx::ln(self) -> Fx`, `Fx::powi(self, n: i32) -> Fx` and `fes_core::fxmath::ew_update(mean: Fx, var: Fx, x: Fx, lambda: Fx) -> (Fx, Fx)`. `ew_update` takes the deviation from the **new** mean, as F2 of the spec does, and the formulas of Tasks 7 and 14 follow that, at a finer scale (Task 7). The builder follows the names that branch has when it joins (lead 2026-12-22) and notes any difference in the report.

A task uses only types of tasks above it.

| Task | Needs | May start before `fxmath` |
|---|---|---|
| 1 Container, save step, config | - | yes |
| 2 H2 share history | 1 | yes |
| 3 H4 wage rate | - | yes |
| 4 Money aggregates | - | yes |
| 5 H5 idle log | 1 | yes |
| 6 H8 seller units, H7 input matrix | - | yes |
| 7 H1 and H6 moments | 1, 6, **`fxmath`** | no |
| 8 H3 accrual rate and spread | 1, 2 (`Ring`) | yes |
| 8b The road toll's own kind | 1 (save step) | yes |
| 9 Boundary roles and lines | 8b | yes |
| 9b The weekly boundary record | 1, 9 | yes |
| 10 Production and income | 9b | yes |
| 11 Real GDP and deflator | 10 | yes |
| 12 Money, velocity, real rates | 4, 8, 10, 11 | yes |
| 13 Store, read function, tables, view | 10, 11, 12 | yes |
| 14 Quantity check and H9 | 7, 13, **`fxmath`** | no |
| 16 Gate and documents | all | last |

Tasks 1 to 6 and 8 to 13 can be built before `fxmath` lands. The recorded node that Tasks 7 and 9b share is moved by whichever of the two is built first. There is no Task 15: C1 has joined, and the spread is in Task 8.

## Where each thing happens in the turn

All of it is in `stats::finish_turn` (`src/stats/aggregate.rs:1086`, called at `src/pipeline.rs:327`, after the last dispatch and before the clock advances), except H5. `finish_turn` returns early when the turn is no quarter end (`aggregate.rs:1093-1098`); everything quarterly is inside the block after that return, and nothing in this package needs a turn of its own.

| When | What | Where |
|---|---|---|
| Production phase, every week | H5 outcome of each facility | `production/job.rs`, `job/survey.rs`, folded in `close_production` (`production/mod.rs:489`) |
| Every week, `finish_week_evidence` (`aggregate.rs:1002-1027`) | H1 on cells whose level is due; H6 weekly units; money aggregates; the boundary record | after `prices.observe_week`, inside `regional.finish_week`, and beside `record_carriage_week` |
| Quarter end, in the fold | H8 units and value by seller group | `Fold::add_goods` (`aggregate.rs:553`) |
| Quarter end, after `stats_history.push` (`aggregate.rs:1113`) | H2 and H3 points; H6 quarterly moments; at the close of year 2, the reference prices; then **the macro figures of the quarter, and after quarter 4 of the year**; H9 at a year's close | one function, `macro_accounts::close_period` |

A period closed at turn `E` is readable from turn `E + 1 + lag` (`Period::published`, `office.rs:28-53`). The figures are stored at `E`; `macro_accounts::published` returns nothing before the lag has passed. So the published inflation and the loan rate inside a figure are those standing at the period's close.

## Memory

| Series | Per cell | Cells |
|---|---|---|
| H1 | 17 bytes: `mean` and `var` (Q32 in `i64`, 8 + 8) and `weeks` (`u8`), three parallel `Vec`s | one per market cell, all goods. Upper bound at full scale: 1,580 nodes × 99 goods × 4 grades = 625,680 cells = 10.6 MB; the builder records the real count in Task 7 |
| H6 | 50 bytes: six `i64` and two `u8` counts; about 40 more in the map | one per (scope, base good) that had a sale |
| H9 | 57 bytes: seven `i64` and one `u8` | one per scope |

None of the three grows with time. H2 and H3 are rings of 20 `i64` (160 bytes per listing or issuer). H5, H8, the money aggregates, the boundary record and the macro figures follow the 4 quarters + 10 years rule.

## Expected cost per turn

No benchmark is run without the user's yes (rule 16). Each new block gets a probe label so one instrumented run can show it.

| Block | Work | Turn | Risk |
|---|---|---|---|
| H1 | one `ln` and one mean and variance step per due cell | weekly | low: one pass over the market cells, on due levels only. Label `stats/series/prices` |
| H5 | three columns per facility in the job; one map add per facility after | weekly | low |
| Money aggregates | four more sums in the balance pass that `regional.finish_week` already makes; term deposits and fund value per bank | weekly | **fund value**: it prices each fund's holdings. Label `stats/series/money`. If it is over 5 ms at full scale, report; the fallback (quarter-end fund value) needs the lead's yes |
| Boundary record | one pass over the week's journal records, as `record_carriage_week` already makes one (`carriage.rs:45-50`) | weekly | low to medium: the count of records per week at full scale is not known to this plan. Label `stats/series/boundary` |
| H6 weekly | one pass over the week's goods records; the seller's scopes come from its node and the node table | weekly | **medium**, for the same unknown count. Label `stats/series/demand` |
| H8 | one map add per goods record inside the fold that already visits it | quarter close | **medium**: the map can be large (scope × good × group). Label `quarter_close/seller_units` |
| H2, H3 | one share price per listing, one rate per issuer | quarter close | low to medium: `share_price` reads earnings per facility. Label `stats/series/shares` |
| Macro figures | sums over the period's production rows, boundary rows and regional totals, per scope | quarter close | **medium**: it is on the slowest turn now (S9 left no other honest place). The work is one pass over rows that are already in memory. Label `quarter_close/macro` |
| Save size | H1 up to 10.6 MB, H8 by its map | - | reported in Task 16 |
| Rollback | each **restore** of a hiring checkpoint writes and reads back the live section, now with the series: up to 10.6 MB of H1 each way. A capture copies the journal only | quarter opening, only when an attempt is undone | **medium**: the probe label `open_quarter/checkpoint_restore` exists. If it is over 5 ms more at full scale, report; leaving the series in place needs the lead's yes. Test builds also write it at every capture |

---

### Task 1: Container, save step and config

**Files:** Create `src/stats/series.rs`, `src/stats/series/period.rs`, `src/stats/save/series.rs`, `src/stats/series_tests.rs`, `tests/stats_series.rs`. Modify `src/stats/mod.rs` (`pub mod series;`), `src/stats/save.rs`, `src/world/mod.rs`, `tests/main.rs`, `src/stats/save/rollback.rs` (test), `fes-data/src/config/{fields,defaults,statistics}.rs`.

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

// src/world/mod.rs, beside `production_evidence()` (line 394)
pub fn stats_series(&self) -> &crate::stats::series::StatsSeries;
```

`PeriodSeries::finish_week` is the body of `ProductionEvidence::finish_week` (`production_accounts.rs:296-322`) made generic, using `aggregate::add_totals` and `push_year`. `WorldState` gets `pub(crate) stats_series: StatsSeries` beside `production_evidence`. The section writes `stats_series` last, after `metal_years` (`save.rs:160`); `SectionTail` reads it and `validate_evidence` checks `valid_for`. **Rollback:** the series are part of the live section that `StatsRollback` writes and reads back on a restore (`rollback.rs:69-108`), and are not in its copy. Its rule that a region changes nothing outside the journal holds for them: the regions run while the quarter opens, and nothing in them writes a series or a mark of Task 9b.

Config **[Draft]**: three config keys left for the balancing pass (lead 2026-12-22). Read in `fes-data/src/config/statistics.rs` and added to its `omit_defaults`, as its other keys are: a key at its default is not in `effective`, so the config hash and `fixtures/data/*.json` do not move. No `config.csv` names them, and `parity.rs` holds no `statistics` field, so it gains none:

| Key | Default | Field | Meaning |
|---|---|---|---|
| `statistics.memory_week_permille` | 948 | `statistics_memory_week: Fx` | `λ` per week (half-life 13 weeks): H1, H6 weekly |
| `statistics.memory_quarter_permille` | 841 | `statistics_memory_quarter: Fx` | `λ` per quarter (half-life 4 quarters): H6 quarterly |
| `statistics.memory_year_permille` | 794 | `statistics_memory_year: Fx` | `λ` per year (half-life 3 years): H9, the trend |

Each is refused outside 1..=999.

- [ ] **Step 0: The base record.** Make the scratch record of the Global Constraints. In the same worktree run the tests and `fes-golden check --fixtures fixtures`, plain and with `--steps`, once, and write the names of the failures in the report.
- [ ] **Step 1: Failing tests.** (U) in `src/stats/save.rs`: add 24 to the versions of `pre_metal_year_sections_are_refused` (rename it `sections_before_the_series_are_refused`); it asserts `assert_refused(world, 24, &saved.bytes)`. (U) in `series_tests.rs`: `a_year_is_the_sum_of_its_four_quarters` (52 `finish_week` calls with one row added each week: `yearly[0].rows[k] == Σ quarters[i].rows[k]`, `yearly[0].weeks == 52`, `quarters.len() == 4`); `the_rings_keep_four_quarters_and_ten_years` (11 years of weeks: lengths 4 and 10); `a_memory_key_outside_1_to_999_is_refused` (0 and 1000 each give a config error); `a_memory_key_at_its_default_does_not_move_the_config_hash` (each key written at its default gives the hash of the file without it; written at 500, another hash). (U) in `src/stats/save/rollback.rs`: `rollback_leaves_the_series_as_they_are`: a series with hand-made rows; capture, clear the journal, restore: `stats_series` is equal, field by field, and so is the saved section. Each later task that adds a field adds a row of it here.
- [ ] **Step 2:** Run `cargo nextest run -p fes-sim series sections_before`; expected: fail to compile.
- [ ] **Step 3:** Implement the types, set `STATS_VERSION` to 25 with the comment "The statistics series after the metal years.", add the field, the accessor, the wire and the config keys. Move the tests that pin 24 to 25: `tests/old_save.rs:111`, `src/stats/aggregate/merchant_ownership.rs:198,205,241`, `src/stats/production_accounts_tests.rs:196`, `src/stats/save/journal_archive.rs:524,543,563,604,626`.
- [ ] **Step 4:** (I) in `tests/stats_series.rs`: `the_section_is_the_same_after_save_and_load` (free world, seed 1, 30 turns; `Simulation::save` → load → `save` gives equal bytes) and `two_runs_of_one_seed_give_one_section` (two builds of seed 1, 30 turns each; the `stats.history` sections from `fes_save::read_save` are byte-equal). Both stay through every later task and must keep passing; each later task that adds a field makes them cover it.
- [ ] **Step 5:** Run the test files and the scratch comparison; expected: pass, every hash equal. List the fixture failures caused only by version 25. Commit.

### Task 2: H2, share prices and the continent index

**Files:** Create `src/stats/series/shares.rs`. Modify `src/stats/series.rs`, `src/stats/aggregate.rs` (quarter block), `src/stats/save/series.rs`, `src/views/stock_market.rs`.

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

- [ ] **Step 1: Failing tests** (U): `the_ring_keeps_twenty_quarters`; `the_index_does_not_move_when_a_listing_joins_or_leaves` (two closes with equal prices and one listing added: index equal); `the_index_follows_a_uniform_price_change` (every price doubled: index doubled); `a_delisted_facility_has_no_ring`.
- [ ] **Step 2:** Run; fail. **Step 3:** Implement; call `close_quarter` after `stats_history.push` (`aggregate.rs:1113`) inside a probe label `stats/series/shares`. **Step 4:** Run the task's tests and Task 1's two; pass. Commit.

### Task 3: H4, the wage rate (read function, no state)

**Files:** Create `src/stats/series/labour.rs`. Modify `src/stats/office.rs`.

**Interfaces (produces):**

```rust
pub struct WageRate { pub wage_bill: i128, pub employed_q16: i128 } // local coins; Q16 person-quarters
pub fn wage_rate(history: &StatsHistory, regional: &RegionalEvidence, scope: Scope, period: Period) -> Option<WageRate>;
impl WageRate { pub fn per_person_quarter(&self) -> Option<Fx>; } // None when employed is 0
// src/stats/office.rs
pub fn is_wage(kind: TransferKind) -> bool; // Wage, WeeklyWage, Upkeep, SurplusLevy
```

The wage kinds are those of `office.rs:254-257`; that match moves into `is_wage` and both use it.

- [ ] **Step 1: Failing tests** (U): `the_wage_bill_is_the_employment_tables_wage_line` (on `journal_tests::fixture()` after 2 quarters with lag 0, for every scope with an employment table, `wage_rate(..).wage_bill` equals the cash row "관측 임금 지급액" of `office_table(.., Table::Employment)`); `no_rate_without_employment` (a scope with `employed_q16 == 0`: `per_person_quarter()` is `None`). **Steps 2 to 4:** fail, implement, pass. Commit.

### Task 4: Money aggregates per scope (C8, C14)

**Files:** Modify `src/stats/regional.rs`, `src/stats/regional_tests.rs`, `src/stats/account.rs`, the `RegionalTotals` wire in `src/stats/save.rs`, `src/agents/finance_system.rs`.

**Interfaces (produces):** new fields of `RegionalTotals`, each a weekly sum and a closing value in Q16 as `held_*`:

```rust
pub outside_sum_q16: i128,   pub outside_close_q16: i128,   // positive balances of accounts that are no bank's
pub demand_sum_q16: i128,    pub demand_close_q16: i128,    // NationalCustody + BankVault + PostalTransit
pub bank_own_sum_q16: i128,  pub bank_own_close_q16: i128,  // a bank's own coins
pub overdrawn_sum_q16: i128, pub overdrawn_close_q16: i128, // negative balances, <= 0
pub term_sum_q16: i128,      pub term_close_q16: i128,      // what time depositors are owed
pub fund_sum_q16: i128,      pub fund_close_q16: i128,      // fund units at value
impl RegionalTotals {
    pub fn m1_mean_q16(&self, weeks: u32) -> i128; // (outside_sum + demand_sum) / weeks
    pub fn m2_mean_q16(&self, weeks: u32) -> i128; // m1 + (term_sum + fund_sum) / weeks
}

// src/stats/account.rs
pub enum MoneyClass { Outside, Demand, BankOwn } // BankOwn: BankReserve, InternationalReserve, BankGuarantee, BankTerm, BankFund, a bank group's cash
impl Account { pub(crate) fn money_class(self, groups: &GroupTable) -> MoneyClass; }
```

`MoneyTotals::recompute` (`finance_system.rs:86-121`) holds the same list of bank accounts inline; it takes the class from `money_class` so the two cannot drift. Its **placement** stays its own (S2): it is not compared with this record. Every balance is counted at the seat of its account, at face, as `held` is (`regional.rs:91-93`); a balance below zero goes to `overdrawn` and is no money. **Overdrawn is per entry** of `Account::balances`, which gives an account several entries (households have three), as `recompute` filters them: a debt in one entry does not hide coins in another. **`CompanyTaxHold` is `Outside`, so it is in M1 [Planner]:** the coins are a company's prepaid tax, still to be paid out as a refund or to several nations (`src/agents/intermediation/tax/allotment.rs:212`), no nation can spend them, and `recompute` already counts them with the cash outside the banks. `BankReserve` is spendable state money and is no part of M1. Term deposits owed and fund value come from `views::bank_figures` per private bank, booked at the bank's seat node; they are claims on the bank and are no part of `held`.

`RegionalEvidence::valid_for` (`regional.rs:163`) checks the new fields: `outside`, `demand`, `bank_own`, `term` and `fund` as `held` is checked (sum in `0..=max_stock_sum`, close in `0..=sum`); `overdrawn` with the opposite sign (sum in `-max_stock_sum..=0`, close in `sum..=0`).

- [ ] **Step 1: Failing tests** (U) in `regional_tests.rs`, on `journal_tests::fixture()` stepped 26 weeks:
  - `the_four_classes_are_all_the_coins_held`: every week, every scope: `held_close == outside_close + demand_close + bank_own_close + overdrawn_close`. `held` is summed by the existing code and the four classes by the new code.
  - `issued_coins_are_money_plus_bank_coins_plus_debts` (C14): every week, every continent and the world, for the closing value and the sum: `issued == outside + demand + bank_own + overdrawn`. `issued` comes from the issuer's record, the four classes from the accounts. Nations and regions are left out: `issued` is 0 there.
  - `a_scope_is_the_sum_of_its_children`: nation = Σ regions plus the nation's own seats (`BankReserve` and `NationalCustody` sit at the nation node, `src/stats/account.rs:125`), continent = Σ nations plus the continent's own seats, for each new field.
  - `overdrawn_is_never_positive_and_outside_never_negative`.
  - `a_debt_in_one_entry_does_not_hide_coins_in_another` (households with cash −10 and 4 coins in contract cash: `outside` 4, `overdrawn` −10).
  - `held_company_tax_is_money_and_the_reserve_is_not` (a `CompanyTaxHold` of 7 and a `BankReserve` of 5 at one nation: `outside` 7, `bank_own` 5).
  - `a_save_with_an_overdrawn_account_loads`, and a positive `overdrawn` sum is refused.
  - `m2_is_at_least_m1`.
  - `a_banks_own_cash_is_in_no_money` (move 100 coins from a household to a bank group's cash: `m1_mean` of the scope falls, `bank_own` rises by the same).
- [ ] **Steps 2 to 4:** fail; implement in the existing loop of `finish_week` (`regional.rs:84-139`; the balances at 91-93), under the label `stats/series/money`; pass, with Task 1's two tests. Commit.

### Task 5: H5, the idle log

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

`ProductionJob` gets three columns of its own for the log: `pub facility_outcome: &'a mut [u8]`, `pub idle_capacity: &'a mut [i64]`, `pub idle_made: &'a mut [i64]`. All are set on both paths. `idle_capacity[f]` is `output_capacity(f)` (`job.rs:372`), read at **every** exit, `Blocked` included. **`facility_output_capacity` is left as it is**: a blocked facility keeps the 0 the week starts with (`production/mod.rs:234`), because its wages are computed from that column (`upkeep.rs:131-136`) and must not change. `idle_made[f]` is `Σ out.units` of the batch in `make_goods`, taken before `sell_to_crown`. The rows are tested in this order, so a facility at level 0 is `NoCapacity` also when it is blocked:

| Exit | Outcome | Single path (`job.rs`) | Surveyed path (`job/survey.rs`) |
|---|---|---|---|
| `output_capacity(f)` is zero (level 0, closed) | `NoCapacity` (not a capacity week) | before `allowed` is used (`job.rs:309`) | in `apply_plans`, before the plan is looked at (`job/survey.rs:200`) |
| `may_produce(f)` false | `Blocked` | at `job.rs:309`, where `allowed` is read | in `apply_plans`, where the plan is `None` (`job/survey.rs:200`) |
| `inputs_in_stock` is `None` and `input_cost > cash` | `NoCash` | `run_facility` (`job.rs:333-368`) | `apply` |
| `inputs_in_stock` is `None`, the facility has an output line with a market cell, and `input_cost >= output_value` | `Unprofitable` | same | same |
| `inputs_in_stock` is `None`, otherwise (it bid, or it has no output in a market: the guard counts only lines with a cell, `job.rs:645-652`, so its verdict says nothing about profit) | `MissingInput` | same | same |
| `spend.total() > cash` | `NoCash` | same | same |
| `week_with_room` is `None`, or the planned output is zero with capacity above zero | `NoDemand` | same | same |
| `make_goods` ran with `week.output > 0` | `Ran` | same | same |

`close_production` folds the three columns into `stats_series.idle.current` by (region of the node, or the node itself when it has none, as `production_accounts.rs:262-263`; `def_index`).

- [ ] **Step 1: Failing tests.**
  - (I) `every_capacity_week_ran_or_has_one_reason` (free world, 26 turns: for every row of every closed quarter, `capacity_weeks == run_weeks + Σ idle_weeks`).
  - (U) `idle_shares_sum_to_1000` (hand-made `IdleTotals` with idle weeks 1, 1, 1, 0, 0 and with 7, 0, 0, 0, 3: the five shares sum to 1000; spec section 9).
  - (U) in `src/agents/production/job/survey_tests.rs`, `the_single_and_the_surveyed_job_log_the_same`: with that file's `produced(..)`, from one save in which the test has blocked one facility, one serial run (`Batching::RELEASE` never forks, `survey.rs:37-41`) and one with `Batching { batch: 4, chunk: 1, min_forked: 0 }` and 4 workers: the `idle.current` rows are equal, and at least one facility is `Blocked` and one `Ran`.
  - (U) `made_units_are_the_units_the_production_record_holds`: for every row of a closed quarter of the fixture, `made_units` equals the sum of `quantity` over the `FacilityListOutput` rows of the same region and industry. The log counts the batch in `make_goods`; the record counts each output when it is emitted (`job/output.rs:544-549`).
  - (U) `a_plain_run_makes_its_capacity`: a hand-made job with one output line, all multipliers 1, no variance, no aid, inputs, cash and room in plenty: `made_units == capacity_units`, on both paths.
  - (U) `a_blocked_facility_has_its_capacity_and_the_same_wages`: `capacity_units` of the blocked week equals that of the same facility running, and `facility_output_capacity` of the week is 0 as before.
  - (U) `a_blocked_facility_at_level_zero_has_no_capacity_week`.
  - (U) `a_facility_without_a_market_that_lacks_an_input_is_missing_input` (both paths).
  - (U) `a_blocked_facility_is_logged_blocked_on_both_paths`.
- [ ] **Steps 2 to 4:** fail; implement; pass. the scratch comparison is equal (the job writes three more columns and decides nothing from them). Commit.

### Task 6: H8 in the fold, H7 as a read function

**Files:** Modify `src/stats/aggregate.rs`, `src/stats/aggregate/merchant_ownership.rs`, `src/stats/aggregate/reconciliation.rs`, `src/stats/journal.rs`, `src/stats/save.rs` (wires of `QuarterStats` and `OwnerChange`), `src/stats/save/validation.rs`. Create `src/stats/series/inputs.rs`.

**Interfaces (produces):**

```rust
// QuarterStats gains
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sold { pub units: i64, pub value: i64 }      // value in the scope's coins; world in reference coins
pub seller_units: BTreeMap<(Scope, i32, i32), Sold>,    // (scope of the seller, base good, group row or -1)
pub fn hhi(sellers: impl Iterator<Item = i64>) -> Option<i64>; // Σ (1000·u / Σu)², None when Σu is 0

// journal.rs: OwnerChange gains `goods: usize`, set in `set_facility_group` where `cash` is set
// aggregate.rs
fn group_row(&self, account: Account, lane: Lane, index: usize) -> Option<usize>; // was (account, index, accrued: bool)

// src/stats/series/inputs.rs
pub struct InputMatrix { pub industries: Vec<i32>, pub use_q16: Vec<i128>, pub output_q16: Vec<i128> } // row i, column j: use[i*n + j]
pub fn input_matrix(year: &ProductionPeriod, nodes: &NodeTable, scope: Scope, value: impl Fn(i32, i64) -> i128) -> InputMatrix;
impl InputMatrix { pub fn coefficient(&self, i: usize, j: usize) -> Option<Fx>; } // use_ij / output_j
```

**The lane of a position.** `group_row` compares an index with the positions kept in `OwnerChange` and `MerchantOwnerChange`; each lane has its own indices. Today it knows cash and accruals only (`aggregate.rs:374-415`), and `OwnerChange` has no goods position (`journal.rs:175-180`). So `OwnerChange` gets `goods`, in its wire (`save.rs:695`) under the same version 25 and with the order and range check its two neighbours have (`save/validation.rs:163-172`); `group_row` takes a `Lane` and passes it to `merchant_group`, which already reads all three. The present callers pass `Lane::Cash` or `Lane::Accrual` and give what they gave.

`Fold::add_goods` (`aggregate.rs:553`) already has the seller, the scopes and the value; for each scope the seller is inside it adds `Sold` under `GoodId(entry.good).base_index()` and `group_row(entry.seller, Lane::Goods, index)` (−1 for a seller outside every group). `QuarterStats::add_flows` (`aggregate.rs:114`) must merge `seller_units` too; the year, the two rings and the forked fold all go through it, and the forked fold asserts equality with the serial one under `testing` (`aggregate/collect.rs:69-87`). `input_matrix` reads the input classes (`PurchasedInput`, `StoredInput`, `PurchasedAid`, `StoredAid`) of industry `j` and shares each good's use among the industries that made it in the same scope and year, by their `FacilityOutput` and `HomeOutput` units of that good (the boundary table; `ConsignedOutput` is not a weight, B1); a good nobody in the scope made goes to row −1. `value` is the valuation (Task 11 passes the reference price).

- [ ] **Step 1: Failing tests** (U):
  - `seller_units_of_a_year_are_the_sum_of_its_quarters`.
  - `world_units_are_the_sum_of_continent_units` (per base good).
  - `the_forked_fold_has_the_seller_units_of_the_serial_one` (a hand-made quarter of 20,000 goods records from 5 sellers, 1 and 4 workers: equal and not empty; under 4,096 postings nothing forks, `collect.rs:16`).
  - `seller_units_equal_the_goods_records` (one quarter of the fixture: Σ units over groups at `Scope::World` for a good equals Σ `qty` of that quarter's `journal.goods()` for it, summed in the test before the close).
  - `one_seller_has_hhi_one_million`, `four_equal_sellers_have_hhi_250000`, `no_sales_have_no_hhi` (hand-made; spec section 9's bound follows from the first).
  - `the_matrix_uses_every_input_once` (`Σ_i use_ij` equals industry `j`'s input value in `by_industry`).
  - `consigned_output_is_no_weight` (a hand-made period with `ConsignedOutput` rows only for an industry: that industry gets no row).
  - `a_sale_belongs_to_the_group_that_owned_the_seller_then`: in one quarter a facility and a merchant each sell 3 units, change group, and sell 5, with a different number of cash and goods records before the change: the old group's row holds 3, the new one's 5, for both. The same after a save and a load between the change and the close.
- [ ] **Steps 2 to 4:** fail; implement under the label `quarter_close/seller_units`; pass. Commit.

### Task 7: H1 and H6, the moments (needs `fxmath`)

**Files:** Create `src/stats/series/moments.rs`, `src/stats/series/price_moments.rs`, `src/stats/series/demand_moments.rs`. Modify `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/aggregate/relocation.rs`, `src/stats/journal.rs`, `src/stats/save/series.rs`.

**Interfaces (produces):**

```rust
// moments.rs: every moment of a logarithm is Q32 in an i64, a raw Fx times 2^16
pub(crate) fn step(old: i64, new: i64, lambda: Fx) -> i64;  // λ·old + (1 − λ)·new in i128, rounded to nearest once, saturated
pub(crate) fn product(a: i64, b: i64) -> i64;               // Q32 × Q32 → Q32 in i128, rounded to nearest, saturated

// journal.rs, moved from `Fold::recorded_node`, which calls it
pub(crate) fn recorded_node(&self, account: Account, lane: Lane, index: usize) -> Option<i32>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PriceMoments { pub mean: Vec<i64>, pub var: Vec<i64>, pub weeks: Vec<u8> } // Q32 per market cell, by cell index; weeks <= 52
impl PriceMoments {
    pub(crate) fn observe_week(&mut self, nodes: &NodeTable, markets: &MarketStore,
        due: [bool; WorldLevel::COUNT], periods: [u32; WorldLevel::COUNT], lambda_week: Fx);
    pub fn of(&self, cell: usize) -> Option<(i64, i64)>; // mean and variance, Q32; None under 13 weeks (spec section 13)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DemandMoments {
    pub mean_ln_q: i64, pub mean_ln_p: i64, pub cov: i64, pub var_ln_p: i64, pub quarters: u8, // Q32
    pub mean_units: i64, pub var_units: i64, pub weeks: u8,   // raw Fx, by `ew_update`: whole units need no finer scale
}
pub type DemandBook = BTreeMap<(Scope, i32), DemandMoments>; // (scope, base good)
pub(crate) fn week_units(world: &WorldState, nodes: &NodeTable, week: i32) -> BTreeMap<(Scope, i32), i64>;
pub(crate) fn observe_week(book: &mut DemandBook, units: &BTreeMap<(Scope, i32), i64>, lambda_week: Fx);
pub(crate) fn close_quarter(book: &mut DemandBook, stats: &QuarterStats, lambda_quarter: Fx);
```

H1 rule **[Planner]** (C4). On a week when the cell's level is due, with `n` its period in weeks, `price > 0` and `prev_price > 0`: `d = ln(price) − ln(prev_price)`; weekly observation `x = d / n`; `mean ← λⁿ·mean + (1 − λⁿ)·x`; `var ← λⁿ·var + (1 − λⁿ)·(d − n·mean_new)² / n`; `weeks ← min(52, weeks + n)`. `λⁿ` is `lambda_week.powi(n)`, computed once per level. With `n = 1` this is the step of `ew_update` at a finer scale: `mean`, `var` and `x` are Q32. **Why Q32 (review 4):** a raw `Fx` step is 1.5 × 10⁻⁵, so a weekly standard deviation under 0.3 percent has a variance under one step, and a mean stops moving within 1.5 × 10⁻⁴ of its goal. The first step of a level is shorter than its period (`src/schedule.rs:50-55`), so `x` of a first observation is too small; it only sets the mean, whose weight has halved after 13 weeks. The first observation sets the mean to itself and the variance to 0. A cell without a price is left as it is. The cells are **all** market cells, by their index in `MarketStore`, as the spec has it; `price_cells` would leave out every good without base demand (`src/stats/prices.rs:62`), raw materials and metals among them.

H6 weekly. `week_units` walks the tail of `journal.goods()` back while `turn == week` (as `record_carriage_week` walks the records, `carriage.rs:45-50`). The seller's scopes need no fold: `node = journal.recorded_node(seller, Lane::Goods, index)`, or `seller.node(world)` when there is none, as the fold has it (`aggregate/relocation.rs:42-55`), so a sale made before a move in the same week stays at the old node; then `Scope::Region(nodes.ancestor_at(node, Region))`, `Scope::Nation(nodes.ancestor_at(node, Nation))`, `Scope::Continent(nodes.continent[node])` and `Scope::World`, leaving out a level the node is above. Then `ew_update(mean_units, var_units, units, λ_week)`; a good with no sale in the week observes 0 once it has an entry. H6 quarterly: from `seller_units` of the closed quarter, `q = Σ units`, `p = Σ value / Σ units`; with `a = ln q`, `b = ln p`: the two means by `λ_quarter`, `cov ← λ·cov + (1 − λ)·(a − mean_a_new)·(b − mean_b_new)`, `var_ln_p` the same with `b` twice, all in Q32. Both deviations are from the new means because `ew_update`'s are: with the old means in `cov` alone, the elasticity `cov / var` (F3) would be too large by `1 / λ²`, 1.41 times at 841 permille. The first quarter sets the means and leaves `cov` and `var_ln_p` at 0. A quarter with `q = 0`, or whose `p` is zero in raw `Fx` (goods given away, or a value too small), is skipped and changes nothing: `ln` of zero reads as the smallest step and would look like a price crash. The products and the weights of `cov` and of H1's `var` are made in `i128` and saturate once at the end; `Fx` multiplication wraps.

- [ ] **Step 1: Failing tests** (U): `a_steady_price_has_zero_mean_and_variance`; `a_price_that_doubles_every_step_has_mean_ln2_per_period` (periods 1 and 4: `mean·n` within 2⁻¹⁰ of `ln 2`, the variance under 2⁻¹⁰); `a_four_week_cell_moves_only_on_its_step` (three non-due weeks leave the three vectors equal); `weeks_stop_at_52`; `no_figure_under_13_weeks`; `an_alternating_price_has_positive_variance_and_near_zero_mean` (price ×2 then ÷2, 40 steps: `var > 0`, `|mean| < 2⁻⁸`); `the_demand_variance_of_constant_sales_is_zero`; `a_one_percent_move_has_its_variance` and `a_tenth_of_a_percent_move_has_its_variance` (price 10000 and 10100, then 10000 and 10010, in turn for 200 weeks: `var` within 10 % of `(2λ/(1 + λ))² · ln²(ratio)`, the limit of the rule for a move that changes sign every week; the second is 0 at the raw `Fx` scale); `the_weekly_units_of_a_quarter_sum_to_its_seller_units` (13 weeks of `week_units` for a good equal the quarter's `seller_units` for it, at every scope: the weekly pass and the fold are two paths; and in a hand-made quarter in which a merchant sells 3, moves to another region and sells 5 in one week: 3 and 5 by region on both paths); `a_falling_price_with_rising_sales_gives_a_negative_cov` (hand-made, 8 quarters); `a_constant_elasticity_is_recovered` (12 hand-made quarters with `q = 10¹⁰ / p²` and `p` going round 1000, 1250, 800, 1100: `cov / var_ln_p` within 1/50 of −2; old means in `cov` would give −2.83); `moments_do_not_overflow_at_the_price_limits` (prices 1 and `i32::MAX` alternating: no panic, `var` finite and not negative); `a_quarter_of_zero_value_changes_no_moment`; `a_good_without_base_demand_has_a_volatility`.
- [ ] **Steps 2 to 4:** fail; implement, calling `PriceMoments::observe_week` in `finish_week_evidence` after `prices.observe_week` (label `stats/series/prices`) and the demand pass after it (label `stats/series/demand`); pass with Task 1's two tests. Record the market-cell count of the full-scale world in the report (build only, no run). Commit.

### Task 8: H3, the accrual rate and the spread of the issuer

**Files:** Create `src/stats/series/rates.rs`. Modify `src/agents/credit_system.rs`, `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/save/series.rs`.

**Interfaces (produces):**

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RateHistory {
    pub rate: BTreeMap<i32, Ring>,    // by issuer (a group row, or !nation for a state, as bond_evidence::seat): raw Fx per year
    pub spread: BTreeMap<i32, Ring>,  // over the lowest rate of the issuer's continent that quarter
}
impl RateHistory {
    pub(crate) fn close_quarter(&mut self, ctx: &SimContext);
    pub fn lowest(&self, continent: i32, nodes: &NodeTable, world: &WorldState) -> Option<Fx>; // of the last point
}
// src/agents/credit_system.rs: the one place the rate is read
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BondRate { pub class: Fx, pub spread_permille: i64 } // the config rate of the class; `state_spread`, 0 for a company
impl BondRate {
    pub fn of(world: &WorldState, config: &SimulationConfig, issuer: i32) -> Self;
    pub fn weekly(self, face: i64) -> i64; // the two terms of `weekly_accrual` as they are, each rounded down once
    pub fn yearly(self) -> Fx;             // class + spread_permille / 1000
}
```

`weekly_accrual` (`credit_system.rs:101-114`, called by `service_bond` at 267) becomes `BondRate::of(world, config, issuer).weekly(face)`: the same two terms with the same rounding, so no bond accrues a coin more or less. The series stores `yearly()` of the same value, so the series and the accrual cannot drift. An issuer has a point in a quarter when it has a bond with face above zero at the quarter end. The point is the rate the last week of the quarter accrued at: the year-end snapshot that moves the fiscal credit runs after the statistics (`src/pipeline.rs:327-341`), so a new spread is first seen at the next quarter end. **This is not a market yield**: there is no bond price and no bond market in this package. The office table and the view name the line "accrual rate". Two different spreads are in play: `BondRate::spread_permille` is C1's, over the class rate; `RateHistory::spread` is over the lowest rate of the continent.

- [ ] **Step 1: Failing tests** (U): `a_state_issuer_carries_the_state_rate_and_a_company_the_company_rate`; `an_issuer_without_bonds_has_no_point`; `the_spread_is_the_rate_less_the_continents_lowest` (a continent with a state without credibility spread and a company issuer: spreads 0 and `company − state`; a continent with companies only: all 0); `the_series_is_the_rate_the_bond_really_accrued` (one state bond with a spread above zero and one company bond, one week, no payment: `interest` rose by `x` with `abs(x − yearly().mul_int(face) / 52) <= 3 + face / (52 × 65536)`: at most one coin for each rounded term and one for the comparison, and the spread cut to a raw step); `the_rate_moves_when_the_issuers_spread_moves` (no new issue between two quarter ends, the nation's fiscal credit lowered in between: the second point is higher by the change of `state_spread` over 1000); `two_state_issuers_can_differ`; `a_company_has_no_spread`.
- [ ] **Steps 2 to 4:** fail; implement; pass. Commit.

### Task 8b: The road toll has a kind of its own

**Files:** Modify `src/stats/journal.rs` (enum), `src/stats/save.rs` (tag), `src/stats/cash_tables.rs`, `src/stats/aggregate/reconciliation.rs`, `src/agents/merchants/job_trip.rs`, `src/agents/merchants/flow_requests.rs`, `src/agents/intermediation/arrears.rs`; the tests that name the old kind.

**Interfaces (produces):** `TransferKind::RoadToll`, the last variant, so the order of the kinds before it does not change. Save tag: the next free one after 46 when this package joins. The state bond plan takes 47 for `CrownGrant`; whichever lands second takes the next and does not reuse the other's.

A pure relabel (lead 2026-12-22): the same payer, payee, amount and time, in the same order; no behaviour changes. `stats.history` is outside the world hash, so the scratch comparison must not move.

**Posting sites.** These three change from `Tax` to `RoadToll`:

| Site | Payer | What |
|---|---|---|
| `agents/merchants/job_trip.rs:179` (the first kind given to `transport_kind`) | `Merchant` | the toll of a merchant's own trip. The unpaid part's accrual takes the same kind through `accrue_job_debt` (`job_coins.rs:404-407`) |
| `agents/intermediation/arrears.rs:124` (`DebtKind::Toll` of a merchant) | `Merchant` | the same toll, paid late |
| `agents/merchants/flow_requests.rs:453` | `RequestEscrow` | the toll when the merchants' flow brings goods to a request |

These stay as they are: `ShipperToll` everywhere (the cargo of a company or a carriage contract); the player's customs (`commands/travel.rs:416`), which are no merchant's; income, luxury, share income and severance tax.

**Readers of `Tax`.** Every place in `engine/` that treats `Tax` by name:

| Reader | Must read `RoadToll` too | Why |
|---|---|---|
| `stats/aggregate/reconciliation.rs:77` (`leg_issue`) | **yes** | A toll across a currency border has two legs that do not pair. Without the new kind beside `Tax` and `FxFee`, a facility's request toll becomes a false reconciliation issue |
| `stats/cash_tables.rs:42` (`LINES`) | **yes**, its own row `(RoadToll, "상인 통행세", Ordinary)` after `ShipperToll` | A kind without a row is lost from the government, external and flow-of-funds tables. "조세" falls by the toll and the totals stay |
| `stats/save.rs:911` (`wire_enum!`) | **yes**, the new tag | Does not compile without it |
| `agents/intermediation/tax_books/postings.rs:500-521` (`deduction`) | no | `Tax` falls in the `_` arm (no deduction), and so does `RoadToll`. Adding it beside `ShipperToll` would change company tax |
| `stats/disclosure.rs:528-535` (`add_native_cash`) | no | Both fall in the operating arm |
| `agents/income_tax.rs:316` | no | Reads only the severance tax it has just paid |
| `stats/save/intermediation.rs:38` | no | The charges of a household's foreign purchase (luxury tax) |
| `views/receipt.rs:79` | no | The player's own legs; the player's customs stay `Tax` |

Outside this package: "Other lanes".

- [ ] **Step 1: Failing tests** (U):
  - In `agents/merchants/system/payment_tests.rs` the expected kind of a merchant's toll becomes `RoadToll` (lines 174, 185, 245, 404, 411, 527, 528). **Nothing else in those assertions changes**: payers, payees, amounts and order as they are. That is the proof of the relabel.
  - `a_request_toll_is_a_road_toll` (in `flow_job/aggregate_tests.rs`, on a road with a toll): the records of one filled request with payer `RequestEscrow` and a treasury as payee are `RoadToll`, and their sum is `Σ per_unit × qty`.
  - `a_merchants_severance_tax_stays_tax`: the severance tests in `hiring/lifecycle_tests.rs` and `hiring/succession_tests.rs` pass unedited.
  - `every_transfer_kind_has_one_cash_line` (`cash_tables_tests.rs`): for every tag 0 to 255 that the save table reads as a kind, `LINES` holds that kind exactly once. It tries all tags, because the two plans may leave a gap.
  - `a_road_toll_leg_is_no_reconciliation_issue`: a facility's request toll with its payee in another currency: `leg_issue` gives `None`.
  - `a_road_toll_is_no_company_deduction`: `deduction(TransferKind::RoadToll)` is `None`.
- [ ] **Step 2:** Run; fail. **Step 3:** Implement. **Step 4:** Pass, and the scratch comparison with every hash equal to the base's. If a hash moves, **stop** and report: the change is not a pure relabel. Commit.

### Task 9: The boundary tables in code

**Files:** Create `src/stats/macro_accounts.rs` (`pub mod` in `src/stats/mod.rs`), `src/stats/macro_accounts/lines.rs`, `src/stats/macro_accounts_tests.rs`. Modify `src/stats/production_accounts.rs` (`ProductionClass::ALL` becomes `pub(crate)`).

**Interfaces (produces):**

```rust
// lines.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductionRole { MarketOutput, OwnAccountOutput, Intermediate, Memo, Comparator }
pub fn production_role(class: ProductionClass) -> ProductionRole;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum BoundaryLine {
    PublicWages, PrivateWages, Construction, Dividends,                      // in GDP
    ServiceWages, CompanyDividends, PassedOnDividends,                       // memo
    WagesFromExcess, WagesToTowns, WagesFromBonds, WagesForRoads,            // memo: PublicWages again, by source (Task 9b)
    Subsidy, ShipperToll, RoadToll, CompanyTax, TaxHouseholds, TaxMerchants, TaxOther, // memo
}
pub fn boundary_line(record: &Record) -> Option<BoundaryLine>; // of a record that is no received leg; never a line by source
```

`production_role` and `boundary_line` are the two tables of "The boundary of GDP", as exhaustive matches with no wildcard arm. `boundary_line` reads the kind and the **accounts**: a wage kind (`office::is_wage`) from `Account::BankReserve` is `PublicWages`, from `Account::Noble` or `Account::Player` `ServiceWages`, from any other account `PrivateWages`; a `Dividend` from `Account::Households` is `PassedOnDividends`; from any other account to `Households`, `Player`, `Noble`, `BankReserve`, `BankVault`, `NationalCustody` or `InternationalReserve` it is `Dividends` (no dividend is posted through the exchange at the base, so such a record is unlinked; the survey of Step 1 reports a site that breaks this), to any other account `CompanyDividends`; `CompanyTax` is positive and `CompanyTaxRefund` negative in one line; `Tax` goes to one of three lines by payer (`Account::Households`, `Account::Merchant`, other).

- [ ] **Step 1: Survey, in the report.** A table of every call site that posts a wage kind, `Construction`, `Dividend`, `Tax`, `ShipperToll`, `RoadToll`, `Subsidy`, with the payer's account variant and what the payment is for. This is a record for the lead; it stops nothing.
- [ ] **Step 2: Failing tests** (U):
  - `every_production_class_has_the_role_of_the_boundary_table`: a literal list of (class, role) for all 18, compared with `production_role`.
  - `a_reserve_wage_is_public_and_other_wages_are_private` (hand-made records to `Households`: `BankReserve` gives `PublicWages`; a state enterprise's `Group`, the same sector S13, gives `PrivateWages`, so the account decides and not the sector; a `Facility`, S11, gives `PrivateWages`).
  - `a_nobles_wage_is_no_company_wage` (`Noble → Households` gives `ServiceWages`).
  - `every_dividend_has_the_line_of_its_accounts`: hand-made records: `Venture → BankFund`, `Facility → Group` for a company and for a state enterprise give `CompanyDividends`; `Venture → Households`, `Group → BankReserve`, `Group → Player`, `Group → BankVault`, `Group → NationalCustody`, `Group → InternationalReserve` (unlinked) give `Dividends`; `Households → Player` and `Households → Group` give `PassedOnDividends`.
- [ ] **Step 3:** Run; fail. **Step 4:** Implement. **Step 5:** Pass. Commit.

### Task 9b: The weekly boundary record

**Files:** Create `src/stats/macro_accounts/record.rs`. Modify `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/save/series.rs`, `src/stats/journal.rs`, `src/agents/state_spending.rs`, `src/agents/credit_system.rs`, `src/agents/roads.rs`, `src/commands/bonds.rs`, `src/preview.rs`. Test: `src/stats/macro_accounts_tests.rs`.

**Interfaces (produces):** `StatsSeries` gains `boundary: BoundaryFlows` and `public_wages: PublicWageMarks`.

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoundaryTotals { pub local: i128, pub reference_q16: i128 }
pub type BoundaryFlows = PeriodSeries<(i32, u8), BoundaryTotals>; // (region, line)
pub(crate) fn record_week(flows: &mut BoundaryFlows, world: &WorldState, nodes: &NodeTable, week: i32);
/// Q16 of the scope's coins; the world in reference coins.
pub fn line_total(rows: &PeriodRows<(i32, u8), BoundaryTotals>, nodes: &NodeTable, scope: Scope, line: BoundaryLine) -> i128;

// record.rs
/// Where the coins of a public wage came from. The posting site knows; the record does not.
#[repr(u8)]
pub enum PublicWageSource { Excess = 0, Towns = 1, Bonds = 2, Roads = 3 }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublicWageMarks { pub ranges: Vec<(u8, u32, u32)> } // source, first and end index in `journal.records()`; of the running week
impl PublicWageMarks {
    pub(crate) fn pay(world: &mut WorldState, source: PublicWageSource, post: impl FnOnce(&mut WorldState) -> i64) -> i64;
    pub fn source_of(&self, index: usize) -> Option<PublicWageSource>;
}
```

`record_week` walks the week's journal records from the tail while `turn == week`. It first collects the `received` indices of the week's `foreign_flows()` (from the tail, while a flow has an index in the week) and skips those records on every line. The row's region is that of the **payer's** node for `PrivateWages`, the three dividend lines and the tax and toll lines (the producer's place, where its output is counted; a facility pays part of its wages to households elsewhere, `src/agents/production/upkeep.rs:189-212`), and of the **payee's** node for `PublicWages`, `ServiceWages`, `Construction`, `Subsidy` and `CompanyTaxRefund` (the payer sits at a seat, the work is done where the pay arrives; a refund goes back to where the tax was booked). For the paid leg of a linked flow it is always the payer's node, because the payee of that leg is a reserve and the amount is in the payer's coins; `nodes.ancestor_at(node, Region)`, or the node itself when it has no region, as `production_accounts.rs:262-263`. The currency and the rate of a posting are taken exactly as `Fold::write_local_posting` takes them (`aggregate.rs:526-545`); that lookup moves into one `pub(super)` function used by both, so the world totals of the two paths can be compared. The reference figure is `i128::from(reference_value(..)) << 16`: whole reference coins per posting, as the fold has them (`aggregate.rs:905`), and not the exact Q16 product `production_accounts.rs:281` keeps. It is called in `finish_week_evidence` beside `record_carriage_week` (`aggregate.rs:1022`), under the label `stats/series/boundary`, then `finish_week`. The seat of a merchant or a group is the recorded node of the posting (`Journal::recorded_node`, `Lane::Cash`), else `node(world)`, as the fold has it. No dividend is linked at the base; a `debug_assert!` says so for every linked record, so a new site that breaks the dividend rule is noticed.

**Public wages by source (memo; review 4, S4) [User 12-23].** No new kind and no change of the boundary: the records keep the kind `Wage` and stay in `PublicWages`. The five call sites that post them, two of them for a bond issue (note under the boundary tables), wrap the call they make today in `PublicWageMarks::pay`, which runs it and notes the range of record indices it wrote. `record_week` adds a record that has a mark to its line by source as well, with the same region and value, and empties the marks at the end. The marks are saved, because the player may buy a bond and save within one week; `valid_for` checks that the ranges are ordered, do not overlap and lie inside the journal. A command preview applies the command and puts the world back, so `preview.rs` takes the marks out and back beside `bond_evidence` (`src/preview.rs:162,207`). Nothing reads the marks but `record_week`.

- [ ] **Step 1: Failing tests** (U):
  - `a_foreign_wage_is_counted_once`: a merchant of continent A pays 60 to `InternationalReserve(A)`, `InternationalReserve(B)` pays 40 to households of B, linked by `link_foreign`: one `PrivateWages` row, in the region of the merchant's home, `local == 60`. The same pair without the link gives two rows, so the link is what is read.
  - `a_foreign_toll_is_counted_once` (the same with `RoadToll`).
  - `a_refund_is_booked_where_the_tax_was` (a company in region A pays `CompanyTax` 30 and gets `CompanyTaxRefund` 10 from the treasury's hold at the nation's seat: one row, A's, of 20).
  - `a_wage_paid_to_another_region_stays_with_the_payer` (a facility in region A pays a household in region B: the row is A's).
  - `a_refund_lowers_company_tax`.
  - `a_road_toll_is_no_tax_line` (a `RoadToll` and a `Tax` record from the same `Merchant`: one row in `RoadToll`, one in `TaxMerchants`).
  - `wages_agree_with_the_quarter_fold`: on `journal_tests::fixture()` after one closed quarter, at `Scope::World`: `line_total` of `PublicWages`, `PrivateWages` and `ServiceWages` together equals 2¹⁶ times the sum of the `cash` lanes of `stats_history.quarters` whose kind `is_wage` **plus the paid legs** of that quarter's `foreign_flows()` of those kinds, each at `reference_value` of its own rate span: the fold writes a linked leg to the continents, nations and regions but not to the world (`aggregate.rs:444-455`). The same test runs on a hand-made quarter that holds a foreign wage, in case the fixture has none. The weekly record and the quarter fold are computed apart.
  - `dividends_agree_with_the_quarter_fold`: the same for `Dividend`, with the three dividend lines together.
  - `construction_agrees_with_the_quarter_fold`: the same for `Construction`.
  - `a_year_of_boundary_rows_is_the_sum_of_its_quarters`.
  - `public_wages_by_source_add_up_to_public_wages`: every scope and quarter of a run with an excess reserve, a state bond and a road owned by a nation: the four lines by source (excess, towns, bonds, and road upkeep, without which the sum is short) add up to `PublicWages`, which is `production.government`, and at `Scope::World` over the run each is above zero. `PublicWages` comes from the kind and the payer, the sources from the marks: a posting site that is not marked opens it.
  - `a_bought_state_bond_is_marked_as_bond_wages`: the command `BuyBond` on a state issuer for 100: `WagesFromBonds` is 100; the same after a save and a load between the command and the end of the week.
  - `a_preview_leaves_no_mark` (a preview of the same command: the marks and `stats.history` are equal before and after).
- [ ] **Step 2:** Run; fail. **Step 3:** Implement. **Step 4:** Pass. If one of the three agreement tests still fails, write the posting and the amount in the report and **stop**: do not loosen the assertion. Commit.

### Task 10: GDP by production and by income

**Files:** Create `src/stats/macro_accounts/gdp.rs`. Test: `src/stats/macro_accounts_tests.rs`.

**Interfaces (produces):**

```rust
// every value in Q16 of the scope's coins (the world in reference coins)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Production { pub market_output: i128, pub own_account: i128, pub government: i128, pub construction: i128, pub intermediate: i128 }
impl Production {
    pub fn market_value_added(&self) -> i128; // market_output − intermediate
    pub fn gdp(&self) -> i128;                // market_output + own_account + government + construction − intermediate
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Income {
    pub wages: i128, pub public_wages: i128, pub construction_pay: i128, pub own_account: i128,
    pub dividends: i128, pub retained_and_margin: i128, // the closing line
}
impl Income { pub fn gdp(&self) -> i128 }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memo {
    pub product_subsidy: i128, pub aid_subsidy: i128, pub subsidy_paid: i128, pub shipper_toll: i128, pub road_toll: i128,
    pub company_tax: i128, pub tax_households: i128, pub tax_merchants: i128, pub tax_other: i128,
    pub service_wages: i128, pub company_dividends: i128, pub passed_on_dividends: i128, pub transport_bought_in: i128,
    pub wages_from_excess: i128, pub wages_to_towns: i128, pub wages_from_bonds: i128, pub wages_for_roads: i128, // of public_wages
    pub unpriced_output_units: i64, pub unpriced_input_units: i64,
}
type Boundary = PeriodRows<(i32, u8), BoundaryTotals>;
pub fn production(period: &ProductionPeriod, boundary: &Boundary, nodes: &NodeTable, scope: Scope) -> Production;
pub fn by_industry_value_added(period: &ProductionPeriod, nodes: &NodeTable, scope: Scope) -> BTreeMap<i32, i128>;
pub fn income(production: &Production, boundary: &Boundary, nodes: &NodeTable, scope: Scope) -> Income;
pub fn memo(period: &ProductionPeriod, boundary: &Boundary, nodes: &NodeTable, scope: Scope) -> Memo;
```

Production follows the boundary table: `market_output` and `intermediate` from the production rows by role (through `ProductionPeriod::by_industry`, which gives `value_q16` per scope); `own_account` from `HomeOutput`; `government` is `line_total(PublicWages)`; `construction` is `line_total(Construction)`. `by_industry_value_added` is the market and own-account rows per industry (industry −1 holds home output and transport, `production_accounts.rs:371`).

Income: `wages` is `line_total(PrivateWages)`, `dividends` is `line_total(Dividends)`; `public_wages`, `construction_pay` and `own_account` are the three production numbers again; `retained_and_margin = production.gdp() − (the five lines above)`. So `income.gdp() == production.gdp()` by construction; it is said in the office table's row label ("유보 이익과 유통 마진 (맞춤 줄)") and is **not a test on the struct** (S1); the test reads the lines back from the published table, where a lost or rounded line would open it. What the tests check is that each recorded line is the right one, and the size of the closing line is reported. The equality itself proves only that the postings add up ("The boundary of GDP").

`memo.transport_bought_in` is the `TransportIntermediate` rows (not subtracted, boundary table); `unpriced_output_units` and `unpriced_input_units` are the sums of `unpriced_quantity` over the output and the input rows. They are apart because they err in opposite ways: output without a price lowers GDP, and an input taken from the store without a quote is worth 0 (`src/agents/production/job/purchase.rs:33-40`) and **raises** value added. The four wage lines are `line_total` of the lines by source and add up to `public_wages`.

- [ ] **Step 1: Failing tests** (U), on `journal_tests::fixture()` stepped 4 quarters unless said:
  - `market_output_is_the_engines_producer_boundary`: at `Scope::World`, `market_output + own_account − intermediate` equals `sum(FacilityOutput) + sum(HomeOutput) + sum(TransportOutput) − inputs`, written in the test class by class as `office_tests.rs:150-156` writes it.
  - `gdp_is_the_sum_of_industry_value_added_plus_the_two_cost_lines`: `production.gdp() == Σ by_industry_value_added + government + construction`, every scope, each quarter.
  - `a_comparator_or_memo_class_never_changes_gdp`: adding an observation of each of `ConsignedOutput`, `FacilityListOutput`, `TransportPaid`, `TransportIntermediate`, `ProductSubsidy` to a hand-made period leaves `gdp()` equal; adding one `FacilityOutput` raises it by its value.
  - `consigned_units_are_counted_once`: a hand-made period with one `FacilityOutput` row of value 100 and the `ConsignedOutput` row of the same units: `market_output == 100 << 16`.
  - `a_subsidy_changes_no_gdp_line`: a `Subsidy` record and a `ProductSubsidy` observation added: `gdp()` equal, `memo.subsidy_paid` and `memo.product_subsidy` up by the amount.
  - `public_wages_raise_gdp_by_their_cost`: a `Wage` record from `BankReserve` of 50 added to a period: `gdp()` up by `50 << 16`, `income.public_wages` up by the same, `income.retained_and_margin` unchanged.
  - `an_unpriced_input_is_shown_as_input` (a hand-made period with 10 units of `StoredInput` without a value: `intermediate` 0, `unpriced_input_units` 10, `unpriced_output_units` 0).
  - `the_wage_source_lines_change_no_gdp_line` (rows of the four lines by source added alone: `production` and `income` equal).
  - `a_facility_wage_moves_income_only`: a `Wage` record from a `Facility` of 50: `gdp()` equal, `income.wages` up by `50 << 16`, `income.retained_and_margin` down by the same.
  - `world_gdp_is_the_sum_of_continent_gdp_at_reference_rates`: `Σ` over continents of each `Production` line converted with the rows' own `reference_q16` equals the world's line.
  - `a_state_enterprises_profit_is_counted_once`: `Facility → Group` (a state enterprise) 10 and `Group → BankReserve` 10: `income.dividends == 10 << 16`, `memo.company_dividends == 10 << 16`.
  - `a_dividend_handed_on_by_households_is_counted_once`: `Facility → Households` 10 and `Households → Player` 4: `income.dividends == 10 << 16`, `memo.passed_on_dividends == 4 << 16`.
- [ ] **Step 2:** Run; fail. **Step 3:** Implement.
- [ ] **Step 4: Report**, for a 3-year free run at `Scope::World` (long gate, with the user's yes): each line of `Production`, `Income` and `Memo` per year, and the closing line as permille of GDP. For information only: no test takes a number from it, and no test bounds the closing line. That it stays within GDP is an economic expectation; in a bad year wages and dividends can exceed output.
- [ ] **Step 5:** Pass. Commit.

### Task 11: Real GDP and the deflator

**Files:** Create `src/stats/macro_accounts/real.rs`. Modify `src/stats/series.rs`, `src/stats/save/series.rs`.

**Interfaces (produces):**

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReferencePrices {
    pub good_q16: BTreeMap<i32, i64>, // good-grade -> reference coins per unit, raw Fx
    pub rate: Vec<i64>,               // by continent: reference coins per local coin in year 2, raw Fx
}
impl ReferencePrices {
    pub(crate) fn from_reference_year(year: &ProductionPeriod, nodes: &NodeTable) -> Self;
    pub fn is_set(&self) -> bool;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Real {
    pub gdp: i128,            // Q16 of the scope's reference-year coins (local below the world)
    pub goods_deflator: Fx,   // nominal goods output / real goods output (gross)
    pub deflator: Fx,         // nominal GDP / real GDP
}
pub fn real(period: &ProductionPeriod, nominal: &Production, prices: &ReferencePrices, nodes: &NodeTable, scope: Scope) -> Option<Real>;
pub fn real_goods_output(period: &ProductionPeriod, prices: &ReferencePrices, nodes: &NodeTable, scope: Scope) -> Option<(i128, i128)>; // (nominal, real), Q16 of the scope's coins
```

Reference prices **[Planner]** (C2, S6). The reference year is year 2, the year of the CPI's market basket. They are taken from the yearly production period of year 2, which holds each row in local coins and in reference coins (`production_accounts.rs:271-284`), so no price evidence and no rate series is needed:

- `good_q16[g]` = `Σ reference_q16 / Σ (quantity − unpriced_quantity)` over the world's `FacilityOutput` and `HomeOutput` rows of the good in year 2; when the good had no priced output, the same over its four input classes; when it had neither, the good has no reference price.
- `rate[c]` = `Σ reference_q16 / Σ local_value` over the continent's goods output rows of year 2: the year's rate weighted by output value. A continent without output in year 2 has no rate and its scopes have no real figure.

They are set once, in `close_period` at the close of year 2, before that close's figures are computed, and saved in `StatsSeries`. **Rule (S5):** a period has real figures if and only if `is_set()` when it closes. So year 1 and quarters 1 to 3 of year 2 have none and are never filled later; quarter 4 of year 2, year 2 and everything after have them.

Real GDP, double deflation:

1. Goods rows with a reference price (`FacilityOutput`, `HomeOutput`; the four input classes): `R = Σ (quantity − unpriced_quantity) × good_q16`, in reference coins. For the world the real value is `R`. For a scope on continent `c` it is `R × ONE / rate[c]` in `i128`, divided once on the sum: the scope's year-2 local coins.
2. `nominal_goods` and `real_goods` are the nominal and real value of the scope's goods **output** rows of step 1, `nominal_goods` from the rows' `local_value << 16` below the world and `reference_q16` for the world. `goods_deflator = nominal_goods / real_goods`, for publication. It is the gross output deflator, not the deflator of value added (S7): value added can be near zero and its deflator would be unbounded.
3. Every other line (`TransportOutput`, `FacilityHaul`, government, construction, and goods rows without a reference price or without a price) is `nominal × real_goods / nominal_goods` in `i128` with a checked product, not a division by the rounded `goods_deflator`.
4. `real.gdp` = real output lines − real intermediate lines. **There is no conversion at the end** (lead 2026-12-23): below the world every figure of steps 1 to 3 is in local coins from the start, so a change of the exchange rate moves no real line. `deflator = nominal.gdp() / real.gdp`.

**The level of a deflator below the world (review 4).** The reference price of a good is a world mean. So in the reference year only the world's goods deflator is 1; that of a continent, nation or region is its **relative price level** (its local prices, at the year's rate, over the world's). It is a real figure and not a fault, and it cancels in every change over time and in the quantity check. The row label says it (Task 13).

`None` when the prices are not set, when the scope's continent has no rate, when `nominal_goods` or `real_goods` is not above zero, when a checked product overflows, when `real.gdp` is not above zero, or when either deflator is zero in raw `Fx` or does not fit it.

- [ ] **Step 1: Failing tests** (U):
  - `the_reference_year_revalues_to_itself`: for year 2 at `Scope::World`, `0 <= nominal_goods − real_goods < Q` in raw units, with `Q` the priced quantity summed over the goods: each unit price is truncated by less than one raw unit and then multiplied by its quantity. Only goods whose reference price comes from output rows take part, which are all with a priced output.
  - `below_the_world_the_reference_year_shows_the_relative_price_level`: two continents, rate 1 each, one good, year 2: 10 units at 6 and 10 units at 4, so the reference price is 5: the goods deflator is 1.2 and 0.8 within one raw unit, and 1 for the world; twice every price in year 3 gives 2.4 and 1.6.
  - `real_gdp_does_not_move_with_the_price_level`: two hand-made periods with equal quantities and every value doubled give equal `real.gdp` and deflators doubled within one raw unit.
  - `twice_the_quantities_double_real_gdp`: every quantity and value doubled against the reference year: `real.gdp` doubled, `deflator` unchanged.
  - `real_figures_begin_exactly_when_the_prices_are_set` (Review Focus 3): 3 years of the fixture: `None` for year 1 and quarters 1 to 3 of year 2; `Some` for quarter 4 of year 2, year 2 and each later period of the world.
  - `world_real_goods_output_is_the_sum_of_the_continents`: each continent's `real_goods` times its `rate`, over `ONE`, added up, is below the world's by less than `Σ (rate[c] / ONE + 1)` raw units and never above it (the one division per continent). On a hand-made period in which every continent has a rate.
  - `an_exchange_rate_moves_no_real_line_below_the_world`: one continent, year-2 rate 2, rate of the period 3; 10 units of a good at local price 5 in both years and `TransportOutput` 20: `goods_deflator` and `deflator` are 1, `real.gdp == 70 << 16`. Reference coins in the ratio would give a deflator of 1.5.
  - `a_service_line_is_deflated_by_the_gross_goods_deflator`: a hand-made period with goods output 200 at reference value 100 and `TransportOutput` 50: real transport is 25.
  - `an_empty_scope_and_a_scope_without_a_rate_have_no_real_figure` (Review Focus 5).
  - `a_deflator_of_zero_gives_no_real_figure` (real goods output above zero with a nominal value of 0, and with a ratio below 2⁻¹⁶: `None`, no panic).
  - `a_good_without_a_reference_price_is_deflated_not_dropped`: its nominal value times `real_goods / nominal_goods` is in `real.gdp`.
- [ ] **Steps 2 to 4:** fail; implement; pass. Commit.

### Task 12: Money, velocity, real balances and real interest

**Files:** Create `src/stats/macro_accounts/money.rs`. Modify `src/stats/price_index.rs` (a `pub(super) fn` that returns the year-2 basket index as a number).

**Interfaces (produces):**

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuantityCheck {                  // raw Fx; change on the period before. Filled by Task 14
    pub dln_m: i64, pub dln_v: i64, pub dln_y: i64,
    pub dln_p_deflator: i64, pub residual_deflator: i64,          // dln_m + dln_v − dln_p − dln_y
    pub dln_p_cpi: Option<i64>, pub residual_cpi: Option<i64>,    // the gap of the two price measures
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Money {
    pub m0_mean_q16: Option<i128>,          // continents and the world only
    pub m1_mean_q16: i128, pub m2_mean_q16: i128,
    pub velocity: Option<Fx>,               // GDP_nominal / mean(M1); None when M1 is not above 0 or the ratio does not fit i64
    pub cambridge_k: Option<Fx>,            // mean(M1) / GDP_nominal; None when GDP is not above 0 or the ratio does not fit i64
    pub real_balances_q16: Option<i128>,    // mean(M1) × 10000 / CPI (year-2 basket)
    pub check: Option<QuantityCheck>,       // None until Task 14
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RealRates { pub inflation: Fx, pub loan_nominal: Fx, pub loan_real: Fx, pub bond_nominal: Option<Fx>, pub bond_real: Option<Fx> }
pub fn money(totals: &RegionalTotals, weeks: u32, gdp_nominal: i128, cpi: Option<i128>, has_issuer: bool) -> Money;
pub fn real_rates(inflation: Option<Fx>, loan: Fx, bond: Option<Fx>) -> Option<RealRates>; // (1 + i) / (1 + π) − 1; None without inflation or when 1 + π is not above 0
```

Sources, all read in the closing turn (S10): the money means are Task 4's; the CPI is the year-2 basket index of `price_index`; inflation is `FinanceState::published_inflation` of the continent as it stands at the close (`src/agents/finance.rs:126`: the figure of the last new year, C11), and **absent while `published_year` is −1** (`finance.rs:122,184`): the stored 0 of that time is no inflation figure, and `RealRates` is then `None`; the world's inflation and bond rate are the means of its continents that have one, weighted by their `m1_mean_q16` in reference coins; the loan rate is the nation's `FinanceState::loan_rate` (`finance.rs:111`; a continent and the world take the mean of their nations weighted by `m1_mean_q16`); the bond rate is `RateHistory::lowest` of the continent (Task 8). `RealRates` is made for nations, continents and the world. The quarter's velocity is quarterly (a quarter's GDP over the quarter's mean M1); the year's is yearly. M1 and M2 are sums of balances seated in the scope (C14); M0 is by currency. The two are checked against each other on continents and the world only, in Task 4.

Tolerances, derived: `velocity` is truncated to 2⁻¹⁶, so `velocity × M1` is below GDP by less than `M1 × 2⁻¹⁶`; `k × V` is below 1 by less than `(k + V) × 2⁻¹⁶`.

- [ ] **Step 1: Failing tests** (U):
  - `velocity_times_money_is_nominal_gdp`: `0 <= gdp − ((i128::from(velocity.raw()) * m1_mean_q16) >> 16) <= (m1_mean_q16 >> 16) + 1`, for hand-made pairs (3, 7), (10⁹, 3), (1, 10¹²) and every scope of the fixture.
  - `k_is_the_inverse_of_velocity`: `(ONE − k × V).raw()` is between 0 and `((k.raw() + V.raw()) >> 16) + 2`.
  - `m2_is_at_least_m1`.
  - `no_m0_below_a_continent` (`has_issuer` false: `m0_mean_q16` is `None`, M1 and velocity are `Some`; Review Focus 4).
  - `velocity_is_absent_when_money_is_zero_and_k_when_gdp_is_zero` (Review Focus 5).
  - `a_ratio_that_does_not_fit_is_absent` (M1 of 1 and GDP of 10¹⁵ raw: `velocity` is `None`, `k` is `Some`; the reverse for `k`).
  - `no_real_rate_before_the_first_publication` (`published_year` −1: `rates` is `None`, not equal to the nominal rate); `no_real_rate_when_prices_fell_to_nothing` (π = −1: `None`).
  - `real_balances_halve_when_the_index_doubles`.
  - `fisher_is_exact_at_zero_inflation` (`loan_real == loan_nominal`); `the_real_rate_is_negative_when_inflation_exceeds_the_rate`; `the_real_rate_falls_as_inflation_rises` (three inflations, strictly falling).
- [ ] **Steps 2 to 4:** fail; implement; pass. Commit.

### Task 13: The store, the one read function, the office tables and the view

**Files:** Modify `src/stats/macro_accounts.rs`, `src/stats/aggregate.rs`, `src/stats/office.rs`, `src/stats/series.rs`, `src/stats/save.rs`, `src/stats/save/series.rs`, `src/views.rs`. Create `src/views/statistics.rs`.

**Interfaces (produces):**

```rust
// macro_accounts.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroFigures {
    pub production: Production, pub income: Income, pub memo: Memo,
    pub real: Option<Real>, pub money: Money, pub rates: Option<RealRates>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MacroPeriod { pub year: i32, pub quarter: u8, pub by_scope: BTreeMap<Scope, MacroFigures> }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroStore { quarters: VecDeque<MacroPeriod>, yearly: VecDeque<MacroPeriod> } // 4 and 10; fields private
pub(crate) fn close_period(ctx: &mut SimContext);
/// The one read path: the office table, the view and every later NPC reader.
pub fn published(ctx: &SimContext, scope: Scope, period: Period) -> Option<&MacroFigures>;

// office.rs: Table gains Gdp and MoneyVelocity
// views/statistics.rs
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroView { pub year: i32, pub quarter: u8, pub lines: Vec<MacroLineView> }
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroLineView { pub key: &'static str, pub value: String, pub unit: &'static str } // coins | permille | ratio_q16
pub fn macro_release(ctx: &SimContext, scope: Scope, period: Period) -> Option<MacroView>;
```

`close_period` is called once in the quarter block of `finish_turn`, after `stats_history.push` and `statement_history::close` (`aggregate.rs:1113-1114`), under the label `quarter_close/macro`. In order: H2 and H3 points and H6's quarter (Tasks 2, 7, 8 move their calls here); the reference prices at the close of year 2; the figures of the closed quarter for every scope of `regional_evidence`, from the last entries of `production_evidence.quarters`, `stats_series.boundary.quarters` and `regional_evidence.quarters`; after quarter 4, the year's figures from the three `yearly` rings.

**The wire of `MacroStore`** is an `impl Wire for MacroStore` in `src/stats/macro_accounts.rs`, beside the type, because its fields are private to that module; `trait Wire` (`save.rs:573`) becomes `pub(in crate::stats)` for it. The types inside it have open fields and keep their wire in `save/series.rs`.

`published` computes the release week as `Period::published` does (`office.rs:44-49`; that arithmetic moves into one `fn released(period, completed_weeks, lag) -> bool` used by both) and returns the stored figures or `None`. `office_table` keeps its `can_receive_scope` check for the player. `Table::Gdp` and `Table::MoneyVelocity` are built from `published` only; `TableView` is unchanged (rows of `i128`): an absent figure is a row left out, and the closing line is named in its label. The tables hold raw Q16, so the column of `Table::Gdp` is "Q16 주화", as `office.rs:289` has it; a row that is no coin amount (velocity, `k`, the deflators) names its unit in the row label. `TableView` has no note, so below the world the label of a deflator row also carries its meaning: "GDP 디플레이터 (Q16, 2년 차 세계 평균 가격 = 1, 지역 간 가격 차이 포함)". The four lines by source stand under public wages, labelled as part of it. `macro_release` formats the figures of `published` and adds nothing computed: a value is a decimal string of whole coins (Q16 rounded half up), following `tests/js_safe_integers.rs`. The client's type in `web/src/sim/types.ts` is written by Claude after this task, not by the builder.

- [ ] **Step 1: Failing tests** (I) in `tests/stats_series.rs`, free world, seed 1, `statistics.publish_lag_weeks` 2 unless said:
  - `a_period_is_not_readable_before_the_lag`: with `E` the closing turn of quarter 1, `published` is `None` after turns `E`, `E + 1`, and `Some` from the turn `Period::published` first returns the quarter's `QuarterStats`; the two change in the same turn.
  - `the_view_and_the_table_show_what_was_published`: for every scope and readable period, each coin line of `macro_release` parses back to the figure in `published` rounded half up to whole coins, `(v + 32768) >> 16`, and each row of `office_table(.., Table::Gdp)` equals the raw Q16 figure, unrounded.
  - `a_save_between_close_and_release_changes_nothing` (Review Focus 2): save after turn `E`, load: `published` is still `None`; step to the release turn: the figures equal those of the run without the save.
  - `the_figures_are_in_the_save`: after `save → load` on a release turn, `published` returns equal figures without any step.
  - `lag_zero_is_readable_from_the_turn_after_the_close`.
  - `the_year_is_the_sum_of_its_quarters_for_flow_lines`: for `market_output`, `own_account`, `government`, `construction`, `intermediate`, `wages`, `dividends`: the year's figure equals the sum of its four quarters' (both stored; the year is computed from the yearly rings, the quarters from the quarterly).
  - `the_published_income_lines_close_on_gdp_exactly`: in `office_table(.., Table::Gdp)` after a save and a load, the six income rows add up to the row of GDP by production with no remainder, every readable period and scope. So the table shows raw Q16 sums, not rounded coins.
  - `the_figures_carry_the_rates_of_the_close`: change `loan_rate` of a nation in the turn after the close: the stored `rates` of the closed period do not move (S10).
- [ ] **Steps 2 to 4:** fail; implement; pass with Task 1's two tests. Commit.

### Task 14: The quantity check and H9, the Okun moments (needs `fxmath`)

**Files:** Create `src/stats/series/okun.rs`. Modify `src/stats/macro_accounts/money.rs`, `src/stats/macro_accounts.rs`, `src/stats/series.rs`, `src/stats/save/series.rs`.

**Interfaces (produces):**

```rust
// money.rs
pub fn quantity_check(now: (&Money, &Real, i128), before: (&Money, &Real, i128), cpi: Option<(i128, i128)>) -> Option<QuantityCheck>; // (.., nominal GDP)

// okun.rs
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OkunMoments {            // Q32, by `moments::step` and `moments::product`
    pub mean_du: i64, pub mean_gap: i64, pub cov: i64, pub var_gap: i64,
    pub last_unemployment: i64, pub trend_ln_y: i64, pub years: u8,
}
impl OkunMoments {
    pub(crate) fn observe_year(&mut self, unemployment: Fx, real_gdp_q16: i128, lambda_year: Fx);
    pub fn coefficient(&self) -> Option<Fx>; // cov / var_gap; None under 3 years or when var_gap is 0
}
pub type OkunBook = BTreeMap<Scope, OkunMoments>;
```

Quantity check: `dln_m = ln M1 − ln M1_before` and so on, with `V = GDP_nominal / M1` and `P = GDP_nominal / Y`, each `ln` taken of the stored figure; `None` when either period lacks a real figure, money or a positive GDP, or when a stored `V` or `P` is zero in raw `Fx`. In logs `M·V = P·Y` holds by the definitions of `V` and `P`, so the deflator residual measures rounding only; that is the spec's check (section 9) and it fails if the code takes a figure of the wrong period or scope. The CPI residual is the gap of the two price measures and is reported, not asserted. `close_period` fills `money.check` from the period before in the same ring.

H9, at a year's close, per scope with a real GDP: `u = 1 − employment_bps / 10000` (the year's regional totals); `gap = ln Y − trend_old`; `trend ← λ·trend + (1 − λ)·ln Y` (the first year sets `trend = ln Y`, `gap = 0`); from the second year `du = u − last_unemployment`, and the means, the covariance and `var_gap` are updated as H6's, in Q32, with deviations from the new means: a year's `du` and `gap` are near 0.01, and their product near seven raw `Fx` steps.

- [ ] **Step 1: Failing tests** (U):
  - `the_quantity_check_closes_with_the_deflator`: for every scope and period with a check, `residual_deflator.abs() <= 8 × 16 + Σ (65536 / x.raw() + 1)` raw, `x` going over `V` and `P` of both periods: eight `ln` calls at 2⁻¹² (16 raw) each, and the truncation of a stored ratio `x` to 2⁻¹⁶, which moves its `ln` by less than `1 / x.raw()`. A fixed 256 would fail for a small `V`.
  - `a_check_built_from_the_wrong_period_does_not_close`: `quantity_check` given `before` twice has all changes zero; given `now` of another scope with a different GDP, the test asserts the residual of the mixed call is above the tolerance (so the assertion above can fail).
  - `no_check_in_the_first_period_with_real_figures`.
  - `a_steady_economy_has_zero_gap_and_no_coefficient`; `unemployment_that_rises_as_output_falls_gives_a_negative_coefficient` (a hand-made series of 6 years); `no_coefficient_under_three_years`; `a_small_okun_slope_is_recovered` (12 years stepped on the moments directly, `gap` going round 0.01, −0.01 and `du = −gap / 2`: the coefficient within 1/20 of −0.5).
- [ ] **Steps 2 to 4:** fail; implement; pass. Commit.

### Task 16: Gate and documents

- [ ] **Step 1:** (I) `no_float_in_the_new_statistics_code`: reads every `.rs` file under `src/stats/series/` and `src/stats/macro_accounts/` and `src/stats/series.rs`, `src/stats/macro_accounts.rs`, and fails on the tokens `f32` or `f64`. (The older files of `src/stats/` use `f64` for timing and in tests, `save/deferred.rs:133-134`; they are not scanned.) (I) `two_runs_of_one_seed_publish_the_same` (two builds, 5 quarters: every `published` figure equal) and `figures_are_equal_with_one_and_four_workers`.
- [ ] **Step 2:** Run the pre-push gate of `agent-rules.md` section 4 without the commands of rule 13; in their place run the scratch comparison for both runs. Every hash is equal; record the output and the list of fixture failures (present at the base; caused only by version 25). The committed gate runs after the re-record at the M3 join, not here.
- [ ] **Step 3:** Report the size of the `stats.history` section of the free world after 3 years before and after this package, by part (H1, H8, the rest), and the market-cell count and section size of the full-scale world at turn 0 (a build, no run). The lead decides from this whether H6 and H8 keep the region scope.
- [ ] **Step 4:** `Docs/GDD/02_Data_Formats.md`: `stats.history` version 25 and its new parts. `Docs/GDD/systems/SYS_BANKING.md`: the two new office tables and the boundary tables of this plan.
- [ ] **Step 5 (only with the user's yes):** one instrumented full-scale year for the probe labels of "Expected cost per turn".

---

## Tests of spec section 9: where each runs

| Spec check | Test | Task |
|---|---|---|
| GDP three ways agree at world scope | **Not as the spec has it.** Production and income agree by construction (one closing line), so that is not a test; wages, dividends and construction are checked against the quarter fold, and the producer boundary against the engine's own sum. The published income lines close exactly (Task 13). Expenditure is not built | 9b, 10, 13 |
| Quantity check residual within rounding | `the_quantity_check_closes_with_the_deflator`, `a_check_built_from_the_wrong_period_does_not_close` | 14 |
| Idle reasons sum to 1000 permille | `idle_shares_sum_to_1000`, `every_capacity_week_ran_or_has_one_reason` | 5 |
| `HHI ≤ 1000000` | `one_seller_has_hhi_one_million`, `four_equal_sellers_have_hhi_250000` | 6 |
| Equal after save and load | `the_section_is_the_same_after_save_and_load`, `the_figures_are_in_the_save` | 1, 13 |
| Two runs of one seed equal | `two_runs_of_one_seed_give_one_section`, `two_runs_of_one_seed_publish_the_same` | 1, 16 |
| No class D value in a save | `no_float_in_the_new_statistics_code` | 16 |
| Publication equals what a view shows | `the_view_and_the_table_show_what_was_published` | 13 |
| SFC residual 0 | kept, not touched | - |
| Fisher index between Laspeyres and Paasche | S7, not in this package | - |

## Not in this package

**GDP by expenditure (S3)** and with it the three-way check: a later package, below. S7 to S18, F1 to F17 and every decision use (spec build steps 3 second half, 4 and 5); `fxmath` itself (step 1, branch `claude/fxmath`); the move to silver pieces (spec section 12); the client's statistics window. **The two publication times stay** (lead 2026-12-22): `finance_system::publish` keeps publishing the yearly finance figures at the new year with no lag, while this package's figures follow the office's lag of 2 weeks. **No bond market**: H3 is an accrual rate, not a market yield.

### Package: expenditure-side GDP and its records [User 12-23]

The user wants GDP by expenditure as a later package of its own. No task here builds it or its records; the list below is its starting point. The identity is `production = final sales + change of stocks at production value + spoilage of output − trade margin` (spoilage positive, trade margin negative: B2). To build it without a balancing line the engine would have to record, per region and period:

- final sales by buyer sector with **quantity** and value per good, and whether the seller made the good or bought it (the goods lane has value by category only, C1);
- for goods a trader sold, the **cost of the units sold** (the lots carry a basis, but no period total is kept and the journal is archived at the close);
- **stock at production value** at each quarter end for every holder: market lots with and without a group, warehouses, cargo and flights, by nation and region (`market_inventory` is by group and continent and skips lots without a group);
- spoilage and other losses of output **at their value when made** (the loss evidence is in reference coins at the time of loss);
- the home surplus split into **eaten, spoiled and sold** (today the part not consigned is "eaten or spoiled", `purses_systems.rs:297-298`);
- goods crossing a scope's border, valued at the border, for exports and imports below the world.

## Other lanes

- **State bond plan** (`origin/claude/state-bond-plan`, `2026-12-22-state-bond-tax-anticipation.md`, rule A2). Its tax list must hold `RoadToll`: `receipt_class` gives it `Tax`, and the set in `every_kind_has_a_decided_class` gains it. Otherwise expected receipts, and with them the pledge and the room, fall by the toll. That plan already says so in its own "Other lanes". Its `receipt_class` has no `_` arm, so whichever lands second does not compile until the kind is classed.
- **Save tags.** That plan takes tag 47 (`CrownGrant`). The one that lands second takes the next free tag. If a gap is left, its test `every_kind_has_a_decided_class` must try all tags and not stop at the first that fails.
- **`STATS_VERSION`.** That plan may also move it to 25. The one that lands second takes 26.

## Self-review

- Spec coverage: H1 and H6 Task 7; H2 Task 2; H3 Task 8; H4 Task 3; H5 Task 5; H7 and H8 Task 6; H9 Task 14; the save step Task 1; S1 and S4 Tasks 9, 9b and 10; S2 Task 11; S5 and S6 Tasks 12 and 14; publication and lag Task 13. **S3 is not covered** (a later package).
- Review coverage: B1 to B7, S1 to S12 and the minor points each have a row in "What the review changed" that names the task; reviews 2 to 4 have theirs in "Review 2: answers", "Review 3: answers" and "Review 4: answers".
- H4 and H7 add no state, and H8 and the money aggregates live in records that exist (C5, C7, C8). This departs from the letter of spec section 4 ("all are added") and follows its aim.
- Type order: `Ring` (2) before `RateHistory` (8); `PeriodRows` (1) and `BoundaryLine` (9) before `BoundaryFlows` (9b); `moments::step` (7) before `OkunMoments` (14); `Production`, `Income`, `Memo` (10), `Real` (11), `Money`, `QuantityCheck`, `RealRates` (12) before `MacroFigures` (13). `Real` has its derives. `OwnerChange.goods` and the lane of `group_row` come in Task 6, before `seller_units` is read in Task 7.
- Found while rewriting, beyond the review: a filed statement has no profit line, so retained profit and the distribution margin are one closing line (C18); a dividend between companies would be counted twice; wages paid by nobles and the player have no output behind them; a facility's wages must stay in the facility's region.
- Found in this round, beyond the lead's answers: H6's covariance took its deviations from the old means while `ew_update` takes them from the new, which would have made every elasticity 1.41 times too large (Task 7).
- Found when C14 was settled: the reason first given for not comparing M0 and M1 was wrong; on continents and the world they cover the same coins, so an exact check replaces "not asserted" (Task 4).
- Found while checking review 4: a command preview would leave its marks of public wages behind (Task 9b), and H9 had the same scale fault as H1 and H6 (Task 14).
- Not verified by this plan: no engine code was written or tested for it; the scratch comparison ends before the close of year 2, where the reference prices are first set (Task 11); that code writes to `stats_series` only; the count of journal and goods records per week at full scale (the two weekly passes); whether the test fixture holds a foreign wage or an ungrouped facility with outside holders (the hand-made tests do not depend on it); how often households hand a dividend to a company that pays it on (such a profit is final twice under the account rule; the memo line "dividends passed on" shows its upper bound).

## Settled by the lead and the user, 2026-12-22 and 2026-12-23

| # | Matter | Decision | Where |
|---|---|---|---|
| 1 | Boundary | The GDP part starts with a boundary table; every later task refers to it | "The boundary of GDP" |
| 2 | Taxes and subsidies | GDP at market prices as posted, `O − I`; taxes and subsidies are memo lines where they can be told, and the plan says where they cannot | Boundary table, Tasks 9, 10 |
| 3 | Government, construction, home output | Government output at cost (public wages); construction as own-account capital formation at cost; home output once, at production, with only the consumed part in consumption | Boundary table, Task 10 |
| 4 | Expenditure | If it needs a catch-all line it is an open question with what would have to be recorded; production, income, real GDP and money are planned first; no plug called holding gains | "Not in this package" |
| 5 | H3 | The config rate plus the issuer's spread, from the function the accrual uses; C1 has joined (fourth review) | Task 8 |
| 6 | Joining | Once, with one save version step | Global Constraints |
| 7 | Tests | Each must be able to fail | Global Constraints; every task |
| 8 | GDP by expenditure (second round) | This package builds production, income, real GDP, the deflator and money only. Expenditure is wanted as a later package of its own, with the list of missing records as its start [User 12-23] | "Not in this package" |
| 9 | Services with no output row | The boundary is accepted for now and stated in the note; freight a merchant pays stays in transport output; wages paid by nobles and the player are a memo line | "The boundary of GDP" |
| 10 | The road toll | A kind of its own, as a pure relabel | Task 8b, "Other lanes" |
| 11 | The closing line of income | One joined line, the residual. It closes exactly and is reported; no test bounds it (second review) | Tasks 10, 13 |
| 12 | M0 and M1 (C14) | M1 and M2 by the seat of the account, at face; M0 by currency; no coin record per account; the check only where both cover the same coins: continents and the world | Note to C14, Tasks 4, 12 |
| 13 | A linked foreign flow | Counted once, by the payer's leg, on every boundary line | "The boundary of GDP", Task 9 |
| 14 | Dividends | Classified by account, not sector; one paid by `Households` is passed on and a memo line | "The boundary of GDP", Tasks 9, 10 |
| 15 | Real figures below the world | In local coins throughout, no final conversion | Task 11 |
| 16 | Ownership and goods | `OwnerChange` gets a goods position under the same version 25; `group_row` takes a lane | Task 6 |
| 17 | The golden gate | Replaced by a comparison with a scratch record of the base; committed fixtures are re-recorded once at the M3 join | Global Constraints, C13, every task |
| 18 | Scale of the moments | Variances and covariances at a finer scale than `Fx` (fourth review) | Tasks 7, 14 |
| 19 | The deflator below the world | It holds the relative price level; said beside the figure and tested | Tasks 11, 13 |
| 20 | Wages from the state's wallet (S4 of review 4) | Every wage it pays to households is government output; no new kind, no change of the boundary; a memo by source [User 12-23] | "The boundary of GDP", Tasks 9b, 10 |
| - | From the first round | `publish` stays as it is; H6 and H8 per scope down to the region, cut only with the lead's yes after the size report; the three `λ` are Draft config keys; `fxmath` names follow the branch; "no labour" is dropped | Tasks 1, 5, 7, 16 |

## Open questions for the lead

None.
