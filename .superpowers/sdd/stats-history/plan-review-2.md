VERDICT: REVISE

Paths are under `engine/fes-sim/src/` at 64f948b9. By reading only: nothing was built or run.

**B1-B7:** B1, B2, B3, B5, B6 are resolved. B4 is resolved for production, but the income side misreads foreign wages and dividends (blockers 1, 2). B7's order is right, but `real` mixes currencies (blocker 3). Production equals income **only through the residual line** `retained_and_margin`. Three income lines are copies of production lines; wages and dividends come from the journal. The equality therefore proves nothing about either.

## Blockers

**1. Task 9, `boundary_line` / `record_week`: a cross-currency wage is counted twice.**
- `post_fill` posts two records of the same kind: payer → `InternationalReserve(from)`, then `InternationalReserve(to)` → payee (`economy/settlement/exchange.rs:306-318`). A merchant abroad pays its crew this way (`agents/merchants/job.rs:747-760`; `job_coins.rs:182-196, 258-315`).
- The rule "any other account = `PrivateWages`" takes both legs, the second at a bank seat on the other continent.
- The quarter fold writes foreign legs to continent, nation and region, never to `Scope::World` (`stats/aggregate.rs:446-456`). So `wages_agree_with_the_quarter_fold` fails as soon as the fixture holds one such wage, and step 5 stops the builder. This answers the plan's "Not verified" item at line 875: such wages exist.
- Fix: use the journal's foreign link to count a linked flow once. Keep the payer's leg and skip the leg paid by `InternationalReserve`. Apply this to every boundary line and state it in the boundary table. In the agreement tests, add the paid legs of `foreign_flows()` to the fold's world lanes. Add a hand-made foreign wage test.

**2. Boundary table and Tasks 9-10, `Dividends`: the payee's sector does not tell final from intermediate.**
- A state-enterprise `Group` is S13 (`stats/account.rs:85`). Facility → Group (`agents/production/upkeep.rs:111`) counts as final, then Group → `BankReserve` (`:352`) counts again.
- An ungrouped facility pays `Households` (`:111`), which then pay the outside holders (`:314`). Where the holder is the player or households, both records are final.
- The player's dividend can land in `BankVault` or `NationalCustody` (`agents/private_banks/deposits.rs:185-216`). Both are S12 (`account.rs:96-97`), so a final dividend becomes `CompanyDividends`.
- Fix: classify by account. Final payees are `Households`, `Player`, `Noble`, `BankReserve`, `BankVault`, `NationalCustody`. Any `Group` and `BankFund` are `CompanyDividends`. A dividend **paid by** `Households` is a pass-on: memo only.
- Tests: Facility → state Group → `BankReserve` counts once; ungrouped facility → households → player counts once; a dividend into a vault is final. I found no code that posts a `Dividend` from `BankFund`; do not test that as a real flow.

**3. Task 11, `real`: currencies are mixed below the world.**
- `real_goods_output` returns **reference** coins, so `goods_deflator` is a reference-coin ratio that includes the exchange-rate change. `nominal: &Production` is in the scope's **local** coins. Step 3 divides local service lines by that deflator, and step 4 converts the total with `rate[c]`, so service lines carry a wrong exchange-rate factor.
- The listed tests are at `Scope::World`, summed in reference coins, or hand-made without a rate, so none sees it.
- Fix: for a scope below the world, use local coins throughout. Real goods = priced quantity × `good_q16 / rate[c]`; `goods_deflator` = local nominal / local real; service lines divide by that; no final conversion. Add a test for a continent with year-2 rate ≠ 1 and a different current rate.

**4. Task 6, H8: `group_row(entry.seller, index, false)` compares a goods index with cash positions.**
- `group_row` tests `OwnerChange.cash` (`stats/aggregate.rs:391-407`) and asks `merchant_group` for `Lane::Cash`, which indexes cash records (`aggregate/merchant_ownership.rs:21-27`). After an ownership change in the quarter, sales go to the wrong group.
- `OwnerChange` has no goods position (`stats/journal.rs:175-180`); only `MerchantOwnerChange` has one.
- Fix: add `goods: usize` to `OwnerChange`, set where `cash` is set, and write it in its wire (`stats/save.rs` ~695) under version 25. Make `group_row` take a `Lane`. Test a facility and a merchant that each sell before and after changing group in one quarter.

## Should fix

- **Task 9, world totals.** `reference_value` rounds to whole coins (`aggregate.rs:905`, `mul_int`). The plan must say the world figure is `reference_value(..) << 16`; an exact Q16 product (as in `production_accounts.rs`) breaks "equals the lane × 2¹⁶".
- **Task 11, `the_reference_year_revalues_to_itself`.** "One raw unit per row" is wrong: the truncated unit price is multiplied by quantity. The bound is the priced quantity, in raw units, summed over goods.
- **Task 11, zero deflator.** Positive real output with zero nominal value, or a ratio below 2⁻¹⁶, gives `goods_deflator = 0`; `Fx` division by zero silently returns zero and an `i128` division panics. Return `None`. Compute service lines as `nominal × real_goods / nominal_goods` in `i128`; dividing by the rounded `Fx` makes "equal `real.gdp`" only approximate.
- **Task 14, tolerance 256 raw.** Truncating `V` to 2⁻¹⁶ gives a log error near 2⁻¹⁶/V, which passes 2⁻⁸ when V is below about 1/256. Take `ln V` as `ln GDP − ln M1`, or scale the bound by V.
- **Task 12, real rates.** Before the first publication `published_year` is −1 and inflation is 0 (`agents/finance_system.rs` ~302). `RealRates` must then be absent, not equal to nominal. Also handle 1 + π = 0, and velocity or k that does not fit `i64`.
- **Task 12, `velocity.mul_q16`.** `Fx` has no such method (`fes-core/src/fx.rs`). Define it or write the `i128` expression.
- **Task 7, H1.** `price_cells` keeps only goods with base demand above 0 (`stats/prices.rs:62`), so goods without household demand get no volatility, while the spec says per market cell. State the limit, or use all cells and redo the memory figure.
- **Task 7, H6.** Skip a quarter with Σ value = 0: `ln` of 0 reads as the smallest step and gives a false jump. Do variance and covariance products in `i128`; `Fx` `Mul` wraps at `i64`.
- **Task 5, capacity.** `facility_output_capacity[f]` is set only when a facility runs (`agents/production/job.rs:309-319`, `job/survey.rs`). For a blocked one, compute `capacity_units` at the exit. Test level 0 before `Blocked`.
- **Task 5, `made_units` bound.** `output_units` rounds per output line, so allow one unit per line (two where a line splits), not one per run.

## Notes

- **Task 10, `the_closing_line_is_within_gdp`.** `retained_and_margin.abs() <= gdp` is an economic expectation, not a mechanical bound: wages and dividends far above output in a bad year can break it. Report the figure; do not gate on it.
- **Task 9, `CompanyTaxRefund`.** The state pays it (`agents/intermediation/tax/weekly.rs:674`), so "payer's node" books it at the seat while the tax sits in the company's region. Use the payee's node for refunds.
- **Task 8b, toll.** The three posting sites (`job_trip.rs:179`, `arrears.rs:124`, `flow_requests.rs:453`) and all readers match the plan's table; I found no reader it misses. A toll abroad also has two legs, so blocker 1's rule applies.
- **Behaviour.** Apart from the relabelled toll records, I found nothing that moves a coin, a price or a random draw.
- **Save.** Version 24 → 25 and refusal of other versions fit `stats/save.rs:35, 226`. The release-turn arithmetic is right (`pipeline.rs:310`: the close runs before the clock advances).
- **Order.** The `fxmath` names and signatures match `origin/claude/fxmath`, and the dependency is stated where needed. No later-task interface is used early.
- **Spec section 9.** Every check has a test or a stated reason. Blockers 1-4 are the places where the listed tests would pass, or stop the builder, without showing the fault.

Skipped: `views::bank_figures` access from `regional.finish_week`, the Plan 4c C1 branch, the state bond plan, run time and record counts at full scale.
Risk: I did not confirm that the test fixture contains a foreign wage, or that ungrouped facilities with outside holders occur in a real world; both code paths exist. Line numbers marked "~" are approximate.
