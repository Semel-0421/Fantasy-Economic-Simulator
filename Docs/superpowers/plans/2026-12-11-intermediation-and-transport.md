# Plan 3 — Intermediation and transport

Baseline `codex/plan2-complete@ba1ca20`. This revision incorporates the two Planner reviews through `4d81057` and both sets of user decisions dated 2026-12-11. Section 4 labels the proposed relocation settings that require user approval.

## 1. Scope and opening roles

Scope includes direct hire and outsourced carriage of shipper-owned goods, own-account trading companies, sales agency, wholesale forecasting, corporate tax and headquarters relocation. Guild separation and insurance are outside Plan 3.

Assign some existing organizations to the two new group kinds before prehistory starts. Preserve their cash, vehicles, titled inventory and debt. Use local demand and feasible cash, debt and capacity; if both roles qualify, choose higher expected after-tax net profit, then lower loss risk on a profit tie. Retain ordinary merchant status if neither role pays. Run quarterly choices and tax during prehistory.

Quarterly, compare wages, vehicle upkeep and operating costs of direct hire with outside quotes for the same horizon, load and deadline. Hire directly on equal cost. Companies may change specialty based on after-tax profit and risk. Existing obligations survive.

At each quarter boundary an ordinary merchant may enter either specialty, and a company may switch specialty or return to ordinary status. Use the same shared after-tax expected-profit function for all feasible roles. Record the new regime before that quarter’s first taxable activity; neither tax can reach into the other regime’s quarters. Outstanding contracts remain binding on entry and exit.

At baseline, a merchant already buys with its own money, holds title, bears resale risk and sells or carries onward. The addition is a trading-company kind and a separate carrier kind. Ordinary consignment preserves seller title and permits withdrawal; supply contracts exchange goods at an agreed price and quantity; funded procurement buys goods to fill a request. Sales agency adds bilateral selling obligations. Independent carriage starts with specific goods the shipper already owns and pays freight for delivery.

## 2. Carriage, sales agency and bankruptcy

The shipper owns the cargo throughout carriage. Keep each shipper’s lots separate from the carrier’s own stock. At signing, the shipper deposits the agreed freight in escrow. Changes in profit, specialty, location or available capacity do not change signed quantities, deadlines, delivery duties or payment terms.

Title of replacement goods follows the fault-specific rule below. Existing merchant insurance never covers cargo held for a shipper, including on a detailed raid roll with the insurance flag set for the carrier’s own goods.

Each contract specifies its wastage allowance. At the original deadline, record actual deliveries and the outstanding quantity beyond that allowance, together with the cause of each loss. Track the outstanding obligation through replacement or settlement. Only an encounter (raid) qualifies as force majeure. Spoilage and lateness are the carrier’s fault. The carrier funds replacement for its fault and the shipper funds replacement for raid losses.

Unless otherwise agreed, release full escrowed freight on complete performance. After a raid the shipper may waive replacement. Pay the carrier the fraction of freight equal to actual units delivered divided by contracted units, return the balance to the shipper and close the contract.

Save the contract ID, shipper, liable carrier, lot and owner, custodian, signed quantity, deadline turn, actual delivered quantity, shortfall by cause, allowance, freight amount and currency, escrow balance, replacement status and settlements. Both the aggregate path (`agents/merchants/flow_job.rs`, fixed expected loss share) and detailed path (`agents/merchants/job_trip.rs`, chance encounter) must identify the contracted carrier and record the cause. Resuming a saved trip preserves liability, quantities and sums already paid.

The carrier buys and transports every replacement. For carrier fault, the carrier pays the goods price and owns the replacement until delivery transfers title to the shipper; extra freight is zero. For a raid, the shipper pays the goods price, takes title at purchase, and pays extra freight = signed freight × replaced quantity / signed quantity. Record who buys, who funds, who owns and who holds each lot at purchase and delivery.

Set a replacement period in weeks after the original deadline. If goods cannot be obtained by its end, the carrier pays the shipper for carrier-caused shortfall at the destination market price on the original deadline turn, in destination currency. For raid shortfall close the obligation, pay pro rata for actual deliveries and refund unused freight escrow. For late performance, the carrier pays the shipper min(signed freight, signed freight × agreed weekly penalty share × weeks late); stop accrual on replacement delivery or cash damages. A closed raid obligation accrues no subsequent penalty.

### Sales agency

At signing, both parties must expect a benefit. Personality, current demand and expected profit or loss inform acceptance, counteroffer or withdrawal before signing. Ordinarily the consignor retains custody until agreement. The consignor owns unsold goods held by the agent and may reclaim them at expiry. State the unit price floor, minimum units, minimum total sales value by expiry, fee formula on actual sales, agreed penalty share and any performance-based waiver conditions in the contract.

For each sale the buyer pays the consignor directly and the consignor pays the agent the fee on that sale. Record gross sales, fee, currency and lot quantity separately. Record weeks when the market price is below the floor and exclude those weeks from the sales obligation. At expiry the agent owes the consignor the agreed share of any positive shortfall against the adjusted minimum total sales value, subject to the signed performance waiver.

While the agent holds the goods the consignor bears spoilage and the agent pays storage. Early withdrawal is allowed. Reduce minimum duties by the withdrawn share of the original entrusted quantity, counting each withdrawal once. For the sales-value minimum, adjusted floor = original minimum × (contract weeks − excluded weeks) / contract weeks × (1 − cumulative withdrawn share). Keep the unit price floor unchanged. Settle the agreed penalty on the remaining positive shortfall at expiry, subject to any signed waiver.

### Bankruptcy and custody

At bankruptcy, identify third-party lots before the Plan 2 estate sale. Return surviving carriage cargo to each shipper and unsold agency goods to each consignor. The estate may sell only the bankrupt merchant’s own residual goods. Record unperformed obligations and outstanding escrow balances as claims against the appropriate party, retaining contract ID, parties, amount or quantity and currency. Reconcile returns, escrow and claims so that a returned lot or a settled amount cannot be distributed again.

## 3. Wholesale bid and shared profit forecast

Estimate the sale week of each additional unit from existing competing stock and funded household demand. Deduct purchase, luxury tax on retail consumption, freight, storage until sale, expected spoilage and interest only on debt newly incurred for this purchase. Compare own funds only against the best feasible net return over the same holding period: debt repayment, eligible deposit interest, bonds or the next-best good. If only interest-free cash is feasible, the alternative earns zero. Compare alternatives before subtracting their own opportunity costs to avoid a circular forecast.

Use one shared after-tax expected-profit function wherever an after-tax forecast is required. Evaluate company tax on taxable earnings before the opportunity-cost adjustment, under the applicable actor and announced policy; subtract the foregone return once for the economic decision. Only luxury tax enters the wholesale transaction-tax deduction. Never book opportunity cost as a cash flow, expense or tax deduction. Offer the highest affordable whole-coin bid leaving strictly positive marginal expected profit, lowering the bid if needed. A seller may refuse; refusal transfers neither title nor money.

A carrier quotes the lowest whole-coin freight giving strictly positive shared expected profit after upkeep, running costs and expected damages liability. Screen carriers for available capacity and deadline feasibility. Choose the lowest feasible outside quote; for equal outside quotes choose the lowest stable carrier ID. Compare that quote with direct hire for the same service; direct hire wins on equal cost. With no profitable feasible quote, there is no outside offer.

## 4. Company tax and headquarters relocation

Trading companies and carriers pay company tax in place of their annual merchant income tax. The full payment goes to the national treasury for the relevant headquarters (HQ) jurisdiction. Its noble share is zero. Exclude the same operations from the annual collector.

For each jurisdiction and rate period, accrue company revenue from goods sold on own account, freight earned or agency fees earned. Deduct actual cost of goods sold and eligible operating expenses once. A carrier's client cargo and an agent's client sales proceeds belong to their respective clients. Escrow receipts, transfers of the company's own cash, tax prepayments and tax refunds are balance movements. Imputed opportunity cost enters neither the ledger nor taxable profit.

Save a national rate table keyed by specialty and principal good, with each announcement turn, effective turn and rate. Apply the published rate from its effective turn without retroactivity. Split the quarter at each effective rate change or HQ jurisdiction change. Within each resulting period net its profits and losses, then apply its rate to max(0, period profit). Sum these assessments by treasury. A loss offsets profit only inside the same period. No loss carries into another quarter.

Prepay each week on that week's positive profit at the applicable rate. Close the quarter after its final week's accrual and credit each actual prepayment once. Unpaid tax remains a company liability matched by the treasury's receivable. An overpayment creates an equal company receivable and treasury payable until cash is refunded. Keep both balances with the original treasury after a move. A later refund is excluded from the new nation's taxable income. National cost-relief policy may cap relief at tax due or pay the excess. Track each deduction, credit and payment once.

At the end of each turn’s finance phase collect weekly prepayment; on the quarter’s last turn settle the balance in that same phase after the final prepayment. Round tax amounts down to whole coins; retain fractional expense bases through assessment. On the first turn lock the previous quarter’s highest goods-sales revenue item (carriers use freight revenue by good); on assignment or conversion use the good with the highest inventory value at that time. Deduct moving costs on the turn incurred in that turn’s jurisdiction. The original treasury pays refunds in its currency; the company bears any conversion using the rate on the cash receipt turn.

Capitalize the purchase price and deduct it evenly from the purchase turn, with zero residual value. For a purchased tier s steps above PACK and annual one-step wear probability p > 0, set the accounting life once at purchase to ceil(52 × s / p) weeks, using the configured wear rate. CART has one step and WAGON two. This is the expected time to PACK expressed in weeks, independent of subsequent random draws and without additional wear deductions. PACK has no purchasable vehicle good. At p = 0 the wear model gives unlimited life: no periodic wear-based deduction. Keep exact cumulative depreciation; purchase price = depreciation deducted + remaining book value at every close.

### Headquarters relocation and recovery

Once a quarter, compare the next year's expected tax saving against moving costs and lost operating profit, using only rates and effective turns already announced on the decision turn. HQ cash and HQ stock must travel. Apply a company-size-dependent weekly value cap only to company-owned assets actually moved with HQ. Retained regional warehouse stock stays available for sale. Client cargo is excluded from the cap and must reach its original contracted destination.

One company-owned merchant-group row represents one vehicle and one unit of moving capacity. Commit the actual rows, personnel and funds used. Only their capacity leaves customer service. A fixed moving cost and a minimum duration in whole weekly turns apply. The company pays for any additional outsourcing and remains liable for existing deadlines and breaches.

Record one completion turn after the minimum duration and delivery of all required HQ cash and stock. Use it as the jurisdiction boundary: accruals before it belong to the old nation and accruals on it and later to the new nation. Post pre-existing tax or refund balances to the old treasury even when settled later. Cancelling before completion keeps the original jurisdiction. Bring moved assets back under the same weekly cap, keep already incurred costs as sunk, and release each assigned row only when its own return trip ends.

HQ assets comprise all company cash, including balances of its merchant-group rows, and company-owned lots at the HQ node. Count each balance once. In-transit cargo and lots at other nodes remain regional. Value goods in the continent’s unit of account at HQ market prices on the decision turn. Process completion at turn start after arrival and the minimum duration, before any trading or accrual; the entire completion turn belongs to the new country. Moving cash is unavailable for purchases. Remaining rows may trade only with cash still at source or already arrived.

**Proposed settings — user approval required.** Fixed moving cost: 10 origin-continent accounting units; minimum duration: 2 weekly turns. By number of company-owned vehicle rows on the decision turn, weekly value caps: 1–3 rows = 50, 4–9 = 100, 10 or more = 200 origin-continent units. These starting hypotheses impose an entry cost of one fifth of the smallest weekly cap, require a second turn even for a light move and let larger fleets move more value. For 200 units of movable assets the cap alone requires 4/2/1 weeks; the minimum makes that at least 4/2/2 before travel constraints. Balance is uncalibrated. Keep all four settings configurable.

## 5. Delivery sequence and reconciliation

Paths below are relative to `engine/fes-sim/`. Named new files and red tests are proposed additions. Begin each step with the stated failing behavioral test. Use actual quantities, title and custody at each event, named payer/payee and balances by currency. Never net different currencies to hide a difference. Golden hashes are excluded. No interim profit formula in steps 1–3.

**1 · Accounts, group kinds and contract state.** Edit `src/agents/groups.rs`, `src/stats/account.rs`, `src/agents/module.rs`; add `src/agents/intermediation.rs` for versioned contract/custody state. Red first: construct a shipper, agent and carrier directly; reload two lots of the same good with different owners and a funded escrow. Done: sum of custody locations per titled lot equals owned units before and after reload; shipper cash decrease equals escrow increase, by currency. Older saves open with no invented contracts or balances.

Persist replacement-period weeks, weekly late-penalty share, original deadline price/currency, replacement lot ownership and accrued/settled penalties; agency excluded weeks and quantities withdrawn; acquisition cost, book value, remaining life and fractional depreciation; and tax regime per merchant row and quarter. Red first: round-trip these fields with a partially settled replacement. Require identical quantities, ownership, balances and open obligations after reload.

**2 · Carriage and sales agency.** Edit `src/agents/intermediation.rs`, `src/agents/merchants/flow_job.rs`, `src/agents/merchants/job_trip.rs`, `src/agents/merchants/bankrupt.rs`, `src/commands/trade/consignment.rs`. Red first: run the raid waiver and agency expiry cases below; bankrupt the custodian before delivery; save and resume in both detail modes. Done: dispatched + replacement = delivered + documented loss + still held/returned; initial freight escrow = carrier receipts + shipper refunds + outstanding escrow. Buyer outflow = consignor gross receipts; agent receipts = consignor fee outflow; penalty travels in the opposite direction. Match each titled lot and currency separately.

Red first: replace under carrier fault and raid; let the replacement window expire with no goods, check cash damages and capped late penalty; withdraw a quarter of an agency lot early. Save the deadline price, purchase/delivery title events, replacement-expiry turn, excluded-week count and withdrawal history. Reconcile extra freight separately from original escrow: shipper extra payment = carrier extra receipt; carrier damages and penalty paid = shipper receipts in the respective currencies; entrusted = sold + withdrawn + spoiled + still held.

**3 · Tax ledger.** Edit `src/agents/income_tax.rs`, `src/agents/nobles.rs`, `src/agents/policy.rs`, `src/agents/policy_system.rs`, `src/stats/account.rs`. Red first: two rates in one quarter, weekly prepayments and an unpaid refund across a save; rerun settlement for the same period. Done per company, treasury and currency: assessed tax − relief − actual prepayments = net payable (negative = receivable); cash paid/returned on either side matches exactly once; closing liability = opening liability + accrued − settled. Noble receipts and duplicate yearly company tax both equal zero.

Include `src/agents/merchant_vehicles.rs`. Red first: depreciate across a mid-quarter rate change and reload at the boundary; convert a row on the first turn of Q3 and close its ordinary-income window. Save accrual by regime and rate period, locked principal good, cost basis and remaining life, prepayments and outstanding tax/refund by treasury/currency. Purchase price = cumulative depreciation deducted + book value, and each row-turn belongs to exactly one tax regime.

**4 · One shared forecast, wholesale bid and quarterly choices.** Add `src/agents/expected_profit.rs`; edit `src/economy/markets.rs`, `src/commands/trade/resale.rs`, `src/agents/bank_seizure.rs` and the merchant decision path. Red first: with a mixed-funded purchase, a lower bid is profitable but one more coin is not; reject it and compare the journals; test an equal-cost hiring quote. Done: own funds + new borrowing = financed purchase price; opportunity cost on own funds only changes the forecast, with zero ledger and taxable-profit delta. On acceptance buyer outflow = seller inflow and acquired units = released units; on refusal both are zero. Hiring, role choice and later opening/relocation use the same forecast.

Red first: two deadline-feasible carriers quote the same freight, one cheaper carrier misses the deadline, and direct hire matches the feasible quote. Direct hire wins; if direct hire costs more, the lowest stable ID among the feasible ties wins. Exercise ordinary→company and company→ordinary at quarter start through the shared function. Save the adopted role, selected carrier and quote on signing, effective quarter and surviving contract IDs. Accepted freight is profitable and one coin less is not; entry/exit leaves each signed obligation intact.

**5 · Opening before prehistory.** Edit `src/builder.rs`, `src/agents/seeding.rs`, `src/agents/groups.rs`, `tests/prehistory.rs`. Red first: observe the actors before the first prehistory week and through its first quarter close, then test zero prehistory. Done at reassignment: post − pre = 0 for each currency, vehicle count, physical lot quantity and matched debt/claim. Ownership succeeds to the designated organization without a sale or a mint. In prehistory, taxes paid equal treasury receipts and quarterly decisions execute when due.

Save the opening row-to-company assignment, initial principal good, first effective tax quarter and title/account succession. Load before the first prehistory finance phase and verify that seeding does not run twice or duplicate a row’s cash.

**6 · Relocation, cancellation and recovery.** Add `src/agents/relocation.rs`; edit `src/agents/groups.rs`, `src/agents/merchants/system.rs`, `src/agents/income_tax.rs` and the versioned state from step 1. Red first: ten rows, three moving, cancel in week three, save in transit, return on distinct turns; separately complete a move with an old-country refund outstanding. Done each turn: trading + assigned away/returning = total rows; cumulative restored = rows whose return finished. Opening own assets = assets at source + in transit + at destination + documented outflows, by good/currency. Shipper cargo keeps its owner and destination; refund cash equals the old treasury payment, and the new tax base increases by zero.

Persist decision-turn valuation, per-row cargo/cash manifests, source/transit/destination cash by currency, completion turn and each return turn. Red first: attempt a purchase funded solely by cash in transit; require zero settlement. For the isolated move per currency: opening company cash = cash at source + in transit + at destination + recorded spending. With concurrent trade add named outside receipts to the left. Test a weekly-cap boundary, minimum duration and start-of-turn jurisdiction transition.

## 6. Worked reconciliation cases

**Tax.** No relief or other earnings in this fixture. The two period charges are max(0, −100) × 20% = 0 and 300 × 30% = 90. Balance due is 90 − actual weekly prepayments P. Weekly profits are not supplied, so P cannot be inferred from period totals.

**Carriage.** Dispatch 100, lose 20 to a raid, deliver 80. The allowance of 2 leaves 18 units of replacement duty before waiver. The allowance does not increase the 80 delivered. On waiver, 50 × 80 / 100 = 40 to the carrier; 50 − 40 = 10 back to the shipper. Escrow closes at zero.

**Agency.** Ten weeks, floor price 10, minimum sales 700, three excluded weeks, sales of 40 × 12 = 480, agreed penalty 20%, no waiver. Adjusted minimum = 700 × 7/10 = 490. With no withdrawal the expiry penalty is (490 − 480) × 20% = 2. In the early-withdrawal variant (one quarter of the original quantity), the minimum is 490 × 3/4 = 367.5; 480 exceeds it, so the expiry penalty is zero. These are test terms, not default contract values.

**Relocation.** Cancel in week 3 with 3 of 10 rows away. While none has returned, 10 − 3 = 7 serve customers. After k rows finish their own return, active = 7 + k, committed = 3 − k. With separate arrivals, active counts are 7, 8, 9, 10. No calendar return date can be inferred from the cancellation week alone.

**Carrier fault.** 100 signed, 90 delivered, 2 allowed: 8 units due. No purchase within four weeks; deadline-turn destination price 12 gives 8 × 12 = 96 destination coins. For this test only, set freight 50 in that same currency and weekly penalty 5%: min(50, 4 × 50 × 5%) = 10, total carrier-to-shipper cash = 106. The freight and penalty share are fixture values, not defaults.

**Raid, replacement accepted.** Of 100 units, 20 are lost and 2 allowed. The carrier buys 18 at 9 on the shipper’s account. The shipper takes title at purchase, pays 162 for the goods and 50 × 18/100 = 9 extra freight; the two additional payments total 171. No double counting of the originally escrowed 50.

**Depreciation.** Test an acquisition on the first turn of the year costing 120 with an accounting life of 3 years (test input, not a fleet default). Over 156 weeks the exact weekly expense is 120/156 = 10/13. After 13 weeks the cumulative expense is 10 and book value is 110, with 143 weeks left. Flooring the expense weekly would erase all deductions; round only the tax amount.

**Entry.** Convert on the first turn of Q3 and retain the role through Q4. Of four quarters, two (Q1–Q2) contribute to annual merchant income tax and two (Q3–Q4) to company tax. Close the old cash-change measurement at the boundary; the full-year cash change must not pull Q3–Q4 into annual tax. Prior liabilities and existing contracts survive.

## 7. Verified baseline references

Paths here are relative to `engine/fes-sim/src/` at `ba1ca20`. Income tax: `agents/income_tax.rs:129,211,225` (annual timing, cash change, cash cap); `agents/nobles.rs:150` (allocation). Policy state is at `agents/policy.rs:22`; the annual step is in `agents/policy_system.rs:106`. Deposit interest at `agents/bank_system.rs:162` is on player deposits; company access must be established before treating a deposit as a feasible alternative.

Five group kinds and the one-node company cash field: `agents/groups.rs:14,22`. Own-account buying and selling: `agents/merchants/job_search.rs:346`, `agents/merchants/job_sales.rs:12`. Current bid: `economy/markets.rs:62` (implementation at 64–65). Procurement flight: `agents/requests/flights.rs:13` holds destination and purchaser data but lacks a liable carrier, deadline, shortfall and cause. Aggregate expected loss: `agents/merchants/flow_job.rs:394`; detailed raid roll: `agents/merchants/job_trip.rs:207`, loss quantity at 230. Estate residual sale is conditional on dealer funding and capacity in `agents/merchants/bankrupt.rs:183`.

Vehicle tiers and purchasable goods: `agents/merchant_vehicles.rs:22–34`. The annual check skips turn zero at lines 56–60; lines 74–84 restrict it to automated rows above PACK and reduce the tier by exactly one on a successful configured wear roll. Lines 85–96 handle ordering separately. This supports an expected accounting life rather than guaranteed retirement on a fixed turn. Existing insurance enters the detailed encounter at `agents/merchants/job_trip.rs:207`.
