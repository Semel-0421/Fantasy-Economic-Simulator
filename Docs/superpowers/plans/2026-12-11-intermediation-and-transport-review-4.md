# Plan 3 — fourth Planner review: settled proposals and the wage of direct hire

Reviewed: both plan files at 6f4a2f6 (parent acc5b34). No tests were run. Paths are under `engine/fes-sim/src/`.

Verdict: **steps 1 to 8 may start once this request is in the plan; steps 9, 11 and 13 depend on it.** Do not change code in this task.

Confirmed: D1 to D6 and R1 to R8 sit on the same lines in both files (203 lines each); every existing file named in section 5 exists at ba1ca20; the 14 steps keep their order; the relocation settings carry no numbers. Two citations in the third request were wrong, as reported: ownership is assigned at `agents/module.rs:59`, and member cash is added to political worth at `agents/policy_system.rs:269-270`.

## 1. User decisions (2026-12-11, fourth round)

1. **Wage of direct hire.** The company pays the wage to the households of the row's home node, as compensation of employees. It is not paid to the row. The weekly wage per row is a config value; at the start of step 9, measure the weekly profit of independent merchant rows and propose the value for approval.
   - Why: a hired row is owned by the company that paid its net asset value, so a wage paid to the row is an internal flow and nets to zero. Direct hire would then cost only running costs and outside carriage would almost never be chosen. In detailed mode a merchant pays a trip fee and tolls and no wage (`agents/merchants/job_trip.rs:36`).
2. **Opening assignment and capital (R1, R2): approved.** Report in the step 13 test the share of new groups that start with zero cash.
3. **Net asset valuation: approved, with one exception.** A dismissal is allowed for free when the receiving group cannot pay. Hiring and conversion are deferred when payment is impossible, as proposed.
4. **Supply contracts: changed.** At signing, the seller and the buyer each quote their cheapest carriage, by direct hire or by an outside quote. The cheaper side carries; on a tie the seller does. The carrying side owns the goods in transit and is the shipper. The agreed price is set for that term, and the contract stores the term. If the seller carries, title, price and advance apply to the quantity accepted at the destination. If the buyer carries, they apply at dispatch.
5. **Bankruptcy (R3): approved.**
6. **Vehicle replacement (R7): approved.**

Remove the mark "proposal" from the approved rules.

## 2. Changes these decisions require

- **Wage.** Correct D1 (wages are no longer an internal flow to remove), D2, R6 and step 9. The identity becomes: wages paid by the company = wages received by the households of the row's home node, by currency. The comparison of direct hire with outside carriage uses this wage, vehicle upkeep and running costs.
- **Free dismissal.** State the exception to "payment by the receiving group = net asset value of the row". Record the former company's loss: the row's net asset value less the amount received. State which group receives a dismissed row.
- **Supply contracts.** Add the delivery term to the saved contract fields of step 1 and to `agents/contracts.rs`. Split the failing test and the identities of step 11 into the two terms. Under a buyer-carried term the buyer bears loss in transit and pays for the dispatched quantity. State what an existing contract with no stored term means on load: none exists at opening, since contracts are signed yearly, but a save from before this plan may hold some.
- **Typos in the Korean file:** `대행자을`, `예치금가`, `판매대행를`.

## 3. Done when

- Sections 1 and 2 are in both plan files and the obligations match line for line.
- The worked cases of section 6 gain one supply-contract case for each delivery term and one direct-hire case with a wage paid to households.
- No rule in the plan still pays a wage to a merchant row.
