VERDICT: REVISE

Fresh review of `stats-plan.md` against `stats-spec.md` and the code at `64f948b9` (`D:/FES-work/claude-join-fixes/engine/`). Read-only; no build or test was run. One blocker, seven should-fix, the rest notes. Most of the plan's code statements were checked and hold (list at the end).

## Blocker

**B1. The base has moved; Tasks 8 and 15 cannot be built as written. (Base line, Task 8, Task 15, B6, C12)**
Evidence: the local remote ref `origin/claude/plan4a-impl` is `50378375`, 19 commits past `64f948b9`, and `origin/claude/plan4c-c1` is its ancestor (C1 has joined). At that tip `credit_system.rs` has `state_spread(world, config, nation)` (line 86) and `weekly_accrual(...)` (line 101; state bonds accrue `state_bond_interest.mul_int(face)/52 + weekly_spread(face, spread)`, line 109); `service_bond` is at 256, not 204-214. So `accrual_rate(config: &SimulationConfig, issuer) -> Fx` cannot be "the one place the rate is read" (it needs the world), the test `the_series_is_the_rate_the_bond_really_accrued` fails for any state with a spread, B6 "no per-issuer rate exists" is false at the tip, and Task 15's wait is already over.
Correction: rebase the plan on the tip, re-read the line numbers of `credit_system.rs`, `bond_evidence.rs`, `world/mod.rs`, `pipeline.rs` and `fes-data/src/config/{defaults,fields,mod}.rs` (all changed), merge Task 15 into Task 8 with H3 = config rate + `state_spread` permille, read from the same function the accrual uses. `STATS_VERSION` is still 24 at the tip and `src/stats/` changed only in `bond_evidence.rs`, so Tasks 1-7 and 9-14 are little affected.

## Should fix

**S1. The scratch comparison is named for too few tasks. (Global Constraints; Tasks 2, 4, 6, 8, 9)**
The rule names Tasks 1, 5, 8b, 16 (Task 6 mentions it in its step). But Task 4 rewrites `MoneyTotals::recompute` (`agents/finance_system.rs:83-121`, behaviour code) and the loop of `RegionalEvidence::finish_week` (`stats/regional.rs:84-139`), whose published employment a decision system reads (`agents/migration_system.rs:107-127`): evidence outside the hash does feed behaviour. Task 8 edits `service_bond`. Task 6 changes `group_row`, used by `closing_sales` and reconciliation (`stats/aggregate.rs:659-1077`, `aggregate/reconciliation.rs:61-98`). Correction: run the comparison after every task; it is cheap.

**S2. `credit_system.rs` is missing from Task 8's Files and from the file map**, though Task 8 changes `service_bond`. Add it.

**S3. False statement: a state enterprise's facility is S11, not S13. (Section "Accounts, not sectors", line 170; Task 9 test, line 637)**
`stats/account.rs:90`: `Account::Facility(_)` is always S11; line 85 is the `Group` of kind state enterprise. The rule (accounts decide) is still right, but the test `a_reserve_wage_is_public_and_a_facility_wage_is_private` cannot be built "with the same sectors S13 → S14". Correction: use `BankReserve` against a state-enterprise `Group` (both S13), and keep a `Facility` case as a second assertion.

**S4. Government output will include bond proceeds and reserve handouts. (GDP boundary, decision 3: fixed, so this is a contradiction report, not an argument)**
"Wages from `BankReserve`" in the code are also: the share of the state's excess reserve handed to households (`agents/state_spending.rs:39-62`) and **state bond proceeds paid to households as `TransferKind::Wage`** (`agents/credit_system.rs:475-483`, `commands/bonds.rs:155-163`). GDP by production and by income then rise one-for-one with each state bond issue, and the two sides still agree, so no test sees it. Correction: the lead decides; at least a memo line (`reserve_wages_from_bond_issue`) and a sentence in the boundary note. No test pins which reserve payments count.

**S5. H1's variance is below the resolution of its storage. (Task 7)**
`var` is raw Q16: one step is 1.5e-5, so a weekly log change with a standard deviation under about 0.4 % stores 0 or 1. `Fx::ln` on `fxmath` is "within 2^-12" (`fxmath.rs:283-292` on that branch), so `d = ln p − ln prev` carries up to 4.9e-4 of error: half of a 0.1 % move. Every test uses ×2 moves and bounds of 2⁻⁸ to 2⁻¹⁰, so they pass either way. Correction: keep `var` (and H6's `cov`, `var_ln_p`) at a finer scale (raw × 2¹⁶ in `i64`, the product is already made in `i128`), or state the floor in the view; add a test with a 1 % alternating move that expects the variance within 10 %.

**S6. Below the world, the deflator is not 1 in the reference year. (Task 11/12)**
The reference price is a world mean, so a continent's real GDP in year 2 differs from its nominal GDP by its relative price level; only the world has `the_reference_year_revalues_to_itself`. Changes and the quantity check are unaffected, the published level is not what a reader expects. Correction: say so in the table note, or add the per-scope test that states the intended result.

**S7. Rollback is not in the plan. (Task 1, cost table)**
`stats/save/rollback.rs` (`StatsRollback`, used by `agents/intermediation/hiring/checkpoint.rs`) writes and re-reads the whole live statistics section on each restore, twice per capture under `testing`, and asserts that nothing outside the journal changed. With H1 in the section every hiring checkpoint serialises all price moments. Correction: state whether `stats.history` is inside the rollback copy; if weekly series are written before a rollback region closes, the assertion fires. Add one test, and the cost line.

## Notes

- **N1 (Task 7, guess).** H1 divides by the fixed period `n`, but the first step of a level is shorter (`economy/pricing/schedule.rs:46-56`); the first observation is too small. It only sets the mean; say it.
- **N2 (Task 6, guess).** `Fold::add_flows` must merge the new `seller_units`; the forked fold in `aggregate/collect.rs` asserts equality with the serial one under `testing`. Not written in the task.
- **N3 (Task 4).** `CompanyTaxHold` (state cash, S13, `account.rs:102`) is not in the bank list, so it lands in `outside` (M1), while `BankReserve` is `bank_own`. Two kinds of state cash on two sides of M1; confirm it is meant.
- **N4 (Task 4).** `Account::balances` gives several entries per account (households: three). "Overdrawn" per entry differs from per account; the test `overdrawn_is_never_positive` passes both ways. Name which.
- **N5 (Task 10).** An input taken from store with no quote is valued 0 (`production/job/purchase.rs`), which raises value added; shown only as `unpriced_units`. No test bounds it.
- **N6 (Task 7).** The weekly pass seats a seller at its current node; the fold uses the recorded relocation node (`aggregate/relocation.rs:42-55`). `the_weekly_units_of_a_quarter_sum_to_its_seller_units` is at `Scope::World` only, so a same-week relocation below the world is untested.
- **N7 (Task 9).** A linked dividend's paid leg is classed by payer alone; none exists at the base (plan says so). Add a debug assertion, not a rule.
- **N8 (Task 5).** A marketless facility missing an input always logs `Unprofitable` (`job.rs` guard near 650 counts only lines with a cell); the idle-reason series will read so.
- **N9 (stale lines).** `regional.rs:79-81` and `79-93` → 84-139 (loop 91-93; 79-81 is the struct); `investment.rs:895-901` → 898-904; `survey.rs:200` → about 196.
- **N10 (Task 1).** New config keys: `statistics.rs:32-45` drops defaults from `effective` (`omit_defaults`); if the three λ keys follow it, the config hash and `fixtures/data/*.json` do not move and nothing is re-recorded. The plan assumes they do move.
- **N11 (Q6).** Task 9 (GDP by income) is the largest and carries the hardest classification; split the boundary record from the income rows. Order and dependencies are otherwise sound; Tasks 1-6 and 8-13 are independent of `fxmath` as stated.

## Checked and true

B1 (`FacilityOutput` and `ConsignedOutput` for the same units, `job/output.rs:592-617`); the fold keeps linked legs out of the World lane (`aggregate.rs:444-455`); `money_class` list equals `recompute`'s; wage, dividend, construction and road-toll sites and the three readers of `Tax`; `TransferKind` tags 0-46; all version-24 pins; `stats.history` outside `world.sections()`; golden tool flags, runs and the 54/53 counts; `Period::published`; cadences 4,4,2,1,1; `prev_price` semantics; `Fx` division by zero returns 0; `ew_update` takes deviations from the new mean; held coins equal issued coins by continent (`journal_tests.rs:26-38`, `tests/common/mod.rs:115-124`).

## Not checked

Hand arithmetic of the Task 12 and 14 tolerances; `fund_value` and term buckets as M2 sources beyond `views/private_banks.rs:183-190`; `disclosure.rs` (C18) beyond its cash classes; the year-2 basket in `price_index.rs` against Task 11's reference year; whether any fixture holds a foreign wage; full-scale size and time; the state-bond plan branch; anything by running code.
