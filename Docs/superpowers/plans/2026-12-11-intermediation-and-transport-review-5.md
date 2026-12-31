# Plan 3 "Intermediation and transport": fifth revision request

Target: `2026-12-11-intermediation-and-transport.md` and `.ko.md` (commit `9e40824`).
Scope: edit the two plan files only. Do not change code, config or other documents.
Code baseline: `ba1ca20`. Read source with `git show ba1ca20:<path>`.

The fourth revision passed with conditions. Since then the 14 steps were checked against the baseline source twice, giving 102 findings (none refuted in adversarial verification), and the user made 41 decisions. This request asks you to write those decisions and corrections into the plan. Line numbers refer to the plan at `9e40824`.

## 1. Settled decisions

The user settled everything below. Write each one into the plan as a rule, not as a proposal.

### 1.1 Rows, direct hire, weekly wage, dismissal

1. A dismissed row returns to its pre-hire independent group. If there is none, it goes to the private enterprise of its home node; if there is none, to a new private enterprise with zero cash. The existing `private_enterprise_at` (`agents/groups.rs:248`) seeds the configured start cash, so it cannot be reused as is.
2. The "available rows" of R1 at opening are the rows the facility group already owns. Hire and dismissal inside the same owner group change only the hired flag: no net asset value, no severance. Record the pre-hire group as "none" in that case. Section 3 asks for a proposal for the case where the return target of decision 1 is the employer itself.
3. The weekly wage is paid in the currency of the row's home node to the households of that node. The company bears the exchange. A shortfall is stored as a payable and paid first the next week.
4. The wage is paid in addition to the existing upkeep. Upkeep stays a payment by the row at its current node. The existing wage levy on cash above start capital (`agents/labor_market.rs:63-117`) does not apply to rows that receive the wage.
5. Rows of trading companies and carriers receive the same weekly wage as directly hired rows. The owning group pays it. The carrier quote (line 81) and the aggregate cost formula include this labour cost.
6. When the wage stays unpaid for more than a configured number of weeks, the row is dismissed by force. The unpaid wage remains a claim of the households and follows the order in 1.7. The number of weeks is measured and then approved.
7. When the receiving group cannot pay the net asset value, the dismissal is not "free"; it is severance. The company removes the row's assets from its books and records that amount as severance. Amount = cash at face + stock at acquisition cost + vehicle tax book value − debt. If it is negative, severance is 0 and the dismissal is deferred, except that the forced dismissal of decision 6 overrides the deferral. Remove the terms "free dismissal" and "disposal loss" from the plan.
8. The price of a paid transfer and the "cannot pay" test use the market net asset value (line 31). The amount removed from the books uses the book amount of decision 7. State the two uses in one sentence.
9. Company member rows and directly hired rows all leave their association. Skip these rows in the yearly join draw (`agents/merchant_membership.rs:64-72`) and in fee and support processing. A dismissed or exited row is eligible for the draw again.

### 1.2 Formation and moves between groups

10. After opening, a new company forms in two ways.
    - Self buy-out: the price is the net assets without cash (vehicle + stock − debt, floor 0). The row keeps the cash for its first operating cycle. Any part it cannot pay becomes a spin-off receivable.
    - Spin-off: the owner group releases the row into a new company and holds a receivable equal to the net asset value.
11. The spin-off receivable is a new saved claim. It bears no interest and is repaid each quarter up to the after-tax profit. It ranks after wages and the claims in 1.7. It is written off once when the new company has no row left. Principal paid or received is a balance movement on both sides, not profit.
12. The two new group kinds are excluded from the automatic bond offer (`agents/bond_desk.rs:40-49`). They pay the yearly lobby fee (`agents/policy_system.rs:308-328`). The lobby fee is not deductible.

### 1.3 Carriage contracts

13. In both modes the carrier really pays the detailed-mode cost formula (route fee + travel weeks × upkeep, plus the wage of decision 5).
14. Tolls on shipper-owned cargo are paid by the shipper. Remove the shipper's share of tolls from the carrier quote and from route profit.
15. Replacement after a raid happens only when the destination price exceeds the replacement purchase price plus the extra freight. It is bought at the cheapest market reachable within the deadline. If the replacement is raided again, that quantity is closed as waived.
16. A third-party carrier row also needs the licence to carry licensed goods. Check the licence on the actual carrying row at each dispatch.
17. Every money term of a contract (freight, escrow, penalty, minimum unit price, minimum revenue, commission base) is denominated and deposited in the currency of the principal (shipper or consignor). The receiving side converts at that turn's rate and pays the exchange fee.

### 1.4 Sales agency

18. The agent carries the consignor's goods on its own vehicle and sells them under the consignor's title. The commission is one share of revenue; transport cost and the penalty for missing the minimum revenue are the agent's risk.
19. The agent chooses the market but names the destination and the expected arrival week in its offer, and both are stored in the contract. They cannot change after signing.
20. Tolls on agency cargo are paid by the agent. Decision 14 applies only to carriage contracts with freight.
21. A raid loss of agency cargo is the consignor's loss, recorded at cost. The minimum volume and minimum revenue are reduced once by the loss share, in the same way as an early recall. The replacement rule of decision 15 does not apply to agency.

### 1.5 Supply contracts

22. Agreed price: the price from the existing formula is the destination-delivered price (supplier carries). If the buyer carries, it is `max(source price + 1, P − floor(buyer's total quote ÷ weekly quantity))`. The side with the cheaper carriage carries (tie: seller). If that side's expected net profit is not positive, try the other side; if neither, do not sign. The unit price is fixed from the quotes of the signing turn, and later freight differences are the carrying side's gain or loss.
23. The carrying side owns the goods in transit and is the shipper. Store the delivery term in the contract.
24. Carriage is contracted per dispatch and the freight is escrowed then. If there is no carrier that week, the undispatched quantity rolls over to the next week and the carrying side is at fault.
25. Under the supplier-carried term, a quantity lost to a raid remains the supplier's obligation. The replacement rule of decision 15 does not apply to supply-contract dispatches; add the lost quantity to the undelivered quantity once and send it again with the ordinary weekly dispatch.
26. An obligation that remains at expiry is extinguished as today, with a breach event and the refund of the advance.
27. A trading company is a party as its group account and its rows carry. An ordinary merchant row stays a party as a row. Directly hired rows and carrier rows cannot be parties.
28. A merchant-row party may carry with its own vehicle; that row's capacity is then tied to the contract.
29. Active supply contracts in old saves are terminated on load. Refund the remaining advance and leave any amount that cannot be paid as a claim, as `return_advance` (`agents/contract_system.rs:176`) does. Publish no breach event.

### 1.6 Other currencies

30. Remote consignment, sales agency and supply delivery may place owner-titled lots in a market of another currency area. Each sale is converted at that turn's rate through the existing international-reserve path, and the owner pays the fee.
31. The international-reserve cap stays. Only the quantity that can be converted is sold; the rest stays unsold that week.
32. A head office may move to another currency area. Group cash is fully converted on the completion turn and the company pays the fee.
33. On a head-office move the company chooses for each row whether its home stays or moves.

### 1.7 Bankruptcy

34. Claims of shippers and consignors: settle the escrow by the delivered share, then pay from row cash, then from group cash, then write off the rest once. Recapitalisation happens only after that.

### 1.8 Company tax

35. The rate starts at the existing global rate (`tax.company`) for every nation and good. Drop the "cost-relief policy" from this plan.
36. The yearly policy review changes the rate. Keep one step per nation; state enterprises push it up and trading companies and carriers push it down, weighted by their existing influence. A change is announced and takes effect on the first turn of the next quarter. The step size is measured and then approved.
37. Deductible: tolls, fees, escort, insurance premium, upkeep, wages, interest, storage, exchange fees. Stolen cargo is deducted at cost and stolen cash at face. Insurance payouts are income. The lobby fee is not deductible.
38. Purchases in Plan 3 are cash only. Keep the borrowing and interest terms in the formula and assert that they are zero at the baseline.
39. A facility enterprise that directly hires rows also moves to the quarterly company tax.
40. Severance is deducted from the paying side's company tax. A receiver under company tax includes it in the taxable profit of the week it is received. For a receiver under the yearly tax, tax the full amount once on the dismissal turn and reset the row's start-of-year cash to its cash on that turn. The tax is capped by the row's cash and the unpaid part stays as tax owed.

### 1.9 Remote sale

41. The quarterly decision of step 10 acts on the facility's consigned lots that remain on the local market at the quarter turn. The shipper, the freight payer and the payee of the proceeds are all the facility account.

## 2. Corrections that need no decision

### 2.1 Step 1: saved state and accounts

- Define the start-cash lookup for the new group kinds. `group_start_cash` is an array of length 4 indexed directly by kind (`agents/bond_desk.rs:45`, `agents/credit_system.rs:315`, `agents/asset_markets.rs:524`). Add the three call sites and the config file to the file list.
- State where the new state is saved. Registering a new section makes old saves fail with `MissingSection` (`world/mod.rs:214-234`). `native_table!` accepts one added column and the contract table has used it (`agents/contracts.rs:6-18`).
- Contract IDs come from a saved monotonic counter. Contract rows are removed by swap-remove (`agents/contract_system.rs:183`), so the row number is not an ID. Journal validation must accept IDs of contracts closed within the open quarter.
- The escrow account needs a group attribution (`stats/aggregate.rs:314-342`) and, if it is settled inside the detailed job, a slot in `agents/merchants/state.rs:100-110`.
- Give cargo lots an owner. Define an owner-specific take, and make the existing take return only lots owned by the holder itself. Loan collateral and seizure (`agents/bank_npc.rs:183-230`, `:369`), inventory attribution (`stats/inventory.rs:148-156`) and `cargo_value` (`agents/balance_sheet.rs:31-42`) move to the lot owner. Add to the failing test: "when the carrier is overdue, shipper lots count 0 as collateral and 0 are seized".
- `AgentTable.group` is the single source of membership. Do not store "member IDs" a second time; derive them. State where the per-row employment relation and the pre-hire group are stored.
- A row changes group only before the first posting of the first turn of a quarter, because quarterly statistics attribute by the group at fold time (`stats/aggregate.rs:339`). Apply this to hire, dismissal, severance and conversion, and fix it with a test.
- Split the transfer kinds. Tolls and company tax share `Tax`; lobby fee, route fee and escort share `Fee`; upkeep, the wage levy and the weekly wage share `Wage`; stolen cash and collateral seizure share `Seizure`. The deduction test and the step 9 identity need them apart.
- Termination of old contracts: the reader only marks rows as "pending termination"; the refund is made once at the start of delivery processing on the first turn executed after load. Replace line 123 with this rule and test that a second restore adds zero transfers.

### 2.2 Settlement in another currency (new step 1b)

- The household purchase path has no conversion step and asserts that the full proceeds are paid (`economy/pricing/reprice.rs:129-161`, `agents/purses_systems.rs:104-107`). Take a conversion limit per currency pair once before the price pass, and admit lots owned in another currency only within that limit.
- Order of deductions: withhold luxury tax, market commission and unpaid storage in the market currency first, then convert only the remaining net amount. State the posting form and the currency tag (`stats/journal.rs:606-648`, `stats/save.rs:502-519`).
- Change the lot-owner validation (`economy/markets/lots.rs:205-243`), the fill filter (`economy/settlement.rs:91-97`) and `can_pay` (`economy/pricing/consumption.rs:72-74`).
- Record a sale in another currency with `record_goods_in_currency`. Add to the reconciliation: "goods exported at gross value = net amount before conversion + local deductions".
- The shipper's toll payment needs a conversion-and-pay function for any account. `pay_there` is bound to a row (`agents/merchants/job_coins.rs:138-182`). A shortfall is recorded only as the shipper's tax owed and does not block departure.
- Name the international-reserve balances in the per-currency identity (line 185).

### 2.3 Steps 2, 3 and 8: carriage

- A detailed-mode row under contract moves one hop toward the contract destination before any sale or route choice (`agents/merchants/job.rs:269-287`). State whether its own cargo or a second contract bound elsewhere may share the vehicle.
- Premium, the decision to insure, the claim and the price-fall cover use the value of the row's own cargo only. The encounter chance uses the total value (`agents/merchants/job_trip.rs:100-126`, `:165-253`). Add a premium assertion to the failing test.
- Raid loss when several owners have the same good on one vehicle: divide the total loss of that good in proportion to units, give remainders by largest remainder and then by lowest contract ID. Add a worked case to section 6.
- In-transit state in aggregate mode: at dispatch the units leave the source lot and sit on a saved shipment record; arrival turn = dispatch turn + max(1, road turns); the expected loss is applied once at dispatch. Add the call site of arrival processing (`agents/merchants/system.rs:78-96`) to the file list.
- Capacity in aggregate mode: each week subtract, per row, the weight of shipments not yet arrived and of signed contracts not yet dispatched (`agents/merchants/aggregate.rs:62-98`). Add an assertion over two consecutive weeks to the step 3 test.
- Add `agents/merchants/job.rs` and `job_search.rs` to the step 2 file list.

### 2.4 Steps 4 and 5: sales agency and bankruptcy

- Split step 4. Step 4a covers the contract ledger, commission, minimum unit price, penalty and storage payer; the test places the goods on the destination shelf directly. Step 4b covers the agent's loading, destination choice, transport, raid and unloading in both modes. Add the merchant job, cargo and aggregate-path files to 4b.
- Destination candidates: markets reachable within the remaining contract weeks, that have a cell for the good, and where the carrying row meets the licence condition. Value each with the shared forecast of step 7. Make no offer when the best value is 0 or less.
- Agency cargo is unloaded as a consignor-titled lot only on arrival at the contract destination. No sale on the way and no direct sale to a wholesaler. If the shelf has no room, the goods stay on the vehicle and are tried again the next week.
- Excluded weeks count only weeks after arrival in which that market's price is below the minimum unit price. Travel weeks and late weeks are not excluded. Add the signing condition "destination price in the signing week ≥ minimum unit price".
- "Revenue" is the sale amount before luxury tax, market commission and storage. Correct the reconciliation to "buyer payment = consignor receipt + luxury tax + market commission + storage" (`agents/purses_systems.rs:84-93`, `economy/settlement/charges.rs:35-57`).
- Return happens where the goods are. A shelf lot only loses its custodian and becomes ordinary consignment; cargo on a vehicle is unloaded under the consignor's title at the next node reached. Early recall is allowed only for quantity on the shelf. The contract quantity is at most the free capacity of the one named row.
- When the same consignor has an ordinary lot and an agency lot in the same cell, the sales of each contract must be told apart. Fix the implementation point at selection and removal in `LotBook`. While the price is below the minimum unit price, agency lots are excluded from selection and from priced supply.
- Storage under R5: the ledger has one operator per (market, owner) key (`economy/markets/storage.rs:46-63`). To make the agent the payer, state the collection path and the ledger key. Record in the plan that storage and decay rates are 0 in the shipped data, and have the step 4 test use positive settings.
- Remove the player-only `commands/trade/consignment.rs` from the step 4 file list and add `economy/household_cash.rs`, `agents/purses_systems.rs` and `economy/settlement/charges.rs`.
- Split bankruptcy into two events. The custody close runs on the existing insolvency condition alone and does not pass the group-cash gate (`agents/merchants/bankrupt.rs:53`). Recapitalisation is judged afterwards with the gate recomputed. State the row's state when recapitalisation fails.
- Add `agents/bank_npc.rs` to the step 5 file list. Seizure happens before bankruptcy.
- Under lod.mode=2 a row at rest is not stepped, so no bankruptcy from unpaid upkeep occurs (`agents/merchants/job.rs:247-257`). State that the mode 2 test calls the bankruptcy function directly.

### 2.5 Steps 6 and 12: company tax

- Order of paying accounts: group cash first, then member rows in stable row-ID order. Record an internal transfer, then the tax payment. Post the exchange fee of a cross-currency leg separately (`economy/settlement.rs:222`), and leave the part blocked by the reserve cap as tax owed.
- Weekly accrual, advance payment and quarterly settlement run inside `finish_turn`, right after storage accrues (`pipeline.rs:191-203`).
- Spending that was added to lot cost is deducted only as cost at sale. The aggregate path pays freight and tolls and also adds them to lot cost (`agents/merchants/flow_job.rs:410-453`). The cost of units lost on the way is deducted in the week of the loss. Add a lod.mode=2 case to the step 6 failing test.
- Several currencies: measure each row's weekly accrual in its home currency and translate it to the head-office currency at that week's recorded rate before netting. Translate cost from the acquisition currency at the rate of the sale turn. Conversion between a company's own accounts is a balance movement; only the exchange fee is an expense.
- Add bankruptcy disposal to R7. In bankruptcy the vehicle is consigned as a market lot without cost and the grade is reset (`agents/merchants/bankrupt.rs:153-162`). State when the remaining book value is deducted and how the sale proceeds are classified. Add `agents/order_system.rs` (where a vehicle is really acquired and replaced, `:380-424`), `agents/merchants/bankrupt.rs`, `job_trip.rs` and `job_coins.rs` to the step 6 file list.
- Step 12: state when and from which account the yearly tax closed at the entry boundary is collected. Recommended: collect it at once by the baseline rule before the first activity of the boundary turn, and reset the start-of-year cash to the cash of the exit boundary turn on exit.

### 2.6 Steps 7 and 10: shared forecast and remote sale

- The step 7 file list misses the real execution path. NPC sales to wholesalers happen in `offer_at` of `job_coins.rs` and in `job_sales.rs`. The detailed job runs after cash and lots are taken out of the world (`agents/merchants/system.rs:134-175`), so the marginal-unit bid schedule must be computed before the job. Route planning (`job_search.rs`, `job_carry.rs`) reads the same schedule. The aggregate path has no wholesaler sale, so state the scope of mode 2.
- The step 10 decision runs in a separate system of the Finance phase, not in the production output code. "Local" means the output market of that facility. Add an opening-unsold term per facility lot to the identity.
- In line 75 and lines 145–147 replace the borrowing leg with the assertion that it is zero, and remove `bank_seizure.rs`.

### 2.7 Steps 9, 13 and 14: hire, opening, relocation

- When upkeep and wage fall short: the employer first tops up the row's working cash by the upkeep. A shortfall is the employer's payable and does not count toward the row's bankruptcy counter.
- Add `agents/labor_market.rs` and `agents/bank_npc.rs` to the step 9 file list.
- Where the opening assignment runs: once, after pipeline initialisation and before the statement-history initialisation (`builder.rs:173`). It does not run on the load path. The failing test needs an entry point that stops before prehistory and resumes.
- Add "reserve of the new currency ≥ converted value of all company cash" to the completion condition of a head-office move. If it is not met, defer week by week and leave jurisdiction and currency unchanged. Before completion the source, in-transit and destination balances are all counted in the old currency.
- Cash of a row whose home stays is excluded from "head-office cash" and remains working cash in the old currency (correct lines 105 and 111). A row whose home moves is converted on the completion turn. A row with an unpaid NPC loan, a secured bill, reserved order cash or a market lot cannot move its home to another currency area.
- Record the change boundary of the head-office node and of a row's home in the journal, because the quarterly fold takes the currency from the location at fold time (`stats/aggregate.rs:289-305`). Add `stats/journal.rs`, `stats/aggregate.rs`, `stats/save.rs`, `agents/seeding.rs` and `agents/merchants/aggregate.rs` to the step 14 file list.
- Choose how in-transit cash is represented. If it is a dedicated account, it is not spendable and is included in the per-currency balance total.

### 2.8 Step 11: supply contracts

- The seller holds no stock in advance and buys at the source market at delivery (`agents/contract_system.rs:237`). State whether the market purchase at dispatch is kept.
- Expiry only stops new dispatches. The contract row is removed and the advance refunded once, on the turn the in-transit quantity reaches 0. Every route takes at least one turn, so the last week's dispatch always arrives after expiry. Add this case to the failing test.
- Store the carried-over remainder in two counters by fault (not offered by the supplier; not dispatched by the carrying side). The supplier's weekly duty is the weekly quantity plus the supplier's remainder. Expiry events name the party at fault per counter. The baseline fixes the fault of non-delivery on the seller (`:206-213`).
- Weekly dispatchable quantity = undelivered + weekly quantity − in transit. Under the buyer-carried term the obligation falls at dispatch and later losses do not matter.
- Under the supplier-carried term, when the buyer cannot pay on arrival: accept and settle only the funded quantity; consign the rest and later arrivals at the destination under the supplier's title; publish one buyer-fault breach and end the contract.
- State what happens on arrival when the shelf has no room (`:239`).
- Under the buyer-carried term, a quantity the seller offered but that was not dispatched is the buyer's fault. Distinguish the causes of breach: not offered, not collected, not paid.
- Choice of parties: skip directly hired rows and carrier rows in `richest_merchant` (`:697-713`). Replace a trading-company row with its group ID and use group cash for ranking and for the funding test. If the same group is drawn on both sides, move to the next candidate.
- The signing loop counts refusals too (`:167-169`, `:436-441`). Rank candidates by "price gap − lowest unit carriage cost of either side", or do not count refusals.
- An own-vehicle quote is valid only if capacity ≥ weekly quantity × round-trip weeks. State how a trading company picks the carrying row each week.
- Split the delivery posting. The existing `record_shelf_sale` (`economy/settlement.rs:341-360`) records the sale and cost and puts the goods on the shelf in one call. Add `src/economy/settlement.rs` and `tests/systems_finance_c.rs` to the file list.

## 3. Rules you must write as proposals

These are not decided. Mark each in the plan as "proposal, awaiting user approval" with one line of reasoning.

1. Move of facility enterprises to company tax (decision 39): the switch turn and the closing of the yearly window, the tax unit (per facility or summed per group), the treatment of the dividend add-back, and whether an enterprise returns after its hired rows reach 0. Add to the step 13 measurements how much noble income falls because of the switch.
2. Return target of a dismissed row hired at opening (decisions 1 and 2), when the home-node private enterprise is the employer itself.
3. What happens when a good becomes licensed during a carriage contract (decision 16).
4. The criterion for moving a row's home on a head-office move (decision 33), and the change of the households that receive the wage of a row that moves.
5. The debt of a row with negative severance at a forced dismissal (decisions 6 and 7).
6. The saved form of the spin-off receivable and the formula of the quarterly repayment (decision 11).
7. Internal transfers between group cash and row working cash in a supply contract whose party is a trading company (decision 27).

## 4. Step order

Split step 1 into 1a (group kinds, accounts, contract storage, decision 12) and 1b (owner settlement in another currency). Move sales agency and bankruptcy after the freight quote.

New order: 1a, 1b, 2, 3, 6, 7, 8, 4a, 4b, 5, 9, 10, 11, 12, 13, 14.

Each step keeps one failing test, its reconciliation identities and its file list. Where a step depends on another, name that step.

## 5. Lines and cases to rewrite

- Lines overturned by the decisions: 21, 23, 25, 27, 29, 31, 33, 35, 49–55, 61–63, 69–75, 81, 87, 93–97, 105, 111, 123, 139–147, 155, 159–169, 185, 193.
- Section 6: the raid replacement case (decision 15), supply A (the 2 lost units are still owed by the supplier), supply B (state the delivered price, the source price and the total quote, and recompute with the formula of decision 22), direct hire (upkeep + wage), the entry case (decision 10).
- New cases for section 6: severance with the tax on both sides, a self buy-out, a raid split between two owners of the same good, one sale in another currency with deductions, conversion and postings, one agency contract with commission and penalty.

## 6. Done criteria

- Each of the 41 decisions in section 1 can be found at a line of the plan. Each correction in section 2 is in the rule, file list or failing test of its step, whichever fits.
- The seven items of section 3 are marked as proposals and are not mixed with settled rules.
- The terms "free dismissal", "disposal loss" and "cost-relief policy" no longer appear.
- The Korean and English plans have the same heading lines, decision and rule markers and blank-line positions.
- Every case in section 6 is recomputed and correct.
- Only the two plan files change. `git diff --cached --check` passes. Do not push.

## 7. Not approved

Relocation settings, the wage amount, the number of weeks before forced dismissal and the company-tax step size get no numbers. Measure them at the start of their step and obtain the user's approval. Golden hashes are excluded from investigation and from acceptance.
