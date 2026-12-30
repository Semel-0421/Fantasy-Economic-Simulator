# State bonds as tax receipts drawn forward · design (amends Plan 4c)

Corrected 2026-12-24 by SC1 to SC7 and SC9 of the state bond plan.

Status: **approved by the user, 2026-12-22** (the reading, the scope of tax and the order of payment; section 7). It amends `2026-12-13-finance-4c-credibility-design.md` sections 5.1 and 5.1a. Lines marked **[User 12-22]** are the user's; everything else is the lead's proposal. Values are drafts for the balancing pass.

## 1. Intent

**[User 12-22]** A state bond is not priced as a bet on default. The design goes the other way: the state is built so that it cannot break the fiscal credit rule. A nation's taxes are its income, so a state bond is read as **part of the expected tax receipts, drawn forward**.

Why it fits the policy line: in the Chicago tradition (Simons, Friedman 1948) the budget is bound by rules and debt is no source of money. Under the fixed `k` rule a state cannot print for its debt, so the only thing behind a bond is future tax. Reading the bond as an advance on tax says exactly that, and it gives the player a figure to read: how much of next year's tax is already spent.

**[User 12-22] The state is a party to contracts.** The state is the highest decision-making body, and it is bound by two-sided contracts like every other group. A bond is such a contract. **Default and a declared moratorium do not exist in this game.** The state's own businesses and the mint are assets of the crown: what they earn is the crown's income, not tax, and it widens no borrowing limit. A state therefore gains strength in two ways only: it encourages commerce, which raises its tax, and it earns through its own businesses.

## 2. What the engine does today

- Limit: a nation may owe up to `credit.state_debt_permille` (300) of its share of the continent's path target (4c T1). The limit has nothing to do with what the nation collects.
- It sells bonds for two reasons: its towns are short of wage money (`sell_state_bonds`), and an emergency bill (X3).
- Interest: config rate plus the spread of V5 (fiscal credit, national credibility). The wallet pays.
- A nation that cannot pay is marked behind (`state_behind`): no new bond, fiscal score 0 for the year (V2a). Nothing sets tax aside for the debt, and what an emergency bill cannot be paid from is dropped.

## 3. Rules

- **A1 Expected tax receipts.** Per nation, fixed at each new year: `E = λ·E_prev + (1 − λ)·R`, with `R` the tax actually received in the year just ended and `λ` = `fiscal.expect_keep_permille` (500 **[Draft]**). Adaptive, as every expectation of this design. In the first year `E` is the receipts of the first 13 weeks × 4, and no bond is sold before week 14. `E` is 0 until the close of week 13, so the room is 0 for every sale, the player's purchase of a new bond included. The debt ratio of a year's end uses the `E` fixed at that year's end. `E` is a figure of the statistics office: published, and the same one the state uses.
- **A2 What counts as tax.** Tolls count without the part of the lord of the territory (DEC-158, G2): that part, `TollPart`, leaves the wallet again and is taken off. Loans of the crown and of houses are no tax. Tax is every coin that enters the wallet under `Tax`, `ShipperToll` (tolls and tariffs), `RoadToll` (road tolls), `Fee` and `LobbyFee` (licences and lobbying, the player's included), `MiningRight`, `CompanyTax`, `CompanyTaxDistribution`, and `Transfer` from a company tax hold; less every coin that leaves it under `CompanyTaxRefund` or as `Transfer` into a company tax hold. Not tax: `Mint`, `Purchase` and `MetalPurchase` (metal and treasure sold); `Dividend` (state enterprises, the postal bank) and `Interest` (loans of the national bank), which with the mint's profit are crown income; `BondIssue`; and money that only comes back (`Repay`, `Seizure`, `CollateralSeizure`, other `Transfer`).
- **A3 The limit is on service, not on face.** The debt service due in any one coming year (interest and redemptions) may not exceed `fiscal.pledge_permille` (250 **[Draft]**) of `E`. A bond is sold only for the amount that keeps every coming year inside that bound, at the rate the buyer gets, spread included. With today's bonds the year taken is the coming 52 weeks; the rule is written for any schedule. This replaces the limit of 4c T1 for state debt; T1 stays for the wallet target and the bill floor. `credit.state_debt_permille` no longer sets a limit. It stays as the switch of state bonds: 0 means no state bond is sold (the code default, and what many tests set), any other value means on. Where 4c says "a debt limit of 0" it means that switch at 0. **Room** = the largest face that still fits.
- **A4 The pledge is taken at the source.** Of the tax received in a week, net of refunds, `fiscal.pledge_permille` goes into the nation's **debt service fund** at the close of that week, before any payment of the next week, until the fund holds the service due in the next 52 weeks; the rest stays in the wallet. The pledge so leaves the wallet after the week's spending. Where the wallet has already spent the coins, the part it cannot pay stays pledged and is taken from it at a later close, so no pledge is lost, though it can come more than a week later. A week's net tax that is negative is carried against later tax. What the fund holds above the service due in the next 52 weeks returns to the wallet at the week's close; so does all of it when the debt is gone. The fund is not part of the wallet's excess, is spent on nothing but service, and is shown as a figure of its own. A nation without debt sets nothing aside.
- **A5 The state cannot choose to miss.** Service is paid on its date without a decision, in this order: the fund; the wallet's excess; the wallet under its target down to 0. It comes before the emergency bill and before ordinary spending: state bond service is the first system of the Environment phase (`agents.debt_service`), before every system that pays from a wallet. `behind_now` is the flag of that service, so every later step of the week, the custody moves of E4 and the bond sale of X3 included, reads this week's flag.
- **A6 A shortfall is carried, not dropped.** If all three are empty (tax fell far under `E`), the unpaid amount stays owed to the holders. Principal that fell due and was not paid is kept per holding (`overdue`) and is owed in full every week until paid. Interest that was not paid bears interest at the bond's rate like the face. A nation is behind exactly while unpaid interest or overdue principal stands after the week's service: no new bond (as today) and fiscal score 0 (V2a). So being behind is never a choice of the state, and it ends by itself as tax comes in. While a nation is behind it spends nothing (its wallet reads as empty to every rule of spending and lending), and the week's service, the first act of the next week, takes everything it holds. Money of other parties that only passes through the wallet (the company tax hold, a tax refund, the surplus of a seizure) is not spending.
- **A7 Debt ratio.** V2's debt ratio becomes yearly service due ÷ (pledge share × `E`), at most 1. Fiscal credit, its yearly steps, the spread and national credibility (V1 to V6, E1 to E9) are unchanged. Fiscal credit now says how much of the pledged tax is used up. The year taken is the coming year with the largest service due (the peak year of A3). With no debt the ratio is 0; with debt and `E` = 0 it is 1.
- **A8 Emergencies.** X3's order stays (excess, bond up to the room, wallet under target), with A3's room and after A5's service. A nation with a small tax base can borrow little and reaches debasement sooner; a nation with a broad one can carry a war on its tax. X6's chain is unchanged in form.
- **A9 The wage-shortfall sale** stays, inside A3's room.
- **A10 Price and screen.** A state bond is worth its coupons and face discounted at its rate; no option formula (formulas design section 13). Published per nation each year: `E`, receipts, service due, the fund, **tax cover** = pledge share × `E` ÷ service due, and the room. Service due is that of the peak year (A7). A nation without debt shows no tax cover.

## 4. What changes for play

- A nation's borrowing power follows its economy: trade, tariffs and company profits raise `E` and with it the room. A player who moves trade away from a nation lowers what it can borrow next year.
- The holder of a state bond is paid before the state spends. The risk left is a fall of tax itself, and it shows early in the published tax cover.
- A debasement comes when the room is used up and the wallet is under target (D1, unchanged), which now means: the tax is already spent.

## 5. Not in this amendment

A change of tax rates by the state to meet its debt; a bond market price series; state borrowing from the national bank's custody (forbidden, 4c); new kinds of bonds.

## 6. Order of work

It belongs to the first step of 4c (V1 to V6, T1), which is being built now as C1. Proposal: C1 is finished as reviewed; this amendment is a small package of its own right after it (the limit, the fund, the order of payment, the figures), before C2.

## 7. Questions, answered by the user on 2026-12-22

Q1: the reading is right. Q2: as proposed; the state's own businesses and the mint are crown assets and are left out of tax. Q3: bond service comes first of all; no default, no moratorium.

The questions as asked:

- **Q1 The reading.** "Cannot break the rule" is read as two things: the limit follows expected tax (A3), and service is paid first without a decision (A5, A6). Is that the meaning?
- **Q2 What counts as tax (A2).** Proposal: everything taken by taxing power, tariffs and tolls included; the mint's share and sales excluded.
- **Q3 Service before the emergency bill (A5).** Proposal: yes. The other order lets a war push a nation behind on its debt, which is the breach this amendment removes.

## 8. Crown and noble funds **[User 12-22]**

- **Separate accounts.** Crown assets that reach the state's wallet are kept in accounts of their own: the crown's money and the state's tax money are never mixed, and each is shown.
- **Temporary filling of the wallet.** Royals and nobles are NPCs with characters. By its character each may place its own capital with the state for a time, either as a **free loan** (no interest) or as a **loan** (with interest), and so fill the wallet for a while.
- **Voice.** What an NPC has placed with the state raises its power to give its opinion on state policy; what it has not placed, or has taken back, lowers it relative to the others.
- **Priorities.** The royal house puts the state first. A noble puts its own manor first.
- **Asking up and down.** Later, according to what each can spare, a higher or a lower party may be asked for a contribution or a loan.

The open points as decided and built (DEC-158, dispositions design G8 and G10 to G15):
- A free loan and a loan with interest are no bonds. They stand in one ledger, a row for each lender, and count neither in A3's service limit nor in the debt ratio. They have no date: after 13 weeks in a row at the target without arrears, half of the week's excess repays them, interest first. A noble short of its needs may ask first.
- The weight of a noble's voice follows the average of the year of what it placed, bonds and loans together, so a short large loan does not outweigh a long steady one. A gift counts in its year.
- By its ruling type a king gives (improver), lends free (matcher) or lends at the rate of the state's bonds (extractor); none refuses. Nobles help once a quarter when the treasury is still short after the king. The asking between higher and lower parties stays with the manor and patronage design.

### 8a. The privy purse **[User 12-23]**

The user chose the privy-purse form, after the historical cases (the Ottoman inner and outer treasury, Joseon's royal purse beside the state's board of revenue, Rome's fiscus beside the aerarium).

- The crown has a purse of its own beside the state's wallet. Into it go the mint's profit and what the state's own businesses earn.
- The purse pays the court's costs. It keeps as much as the treasury's own target and invests half of what is above each quarter (DEC-158, I6).
- When the wallet is short, the royal house, by its character, gives freely or lends from the purse to the wallet (section 8). The royal house puts the state first.
- **Built with DEC-158 in place of the first, free grant:** each week the purse brings the wallet what it is short of its target plus arrears, as far as the purse reaches, in the form of the king's type. If its coins do not reach, it gives fund units back and sells its company bonds, and then the royal house adds from its own purse above its keep. The accounts stay apart.
- Coins from metal and treasure sold stay plain wallet money (**[User 12-13d]**, unchanged; the user did not reopen it).
- To check when the plan is built: whether new coins reach the economy through the metal's seller (then only the mint's profit is crown income) or enter the wallet whole; the purse must not hold back the money growth of the fixed rule.

### 8b. Mining right to the state, minting right to the crown **[User 12-23]**

"The mining right belongs to the state, the minting right to the crown. This fits the modern age, when capitalism is at its height, better; and it is a fantasy world." History is a reference here, not a binding model.

- **State:** the fee of a mining right is tax (A2). The wallet pre-empts coin metal from the mines, holds the bullion and sells it in an emergency (4m P1, 4c X3a: unchanged). Coins from metal sold are wallet money (**[User 12-13d]**, unchanged).
- **Crown:** the mint. The wallet hands bullion to the mint; the new coins pay the wallet the metal's cost, and the mint's profit (new coins less that cost) goes to the privy purse.
- **Lead's calls, to be corrected by the user if wrong:** While a nation is behind on its debt, the purse's grant covers the wallet's shortfall to its target plus the arrears. The court's budget is a share of the purse, and the court buys nothing while the wallet is under its target.

- **The seller decides where the coins go [User 12-23].** Coins from a sale go to the account of whoever sells. Pieces the court bought from the purse are the crown's; when the court sells them, the coins go to the purse. Metal and pieces the state holds are the state's; when the state sells them, the coins are plain wallet money (**[User 12-13d]**, which was decided when the state was the only seller, stands for the state's sales). No coin carries a tag: the payee of the sale is the seller's account. This replaces the lead's earlier sentence on treasure, which was wrong about 12-13d. So the stock of pieces is kept per holder (crown and state apart); pieces a nation bought from its wallet before this rule stay the state's.
