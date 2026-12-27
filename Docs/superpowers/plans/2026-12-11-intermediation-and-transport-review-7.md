# Plan 3 'Intermediation and transport': seventh revision request

Target: `2026-12-11-intermediation-and-transport.md` and `.ko.md` (commit `7842e6f`).
Scope: edit the two plan files only. Do not change code, settings or other documents.
Code baseline: `ba1ca20`. Read source with `git show ba1ca20:<path>`.

The sixth revision request (`8fc53fc`) has not been applied to the plan yet. Apply this request together with the sixth, in one pass. Where the two differ, follow this one. Even with the sixth request applied, economic rules are still missing from steps 6 and 8 onward, so the user settled six more points on 2026-12-12. Line numbers refer to the Korean plan at `7842e6f`.

## 1. Newly settled decisions

The user settled the six points below. Number them V45–V50 and write them as rules. Change the sentences of V01–V44 only where this request points.

- **V45** A freight quote includes the cost of idle weeks. The wage and upkeep in a quote = (weekly wage + upkeep) × trip weeks ÷ utilisation. Utilisation is the sum of trip weeks of the company's rows in the previous quarter ÷ (number of rows × 13). Write this at line 143 and in step 8.
- **V46** Only a trading-company row can be a sales agent. Write this at line 87 and in steps 4b and 10.
- **V47** Contract terms are set in two ways. Price terms (agency commission rate, floor price, minimum sales) are computed from the shared after-tax forecast. Risk terms (allowed loss rate, replacement period, weekly penalty rate, agency penalty rate, deadline margin, contract weeks) are one setting per contract kind. Write this at lines 63, 83, 87 and 97.
- **V48** A change of tax regime is never applied retroactively. On entry to company tax, stock on hand has a tax cost of 0. The proceeds from selling that stock are company-tax revenue and its cost is not deducted again. On exit, the tax cost of unsold stock bought under company tax is deducted once in the final quarter. Write this at lines 175, 195 and 285 and in steps 6 and 12.
- **V49** Damages, delay penalties and agency shortfall penalties are deducted by the payer and counted as revenue by the receiver. Replacement goods bought by a carrier are the carrier's expense. Write this at line 159 and in step 6.
- **V50** When a row returns to the group that holds a spin-off receivable, the transfer price and the receivable are set off first. When a company's last row leaves, the company pays its debts, moves its remaining cash to that row's working capital and closes. Write this at lines 49, 51 and 285 and in step 12.

Write the corrections that go with each decision.

### 1.1 Corrections for V45

- Utilisation has a floor of 1/13. A new company with no record for the previous quarter has a utilisation of 1. These two values are technical defaults that prevent division by zero.
- A trip week is a week in which the row travelled with cargo in custody. Wage and upkeep accrue in idle weeks too, as in 4.1 of the sixth request.
- Expected damages and trip costs enter the quote unchanged, as now. Only wage and upkeep are divided by utilisation.
- Minimal case (test-only values): wage 10, upkeep 2, trip cost 6, one two-week carriage. At utilisation 2/13 the fixed share is 12 × 2 × 13 ÷ 2 = 156 and the quote is 156 + 6 + 1 = 163. At utilisation 8/13 the fixed share is 39 and the quote is 46.

### 1.2 Corrections for V46

- The agent may carry the goods to the destination with its own row or hire carriage. If it hires carriage, the freight is the agent's expense.
- Ordinary consignment at a wholesaler's market, where the seller keeps title, is not sales agency and is not affected by this limit.

### 1.3 Corrections for V47

- Terms are offered in one round. The consignor offers a floor price and minimum sales. The agent offers the lowest commission rate at which the shared after-tax function is strictly positive under those terms (the counter-offer of line 87). The consignor accepts if its after-tax profit is strictly higher than with local consignment, and withdraws otherwise.
- The floor price and minimum sales the consignor offers are the values that equal the expected after-tax income of local consignment.
- Write no numbers for the risk-term settings. The values for carriage contracts are measured as the first task of step 8 and those for sales agency as the first task of step 4b, and each needs the user's approval. Write the measured items and the method in those steps.
- Until approval the shipped value is 0. State what 0 means for each setting (no loss allowance, no replacement period, no penalty, no deadline margin). When contract weeks is 0, no contract of that kind is offered.
- Tests in steps 2, 3 and 4a set the terms directly. Test values do not enter the shipped data (the same principle as 4.1 of the sixth request).

### 1.4 Corrections for V48

- The annual tax is not reopened. The cost of stock is not added to the annual tax base at the entry boundary.
- The same rule applies to the stock (inputs and output) of a facility that enters company tax under V39. The facility's annual tax is also based on the change in cash, so the cause is the same (`agents/income_tax.rs:194-215`).
- Stock bought after entry keeps its purchase cost as tax cost, as now. Step 6 states that each lot stores its tax cost and that stock held before entry is recorded as 0.
- After exit, line 285 resets the start-of-year cash to the cash of the boundary turn. The final-quarter deduction comes before that reset.
- Minimal case: stock bought for 60 under the annual tax and sold for 80 after entry gives a company-tax profit of 80. Stock bought for 50 under company tax and still unsold at exit gives a deduction of 50 in the final quarter.
- Line 175 states in one sentence that this is the same principle as R7 (vehicles).

### 1.5 Corrections for V49

- When the shortfall is filled with replacement goods, the shipper carries the tax cost of the lost cargo over to the replacement and deducts no loss.
- When the shipper is compensated in cash, it deducts the tax cost of the lost cargo as a loss and counts the compensation as revenue.
- State that parties under the annual tax need no separate rule, because that tax follows the change in cash.
- Freight is outside this decision. Freight paid by a shipper is a fee under V37, and freight added to the cost of one's own goods is deducted only as cost at sale, as in the fifth request.

### 1.6 Corrections for V50

- After set-off only the difference is paid. If the price exceeds the receivable, the receiving group pays the difference; if it is lower, the rest of the receivable remains.
- Order when the last row leaves: set-off → payment of the difference → final-quarter company tax → repayment in the V44 order → transfer of the company's remaining cash to the row's working capital → closing of the company. The transfer is internal and has no profit or tax effect.
- When the row returns to being an independent merchant, the start-of-year cash reset of line 285 comes after this transfer, so that the transferred cash is not caught by the annual tax.
- When the last row moves to another group, the result equals an absorption. The remaining cash of the closing company belongs to the receiving group together with the row. State this in one sentence.
- The write-off of V11 applies once, and only to the balance left after set-off and repayment.
- Make no new rule for a row that disappears through bankruptcy and leaves no row to receive the cash. If such a path exists, report it as an omission.
- Minimal case: receivable 105 and transfer price 105 give a cash movement of 0 and a receivable balance of 0. If the closing company holds cash 30 and unpaid tax 4, it pays the tax and moves 26 to the row's working capital.

## 2. Applications that follow from existing decisions

The three points below are not new decisions. They align other lines of the plan with decisions that already exist.

### 2.1 Scope of the hire-or-outsource comparison (steps 8 and 9)

- Line 23 says the comparison is made each quarter over the same period, volume and deadline (DEC-141, "over the same horizon"). Lines 143, 249 and 333 read as the cost of one carriage. Align them with line 23.
- Cost of direct hire = wage and upkeep for 13 weeks + trip costs of the quarter. Cost of outsourcing = the sum of quotes for the quarter's volume. On a tie the company hires (R1).
- Minimal case (the values of 1.1): direct hire costs 13 × 12 + 6 = 162. With a carrier utilisation of 2/13 the quote is 163, so the company hires. With a utilisation of 8/13 the quote is 46, so it outsources.

### 2.2 Eligibility for carriage contracts and side business (steps 8 and 13)

- The outside party for carriage is a trading company or a carrier (DEC-141 B). Lines 55 and 143 state that a general merchant row does not quote for the new carriage and sales-agency contracts.
- Trading companies and carriers are separate kinds (DEC-143). A carrier row does not buy on its own account. Without work it changes its specialisation at the quarter boundary, as line 23 allows.
- Eligibility for the existing procurement requests (`agents/requests/`) does not change.

### 2.3 Destination of a headquarters relocation (step 14)

- Apply the comparison of line 181 (one year of expected tax saving against relocation cost and lost business) to every nation and choose the nation with the highest value. If the value is 0 or less, the company does not relocate. A tie goes to the lower node ID.
- The destination node is the node in that nation with the most home nodes of the company's rows. If there is none, it is the nation node (the node where the baseline founds companies, `agents/groups.rs:71-77`).

## 3. Rule to write as a new proposal

The point below is not settled. Number it P10, mark it 'proposal, awaiting user approval' and add one line of reasoning. P8 and P9 stay as the sixth request has them.

- **P10** The expected utilisation a general merchant uses when it decides whether to become a carrier. It uses the previous-quarter average of carrier rows in that jurisdiction. If there are none, it is computed from the volume open to outsourcing in that jurisdiction in the previous quarter. Approval is sought in step 13.

## 4. Corrections to the sixth request

### 4.1 Room at the destination (sixth request 4.9)

- The statement in 4.9 of the sixth request, "the baseline limits the quantity by room at the destination before dispatch", was inaccurate. That limit is a guard against integer overflow (`economy/markets/lots.rs:424-427`). A full shelf does not occur in real data.
- State this at line 279 and keep the rule minimal. The check before dispatch stays. If the goods cannot be placed on arrival, they stay on the vehicle and placement is tried again the next week. This wait carries no delay penalty. The consignment in the supplier's name at line 281 follows the same rule.

### 4.2 Upkeep in aggregate mode (sixth request 4.2)

- This settles the choice the sixth request left open. Upkeep is paid once, on the dispatch turn, to the households of the origin node, and equals travel weeks × weekly upkeep. The existing freight wage (`pay_freight_wage`) does not apply to cargo in custody.
- Identity: weeks paid = arrival turn − dispatch turn.

### 4.3 Ranks ④ and ⑤ of V44 (sixth request, section 1)

- In insolvency handling and forced-dismissal settlement the remaining cash pays down to rank ④ (unpaid tax). Rank ⑤ (spin-off receivable) is 0 in this handling, because the repayment formula of P6 is capped by positive after-tax profit.
- The test for rank ⑤ belongs to step 12, where spin-off receivables first exist.

### 4.4 Tax regime before step 12 (sixth request 4.7)

- State that between steps 9 and 12 a facility group that hires directly stays under the annual tax.
- The consolidated scope of V39 and P1 is the facilities, the group account and the rows marked as hired. Rows of the same group that are not hired stay under the row-level annual tax. In the baseline every NPC merchant row already belongs to some group (`agents/groups.rs:128-143`), so without a stated scope the same profit is taxed twice.
- Identity: each row and turn has exactly one tax regime.

### 4.5 Config files (sixth request 4.1)

- 4.1 of the sixth request named only the config field file and the two CSV files. Adding a setting makes the comparison tests fail (`engine/fes-data/tests/config.rs:35-64`). Add the files below to the file list of every step that adds a setting.
- In `engine/fes-data/src/config/`: `fields.rs`, `defaults.rs`, the topical apply file and `parity.rs`. In `engine/fixtures/data/`: `config_effective.json`, `config_defaults_effective.json` and `config_fields.json`, with the re-recording procedure. Confirm the file names at `ba1ca20` before writing them.
- In the file list of step 14, state why `reader.rs` is needed or remove it.
- These comparison fixtures check config values. They are not the simulation golden hash.

## 5. Corrections that need no decision

### 5.1 Line limits (steps 1a and 3)

- `engine/fes-sim/src/stats/save.rs` has 981 lines and `stats/aggregate.rs` has 917. Steps 1a, 1b, 6 and 14 edit `save.rs`. State that splitting `save.rs` is the first task of step 1a.
- `agents/merchants/system/carriage_tests.rs` already exists as a different test of 692 lines. The tests of step 3 go in a new file.

### 5.2 File lists (steps 1a, 1b, 2 and 5)

- The files below are on the execution path but missing from the lists. Confirm them at `ba1ca20` and add them.
- Step 1a: `agents/bank_seizure.rs`, `agents/merchants/bankrupt.rs`. Both treat cargo as the holder's property.
- Step 1b: `economy/household_cash.rs`, and the place that validates lot-owner currency on load (the caller of `economy/markets/lots.rs:205-243`).
- Step 2: `agents/merchants/job_sales.rs`, `job_coins.rs`, `job_requests.rs`, `state.rs`.
- Step 5: `agents/requests/settle.rs`.
- For `economy/pricing/reprice.rs` in step 2 and `lots/succession.rs` in step 5, state why they are needed or remove them.

### 5.3 The after-tax expected profit function (step 7)

- Add two statements at line 141. The return of the alternative is also evaluated after tax, with the same function. Tax is the stand-alone profit of the thing being judged × the rate, and 0 on a loss.
- Case for the step 7 test: at a rate of 20%, a venture with pre-tax profit 10 and an alternative with pre-tax return 9 give 8 > 7.2, so the venture is accepted. Subtracting the alternative before tax gives 8 − 9 < 0 and rejects it wrongly.
- Keep the sentence of line 137 that the alternative is valued before opportunity cost to avoid a cycle.

### 5.4 Amounts below one coin (steps 2 and 4b)

- The plan has rounding rules only for bids (line 141), tax (line 171) and loss allocation (line 229). Set one for pro-rata freight, commission, penalties and converted damages.
- The amount received is rounded down and the difference stays with the payer. 'Escrow = paid + refunded + balance' still holds. Write this at lines 77–83 and 97.

### 5.5 Currency of accounts (steps 1a and 14)

- Escrow, claim, unpaid-wage and spin-off receivable accounts store the contract currency. Their currency is not derived from the group's current headquarters.
- Failing test for step 14: after a shipper with escrow 50 moves its headquarters, the coin total of each currency is unchanged.

### 5.6 Details of direct hire (step 9)

- Route fees and tolls of a hired row are also funded by the internal transfer of P7. The baseline leaves the unpaid part as an accrual (`agents/merchants/job_trip.rs:138-158`).
- When a row with a negative book value is handed over (P5), the employer has no profit and no tax effect.
- If the group that receives severance is under company tax, it takes over the stock value and vehicle book value taxed under V40 as tax cost. Write this in the case at line 335.
- In the case at line 327, state that the first-cycle cash the row keeps is not profit or loss of the previous owning group.

### 5.7 Details of headquarters relocation (step 14)

- The completion check and the conversion are processed one company at a time, in group-ID order. Failing test: with a reserve of 100 and two companies moving cash of 80 and 60, only the first completes and the second waits one week.
- A relocation in progress is compared again each quarter with the relocation cost already spent left out. If staying is better, the cancellation procedure of line 185 applies.
- The international reserve is refilled each week only up to a share of the coin supply (`agents/bank_system.rs:221-258`). If the cash to move on the decision turn exceeds twice that target, the relocation does not start.
- Add company cash against the reserve target of each currency to the measurements of line 189.

### 5.8 Ownership between steps (steps 5, 6, 12 and 13)

- Step 6 builds the function that closes an annual-tax window and step 12 calls it. The conversion and jurisdiction tests of step 6 set the regime and jurisdiction directly.
- Write the effective turn of V36 as a number. If the annual review runs in the Finance phase of the new-year turn, the effective turn is the publication turn + 13. Confirm the execution turn in `agents/policy_system.rs` before writing it.
- Add step 10 to the prerequisites of step 13.
- In step 5, when a carrier or agent is insolvent, cargo in custody is consigned in the owner's name at the nearest market. This is the place rule the baseline uses for remaining assets (`agents/merchants/bankrupt.rs:131-165`).

### 5.9 Measurement and reporting (step 9 and the 52-week run)

- Add the weekly labour levy that independent rows pay now (`agents/labor_market.rs:53-118`) to the measurements of step 9. It is the reference for approving the weekly wage.
- Add the utilisation of carrier rows and the count of supply-contract breaches by responsible party to the 52-week run report. They are report items, not acceptance criteria.

### 5.10 Paths that do not occur in real data

- For the points below, change no rule and add one sentence to the step concerned. The purpose is to state that only tests can check them.
- Supply contracts are signed only within one nation and only on the new-year turn (`agents/contract_system.rs:138-170`). The cross-currency supply delivery of V30 does not arise in the shipped data.
- The shipped settings have no key for the storage rate or the market commission rate, so both default to 0, and the decay rate is 0. The storage and decay terms of the wholesale forecast are 0.

## 6. Cases to rewrite

The requests of section 6 of the sixth request stay in force. Add the points below.

- Line 315: apply the rounding rule of 5.4. The rewrite gives original freight 50 × 95/100 = 47.5 and extra freight 9 × 15/18 = 7.5.
- Line 319: add one line each for the tax treatment of the carrier and the shipper under V49.
- Line 329: with the baseline formula and the default advance share of 200‰, the advance is 24, the advance used is 19 and 4, the new payments are 77 and 20, and the refund is 1.
- Line 333: rewrite it as a numeric case that follows 2.1 and V45. Use the minimal cases of 1.1 and 2.1.
- New cases: entry and exit under V48, and set-off and closing of a company under V50.
- If a value needed for a calculation is not in the plan, do not fill it in. Report it as an omission.

## 7. Done criteria

- V45–V50 are written as rules and the lines pointed to are corrected. The corrections of section 1 are in the lines or steps concerned.
- The applications of section 2 are written without contradicting line 23.
- P10 is marked as a proposal. P8 and P9 also remain proposals.
- The corrections of sections 4 and 5 are placed where they fit among the rules, file lists, failing scenarios and identities of the steps concerned.
- The meaning of V01–V44 is unchanged. P1–P7 are settled.
- The weekly wage, the forced-dismissal weeks, the company-tax step size, the relocation settings and the risk-term settings of V47 carry no numbers. Test values do not enter the shipped data.
- The Korean and English versions have the same heading lines, decision and rule markers, and blank-line positions.
- Every case in section 6 has been recomputed and is correct.
- Only the two plan files change. `git diff --cached --check` passes. Nothing is pushed.

## 8. Not approved

No numbers are set for the weekly wage, the forced-dismissal weeks, the company-tax step size, the relocation settings or the risk-term settings of V47. Each is measured at the start of its step and needs the user's approval. P8, P9 and P10 await approval. The user confirms P1 again after the measurement of step 13. The golden hash is excluded from investigation and acceptance.

The utilisation floor and the new-company value in 1.1, the application to facility stock in 1.4, and the applications in 2.2 and 2.3 are the Planner's reading of existing decisions. If the user decides otherwise, that decision applies.
