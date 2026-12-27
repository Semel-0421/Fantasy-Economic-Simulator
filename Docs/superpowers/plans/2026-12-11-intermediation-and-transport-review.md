# Plan 3 — Planner review and revision request

Reviewed: `2026-12-11-intermediation-and-transport.md` and `.ko.md` at 266295c (parent ba1ca20). Verdict: **revise, then re-review**. Source was read at ba1ca20; no tests were run. Paths below are under `engine/fes-sim/src/`.

Revise both plan files so that they carry the same obligations and exceptions. Do not change code in this task.

## 1. User decisions (2026-12-11) to write into the plan

1. **Company tax replaces the yearly income tax** for trading companies and carriers, and all of it goes to the national treasury (no noble share). Today merchant groups pay `tax_company` yearly on their change in cash (`agents/income_tax.rs:211`), unpaid tax is dropped (`:225`), and tax is split with noble houses (`agents/nobles.rs:150`).
2. **Tax by rate period.** Within a quarter, each period between rate changes is taxed on its own profit at its own rate; a period's negative result counts as zero. Companies prepay weekly on that week's profit; the quarter close settles, and overpayment is refunded. No carry-over of losses between quarters.
3. **Fault.** Only an encounter (raid) is force majeure. Spoilage and lateness are the carrier's fault. Each carriage contract states a wastage allowance; loss within it is not a shortfall.
4. **Freight.** The shipper puts the freight in escrow at signing. After force majeure, the shipper may waive replacement: the carrier is then paid pro rata for the quantity delivered, the rest of the escrow returns to the shipper and the contract ends.
5. **Sales agency.** The buyer pays the consignor directly; the consignor pays the agent's fee at each sale. At expiry the agent pays a penalty equal to an agreed share of the shortfall against the minimum total sales value. Weeks in which the market price was below the unit price floor are excluded from the obligation.
6. **Wholesale bid.** The wholesaler may lower its bid to the highest price that leaves a positive expected net profit; sellers may refuse. Today the bid is fixed at retail minus one coin (`economy/markets.rs:62`).
7. **Relocation unit.** One merchant-group row (one vehicle) owned by the company is the unit of capacity. Headquarters cash and headquarters stock must be moved; a minimum duration and a fixed moving cost apply.
8. **Opening and guilds.** Roles are assigned before the prehistory starts, so quarterly decisions and tax run during it. The guild split and insurance are out of Plan 3; say so.

## 2. Rules still missing from the plan

- **Bankruptcy.** Cargo held for a shipper and goods held for a consignor are returned to their owners and are never sold as the bankrupt's estate (the Plan 2 estate path sells a bankrupt merchant's residual cargo to the wholesaler). Unperformed obligations and escrow balances become claims.
- **Financing cost and opportunity cost.** Financing cost is only the interest on borrowing caused by this purchase. Opportunity cost applies only to the part paid from own funds. Name the alternatives: repaying debt, deposit interest (`agents/bank_system.rs:162`), bonds and the next-best good. The deducted tax is luxury tax only (the English text says "tax"). Opportunity cost never enters the ledger or taxable profit; add a check for this.
- **Replacement delivery.** Who buys the replacement goods, when title passes to the shipper, whether extra freight is due, and a cash remedy when the goods cannot be bought. State the amount due for a missed deadline.
- **Agency custody.** Who bears spoilage and storage fees while the agent holds the goods, and whether the consignor may withdraw before expiry.
- **Tax details.** Payment date; unpaid tax stays a liability; which costs are operating expenses (vehicle purchase, moving cost and where it is deducted); when the principal good is fixed for a quarter; that a refund received after relocation is not taxed by the new nation; the refund's currency across continents. A turn is one week, so define "completion day" by turn.
- **Tax policy state.** A per-nation rate table with announcement and effective turns. `agents/policy.rs:22` has yearly steps only.
- **Saved contract state.** List the fields: parties, lot, deadline, delivered quantity, shortfall, cause, allowance, escrow, replacement status. `agents/requests/flights.rs:13` has no carrier, deadline, shortfall or cause. Name the liable carrier in aggregate regions, where loss is a fixed expected share (`agents/merchants/flow_job.rs:394`) and in detailed regions a chance event (`agents/merchants/job_trip.rs:230`).
- **Relocation.** Group cash is one balance at one node (`agents/groups.rs:22`); define which balances are at headquarters. On cancellation a unit is released when its own return trip ends.
- **Boundary with existing features.** Own-account trade already exists (`agents/merchants/job_search.rs:346`, `job_sales.rs:12`); Plan 3 adds the two group kinds (`agents/groups.rs:14` has five kinds), not the trade. State how ordinary consignment, supply contracts and funded procurement differ from the new agency and carriage contracts.

## 3. Text differences to remove

- The scope sentence exists only in English.
- Agency terms: Korean "states", English "can include". The fee basis (actual sales) is only in Korean.
- The cost items of direct hire are only in Korean.
- "No retroactivity" and the exclusion of regional stock and client cargo from the moving cap are explicit only in English.

## 4. Delivery sequence

The proposed step 1 needs after-tax expected profit, which steps 2 to 4 produce. Use this order, with one shared after-tax expected-profit function and no temporary formula:

1. Accounts, group kinds and contract tables. Tests construct the actors directly.
2. Carriage and sales agency.
3. Tax ledger: rate periods, weekly prepayment, refund.
4. The shared after-tax expected-profit function, the wholesale forecast and quarterly operating choices.
5. Opening assignment before the prehistory.
6. Relocation, cancellation and recovery.

Each step names its files, its failing test first, and a reconciliation identity as done-criterion (quantity moved, owner at each time, payer and payee, by currency). Golden hashes are not a criterion.

## 5. Done when

Both plan files contain sections 1 to 4, the worked cases below reconcile from the text alone, and the Korean and English obligations match line for line.

- Rate 20% to 30% from week 6; weeks 1 to 5 lose 100, weeks 6 to 9 earn 300: tax 90, less prepayments.
- 100 units, freight 50, wastage allowance 2, raid loses 20, shipper waives replacement: carrier receives 40, shipper gets 10 back.
- Agency: floor 10, minimum sales value 700, 40 units sold at 12, three weeks below the floor excluded: state the penalty.
- Ten merchant-group rows, three assigned to moving, cancelled in week 3: seven serve customers until each of the three returns.
