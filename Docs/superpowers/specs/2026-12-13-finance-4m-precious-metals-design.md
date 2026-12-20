# Plan 4m: Precious Metals — Mines, Mining Rights, Pre-emption, Treasure and Alchemy — Design

Status: approved by the user, 2026-12-13; revised the same day after Codex's review (`.superpowers/sdd/plan4m/codex-review.md`). Four rules were decided by the user in that revision and are marked **[User 12-13b]**: metal grades (U2, U2a), the fixed content of a piece (W4), raw metal as treasure and no wear (W2, W3, W7), and the floor of coin credibility (C2). Revised again on 2026-12-13 after Codex's re-review (`.superpowers/sdd/plan4m/codex-rereview.md`): the user confirmed two of the Planner's readings, marked **[User 12-13c]** (a grade's fine content is its price factor, U2a; the quota follows the capital's price, G4), and asked for the floor of coin credibility to be a number of its own (C2). After Codex's third review the user decided three more points, marked **[User 12-13d]**: the argen of a fitting is nominal (W4, Y5), the coins from an emergency sale are plain wallet money (C1, 4c X3), and lots of a noble, the crown or a nation are bought by the main buyers only (W6). The **[Draft]** numbers are tuned at test time, with the user's approval.
Amends Plan 4b (`2026-12-13-finance-4b-coinage-design.md`) and Plan 4c (`2026-12-13-finance-4c-credibility-design.md`). Neither is built yet. The rules that change them are folded into those two documents and their plans: U1, U2, P4, P5, Y1 and Y4 into 4b; C1–C4 into 4c. The rest is built by a plan of its own, `Docs/superpowers/plans/2026-12-13-finance-4m-precious-metals.md`, after 4b and before 4c.

Marks: **[User]** decided by the user in the 2026-12-13 dialogue. **[Proposal]** the Planner's rule, which the user may change. **[Builder]** left to the builder. **[Draft]** a number that changes only with the user's approval after measurement.

## 1. Intent

In 4b the metal of coins is a number: each nation owns a share of a deposit and digs 3% of it a year. The game also has precious metals as goods: solith (a gold-like metal) and argen (a silver-like metal) are mined at sites on the map, traded, and worked into jewellery and plate. The two never meet. A nation with a vault of gold cannot sell it, a noble's jewellery is eaten like bread, and alchemy makes no metal.

**[User]** Precious luxuries that can be turned into money must exist: the upper class, the nobles and the crown need them, and so does the theme of alchemy. This is a place where the game must be realistic. So the metal of coins becomes the metal of the mines.

## 2. Goals, non-goals, anti-goals

Goals
- Every coin is struck from solith or argen that a mine dug or an alchemist made. No metal exists as a bare number in the ground.
- The crown has first refusal on the metal of its own soil; what it does not take is sold on the market.
- A nation decides how much metal comes out of its soil through mining rights.
- Raw metal, jewellery and plate are kept, not eaten, and can be turned back into metal and so into money.
- The k% path of 4b still bounds the coin supply. More metal never means more coins than the path has room for.

Non-goals
- Private coinage. Only a nation's mint strikes coins.
- Keshite, dravine and mythar as money. They stay luxuries and parts.
- Veins that run out.
- Screens. The UI plan gets a follow-up once this is approved.

Anti-goals
- Metal that appears or vanishes without a mine, an alchemist, a recipe that uses it or the loss of melting.
- A smith or a mint that gives back more metal than it took.
- A continent that cannot get metal by any trade route.

## 3. What the code and data give (`codex/plan3-impl`, 2026-12-13)

- `data/fullscale/goods.csv`: `solith` (base price 100) and `argen` (80), raw, luxury, tags `consumer|precious`; products `solith_jewellery` (860, licensed) and `argen_plate` (445); parts `argen_fittings`, `keshite_bearings`, `mythar_alloy`, `dravine_filament`.
- `facilities.csv`: `solith_mine` and `argen_mine`, Primary, private, only on terrain `sp_solith` / `sp_argen`; output 40, 60, 100, 160 by era. `goldsmith` and `silversmith`, Tertiary, core only. Nothing runs out.
- `map_nodes.csv`: 5 continents, 25 nations. All 20 solith sites lie in one nation of continent 1; the 22 argen sites lie in another nation of continent 1 (11) and one nation of continent 4 (11). Continents 2, 3 and 5 have neither metal.
- Era 4 has `alchemic_reagent` and a reagent works; no recipe makes a metal.
- `agents/licenses.rs`: licences by good and nation, with an expiry. `agents/nobles.rs`: nobles with purses. Luxuries are bought and consumed (`requests/town.rs`).
- The tag `precious` is read by nothing in the engine.
- Every solith and argen site is a specialty site: a mine there puts out 1.25 times its recipe, and a fifth of it one grade higher. So mines dig mid and high grade, and merchants' stocks hold every grade. A grade's price factor is 0.6, 1, 1.8 and 3.5 (low, mid, high, best). A recipe's output is never of a higher grade than its lowest input.
- The smiths take the same metal in every era and make more pieces: the goldsmith 6 solith for 3, 5, 8 and 12 pieces of jewellery, the silversmith 8 argen for 4, 6, 10 and 16 pieces of plate and, from era 2, 3, 5 and 8 fittings.
- Households buy raw solith and argen as luxuries and use them up.
- A market lot can belong to households, a merchant, a facility, a group or the player; not to a noble or a nation.

## 4. Approaches

1. **Mines as the only source, metal bought by the mint (chosen) [User].** 4b's deposits and yearly digging are removed. The nation pre-empts the output of its mines and buys the rest it needs on the market; the yearly mint strikes coins from the nation's bullion into the room of the path.
2. Keep 4b's numbers and add only melting and the mint's purchase of market metal. Smaller, but two unrelated sources of the same metal remain. Not chosen by the user.
3. Free coinage: whoever brings metal gets the coins, and the nation keeps a fee. Rejected as the main rule by the user; its market side is kept (rule P3).

## 5. Rules

### 5.1 The metals and their par

- U1 **[User]** Solith is the gold of coins and argen the silver.
- U2 **[Proposal]** Par: one unit of solith strikes `coinage.coins_per_solith` (100 **[Draft]**) standard coins and one unit of argen `coinage.coins_per_argen` (80 **[Draft]**), the goods' base prices today. These replace 4b's `coins_per_gold_unit` and `coins_per_silver_unit`. That is the par of one fine unit, which is one unit of the mid grade. Par is a count of coins and does not move with the price level: it is the metal in a coin. Market prices do move with the continent's price index, so when prices stand above their base the metal is worth more than par, the mints' bids find no sellers and coin supply lags the path until prices come back. That is the gold standard's own brake and is wanted.
- U2a **[User 12-13b]** Ore is not pure: a grade is how little waste it holds. Every grade is coin metal and counts by its fine content. **[User 12-13c]** A unit's fine content is its grade's price factor, so no new number is needed: 0.6 fine units for low, 1 for mid, 1.8 for high, 3.5 for best. A unit's par is par × that factor. Bullion is kept in fine units; fractions are carried in thousandths. A change of a grade's price factor therefore also changes how much metal a mine yields.

### 5.2 Veins and mining rights

- G1 **[User]** Some veins are added, so that the continents without metal are not wholly dependent. **[Proposal]** Each continent that has no site of a metal gets `2` sites of it (**[Draft]**): continents 2, 3 and 5 get two solith and two argen sites each, continent 4 two solith sites. Eight solith and six argen sites in all, on village nodes with terrain `mountain` or `hills`, spread over different nations. The exact nodes are map data the builder proposes and the user approves.
- G2 **[User]** A mine of solith or argen digs only under a mining right of the nation its node lies in, and the nation sets how much metal comes out through those rights.
- G3 **[Proposal]** A right belongs to one mine and is kept in a table of its own (the trade licences' table is by good and nation and does not fit). It is bought from the nation when the mine is built, for `mining.right_fee_permille` (100 **[Draft]**) of the mine's own share of a year's quota at the pre-emption price, paid by the owner (an NPC mine from its cash), runs `mining.right_years` (5 **[Draft]**) years and is renewed for the same fee. Mines that exist at world start hold a right from the first turn. A right follows its mine to a new owner for the rest of its term, with no new fee. Without a right a mine stands idle.
- G4 **[Proposal]** Each new year the nation sets one quota per metal, in units a year. It starts at what its mines can dig. It goes up by `mining.quota_step_permille` (100 **[Draft]**) when the metal's average price on the market of the nation's capital last year, at the mid grade, was above par, and down by the same step when it was below `mining.quota_low_permille` (800 **[Draft]**) of par; never above what the mines with rights can dig, never below `mining.quota_min_permille` (300 **[Draft]**) of that. What a mine can dig is its recipe's output at its level and expansion, times its site's multiplier, with its aids present and no variance. Quota and capacity count units of every grade alike. **[User 12-13c]** The price is the capital's, though a distant mine's own market may move the other way. A year with no price there leaves the quota unstepped, within the same bounds.
- G5 The quota is split among the rights in proportion to what each mine can dig, and each mine's weekly output is capped at its share ÷ 52. The cap is a whole number of units; the remainder of the division is dug in the first weeks of the year. A week not used is lost. A right granted during a year gets its part of the quota for the weeks left, spread over those weeks, and the year's quota rises by it. Every right granted in one year gets the ratio of quota to capacity that was fixed at the new year.
- G5a **[User 12-20]** A nation's unmet need for coin metal counts as demand of its mines: a mine plans the market's forecast output plus its share of what the crown wants this week (the bullion gap, at most what the wallet above its floor pays), at most its weekly allowance.
- G6 A nation with no site has no quota. A continent with no nation gives no rights; its sites stand idle.

### 5.3 Pre-emption and the mint's purchases

- P1 **[User]** The crown has first refusal. Each week the nation of a mine's node may buy its solith or argen at the pre-emption price: `mint.preempt_permille` (800 **[Draft]**) of the unit's par (U2a), lowest grade first, paid from the national wallet to the mine. It is taken at production, before the metal is stored or sent to market and in the same step as it is paid, so a player's mine cannot keep its output from the crown. Metal an alchemist makes (5.6) is pre-empted the same way.
- P2 **[Proposal]** The nation pre-empts while the coin value of its bullion is under its bullion target: `mint.bullion_years_permille` (1500 **[Draft]**) of its even share of the year's step of the path (k × the path target ÷ the continent's nations). For this it may take its wallet down to `mint.wallet_floor_permille` (500 **[Draft]**) of the wallet target, since metal bought under par comes back as more coins at the mint. These payments are made before the state's ordinary spending of the week.
- P2a **[User]** What the nation does not take is the mine's to sell on the market like any good.
- P3 **[Proposal]** A nation whose bullion is under target after P1 bids for metal on the market of its capital at up to `mint.market_bid_permille` (950 **[Draft]**) of the unit's par, under the same wallet floor; it pays the market's price. This is how a nation without mines gets coin metal. A bid for one good with a price cap is new code: today's only state purchase (`agents/defense.rs`) buys every good at the market's price. That defence purchase skips solith, argen, jewellery and plate from now on.
- P3a **[Proposal]** Standing bid. A nation at or over its bullion target still buys solith, argen and pieces (W5) offered on its capital's market at or under the pre-emption price, and pays that posted price, from its wallet's excess only. (A medieval mint likewise posted one price for bullion of a given weight and fineness, and that price was the floor of the bullion market.) So metal has a floor of `mint.preempt_permille` of par wherever a state has money to spare, and bullion can rise above the target.
- P3b During an emergency (4c X1) a nation buys no metal at all: no pre-emption, no bid, no standing bid.
- P4 Bought metal goes into the nation's bullion reserve (4b M3). 4b's deposits, the yearly digging of 3% and the seeded split among nations (4b M1, M2, M5) are removed.
- P5 **[Proposal]** At world start each nation holds bullion worth one bullion target, half in each metal by coin value.

### 5.4 The yearly mint

- Y1 The path, k and the room are 4b's (K1–K4). 4b C1 and C2 become one split: the year's room is split among the continent's nations by the coin value of the bullion each holds, never more than it holds, by 4b C2a. A nation with a share of S coins strikes solith units = S × (the solith part of its bullion's coin value) ÷ par of solith, rounded down, then argen units for the rest ÷ par of argen, rounded down; if argen runs out it adds whole solith units as long as they fit. What is left, less than one unit's par, is not minted (4b C4). This replaces 4b C3; 4c D2 and R3 choose metal the same way.
- Y2 New coins go into the nation's wallet (4b C5). The mint's gain is booked in the year the metal is struck: the coins minted less what that metal cost. Each nation carries the cost of its bullion per metal at its average; start bullion is carried at par, so it shows no gain. Cost follows the fine metal, fractions included; the coins paid for pieces that are melted count as spent on metal.
- Y3 A continent whose nations hold too little bullion ends the year under its path. That is allowed, as in 4b, and is now the normal state of a continent that metal does not reach. The measurement report follows it (section 7).
- Y4 Metal identity, tested every year, in place of 4b M4: for each nation and metal, in fine units, start bullion + metal bought + metal melted out of pieces − metal sold − metal struck into coins = bullion + bullion on offer. Recoinage (4c R3) counts as metal struck. Bullion a nation has put on a market (C1) is on offer until it is sold or taken back, and cannot be struck meanwhile. The amount on offer is the same metal as the nation's lots on the market, written a second time for this identity only; Y5 counts it once. A fraction under one fine unit is carried and has no coin value.
- Y5 Physical balance, tested every year: for each metal, in fine units, all the metal outside coins (raw units, the content of pieces, bullion, wherever they are) = the metal at world start + dug + transmuted − lost in working (metal a recipe took less the content of the pieces it made) − lost in melting − lost with goods by a path the engine already has − struck. Every batch of a smith and every melt loses zero or more, so a gain in one batch cannot hide behind a loss in another. Metal that goes into goods other than jewellery and plate (fittings) counts as lost in working.

### 5.5 Treasure: metal, jewellery and plate as wealth

- W1 **[User]** Precious luxuries hold their value and can be turned into money.
- W2 **[Proposal]** `solith_jewellery` and `argen_plate` are no longer used up when bought. **[User 12-13b]** Neither is raw solith or argen that households buy. A bought unit goes into the buyer's treasure, kept per item (each grade apart): one stock per market node for households, beside their pending wishes; one per noble; one per nation for the crown. The player's pieces stay in the player's stores as goods. Households' demand is today's; only what happens after the purchase changes.
- W2a **[Proposal]** Nobles and the crown buy no luxuries today, so they get a demand of their own. A noble spends `treasure.noble_permille` (100 **[Draft]**) of each week's outflow from the purse on pieces at the city's market. A nation at its bullion target spends `treasure.crown_permille` (50 **[Draft]**) of its wallet's weekly excess on pieces at its capital's market.
- W3 **[User 12-13b]** Treasure does not wear. (The national accounts treat precious metal and jewellery the same way: valuables are stores of value that do not deteriorate in normal use, SNA 2008 §10.13.) A stock falls only by sale, so stocks grow as long as their holders have money; the measurement report follows them (section 7).
- W4 **[User 12-13b]** A piece holds the same metal in every era: 2 units a piece of jewellery and 2 units a piece of plate, the content of the era-1 recipes, at the fine content of the piece's own grade (U2a). The smiths' later recipes therefore take more metal for their larger output (**[Draft]**): the goldsmith 6, 10, 16 and 24 solith; the silversmith 8, 15, 25 and 40 argen, which is 2 a piece of plate and 1 a fitting. Since a piece is never of a higher grade than the metal it was made from, no smith puts out more metal than it took. A short week rounds each line of a recipe on its own; where that would leave a batch holding more metal than it used, pieces are cut until it does not. **[User 12-13d]** The argen of a fitting is nominal: fittings are never cut and hold no metal that is followed, so in a short week the plate may hold all the metal used and the fittings still come out.
- W4a Melting gives back `treasure.melt_permille` (900 **[Draft]**) of a piece's content, counted over the whole batch melted. Only a mint melts. A facility has one recipe an era and NPC facilities do not weigh output against input, so smiths do not melt. Raw metal is not melted and counts in full.
- W5 The mints' bids (P3, P3a) take pieces at the bid for the metal they hold, and melt them into bullion. So a piece is never worth less than its metal at the pre-emption price while a state has money to spare. At today's prices that floor is about a quarter of the price of plate (2 argen × 80 × 0.9 × 0.8 = 115 of 445) and about a sixth of jewellery (144 of 860): both are mostly work, and raw metal, with a floor of four fifths of par, is the plain store of wealth.
- W6 Who sells: households when their cash is under the keep level (today's `bond_keep_weeks` of desired spending, the level 4c H4 also uses); a noble when the purse is under `treasure.noble_keep_weeks` (8 **[Draft]**) weeks of its outflow; the crown under 5.7. They offer raw metal first, then plate, then jewellery, on their market; what is offered stays the seller's until a buyer takes it, and what finds no buyer stays. For this a market lot can belong to a noble and to a nation, which is new. Such a lot cannot be pledged or stored. The crown offers pieces only: raw metal a nation offers is bullion (C1). **[User 12-13d]** Such a lot is bought by households, by a facility for its inputs, by the aggregated merchants, by the player, and by a mint, a noble or the crown; defence buying, contracts, standing orders, ventures and the detailed merchants' carriage do not see it. It cannot be held for a standing order either. The lot leaves the seller when a buyer takes it; the buyer pays in the same step, and the seller receives the price less the market's usual charges. **[User 12-13f]** A lot of a noble, the crown or a nation is sold in the first rank, with the households' lots and in arrival order among them; the lots of merchants and facilities follow. So a state's metal is not left waiting behind the traders' stock when it sells for an emergency.
- W7 **[User 12-13b]** Treasure is counted in its holder's wealth at its market price, unsold offers included.

### 5.6 Alchemy

- A1 **[User]** Alchemy takes part in the metals. **[Proposal]** From era 4 a new facility, the transmutation works (Tertiary, core only), turns `alchemic_reagent` and `copper` into solith: 40 reagent and 10 copper for 40 solith a week (**[Draft]**; about 3,300 coins of inputs for 4,000 coins of metal at par and 3,200 at the pre-emption price). It pays only when solith sells above the pre-emption price. It needs no vein and no mining right; its metal is pre-empted like a mine's (P1).
- A2 The path still bounds coins, so transmuted metal lowers the price of metal and of treasure, not the value of money.

### 5.7 What changes in 4c

- C1 **[Proposal]** The emergency bill is paid as 4c X3 says: from the wallet's excess, then by state bonds, then from the wallet below its target. Metal is not a source of the bill. The nation sells it ahead: when the emergency is drawn and after each bill but the last it offers bullion on its capital's market (4c X3a), at most `emergency.bullion_sale_permille` (100 **[Draft]**) of each metal's reserve a week, and pieces of the crown's treasure when bullion is short; bullion on offer is set apart from the reserve (Y4). It buys none back while the emergency lasts (P3b). **[User 12-13d]** The coins a sale brings are plain wallet money: they are part of the wallet's excess, and the state's ordinary spending and its debt service may use them. **[User 12-13e]** The offer is worth the next bill less the excess as it stands, and an excess below zero adds its shortfall: with the wallet 40 under its target and a bill of 300 the nation offers metal worth 340. So a nation with metal sells it before it borrows; what ordinary spending or debt service takes after the offer is not offered again that week and may fall to a bond. **[User 12-13f]** Pieces are offered only for what the bullion itself cannot cover, the weekly cap counted: metal that found no room on the market stays in the reserve and is not replaced by pieces, and that part of the bill may fall to a bond.
- C2 **[Proposal]** A coin's value is its metal: fineness ÷ standard fineness × (1 + the clean-record bonus). Coin credibility is no longer in it (replaces the first point of 4c V5). The quality of a continent's money (4c S3) is the average fineness ratio of its circulating coins, without the bonus, so it is 1.0 exactly when every coin is of standard fineness; the bonus only ranks rows for the standard coin and the player's premium. The coin credibility base no longer follows a target (replaces the first point of 4c V2, and 4c V3 for this figure; V3 stays for fiscal credit): a debasement lowers it at once by `credibility.debase_fall_permille` (200 **[Draft]**), and each year without one raises it by `credibility.rise_permille`, up to 1.0. **[User 12-13b]** It has a floor: a coin keeps some trust for its metal. (Until the re-review the floor was written as the lowest fineness a coin may have over the standard; that wording no longer holds, see the end of this rule.) (In the Great Debasement of 1544–51 English silver fell from 92.5% to 25% fine and the coin still passed. The Planner found no source for a stated floor on trust; the rule is the Planner's reading.) Credibility acts on the trust in a continent's money and so on the exchange rate (4c S3b, S4). **[User 12-13c]** The floor is a number of its own, `credibility.coin_floor_permille` (400 **[Draft]**), no longer derived from the lowest fineness. With a floor of 300 and a lowest fineness of 400 the base may fall to 300.
- C3 **[Proposal]** During an emergency a nation debases (4c D1) after one deficit year instead of two, with a debt ratio of `coinage.debase_emergency_debt_permille` (500 **[Draft]**) or more instead of 0.9, and only when its bullion, at par, is worth less than one week's bill. In the year of a debasement it remints `coinage.remint_first_permille` (500 **[Draft]**) of its older rows instead of 200. **[User 12-13e]** This rule applies from the first new year after the one at which the emergency was drawn: at the new year of the draw the nation decides by the ordinary rule.
- C4 Debased minting uses less metal for the same coins (4c D2) and recoinage spends bullion (4c R3), as before, now in solith and argen.

## 6. Statistics and views

- Per nation and metal, each year: rights and their quota, metal dug, pre-empted, released to the market, bought on the market, sold, struck, bullion held and on offer; what the nation spent on metal and the mint's gain; treasure by holder kind, in units, fine metal and market value. Flows of metal are in fine units, rights and quotas in physical units of any grade; the carried fraction and the year's opening stock are shown, so that Y4 can be checked from the figures.
- Per metal, for the world: the terms of the physical balance (Y5). The world's starting stock is one of them.
- Per continent: the metal's average price against par, metal brought in and taken out by trade.

## 7. What done looks like

- 30-year runs on seeds 1, 2, 3: the metal identity (Y4) and the physical balance (Y5) every year; coin conservation every turn; 4b's ledger rule and path rule.
- A scripted case: a nation with no mine buys metal on its market and mints; a household short of cash sells a piece of plate, a mint buys and melts it.
- A measurement report, as observations: per continent the coin supply against the path and the price level (the watch for falling prices where metal does not arrive), the metal's price against par, flows of metal between continents, each nation's mint gain beside 4b's, treasure stocks and their growth, the smiths' output under the dearer recipes, how often a quota moved. **[Draft]** values change only with the user's approval after it. If a continent's prices keep falling, more veins (G1) is the first remedy.
- A new GDD decision records this and amends the 4b and 4c decisions and the catalogue decision on specialties.

## 8. Left to the builder

- Layout of rights, quotas and treasure stocks. (Where pre-emption sits is fixed by P1: before storage and sale, paid in the same step.)
- How the mint's bid is placed on a market.
- Where treasure stocks are kept, and the weekly order of the new purchases beside state spending.
