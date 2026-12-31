# Plan 3 'Intermediation and transport': ninth revision request

Target: `2026-12-11-intermediation-and-transport.md` and `.ko.md` (commit `fce46dc`).
Scope: edit the two plan files only. Do not change code, settings or other documents.
Code baseline: `ba1ca20`. Read source with `git show ba1ca20:<path>`.

The Planner verified `fce46dc`. Every item of the eighth request is reflected, and every case of section 6 was recomputed and is correct. Four gaps remain. They touch step 1a and block steps 6, 8, 9, 12 and 13. Two of them come from the Planner's own eighth request. No new user decision is involved. Line numbers refer to the plan at `fce46dc` and are the same in both languages.

## 1. Fixtures of the turn-0 world (lines 252, 254 and 449, file lists of the steps)

The eighth request (4.1) named only `start.save` and only the steps that add a setting. That was the Planner's omission.

- The world hash covers the key, the version and the bytes of every section (`engine/fes-save/src/lib.rs:155-170`). `agents.contracts` is a turn-0 section at version 3 (`engine/fes-sim/src/lib.rs:51-59`, `engine/fes-sim/src/agents/contracts.rs:6`). Raising its version changes the turn-0 world hash even when the section holds no row.
- Three tests compare the turn-0 world with `engine/fixtures/runs/<run>/turn0.json`: `engine/fes-save/tests/container.rs:33-41`, `engine/fes-sim/tests/build.rs:156-177` and `engine/fes-sim/tests/prehistory.rs:193-206`. The second also compares the built save with `start.save` after the header.
- Rule for line 252: a step re-records `start.save` and `turn0.json` of the four runs when it adds a setting, raises a section version, or changes what the builder puts in the turn-0 world.
- Add the four `turn0.json` files to the file lists of steps 1a, 6, 9, 12, 13 and 14. Add the four `start.save` files to steps 12 and 13. Step 12 raises the version (line 254) and step 13 changes the built world, and neither lists a run fixture.
- Steps 8 and 4b add settings only. Confirm at `ba1ca20` whether any turn-0 section stores config values. If none does, state at line 252 that such a step changes only the header of `start.save`. If one does, add `turn0.json` to those two steps as well.
- `turn0.json` is written only by run recording, which also writes `turns.json` (`engine/fes-golden/src/record_runs.rs:156-197`). The procedure records in the separate fixture copy with `--runs --until 0` (`engine/fes-golden/src/main.rs:4`) and copies only the four `turn0.json` files.
- `turns.json` and the step files are not re-recorded in these steps. `container.rs:43-56` needs one section whose hash is equal in `start.save` and in the first turn of `turns.json`, and the sections Plan 3 does not touch keep that true. Keep the sentence that these refreshes are separate from the simulation golden hash.
- Base recording also writes `build/systems.json` (`engine/fes-golden/src/record_data.rs:152-158`). `engine/fes-sim/tests/pipeline.rs:379` reads it to check the sort order only, so a stale file fails no test. The file list must still match what the procedure writes. Add `../fixtures/build/systems.json` to every step that registers a system (`engine/fes-sim/src/agents/module.rs:86-131`). Step 10 registers one by its own text. State for steps 1a, 6, 9, 13 and 14 whether each registers one.
- Add the readers of `turn0.json` and the recorder lines to the baseline note at line 449.

## 2. Denominator of V54 (lines 176, 296, 334, 340 and 427)

The estimate formula of the eighth request (1.4) leaves three things open.

- A carrier company in its first quarter is counted twice. Its rows are 'carrier rows in the jurisdiction' and also 'rows of the new company'. With the values of line 427 the utilisation becomes 1/4 instead of 1/2.
- At opening, R1 (line 19) decides which rows are hired by comparing with outsourcing quotes. The quotes divide by the number of rows that the same decision leaves to new companies, so the value cannot be computed.
- A general merchant has no headquarters, so its jurisdiction is undefined.

Write the rules below.

- Denominator of the estimate: (carrier rows of the jurisdiction that do not belong to the company or entrant + rows of the company or entrant) × 13. Each row is counted once.
- The jurisdiction of a general merchant that considers entry is the nation of its home node, where R1 creates the new group.
- Opening value: before R1 assigns any row, compute one value for each nation. It is the opening volume in trip weeks ÷ (merchant rows whose home node is in that nation × 13), held between 1/13 and 1. Every opening quote and role choice in that nation uses it (lines 17 and 19). The value does not depend on the assignment.
- From the first quarter boundary the ordinary rule of V54 applies, with the rows that then exist.
- Step 13 reports the opening value of each nation with its numerator and denominator, next to the counts it already reports.
- Steps 8 and 12 test the first-quarter carrier. Step 13 tests that the opening value is the same before and after the assignment.

## 3. Rows that fund a group's wages and tax (lines 266, 272 and 288)

- The plan moves cash of 'member rows' to the group when group cash is short. Every merchant row belongs to some group (`engine/fes-sim/src/agents/groups.rs:128-143`), so for a facility employer this reads as every row the group owns.
- Rows the group does not employ are separate annual taxpayers (`engine/fes-sim/src/agents/income_tax.rs:207-214`). Taking their cash lowers their taxable profit and contradicts the consolidation of line 336.
- Rule: the internal transfer draws only on rows inside the payer's tax unit. For a trading company or a carrier these are all its member rows. For a facility employer these are the rows marked as employed by it.
- The same scope applies to the wage function of steps 1a and 1b, to company tax in step 6 and to the arrears of section 4. It applies before step 12 as well, while the facility group is still under the annual tax (line 314).
- Rank ② of V44 keeps its own rule: it uses the cash of the row concerned and then group cash.

## 4. When arrears are paid (lines 35, 160, 200, 204, 266, 272, 288 and 316)

V52 keeps unpaid wages and unpaid tax as debts until closing, and the plan does not say when they are paid in ordinary operation. The wage function runs once for each eligible row, so the arrears of a row that has left are never visited. The amounts written off under V52 then depend on the implementation.

### 4.1 Wage arrears

- Each week the wage function first pays the wage arrears of the debtor group, oldest first by the turn of accrual and then by row ID. Arrears for rows that have left the group are included.
- It then pays the wages of the week in row-ID order. The source and its order are those of line 266, with the scope of section 3.
- The function walks the stored debts, not the rows now employed. Step 1a builds it this way.
- Identity: opening arrears + accrual = household receipts + closing arrears + write-offs under V52.
- V06 and V53 count weeks as they do now.

### 4.2 Tax arrears

- Unpaid tax covers company tax (line 288), a shipper's unpaid toll (line 272) and the severance tax of an annual-tax receiver (V40).
- Each week, at the point of finish_turn that line 204 names, a debtor's tax arrears are collected before that week's prepayment, oldest first and then by the nation ID of the creditor treasury. The source is the one line 288 uses, with the scope of section 3. What the reserve limit blocks stays unpaid.
- A payment of arrears settles the recorded debt. It is no new tax expense and no second assessment. Treasury income still equals what taxpayers pay.
- For a debtor under the annual tax, a payment of severance-tax arrears must not lower the year's taxable profit. Lower the row's opening-cash reference by the amount paid (`income_tax.rs:207-214`). Toll arrears are an ordinary cost and need no adjustment.
- Step 1b collects toll arrears, step 6 adds company-tax arrears and step 9 adds the V40 arrears.

## 5. Smaller corrections

### 5.1 Rounding of the delay penalty (line 91)

- The general sentence that penalties drop fractions was removed in the eighth revision, and line 122 covers sales agency only.
- Delay penalty = min(freight, floor(freight × integer permille of the weekly rate × late weeks ÷ 1000)). The fraction stays with the payer.

### 5.2 Relief of the agency minimums (lines 120, 122 and 306)

- The reduction for a carrier-fault shortfall applies to the quantity closed by cash damages. A quantity the carrier replaces in kind arrives and is sold, and it reduces neither minimum.

### 5.3 Saved fields of each step (line 254)

- Line 254 raises the version at steps 1a, 6, 9, 12 and 14. Line 260 lists what step 1a stores. Two items are in neither place: the trip weeks of the previous quarter by row and the compared volume of each jurisdiction (V45 and V54, step 8), and the agency ledger of line 300 (step 4a).
- For steps 2, 3, 4a, 4b, 8, 10, 11 and 13, state in one clause either that the step adds no saved field or which fields it adds. Either move the field to the list of step 1a or add the step to the version list.
- A step added to the version list follows the fixture rule of section 1.

### 5.4 Repeated sentence (line 318)

- Unpaid wages are saved from step 1a (line 266). Step 9 adds only the dismissal obligation. Remove the repetition.

### 5.5 Observation items (line 356)

- The Korean sentence can be read as all unpaid wages and tax, and the English as only those unpaid because of the reserve. The balances by currency are in the next sentence. Make both say: the wages and tax left unpaid because of the reserve.

## 6. Cases to add

The amounts are test values. Recompute each case.

- V54, sole new carrier (line 427): state that the two rows of the new company are counted once. (0 + 2) × 13 = 26 and 13/26 = 1/2. The quote stays 55.
- V54, a second new carrier: another carrier company without a record has two rows in the jurisdiction. (2 + 2) × 13 = 52 and 13/52 = 1/4. The fixed share is 12 × 2 × 4 = 96 and the quote is 96 + 6 + 1 = 103.
- V54 at opening: a nation has 10 merchant rows and an opening volume of 26 trip weeks. The value is 26/130 = 1/5, the fixed share is 12 × 2 × 5 = 120 and the quote is 120 + 6 + 1 = 127. The value is the same after R1 assigns rows.
- Scope of section 3: a facility group holds 4. Its employed row 7 holds 3 and its unemployed row 5 holds 100. For a wage of 10 the household receives 4 + 3 = 7 and 3 stays unpaid. Row 5 keeps 100.
- Wage arrears: the group owes 6 for row 7, which was dismissed, and 10 for row 9 this week. With 12 available it pays 6 and then 6. Row 9 is owed 4. Opening 6 + accrual 10 = receipts 12 + closing 4.
- Tax arrears: a company owes 5 in arrears and 8 in this week's prepayment, and 10 is available. It pays 5 and then 5. The arrears are 3.
- Annual-tax receiver (continuing line 429): the row owes 6 and its reference is 0. It sells part of the stock for 30 and pays 6. Its cash is 24 and its reference is −6. With nothing else in the year the profit is 24 − (−6) = 30 and the tax at 10% is 3.
- Agency leg (line 384): if the carrier replaces the 8 units in kind, the minimum sales stay at 700 × 7/10 = 490.
- If a value needed for a calculation is not in the plan or in this request, do not fill it in. Report it as an omission.

## 7. Done criteria

- Sections 1–5 are written at the lines named and in the file lists, failing scenarios and identities of the steps concerned.
- V01–V54 and P1–P7 keep their meaning except at the lines this request points to (V03, V21, V40, V52 and V54). No proposal awaits approval, and the condition on P1 stays.
- No number is set for an unapproved setting. Test values do not enter the shipped data.
- No insurance rule and no golden-hash comparison is added.
- Every case in section 6 is recomputed and correct, and the existing cases still hold.
- The Korean and English versions have the same heading lines, decision and rule markers, and blank-line positions.
- Only the two plan files change. `git diff --check` passes on the staged change and again on the commit range. Nothing is pushed.

## 8. Not approved

No numbers are set for the weekly wage, the forced-dismissal weeks, the company-tax step size, the relocation settings or the risk-term settings of V47. Each is measured at the start of its step and needs the user's approval. The user confirms P1 again after the measurement of step 13. The golden hash is excluded from investigation and acceptance.

The points below are the Planner's technical definitions, not user decisions. If the user decides otherwise, that decision applies.

- The denominator, the jurisdiction of an entrant and the opening value in section 2.
- The scope of rows in section 3.
- The order and the timing of arrears in section 4, and the adjustment of the opening-cash reference.
- The limit of the agency relief to cash damages in 5.2.
