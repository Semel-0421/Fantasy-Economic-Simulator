# Merchant exits: partnerships and working capital, bankruptcy that completes, loans that end

Status: rework 1 (2026-12-23) after the first independent review (REVISE); waits for the lead's review. Korean copy: `2026-12-23-merchant-exits-design.ko.md`. Answers to each finding: `.superpowers/sdd/merchant-exits/rework-1.md`.

Marks: **[User]** decided by the user. **[Lead]** decided by the lead. **[Design]** chosen here because it follows from those decisions, the approved documents or the code. Code paths are under `engine/fes-sim/src/agents/`. "Plan 12-11" is the intermediation and transport plan, "plan 12-06" the merchant algorithm plan, "spec 12-09" the wholesaler design, "4a" the banking design of 2026-12-13.

Words: a **row** is one merchant; its **group** is the enterprise or company that owns it. A row is **employed** when `payroll_employer` names an employer (`intermediation/hiring.rs:29-41`), otherwise it is on its **own account**. A **member** is a row of a trading company or a carrier; a **partner** is a member with a stake. A **direct hire** is a row a facility employs. An **estate** is what a bankrupt leaves unsold.

## 1. Why

Measured on data/free, 86 weeks (`.superpowers/sdd/merchant-demand/report.md`, "Cloud run 7", branch `claude/merchant-facility-demand`): 90 of 128 rows in seed 1 and 76 in seed 2 end at 0 coins. Bankruptcy was tried 923 times in seed 1 with 0 completed, and 723 times in seed 2 with 2 completed. Three structures hold the rows there, whatever the values are:

1. An employed row without coins does nothing: `try_start_trip` returns at `cash <= 0` (`merchants/job_search.rs:93-96`), although its employer has coins.
2. Bankruptcy blocks itself: an attempt puts the cart on a shelf, a bill is drawn on it, nobody buys it, and an open bill refuses bankruptcy (`merchants/bankrupt.rs:201-217`).
3. A bank loan on cargo without a bid never ends: the row keeps the goods and the bank keeps the claim (`bank_npc.rs:264-346`). An open loan refuses bankruptcy and a second loan.

## 2. Goals and limits

- Every row leaves the state "0 coins" by a rule: work, dismissal, or bankruptcy.
- Private failure is allowed. Its loss falls on creditors, on the company or on its partners. No state rescue; no rule creates money.
- **[User 12-22]** Tolls, fees, starting coins, upkeep and the surplus levy are values for the balancing pass. Consignment or credit for a row without coins is dropped. All numbers below are placeholders under named keys (section 12).

## 3. Decisions this design rests on

- **[User 12-23]** An employed row trades on its employer's capital. The employer keeps it in working cash and takes a share of the profit above it; the share is a term of their contract. The employer's capital comes back before anything is shared and a loss is carried forward. The capital has a limit, and a row past it is dismissed. The share is a contract field now, with a config default by kind of employer; bargaining is a later stage.
- **[User 12-23, second decision, passed on by the lead]** Companies are told apart by liability and by the form of the stake. Today's trading companies and carriers are general partnerships. The coins a member puts in are its stake, and the company's profit is paid out by stake. The draw of a member's coins for the company's wages, tax and arrears is unlimited liability: it stays, for the company's debts only, in a stated order, and is booked to the stake. Only the general partnership is built now. This replaces the lead's rule that the employer may not take the row's own capital (review M4).
- **[User 12-23]** Bankruptcy ends the debts. A merchant loan overdue past a limit causes bankruptcy. Proceeds and assets go to the creditors; what is still unpaid ends as their loss. A recourse bill also ends in bankruptcy; until then recourse stands as today.
- **[Lead]** The opening sweep stays, and coins left with the row are the company's capital. One function moves coins between group and row. Direct hires are outside Part E. The limit measures loss. Unsold assets do not pass to the owner. Restart is funded by the owning group only.

## 4. Amendments to approved documents

This is the complete list. Where two older documents differ, the later one holds unless a user decision above overrides it.

| # | Document | Old text | New rule | Why |
|---|---|---|---|---|
| A1 | Plan 12-11, step 5 | "An open loan defers bankruptcy under R3." | An open loan does not defer bankruptcy; bankruptcy settles it (6.4). | [User 12-23] |
| A2 | Plan 12-11, R3 | "Preserve legacy unsettled-business deferrals." | Only the deferrals in 6.2 remain, each with an end. The rest of R3 (client goods first, only the debtor's own stock is liquidated) stands. | [User 12-23] |
| A3 | Spec 12-09, section 4 | "Settlement at maturity uses available borrower cash, realised collateral sales, then a residual claim." | The residual claim lasts until bankruptcy and ends there as the holder's loss. Until bankruptcy the text stands. | [User 12-23] |
| A4 | Spec 12-09, Q3 | "Attribute any deficiency as a remaining claim or non-recourse loss according to the instrument's terms." | The same end as A3 for a recourse bill of a merchant row. Bills of facilities are unchanged. | [User 12-23] |
| A5 | Plan 12-11, V44 | "Exhaust row then group cash at each payable rank before advancing." and "transfer row funds internally to the employer group before paying its debt" | For an own-account row V44 stands at ranks ① to ⑤. For a company's debts the order is company coins, company capital in the rows, own coins of the unlimited partners (5.4). The last step is booked to the stake; a member without a stake is not called. | [User 12-23] |
| A6 | Plan 12-11, V44 | ranks "① escrow … ⑤ spin-off claim" | Ranks ⑥ and ⑦ are added for the row's own debts (6.4). | [Lead] M12; [User 12-23] |
| A7 | Plan 12-11, V52 | "Until company closure or final employer liquidation, wages and taxes remain owed even after forced dismissal. At that event write off their unpaid balances once" and "Neither the leaving row nor the receiver inherits those balances." | Until closure the first sentence stands. A partnership's unpaid debts pass to the leaving partner by its part of the deficit, and at closure all of them pass to the last partner (5.8). They are written off once, at that row's bankruptcy. The receiver still inherits nothing. | [User 12-23]: unlimited liability |
| A8 | Plan 12-11, V52 | "Row debts including P5 loans stay with the row." | Stands until the row's bankruptcy, which ends them, its severance tax included. | [User 12-23] |
| A9 | Plan 12-06, 4c | "The proceeds go to that loan's own `nation` reserve and reduce the loan balance. … With no loan, the proceeds go to the households of the home node" | Vehicle proceeds are free coins of the bankrupt and follow 6.4. The vehicle is not the loan's collateral (the limit counts cargo only, `bank_npc.rs:473-475`), and V44 is later. | V44; [User 12-23] |
| A10 | Plan 12-06, 4b and 4c | "the trader float of that cell's node pays" | The local wholesaler pays from its own coins, at the dealer price. | Spec 12-09 replaced the float |
| A11 | Plan 12-11, R2 | "pool the nonnegative excess in its group" and "Record row debits = group credits as internal opening transfers." | Stands, and the row's coins are also recorded as its stake (5.3). | [User 12-23] |
| A12 | Plan 12-11, V10 | "The row keeps the cash for its first operating cycle." | Stands: the coins stay in the row as the company's capital, and are recorded as the row's stake. | [User 12-23], [Lead] M3 |
| A13 | Plan 12-11, D4, V07 and V08 | "price cash at face"; "Book amount = face cash + lot tax cost … + vehicle tax book value − debt."; "Price a paid transfer and test the receiver's ability to pay at market NAV" | Stand for a paid hire and for a member without a stake; its own capital K is never priced. A leaving partner's assets are first set off against its part of the equity (5.8); only the excess is priced or becomes severance. | [User 12-23], [Lead] M6 |
| A14 | Plan 12-11, V50 | "sweep remaining company cash to the row as a tax-neutral internal transfer and close" | Stands for the last partner, as payment of its part of the equity. Earlier leavers have received theirs. | [User 12-23] |
| A15 | Plan 12-11, R7 (V48) | "later shelf-sale receipts are disposal proceeds with zero remaining deductible cost" | The receipts are the estate's. Only a surplus paid to the owner is the owner's disposal proceeds. | [Lead] M9 |
| A16 | `SYS_BANKING.md:131-132` | "the starting cash comes from the owning group, then those households" | The owning group only (plan 12-11 R2, later). | [Lead] M10 |
| A17 | `SYS_BANKING.md:138` | "the rest stays where it was" | Stands for a seizure. At bankruptcy the rest goes to the estate. | [Lead] M9 |

Not amended: V05, V11, V34 (one write-off of client claims), V51, P5, P6, 4a L1, L7, T4 and G4 ("What it cannot recover is a loss of its capital").

## 5. Part E: the company, its members and their working coins

### 5.1 What the code has today

- **Nobody owns an opening company.** `form_at_opening` makes one group per home node and kind with 0 coins and no owner (`seeding/opening.rs:126-142`); the group table has no owner column (`groups.rs:95-110`). Its members can come from several groups.
- **A member that funds it gets no right.** The sweep is booked as `InternalFunding` and nothing else (`:114-121`). A member that leaves takes only what stands in its own row. Only the last member receives the company's coins, whatever it put in (`succession.rs:867-896`, V50). Profit is never paid out.
- **A company formed later** is the same (`succession.rs:228-283`). The former owner holds an interest-free claim, not a share.
- **A direct hire's employer** is the group that owns the facility, whatever its kind, and it hires only rows it already owns (`facilities/remote_sale/opening.rs:138`). It is not a partnership: outside shares there are shares of a facility (`ShareTable`), not of the group.

**Scope.** This part covers members of trading companies and carriers. A direct hire works on the company's title and proceeds (plan 12-11 D2) and is barred from trading (`merchants/job.rs:426`). It has no stake and no account **[Lead]**. All parties are NPC (D5).

### 5.2 The kind of company

**[User 12-23]** Two attributes tell companies apart: **liability**, recorded with each member's stake (unlimited: the member's own assets answer for the company's debts; limited: it loses only its stake), and the **form of the stake**, recorded with the company (closed among the members, or shares traded on the market).

| Kind | Liability | Stake | When |
|---|---|---|---|
| General partnership | All unlimited | Closed | **This package.** Every trading company and carrier. |
| Limited partnership | Mixed | Closed | With the manor and patronage design (stage 3, a draft): a noble or patron as silent investor. "The employer puts in capital and takes a share by contract" is this form. |
| Limited liability company | All limited | Closed | With the era research, after M3 |
| Joint-stock company | All limited | Traded | After the unified stock market package, as a design of its own |

- Both attributes are saved now, so the other kinds need no new fields. This package creates only unlimited and closed.
- Which kinds exist in which era, and whether the state charters them, belongs to the era research after M3.
- **`share_capital` is not reused for the partners.** Its issuers are banks, facilities and ventures (`share_capital.rs:21-27`), its holders are a nation's households, funds, groups and the player (`share_capital/companies.rs:134-153`), and it counts shares with a market price. A merchant row is none of these holders and a closed stake has no price. The joint-stock company fits it: a new issuer kind there, paid through `pay_share_holder`.

A member of a partnership is two things at once. As a **partner** it has a stake, a part of the profit and unlimited liability. As a **working row** it trades on coins the company advances and keeps a working share.

### 5.3 The figures

**Per partner**, in the company's currency: the **stake S** and its liability.

S at entry is the book value of what the row brings: its coins (those swept and those left with it), own lots at tax cost and vehicle at tax book value, less its debts and less the spin-off claim created for it; at least 0. `row_transfer_values().book` computes this value (`valuation.rs:128-200`). Goods held at the opening have no tax cost (V48), so there S is the row's coins.

**Per working row**, in the currency of its home:

| Figure | Meaning |
|---|---|
| A | The company's capital in the row's coins and lots |
| K | The row's own capital: working shares and distributions it has kept |
| F | Contract freight the company received for loads this row carried, not yet settled |
| `share` | The company's part of the row's profit, in permille. The rest is the working share. |

**Computed, not saved:**

- **D** = all open debts of the row, whenever made (bank loan, bills, own tolls and upkeep), plus the company's open operating debts tagged with the row (upkeep, route fees, tolls, carriage damages and penalties).
- **W** (working cash) = weekly upkeep × (`reserve_upkeep_weeks` + trade weeks of the kind of company). The purchase budget is coins above the reserve weeks (`merchants/job_search.rs:214-218`), so W leaves the trade weeks to buy, bond and travel with. Loading refuses a trade-weeks key below 1.
- **E** (the partners' equity) = company coins and lots at cost + for each row (coins + lots at cost + vehicle at book − its own debts − K) − all debts of the company, tax accrued so far included − its open spin-off claim.

The vehicle belongs to the company's capital but not to A: when a member buys one, A falls by the price, as far as A goes, and when it sells one, A rises. Its wear lowers E. The weekly wage is the company's own cost and enters neither A nor D.

**At entry:**

| Entry | S | A | K |
|---|---|---|---|
| Partner, at the opening or in a company formed later | As above | coins left with it + own lots at cost − its debts, at least 0 | 0 |
| Partner that joins an existing company | As above | The same | 0 |
| Paid hire: the price went to its former owner **[Lead]** | None: it is no partner | coins + own lots at cost − its debts, at least 0 | 0 |

A member without a stake gets a working share, no distribution, and has no liability.

### 5.4 One function moves coins

Every movement between a company and a member goes through one function that also changes the account. Callers today: the opening sweep, `pay_funded_outlay` (`merchants/job_coins.rs:258-295`), `fund_group_cash_from` (`hiring.rs:74-124`), the wage-currency helpers (`hiring.rs:219-243`, `328-404`), estate wage funding (`custody/payment.rs:287-307`), carriage outlays, and the steps below.

- Company to row raises A. When the company pays an operating debt tagged with the row, A also rises, and D falls by the same amount.
- Row to company lowers A, up to `min(A, max(0, coins − K))`.
- Row to row (`gather_carriage_wage_shortfall`) is two movements through the company. A helper that pays households straight from a row's coins counts as a movement to the company.
- Contract freight goes to the company (`merchants/job_freight/settle.rs:482-489`, `custody/freight.rs:237-251`). F of the carrying row then rises.
- Across currencies the account records the row's side. The company bears the exchange fee, outside the account. Amounts round down; the rest stays with the payer.

**The call on partners [User 12-23].** The company's own debts (wages, client claims, taxes, tolls, operating arrears) are paid in this order:

1. The company's coins.
2. The company's capital in its rows' coins, `min(A, coins − K)` each, in row order. This lowers A.
3. The own coins of its unlimited partners, `min(K, coins)` each: first each partner's part by stake, then what is still missing from partners that have coins left, in row order. This lowers K **and raises S by the same amount**, so the stake shows who paid.

A call pays debts of the company only. It never pays a top-up, a distribution or the spin-off claim. In step 3 a member without a stake or with limited liability is skipped. In a currency the company does not hold, the same order holds among the rows that hold it.

### 5.5 Every week: the top-up

Last step of the week, after payroll, tolls, taxes and operating arrears (section 8). Companies in group order, rows in row order. A member that stands at a market (not travelling), is not marked for dismissal and has coins below W receives

`min(W − coins, capital ceiling − A, free coins of the company)`

- Free coins = company coins − one week of wages for all its rows − all open debts of the company, at least 0. So a top-up never takes the coins of the next payroll **[Lead, S5]**.
- The capital ceiling is a multiple of W. It stops further capital; by itself it is not a reason to dismiss.
- On the road the row pays from its coins and `pay_funded_outlay` covers the shortfall as today, which raises A.

Carriers get the same top-up. Their members need coins for a request: the budget returns at 0 (`merchants/job_requests.rs:96`) and the bond must be in hand (`:266-267`).

### 5.6 Every quarter opening: each row settles

First step of the opening, for all members, before exits are priced and before company tax and spin-off service.

1. Profit `P = coins + F − A − K − D`. Lots count nothing until sold, so unsold or travelling goods only delay sharing.
2. If `P > 0`: the company's part is `e = floor(share × P)`, and K grows by the working share `P − e`. If `P <= 0` nothing is shared and K does not change: the loss is carried.
3. The company already holds F, so F first returns capital: `A −= min(A, F)`. Of the freight left over (F'), `e − F'` moves from the row to the company (with `e = 0` when `P <= 0`), or from the company to the row when negative. F becomes 0, or what the company could not pay from its free coins; that part is settled at the next opening.
4. Capital the row does not need returns: `min(A, max(0, coins − max(W, K)))`, and A falls.

After a positive P, `coins + F = A + K + D`, so nothing is shared twice. As K grows past W the company still takes its part of profit it did not finance: the share is the price of the contract, not interest on A.

### 5.7 Then the company pays out its profit

**[User 12-23]** The company's profit goes to the partners by stake. After company tax and spin-off service, a continuing company pays

`B = min(max(0, E − ΣS), distributable coins)`

- `E − ΣS` is what the company has earned and not yet paid out, after wages, taxes, losses and wear. If the company has lost capital, nothing is paid until it is earned back.
- Distributable coins = free coins of 5.5 − what its rows lack to W − `partner reserve weeks` of wages, at least 0.
- First, open capital debts to former partners (5.8) are paid. The rest goes to the partners: `floor(B × S / ΣS)` each, equal parts when ΣS is 0. What rounding leaves stays in the company.
- The coins go to the partner's row and raise its K. They are not an expense of the company and are not taxed again (as plan 12-11 P1 treats dividends).

### 5.8 The limit, dismissal and leaving

**Loss** `L = A + D − F − coins − lots at cost`. Capital that stands in cargo is not a loss **[Lead]**. A member is marked for dismissal when

- `L >= loss limit × W`; or
- the top-up could not fill it to W, because A is at the ceiling or the company has no free coins, and it stood without a trip, for `stall weeks` in a row; or
- its bank loan or bill is overdue past the limit of 7.2. A member does not go bankrupt, so it must first leave.

The mark is the existing `Dismissal` record with a trigger week and a new cause. As today it is carried out at the next quarter opening, and once set it stays (`hiring.rs:589-601`).

**When a member leaves**, for any reason:

1. It settles as in 5.6. Then the rest of A comes back first: `min(A, coins)`. A trading loss therefore falls on the row's K before it falls on the company.
2. The company pays its debts in the order of V44 and 5.4.
3. **A partner takes its part of the equity**, `C = floor(E × S / ΣS)`; C can be negative. It keeps its vehicle, lots and own debts, worth `a` at book (vehicle + lots − own debts).
   - If `C > a`, the company pays it `C − a` from free coins. What it cannot pay is a saved **capital debt** to the former partner, junior to all other debts.
   - If `C < a`, the partner owes `a − C`. It pays from its own coins; then with unpledged lots at cost, none while it owes a bank loan, whose collateral they are; then it **takes over debts of the company** of that amount, in the order of V44, each with its creditor, currency and age.
   - If the company has no debts left to take over, the rest is priced and paid by the receiving group, or becomes severance, as today (V07, V08).
4. **A member without a stake** returns lots at cost up to the rest of A. What it still holds is priced without its coins, and V07 and V08 apply as today.
5. A that is still open is closed. The loss is already in E, so the partners bear it by stake.

The row keeps its coins, vehicle and own debts and is on its own account. A partner that has settled this way is free of the company's other debts; those that remain stay liable.

**The last partner.** Its part is all of E. The company closes as today (`succession.rs:650-688`, else `retain_estate`): tax, V44 ranks, V51, then the coins go to the last partner. **Debts still unpaid pass to it under step 3 and are not written off.** On its own account they fall under Part B: its assets are sold for the creditors, and only what is still unpaid is written off. This is how creditors reach the members. The spin-off claim is the exception: it is the former owner's capital, so its rest is written off as today (V11).

Exits at one opening run in group and row order. A company whose last member is dismissed closes; this is accepted, because it has nobody to work.

### 5.9 Worked examples

Company's part 50%, W = 100, no wages, taxes or vehicles unless stated.

**1. Profitable quarter, two partners.** R1 brings 300, R2 100: S = 300 and 100. The opening leaves each 100 (A = 100) and sweeps 200. E = 400 = ΣS. R1 earns 80, R2 nothing. R1: P = 180 − 100 = 80; e = 40, K = 40, coins 140; return min(100, 40) = 40: A = 60, coins 100. Company: 200 + 40 + 40 = 280. E = 280 + (100 − 40) + 100 = 440; 40 is paid out: R1 30, R2 10. End: company 240, R1 130 (K = 70), R2 110 (K = 10). Check: 480 = 400 + 80. R1 earned 40 for its work and 30 on its stake.

**2. Loss, then recovery.** One partner, S = 300: company 200, A = 100, coins 100. It loses 50 and is topped up by 50: company 150, A = 150, coins 100. P = −50: nothing shared. E = 250 < 300: nothing paid out. Next quarter it earns 90: coins 190, P = 40; e = 20, K = 20, coins 170; return min(150, 70) = 70: A = 80, coins 100. Company 240. E = 240 + 80 = 320: 20 is paid out. End: company 220, coins 120, K = 40. The partner's own 40 is the net profit of 90 − 50.

**3. Enters with cargo** (the row's account only). Coins 10, own lots that cost 90, no debt: S = 100, A = 100, K = 0. Top-up 90: A = 190, coins 100. The cargo sells for 110: coins 210. P = 210 − 190 = 20, the true profit. e = 10, K = 10, coins 200; return 100: A = 90, coins 100.
*With an old loan instead:* coins 100, loan 60: S = 40, A = 40, D = 60, P = 100 − 40 − 60 = 0. Repaying 60 leaves coins 40, D = 0, P = 0. If D left out the old loan, the entry would show a false profit of 60.

**4. Payroll draw.** The company has 0 coins and owes wages of 260. R1: S = 300, A = 100, K = 50, coins 150. R2: S = 100, A = 100, K = 30, coins 130. Step 2 takes 100 from each. The missing 60 is called by stake: 45 from R1, 15 from R2. Wages are paid in full. R1: coins 5, K = 5, S = 345. R2: coins 15, K = 15, S = 115.
*With wages of 300:* 100 is missing after step 2. By stake 75 and 25; R1 has only 50; R2 gives 25 and then its last 5. 80 is paid and 20 stays the company's wage debt.

**5. A cost left as a debt of the company.** A = 100, K = 0, coins 160, unpaid upkeep 30: D = 30, P = 30, not 60. e = 15, K = 15, coins 145; return 45: A = 55, coins 100 = A + K + D. When the company pays the 30: A = 85, D = 0, still 100.

**6. Dismissal below capital.** Loss limit 1 × W. S = 165 each, company 0 coins, no debts. R1: A = 230, K = 40, coins 30, lots at cost 70. R2: A = 100, coins 100. L of R1 = 230 − 30 − 70 = 130 ≥ 100: marked. At the opening P < 0. Its 30 coins return, so its K of 40 is lost. E = 30 + 70 + 100 = 200, so C = 100. R1 keeps its lots (70) and gets 30 coins. The company goes on with R2: E = 100. Check: R1 lost 40 alone; the other 130 is shared 65 and 65 (165 − 100).
*Not marked:* A = 300, coins 60, cargo at cost 250: L = −10.

**7. Carrier row.** One partner, S = 300: company 200, A = 100, coins 100. In the quarter it spends 130 on upkeep and tolls and is topped up by 130: company 70, A = 230. The company receives contract freight of 300 for its loads: company 370, F = 300. P = 100 + 300 − 230 = 170; e = 85, K = 85. F repays A in full (230), F' = 70, and 15 moves from row to company: coins 85, company 385. E = 385: 85 is paid out. End: company 300, coins 170. Check: 470 = 300 − 130 + 300. The next top-up is 0, as coins are above W.

**8. The company cannot pay and creditors reach the members.** Two partners, S = 300 and 100, no coins anywhere: the weekly calls took them. The company owes wages 200 and tax 40. R1 has a cart at book 50, R2 one at 30. After 13 unpaid weeks both are dismissed. E = 80 − 240 = −160.
R1: C = −120, a = 50: it owes 170, has no coins, and takes over wages of 170. The company has wages 30 and tax 40 left.
R2, the last: E = 30 − 70 = −40 = C, a = 30: it takes over 70, that is wages 30 and tax 40. The company closes and nothing is written off.
The debts are older than `bankrupt_weeks`, so both rows go bankrupt the next week. R1's cart brings 35, all to the households. R2's brings 20, also to them. Written off: wages 135 and 10, tax 40. The creditors got 55 of 240. Today they get 0 at the closure and both rows keep their carts.

## 6. Part B: bankruptcy completes

### 6.1 Who and when

Rows on their own account. The week's list of bankrupts is every such row for which one of these holds:

- its oldest unpaid upkeep, toll, wage or tax debt is at least `bankrupt_weeks` old. Wages and taxes are those it took over from its company (5.8). Today unpaid upkeep of an own-account row is only a journal note (`merchants/job.rs:753-757`) and one paid week resets the count (`:764-768`). It becomes a saved debt of the row, collected weekly, oldest first. The age of the oldest debt replaces the count of weeks, so one paid week no longer resets it;
- its bank loan is overdue past the loan limit, or its recourse bill is unpaid past the bill limit (7.2).

**Before it (plan 12-06 4b):** when the oldest debt is `bankrupt_weeks − 2` old, a cart or wagon goes one step down if the local wholesaler bids for it. The coins are the row's. Without a bid nothing happens. A task of its own.

**No new credit:** a row on the list, or whose settlement waits, draws no bill and no loan, and its lots are not offered as collateral. This removes the bill on its own estate cart.

### 6.2 What may still wait, and how it ends

| Wait | Ends |
|---|---|
| Travelling | At the arrival week. Already finite. |
| Client goods or a facility-direct load on the row | When returned or delivered; at the latest after `exit wait weeks`. Then the estate holds them as custodian in the owner's name. They are never liquidated, and the claim for the delay enters rank ③. |
| Custody opened this turn | Next week, as today. |
| Dismissal pending because custody or movement blocks release | As the two rows above; then the release runs. |

These no longer refuse bankruptcy: an open loan, an owed bill, a held bill (an asset, passes to the estate), a supply contract as buyer or seller (closed; undelivered prepayment is a claim at rank ③), another continent (settled where the row stands, proceeds converted to the home currency, the fee paid from the proceeds), assets without a bid (6.3), and a group short of coins (6.6).

### 6.3 Liquidation and the estate

Own cargo, own shelf lots and the vehicle are offered to the wholesaler at the dealer price where the row stands, as today (`bank_seizure.rs:36-65`). What no dealer takes moves, with its cost and freight record, to the row's **estate** **[Lead]**. Spec 12-09 already asks for this: "Unsold units remain in the estate and do not pass automatically to a replacement merchant."

- The estate is a saved group of its own kind, following `KIND_COMPANY_ESTATE` and `CompanyEstate` (`succession.rs:690-697`). One per row, used again at a later bankruptcy with a new batch of claims, so their number is bounded by the number of rows.
- A group can own shelf lots but not cargo. Goods without a market or shelf room stay in the estate's record at the node where they lie and go on the shelf when there is room.
- Lots are for sale to everyone. They pay storage and commission as any lot. The owner may buy like any other buyer, at the shelf price.
- The estate carries the claims that were written off, each with rank, creditor, amount and, for a secured claim, its lot. A pledge must match a merchant or facility borrower (`credit/secured.rs:98-103`, `:156`), so the bill is closed and its lien continues here as a claim on that lot. No bill has an estate as borrower.
- Receipts are paid out every week in the order of 6.4. Only when all claims of a batch are paid does a surplus go to the owning group.
- The estate pays no upkeep and no wage, takes no credit and makes no trips. It ends when it holds nothing. It has no time limit, because no row waits for it and its creditors have already booked their loss.

### 6.4 The complete order of payment

| Rank | Claim | Paid from | Bearer of what is unpaid |
|---|---|---|---|
| Lien | A bill, from its pledged lot; a bank loan, from cargo aboard. After market charges. | Proceeds of that asset | Continues at ⑦ |
| ① | Client escrow by delivered share (V44) | The escrow, not the row's coins | Nobody |
| ② | Wages the row took over from its company; wages a group owes for this row (V44) | Taken-over wages: row only. Others: row, then group | The households for taken-over wages. A group's own debt stays owed (V52). |
| ③ | Shipper and consignor claims (V34); prepayments of closed supply contracts | Row, then group | The client; written off once |
| ④ | Tax: the row's severance tax and taxes it took over; the group's company tax | The row's: row only. The group's: row, then group | The treasury for the row's own tax. A group's own debt stays owed (V52). |
| ⑤ | Spin-off claim | Nothing in insolvency (V44) | Stays with the company |
| ⑥ | The row's upkeep and tolls and operating debts it took over, oldest first | Row only | Households for upkeep, the treasury for tolls |
| ⑦ | The rest of the bank loan and of bills, a claim taken over by a guarantor included; pro rata | Row only | The lender: a national bank's reserve, a private bank's capital, its time depositors in proportion (4a T4), a guild, the lending group or the guarantor |
| ⑧ | Surplus | Row | Goes to the owning group |

- For a debt of the row itself the group's coins are not called: the owner of a merchant put in its start and no more **[Design]**.
- Bankruptcy makes every debt of the row due. A guarantor pays the holder at once and takes the holder's place at ⑦ (`private_banks/guarantee.rs:44-59`).
- Pro rata at ⑦: floor for each, then one coin each by the largest remainder, then the lower claim number. No lender has a better right than another once its collateral is spent **[Design]**.

### 6.5 The write-off

What is unpaid after ⑦ is written off in the same week, once, by creditor and currency, and the debt ends. No coin moves. Loans use `close_npc_loan` and `book_loss` (`bank_npc.rs:106-121`, `private_banks/lender.rs:387-398`), which already split the loss between capital and term depositors. Bills use the write-off of `service_bills`, count as a default of the group and release pledge and reserve. Later receipts of the estate are booked as recoveries to the bearers of the loss, in proportion.

Transfers are capped at the payer's coins and a write-off moves none, so no account can go below 0.

### 6.6 Restart or dormancy

The debts have now ended, whatever the group holds. Then:

- If the group has the coins, the same row starts again as today (`merchants/bankrupt.rs:120-199`): starting capital from the owning group only, a pack animal, new trait and memory.
- Otherwise, or while an earlier bankruptcy of the row lies less than `restart wait weeks` back, the row is **dormant** **[Lead]**: at home, no upkeep, no trips, no credit, no bankruptcy attempts, not counted in the scores of merchant traits. This is the cooldown against a row that drains its group again and again. A first bankruptcy may restart at once.
- Dormancy ends when the group can pay the start (checked weekly in row order, after the wait), when the row is transferred to a group that can, or when it is hired: a company takes it with nothing in its account and tops it up. A dormant row stands at home with 0 or more coins, so it remains a candidate at quarter openings (`seeding/opening/opportunities.rs:153-161`).

### 6.7 Worked example

An own-account row has 5 coins, a cart, cargo, and one pledged lot. It owes upkeep 30 and toll 10, a bank loan of 200 and a recourse bill of 40. Its group has 50; a start costs 100.

- The dealer pays 60 for the cargo. The loan has the lien: 140 left. No bid for the cart or the pledged lot.
- The 5 coins go to ⑥, to the oldest upkeep: 25 of upkeep and 10 of toll remain.
- Written off: households 25, treasury 10, the bank 140, the bill holder 40. The cart and the lot, with its lien, go to the estate. The group has 50 < 100: the row is dormant with no debts.
- Later the cart sells for 45. It has no lien: 35 to ⑥ in full, 10 to ⑦ pro rata 140 : 40 = 8 and 2.
- Later the lot sells for 50: 38 to the bill in full, 12 to the bank, whose open claim is now 120. Its owner gets nothing.

## 7. Part C: a merchant's loan or bill ends

### 7.1 Seizure

The bank seizes cargo wherever the row stands when it does not travel. Today it returns when the row is on another continent (`bank_npc.rs:270-272`). It still sells only what a dealer bids for, and coins are converted as in other foreign sales. Cargo reserved for a request stays excluded. Limit and collateral rules do not change (4a L1).

### 7.2 The end

- A bank loan overdue for more than `loan default weeks` leads to bankruptcy, or for a member to the mark of 5.8. The key must exceed `loan_grace_weeks`, so seizure always comes first. That the remainder is then lost is already in `SYS_BANKING.md:229-230`: "a merchant group's cargo is sold at the nearest market and the rest is written off."
- A recourse bill unpaid for more than `bill default weeks` after its due week does the same. Until then recourse works as today: payment each week, then the collateral, and the guarantor pays the holder on the due week.
- A non-recourse bill ends as today.

### 7.3 After a write-off

A row whose loan or bill was written off gets no new bank loan and draws no new bill for `loan wait weeks` **[Lead, S5]**. The week is saved with the row and stays with it through restart, hire and transfer.

## 8. Order of steps

**Week**

| # | When | Step |
|---|---|---|
| 1 | `MerchantSystem` (phase Agents) | Rows act; upkeep and tolls are paid or become debts. Dormant rows are skipped. |
| 2 | Same, after the job | Estates pay out receipts. Then dormant rows are checked for funding, then this week's bankruptcies run, all in row order. |
| 3 | `BankSystem` (Finance, +0) | Instalments, seizure, overdue weeks, then new loans, which exclude the rows of 6.1 and 7.3. |
| 4 | `LaborMarketSystem` (+6) | Old wage debts, then current wages. Draws and calls on members by 5.4. |
| 5 | `CreditSystem` (+28) | Bills are serviced; new bills with the same exclusions. |
| 6 | End of the week (`pipeline.rs`, `finish_turn`) | Tolls and taxes, then operating arrears, with the own-account upkeep debt and taken-over debts included. Calls by 5.4. |
| 7 | New, directly after 6 and before the statistics | Marks for dismissal (5.8), then the top-up (5.5). |

A limit passed in step 3 or 5 leads to bankruptcy in step 2 of the next week. That lag of one week is accepted.

**Quarter opening** (`open_quarter`; nothing may be posted before its queue is read, `lifecycle.rs:77-110`)

1. New: settle every member (5.6), inside the checkpoint, so that a repeated opening repeats it.
2. Close the annual windows of entering rows, as today.
3. Forced dismissals: custody and V44, the leaving rules of 5.8, then release.
4. Other exits: 5.8, then release or closure.
5. Company tax and spin-off service of continuing companies, now with the settled coins.
6. New: continuing companies pay out their profit (5.7).
7. Hires, then new and changed roles, with the figures of 5.3 at entry.

## 9. How a row leaves each state

| State | How the row leaves it | At the latest |
|---|---|---|
| Member at 0 coins, group has free coins | Top-up | The same week |
| Member at 0 coins, group has no free coins | The group earns and tops it up; else the stall mark or the wage rule dismisses it | `stall weeks` and the next opening |
| Member at the ceiling with goods nobody buys | Stall mark, dismissal | `stall weeks` and the next opening |
| Member past the loss limit | Dismissal | Next opening |
| Company that cannot pay | Calls on partners each week; then wages stay unpaid, its members are dismissed and it closes; the debts go to the partners | `labor_forced_dismissal_weeks` and the next opening |
| Former partner with taken-over debts | Pays; or goes bankrupt | `bankrupt_weeks`, counted from the first unpaid week |
| Coins left in a company | Paid out by stake | Each opening |
| Member with an old loan or bill overdue | Mark, dismissal, then bankruptcy | Limit, next opening, one week |
| Direct hire at 0 coins | Works on the company's coins; the wage rule dismisses it | As today |
| Dismissal pending on custody or movement | The wait of 6.2 ends | `exit wait weeks` |
| Own account at 0 coins, unpaid upkeep or toll | Pays; or goes bankrupt | `bankrupt_weeks` |
| Own account, pays only now and then | The age of the oldest debt decides, so also bankrupt | `bankrupt_weeks` for that debt |
| Own account, loan or bill overdue | Bankruptcy | The limit of 7.2 |
| Bankrupt, travelling or with client goods | 6.2 | Arrival or `exit wait weeks` |
| Bankrupt, assets without bid, market or room | Goods go to the estate; the row goes on | The same week |
| Bankrupt, group short, or in the wait | Dormant | The same week |
| Dormant | Funded, transferred or hired | No time limit, because nobody is made to pay for it. It costs nothing and owes nothing; its length is measured (section 11). |

## 10. Saved data, transfers and statistics

**Saved**

| Record | Fields |
|---|---|
| Company (`agents.contracts`) | form of the stake (closed or traded) |
| Stake, per partner | company, S, currency, liability (unlimited or limited), week of entry |
| Working account, per member | company, A, K, F, share, currency, weeks stalled |
| `Dismissal` | plus cause |
| Exit record, per row | dormant since, week of the last bankruptcy, earliest restart, week of the last credit write-off, week the exit wait began |
| Estate, per row that has one | group, batches: owner, week, lots with lien, goods without a shelf, claims (rank, creditor, lot, open amount, currency), client goods held |
| Debt kinds | upkeep of an own-account row; capital debt of a company to a former partner |

An old save makes every member of a trading company or carrier an unlimited partner in a closed company: A = coins + own lots at cost − its debts (at least 0), K = F = 0, the default share, and S = its row's part of E plus an equal part of the rest of E, at least 0. Who put in what was never saved. Unpaid upkeep before the change is not invented.

**When the account changes hands:** relocation converts A, K and F, and S when the company's currency changes, at the rate used for the coins; the fee lowers A. A generation change alters only trait and memory. Closure and transfer settle by 5.8. A company that changes between trading and carriage keeps its stakes and accounts.

**Transfers.** Capital in and out, and calls: `InternalFunding`, as today. New kinds: `ProfitShare` (row to company), `PartnerDistribution` (company to partner) and `EstateRecovery` (estate to creditor). Surplus to the owner: `Transfer`. Losses: accrual `WriteOff`, with the creditor named.

**Statistics.** Members belong to the company's tax unit (`intermediation/tax/scope.rs:18-34`), so `InternalFunding`, `ProfitShare` and `PartnerDistribution` are internal and eliminated on consolidation (plan 12-11 D1). They are neither income nor property income, and the profit is taxed once, at the company. `Dividend` stays for shares. A debt that passes to a partner changes its debtor and moves no coin. New counters: bankruptcies completed by cause; write-offs by bearer and rank; recoveries; dormant rows and weeks; estates and their lots; dismissals by cause; stakes, calls and distributions; A, K and working shares by kind of company.

## 11. Acceptance

- Coins are conserved in every test and in a scratch run, and no rule here takes an account below 0.
- `coins + F = A + K + D` after each settlement with a positive profit; A, K and F are never negative. No distribution leaves E below ΣS. Examples 1 to 8 and 6.7 are tests with these numbers.
- Tests: payroll draw with and without a stake; a call that raises the stake; a leaving partner with a surplus, with a deficit and with an unpaid capital debt; a limited stake that is loaded and not called; a pledged lot through bankruptcy, save and load; foreign liquidation; an unfunded restart; a member with an old loan; closure through the last member; a repeated quarter opening settles once; two bankruptcies in a row; a stalled member.
- Save and load at every point the game can save, with accounts, estates and dormant rows.
- The probe of run 7 on the same two seeds, before and after. Must hold: no bankruptcy waits longer than its limit; no merchant loan or recourse bill is older than its limit plus the waits of section 9; no member stands at a market below W while its company has free coins and its ceiling has room; no company holds distributable coins above ΣS after an opening. Reported without a target: rows at 0 coins, dormant rows and weeks, estate lots, write-offs by bearer.

## 12. Config keys

All values are placeholders for the balancing pass. The plan fixes the final names.

| Key | Meaning | Placeholder |
|---|---|---|
| `merchants.profit_share_trading`, `_carrier` | The company's part of a row's profit, permille | 500 |
| `merchants.trade_weeks_trading`, `_carrier` | Weeks of upkeep in W above the reserve | 8 |
| `merchants.capital_ceiling` | Highest A, × W | 5 |
| `merchants.loss_limit` | L that dismisses, × W | 3 |
| `merchants.partner_reserve_weeks` | Weeks of wages a company keeps before it pays out | 13 |
| `merchants.stall_weeks` | Weeks below W, unfunded and without a trip, that dismiss | 13 |
| `merchants.loan_default_weeks`, `bill_default_weeks` | Overdue weeks that cause bankruptcy | 26, 13 |
| `merchants.exit_wait_weeks` | Longest wait for custody | 13 |
| `merchants.restart_wait_weeks` | Least weeks from one bankruptcy to the restart after the following one | 52 |
| `merchants.loan_wait_weeks` | Weeks without new credit after a write-off | 52 |

Existing keys used: `merchants.bankrupt_weeks`, `reserve_upkeep_weeks`, `loan_grace_weeks`, `labor_forced_dismissal_weeks`.

## 13. Approaches considered

1. **The company tops up working cash, takes a part of the profit and pays it out by stake** (chosen, [User 12-23]).
2. The row trades on the employer's title for a wage only: closest to "employed", but purchases, sales, liens and taxes all change.
3. A row at 0 coins may only take carriage requests: a request also needs purchase money and a bond, so it helps nobody without coins.

For unsold assets, giving pledged lots to the bill holder was considered. It hands over a lot worth more than the debt, or forces a price where there is no bid. The estate keeps the lien exact.

## 14. Open questions for the lead

1. **Does the surplus levy reach a member's own capital?** The levy takes a part of a merchant's coins above a buffer and pays it to households (`labor_market.rs:82-125`). V04 exempts employed rows, because their coins were the employer's. Now K is the member's own, and working shares and distributions collect there. Without the levy those coins do not return to households, and a merchant pays less as a partner than on its own account. *Recommended:* levy K above the buffer, never A, and amend V04. The rate stays for the balancing pass. This design leaves V04 as it is until the lead decides.

## 15. Left to the plan

- Key names, validation and section versions; the table of tests that change; which fixtures are recorded again.
- How the estate names its lots on a shared shelf cell, and how goods without a shelf enter the count of goods.
- How a taken-over wage or tax debt is collected: today wage debts are scanned by debtor group (V03).
- The rounding of a negative C and the split of one debt between two debtors.
- The split of F when several rows carry one contract (by units delivered) and for aggregate carriage.
- Rows in aggregate mode: they keep an account; which step tops them up.
- Tax treatment of recoveries and of debts that end. This design takes a debt ended by bankruptcy as no taxable income of the row.
- How the client's goods held by an estate reach their owner again.
- The later kinds of company (5.2) and bargaining over the share.
- Player-owned rows: outside Part E. Whether Parts B and C reach them today is to be checked before the task is fixed.
- A mark for dismissal must also set the record's last week: `update_dismissals` starts the record again, and drops the mark, when a missed wage finds a gap (`hiring.rs:612-614`).
- The safety span of time deposits counts grace and auction weeks only (`private_banks/term.rs`); check it against the later end of a merchant loan.
- The order of tasks. Parts B and C can be built without Part E.
