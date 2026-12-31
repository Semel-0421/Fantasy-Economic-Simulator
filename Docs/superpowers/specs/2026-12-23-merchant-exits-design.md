# Merchant exits: partnerships and working capital, bankruptcy that completes, loans that end

Status: approved by the user 2026-12-23; build starts after the statistics build joins `claude/plan4a-impl`. Korean copy: `2026-12-23-merchant-exits-design.ko.md`. Model check: `2026-12-23-merchant-exits-model.py` (section 11). Answers to each finding: `.superpowers/sdd/merchant-exits/rework-3.md` (third review), `rework-2.md` (second), `rework-1.md` (first).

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
- **[User 12-23, third decision, passed on by the lead]** The surplus levy reaches a member's own capital (5.9). The rate stays for the balancing pass.
- **[Lead]** The opening sweep stays, and coins left with the row are the company's capital. One function moves coins between group and row. Direct hires are outside Part E. The limit measures loss. Unsold assets do not pass to the owner. Restart is funded by the owning group only.
- **[Lead]** A call must not raise the payer's part of a later loss. A partner that does not work still draws by stake, but idleness leads to dismissal.
- **Reach.** Part E has only NPC parties (D5). Parts B and C apply to rows the player owns as well **[Lead]**. Today no code creates such a row: every merchant is spawned as an NPC (`merchants/mod.rs:161-163`).

## 4. Amendments to approved documents

This is the complete list. Where two older documents differ, the later one holds unless a user decision above overrides it.

| # | Document | Old text | New rule | Why |
|---|---|---|---|---|
| A1 | Plan 12-11, step 5 | "An open loan defers bankruptcy under R3." | An open loan does not defer bankruptcy; bankruptcy settles it (6.4). | [User 12-23] |
| A2 | Plan 12-11, R3 | "Preserve legacy unsettled-business deferrals." | Only the deferrals in 6.2 remain, each with an end. The rest of R3 (client goods first, only the debtor's own stock is liquidated) stands. | [User 12-23] |
| A3 | Spec 12-09, section 4 | "Settlement at maturity uses available borrower cash, realised collateral sales, then a residual claim." | The residual claim lasts until bankruptcy and ends there as the holder's loss. Until bankruptcy the text stands. | [User 12-23] |
| A4 | Spec 12-09, Q3 | "Attribute any deficiency as a remaining claim or non-recourse loss according to the instrument's terms." | The same end as A3 for a recourse bill of a merchant row. Bills of facilities are unchanged. | [User 12-23] |
| A5 | Plan 12-11, V44 and step 1a | "Exhaust row then group cash at each payable rank before advancing."; "transfer row funds internally to the employer group before paying its debt"; "use group cash first, then internal transfers by stable row ID within the payer's tax unit only" | A debt the row itself owes, taken-over debts included, is paid from the row only. For the client claims of V34 and for a debt of the group, the order of V44 (row, then group) stands for an own-account row. A company's debts are paid from company coins, company capital in the rows, unshared coins of the rows, own coins of the unlimited partners (5.4). The last step is booked to the stake; a member without a stake is not called for its own coins. | [User 12-23]; [Lead] M1 |
| A6 | Plan 12-11, V44 | ranks "① escrow … ⑤ spin-off claim" | Ranks ⑥, ⑦ and ⑧ are added for the row's own debts (6.4). | [Lead] M12, M4; [User 12-23] |
| A7 | Plan 12-11, V52 | "Until company closure or final employer liquidation, wages and taxes remain owed even after forced dismissal. At that event write off their unpaid balances once"; "Apply V34 to unpaid shipper and consignor balances"; "Neither the leaving row nor the receiver inherits those balances." | Until closure the first sentence stands. A partnership's unpaid debts (wages, client claims, taxes, operating debts) pass to the leaving partner by its part of the deficit, and when the company finally closes all of them pass to the last partner (5.8). They are written off once, at that row's bankruptcy. The receiver still inherits nothing. | [User 12-23]: unlimited liability |
| A8 | Plan 12-11, V52 | "Row debts including P5 loans stay with the row." | Stands until the row's bankruptcy, which ends them, its severance tax included. | [User 12-23] |
| A9 | Plan 12-06, 4c | "The proceeds go to that loan's own `nation` reserve and reduce the loan balance. … With no loan, the proceeds go to the households of the home node" | Vehicle proceeds are free coins of the bankrupt and follow 6.4. The vehicle is not the loan's collateral (the limit counts cargo only, `bank_npc.rs:473-475`), and V44 is later. | V44; [User 12-23] |
| A10 | Plan 12-06, 4b and 4c | "the trader float of that cell's node pays" | The local wholesaler pays from its own coins, at the dealer price. | Spec 12-09 replaced the float |
| A11 | Plan 12-11, R2 | "pool the nonnegative excess in its group" and "Record row debits = group credits as internal opening transfers." | Stands, and the row's coins are also recorded as its stake (5.3). | [User 12-23] |
| A12 | Plan 12-11, V10 | "The row keeps the cash for its first operating cycle." | Stands: the coins stay in the row as the company's capital, and are recorded as the row's stake. | [User 12-23], [Lead] M3 |
| A13 | Plan 12-11, D4, V07 and V08 | "price cash at face"; "Book amount = face cash + lot tax cost … + vehicle tax book value − debt."; "Price a paid transfer and test the receiver's ability to pay at market NAV" | Stand for a paid hire. What a leaving member holds is first set off against `C + K*` (5.8; C = 0 without a stake), so its own capital K* is never priced; only the excess is priced or becomes severance. | [User 12-23], [Lead] M6 |
| A14 | Plan 12-11, V50 | "sweep remaining company cash to the row as a tax-neutral internal transfer and close" | Stands for the last partner, as payment of its part of the equity. Earlier leavers have received theirs. | [User 12-23] |
| A15 | Plan 12-11, R7 (V48) | "later shelf-sale receipts are disposal proceeds with zero remaining deductible cost" | The receipts are the estate's. Only a surplus paid to the owner is the owner's disposal proceeds. | [Lead] M9 |
| A16 | `SYS_BANKING.md:131-132` | "the starting cash comes from the owning group, then those households" | The owning group only (plan 12-11 R2, later). | [Lead] M10 |
| A17 | `SYS_BANKING.md:138` | "the rest stays where it was" | Stands for a seizure. At bankruptcy the rest goes to the estate. | [Lead] M9 |
| A18 | Plan 12-11, P5 | "keep each debt and collateral attached to its original legal debtor and security" | Stands for the row's own debts and their collateral. A debt of the company may change its debtor to a leaving partner, who was liable for it already (5.8). | [User 12-23]: unlimited liability |
| A19 | Plan 12-11, V06 | "When the wage stays unpaid for more than a configured number of weeks, the row is dismissed by force." | Stands, and four causes are added for members: loss limit, stall, idleness, overdue loan or bill (5.8). They count as forced. | [User 12-23]; [Lead] |
| A20 | Plan 12-11, V04 and step 9; `SYS_STATE_ECONOMY.md:34`; DEC-070; `02_Data_Formats.md:147` | "Exclude these rows from the existing surplus-cash levy above the configured buffer times starting capital"; "exclude the existing levy"; "Wages are 10% a week of cash above starting cash"; "weekly wage share of a group's cash above the buffer" | A member pays the levy on its own capital above the buffer (5.9). Direct hires stay excluded. For own-account rows the base stands. | [User 12-23] |
| A21 | Plan 12-11, step 1a, quarter order | "④ Execute prior-quarter forced dismissals with V44 and severance. ⑤ Process other exits including dismissals, returns with set-off and V50–V52 closings. ⑥ Process hires, conversions, spin-offs and new companies, then choose quarterly roles." | The order stands. Members settle before all of it, and continuing companies pay out profit between ⑤ and ⑥ (section 8). | [User 12-23] |
| A22 | Plan 12-11, section 4 | "collect each debtor's unpaid shipper tolls (1b), company tax (6) and annual receivers' severance tax (9) together by oldest accrual turn" | Stands for groups and facilities. The debts of an own-account row are collected right after it acts (section 8). | [Lead] M5 |
| A23 | `SYS_MERCHANTS.md:28` and `:86`, DEC-011 | "goes bankrupt and is replaced by a new group" | The same row starts again when its group can pay the start, else it is dormant until then (6.6). | [Lead] |
| A24 | `SYS_MERCHANTS.md:51-52` and `:85`, `02_Data_Formats.md:215`; plan 12-06, 4b; DEC-093 | "goes bankrupt after 5 weeks below zero"; "cash exhausted"; "weeks below zero before bankruptcy"; "After `bankrupt_weeks − 2` negative weeks"; "its weeks below zero plus the route's turns reach merchants.bankrupt_weeks" | The age of the oldest unpaid debt decides, for bankruptcy, for the step down and for the test whether a row would last a trip (6.1). The key keeps its name. | [Lead] M12 |
| A25 | `SYS_MERCHANTS.md:64`, `SYS_BANKING.md:231` | "a group going bankrupt leaves its loan unpaid"; "a merchant group going bankrupt leaves its loan unpaid" | The loan is paid from its cargo and by 6.4; the rest is written off, and what the estate later earns is recovered. | [User 12-23] |
| A26 | `SYS_BANKING.md:228-230` | "After the grace period"; "a merchant group's cargo is sold at the nearest market and the rest is written off" | The cargo is sold after the grace period, as today. The rest is written off at bankruptcy, not before (7.2). | [User 12-23] |
| A27 | 4a L1; `SYS_BANKING.md:223` | "Collateral, loan-to-value, term, grace, seizure and auction rules are today's."; "NPC facilities and merchant groups whose cash ended a week below zero borrow the shortfall" | For merchant rows: seizure also on another continent (7.1), an end to the overdue loan (7.2), no loan on the list of bankrupts, while dormant or in the wait after a write-off (6.1, 6.6, 7.3). The rest stands. | [User 12-23]; [Lead] |
| A28 | Plan 12-06, Task 3 and its user decision 3 | "Travelling merchants and traders pay no wage levy and are taxed only (the yearly income tax)." | The levy stays and reaches members (A20). The old decision was never built: `labor_market.rs:82-125` still takes the levy and the planned key does not exist. | [User 12-23]: the levy stays; the later decisions amend the one of 2026-12-06. |
| A29 | Plan 12-11, step 5 | "Failed recapitalization leaves the row insolvent-pending without reset." | The debts end all the same, and the row is dormant until its group can pay the start (6.6). | [User 12-23]; [Lead] |

Not amended: V05, V11, V34 for claims nobody takes over, V51, P6, P7, 4a L7, T4 and G4 ("What it cannot recover is a loss of its capital"). DEC-121 stands (a restart is on a pack animal), although its reason, "the old group's vehicle was sold", may now be true only later.

**How the list was checked.** For each rule this design changes, its words (bankrupt, insolvent, replaced, dismiss, write off, unpaid, levy, surplus, sweep, row cash, group cash, internal transfer, quarter boundary, recourse, residual, seize, borrow) were searched in plan 12-11, plan 12-06, spec 12-09, 4a, `SYS_BANKING`, `SYS_MERCHANTS`, `SYS_STATE_ECONOMY`, `02_Data_Formats` and `03_Decisions`, and the hits were read against the design; in `03_Decisions` those that also name merchants, traders, carriers or groups. A script checked that each quote above stands in its document.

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
| General partnership | All unlimited | Closed | Trading companies and carriers; founded companies. |
| Limited partnership | Mixed | Closed | Founded companies. The manor and patronage design (stage 3, a draft) also uses it for a noble or patron as silent investor. "The employer puts in capital and takes a share by contract" is this form. **The first one is built (DEC-158, G6):** a noble house founds a farm run by a private enterprise of its place and holds 400 permille of its closed shares. |
| Limited liability company | All limited | Closed | Founded companies; era research after M3. |
| Joint-stock company | All limited | Traded | Founded companies; also after the unified stock market package, as a design of its own. |

- Both attributes are saved now, so the other kinds need no new fields. Founded companies may use all four kinds.
- Which kinds exist in which era, and whether the state charters them, belongs to the era research after M3.
- **`share_capital` is not reused for the partners.** Its issuers are banks, facilities and ventures (`share_capital.rs:21-27`), its holders are a nation's households, funds, groups and the player (`share_capital/companies.rs:134-153`), and it counts shares with a market price. A merchant row is none of these holders and a closed stake has no price. The joint-stock company fits it: a new issuer kind there, paid through `pay_share_holder`.

A member of a partnership is two things at once. As a **partner** it has a stake, a part of the profit and unlimited liability. As a **working row** it trades on coins the company advances and keeps a working share.

### 5.3 The figures

**One table of all figures [Lead].** Only the saved ones are stored. Each of them can change while the others and the row's assets stay the same, so none follows from the rest. "Lots" are at the lower value, except where the table says "at cost".

| Figure | Meaning or formula | Kept | Who changes it, and when |
|---|---|---|---|
| S | A partner's stake. Profit is paid by S. | Saved | Set at entry; rises by step 4 of a call (5.4); ends at leaving |
| S0 | The stake without calls. A deficit and a call are shared by S0, so who paid a call does not bear more of the next loss **[Lead, M3]**. | Saved | Set at entry |
| A | The company's capital in the row's coins and lots | Saved | Rises: top-up, outlays, a tagged debt that ends (5.4), a vehicle sold. Falls: return, settlement, a vehicle delivered |
| K | The row's own capital: working shares and payouts it has kept. After a loss it is a claim to be earned back first; what is left of it is K*. | Saved | Rises: settlement (5.6), payout (5.7). Falls: step 4 of a call, levy (5.9) |
| F | Money the company holds from this row, not yet settled | Saved | Rises: contract freight for loads it carried, step 3 of a call, the part of a vehicle's price above A. Falls: settlement, 5.7 |
| X | The part of the company's capital in this row that was already lost when the last payout reached it | Saved | Set directly before each payout to `max(0, K* − N)`; 0 after a positive profit |
| `share` | The company's part of the row's profit, in permille. The rest is the working share. | Saved | A term of the contract |
| D | All open debts of the row, whenever made (bank loan, bills, own tolls and upkeep), plus the company's open operating debts tagged with the row (upkeep, route fees, tolls, carriage damages and penalties) | Derived | |
| Z | Coins set aside but not spent, at face: deposits paid on a contract, bonds of requests, reserves of orders, freight in escrow. The company and a row can each have some. | Derived | |
| N | `coins + F + Z + lots − A − D`: what the row's assets leave after the company's capital and the debts | Derived | |
| K* | `min(K, max(0, N + X))`: the own capital that is still there. A trading loss falls on K first **[Lead, M2]**. | Derived | |
| P | `coins + F − A − K − D`: the profit to settle | Derived | |
| L | `A + D − F − coins − Z − lots at cost`: the loss for the limit of 5.8 | Derived | |
| h | `coins + Z + lots + vehicle at book − its own debts`: what the row holds | Derived | |
| W | weekly upkeep × (`reserve_upkeep_weeks` + trade weeks of the kind of company): working cash | Derived | |
| E | The partners' equity: company coins, lots and Z + the sum of `h − K*` over all rows − all debts of the company − its open spin-off claim − deposits received and not yet earned − tax of the closed quarter not yet assessed | Derived | |
| G | `E − ΣS`: what the company has earned and not paid out, or its deficit | Derived | |
| C | A partner's part of E: `S + G × S / ΣS` when G is positive or 0, `S + G × S0 / ΣS0` when it is negative. It can be negative. Without a stake it is 0. | Derived | |

- **S at entry** is the book value of what the row brings: its coins (those swept and those left with it), own lots at tax cost and vehicle at tax book value, less its debts and less the spin-off claim created for it; at least 0. `row_transfer_values().book` computes this value (`valuation.rs:128-200`). Goods held at the opening have no tax cost (V48), so there S is the row's coins. The liability is saved with S.
- **Why X [Lead, N1].** Without it, a payout to a row that has lost some of the company's capital would only fill that hole: K would rise, K* would not, and the partners would be paid the same coins again. X marks the hole as it was when the payout came. At that point `N + X = K*`, so the payout raises K and K* by the same sum. A later loss still falls on the own capital first. A later recovery restores it before the hole, because the hole is older **[Design]**.
- **Lots at the lower value:** the lower of cost and home-market value (`home_market_value`, `valuation.rs`), so dead stock buys nothing **[Lead, S3]**.
- **W.** The purchase budget is coins above the reserve weeks (`merchants/job_search.rs:214-218`), so W leaves the trade weeks to buy, bond and travel with. Loading refuses a trade-weeks key below 1.
- **Deposits received.** A trading company is the contract party (`contract_system/signing.rs:78-85`). The buyer's deposit is in its coins and only `prepaid` records it; it falls with each delivery (`supply_week.rs:539`), and becomes a debt only when the refund at the close is short (`:584-619`).
- **Tax not yet assessed.** A continuing company is assessed after the exits (`hiring/lifecycle.rs:342-344`). Until then E deducts what that assessment would give: the same `assessment` on the pending profits, less the advances paid (`tax/weekly.rs:515-528`) **[Lead, S2]**.
- **Money others still owe the company** counts in E only when it is paid, as unsold goods count in P only when they are coins **[Design]**. The one exception is what a former partner owes it (section 16).
- **Currency [Design].** A, K, F, X, P, L and W are in the currency of the row's home. S, S0, E, G and C are in the company's, that of its home. For E and for the comparison in 5.8 a row's `h − K*` is summed in its own currency and converted once, at the rate of that moment and with the rounding `valuation.rs:242-250` uses today. A call raises S by the converted amount. S and S0 are never revalued, so a move of the rate is a gain or loss in G.
- **Rounding [Lead].** One function splits an amount by weights: floor for each, then one coin each by the largest remainder, in row order for ties; equal weights when all are 0. It splits a call, a payout and |G| for C, so the parts always add up exactly.

**The vehicle** belongs to the company's capital but not to A. An order reserves the row's coins (Z); the price counts when the vehicle is **delivered**. Then A falls by the price as far as A goes, and the rest is added to F: the company owes the row what its own coins paid. When the row sells a vehicle, A rises by the proceeds. Wear lowers E. The weekly wage is the company's own cost and enters neither A nor D.

**At entry:**

| Entry | S = S0 | A | K |
|---|---|---|---|
| Partner, at the opening or in a company formed later | As above | coins left with it + own lots at cost − its debts, at least 0 | 0, as F and X |
| Paid hire: the price went to its former owner **[Lead]** | None: it is no partner | coins + own lots at cost − its debts, at least 0 | 0, as F and X |

- A row whose debts exceed what it brings at book is refused, as a partner and as a hire. It would lower the equity of the others **[Lead, S6]**.
- No path is built for a partner to join an existing company. None exists today; it would need a price for the stake.
- A member without a stake gets a working share, no distribution, and has no liability.

### 5.4 One function moves coins

Every movement between a company and a member goes through one function that takes the **purpose** and changes the account by it.

| Purpose | Coins | Account |
|---|---|---|
| Capital: top-up, `pay_funded_outlay`, carriage outlays | Company to row | A rises |
| An operating debt tagged with the row ends: the company pays it, or a leaving partner takes it over (5.8) | Company to creditor, or none | A rises, D falls |
| Return of capital; step 2 of a call | Row to company | A falls, by at most `min(A, max(0, coins − K*))` |
| Unshared coins; step 3 of a call | Row to company | F rises |
| Contract freight (`merchants/job_freight/settle.rs:482-489`, `custody/freight.rs:237-251`) | Shipper to company | F of the carrying row rises |
| Settlement and payment of F (5.6, 5.7) | Either way | F falls or ends; A is not touched |
| Own coins of a partner; step 4 of a call | Row to company | K falls, S rises |
| Payout (5.7); a capital debt paid to a row that is a member again | Company to row | X is set (5.3), then K rises |
| Protection of the company's own cargo (`merchants/job_trip.rs:392-413`) | Company to row, then spent | None: a cost of the company, with no freight against it |
| Surplus levy (5.9) | Row to households | K falls |

**Callers today**, all to be moved to it: the opening sweep (`seeding/opening.rs:114-121`); `pay_funded_outlay` (`merchants/job_coins.rs:258-295`); `fund_group_cash_from` (`hiring.rs:74-124`), and through `pay_from_unit` and `pay_from_unit_with` (`:130-215`) the payroll, company tax (`tax/weekly.rs:194`), tolls and arrears (`arrears.rs:127`, `:169`), severance tax (`income_tax.rs:273`, `:312`), upkeep during a relocation (`relocation/schedule.rs:404`) and spin-off service (`succession.rs:506`); the wage-currency helpers (`hiring.rs:219-243`, `328-404`); estate wage funding (`custody/payment.rs:287-307`); carriage outlays (`merchants/job_freight/payments.rs:104-122`, `:166-173`); freight put into escrow, which changes Z only (`carriage/dispatch.rs:343-358`, `carriage/market_load.rs:296-306`); protection funding; the closing sweep (`succession.rs:867-896`).

- Row to row (`gather_carriage_wage_shortfall`) is two movements through the company. A helper that pays households straight from a row's coins counts as a movement to the company.
- Across currencies the account records the row's side. The company bears the exchange fee, outside the account. Amounts round down; the rest stays with the payer.

**The call on partners [User 12-23].** The company's own debts (wages, client claims, taxes, tolls, operating arrears) are paid in this order:

1. The company's coins.
2. The company's capital in its rows' coins, `min(A, max(0, coins − K*))` each, in row order. This lowers A.
3. The unshared coins of its rows, `max(0, coins − A − K*)` each, measured after step 2, in row order. They are added to F **[Lead, M1]**. P does not change, and 5.6 settles them. Members without a stake are included: these coins are not yet theirs.
4. The own coins of its unlimited partners, `min(K*, coins)` each: first each partner's part by S0 (split as in 5.3), then what is still missing from partners that have coins left, in row order. This lowers K **and raises S by the same amount**, so the stake shows who paid. S0 does not change.

A call changes neither P nor `E − ΣS`; across currencies `E − ΣS` falls by the exchange fee. While G is positive, profit not yet paid out moves toward those who paid more, because profit follows S. After it, either the debt is paid or no coins are left with the company and its partners. So a call pays no less than today, when the draw takes all coins of the rows (`hiring.rs:106-112`), except the own coins of a member without a stake.

A call pays debts of the company only. It never pays a top-up, a distribution, a capital debt or the spin-off claim: spin-off service now counts and uses company coins only, while today it also counts and draws the rows' coins (`succession.rs:552-561`, `:506`). In step 4 a member without a stake or with limited liability is skipped. When all S0 are 0, the parts are equal. In a currency the company does not hold, the same order holds among the rows that hold it.

### 5.5 Every week: the top-up

Last step of the week, after payroll, tolls, taxes and operating arrears (section 8). Companies in group order, rows in row order. A member that stands at a market (not travelling), is not marked for dismissal and has coins below W receives

`min(W − coins, capital ceiling − A, free coins of the company)`

- Free coins = company coins − one week of wages for all its rows − all open debts of the company except capital debts (5.8) and the spin-off claim, at least 0. So a top-up never takes the coins of the next payroll **[Lead, S5]**. A deposit received may fund a top-up, because it is paid in advance to buy the goods; it is never paid out **[Design]**.
- **Payable coins** = free coins − deposits received − tax not yet assessed, at least 0. Whatever a member gets for good is paid from these only: F, what a leaver is owed, capital debts and profit **[Lead, N3]**.
- The capital ceiling is a multiple of W. It stops further capital; by itself it is not a reason to dismiss.
- On the road the row pays from its coins and `pay_funded_outlay` covers the shortfall as today, which raises A.
- **Aggregate mode.** A member at an aggregate node, without a trip or a request, neither acts nor pays upkeep (`merchants/job.rs:372-386`, `:421-438`). It gets no top-up, and its weeks count for neither stall nor idleness. It keeps its account and settles each quarter. The top-up starts in the week it is stepped again.

Carriers get the same top-up. Their members need coins for a request: the budget returns at 0 (`merchants/job_requests.rs:96`) and the bond must be in hand (`:266-267`).

### 5.6 Every quarter opening: each row settles

First step of the opening, for all members, before exits are priced and before company tax and spin-off service. First every row does 1 to 4, then the company does 5, so no row stays unpaid because a later row pays in **[Lead, T3]**.

1. Profit `P = coins + F − A − K − D`. Lots and Z count nothing until they are coins again, so unsold goods, goods on the road and bonds only delay sharing.
2. If `P > 0`: the company's part is `e = floor(share × P)`, K grows by the working share `P − e`, and X becomes 0, because the company's capital is complete again. If `P <= 0` nothing is shared (`e = 0`) and K does not change: the loss is carried.
3. The company already holds F, so F first returns capital: A and F both fall by `min(A, F)`. What is left of F pays e, and the rest of e moves from the row to the company. This is a settlement, not capital, so A does not rise.
4. Capital the row does not need returns: `min(A, max(0, coins − max(W, K*)))`, and A falls.
5. The company pays the F that is still open, in row order, from its payable coins. What it cannot pay stays open and comes first in 5.7.

After a positive P, `coins + F = A + K + D`, so nothing is shared twice. As K grows past W the company still takes its part of profit it did not finance: the share is the price of the contract, not interest on A.

### 5.7 Then the company pays out its profit

**[User 12-23]** The company's profit goes to the partners by stake. After company tax and spin-off service, a continuing company pays:

1. **F that is still open**, in row order, from payable coins. Nothing is distributable while F is open **[Lead, T3]**.
2. **Open capital debts (5.8), oldest first**, whether or not it has a surplus **[Lead, M4]**, from **distributable coins** = payable coins − what its rows lack to W − `partner reserve weeks` of wages, at least 0. They are debts, so paying them changes coins and debts alike and leaves E as it was.
3. **The profit B**, split among the partners by S. B is the largest amount up to `max(0, E − ΣS)` that the distributable coins cover when what the rows lack to W is counted **after** the payout: the payout itself fills their working cash, and counted before it, coins above ΣS would stay in the company **[Design]**. A coin that rounding leaves distributable is paid by the same rule. **[amended 2026-12-25 (fault repair: the repeat paid out as profit what was set aside as a loan), confirmed by the user]** B is paid once. What a row still lacks to W after it stays set aside in the company for the top-up (5.5), and the few coins that rounding leaves distributable (less than one a partner) stay for the next opening.

- **[Lead 12-25, fault repair under the user's order of that day]** A partner's share of B that the exchange cannot change into the partner's currency stays in the company as **owed to that partner**, kept per partner in the company's currency. It is not spread over the other partners. At each payout it comes after the capital debts (step 2) and before new profit (step 3), as far as the exchange changes it, and only out of `max(0, E − ΣS)`: if the company has lost capital in between, the owed share waits until it is earned back, like any profit. Coins owed are not distributable as new profit, and they count toward what that partner's row lacks to W, as a payout does. A leaving partner's part includes what it is owed, and a move of the company to another currency converts it. A payout that brings no coin to a row leaves its X (5.3) as it was. Limit known to the lead: the other partners have their coins while this one holds a claim that a later loss can delay; booking it as a debt of the company would end that and is left for the balancing pass.
- `E − ΣS` is what the company has earned and not yet paid out, after wages, taxes, losses and wear. If the company has lost capital, nothing is paid until it is earned back.
- The coins go to the partner's row and raise its K and K* alike (X, 5.3). They are not an expense of the company and are not taxed again (as plan 12-11 P1 treats dividends).
- A partner that does not work draws by its stake like any other: the stake earns, not the work. Its idleness is a matter for 5.8 **[Lead]**.

### 5.8 The limit, dismissal and leaving

**Loss** is L of 5.3. Capital that stands in cargo or in a bond is not a loss **[Lead]**. A member is marked for dismissal when

- `L >= loss limit × W`; or
- the top-up could not fill it to W, because A is at the ceiling or the company has no free coins, and it stood without a trip, for `stall weeks` in a row; or
- it started no trip and took no request or load for `idle weeks` in a row, whatever coins it has **[Lead]**. Weeks on the road, in a wait of 6.2 or in aggregate mode do not count. Without this mark a partner whose distributions cover its upkeep would cost the company a wage for ever; or
- its bank loan or bill is overdue past the limit of 7.2. A member does not go bankrupt, so it must first leave.

The mark is the existing `Dismissal` record with a trigger week and a new cause. As today it is carried out at the next quarter opening, and once set it stays (`hiring.rs:589-601`).

**When a member leaves**, for any reason, with or without a stake, the idle partner included:

1. It has settled as in 5.6. Then the rest of A comes back as far as coins above its own capital go: `min(A, max(0, coins − K*))`.
2. The company pays its debts in the order of V44 and 5.4.
3. **It is entitled to `C + K*`** (5.3) and holds h, which it keeps. A member without a stake is settled like a partner with C = 0 **[Lead, N2]**.
   - If `C + K* > h`, the company pays it the difference from payable coins. What it cannot pay is a saved **capital debt** to the former member, junior to all other debts of the company. It is the row's property: it is no part of a later stake, and at the row's bankruptcy it passes to its estate.
   - If `C + K* < h`, it owes the difference. It pays from its own coins; then with unpledged lots at the lower value, none while it owes a bank loan, whose collateral they are; then a capital debt the company owes to it is set off. A partner then **takes over debts of the company** of that amount, in the order of V44 and then capital debts, each with its creditor, currency and age. A debt tagged with a row that stays counts for that row as paid by the company: its A rises (5.4). Otherwise its D would fall and show a profit nobody made **[Design]**.
   - What then remains is priced and paid by the receiving group, or becomes severance, as today (V07, V08), up to what the row still holds. **What it owes beyond that is its own debt to the company [User 12-23]** (section 16).
4. A, K, F and X end. K* already contains F, so F is not paid again. A loss of A is already in E, so the partners bear it.

The row keeps its coins, vehicle and own debts and is on its own account. A partner that has settled this way is free of the company's other debts; those that remain stay liable.

**When the last partner leaves and members without a stake remain**, its part is all of E, so what stays is a company whose assets equal its debts at book. The member with the longest service (then the lowest row) becomes its partner with S = S0 = 0 and unlimited liability from that week **[Design, S5]**. It gets nothing for free. From then on it draws the profit. So a company always has a partner, and no coins are left without an owner.

**A capital debt that exists at the takeover never passes to the successor [Lead, T2].** The company goes on paying it by 5.7. When the successor leaves, that debt counts in E at most at what the company's property then brings above its other debts, the vehicle at the dealer's bid. Up to that sum the successor pays for the property it keeps, from its coins and else as a debt of its own at rank ⑧. When the company closes, the rest ends as the loss of the former partner. Other debts pass as for every partner.

**The last member** is therefore a partner, and its part is all of E. The company closes as today (`succession.rs:650-688`): tax, V44 ranks, V51, then its coins and lots go to it. **Debts still unpaid pass to it with them and are not written off;** capital debts among them it pays at once as far as its coins go. On its own account they fall under Part B: its assets are sold for the creditors, and only what is still unpaid is written off. This is how creditors reach the members. The spin-off claim is the exception: it is the former owner's capital, so its rest is written off as today (V11).

**When the company cannot close yet [Lead, N4]**, because for example someone still owes it money (`succession.rs:728`), a forced member leaves all the same (`hiring/lifecycle.rs:916-918`) and the company is retained (`retain_estate`):

- The member pays what it owes under step 3 in coins and lots, and these stay in the company. No debt passes to it and nothing is paid to it yet.
- The company keeps its debts and its goods together. It pays its debts first, by rank, from every coin it receives.
- When nothing blocks it any more (`succession.rs:699-719`), it closes: goods, coins and unpaid debts pass to its last member in one step. If that row went bankrupt since, they pass to its estate as a batch of their own: the goods pay these debts first, a surplus goes to the older batches.
- Until then no company hires the row, because what may still pass to it would mix with the new employer's capital **[Design]**.

Exits at one opening run in group and row order. The order decides which creditor meets which partner (example 8), not how much a partner bears; this is accepted. A company whose last member is dismissed closes; this is accepted too, because it has nobody to work.

### 5.9 The surplus levy

**[User 12-23, passed on by the lead]** The levy takes a part of a merchant's coins above a buffer each week and pays it to households (`labor_market.rs:82-125`). V04 exempts employed rows, because their coins were the employer's. K is the member's own, so the exemption ends for it:

- Base: `min(K*, coins)` above the buffer. K* and not K, because after a loss a part of the coins up to K is the company's capital. So the levy never reaches A or F.
- It lowers K. S and S0 do not change.
- It runs after the collection of debts, in step 7 of the week. Today it runs right after payroll (`labor_market.rs:62`), before taxes and arrears, and would take coins that creditors can still call. The whole levy moves there; for an own-account row the base stays as it is. In the last week of a quarter employment is updated between the two places (`labor_market.rs:63-65`), so that week's levy uses the new rate; this is accepted **[Lead, T5]**.
- Buffer and rate are today's keys (`labor.merchant_buffer_permille`, `labor.merchant_wage_permille`) and are set in the balancing pass. Direct hires stay exempt.

*Example:* A = 100, K = 400, coins 500, buffer 300, rate 10% (full employment): base 400 − 300 = 100, levy 10. K = 390, coins 490, A = 100. After a loss of 200 instead: coins 300, K* = 200, below the buffer: no levy.

### 5.10 Worked examples

Company's part 50%, W = 100, S0 = S unless stated, lots worth at least their cost, no wages, taxes or vehicles unless stated.

**1. Profitable quarter, two partners.** R1 brings 300, R2 100: S = 300 and 100. The opening leaves each 100 (A = 100) and sweeps 200. E = 400 = ΣS. R1 earns 80, R2 nothing. R1: P = 180 − 100 = 80; e = 40, K = 40, coins 140; return min(100, 40) = 40: A = 60, coins 100. Company: 200 + 40 + 40 = 280. E = 280 + (100 − 40) + 100 = 440; 40 is paid out: R1 30, R2 10. End: company 240, R1 130 (K = 70), R2 110 (K = 10). Check: 480 = 400 + 80. R1 earned 40 for its work and 30 on its stake.

**2. Loss, then recovery.** One partner, S = 300: company 200, A = 100, coins 100. It loses 50 and is topped up by 50: company 150, A = 150, coins 100. P = −50: nothing shared. E = 250 < 300: nothing paid out. Next quarter it earns 90: coins 190, P = 40; e = 20, K = 20, coins 170; return min(150, 70) = 70: A = 80, coins 100. Company 240. E = 240 + 80 = 320: 20 is paid out. End: company 220, coins 120, K = 40. The partner's own 40 is the net profit of 90 − 50.

**3. Enters with cargo** (the row's account only). Coins 10, own lots that cost 90, no debt: S = 100, A = 100, K = 0. Top-up 90: A = 190, coins 100. The cargo sells for 110: coins 210. P = 210 − 190 = 20, the true profit. e = 10, K = 10, coins 200; return 100: A = 90, coins 100.
*With an old loan instead:* coins 100, loan 60: S = 40, A = 40, D = 60, P = 100 − 40 − 60 = 0. Repaying 60 leaves coins 40, D = 0, P = 0. If D left out the old loan, the entry would show a false profit of 60.

**4. Payroll draw.** The company has 0 coins and owes wages of 260. R1: S = 300, A = 100, K = 50, coins 150. R2: S = 100, A = 100, K = 30, coins 130. Step 2 takes 100 from each; step 3 finds nothing unshared. The missing 60 is called by S0: 45 from R1, 15 from R2. Wages are paid in full. R1: coins 5, K = 5, S = 345. R2: coins 15, K = 15, S = 115. S0 stays 300 and 100. Check: 280 = 260 + 20.
*With wages of 300:* 100 is missing after step 2. By S0 75 and 25; R1 has only 50; R2 gives 25 and then its last 5. 80 is paid and 20 stays the company's wage debt.

**5. A cost left as a debt of the company.** A = 100, K = 0, coins 160, unpaid upkeep 30: D = 30, P = 30, not 60. e = 15, K = 15, coins 145; return 45: A = 55, coins 100 = A + K + D. When the company pays the 30: A = 85, D = 0, still 100.

**6. Dismissal below capital.** Loss limit 1 × W. S = 165 each, company 0 coins, no debts. R1: A = 230, K = 40, coins 30, lots at cost 70. R2: A = 100, coins 100. L of R1 = 230 − 30 − 70 = 130 ≥ 100: marked. At the opening P < 0 and K* = min(40, max(0, 100 − 230)) = 0: its own 40 is lost. Its 30 coins return. E = 30 + 70 + 100 = 200, G = −130, so C = 165 − 65 = 100. R1 holds h = 70 in lots and gets 30 coins. The company goes on with R2: E = 100. Check: R1 lost 40 alone; the other 130 is shared 65 and 65.
*Not marked:* A = 300, coins 60, cargo at cost 250: L = −10.

**7. Carrier row.** One partner, S = 300: company 200, A = 100, coins 100. In the quarter it spends 130 on upkeep and tolls and is topped up by 130: company 70, A = 230. The company receives contract freight of 300 for its loads: company 370, F = 300. P = 100 + 300 − 230 = 170; e = 85, K = 85. F repays A in full (230), F' = 70, and 15 moves from row to company: coins 85, company 385. E = 385: 85 is paid out. End: company 300, coins 170. Check: 470 = 300 − 130 + 300. The next top-up is 0, as coins are above W.

**8. The company cannot pay and creditors reach the members.** Two partners, S = 300 and 100, no coins anywhere: the weekly draws took the company's capital. The company owes wages 200 and tax 40. R1 has a cart at book 50, R2 one at 30. After 13 unpaid weeks both are dismissed. E = 80 − 240 = −160, G = −560.
R1: C = 300 − 420 = −120, h = 50: it owes 170, has no coins, and takes over wages of 170. The company has wages 30 and tax 40 left.
R2, the last: E = 30 − 70 = −40 = C, h = 30: it takes over 70, that is wages 30 and tax 40. The company closes and nothing is written off.
The debts are older than `bankrupt_weeks`, so both rows go bankrupt the next week. R1's cart brings 35, all to the households. R2's brings 20, also to them. Written off: wages 135 and 10, tax 40. The creditors got 55 of 240. Today they get 0 at the closure and both rows keep their carts.

**9. A call reaches unshared coins (M1).** One partner, S = 100, A = 100, K = 0, coins 160. The company has 0 and owes wages of 160. Step 2 takes 100: A = 0. Step 3 takes 60: F = 60. All 160 is paid, as today; without step 3, 60 would stay unpaid. P was 160 − 100 = 60 and is 0 + 60 = 60. At the opening e = 30, K = 30. A is 0, so F' = 60 and the company owes the row 60 − 30 = 30; it has no coins, so F = 30 until the next opening. Check: coins 0 + F 30 = A 0 + K 30. E = −30, that is S 100 − wages 160 + the company's part 30.

**10. A row loses its own capital (M2).** S = 100 each, company 100. R1: A = 0, K = 300, coins 300. R2: A = 100, coins 100. E = 100 + 0 + 100 = 200. R1 loses 200 of its own coins: coins 100, K* = min(300, 100) = 100. E = 100 + (100 − 100) + 100 = 200, unchanged. R2 leaves: its 100 returns, C = 100, h = 0, and it is paid 100. End: company 100, R1 100, R2 100. Check: 300 = 500 − 200, and R1 bore the 200 alone. Its next 200 of profit restores K before anything is shared.

**11. A call does not raise the payer's loss (M3).** S = S0 = 100 each, debts 200, no assets but R1's own 80 (K = 80). The call takes 80: S = 180 and 100, S0 = 100 and 100, debts 120, E = −120, G = −400. C1 = 180 − 200 = −20, C2 = 100 − 200 = −100. R1 takes over 20 of the debts, R2 100. Each bears 100: R1 80 + 20, R2 100; sum 200. By S instead of S0, R1 would owe 77 and bear 157.

**12. A vehicle dearer than A (S8).** A = 60, K = 100, coins 160: P = 0. A cart of 100 is ordered: coins 60, Z = 100, K* = 100. On delivery Z = 0, A = 0 and F = 40: P = 60 + 40 − 0 − 100 = 0. The company pays the 40 at the opening. Without F, P would be −40 and the row's next 40 of profit would pay for the company's cart.
*It leaves without a stake while the company has 0 coins (N2):* K* = min(100, 60 + 40) = 100, C = 0, h = 60 + 100 = 160. It owes 60 and pays them in coins. It keeps the cart, worth its 100, and F ends. If F were a claim beside this, it would get 140.

**13. A payout to a row with a carried loss (N1).** S = 300 each, company 500. R1: A = 150, coins 100, K = 0 (it lost 50). R2: A = 100, coins 100. E = 500 + 100 + 100 = 700, G = 100: 50 each. Before it X of R1 is max(0, 0 − (100 − 150)) = 50. After it R1 has K = 50, coins 150 and K* = min(50, 150 − 150 + 50) = 50, R2 K* = 50, and E = 400 + 100 + 100 = 600 = ΣS. At the next opening 50 of A returns from R1: coins 100, K* still 50, E still 600, nothing more to pay. Without X, K* of R1 would be 0, E 650, and the 50 would be paid out again.

**14. A deposit is not paid to a leaver (N3).** S = 100 each. The company has 80, all a deposit. R1 holds nothing; R2 has A = 200 in lots. E = 80 + 200 − 80 = 200, C = 100 each. R1 leaves: free coins are 80, payable coins 0. It gets a capital debt of 100, and the 80 stay for the buyer. E is then 280 − 80 − 100 = 100, the part of R2.

**15. The last member leaves and the company cannot close (N4).** Lots 100, wages owed 100, and a client still owes the company 30. The company is retained with both. The client pays: 30 go to the wages. It closes: lots 100 and wages 70 pass to the row together. If the row went bankrupt meanwhile, both pass to its estate; the lots bring 90: 70 to the households, 20 to the row's owner.

**16. A successor and an old capital debt (T2).** R1 (S = 100, no coins) is the only partner, R2 a hire with K = 80, coins 80 and the company's cart at book 100, for which the dealer bids 40. E = 100. R1 leaves with a capital debt of 100; R2 becomes the partner, E = 0. R2 leaves as the last: the property brings 40, so the debt counts at 40, E = 60 and `C + K* = 140` against h = 180. R2 pays 40 and keeps 40 coins and the cart, together 80 at the bid. R1 gets 40 of its 100 and loses 60.

**17. A leaver owes its deficit (section 16).** S = 100 each, the company has 0 coins and has spent a deposit of 80. E = −80, C = −40 each. R1 leaves and holds nothing: it owes the company 40. E is then −80 + 40 (the claim) = −40, all of it R2's part, as before the exit. If R1 earns 40, it pays them and the debt ends; E stays −40. If it earns nothing, it goes bankrupt after `bankrupt_weeks`, 40 are written off, and E falls to −80. The same sums hold when the 80 are tax not yet assessed.

## 6. Part B: bankruptcy completes

### 6.1 Who and when

Rows on their own account. The week's list of bankrupts is every such row for which one of these holds:

- **its oldest unpaid own debt is at least `bankrupt_weeks` old.** Own debts here are upkeep and route fees, tolls, taxes, and what it took over from its company (5.8): wages, client claims, taxes, operating debts and capital debts, and what it owes its former company (section 16). A capital debt counts from the week it was taken over, because it was not due before; the others keep their age. Today unpaid upkeep of an own-account row is only a journal note (`merchants/job.rs:753-757`) and one paid week resets the count (`:764-768`). It becomes a saved debt of the row. The age of the oldest debt replaces the count of weeks, so one paid week no longer resets it. The test whether a row would last a trip reads the same count today (`merchants/job_sales.rs:187`) and takes the age too;
- its bank loan is overdue past the loan limit, or its recourse bill is unpaid past the bill limit (7.2).

**A row that can pay is not bankrupt [Lead, M5].** Directly after the row has acted, and before the test, its own debts are collected from its coins: oldest first, at the same age in the order of 6.4. This one pass serves every kind of debt named above, whoever the creditor is; loans and bills keep their own service (steps 3 and 5 of the week). The test then looks at what is still open. The payroll scans wage debts by debtor group (V03) and does not find a debt whose debtor is a row, so the pass is needed for them too.

**Before it (plan 12-06 4b):** when the oldest debt is `bankrupt_weeks − 2` old, a cart or wagon goes one step down if the local wholesaler bids for it. The coins are the row's. Without a bid nothing happens. A task of its own.

**No new credit:** a row on the list, or whose settlement waits, draws no bill and no loan, and its lots are not offered as collateral. This removes the bill on its own estate cart.

### 6.2 What may still wait, and how it ends

| Wait | Ends |
|---|---|
| Travelling | At the arrival week. |
| Arrived, but held because the shelf has no room for the load: today without an end (`merchants/job.rs:551-555`) | When it fits; at the latest after `exit wait weeks` from the first held week. Then the row has arrived, and the estate holds the load that does not fit as custodian in the owner's name. |
| Client goods or a facility-direct load on the row | When returned or delivered; at the latest after `exit wait weeks`. Then the estate holds them as custodian in the owner's name. They are never liquidated, and the claim for the delay enters rank ③. |
| Custody opened this turn | Next week, as today. |
| Dismissal pending because custody or movement blocks release | As the rows above; the release then runs at the next quarter opening. |

These no longer refuse bankruptcy: an open loan, an owed bill, a held bill (an asset, passes to the estate), a supply contract as buyer or seller (closed; undelivered prepayment is a claim at rank ③), another continent (settled where the row stands, proceeds converted to the home currency, the fee paid from the proceeds), assets without a bid (6.3), and a group short of coins (6.6).

### 6.3 Liquidation and the estate

Own cargo, own shelf lots and the vehicle are offered to the wholesaler at the dealer price where the row stands, as today (`bank_seizure.rs:36-65`). What no dealer takes moves, with its cost and freight record, to the row's **estate** **[Lead]**. Spec 12-09 already asks for this: "Unsold units remain in the estate and do not pass automatically to a replacement merchant."

- The estate is a saved group of its own kind, following `KIND_COMPANY_ESTATE` and `CompanyEstate` (`succession.rs:690-697`). One per row, used again at a later bankruptcy with a new batch of claims, so their number is bounded by the number of rows.
- A group can own shelf lots but not cargo. Goods without a market or shelf room stay in the estate's record at the node where they lie and go on the shelf when there is room.
- Lots are for sale to everyone. They pay storage and commission as any lot. The owner may buy like any other buyer, at the shelf price.
- **Storage.** The balance is kept per market and seller (`../economy/markets/storage.rs:20-36`). What the row still owes at a market moves to the estate with its lots there. It is taken from sale proceeds, at most the proceeds (`../economy/settlement/charges.rs:54-60`), before the creditors, as a market charge. What is left when the estate ends is written off, borne by the operator of that market **[Lead]**.
- The estate carries the claims that were written off, each with rank, creditor, amount and, for a secured claim, its lot. A pledge must match a merchant or facility borrower (`credit/secured.rs:98-103`, `:156`), so the bill is closed and its lien continues here as a claim on that lot. No bill has an estate as borrower.
- Receipts are paid out every week in the order of 6.4. Only when all claims of a batch are paid does a surplus go to the owning group.
- The estate pays no upkeep and no wage, takes no credit and makes no trips. It holds the bankrupt's bills and capital claims and collects them. It ends when it holds nothing. It has no time limit, because no row waits for it and its creditors have already booked their loss.

### 6.4 The complete order of payment

| Rank | Claim | Paid from | Bearer of what is unpaid |
|---|---|---|---|
| Lien | A bill, from its pledged lot; a bank loan, from cargo aboard. After market charges. | Proceeds of that asset | Continues at ⑦ |
| ① | Client escrow by delivered share (V44) | The escrow, not the row's coins | Nobody |
| ② | Wages the row took over from its company; wages a group owes for this row (V44) | Taken-over wages: row only. Others: row, then group | The households for taken-over wages. A group's own debt stays owed (V52). |
| ③ | Shipper and consignor claims (V34), those taken over included; prepayments of closed supply contracts | Taken-over claims: row only. Others: row, then group | The client; written off once |
| ④ | Tax: the row's severance tax and taxes it took over; the group's company tax | The row's: row only. The group's: row, then group | The treasury for the row's own tax. A group's own debt stays owed (V52). |
| ⑤ | Spin-off claim | Nothing in insolvency (V44) | Stays with the company |
| ⑥ | The row's upkeep, route fees and tolls and operating debts it took over, oldest first | Row only | Households for upkeep and fees, the treasury for tolls, the client for damages |
| ⑦ | The rest of the bank loan and of bills, a claim taken over by a guarantor included; pro rata | Row only | The lender: a national bank's reserve, a private bank's capital, its time depositors in proportion (4a T4), a guild, the lending group or the guarantor |
| ⑧ | Capital debts to former partners the row took over (5.8), and what it owes its former company (section 16), pro rata | Row only | The company for what the row owed it. Else the former partner. Its claim was capital, so it comes after every lender **[Lead, M4]**. |
| ⑨ | Surplus | Row | Goes to the owning group |

- For a debt of the row itself the group's coins are not called: the owner of a merchant put in its start and no more **[Design]**.
- Bankruptcy makes every debt of the row due. A guarantor pays the holder at once and takes the holder's place at ⑦ (`private_banks/guarantee.rs:44-59`).
- Pro rata at ⑦ and ⑧: floor for each, then one coin each by the largest remainder, then the lower claim number. No lender has a better right than another once its collateral is spent **[Design]**.

### 6.5 The write-off

What is unpaid after ⑧ is written off in the same week, once, by creditor and currency, and the debt ends. No coin moves. Loans use `close_npc_loan` and `book_loss` (`bank_npc.rs:106-121`, `private_banks/lender.rs:387-398`), which already split the loss between capital and term depositors. Bills use the write-off of `service_bills`, count as a default of the group and release pledge and reserve. Later receipts of the estate are booked as recoveries to the bearers of the loss, in proportion.

Transfers are capped at the payer's coins and a write-off moves none, so no account can go below 0.

### 6.6 Restart or dormancy

The debts have now ended, whatever the group holds. Then:

- If the group has the coins, the same row starts again as today (`merchants/bankrupt.rs:120-199`): starting capital from the owning group only, a pack animal, new trait and memory.
- Otherwise, or while an earlier bankruptcy of the row lies less than `restart wait weeks` back, the row is **dormant** **[Lead]**: at home, no upkeep, no trips, no credit, no bankruptcy attempts, not counted in the scores of merchant traits. This is the cooldown against a row that drains its group again and again. A first bankruptcy may restart at once.
- Dormancy ends when the group can pay the start (checked weekly in row order, after the wait), when the row is transferred to a group that can, or when it is hired: a company takes it with nothing in its account and tops it up. A dormant row stands at home with 0 or more coins, so it remains a candidate at quarter openings (`seeding/opening/opportunities.rs:153-161`).

### 6.7 Worked examples

**A bankruptcy.** An own-account row has 5 coins, a cart, cargo, and one pledged lot. It owes upkeep 30 and toll 10, a bank loan of 200 and a recourse bill of 40. Its group has 50; a start costs 100.

- The dealer pays 60 for the cargo. The loan has the lien: 140 left. No bid for the cart or the pledged lot.
- The 5 coins go to ⑥, to the oldest upkeep: 25 of upkeep and 10 of toll remain.
- Written off: households 25, treasury 10, the bank 140, the bill holder 40. The cart and the lot, with its lien, go to the estate. The group has 50 < 100: the row is dormant with no debts.
- Later the cart sells for 45. It has no lien: 35 to ⑥ in full, 10 to ⑦ pro rata 140 : 40 = 8 and 2.
- Later the lot sells for 50: 38 to the bill in full, 12 to the bank, whose open claim is now 120. Its owner gets nothing.

**A row that can pay (M5).** `bankrupt_weeks` is 5. An own-account row travels five weeks without coins and owes 50 of upkeep, 10 for each week, the oldest five weeks old. It arrives and sells for 500. The pass after it acts pays the 50: 450 coins, no debt. The test finds nothing, and the row keeps its cart. Had it sold for 30, the three oldest weeks would be paid; the 20 still open are younger than five weeks, so it is not bankrupt either.

## 7. Part C: a merchant's loan or bill ends

### 7.1 Seizure

The bank seizes cargo wherever the row stands when it does not travel. Today it returns when the row is on another continent (`bank_npc.rs:270-272`). It still sells only what a dealer bids for, and coins are converted as in other foreign sales. Cargo reserved for a request stays excluded. Limit and collateral do not change (4a L1, A27).

### 7.2 The end

- A bank loan overdue for more than `loan default weeks` leads to bankruptcy, or for a member to the mark of 5.8. The key must exceed `loan_grace_weeks`, so seizure always comes first. That the remainder is then lost is already in `SYS_BANKING.md:229-230`: "a merchant group's cargo is sold at the nearest market and the rest is written off." Only its week is new (A26).
- Merchant loans go to NPC rows only (`bank_npc.rs:455`). For a row the player owns, this part therefore works on its bills; the loan rule applies if it ever has one.
- A recourse bill unpaid for more than `bill default weeks` after its due week does the same. Until then recourse works as today: payment each week, then the collateral, and the guarantor pays the holder on the due week.
- A non-recourse bill ends as today.

### 7.3 After a write-off

A row whose loan or bill was written off gets no new bank loan and draws no new bill for `loan wait weeks` **[Lead, S5]**. The week is saved with the row and stays with it through restart, hire and transfer.

## 8. Order of steps

**Week**

| # | When | Step |
|---|---|---|
| 1 | `MerchantSystem` (phase Agents) | Rows act; upkeep, fees and tolls are paid or become debts. Dormant rows are skipped. |
| 2 | Same, after the job | First the own debts of own-account rows are collected (6.1). Estates pay out receipts. Then dormant rows are checked for funding, then this week's bankruptcies run. All in row order. |
| 3 | `BankSystem` (Finance, +0) | Instalments, seizure, overdue weeks, then new loans, which exclude the rows of 6.1 and 7.3. |
| 4 | `LaborMarketSystem` (+6) | Old wage debts, then current wages. Draws and calls on members by 5.4. |
| 5 | `CreditSystem` (+28) | Bills are serviced; new bills with the same exclusions. |
| 6 | End of the week (`pipeline.rs`, `finish_turn`) | Tolls and taxes of groups and facilities, then operating arrears of companies. Calls by 5.4. Own-account rows were served in step 2. |
| 7 | New, directly after 6 and before the statistics | The surplus levy (5.9; in the last week of a quarter with the new employment rate), then marks for dismissal (5.8), then the top-up (5.5). |

A limit passed in step 3 or 5 leads to bankruptcy in step 2 of the next week. That lag of one week is accepted.

**Quarter opening** (`open_quarter`; nothing may be posted before its queue is read, `lifecycle.rs:77-110`)

1. New: settle every member, rows first and then the company (5.6), inside the checkpoint, so that a repeated opening repeats it.
2. Close the annual windows of entering rows, as today.
3. Forced dismissals: custody and V44, the leaving rules of 5.8, then release. E deducts the closed quarter's tax although it is assessed only in step 5 (5.3), so a leaver bears its part, and that tax is not paid out to it (5.5).
4. Other exits: 5.8, then release or closure.
5. Company tax and spin-off service of continuing companies, now with the settled coins. What the exits themselves change in the tax (severance) stays with the partners that remain.
6. New: continuing companies pay open F, capital debts, then their profit (5.7).
7. Hires, then new and changed roles, with the figures of 5.3 at entry.

## 9. How a row leaves each state

| State | How the row leaves it | At the latest |
|---|---|---|
| Member at 0 coins, group has free coins | Top-up | The same week |
| Member at 0 coins, group has no free coins | The group earns and tops it up; else the stall mark or the wage rule dismisses it | `stall weeks` and the next opening |
| Member at the ceiling with goods nobody buys | Stall mark, dismissal | `stall weeks` and the next opening |
| Member past the loss limit | Dismissal | Next opening |
| Member with coins that does not work | Idle mark, dismissal; it leaves as a partner with its part of E | `idle weeks` and the next opening |
| Company that cannot pay | Calls on partners each week; then wages stay unpaid, its members are dismissed and it closes; the debts go to the partners | `labor_forced_dismissal_weeks` and the next opening |
| Company without a partner | The longest-serving member becomes its partner (5.8) | The same opening |
| Capital debt of a company | Paid from distributable coins at each opening, before profit; at closure it passes to the last member, but one older than that member's takeover only up to the property it keeps (5.8) | No time limit while the company lives: it is capital, and no profit is paid before it |
| Last member gone, company retained | The row is on its own account at once. The company pays its debts first and closes when nothing blocks it; the rest passes to the row or its estate (5.8) | The row: the same opening. The company: no time limit; no row waits for it, only a new hire of that row does |
| Former partner with taken-over debts, a capital debt included | Pays; or goes bankrupt, and the rest is written off at ② to ⑧ | `bankrupt_weeks`, counted from the first unpaid week; for a capital debt from the takeover |
| Coins left in a company | Paid out by stake | Each opening |
| Member with an old loan or bill overdue | Mark, dismissal, then bankruptcy | Limit, next opening, one week |
| Direct hire at 0 coins | Works on the company's coins; the wage rule dismisses it | As today |
| Member marked, arrival held at a full shelf | 6.2, then release | `exit wait weeks` and the next opening |
| Dismissal pending on custody or movement | The wait of 6.2 ends, then release | `exit wait weeks` and the next opening |
| Own account at 0 coins, unpaid upkeep or toll | Pays; or goes bankrupt | `bankrupt_weeks` |
| Own account, pays only now and then | The age of the oldest debt decides, so also bankrupt | `bankrupt_weeks` for that debt |
| Own account, loan or bill overdue | Bankruptcy | The limit of 7.2 |
| Bankrupt, travelling, held at a full shelf or with client goods | 6.2 | Arrival, then `exit wait weeks` |
| Bankrupt, assets without bid, market or room | Goods go to the estate; the row goes on | The same week |
| Bankrupt, group short, or in the wait | Dormant | The same week |
| Dormant | Funded, transferred or hired | No time limit, because nobody is made to pay for it. It costs nothing and owes nothing; its length is measured (section 11). |

## 10. Saved data, transfers and statistics

**Saved**

| Record | Fields |
|---|---|
| Company (`agents.contracts`) | form of the stake (closed or traded) |
| Stake, per partner | company, S, S0, currency, liability (unlimited or limited) |
| Working account, per member | company, A, K, F, X, share, currency, week of entry, weeks stalled, weeks idle |
| `Dismissal` | plus cause |
| Exit record, per row | dormant since, week of the last bankruptcy (it also tells a retained company whether its last member went bankrupt since), earliest restart, week of the last credit write-off, week the exit wait began |
| Estate, per row that has one | group, batches: owner, week, lots with lien, goods without a shelf, claims (rank, creditor, lot, open amount, currency), claims it owns, client goods held |
| Debt kinds | upkeep and route fees of an own-account row; capital debt of a company to a former member, with or without a stake, with the week it was made, the week it was taken over, and whether it is older than the takeover by a successor |

An old save makes every member of a trading company or carrier an unlimited partner in a closed company: A = coins + own lots at cost − its debts (at least 0), K = F = X = 0, the default share, and S = S0 = its row's part of E plus an equal part of the rest of E, at least 0. Who put in what was never saved. When every S is 0, the equal parts of 5.4, 5.7 and 5.8 apply. Unpaid upkeep before the change is not invented.

**When the account changes hands:** relocation converts A, K, F and X, and S and S0 when the company's currency changes, at the rate used for the coins; the fee lowers A, and what A does not cover is added to F, so the company bears the fee also when A = 0. A generation change alters only trait and memory. Closure and transfer settle by 5.8. A company that changes between trading and carriage keeps its stakes and accounts.

**Transfers.** Capital in and out, and calls: `InternalFunding`, as today. New kinds: `ProfitShare` (row to company, and back when F is settled), `PartnerDistribution` (company to partner) and `EstateRecovery` (estate to creditor). A capital debt is paid as `PartnerDistribution`, because it returns equity. The levy keeps its kind. Surplus to the owner: `Transfer`. Losses: accrual `WriteOff`, with the creditor named.

**Statistics.** Members belong to the company's tax unit (`intermediation/tax/scope.rs:18-34`), so `InternalFunding`, `ProfitShare` and `PartnerDistribution` are internal and eliminated on consolidation (plan 12-11 D1). They are neither income nor property income, and the profit is taxed once, at the company. `Dividend` stays for shares. A debt that passes to a partner changes its debtor and moves no coin. New counters: bankruptcies completed by cause; write-offs by bearer and rank; recoveries; dormant rows and weeks; estates and their lots; dismissals by cause; stakes, calls and distributions; A, K and working shares by kind of company.

## 11. Acceptance

- **Model check [Lead].** `Docs/superpowers/specs/2026-12-23-merchant-exits-model.py` (Python 3, standard library, fixed seeds, no engine code) passes. It recomputes every example here; runs random sequences of all rules of Part E and of the bankruptcy that follows and checks the properties below after each step; drives a row out of the states of section 9; and removes one rule at a time to show that the checks then fail. It knows one currency and one company at a time. A rule here that changes is changed there first. The engine's tests mirror its properties.
- Coins are conserved in every test and in a scratch run, and no rule here takes an account below 0.
- `coins + F = A + K + D` after each settlement with a positive profit; no saved figure is ever negative. No distribution leaves E below ΣS. A call changes neither P nor `E − ΣS`; if a debt stays unpaid after it, the company and its partners have no coins in that currency. The parts C of all partners add up to E. A leaver gets `C + K*`, once, and nobody who stays loses by it beyond rounding and severance. A leaver cannot shed a deficit by leaving (section 16). Examples 1 to 17, 5.9 and 6.7 are tests with these numbers.
- Tests: payroll draw with and without a stake; a call that raises the stake, and a loss after it; a call on unshared coins; a leaving partner with a surplus, with a deficit, with an unpaid capital debt and with own capital in lots; a capital debt paid by a company without a surplus, and one taken over and written off; a deposit received that is not paid out, also not to a leaver; a payout to a row that carries a loss; a member that leaves without a stake while F is open; a tagged debt taken over by another partner; a successor with an older capital debt; a retained company, with its last member solvent and bankrupt; a partner that leaves in a quarter with tax due; dead stock in a set-off; an entrant with negative net worth; the last partner leaves and a hire remains; every S at 0; a limited stake that is loaded and not called; a vehicle dearer than A; an idle partner; an arrival held past the wait; a levy after a loss; a pledged lot through bankruptcy, save and load; storage owed at a market when the lots move; foreign liquidation; an unfunded restart; a member with an old loan; closure through the last member; a repeated quarter opening settles once; two bankruptcies in a row; a stalled member; Parts B and C for a row the player owns.
- Save and load at every point the game can save, with accounts, estates and dormant rows.
- The probe of run 7 on the same two seeds, before and after. Must hold: no bankruptcy waits longer than its limit; no merchant loan or recourse bill is older than its limit plus the waits of section 9; no member that is stepped stands at a market below W while its company has free coins and its ceiling has room; no company holds distributable coins above ΣS, an open capital debt beside distributable coins, or open F beside payable coins, after an opening. Reported without a target: rows at 0 coins, dormant rows and weeks, estate lots, write-offs by bearer, dismissals by cause.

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
| `merchants.idle_weeks` | Weeks in a row without a trip, request or load that dismiss a member | 26 |
| `merchants.loan_default_weeks`, `bill_default_weeks` | Overdue weeks that cause bankruptcy | 26, 13 |
| `merchants.exit_wait_weeks` | Longest wait for custody and for a held arrival | 13 |
| `merchants.restart_wait_weeks` | Least weeks from one bankruptcy to the restart after the following one | 52 |
| `merchants.loan_wait_weeks` | Weeks without new credit after a write-off | 52 |

Existing keys used: `merchants.bankrupt_weeks`, `reserve_upkeep_weeks`, `loan_grace_weeks`, `labor_forced_dismissal_weeks`, `labor.merchant_buffer_permille`, `labor.merchant_wage_permille`.

## 13. Approaches considered

1. **The company tops up working cash, takes a part of the profit and pays it out by stake** (chosen, [User 12-23]).
2. The row trades on the employer's title for a wage only: closest to "employed", but purchases, sales, liens and taxes all change.
3. A row at 0 coins may only take carriage requests: a request also needs purchase money and a bond, so it helps nobody without coins.

For unsold assets, giving pledged lots to the bill holder was considered. It hands over a lot worth more than the debt, or forces a price where there is no bid. The estate keeps the lien exact.

## 14. Open questions for the lead

None. The user confirmed on 12-23 that the surplus levy stays and reaches a member's own capital (5.9, A28).

## 15. Left to the plan

- Key names, validation and section versions; the table of tests that change; which fixtures are recorded again.
- How the estate names its lots on a shared shelf cell, and how goods without a shelf enter the count of goods.
- The split of one debt between two debtors. *Check:* `Debt` has one debtor and one amount, so a split makes two records; wage debts are read by accrual week and row (`hiring.rs:424-509`), and the sum must not change.
- The split of F when several rows carry one contract (by units delivered) and for aggregate carriage. *Check:* which row the settlement names (`merchants/job_freight/settle.rs:482-489`, `custody/freight.rs:237-251`).
- The tax not yet assessed (5.3) must be computed without posting. *Check:* `assess_pending` changes the ledger as it goes (`tax/weekly.rs:479-545`); the sum over periods has to be separated from it.
- The function of 5.4 inside the merchant job. *Check:* the job works on its own copy of the balances (`merchants/job_coins.rs`), so the accounts must be part of that state and be restored with it.
- The levy at the end of the week. *Check:* it pays through the pooled wages of `LaborMarketSystem` (`labor_market.rs:125-147`), and its transfers must fall before the week's statistics close.
- The end of a held arrival (6.2). *Check:* `unload_own_group_cargo` decides what fits (`merchants/job.rs:557-575`); the first held week is not saved today.
- Tax treatment of recoveries and of debts that end. This design takes a debt ended by bankruptcy as no taxable income of the row.
- How the client's goods held by an estate reach their owner again.
- The later kinds of company (5.2) and bargaining over the share.
- The severance tax in the pass of 6.1. *Check:* its payment also moves the row's opening-cash reference (V40, `pay_severance_tax_arrears`), which the pass must keep.
- Player-owned rows in Part B. *Check:* the restart takes the start from `GroupTable` cash (`merchants/bankrupt.rs:129-132`), while the player's coins may be elsewhere; and no code creates such a row today (section 3), so the test must build one.
- A mark for dismissal must also set the record's last week: `update_dismissals` starts the record again, and drops the mark, when a missed wage finds a gap (`hiring.rs:612-614`).
- The safety span of time deposits counts grace and auction weeks only (`private_banks/term.rs`); check it against the later end of a merchant loan.
- The order of tasks. Parts B and C can be built without Part E.

## 16. Amendment after approval: what a leaver owes beyond what it holds

**[User 12-23, passed on by the lead]** What a leaving partner owes beyond what it holds is its own debt to the company, not a loss of the partners who stay. Step 3 of 5.8 left this case open: an unearned deposit already spent and tax not yet assessed lower E, but are no debts a leaver could take over.

- After the hand-over, the set-off, the takeover of debts and the sale of what the row still holds, the rest of `h − (C + K*)` becomes a saved debt of the row with the company as creditor. It uses the record of a capital debt.
- The claim counts in E at face, so the parts of those who stay do not change at the exit. It is not a coin: nothing is paid out or topped up from it.
- It is an own debt of the row (6.1): collected from its coins, aged from the week of the exit, and counted for `bankrupt_weeks`. At the row's bankruptcy it is paid at rank ⑧. What is still unpaid is written off, and only then is it a loss of the company, shared by S0 like any deficit. A later receipt of the estate is a recovery.
- If the company closes first, the claim passes with its other property to the last member or to that row's estate (5.8). A claim on the last member itself ends.
- A member without a stake never has such a debt, because its `C + K*` is not below 0.
