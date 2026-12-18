# Plan 4c: Credibility, Debasement, Hoarding and Recoinage — Design

Status: approved by the user, 2026-12-13. Amended the same day by Plan 4m (`2026-12-13-finance-4m-precious-metals-design.md`, rules C1–C4): a coin is worth its metal, coin credibility follows the debasement record, a nation sells metal before it borrows for an emergency, and an emergency brings debasement sooner. The amended rules are V2–V5, S3, X3, D1 and D3. After Codex's re-review of 2026-12-13 the floor of coin credibility became a number of its own (V2, **[User 12-13c]**), and X3, S3b and D0 say from when receipts, trust and an emergency count. After Codex's third review the user decided (**[User 12-13d]**) that coins from an emergency sale are plain wallet money, so X3 has four sources and X3a offers for the next bill. Revised once more that day after Codex's review of Plan 4m: the floor of coin credibility (V2, decided by the user), bullion on offer (X3a, D1a), and the metal a debased mint and a recoinage really spend (D2, R3).
Base decision: DEC-144 items 5 to 9. Comes after Plan 4m, which comes after Plan 4b (`2026-12-13-finance-4b-coinage-design.md`), which comes after 4a.

Marks: **[User]** decided by the user in the 2026-12-13 dialogue. **[Proposal]** the Planner's rule, which the user may change. **[Builder]** left to the builder. **[Draft]** a number that changes only with the user's approval after measurement.

## 1. Intent

After 4b a nation in fiscal trouble has no way to make money: k is fixed and the minting lobby is gone. 4c opens the one historical way out and makes it costly. A nation may lower the fineness of its coin and remint its old coins into more pieces. It gains coins; the continent gets inflation; the nation loses credibility, pays more on its bonds, and the continent's money weakens against others. People hide good coins. A nation with enough bullion can later undo the damage by recoinage.

The player lives through this: reads of it in the newspaper, sees prices and rates move, and can protect wealth by hoarding good coin.

## 2. Goals, non-goals, anti-goals

Goals
- A debasement gives the nation real coins, so that a pressed nation chooses it, and costs it coin credibility, so that a sound nation does not.
- Standard-fineness minting never puts coin supply over the k% path. Only reminting at a lower fineness does, and every such coin is counted.
- Coins are conserved every turn, hoards included.
- The player can buy, hold and sell good coin, and it keeps its metal value through a debasement.
- A nation comes under fiscal pressure for a reason the player can read: an emergency (war or disaster) that it must pay for.

Non-goals
- Prices or wallets per nation. **[User]** Coins pass at face value: one coin is one unit in every wallet (the "face-value" approach).
- Lobbying on debasement or recoinage. **[User]** The player observes, reacts and hoards.
- Tagging ordinary wallets by issuer (DEC-144).
- Web screens: the UI plan shared with 4a and 4b.

Anti-goals
- A debasement that pays nothing, or one that costs nothing.
- A recoinage that takes coins out of anyone's wallet.
- Credibility that recovers as fast as it falls.

## 3. Constraints

- Built on finished 4b code: the coin ledger by issuer and fineness, the value function, the bullion reserve, the yearly mint.
- 4a: the national wallet, the wallet excess, state bonds; the trade bank and its branches.
- Only the mint creates coins (DEC-061). Reminting is part of the mint: `Genesis → BankReserve(nation)`, `TransferKind::Mint`.
- Prices, ledgers and statistics stay in the continental unit.
- Saves from before 4c do not load. Golden-hash equality is no gate.

## 4. Approaches

1. **Face value (chosen) [User].** Every coin passes as one unit. A debasing nation remints its old coins into more pieces and keeps the difference; supply goes over the path and prices rise for the whole continent. The nation pays in coin credibility. Good coins go into hoards. This is how debasements worked, and it gives the nation a reason to do it.
2. Value sum. The path counts coins by value, so a debased coin is worth less the moment it is struck. The path is never crossed, but a debasement pays nothing, so it would never happen. Not chosen.
3. Prices per nation. The debaser alone gets the inflation. It overturns DEC-144 and Plan 3's currency structure. Not chosen.

## 5. Rules

### 5.1 Fiscal pressure, coin credibility and fiscal credit

What the code and data give (checked on `codex/plan3-impl`): state bonds are on in the shipped data. `credit.state_debt_permille` is 300 in `data/free` and `data/fullscale` (the code default is 0), so a nation may owe up to 30% of its even share of the continent's coin supply. A nation sells bonds when its towns are short of wage money (`sell_state_bonds`), pays 4% a year, and may not sell while it is behind on payments. The state spends only its wallet's excess, so spending alone never takes the wallet under its target; bond service and, after 4b, a mint share smaller than the neighbours' do. **[User]** State bonds stay on: a nation first borrows, and debases only when it can borrow no more.

Design review of 2026-12-13 **[User]**: with those rules alone nothing ever presses a nation, because it borrows only for its towns' wages and never for itself. Historically debasements paid for wars. Section 5.1a adds emergencies; T1 below takes the per-nation targets off the actual coin supply; V2a counts a missed bond payment.

- T1 **[User]** From 4c on, every per-nation figure that 4b takes from an even share of the continent's coin supply (the wallet target behind the excess, the state debt limit, the bill floor) takes it from the continent's path target (4b K2) instead. A neighbour's reminting therefore changes no other nation's target or limit. This amends the last rule of 4b section 5.

- V0 **[Proposal]** A deficit year is a year whose last week ends with the national wallet under its target (wallet excess below 0). It is measured before the new year's mint. A deep deficit year ends with the wallet under `coinage.deep_deficit_permille` (500 **[Draft]**) of its target.
- V1 **[User]** Each nation has two separate figures (design review of 2026-12-13; Spain defaulted many times while its silver coin stayed the world's standard, and Venice stopped interest on its debt while its gold coin kept its content):
  - **coin credibility**: trust in its coin. A base from 0 to 1.0 and a bonus from 0 to 0.1, starting at 1.0 and 0. It follows the coin's record only.
  - **fiscal credit**: trust in its debt. One figure from 0 to 1.0, starting at 1.0. It follows debt, deficits and missed payments only.
- V2 **[Proposal]** Each new year a target is computed for fiscal credit; the coin credibility base moves by the coin's record.
  - (4m C2) The coin credibility base has no target. A debasement lowers it at once by `credibility.debase_fall_permille` (200 **[Draft]**). Each year that did not begin with a debasement raises it by `credibility.rise_permille`, up to 1.0. **[User 12-13c]** It never falls below `credibility.coin_floor_permille` (400 **[Draft]**, 0.4), a number of its own: a coin keeps some trust for its metal. Its first value was taken from the lowest fineness ÷ the standard fineness; the two keys are independent, so with a floor of 300 and a lowest fineness of 400 the base may fall to 300. (In the Great Debasement of 1544–51 English silver fell from 92.5% to 25% fine and the coin still passed. The Planner found no source for a stated floor on trust; the rule is the Planner's reading of the user's instruction to follow real cases.)
  - Target of fiscal credit = fiscal score = 1 − ½ × debt ratio − ½ × (deficit years in a row, at most 4, ÷ 4). In whole permille: 1000 − ⌊debt ratio ÷ 2⌋ − 125 × deficit years, the halving rounded down on its own.
  - Debt ratio = the face of the nation's state bonds ÷ its state debt limit, at most 1, both taken at the year's end before the mint; 0 when the limit is 0.
- V2a **[User]** A nation that is behind on a state bond payment at the year's end (today's `state_behind`) has fiscal score 0 for that year. Its coin credibility and its clean-record bonus are untouched.
- V3 Fiscal credit moves toward its target once a year: up by at most `credibility.rise_permille` (20 **[Draft]**), down by at most `credibility.fall_permille` (200 **[Draft]**). Trust builds slowly and falls fast (DEC-144 item 5).
- V4 Clean record: each year in a row with the coin credibility base at 1.0 and no debasement adds `credibility.bonus_step_permille` (5 **[Draft]**) to the bonus, up to 0.1. A debasement sets the bonus to 0 at once and lowers the base (V2). Debt and deficits do not touch it.
- V5 What they do:
  - (4m C2) a coin's value = fineness ÷ standard fineness × (1 + its issuer's clean-record bonus) (the value function of 4b L5). A coin is worth its metal; coin credibility is not in the value. The value decides the standard coin (5.2). Coin credibility acts on the trust in a continent's money and so on the exchange rate (S3b, S4);
  - every outstanding state bond of the nation accrues interest at the config rate plus a spread, in points of yearly rate: (1 − fiscal credit) × `credibility.bond_spread_permille` (100 **[Draft]**, so 5 points at fiscal credit 0.5). The nation's wallet pays it, as it pays the rate today.
- V6 So a nation deep in debt that never debased keeps a full-value coin and pays dear for its loans; a nation that debased and has no debt borrows cheaply and has a poor coin.

### 5.1a Emergency spending

- X1 **[User]** A nation can fall into an emergency: a war or a disaster. The kind is a label for the newspaper; the rules are the same. **[Proposal]** At each new year every nation that is not in one draws from the named stream `economy.emergency`; with chance `emergency.chance_permille` (50 **[Draft]**, about once in twenty years) an emergency starts and lasts `emergency.years` (3 **[Draft]**) years. A nation has at most one at a time. The player cannot cause or end one.
- X2 **[Proposal]** While it lasts the state owes an emergency bill every week: `emergency.cost_permille` (300 **[Draft]**) of its wallet target per year, in 52 equal parts. The coins are paid to the nation's towns as wages, by the path the proceeds of state bonds take today (`transfer_to_nation_town_wages`): soldiers' pay and relief. No coin is created.
- X3 **[Proposal]** (4m C1) The week's bill is paid before the state's ordinary spending, from these sources in order: the wallet's excess; then a sale of state bonds for the rest, up to the room under the debt limit, to the usual buyers; then the wallet below its target, down to 0. What is still unpaid is dropped, not carried. **[User 12-13d]** Coins the nation received for metal and pieces it sold are plain wallet money: they are part of the excess, they are not kept apart for the bill, and ordinary spending and debt service may use them. What was received is shown as a figure of its own. The metal is still sold before a bond because the nation offers ahead of each bill (X3a). The first bill is due the week after the emergency is drawn. No bond is sold for a bill when the nation was behind on its debt the week before.
- X3a (4m C1, P3b) When an emergency is drawn, and after each week's bill but the last, the nation offers on the market of its capital solith and argen worth, at par, the part of the next bill that its excess, as it then stands, does not cover, at most `emergency.bullion_sale_permille` (100 **[Draft]**) of each metal's reserve, at the market's price. When its bullion does not cover that part, it offers pieces of the crown's treasure (4m W2) for the rest. What is offered is set apart from the reserve at once, so the mint and a recoinage cannot use it (4m Y4); what a buyer takes during the week is paid into the wallet, once, before the next bill; what finds no buyer goes back into the reserve before that bill, and all of it with the last bill. While the emergency lasts the nation buys no metal and no pieces. The suspension starts with the week after the draw and lasts through the week of the last bill; it is fixed as each week begins. **[User 12-13e]** The excess is taken with its sign: a wallet under its target also offers its shortfall, so a nation 40 under its target with a bill of 300 offers metal worth 340. **[Proposal]** The offer is in whole units of both metals in the proportion 4b C3 uses, rounded up by at most one unit so that it covers the amount. An offer is made once a week, right after the bill: what ordinary spending or debt service takes afterwards is not offered again, and that part of the next bill may fall to a bond. **[User 12-13f]** Pieces are offered only for what the capped bullion cannot cover. Metal the market had no room for stays in the reserve, is not replaced by pieces and is not offered again that week; that part of the next bill may fall to a bond. Pieces go out by 4m W6: plate, then jewellery, the lowest grade first, valued at the market's price, until the amount is covered.
- X4 The bond sale of X3 is a second reason to sell beside the towns' wage shortfall. It is blocked as that one is: by a credit crunch and while the nation is behind on payments. Then the bill goes straight to the wallet below its target.
- X5 The start and the end of an emergency each publish an event with the nation and the kind.
- X6 So the chain is: emergency, excess gone, debt up to its limit, wallet under target (deficit years, V0), debasement (D1). A nation with a full wallet and little debt comes through an emergency without debasing.

### 5.2 Standard coin and the continent's money

- S1 Each continent has a standard coin: the ledger row (issuer, fineness) with the highest value among rows whose circulating coins are at least `coinage.standard_min_share_permille` (50 **[Draft]**) of the continent's circulating coins. At world start it is the row of the lowest-numbered nation.
- S2 The standard changes only when another row's value is higher by more than `coinage.standard_margin_permille` (50 **[Draft]**), or the present one falls under the minimum share. Lowest issuer number on a tie.
- S3 (4m C2) Quality of a continent's money = the average fineness ratio of its circulating coins (hoards left out), without the clean-record bonus. It is 1.0 exactly when every circulating coin is of standard fineness. Quality drives hoarding and premiums (5.4).
- S3b Trust in a continent's money = the average coin credibility of the issuers of its circulating coins, weighted by coins, not above 1.0; the issuer −1 counts as 1.0. Fineness is not in it. No base is under its floor (V2), so trust is never 0.
- S3a The standard coin, quality, trust and every row's premium (H5) are computed once a year, at the end of the mint, and hold for the whole year. The rates use the new trust from their next update.
- S4 **[User]** Exchange rates between continents (DEC-030) use each continent's price index divided by its trust (S3b); the rates are then normalised to the average as today. A lower fineness reaches the rate only through the extra coins it puts into the price index, so in the long run a money falls by about the metal it lost, as mint pars did in history, and further only by lost trust. Every nation of the continent shares it, because coins circulate mixed. With equal trust everywhere the rates are today's. The normalisation makes rate × (index ÷ trust) the same on every continent; the plain average of the rates is 1 only when those are equal.
- S5 A continent with no nation has quality 1.0, trust 1.0 and its issuer −1 row as standard.

### 5.3 Debasement

- D0 Order at the new year, after the year-end measures of V0 and V2 are taken: the emergency draw (X1); coin credibility and fiscal credit (V3, V4); the debasement decision (D1); recoinage (5.5); standard minting (4b); reminting (D3); standard coin, quality, premiums and the risk mark-up (S3a, H5). An emergency drawn here suspends purchases of metal from the next week and sends its first bill that week. A debasement lowers the coin base in its own step, before that year's reminting pays its gain. An emergency whose last bill falls in the first week of a year still counts as running at that new year. **[User 12-13e]** The debasement decision of the new year at which an emergency is drawn uses D1, not D1a.
- D1 A nation decides for itself. **[Proposal]** It lowers its fineness by one step (`coinage.debase_step_permille`, 100 **[Draft]**) when it has had `coinage.debase_deficit_years` (2 **[Draft]**) deficit years in a row, and its debt ratio is 0.9 or more. Under a configuration with a debt limit of 0, the last deficit year must be deep (V0) instead. Never below `coinage.min_fineness_permille` (400 **[Draft]**).
- D1a (4m C3) While the nation is in an emergency one deficit year is enough and the debt ratio needed is `coinage.debase_emergency_debt_permille` (500 **[Draft]**), but only when its bullion, what it has on offer included, is worth at par less than one week's bill: a nation with metal to sell does not debase. **[User 12-13e]** This holds from the first new year after the draw: at the new year of the draw itself the nation decides by D1, so the emergency rule first decides at the next new year, when 51 bills have fallen due and the 52nd is still to come. An emergency of 3 years gives three such new years.
- D2 From then on the nation mints at the new fineness. Its share of the year's room (4b C1–C2) is unchanged in coins; it may spend metal worth share × fineness ÷ standard, rounded down, chosen by 4b C3 in whole units, and it issues only the coins that metal backs: the value of the metal chosen × standard ÷ fineness, rounded down, never more than the share. Room it cannot fill this way stays unminted. This applies only in years with room (D5).
- D3 Reminting. Each year a nation whose fineness is below that of its own older rows calls in `coinage.remint_share_permille` (200 **[Draft]**) of the circulating coins of each such row, rounded down, and issues them again at its current fineness. The coins called in move to the new row; the extra pieces, coins × (old fineness ÷ new fineness − 1) rounded down, are new coins paid into the nation's wallet. No metal is added. (4m C3) In the year of a debasement the share is `coinage.remint_first_permille` (500 **[Draft]**) instead.
- D4 Reminting needs no room on the path and is the only way coin supply passes it. This replaces 4b K4 with two rules, tested every year: standard minting happens only into room; and coin supply = start supply + standard coins minted + extra pieces, with the last two kept as counters per continent.
- D5 While supply is over the path, room is 0, so nobody on the continent mints standard coin until the path has grown past the supply. Sound neighbours wait too and their metal goes to bullion; that is part of the cost a debasement puts on the continent.
- D6 Hoarded coins are not called in.
- D7 A debasement publishes an event with the nation, the old and the new fineness.
- D8 Accepted side effect, shown in the measurement report: the international bank's refill (4b C5) takes part of the debaser's gain. Targets and limits no longer move with the supply (T1).

### 5.4 Hoarding (Gresham's law)

- H1 Hoarded coins sit in accounts of their own: one per node for households and one per continent for the player. Moves in and out are journal transfers. Hoard accounts are counted in coin conservation and left out of the published money total, so hoarded coins do not push prices; hoarding works against the inflation of a debasement, as in history.
- H1a The coin ledger keeps, per row, coins hoarded; circulating = the row's coins − hoarded. Tested every turn: the hoarded counts of a continent's rows sum to the balances of its hoard accounts. This amends 4b L1: from 4c on the ledger also changes at hoard moves and recoinage.
- H2 **[User]** Households hoard before they save. Each week, in a continent whose quality is under 1.0, each node's households move part of their idle money into their hoard: idle money × (1 − quality) × `hoard.household_permille` (500 **[Draft]**). This runs before the households' weekly placing of idle money into time deposits and fund units (4a T8, P3), which then use what is left. Hoarding so takes money away from lending, as it did in history. Quality is the year's (S3a). Idle money = cash above the weeks of desired spending that households keep before they buy securities (today's `bond_keep_weeks` rule), not below 0.
- H3 The hoard takes the best rows first: the hoarded count of the highest-value row rises, then the next, never more than the row's circulating coins.
- H4 Each week households take coins back out: as much as their cash is under that same keep level; and, once the continent's quality is back at 1.0, the rest in equal weekly parts over `hoard.release_years` (2 **[Draft]**). Coins leave the lowest-value hoarded rows first.
- H5 **[User]** The player may hoard. **[Proposal]** At a branch of a trade bank (the money changer), with or without a company:
  - buy N coins of the continent's standard coin: the player pays N × premium + a fee of `hoard.fee_permille` (10 **[Draft]**) of that amount into the bank's capital; then N coins move from the bank's capital into the player's hoard account, and the row's hoarded count rises by N. Premium = the row's value ÷ the continent's quality, not below 1, as fixed for the year (S3a). **[User]** When a debasement is near, the bank's selling price carries a risk mark-up: premium × (1 + `hoard.risk_permille`, 100 **[Draft]**). A debasement is near on a continent when, at the year's end, some nation of it had a deficit year, a debt ratio of `hoard.risk_debt_permille` (800 **[Draft]**) or more and a fineness above the lowest allowed. The mark-up is fixed for the year like the premium;
  - sell N coins of a row the player holds: N coins move from the hoard account into the bank's capital, and the bank pays N × that row's premium of the year, without the mark-up, less the fee;
  - within a year the premium does not move, so buying and selling back loses two fees. Across a debasement the hoard gains and the bank loses; that is the bank's risk as money changer.
  - A bank sells at most `hoard.bank_share_permille` (100 **[Draft]**) of its free capital in hoard coins per week, and refuses a purchase it cannot pay that week. The guarantee reserve (4a G3) is a separate account and is never used. A row with too few circulating coins refuses the purchase.
- H6 A hoard earns nothing. It is not collateral in 4c.
- H7 At a recoinage (5.5) hoarded coins of the recoined rows are exchanged one for one into the nation's standard row, the player's included.

### 5.5 Recoinage

- R1 **[Proposal]** A nation whose fineness is below the standard starts a recoinage at the new year when it has had no deficit year for `recoin.sound_years` (2 **[Draft]**) years and its bullion can cover at least `recoin.min_cover_permille` (250 **[Draft]**) of the metal needed.
- R2 Metal needed for a row = its coins × (1 − fineness ÷ standard fineness), in coin value of metal, rounded up.
- R3 The nation's fineness returns to the standard at once. Each year it recoins as many of its debased coins as its bullion covers, lowest fineness first: the coins move to its standard row, one for one, and the metal leaves the bullion reserve and is counted as metal in coins (4b M4). Metal is chosen by 4b C3; the coins recoined are those the metal really chosen covers, and the rest wait for the next year. When what is left needs less metal than one unit holds, the mint spends one whole unit on it, so a recoinage can end. Recoined coins are not extra pieces and not standard minting. Nobody's wallet changes (anti-goal).
- R4 Coin supply does not fall. It returns to the path because standard minting waits (D5) while the path grows.
- R5 When a nation's last debased row is recoined, its coin credibility base is raised to `recoin.restored_permille` (700 **[Draft]**) if it is lower, and its clean record starts again.
- R6 A nation in recoinage does not debase. A deficit year pauses the recoinage; D1 applies again from then.
- R7 Start and completion each publish an event.

### 5.6 Newspapers

- N1 The newspaper (DEC-142 follow-up) reports, in the month they happen: a debasement, the start and the completion of a recoinage, a change of the standard coin, and the start and the end of an emergency. Each is an article about the nation, on its continent.
- N2 **[Proposal]** These are six new article kinds, not the general "state decision", so that the player can filter for them. Tone: a debasement and the start of an emergency are bad news, the start and completion of a recoinage and the end of an emergency good news, a change of standard neutral. The article names the nation; if the article record has no place for a nation, one is added.

### 5.7 Unchanged

- k, the path and the split of room (4b); how metal reaches the bullion reserve (4m).
- Full reserve and everything in 4a. Exchange only at an international bank.
- There is no lobby or command on debasement or recoinage.
- The rules of state bonds, apart from T1 and X3: to whom a nation sells, the wage-shortfall sale, the share that sets the limit and the rate before the spread. Their shipped setting (300‰) may be tuned only with the user's approval after the measurement report.

## 6. Statistics and views

- Per nation, each year: whether it is in an emergency and of which kind, the emergency bill paid from excess, from bonds and from the wallet under target, the bill dropped; coin credibility, fiscal credit and fiscal score, fineness, deficit years, clean years, extra pieces gained by reminting, metal spent on recoinage, bond spread. Also the coins received for metal and treasure sold, and the metal and pieces sold. The four parts of the bill are shown apart and sum to the bills due; the coins received are a figure beside them; cumulative figures also show the last year's part.
- Per continent, each year: the standard coin, quality, trust, whether the risk mark-up applies, coins by row circulating and hoarded, supply over the path.
- For the player: hoard by row with its value at today's premium.

## 7. What done looks like

- 30-year runs on seeds 1, 2, 3: coin conservation every turn; ledger sum = coin supply; the two rules of D4; the hoard identity of H1a; the metal identity (4m Y4, recoinage metal counted as metal struck, bullion on offer counted) and the physical balance (4m Y5).
- A scripted case in which a nation is put into an emergency with an empty wallet shows, in order: debasement with coin credibility falling at once, extra coins in its wallet, household hoarding, the standard coin changing, and after the deficit ends a recoinage that restores fineness and coin credibility. The nation of this case starts with no bullion. A second case gives the same nation a full bullion reserve: it sells metal, and it does not debase while metal is left. The case sets the nation's debt and funds the buyers of its bonds, and gives a rival coin the share and the margin a change of standard needs.
- A measurement report: how many emergencies, debasements and recoinages occur per seed without scripting, how many emergencies end without a debasement, how much lending falls while households hoard, inflation and exchange rates around them, hoards, bank capital lost or gained on the player's hoard trades. Observations, not pass marks. [Draft] values change only with the user's approval after it.
- A new GDD decision records 4c.

## 8. Order of work

Each step is one commit that passes the gates.

1. Coin credibility and fiscal credit and their effects on the value function and the bond spread (V1–V6, V2a), and the targets on the path (T1).
2. Standard coin, quality and the exchange rate (S1–S5).
2a. Emergency spending (X1–X6). It includes the sale of metal (X3a).
3. Debasement and reminting (D1–D7).
4. Hoarding: ledger columns, hoard accounts, households, the player's commands (H1–H7).
5. Recoinage (R1–R7).
6. Newspapers, statistics, views.
7. Measurement, fixtures, GDD.

## 9. Left to the builder

- Layout of the new state and accounts, and integer rounding under the identities.
- The order of the yearly steps inside the mint, as long as D4 and coin conservation hold after each.
- How the scripted case of section 7 starts its emergency: by test set-up of one nation's state and wallet, never by a change of shipped data.
- 4b builds only what 4b needs. The hoarded column and the counters of D4 are added in 4c with a new section version.
