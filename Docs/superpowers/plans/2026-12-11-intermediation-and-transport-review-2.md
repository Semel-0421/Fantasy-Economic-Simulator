# Plan 3 — second Planner review and revision request

Reviewed: both plan files at cc656b0 (parent 58cd977). The eight decisions, the six-step sequence, the Korean and English match and the six added code references are confirmed. No tests were run.

Verdict: **step 1 may start. Steps 2 to 6 start after the decisions below are written into both plan files.** Do not change code in this task. Paths are under `engine/fes-sim/src/` at ba1ca20.

Correction to the first review: deposit interest at `agents/bank_system.rs:162` applies to player deposits only, as the revised plan says.

## 1. User decisions (2026-12-11, second round)

These replace the pending notes Q1 to Q4 and fill two gaps found in this review.

1. **Replacement and damages (Q1).** The carrier always buys and carries the replacement goods.
   - Carrier's fault: the carrier pays for the goods, no extra freight is due, and title passes to the shipper on delivery.
   - Raid: the shipper pays the price of the goods and extra freight in proportion to the replaced quantity; title passes to the shipper at purchase.
   - Each contract states a replacement period in weeks after the original deadline. If the goods cannot be bought within it, the carrier pays cash for its own fault: the shortfall times the destination market price on the original deadline turn, in the destination's currency. For a raid the obligation ends with freight paid pro rata for the quantity delivered.
   - Late penalty: an agreed share of the freight for each week late, capped at the freight, paid by the carrier to the shipper. It stops when replacement is delivered or cash damages are paid.
2. **Agency custody (Q2).** The consignor bears spoilage; the agent bears storage fees. The consignor may withdraw before expiry, and the agent's minimum obligations fall by the share of the quantity withdrawn. Excluded weeks reduce the minimum total sales value pro rata: minimum × excluded weeks ÷ contract weeks. The test contract is ten weeks, penalty share 20%, no waiver.
3. **Tax details (Q3).**
   - Weekly prepayment is collected at the end of each turn's finance phase; the quarter balance in the same phase of the quarter's last turn.
   - The principal good is the good with the highest sales revenue of the previous quarter (for a carrier, the highest freight revenue), fixed on the first turn of the quarter. A newly assigned or newly converted company uses the good with the highest stock value at assignment.
   - Tax amounts round down to whole coins.
   - **Vehicles are depreciated**, not expensed: the purchase price is deducted in equal parts over the vehicle's life. Use the existing yearly wear steps of `agents/merchant_vehicles.rs` as the basis of that life, and list the book value and remaining life as saved fields.
   - Moving costs are deducted on the turn they are incurred, in the jurisdiction of that turn.
   - A refund is paid in the original treasury's currency. The company bears any exchange, at the rate of the turn it receives the cash.
4. **Headquarters assets (Q4).** Headquarters assets are **all company cash, including the cash held by its merchant-group rows**, and company-owned lots at the headquarters node. Cargo in transit and lots at other nodes stay regional. Value goods at the headquarters market price on the decision turn, in the continent's unit of account. Completion is processed at the start of a turn, so that turn's whole result belongs to the new nation. The fixed cost, minimum turns, size bands and weekly caps are config values: propose initial values in the plan, marked for the user's approval.
   - Consequence to state: cash in transit cannot pay for purchases. During a move the remaining rows trade only with cash not yet sent or already arrived.
5. **Freight quote and choice of carrier (new).** A carrier quotes the lowest freight that leaves a positive result in the shared expected-profit function, covering upkeep, running costs and expected liability for damages. The shipper chooses the lowest quote among carriers able to meet the deadline; when that equals the cost of direct hire, it hires directly. State a deterministic tie-break between equal quotes.
6. **Entry and exit after opening (new).** Every quarter an ordinary merchant may become a trading company or carrier, and a company may return to ordinary merchant status, by the same shared function. The tax regime changes at the quarter boundary: company tax and the yearly income tax never both cover the same period. Existing contracts stay binding.

## 2. One more rule to add

- The raid roll already takes an insurance flag (`agents/merchants/job_trip.rs:207`). Insurance is outside Plan 3, so state that the existing insurance does not apply to cargo held for a shipper.

## 3. Changes to the sequence and checks

- Step 1: add the saved fields for replacement period, late-penalty share, vehicle book value and remaining life, and the tax regime of each merchant row by quarter.
- Step 2: add red tests for replacement in both fault cases, cash damages after the replacement period, and early withdrawal by a consignor.
- Step 3: add red tests for depreciation across a rate change and for a row that changes tax regime at a quarter boundary. Identity: purchase price = depreciation deducted + remaining book value.
- Step 4: add the freight quote and the quarterly entry and exit decision; red test for equal quote and direct-hire cost.
- Step 6: identity for cash: company cash at start = cash at source + in transit + at destination + recorded spending, by currency; cash in transit funds no purchase.

## 4. Done when

Q1 to Q4 no longer appear as pending, the Korean and English obligations match line for line, and these cases reconcile from the text alone:

- Carrier's fault: 100 units, allowance 2, 90 delivered, replacement period 4 weeks, goods unavailable, destination price 12 on the deadline turn: cash damages for 8 units = 96, plus the late penalty for 4 weeks at the agreed share.
- Raid, replacement accepted: 20 lost, 18 replaced at price 9: the shipper pays 162 for the goods and extra freight of 50 × 18 ÷ 100 = 9.
- Agency: ten weeks, minimum 700, three weeks excluded, sales 480, penalty share 20%: adjusted minimum 490, penalty 2. Then the consignor withdraws a quarter of the quantity before expiry: state the reduced minimum.
- Depreciation: a vehicle of price 120 and a life of 3 years bought on the first turn of a year: state the weekly deduction and the book value after one quarter.
- Entry: a merchant converts on the first turn of the third quarter: the yearly tax covers quarters 1 and 2 only, and company tax starts in quarter 3.
