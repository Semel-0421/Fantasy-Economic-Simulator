# Plan 3 'Intermediation and transport': sixth revision request

Target: `2026-12-11-intermediation-and-transport.md` and `.ko.md` (commit `7842e6f`).
Scope: edit the two plan files only. Do not change code, settings or other documents.
Code baseline: `ba1ca20`. Read source with `git show ba1ca20:<path>`.

The fifth revision passed with conditions. All 41 decisions (V01–V41) are preserved and steps 1a and 1b can be built from the plan alone. From step 2 onward, 13 places remain where the plan does not determine the behaviour. The user has settled three of them and approved proposals P1–P7. This request asks you to put those decisions and the remaining corrections into the plan. Line numbers refer to the Korean plan at `7842e6f`; the English plan uses the same lines.

## 1. Newly settled decisions

The user settled the three items below. Number them V42–V44 and write them as rules. Change the text of V01–V41 only where this request points.

- **V42** The 'deadline' in V15 is the last turn of the replacement period agreed after the original deadline. The replacement is bought at the cheapest market from which the goods reach the destination by that turn. Change line 71, line 83, the 'within the deadline' wording on line 231 and the 'reachable within the deadline' wording on line 315 to this meaning.
- **V43** No delay penalty applies to a shortfall caused by a raid or to its replacement. The delay penalty on line 83 applies only to quantities that are late through the carrier's fault. A raid loss that is not replaced within the replacement period is closed as line 83 says: freight in proportion to delivery, and the rest of the escrow refunded.
- **V44** In insolvency handling and in the settlement of a forced dismissal, claims rank as follows: (1) settlement of the escrow in proportion to actual delivery, (2) unpaid weekly wages for that row (the households' claim), (3) claims of shippers and consignors, (4) unpaid tax, (5) the spin-off receivable. Each rank is paid from the sources in V34's order (row cash, then group cash) before the next rank is paid. An independent row that receives no wage has no rank (2). Align line 41 (V06), line 51 (V11), line 131 (V34) and lines 263, 269 and 285 with this ranking.

Write three corrections that follow from V44.

- The ranking applies between the custody close and the recapitalisation test in step 5, and to the forced-dismissal settlement in step 9. Payments in normal operation (wages, tax prepayments, freight) follow the pipeline order.
- The debtor of rank (2) is the employer, the owning group. When row cash pays rank (2), record an internal transfer first and then the payment.
- State in one sentence whether insolvency handling spends cash on ranks (4) and (5). If it does not, write 'this handling pays ranks (1)–(3) only and leaves (4) and (5) as balances'.

## 2. Approved proposals

The user approved P1–P7. On lines 195–207, change the label 'proposal, awaiting user approval' to 'settled' and keep the numbers P1–P7 and the reasons. Also change the subheading on line 193 and the sentence on line 3 that calls them items awaiting user approval.

- P1 carries one condition. The user confirms again whether to keep it after reading the step-13 report on noble income. Build step 12 as P1 says, and mark the measurement report on line 289 as 'for the user to confirm again'.
- P2–P7 are settled without conditions.
- In the text of each step, name the rule it implements. P1 belongs to step 12 (measured in step 13), P2 and P5 to step 9, P3 to steps 2 and 8, P4 to step 14, P6 to step 12, and P7 to step 11. Section 5 does not name any P number now.
- Replace the sentence on line 269 that applies a separate proposal after approval, and the sentence on line 285 that calls the details a proposal awaiting approval, with the settled rule numbers.

## 3. New rules to write as proposals

The two items below are not decided. Number them P8 and P9, mark them 'proposal, awaiting user approval', and give one line of reasoning each. Keep them apart from the settled rules.

- **P8** When a wage claim ends. V06 only says that the claim remains. Propose when it is written off once.
- **P9** Whether weeks in which the wage was unpaid only because the international reserve limit blocked the conversion count toward the forced-dismissal weeks. The step-9 measurement counts such weeks separately and reports them, and this is approved together with the number of weeks.

## 4. Corrections that need no decision

### 4.1 Wages and settings awaiting approval (steps 1a, 2, 3, 6, 8 and 9)

- Lines 231 and 249 assert that the carrier 'actually bears' the wage, and line 235 applies the same rule. But the payment code (`intermediation/hiring.rs`) and the wage setting arrive in step 9 (lines 265–267). The file lists of steps 6 and 9 hold no settings file. Settings files appear only in step 14 (line 291).
- Put the wage payment ahead of step 2: the owning group pays the row's home-node households in the home currency, stores the unpaid amount and pays it first the next week (V03, V05). Put it in step 1a or make it a separate step before step 2. If it is a separate step, number it 1c and correct the order in section 5. Step 9 keeps hiring, dismissal, severance and forced dismissal.
- The wage is paid once a week for every employed row in both modes. State that this does not depend on whether the row was stepped that week.
- Put the setting fields for the wage, the forced-dismissal weeks and the company-tax step size into the file list of the step that first uses each (the relevant file under `fes-data/src/config/`, `data/free/config.csv`, `data/fullscale/config.csv`). The shipped value stays 0 until the user approves a value. State that 0 turns the feature off (no wage paid, no forced dismissal, no rate adjustment).
- Tests in steps 2, 3, 6 and 8 set positive values through test-only settings. State on line 211 that a test value is never put into shipped data or used as the default of a production formula.
- There is one after-tax expected net profit function, the one from step 7. Tests before step 7 build quotes directly (keep line 211). No temporary formula exists before step 7.

### 4.2 Upkeep in aggregate mode (step 3)

- In detailed mode a row pays upkeep to the households of its current node on every turn in which it is stepped (`agents/merchants/job.rs:247-267`, `:425-443`). In aggregate mode rows are not stepped every week, and the baseline pays a transport wage once at dispatch (`agents/merchants/flow_job.rs:385-460`). Line 297 forbids charging the quoted travel-week cost again at dispatch. So the plan does not say when, and to which node's households, aggregate mode pays V13's 'travel weeks × upkeep'.
- Settle it in one sentence. Give the payment turn (once at dispatch, every travel week, or at arrival), the node of the receiving households, and the relation to the existing transport wage (`pay_freight_wage`): replaced or paid as well. The number of weeks paid must equal arrival turn − dispatch turn.
- Add to the step-3 reconciliation 'upkeep paid per dispatch = travel weeks × weekly upkeep' and 'household income = carrier spending'. Make line 297 agree with the rule you choose.

### 4.3 Per-good rates and the main good (steps 1a, 6, 12 and 13)

- Under V35 and V36 the rate changes only through one step per nation. Rates cannot differ between goods within a nation, so fixing the main good (line 171) has no effect on the tax due.
- Remove from Plan 3 the storage of the main good and of per-good rates, and the fixing rule, on lines 9, 169, 171, 217, 241, 285 and 289. If you keep them, state 'this does not affect the tax due in Plan 3' and give step 6 one assertion: 'rate difference between goods within a nation = 0'. Removing them is recommended. Do not change the text of V35 and V36.

### 4.4 Storage fees under agency (step 4a)

- Line 255 says both that the fee is collected from the agent, and that a fee withheld from the consignor's sale proceeds is settled and made good once. Choose one path.
- Recommended path: keep the baseline withholding (`economy/settlement/charges.rs:35-57`). From the sale of an agency lot, withhold only that contract's storage fee, which is the part of the (market, owner, payer) key whose payer is that agent. In the same settlement the agent pays the consignor the same amount.
- Also state: the currency of that payment and who pays the conversion fee (its relation to V17); what happens when the agent cannot pay it (whether it stays as the consignor's claim in rank (3) of V44); that unpaid storage fees on the same consignor's ordinary lots are not withheld from agency-lot proceeds; and that fees accruing after return or recall fall on the owner (R5).
- Add to the case on line 321 one line with a positive storage fee, and reconcile what the consignor receives, what the agent bears and what the operator earns.

### 4.5 The order of bankruptcy and seizure (step 5)

- The sentence in section 2.4 of the fifth request, that seizure happens before bankruptcy, was inaccurate. Within one turn the bankruptcy in the Agents phase is called before the NPC loan handling in the Finance phase. The check on line 351 of the plan is right. A row with an outstanding loan has its bankruptcy deferred by the unsettled-business check (`agents/merchants/bankrupt.rs:35`, `:116-129`), so seizure comes first only across several turns.
- Delete the sentence at the end of line 263 that reorders the Agents and Finance calls so that seizure precedes the custody close, and the sentence on line 351 that says step 5 must create that priority. Do not change the phase order. Remove `src/pipeline.rs` and `src/agents/bank_system.rs` from the step-5 file list unless another reason needs them.
- Put an assertion in their place. In the loan handling of the same turn in which the custody close ran first, the quantity seized from lots owned by shippers and consignors is 0 (owner-based seizure from step 1a). Custody goods that were already returned are not among the seizable goods.

### 4.6 The wait before a forced dismissal (step 9)

- Line 269 says that when arrears pass the threshold the obligation is recorded and carried out before the first posting of the next quarter. State what happens in between. Employment continues to the boundary, the wage keeps accruing, and unpaid amounts are added to the wage payable. The row keeps receiving assignments and keeps travelling. This follows from V03 and the quarter-boundary rule. To choose otherwise, mark it as a proposal.
- A row that a forced dismissal with negative net assets (P5) sends to a new private enterprise with zero cash has no source for recapitalisation. Add to the step-9 measurements 'rows left insolvent-pending after a forced dismissal, and rows forcibly dismissed'.
- Add the P9 week count to the step-9 measurements.

### 4.7 The step that implements decision 39 (steps 9 and 12)

- No step holds a failing scenario that asserts V39 and P1. Put it in step 12. A facility-owning group under the annual tax hires its first row directly during a quarter. Before the first posting at the next quarter boundary, the annual-tax window is closed and collected. From that quarter the group's consolidated result bears the company tax. When the last hired row leaves, the group returns to the annual tax in the next quarter and its opening balance is reset. The dividend is counted once, as P1 says.
- Identities: each group has one tax regime per turn. Annual-tax quarters + company-tax quarters = 4. Tax received by the treasury and the nobles = tax paid by the taxpayers.
- Hiring starts in step 9 and the conversion arrives in step 12. State in one sentence which tax regime a facility group with a hired row is under in the builds between those steps.

### 4.8 The remainder under supplier carriage (step 11)

- Line 279 says both that a raid loss is returned once to the supplier's remainder, and that the undelivered total includes goods in transit that are not yet accepted. Carrying out both adds the raid loss twice.
- Minimal case: 10 units a week. In week 1, 10 are dispatched. In week 2, 8 are accepted and 2 are lost to a raid. If undelivered includes goods in transit, then after acceptance undelivered is 2 and in transit is 0, and the week-2 dispatchable quantity is 2 + 10 − 0 = 12. Adding the loss of 2 again gives 14.
- Fix one definition. Recommended: undelivered = cumulative obligation − cumulative acceptance (only acceptance reduces it). In transit = dispatched and neither accepted nor recorded as lost. Dispatchable = undelivered + that week's obligation − in transit. A raid only leaves the in-transit quantity and is not added separately. The meaning of V25 stays (the loss remains the supplier's obligation and is sent again once). Make line 109 (V25) and line 279 agree with this definition.
- State which counter holds a raid loss still to be resent at expiry, and who is responsible. Under supplier carriage it is the supplier. Also state that no new dispatch follows expiry, so a raid loss from the last week's dispatch cannot be resent.
- Add to section 6 a week-by-week table (obligation, dispatched, in transit, accepted, lost, undelivered) of three weeks or more that includes the expiry week.

### 4.9 Arrival with no room (step 11)

- Line 279 says that when the shelf is full the arrived goods are held in the current owner's name and retried, but it does not say where they are held. With no room on the shelf, an ordinary consignment cannot be placed either. The baseline limits the quantity by the destination's room before dispatch (`agents/contract_system.rs:239`).
- State: whether the destination-room check at dispatch is kept; whether the waiting goods stay on the vehicle (the same handling as agency cargo in step 4b); whether the carriage contract counts as finished while they wait (when freight is paid, delay penalty 0, capacity held); and whether the wait has a limit.
- State whether the consignment in the supplier's name on line 281 (after the buyer runs short of funds) follows the same rule when there is no room.

### 4.10 Saved state (steps 6, 9, 12 and 14)

- The save rule on line 217 covers step 1a only. Step 6 (period, rate, accrual, payment and claim by jurisdiction, and the vehicle tax book), step 9 (wage payable, forced-dismissal obligation), step 12 (spin-off receivable, previous tax regime) and step 14 (relocation schedule, transit account) create new saved state. For each, state which section holds it, whether the version rises, and the default when an old save is read.
- State in one sentence whether saves from intermediate development steps must stay compatible with each other.

### 4.11 Wording

- Change '14번' and '15번' on lines 93, 95 and 109 of the Korean plan, and 'Decision 14' on line 93 of the English plan, to V14 and V15.
- Put (+) only on the step that first creates a file (the definition on line 211). `carriage.rs`, `agency.rs`, `expected_profit.rs`, `hiring.rs` and `tax.rs` carry (+) in later steps too.

### 4.12 Errors in the fifth request

- Two statements in the fifth request were wrong: that the seller holds no stock in advance (section 2.8), and the setting key `tax.company` (section 1.8). Codex corrected both on lines 347 and 349, and those corrections are right. Do not revert them.

## 5. Preparing for Plan 4 (finance and currency)

Plan 4 covers national coins, full-reserve lending, the treasury and national-bank purses, and the money-supply path. Do not change Plan 3's rules; add only the items below to the plan.

- Step 1a: put the lookup that gives a node's currency in one function. State that new Plan 3 code does not read the continent directly.
- Step 1b: put the conversion-limit calculation per currency pair in one function. The budget allocation on line 223 is that function.
- Add observations to the 52-week run report on lines 301–303: the quantity left unsold because of the international reserve limit, the weeks a head-office relocation was deferred for lack of reserve, and the amounts of wages and tax left unpaid because of the reserve limit. These are report items, not acceptance criteria.
- In the same report, list outstanding balances by type and currency: wage payable, spin-off receivable, unpaid tax and refund claims, claims of shippers and consignors, unpaid tolls, and advance-refund claims.
- Keep the measurement methods on lines 189 and 191 and add the sentence 'measure again by the same method after Plan 4'.

## 6. Cases to rewrite

- Line 315: make it agree with V42 and V43. After the 3 units lost again are waived, give the final payment of the original freight of 50 and the additional freight of 9, the refund, and the escrow balance.
- Line 319: give how much of the freight of 50 is paid to the carrier and how much is refunded. Make it plain that the penalty in this case applies to the carrier's own fault.
- Lines 329 and 331: give the advance-use share in each case. If the baseline formula is kept (`deposit` in `agents/contract_system.rs`), the present figures hold only when the share is 1/6 in case A and at least 1/5 in case B, so one setting (`contract.deposit_permille`) cannot explain both. Recompute both with one share.
- New cases: the storage-fee variant from 4.4, the week-by-week table from 4.8, and the V44 ranking (a worked case in which row cash and group cash fall short, rank (2) is paid in full and rank (3) in part).
- Recompute every case. Put every agreed value that a calculation needs inside the case.

## 7. Done criteria

- V42–V44 are written as rules and the lines named above are changed.
- P1–P7 are marked settled and each step names them by number. P8 and P9 are marked as proposals.
- Each correction in section 4 is placed in the right part of its step: the rule, the file list, the failing scenario or the identity.
- The meaning of V01–V41 does not change. In V15 and V25 only the wording named above changes.
- The wage, the forced-dismissal weeks, the company-tax step size and the four relocation settings carry no numbers. No test value enters shipped data.
- The heading lines, the decision and rule markers and the blank-line positions match between the Korean and English plans. The terms 'free dismissal', 'disposal loss' and 'cost-relief policy' do not appear.
- Every case in section 6 is recomputed and correct.
- Only the two plan files change. `git diff --cached --check` passes. Do not push.

## 8. Not approved

The wage, the forced-dismissal weeks, the company-tax step size and the four relocation settings receive no numbers. Each is measured at the start of its step and approved by the user. P8 and P9 await approval. The user confirms P1 again after the step-13 measurement. Golden hashes stay out of the investigation and the acceptance criteria.
