# Plan 3 — Intermediation and transport

Baseline `codex/plan2-complete@ba1ca20`. This revision incorporates the Planner review at `58cd977` and the eight user decisions of 2026-12-11. The six steps below are an implementation plan. Pending decisions are explicit.

## 1. Scope and opening roles

Scope includes direct hire and outsourced carriage of shipper-owned goods, own-account trading companies, sales agency, wholesale forecasting, corporate tax and headquarters relocation. Guild separation and insurance are outside Plan 3.

Assign some existing organizations to the two new group kinds before prehistory starts. Preserve their cash, vehicles, titled inventory and debt. Use local demand and feasible cash, debt and capacity; if both roles qualify, choose higher expected after-tax net profit, then lower loss risk on a profit tie. Retain ordinary merchant status if neither role pays. Run quarterly choices and tax during prehistory.

Quarterly, compare wages, vehicle upkeep and operating costs of direct hire with outside quotes for the same horizon, load and deadline. Hire directly on equal cost. Companies may change specialty based on after-tax profit and risk. Existing obligations survive.

At baseline, a merchant already buys with its own money, holds title, bears resale risk and sells or carries onward. The addition is a trading-company kind and a separate carrier kind. Ordinary consignment preserves seller title and permits withdrawal; supply contracts exchange goods at an agreed price and quantity; funded procurement buys goods to fill a request. Sales agency adds bilateral selling obligations. Independent carriage starts with specific goods the shipper already owns and pays freight for delivery.

## 2. Carriage, sales agency and bankruptcy

The shipper owns the cargo throughout carriage. Keep each shipper’s lots separate from the carrier’s own stock. At signing, the shipper deposits the agreed freight in escrow. Changes in profit, specialty, location or available capacity do not change signed quantities, deadlines, delivery duties or payment terms.

Each contract specifies its wastage allowance. At the original deadline, record actual deliveries and the outstanding quantity beyond that allowance, together with the cause of each loss. Track the outstanding obligation through replacement or settlement. Only an encounter (raid) qualifies as force majeure. Spoilage and lateness are the carrier’s fault. The carrier funds replacement for its fault and the shipper funds replacement for raid losses.

Unless otherwise agreed, release full escrowed freight on complete performance. After a raid the shipper may waive replacement. Pay the carrier the fraction of freight equal to actual units delivered divided by contracted units, return the balance to the shipper and close the contract.

Save the contract ID, shipper, liable carrier, lot and owner, custodian, signed quantity, deadline turn, actual delivered quantity, shortfall by cause, allowance, freight amount and currency, escrow balance, replacement status and settlements. Both the aggregate path (`agents/merchants/flow_job.rs`, fixed expected loss share) and detailed path (`agents/merchants/job_trip.rs`, chance encounter) must identify the contracted carrier and record the cause. Resuming a saved trip preserves liability, quantities and sums already paid.

**Q1 · Pending.** For replacement, determine who executes the purchase in each fault case, when title passes to the shipper, whether extra freight applies and who pays it. If purchase is impossible, specify the cash remedy, valuation date, price, currency, payer and payee. Set the amount due for missing the original deadline and its relationship to replacement or a cash settlement.

### Sales agency

At signing, both parties must expect a benefit. Personality, current demand and expected profit or loss inform acceptance, counteroffer or withdrawal before signing. Ordinarily the consignor retains custody until agreement. The consignor owns unsold goods held by the agent and may reclaim them at expiry. State the unit price floor, minimum units, minimum total sales value by expiry, fee formula on actual sales, agreed penalty share and any performance-based waiver conditions in the contract.

For each sale the buyer pays the consignor directly and the consignor pays the agent the fee on that sale. Record gross sales, fee, currency and lot quantity separately. Record weeks when the market price is below the floor and exclude those weeks from the sales obligation. At expiry the agent owes the consignor the agreed share of any positive shortfall against the adjusted minimum total sales value, subject to the signed performance waiver.

**Q2 · Pending.** Specify who bears spoilage and storage fees in agency custody, whether early withdrawal is allowed and on what terms, and how excluded weeks adjust the minimum. In the example, floor 10, minimum 700 and 40 units at 12 give actual sales of 480. Three weeks are excluded. Without a waiver, the penalty is the agreed share × max(0, adjusted minimum − 480). A numerical result needs the adjustment rule (and term length if prorated), penalty share and applicable waiver terms.

### Bankruptcy and custody

At bankruptcy, identify third-party lots before the Plan 2 estate sale. Return surviving carriage cargo to each shipper and unsold agency goods to each consignor. The estate may sell only the bankrupt merchant’s own residual goods. Record unperformed obligations and outstanding escrow balances as claims against the appropriate party, retaining contract ID, parties, amount or quantity and currency. Reconcile returns, escrow and claims so that a returned lot or a settled amount cannot be distributed again.

## 3. Wholesale bid and shared profit forecast

Estimate the sale week of each additional unit from existing competing stock and funded household demand. Deduct purchase, luxury tax on retail consumption, freight, storage until sale, expected spoilage and interest only on debt newly incurred for this purchase. Compare own funds only against the best feasible net return over the same holding period: debt repayment, eligible deposit interest, bonds or the next-best good. If only interest-free cash is feasible, the alternative earns zero. Compare alternatives before subtracting their own opportunity costs to avoid a circular forecast.

Use one shared after-tax expected-profit function wherever an after-tax forecast is required. Evaluate company tax on taxable earnings before the opportunity-cost adjustment, under the applicable actor and announced policy; subtract the foregone return once for the economic decision. Only luxury tax enters the wholesale transaction-tax deduction. Never book opportunity cost as a cash flow, expense or tax deduction. Offer the highest affordable whole-coin bid leaving strictly positive marginal expected profit, lowering the bid if needed. A seller may refuse; refusal transfers neither title nor money.

## 4. Company tax and headquarters relocation

Trading companies and carriers pay company tax in place of their annual merchant income tax. The full payment goes to the national treasury for the relevant headquarters (HQ) jurisdiction. Its noble share is zero. Exclude the same operations from the annual collector.

For each jurisdiction and rate period, accrue company revenue from goods sold on own account, freight earned or agency fees earned. Deduct actual cost of goods sold and eligible operating expenses once. A carrier's client cargo and an agent's client sales proceeds belong to their respective clients. Escrow receipts, transfers of the company's own cash, tax prepayments and tax refunds are balance movements. Imputed opportunity cost enters neither the ledger nor taxable profit.

Save a national rate table keyed by specialty and principal good, with each announcement turn, effective turn and rate. Apply the published rate from its effective turn without retroactivity. Split the quarter at each effective rate change or HQ jurisdiction change. Within each resulting period net its profits and losses, then apply its rate to max(0, period profit). Sum these assessments by treasury. A loss offsets profit only inside the same period. No loss carries into another quarter.

Prepay each week on that week's positive profit at the applicable rate. Close the quarter after its final week's accrual and credit each actual prepayment once. Unpaid tax remains a company liability matched by the treasury's receivable. An overpayment creates an equal company receivable and treasury payable until cash is refunded. Keep both balances with the original treasury after a move. A later refund is excluded from the new nation's taxable income. National cost-relief policy may cap relief at tax due or pay the excess. Track each deduction, credit and payment once.

**Pending Q3.** Set the collection turn/phase for weekly prepayment and the quarter-end balance, the principal-good selection and lock point (including a newly assigned company), and the coin rounding rule. Confirm deductible wages, hired freight, upkeep, running/storage costs and actual purchase-attributable interest, vehicle capitalization/depreciation or expensing, and the turn and jurisdiction for deducting fixed and accrued moving costs. Decide cross-continent refund denomination and any exchange payer, rate and turn. Preserve the original claim currency and reconcile every cash leg separately by currency. These choices gate the affected tax tests.

### Headquarters relocation and recovery

Once a quarter, compare the next year's expected tax saving against moving costs and lost operating profit, using only rates and effective turns already announced on the decision turn. HQ cash and HQ stock must travel. Apply a company-size-dependent weekly value cap only to company-owned assets actually moved with HQ. Retained regional warehouse stock stays available for sale. Client cargo is excluded from the cap and must reach its original contracted destination.

One company-owned merchant-group row represents one vehicle and one unit of moving capacity. Commit the actual rows, personnel and funds used. Only their capacity leaves customer service. A fixed moving cost and a minimum duration in whole weekly turns apply. The company pays for any additional outsourcing and remains liable for existing deadlines and breaches.

Record one completion turn after the minimum duration and delivery of all required HQ cash and stock. Use it as the jurisdiction boundary: accruals before it belong to the old nation and accruals on it and later to the new nation. Post pre-existing tax or refund balances to the old treasury even when settled later. Cancelling before completion keeps the original jurisdiction. Bring moved assets back under the same weekly cap, keep already incurred costs as sunk, and release each assigned row only when its own return trip ends.

**Pending Q4.** Define which company-owned balances count as HQ cash and stock when group cash, vehicle working cash, warehouse lots and in-transit assets coexist. Identify the source account/location for each balance without double counting internal transfers. Set the fixed fee, minimum turns, size bands, weekly caps, and valuation basis/turn for goods and multiple currencies. Confirm the within-turn ordering of a completion relative to trading and accrual so that a turn cannot be taxed twice.

## 5. Delivery sequence and reconciliation

Paths below are relative to `engine/fes-sim/`. Named new files and red tests are proposed additions. Begin each step with the stated failing behavioral test. Use actual quantities, title and custody at each event, named payer/payee and balances by currency. Never net different currencies to hide a difference. Golden hashes are excluded. No interim profit formula in steps 1–3.

**1 · Accounts, group kinds and contract state.** Edit `src/agents/groups.rs`, `src/stats/account.rs`, `src/agents/module.rs`; add `src/agents/intermediation.rs` for versioned contract/custody state. Red first: construct a shipper, agent and carrier directly; reload two lots of the same good with different owners and a funded escrow. Done: sum of custody locations per titled lot equals owned units before and after reload; shipper cash decrease equals escrow increase, by currency. Older saves open with no invented contracts or balances.

**2 · Carriage and sales agency.** Edit `src/agents/intermediation.rs`, `src/agents/merchants/flow_job.rs`, `src/agents/merchants/job_trip.rs`, `src/agents/merchants/bankrupt.rs`, `src/commands/trade/consignment.rs`. Red first: run the raid waiver and agency expiry cases below; bankrupt the custodian before delivery; save and resume in both detail modes. Done: dispatched + replacement = delivered + documented loss + still held/returned; initial freight escrow = carrier receipts + shipper refunds + outstanding escrow. Buyer outflow = consignor gross receipts; agent receipts = consignor fee outflow; penalty travels in the opposite direction. Match each titled lot and currency separately.

**3 · Tax ledger.** Edit `src/agents/income_tax.rs`, `src/agents/nobles.rs`, `src/agents/policy.rs`, `src/agents/policy_system.rs`, `src/stats/account.rs`. Red first: two rates in one quarter, weekly prepayments and an unpaid refund across a save; rerun settlement for the same period. Done per company, treasury and currency: assessed tax − relief − actual prepayments = net payable (negative = receivable); cash paid/returned on either side matches exactly once; closing liability = opening liability + accrued − settled. Noble receipts and duplicate yearly company tax both equal zero.

**4 · One shared forecast, wholesale bid and quarterly choices.** Add `src/agents/expected_profit.rs`; edit `src/economy/markets.rs`, `src/commands/trade/resale.rs`, `src/agents/bank_seizure.rs` and the merchant decision path. Red first: with a mixed-funded purchase, a lower bid is profitable but one more coin is not; reject it and compare the journals; test an equal-cost hiring quote. Done: own funds + new borrowing = financed purchase price; opportunity cost on own funds only changes the forecast, with zero ledger and taxable-profit delta. On acceptance buyer outflow = seller inflow and acquired units = released units; on refusal both are zero. Hiring, role choice and later opening/relocation use the same forecast.

**5 · Opening before prehistory.** Edit `src/builder.rs`, `src/agents/seeding.rs`, `src/agents/groups.rs`, `tests/prehistory.rs`. Red first: observe the actors before the first prehistory week and through its first quarter close, then test zero prehistory. Done at reassignment: post − pre = 0 for each currency, vehicle count, physical lot quantity and matched debt/claim. Ownership succeeds to the designated organization without a sale or a mint. In prehistory, taxes paid equal treasury receipts and quarterly decisions execute when due.

**6 · Relocation, cancellation and recovery.** Add `src/agents/relocation.rs`; edit `src/agents/groups.rs`, `src/agents/merchants/system.rs`, `src/agents/income_tax.rs` and the versioned state from step 1. Red first: ten rows, three moving, cancel in week three, save in transit, return on distinct turns; separately complete a move with an old-country refund outstanding. Done each turn: trading + assigned away/returning = total rows; cumulative restored = rows whose return finished. Opening own assets = assets at source + in transit + at destination + documented outflows, by good/currency. Shipper cargo keeps its owner and destination; refund cash equals the old treasury payment, and the new tax base increases by zero.

## 6. Worked cases and unresolved inputs

**Tax.** No relief or other earnings in this fixture. The two period charges are max(0, −100) × 20% = 0 and 300 × 30% = 90. Balance due is 90 − actual weekly prepayments P. Weekly profits are not supplied, so P cannot be inferred from period totals.

**Carriage.** Dispatch 100, lose 20 to a raid, deliver 80. The allowance of 2 leaves 18 units of replacement duty before waiver. The allowance does not increase the 80 delivered. On waiver, 50 × 80 / 100 = 40 to the carrier; 50 − 40 = 10 back to the shipper. Escrow closes at zero.

**Agency.** Floor 10; sales 40 × 12 = 480. Let E be the portion of the 700 minimum excluded for the three below-floor weeks and r the agreed penalty share. Absent a waiver, penalty = r × max(0, 700 − E − 480). The review supplies neither E nor r. For a fully specified test contract only: ten weeks, minimum allocated evenly at 70/week, 20% penalty, no waiver. E = 3 × 70 = 210; adjusted minimum = 490; penalty = (490 − 480) × 20% = **2 coins**, agent to consignor. These sample terms do not set a default; a different signed allocation, rate or waiver changes the answer.

**Relocation.** Cancel in week 3 with 3 of 10 rows away. While none has returned, 10 − 3 = 7 serve customers. After k rows finish their own return, active = 7 + k, committed = 3 − k. With separate arrivals, active counts are 7, 8, 9, 10. No calendar return date can be inferred from the cancellation week alone.

## 7. Verified baseline references

Paths here are relative to `engine/fes-sim/src/` at `ba1ca20`. Income tax: `agents/income_tax.rs:129,211,225` (annual timing, cash change, cash cap); `agents/nobles.rs:150` (allocation). Policy state is at `agents/policy.rs:22`; the annual step is in `agents/policy_system.rs:106`. Deposit interest at `agents/bank_system.rs:162` is on player deposits; company access must be established before treating a deposit as a feasible alternative.

Five group kinds and the one-node company cash field: `agents/groups.rs:14,22`. Own-account buying and selling: `agents/merchants/job_search.rs:346`, `agents/merchants/job_sales.rs:12`. Current bid: `economy/markets.rs:62` (implementation at 64–65). Procurement flight: `agents/requests/flights.rs:13` holds destination and purchaser data but lacks a liable carrier, deadline, shortfall and cause. Aggregate expected loss: `agents/merchants/flow_job.rs:394`; detailed raid roll: `agents/merchants/job_trip.rs:207`, loss quantity at 230. Estate residual sale is conditional on dealer funding and capacity in `agents/merchants/bankrupt.rs:183`.
