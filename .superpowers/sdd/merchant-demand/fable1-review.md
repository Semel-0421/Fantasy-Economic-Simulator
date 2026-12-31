VERDICT: BLOCK

Reviewed by reading only (diff against 64f948b9 plus the checked-out sources under `engine/fes-sim/src`). No build or test was run. One defect meets the BLOCK bar; it is narrow and coins are conserved. Everything else I traced holds.

## Findings, most severe first

### 1. BLOCK — cancelling the earlier of two held player purchases gives the bill's proceeds to the owner
`economy/markets/lots/pledges.rs:269-279` (`repledge`), `:179-190` (`settle_sold`), called from `lots.rs:1143` (`restore_held`) via `agents/receipts/window.rs:147-161` (`cancel_receipt`).

`Pledge.sold` is kept per lot sequence, not per purchase, and `repledge` puts back `min(returned units, all sold units of that lot)`.

Sequence (open input week, one lot of 10 units at price 20, 3 free and 7 pledged to bill B):
1. Player purchase H1 holds 5 units: 3 free + 2 pledged. `sold[seq] = 2`, pledge 5.
2. Player purchase H2 holds 3 units, all pledged. `sold[seq] = 5`, pledge 2.
3. Player cancels H1. 5 units return; `repledge` takes all 5 out of `sold` (only 2 were H1's). Pledge is 7, `sold` is empty.
4. The window closes; H2 settles (`window.rs:129-135`). `claim_liens` finds no sold unit, so the owner receives 60 coins for three units of the bill, and B gets nothing.

Expected: H1's cancel re-pledges 2 units, H2's settlement pays 60 to B (up to its balance). No coin is created and the bill keeps a cover of 7 units, so this is a breach of "proceeds pay the bill first", not a loss of money. Cancelling the later purchase works by chance. `validation.rs:42` (`can_restore`) does not catch it: the state after step 3 has no sold units at all. Fix direction: remember the pledged part per held fill (or per receipt) and re-pledge exactly that.

### 2. Medium, by design but untested — market charges rank ahead of the lien and a pledge can be sold out with a balance left
`economy/settlement/charges.rs:56-58`: storage arrears are taken up to `value - commission`, so `PaidLot.net` can be near 0, while `claim_liens` still consumes all sold pledged units. `liens.rs:107` pays `left.min(price)`, so the bill gets only the net. Result: pledge fully sold, balance > 0. With recourse the bill stays as uncovered debt and is called at maturity; without recourse `secured.rs:653-668` writes the rest off at due. This matches the old `fill_collateral` order, so I do not count it as a defect, but no test covers "charges larger than the bill's part".

### 3. Low — a bill paid to 0 inside a job keeps its units pledged until the job restores
`liens.rs` `restore` closes the bill and releases the pledge only when the job's columns go back. Until then the owner's free units in that cell are understated (owner paths use `free`). Effect is one job long, no coins involved.

### 4. Low — write-off test ignores pending `sold`
`secured.rs:653` checks `pledged_units == 0`. A sold-but-unpaid unit exists only inside the player window, and Finance runs after it closes, so I found no reachable sequence. Worth an assert.

### 5. Report inaccuracy — demand is same-turn, not a week old
Run 4 of the report says merchants read last week's demand. `pipeline.rs:70-72` sorts by `(phase, order)`; production is phase Production, merchants are phase Agents (`merchants/system.rs:84-86`), and `production/demand.rs` is replaced every week before they run. So there is no week-old feedback loop. The first turn after a load has an empty service until production runs, which is the same order.

## What I traced and found sound

- **Payment sites.** Every buyer path that takes lot units settles the lien once per fill: `settlement.rs` (market fill, order, purchase), `order_system.rs:430`, `metal_purchases.rs:525`, `treasure_demand.rs:76`, `defense.rs:98,208`, `contract_system/supply_week.rs:269`, `pricing/reprice.rs:169` → `purses_systems.rs:218`, `production/job/purchase.rs:113,252`, `seed.rs:69`, `merchants/job_search.rs:589-591`, `job_freight/replacement.rs:248,306`, `flow_job.rs:347,369`, `flow_requests.rs:312,360`, `ventures.rs:422,461`, player window. Owner and named-lot paths (`withdraw_named_lot`, `quote_own`, `select_free`, `accept_facility_wholesale`, `collateral_value`, `pledge`) use free units only. Cargo sales (`resale.rs:298`, `bankrupt.rs:332`, `bank_npc.rs`, `bank_seizure.rs`) never touch lots.
- **Lender never above balance, owner never short.** `Liens::pay` caps at the balance, principal first; `settle` asserts the proceeds cover the bill's part. Job wrappers return early only for sellers that cannot borrow (borrowers are Merchant or Facility: `secured.rs:99-105`).
- **Foreign household buyer** (`pricing/foreign.rs:424`, no lien call): safe because `jurisdiction` (`secured.rs:117-127`) only lets a bill be drawn in the borrower's home nation, so a pledged lot is never a foreign-currency seller. I did not check whether a merchant's `home` can change while a bill is open.
- **Save.** Version 15; reader accepts 1..=15; `sold` read only for 15; old saves load with empty `sold`, which is correct since they had no open sale of pledged units.
- **Determinism.** All new maps are `BTreeMap`/`BTreeSet`; lien settlement happens in serial job code; no order depends on worker count in what I read.
- **Part A.** A facility either buys or bids in a week, and `claim` (`lack.rs:50`) gives each shelf unit to one facility, so a lack is never larger than the shortfall. The seed job uses its own empty `LackBook`. Known limit kept: goods on the road are not netted, so two merchants can load for one lack.

## Tests

- `tests/lien_sales.rs` would all fail without Part B (pledged units were not on sale), so they are real.
- Not tested: finding 1 (two held purchases, one cancelled); principal before discount on a sale payment (`paid_to` sums `Repay` and `Interest` together); the 50% face cap through the new path; charges above the bill's part; loading a v1-14 save that holds pledges; a foreign buyer of a pledged lot; any job path (facility or merchant buying pledged units inside a job; the tests use `clear_market_order` only); 1 against 4 workers with open liens.

## Diagnosis: why merchants do not bring more grain (not a blocker)

1. **The load is capped at this week's lack.** `merchants/job_search.rs:376-382`: when the unit's value rests on facility demand, `affordable` is cut to `units_worth_there` (`job_coins.rs:131`), which is the room in `ConsignRooms`. A neighbour holding 2,200 units at 3 does not matter; the trip carries tens of units.
2. **A small load does not pay for the trip.** `job_search.rs:387-398`: profit = quantity × margin − base fee − turns × upkeep − loss, and the route is dropped at `profit <= 0`. `weigh_unit` also demands `margin >= min_margin × buy` (about `:444`).
3. **The demand excludes price above the cap.** `production/job/lack.rs:78` notes nothing when the cap is `<= 0`, and a unit's value to the merchant is the cap less commission, storage and spoilage (`merchants/system.rs:533-558`, `markets.rs` `consign_charge`). The report says the price was above every cap in 31 of 57 weeks: in those weeks the value is low or zero.
4. **The lack shrinks after Part B.** `lack.rs:86` nets every unit on offer in reach; pledged units are now on offer, so the published lack is smaller than before.
5. **Consigning is refused abroad and when the dealer pays as much.** `job_coins.rs:158-160` returns 0 abroad; `job_sales.rs:240` consigns only if the value beats the dealer's offer; `:243-245` limits units to the room and the shelf room.
6. **Budget.** `job_search.rs:219-241`: budget = (cash − reserve weeks of upkeep) × spend share; the report's run 2 saw groups at budget 0.

Most likely binding: 1 with 2. Suggested probe: log `lacked`, `quantity` and `profit` at `job_search.rs:382-396` for grain routes into that node.

## What I could not check

- Nothing was compiled or run; the builder's full suite, replay, golden and long runs are also unrun.
- Unread: `tests/merchant_facility_demand.rs`, `tests/owned_lots.rs`, `systems_merchants.rs`, `production/job/tests.rs`, `job_beyond/job_bids/job_carry` diffs.
- `settle_collateral` behaviour was not compared with the base commit.
- Whether a borrower's home nation can change under an open bill.
- Finding 1 is from reading; it needs a test to confirm.

END OF REVIEW
