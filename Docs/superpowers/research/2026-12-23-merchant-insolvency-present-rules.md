# Merchant insolvency: present rules (checkout 16bb88c4, read-only study)

Paths are relative to `engine/fes-sim/src/agents/`. "Row" = merchant row, "group" = owning group. Config values are the code defaults (`fes-data/src/config/defaults.rs`) unless `data/free/config.csv` is named.

## A. Employed rows

**Status.** Employed = `payroll_employer` returns a group (`intermediation/hiring.rs:28-41`): NPC-owned, and either `intermediation.employment[row].employer` is set (struct `intermediation/state.rs:255`) or the owning group is a trading company or carrier. Otherwise the row is on its own account.
- Start: world opening (`seeding/opening.rs:64-124`; row cash above working cash moves to the group, 114-121) and quarter openings (`open_quarter`, `intermediation/hiring/lifecycle.rs:197-279`; `mark_hire` 607-620).
- End: `release` (lifecycle.rs:838-921). Forced dismissal after wages unpaid for more than 13 weeks (hiring.rs:583-622; config.csv:80), carried out at a quarter opening.

**Whose coins.** The row buys cargo with its own coins (`merchants/job_search.rs:486-569`). Sale proceeds go to the row (`merchants/job_sales.rs:302-303, 391-397`). No profit split found. Carrier-owned rows may not buy for their own trade (`merchants/job.rs:158-160`). The employer can draw on row coins for payroll and tax (`fund_group_cash_from`, hiring.rs:74-124).

**What the employer pays.**
- Weekly wage, 2 per row (config.csv:79), from group to home-node households, not to the row (hiring.rs:424-509). Unpaid: `DebtKind::Wage`.
- Upkeep (job.rs:756-757), route fee (`merchants/job_trip.rs:186-187`), tolls (`merchants/job_coins.rs:477-506`), facility route fee (`merchants/job_facility.rs:165-171`), guard and premium funds (job_trip.rs:326-329, ~410).
- Method: `pay_funded_outlay` (job_coins.rs:354-392) uses the row's coins first, moves only the shortfall from group cash, and returns any unused part. The row never keeps a float.
- Limit: group cash; no other cap found. The unpaid rest is a debt of the **group** (`EmployerUpkeep`, `EmployerRouteFee`, `Toll`; job_coins.rs:424-473), collected weekly (`intermediation/arrears.rs:37-179`). Nothing is recorded as owed by the row.
- Cargo purchase is not included.

**Bankruptcy count.** `observe_upkeep` (job.rs:769-778) sets an employed row's weeks to 0 every week, so the week count never triggers its bankruptcy.

**The `cash <= 0` return** (job_search.rs:95-98) is the first test in `try_start_trip`. It only calls `sell_or_go_home`. Skipped: search, weighing cells, `took_a_request` (requests), bids, buying. For carrier rows, requests are the only work here.

**What still works at 0 coins:** contracted or booked carriage (job.rs:414-424); finishing a request already taken (`merchants/job_requests.rs:290-308`; if the goods are not yet bought, 0 coins cancels it, 333-349); selling or consigning cargo on board (job_sales.rs:203-272); a selling trip (`merchants/job_carry.rs:9-18`); going home. An employed row at a non-detailed node without a request, or a direct hire, does not reach `try_start_trip` (job.rs:427-431).

Above 0 coins the budget is cash minus 2 weeks of upkeep (job_search.rs:216-241; config.csv:95).

## B. Bankruptcy of a row

**Trigger.** Own-account row with upkeep not fully paid or cash < 0: weeks +1; at 5 (`merchant_bankrupt_weeks`) it is pushed (job.rs:769-778). Failure does not reset the count; it retries weekly. Rows with custody pending only finish their trip (job.rs:327-341) and are added too (`merchants/system.rs:397-405, 477-481`).

**Sequence** (`go_bankrupt_in`, `merchants/bankrupt.rs:46-114`), with refusals:
1. Dismissal pending: refuse (50-62). Custody pending inserted this turn: refuse (64-74).
2. End the request lot (75-77), cancel orders (78-80).
3. `has_unsettled_business` (201-217): open bank loan (203-206); owes a secured bill (207-210); holds a bill (211); party to a supply contract (212-213); carrying a facility-direct shipment (214-216): refuse. This runs **before** listing: an open loan or bill means nothing is listed.
4. `custody::close` not clear: refuse (81-93). Order: wages, client claims, tax, operating (`intermediation/custody/close.rs:30-149`).
5. Unsettled again, assets listed this week, or any title still on a shelf: refuse (94-104).
6. `recapitalize` (120-199): needs starting capital minus own cash from the **owning group only**; group below zero or short: refuse (129-132).

**Listing** (219-257). No cargo and on a pack: continue. Travelling or on another continent: refuse, nothing listed (232-236). Otherwise it lists and always ends that week's attempt.
- Cargo: nearest market; the local dealer buys at once at the dealer price if the market is at this node (274-276, 337-350); the rest is consigned under the row's title at market price, within room (285-290).
- Vehicle: consigned at the nearest market for that good, one unit (243-255). No dealer bid is tried. The row is then on a pack.

**Completion.** Same row id, group and home: load cost and hedge cleared, moved home, coins levelled to starting capital, weeks 0, new trait, pack, event `MerchantBankrupt` (133-199).

**How the cart becomes collateral.**
- An own-account row's upkeep is booked as `Wage`, and the unpaid part accrues against the row (job.rs:751-757). At cash exactly 0, `working_cash_shortfall` returns that accrual (`credit.rs:17-27`). Employed rows accrue on the group, so at 0 they show no shortfall.
- `finance_consignments` (`credit/secured.rs:794-860`) runs in Finance, after merchants in the same week, and pledges free units under the row's title. One bill per borrower per pass (857).
- Lender order (864-894): postal bank, trade bank, own group (if eligible), city trade guild. Trade bank guarantee: up to full value; otherwise at most half the value and at most 1,000. `recourse: true` is hardcoded (884).
- From the due week (8 weeks) the borrower's coins pay (`service_bills`, 648-653), then a dealer may bid on the collateral (654-656); then `miss_payment`, where a guarantor pays the holder (599-606).

**Why it is never written off.** `written_off` requires `!bill.recourse` (666-668). Comment at 632: recourse lasts until the deficiency is paid. No production caller creates a bill with recourse false.

**Who can buy a cart lot.**
- Dealer: needs a wholesaler with cash and resale room, i.e. household demand (`bank_seizure.rs:36-65`).
- Merchants: only at new year, automated rows, one step up, no open order, cash at least 6x the cart price or 20x the wagon price (`merchant_vehicles.rs:56-145`; config.csv:113-114).
- Households' quarterly made-to-order orders (`order_system.rs:65-67`).

## C. Bank loans to rows

**Granting** (`lend_to_npcs`, `bank_npc.rs:376-454`). NPC row with shortfall > 0, in a nation, not changing currency, no open loan (422-424).
- Amount: shortfall + 8 weeks of upkeep, capped at 50% of cargo value (425-428).
- Cargo value: own-title cargo **on board** (`balance_sheet.rs:37-49`). Vehicle and shelf lots do not count; an empty row has limit 0.
- Term 26 weeks, interest 10% a year added up front, equal weekly instalments (71-102); grace 4 weeks. data/free does not override these.

**Default** (163-301). After more than 4 overdue weeks, `seize_merchant_cargo` runs each week.
- Returns if the row is off its home continent (225) or travelling (228).
- Excludes units committed to a request (231-242).
- Sells only if the nearest market is the row's own node **and** a dealer bids (`cargo_bid`, bank_seizure.rs:457-477). Otherwise the goods stay with the row (246-248).
- Sells only the units needed (249). Vehicle and shelf lots are never taken.
- The rest of the balance stays open; `NpcLoanDefaulted` fires once (352-374).

**Write-off.** None for merchant loans. `close_npc_loan` (106-121) can book a loss, but its production callers are the facility auction (`bank_system.rs:541`) and a facility command (`../commands/facility.rs:236`). No production caller found for `NpcLoanTable::write_off` (`loans.rs:83`).

**Blocking.** An open loan blocks bankruptcy (bankrupt.rs:203-206) and a second loan (422).

## D. Existing exits and patterns

- **Dealer purchase at a discount:** used for estate cargo, bill collateral and bank seizure (`bank_seizure.rs:36`).
- **Non-recourse bill:** written off once no pledged units remain (secured.rs:666-683).
- **Company bonds:** `default_company` wipes them (`credit_system.rs:191-202, 255-282`).
- **Facility insolvency** (`production/bankruptcy.rs`): an NPC loan leads to seizure and auction (116-134, 217-270) instead of blocking; the lender writes off the remainder. Without a loan the group refills it (135-171).
- **Weekly group top-up of facilities:** `keep_facilities_in_cash`, to 4 weeks of working cash (credit_system.rs:330-408). No equivalent for rows.
- **Association support** (`merchant_membership.rs:138-174`): own-account members only; up to 20% of starting cash, from at most 10% of association cash weekly.
- **Company closure:** remaining wages, tax and operating debts written off (`intermediation/hiring/succession.rs:721-748, 828-865`).

**Documents, and where code differs**
- `Docs/superpowers/plans/2026-12-11-intermediation-and-transport.md`, "Bankruptcy and custody" (156-162, R3) and step 5 (322-324): an open loan defers bankruptcy. R2 (line 21): recapitalize only from available group funds. Code agrees with both. Step 9 (326-328): employer "first tops up row working cash for upkeep"; code funds only the outlay, after the row's own coins.
- `Docs/GDD/systems/SYS_MERCHANTS.md:64`: a bankrupt group "leaves its loan unpaid". **Differs:** the loan blocks bankruptcy.
- `SYS_BANKING.md:193`: LTV 50%, 10%; 226: NPC loans over 26 weeks. Agree. Lines 131-132: starting cash from the group, then households. **Differs for rows:** group only. Line 138 (unsold seized cargo stays): agrees.
- `Docs/GDD/03_Decisions.md`: DEC-011, DEC-037, DEC-038, DEC-086, DEC-121 (lines 1672, 1455, 1446, 966, 698).
- `Docs/superpowers/plans/2026-12-06-merchant-algorithm.md`, 4b "Downsize" and 4c "Bankruptcy sells the vehicle", decision 4: cart sold a step down before bankruptcy; proceeds repay the loan, `write_off` drops the rest. **Not in code:** no `bankrupt_sells_vehicle` key or downsizing found.
- `Docs/superpowers/specs/2026-12-09-wholesaler-design.md`, Q3 (line 95): recourse is the user-approved default (2026-12-09); explicit non-recourse terms allowed.
- `Docs/superpowers/specs/2026-12-13-finance-4a-banking-design.md`, L1 (6.4): merchant rows may borrow, seizure rules "are today's"; G4 (6.13): the trade bank bears what it cannot recover as a capital loss. Guarantee accounting in code not traced.

## Not found / not checked

- Not found: any float or advance to an employed row beyond per-outlay funding; loan write-off for rows; non-recourse issuer; vehicle as loan collateral.
- Not checked: whether order filling can take pledged units; vehicle and cargo rules for player-owned rows; `data/fullscale` and scenario overrides; annual generation hand-over of rows (SYS_MERCHANTS) as an exit.
- Nothing built or run.
