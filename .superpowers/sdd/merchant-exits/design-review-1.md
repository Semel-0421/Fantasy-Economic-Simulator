VERDICT: REVISE

Part E misses its main targets, and Part B moves value from lenders to owners. The checkout is on another branch, so I read everything from `claude/merchant-exits-design` (b2b26693). Paths are under `engine/fes-sim/src/agents/`. "Plan 12-11": intermediation plan.

## Must fix before approval

**M1. Direct hires cannot use Part E (3.2–3.4).** `merchants/job.rs:426` bars them from `act`, so they never reach `job_search.rs:95`. Plan 12-11 D2: "The company keeps title and sale proceeds."
- With W=100, upkeep 10, limit 3, A grows by about 10 a week, so a useful haulier is dismissed within about 30 weeks.
- *Fix:* limit Part E to trading-company members.

**M2. Carriers gain nothing from 3.7.**
- Contract freight goes to `terms.carrier`, the group (`job_freight/settle.rs:486`, `custody/freight.rs:247`).
- Board requests pay the row, but they need purchase money and a bond. `weigh_requests_with` returns at budget ≤ 0 (`job_requests.rs:96`) and `take_request` refuses cash < bond (`:267`).
- *Fix:* drop 3.7. Top carriers up for requests, and count group freight in their profit.

**M3. Removing the opening sweep leaves employers without coins (3.3).** Opening companies are formed with 0 cash and funded only by that sweep (`seeding/opening.rs:114-129`). If row coins become K, the group cannot top up.
- *Fix:* keep the sweep and book the retained coins as A. Then K starts at 0.

**M4. The employer already withdraws row coins.** `fund_group_cash_from` (`hiring.rs:74`) and the wage-currency helpers take coins from any employed row for payroll, tax and arrears. A and K do not see it.
- *Example:* A=100, K=50, coins 150; payroll takes 120. P becomes −120 and the row has lost K.
- *Fix:* route every group↔row movement through one function. Row→group reduces A first; K may not be taken.

**M5. P is not profit (3.3).** Goods in transit only delay sharing, which is safe. These are not:

| Case (share 50%) | Result |
|---|---|
| Hired with 10 coins and cargo that cost 90; sells for 110 | K=10, P=110−10=100; true profit is 20 |
| Upkeep of 30 left as a group debt; coins 60 above A+K | P=60; true profit is 30 |
| Hired with an open loan | Repayments drain coins, the top-up refills them: the employer pays old creditors |

*Smallest correct form:*
- K at entry = coins + own goods at cost − own debts. Refuse a hire if this is negative.
- A = all group→row coins, plus row operating debts the group pays, less all row→group coins.
- P = coins − A − K − D, where D is the row's open operating debts plus its borrowings since hire.
- If P>0, pay floor(share×P) and add the rest to K. Then return min(A, max(0, coins−W)).

The listed sequences then work, with no double share and A ≥ 0. With K>W the employer shares profit it did not finance; state that this is intended.

**M6. Paid hires contradict K.** Plan 12-11 D4: "price cash at face". The employer buys the row's coins (`lifecycle.rs:776-785`, `valuation.rs:153`), yet 3.1 gives them to the row.
- *Fix:* coins bought at hire are A. 3.5 must settle before exit valuation.

**M7. The figures have no home, and W does not exist.**
- Trading-company members have no `Employment` record; `payroll_employer` falls back to the group kind (`hiring.rs:29-41`). The design misses exactly the rows that trade.
- `choice.working_cash` is a one-time, unsaved figure per opening role.
- Purchase budget is cash minus two weeks' upkeep (`job_search.rs:217`). A W at or below that buys nothing.
- *Fix:* a saved per-row record {employer, A, K, share, currency}, and a W formula above the reserve.

**M8. The limit does not measure loss (3.4).** The top-up stops at A = limit×W, but the mark needs A > limit×W. Only fallback funding can cross it. It also marks a sound row with capital in cargo.
- *Fix:* mark when A − (coins + goods at cost) ≥ limit, or after N weeks at the cap with coins below W.

**M9. Unsold assets become a gift to the owner (B3, B5).**
- *Loan example:* loan 500, cargo worth 1,000, no bid. The bank writes off 500 and the group receives the cargo.
- *Bill example:* at the due week the bill is written off; `close_bill` releases the pledge and the group holds a clear cart.
- *Not buildable:* a pledge must match `(bill.cell, bill.borrower)` (`credit/secured.rs:156`), and a group cannot be a bill borrower (`:98-103`). Retitling makes the save invalid.
- *No holder:* groups can hold shelf lots but not cargo, so goods with no market or shelf room have nowhere to go.
- *Fix:* pledged lots pass to the bill holder, or stay in a saved estate until sold. Other lots stay liened to unpaid creditors; the owner gets only the surplus, or buys at dealer price.

**M10. B7 contradicts itself and a later document.**
- `SYS_BANKING.md:131` does say "the starting cash comes from the owning group, then those households".
- Plan 12-11 R2 (later) says "Recapitalization may spend only actually available group funds."
- Section 6 lets only an owner put coins in.
- Yet group-only leaves rows stuck: a dismissed row may join a new zero-cash enterprise (V01, `lifecycle.rs:888-891`).
- *Fix:* keep group-only. If the group is short, the settled row goes dormant (no upkeep, no attempts) until funded, transferred or hired.

**M11. B1 and B4 override approved rules without saying so.**
- B1's sources hold: `SYS_MERCHANTS.md:64` "a group going bankrupt leaves its loan unpaid"; plan 4c "`write_off` then drops only the remainder"; G4 "What it cannot recover is a loss of its capital."
- The later plan 12-11 step 5 says: "An open loan defers bankruptcy under R3."
- V52 keeps wages and taxes owed until company closure; B5 writes off everything.
- V44 pays each rank from row "then group cash"; B4 names row proceeds only.
- Plan 4c sends vehicle proceeds to the loan; B4 puts tax first.
- *Fix:* list these as amendments.

**M12. "The custody order of today" omits an own-account row's debts.**
- Its unpaid upkeep is only a journal note (`job.rs:757`), not B6's "debt".
- Its tolls are debts, but the close selects only wage, tax and employer costs (`custody/payment.rs:75-100`, `arrears.rs:operating_cost_kind`). Old tolls would survive onto the restarted row.
- *Fix:* add both.

## Should fix

**S1. Rows can still be stuck (B1, B2).** `bankrupt.rs:201-217` also refuses for a held bill, a supply contract, or a facility-direct shipment.

Also open:
- custody, a dismissal return or travel that never ends;
- a group at zero (M10), or no market or room (M9);
- an *employed* row with an old loan, because C2 sends it to a bankruptcy that Part B forbids;
- an own-account row whose week count resets after one paid week (`job.rs:764-769`), with goods and no bid.

Give each an end rule.

**S2. Recourse.** The 2026-12-09 rule leaves "a residual claim" and says "keep a named custodian while no buyer is available". Discharge in bankruptcy needs an amendment; a due-week write-off with units on the shelf contradicts it. A guarantor's taken-over claim must also enter the estate.

**S3. Losses (B5).** Transfers are capped at cash and write-offs move no coins, so I found no path to negative cash. The design omits one bearer of loan losses: term depositors (`private_banks/lender.rs:387`).

**S4. Part C is partly [Doc].** `SYS_BANKING.md:229-230`: "a merchant group's cargo is sold at the nearest market and the rest is written off."

**S5. Decide these now:**
- *Owner incentive:* see M9.
- *Cycling:* 100-coin rows pay 10–50 a week and drain the group at each restart. Add a cooldown.
- *Lenders:* nothing stops a new loan just after a write-off. Add a waiting period.
- *Employer drain:* top-ups can take the last coin before payroll. Reserve wages and debts first; fix row order.
- *Cascade:* dismissing the last member closes the company (`close_with_member`).

**S6. Player term (3.6).** Employers must be NPC groups (`lifecycle.rs` `group_exists`; plan 12-11 D5), and I found no hire command. Remove the clause.

**S7. Consolidation (3.8).** Plan 12-11 D1 eliminates "internal cash transfers on consolidation". For company members the share is internal, not property income.

## Notes

- Section 1: "923 attempts, 0 completed" is seed 1; seed 2 had 723 and 2.
- 4b is as claimed, but its payer, the "trader float", is now a wholesaler.
- [User] items do not contradict each other.

## Missing for a planner

- Currency of A, K and W when group and row homes differ; fee bearer; rounding.
- Week steps: top-up against merchants, payroll and arrears; settlement against tax, forced exits and hires.
- A and K on role change, closure, relocation, generation change and transfer.
- Saved estate or dormant state, migration of employed rows, transfer kinds, write-off statistics.
- Tests: M5 cases, payroll draw, pledged-lot save/load, foreign liquidation, unfunded restart, employed row with a loan.

## Not checked

Nothing built or run. Not traced: foreign-currency estate sales, aggregate mode, player-owned rows, private-bank insolvency, and whether every custody or travel wait is finite.
