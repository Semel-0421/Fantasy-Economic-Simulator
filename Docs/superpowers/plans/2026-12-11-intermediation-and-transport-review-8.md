# Plan 3 'Intermediation and transport': eighth revision request

Target: `2026-12-11-intermediation-and-transport.md` and `.ko.md` (commit `d1cad66`).
Scope: edit the two plan files only. Do not change code, settings or other documents.
Code baseline: `ba1ca20`. Read source with `git show ba1ca20:<path>`.

The Planner verified `d1cad66` and found it a conditional pass. Steps 1a and 1b can be built as they are. Steps 2, 3, 6, 8, 4a, 4b, 11 and 12 still have places the plan does not decide. On 2026-12-12 the user settled four more points and confirmed four readings. The Planner also compared the plan with the insurance the baseline already has. Line numbers refer to the Korean plan at `d1cad66`.

## 1. Newly settled decisions

The user settled the four points below. Number them V51–V54 and write them as rules. They replace P8, P9 and P10: delete those three paragraphs and the heading at line 227. Change the sentences of V01–V50 only where this request points.

- **V51** When a company closes (V50), the cash left after ranks ①–④ of V44 repays the spin-off receivable up to its balance. Only then does remaining cash move to the leaving row. Write this at lines 51, 53 and 143 and in step 12.
- **V52** Wages and taxes still unpaid when a company closes or an employer is finally liquidated are written off once, at that moment. Each write-off is recorded by debtor, creditor and currency. This replaces P8. Write it near line 143 and in steps 9 and 12.
- **V53** A week in which the wage stays unpaid counts toward the forced-dismissal threshold of V06 whatever the cause. A week in which only the exchange reserve blocked the conversion counts too. This replaces P9. Write it after line 41 and in step 9.
- **V54** The utilisation of a company with no record for the previous quarter, and the utilisation a general merchant expects when it decides whether to become a carrier, are both the previous-quarter average of carrier rows in that jurisdiction. If the jurisdiction has no such record, the value is estimated from the volume open to outsourcing there. This replaces P10 and the new-company value of 1 in V45. Write it at line 157 and in steps 8 and 12.

Write the corrections that go with each decision.

### 1.1 Corrections for V51

- The order when the last row leaves becomes: set-off → payment of the difference → final-quarter company tax → ranks ①–④ of V44 → repayment of the spin-off receivable from the remaining cash → transfer of what is left to the row's working capital → closing.
- The profit cap of P6 applies to the ordinary quarterly repayment only. The repayment at closing is capped by the remaining cash and the balance of the receivable.
- The sentence of V44 that rank ⑤ is paid 0 covers insolvency handling and forced-dismissal settlement only. State at line 143 that closing a company is not that handling.
- When the last row moves to a third group, the transfer price that group pays enters the closing company's cash before the repayments. Only the cash left after V51 follows the row, as V50 says.
- V11 writes off only the balance left after V51.
- Identity for step 12: closing receivable = opening principal − set-off − quarterly repayments − repayment at closing − final write-off.
- Minimal case: cash 30, unpaid tax 4, receivable 50. The company pays the tax, repays 26, writes off 24, and the row takes 0. With a receivable of 10 it repays 10 and the row takes 16.

### 1.2 Corrections for V52

- Until that moment the claims stay as they are: unpaid wages follow V06 and V44, and unpaid tax follows line 185. A forced dismissal alone is not a liquidation, and the wage claim stays against the employer.
- At closing the write-off covers every balance left unpaid after the V44 order: wages and tax under V52, shipper and consignor claims under the rule of V34, and the spin-off receivable under V11.
- Neither the leaving row nor a receiving group inherits these balances. Debts whose debtor is the row itself (loans, P5) stay with the row.
- Closing under V50 is the only such moment Plan 3 creates. Confirm at `ba1ca20` whether another path removes a debtor group. If one exists, name it and apply the same rule. If none exists, say so in one sentence.
- Add the amounts written off, by kind and currency, to the report items of line 341.
- Minimal case: a closing company holds cash 10 and owes wages 25, tax 4 and a receivable of 50. Rank ② pays 10. The company writes off wages 15, tax 4 and the receivable 50. The row takes 0.

### 1.3 Corrections for V53

- Step 9 keeps the count of arrears weeks caused only by the reserve. It is a report item. Remove the words that tie it to an approval.
- The threshold itself still has no number. It is measured and approved at the start of step 9.

### 1.4 Corrections for V54

- Change the sentence of V45 at line 157 to: a company with no record for the previous quarter uses the jurisdiction value of V54. The floor of 1/13 stays.
- The jurisdiction is the nation of the headquarters. The average is the sum of trip weeks of carrier rows in that jurisdiction in the previous quarter ÷ (number of those rows × 13).
- Estimate when there is no record: the trip weeks of the volume that shippers of the jurisdiction put through the quarterly comparison of line 23 in the previous quarter ÷ ((carrier rows in the jurisdiction + rows of the entrant or the new company) × 13). The result is held between 1/13 and 1. The volume counts whether it was carried by hired rows, outsourced or left unshipped.
- At opening and in the first quarter there is no previous quarter. The same volume is computed at opening from the configured base prices and base demand, as R8 has it.
- The entry decision of step 12 uses V54. Remove the request for approval of P10 from step 13.
- Minimal cases (test-only values: wage 10, upkeep 2, trip cost 6, one two-week carriage, no raid risk). Three carrier rows with 6, 4 and 8 trip weeks give 18/39 = 6/13. The fixed share is 12 × 2 × 13 ÷ 6 = 52 and the quote is 52 + 6 + 1 = 59. With no carrier rows, a volume of 13 trip weeks and a new company of two rows, the estimate is 13/26 = 1/2. The fixed share is 48 and the quote is 55.

## 2. Readings the user confirmed

The user confirmed the four readings below. They add no marker. Write each as a rule sentence at the lines named.

### 2.1 Freight when a carrier compensates in cash (lines 87 and 359)

- A quantity closed by cash compensation counts as delivered for freight. The freight is paid in full and the refund is 0. The delay penalty of line 87 still applies.
- The reason, in one sentence: the compensation is valued at the destination price, so the shipper already stands where full performance would put it.

### 2.2 Freight on replacement units (lines 81, 85, 89 and 355)

- Original freight paid = floor(freight × (contracted units − units of the original shipment lost to raids) ÷ contracted units). Units lost to raids earn no original freight, whether or not they are replaced.
- Replacement units earn only the extra freight of line 85: floor(extra freight deposited × replacement units delivered ÷ replacement units ordered).
- Shrinkage within the allowance that is not raid loss counts as delivered. A carrier-fault shortfall closed by replacement in kind or by cash also counts as delivered.
- The comparison of V15 does not change. With this rule it equals what the shipper actually bears.

### 2.3 Source of the weekly wage (lines 251 and 299, steps 1a and 9)

- The wage is charged to the owning group once a week and paid from group cash first.
- When group cash is short, cash of member rows is moved to the group by internal transfer in stable row-ID order and then paid. This is the order line 273 uses for tax.
- When only the conversion of group cash is blocked, cash that member rows already hold in the home currency of the wage is used in the same order.
- Internal transfers are outside revenue and expense. What still cannot be paid is stored as unpaid with the contract currency. One function chooses the source.
- Minimal case: wage 10, group cash 4, rows 7 and 9 holding 3 and 5. Row 7 moves 3 and row 9 moves 3. The household receives 10 and nothing is unpaid. If the rows hold 3 and 1, the household receives 8 and 2 is unpaid.

### 2.4 Outsourced leg of a sales agency (lines 99, 105 and 291, step 4b)

- When an agent hires carriage, three parties exist: the consignor owns the goods, the agent is the shipper under the carriage contract, and the carrier carries. The agent deposits the freight and pays the tolls (V20).
- A raid loss follows V21. The replenishment of V15 does not apply, and the carriage contract closes the raid shortfall with pro-rata freight and a refund to the agent.
- Damages for a carrier-fault shortfall go to the consignor. The agent's minimum quantity and minimum sales are reduced once by that quantity, with the ratio rule line 107 uses for raid loss.
- Replacement goods bought by a carrier at fault pass to the consignor on delivery. The delay penalty stays with the agent, who paid the freight.
- Minimal case: 80 units consigned, a carrier-fault shortfall of 8 and a destination price of 12 give damages of 96 to the consignor. The minimum sales of the case at line 365 become 700 × 7/10 × (1 − 8/80) = 441.

## 3. Corrections to the sixth and seventh requests

The three points below correct errors in the Planner's own requests.

### 3.1 Arithmetic of rounding down (seventh request 5.4, lines 81, 107 and 187)

- The plan says 'round down' but gives no arithmetic. The baseline multiplies by rounding half away from zero (`engine/fes-core/src/fx.rs:67-79`). A rate of 200‰ is stored slightly below 0.2 (`fx.rs:49-56`), so rounding down the stored product makes 20% of 100 equal 19.
- Quantity ratios (pro-rata freight, loss ratios): floor(amount × numerator ÷ denominator) in integers.
- Rate products the plan rounds down (commission, penalties, company tax): floor(amount × permille ÷ 1000) with the integer permille of the setting. Keep that integer beside the stored rate or recover it as the nearest permille. Do not round down the stored product.
- Company tax keeps the fraction of taxable profit and rounds down once, on the final product (line 187).
- The valuation of damages at line 87 multiplies an amount by a recorded exchange rate. Round down that exact product. Conversions made through the existing reserve path keep the arithmetic of that path.
- The advance of a supply contract keeps the baseline formula, which rounds (`agents/contract_system.rs:240-246,442-446`). Existing baseline charges (annual tax, premiums, tolls, upkeep) keep their arithmetic.
- Failing test for steps 6 and 4a: 200‰ of 100 is 20, not 19.

### 3.2 Upkeep of idle weeks in aggregate mode (seventh request 1.1 and 4.2)

- The two sections contradict each other in aggregate mode. An idle row there is not processed and pays no upkeep (`agents/merchants/job.rs:247-256`), while V45 assumes upkeep in idle weeks.
- In aggregate mode only the wage is divided by utilisation. Upkeep enters the quote as travel weeks × weekly upkeep.
- In aggregate mode the cost of direct hire is 13 × weekly wage + the upkeep of the quarter's travel weeks + trip costs. The identity '13 × (wage + upkeep)' at line 301 and the case at line 397 hold in detailed mode.
- Change the sentence of V45 that wage and upkeep accrue in idle weeks to: the wage accrues every week in both modes, and upkeep accrues in the weeks the mode charges it. Write this at lines 157, 267, 281, 301 and 333.
- The shipped data runs in mode 1, so shipped behaviour does not change.
- Minimal case in aggregate mode (the values of 1.4): at a utilisation of 2/13 the quote is 10 × 2 × 13 ÷ 2 + 2 × 2 + 6 + 1 = 141 against a direct-hire cost of 130 + 4 + 6 = 140, so the company hires. At 8/13 the cost is 32.5 + 4 + 6 = 42.5 and the quote is 43, so it outsources.

### 3.3 Supply case A (seventh request, section 6)

- The numbers the seventh request gave for line 381 assumed rounding down, and the baseline rounds. An advance of 24 is also a one-week contract, which cannot be inspected twice. The reading Codex recorded at line 383 is right.
- Rewrite lines 381–393 as one two-week case, as section 5 below sets out. Delete the 'timing gap' paragraph at line 383.

## 4. Corrections that need no decision

### 4.1 Data hash and saved fixtures (lines 239, 241 and 245, every step that adds a setting)

- Adding a config key changes the data hash. The header check of the run fixtures `engine/fixtures/runs/*/start.save` then fails (`engine/fes-save/tests/container.rs:59-72`), and the file lists do not name those fixtures.
- Add the run fixtures to the file list of steps 1a, 6, 8, 4b, 9 and 14, and add their re-recording to the procedure at line 239. The recorder is in `engine/fes-golden/src/record_runs.rs`. Confirm at `ba1ca20` which files it rewrites and which tests read them before writing the list.
- A save whose data hash differs is refused on load (`engine/fes-sim/src/simulation.rs:150-155`). The legacy-save tests of lines 241 and 245 therefore build the save from a header with the current hash and sections of the old version.
- Re-recording is not a golden-hash comparison. Keep the sentence that the config comparison fixtures are not the simulation golden hash, which line 239 lost.

### 4.2 Party and payee of a carriage contract (lines 61, 155 and 225, steps 2 and 8)

- The plan does not say whether the row or the group is the party when a trading company or a carrier company carries for a shipper.
- The group account is the party, as V27 has it for supply contracts. It receives the freight and pays damages and penalties. Trip costs of the carrying row are funded by the internal transfer of P7, by contract and dispatch ID.
- Utilisation (V45) and company tax (line 163) are then both measured on the group.

### 4.3 Currency of wages in step 1a (lines 251 and 257)

- Step 1a writes payment in another currency, but the converting payment is extended to other accounts only in step 1b (`agents/merchants/job_coins.rs:138`). In the baseline world a row and its group are in the same nation (`agents/groups.rs:128-143`).
- Step 1a pays only when the group and the home node share a currency, and stores the rest as unpaid. The converting payment, the branch of 2.3 for a blocked conversion, and their tests belong to step 1b.

### 4.4 Which risk term applies to which contract (lines 97 and 237, steps 8 and 4b)

- V47 lists six risk terms and does not say which contract kind uses each. Add the table below.

| Risk term | Carriage contract | Sales agency |
|---|---|---|
| Allowed loss rate | applies | does not apply |
| Replacement period | applies | does not apply |
| Weekly penalty rate | applies | does not apply |
| Agency penalty rate | does not apply | applies |
| Deadline margin | applies | does not apply |
| Contract weeks | does not apply | applies |

- A carriage contract covers one shipment. Its deadline turn = signing turn + travel turns of the route for the carrying vehicle + deadline margin. In aggregate mode the travel turns are max(1, road turns), as line 267 has them.
- The scheduled arrival week of a sales agency = signing turn + travel turns of the route (V19).
- The rule that a kind with contract weeks of 0 is not offered applies to sales agency only. Carriage contracts are offered before approval, with every carriage term at 0.
- The outsourced leg of a sales agency is a carriage contract and uses the carriage terms. Supply contracts and procurement requests keep their existing settings.
- Add to line 237 what 0 means for the relocation settings: with a weekly value cap of 0 no relocation starts.

### 4.5 Book amount of severance (lines 43 and 301)

- V07 uses the acquisition cost of stock. Stock held before entry to company tax has a tax cost of 0 under V48, so its cost would be deducted a second time.
- The stock term of V07 is the tax cost recorded on the lot. A lot of an employer under the annual tax carries no tax cost and uses its acquisition cost.

### 4.6 Supply dispatch with one's own vehicle (line 311, step 11)

- With a round trip of two weeks or more, the volume of the last weeks cannot leave before expiry, and no dispatch is made after expiry. Every such contract would end in a breach.
- At signing, the carrying side checks its dispatch schedule. Carriage with its own vehicle is feasible only if a dispatch before expiry can load every week's obligation. If it is not feasible, V22 tries outsourced carriage and then the other side.
- `tests/systems_finance_c.rs` has 923 lines. The new tests of step 11 go in a new file.

### 4.7 Reserve check during a relocation (line 329, step 14)

- The limit of twice the reserve target is checked only when a relocation starts. If the cash to convert grows later, the completion is put off every week without end.
- The quarterly review repeats the check with the cash to convert at that time. If the cash exceeds the limit, the relocation is cancelled by the procedure of line 203.

### 4.8 Order at a quarter boundary (lines 249 and 301, steps 9, 12 and 14)

- Several events fall 'before the first entry' of a quarter and the plan gives no order. Write the fixed order below.
- ① New tax rates take effect (V36). ② Relocations whose conditions are met complete (line 203). ③ Annual-tax windows close for rows and facility groups that enter company tax in this quarter, on the cash they held before any transfer (P1, line 319). ④ Forced dismissals recorded in the previous quarter are carried out with the V44 settlement and severance. ⑤ Other exits follow: dismissals, returns with set-off and company closings (V50–V52). ⑥ Entries follow: hires, conversions, spin-offs and new companies, then the quarterly choice of role.
- Within one stage the order is group ID, then row ID.

### 4.9 Insurance, guards and the freight quote (lines 7, 63, 155 and 261, steps 2, 7, 8 and 9)

- The baseline insurance pays 80% of the cargo a row loses to a raid, on the row's own cargo, on domestic trips, in detailed mode (`agents/merchants/job_trip.rs:160-261`). Plan 3 adds no insurance rule. The points below state how the existing rule meets the new ownership.
- Line 261 uses 'own cargo' without defining it. Own cargo is cargo owned by the carrying row or by the group that owns or employs it. Cargo held for a shipper or a consignor under a carriage or agency contract is not own cargo (line 63).
- Without this definition a row loses its cover as soon as it is hired or carries group-owned cargo, and the guild loses the premium.
- The premium is paid from the row's cash as now, funded by the internal transfer of P7 when the group owns the cargo. The claim is paid to the account that owns the cargo. V37 applies to both.
- The guard decision uses the expected loss of own cargo and the row's own cash only, as the baseline does (`job_trip.rs:185-203`). Line 261 names the insurance terms and leaves this out. The guard cost is charged on the total cargo value, like the encounter chance, because the guards escort the whole load.
- Aggregate mode and trips abroad have no insurance and no guards, as in the baseline (`agents/merchants/system.rs:219`, `job_trip.rs:163-175`).
- Step 2 tests a row that carries cargo owned by its own group: the cargo is insured, the claim goes to the group, and the claim on customer cargo is 0. Step 9 repeats the test with a hired row and adds the premium and the guard cost to the costs funded by P7 at line 303.
- Under 2.2 a carrier earns no freight on units lost to raids, and the quote at line 155 ignores this. The shared forecast multiplies the freight income by the expected delivery ratio. The ratio is 1 − the expected cargo-loss rate the baseline uses for that mode: encounter chance × cargo-loss share ÷ 2 on the quoted cargo value in detailed mode (`job_trip.rs:88-97`), and the route's expected loss in aggregate mode (`system.rs:219`). The extra freight of a replacement is not forecast.
- State one consequence at line 63: cargo carried for a shipper or a consignor is uninsured in Plan 3, and its owner bears the raid loss (V43, V21). Cover for such cargo belongs to a later plan on guilds and insurance.
- Add the raid loss on cargo carried for others, by currency, to the report items of line 341.
- Minimal case (test-only values: premium 30‰, vehicle factor 1, claim 800‰, cargo-loss share 300‰). A row carries own cargo worth 600 and customer cargo worth 400. The encounter chance uses 1000. The premium is 18. After a raid the own cargo loses 180 and the claim is 144. The customer cargo loses 120 and its claim is 0.

### 4.10 Wording and file lists

- Line 359: the title cites V43. The case is about V49.
- Line 175: add 'when the carrier is at fault' to the sentence on replacement in kind. After a raid the shipper buys the replacement, deducts the stolen cargo at cost under V37, and the replacement lot carries its own cost.
- Line 281: the quote of V45 applies to trading companies and carriers. The licence check of P3 applies to every row that actually carries.
- Line 237: add step 1a to the steps whose tests use a positive test setting.
- Line 299: remove the wage-payment sentences that repeat step 1a and point to it. Step 9 adds the approved amounts, forced dismissal and severance.
- Line 209: add the sentence that the values are measured again after the later financial reform, as line 207 has it.
- Line 329: a tie between nodes of one nation goes to the lower node ID. A tie between nations goes to the nation whose destination node has the lower node ID.
- File lists: add `src/agents/mod.rs` to step 1a, `src/economy/markets/lots.rs` and `src/agents/credit/secured.rs` to step 11, and `src/agents/module.rs` to step 14. Confirm each at `ba1ca20`.
- Korean and English: line 273 says 'tariff' in English for the toll. Line 93 lacks 'strictly' in Korean. Line 29 in Korean should say the immediately preceding turn.

### 4.11 Consequences to state without changing a rule

- V40: a receiver under the annual tax is taxed on severance in kind and again on the cash it earns when it sells that stock. State this in one sentence in step 9. It is a consequence of the decision, not a proposal.
- Line 359: a carrier-fault shortfall of quantity arises only while the carrier stores the cargo as a market lot under R4. The shipped decay rate is 0, so only tests reach it.

## 5. Cases to rewrite

Recompute every case named here. The amounts are test values.

- Line 351: state that both jurisdictions use one currency.
- Line 355: original freight floor(50 × 80/100) = 40 and extra freight floor(9 × 15/18) = 7. The carrier receives 47. The refund is 10 + 2 = 12. Escrow 59 = 47 + 12 + 0.
- Lines 359–363: the freight paid is 50 and the refund is 0. The carrier deducts 106 and counts freight revenue of 50. Give the lost cargo a unit tax cost of 7, so the shipper deducts 56, and add that stock held before entry would deduct 0.
- Line 365: state that the contract has no minimum quantity.
- Line 367: use S = 6. The consignor receives 434, the agent keeps 40 and the operator receives 6.
- Line 369: use R = 10, G = 30, W = 25 and C = 40 in one currency. Rank ② pays 25, of which 10 comes from the row. Rank ③ pays 15 and 25 is written off.
- Line 379: keep the case and add the two cases of 1.1 and the case of 1.2.
- Lines 381–393, supply A as one case. The contract runs two weeks at 10 units a week and a delivered price of 12. The supplier buys at 6 and hires carriage. The advance is 200‰ × 10 × 12 × 2 = 48. Week 1: the supplier buys 10 for 60, deposits freight 8 and ships 10, and a raid takes 2. Week 2: 8 units are inspected for 96, settled by advance 19 and cash 77. The first freight pays floor(8 × 8/10) = 6 and refunds 2. The supplier buys 12 for 72, deposits a second freight of 10 and ships 12. Week 3, at expiry, with L = 0: 12 units are inspected for 144, settled by advance 29 and cash 115, and the second freight pays 10. The buyer has paid 48 + 77 + 115 = 240 = 20 × 12 and the advance refund is 0. Shipped 22 = inspected 20 + lost 2.
- The same case with L = 2: 10 units are inspected for 120, settled by advance 24 and cash 96. The remaining advance of 5 is refunded once. The second freight pays floor(10 × 10/12) = 8 and refunds 2. The buyer has paid 48 + 77 + 96 − 5 = 216 = 18 × 12. A supplier breach is recorded for 2 units. Show both values of L in the table.
- Line 395: the freight of 20 pays floor(20 × 8/10) = 16 and refunds 4.
- Line 397: split the 12 into wage 10 and upkeep 2, mark the case as detailed mode, and add the aggregate case of 3.2 and the two cases of 1.4.
- New cases: the wage source of 2.3, the agency leg of 2.4 and the insurance case of 4.9.
- If a value needed for a calculation is not in the plan or in this request, do not fill it in. Report it as an omission.

## 6. Done criteria

- V51–V54 are written as rules and the lines pointed to are corrected. P8, P9, P10 and the heading at line 227 are gone. No proposal awaits approval.
- The four readings of section 2 are written as rule sentences without a new marker.
- The corrections of sections 3 and 4 are placed where they fit among the rules, file lists, failing scenarios and identities of the steps concerned.
- The meaning of V01–V50 is unchanged except at the lines this request points to (V07, V11, V44, V45, V49 and V50). P1–P7 are settled, and the condition on P1 stays.
- The weekly wage, the forced-dismissal weeks, the company-tax step size, the relocation settings and the risk-term settings of V47 carry no numbers. Test values do not enter the shipped data.
- No insurance rule is added. The plan states only how the baseline insurance applies.
- The Korean and English versions have the same heading lines, decision and rule markers, and blank-line positions.
- Every case in section 5 has been recomputed and is correct.
- Only the two plan files change. `git diff --cached --check` passes. Nothing is pushed.

## 7. Not approved

No numbers are set for the weekly wage, the forced-dismissal weeks, the company-tax step size, the relocation settings or the risk-term settings of V47. Each is measured at the start of its step and needs the user's approval. The user confirms P1 again after the measurement of step 13. The golden hash is excluded from investigation and acceptance.

The points below are the Planner's reading or technical definition, not user decisions. If the user decides otherwise, that decision applies.

- The estimate formula and the opening rule of 1.4.
- The treatment of shipper and consignor claims at closing in 1.2.
- The single freight formula of 2.2, which combines the two confirmed readings with the existing cases.
- The delay penalty and the replacement goods on the outsourced agency leg in 2.4.
- The aggregate-mode correction of V45 in 3.2 and the rounding arithmetic of 3.1.
- The party of a carriage contract in 4.2, the table of 4.4, the stock term of 4.5 and the order of 4.8.
- The definition of own cargo, the guard basis and the expected delivery ratio in 4.9.
