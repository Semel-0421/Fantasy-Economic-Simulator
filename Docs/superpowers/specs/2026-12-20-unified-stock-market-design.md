# Unified stock market and the end of credit on assets: design

Date: 2026-12-20. Status: **draft for the user's review**. Korean copy: `2026-12-20-unified-stock-market-design.ko.md`.
Marks: **[User 12-20]** is decided by the user on that day; **[Proposal]** is the Planner's proposal and waits for approval; **[Open]** needs the user's choice.

## 1. Why

Plan 4 is monetarist: the price level is steered by coin issue alone, and banks hold full reserve (4a design, section 1). Buying assets on credit does not fit that, and one stock exchange per nation splits share trading into small markets. The user decided on 2026-12-20 to trade shares on one market per continent and to stop credit on assets. Speculative overheating stays in the game as a thing that happens; short selling stays as its brake.

## 2. What is decided

- U1 **[User 12-20]** Each continent has one stock market. The stock exchanges of its nations and its continental exchange for ventures (DEC-131, DEC-132) become that one market.
- U2 **[User 12-20]** Facility shares, venture shares and private-bank shares of a continent are all on its market. They are priced the same way: the fundamental value of one share times the market's premium.
- U3 **[User 12-20]** The market has one premium, so one heating and one burst for the whole continent.
- U4 **[User 12-20]** The player trades the shares of the continent they stand on at any bank branch on that continent.
- U5 **[User 12-20]** Shares of another continent are traded only at a unified exchange. Every nation has one unified exchange. At a unified exchange the shares of every continent can be traded.
- U6 **[User 12-20]** No credit on assets: household margin credit (DEC-131, 4a L3) ends, and shares are no longer collateral with margin calls (DEC-130).
- U7 **[User 12-20]** Short selling stays, as the brake on overheating.
- U8 **[User 12-20]** Overheating itself is allowed. No rule is added to prevent a bubble.

## 3. Proposals that fill the gaps

### 3.1 The market

- M1 **[Proposal]** Holdings stay where they are booked today: a facility's outside shares are held by the households of its nation (through the funds for a paid issue, 4a P3b), a venture's by the households of its port's nation, a bank's by its holders. Only the market, its premium and its indicators become continental. This keeps dividends, paid issues, rights and bankruptcy payouts (DEC-129 as amended, 4a K-rules) unchanged.
- M2 **[Proposal]** The market's value is the sum of the fundamental values of all shares on it. Its idle money is the idle money of the households of all its nations.
- M3 **[Proposal]** A unified exchange stands at the nation's capital, at its bank branch there. A nation without a bank branch in its capital has none until it has one.
- M4 **[Proposal]** At a unified exchange a share of another continent is paid in that continent's coin, exchanged through the international banks at the rate of the week, as a venture pays the far traders today (DEC-132). Dividends and sale proceeds on such a share go, as today, to the player's deposit at the bank of the share's nation, in its coin.
- M5 **[Proposal]** NPC households and funds buy only shares of their own continent. Trade across continents is the player's.
- M6 **[Proposal]** The groups' rule of DEC-134 stays and reads the continent's premium: at 1.3 or more a group lists what it may, at 0.8 or less it buys back. (It never compared two exchanges; it compares the premium with fixed marks.)

### 3.2 The premium without credit

Today the premium moves each week by momentum, by the week's net margin credit over the market's value, and back toward one; each quarter the buyers' expectation takes in the new idle money of the market's households (DEC-131).

- P1 **[Proposal]** The credit term leaves the weekly move (`market.credit_weight_permille` is deleted). In its place stands the week's net flow of own money: coins the households, funds and the player paid for shares on the market, less coins paid out to them for shares, less the proceeds of new short sales, plus the cost of shorts bought back, over the market's value, at a weight `market.flow_weight_permille` (250 **[Draft]**, the old credit weight).
- P2 **[Proposal]** Momentum, reversion, the weekly cap, the bounds 0.2 to 10 and the quarterly expectation from idle money stay. One idle weight for the market: `market.idle_weight_permille` (400 **[Draft]**, today's value for exchanges); `market.venture_idle_weight_permille` is deleted.
- P3 **[Proposal]** Heated at 1.5 and burst at 2.5 stay. The second burst trigger (heated, credit shrinking, leverage above 0.6) is deleted with leverage. No dice, as today.
- P4 **[Proposal]** Published each quarter per continent: price over the fundamental, short interest (value of open shorts over market value), the quarter's net flow, phase. Leverage, credit growth and margin debt are no longer published for stock markets.
- P5 **[Proposal]** A stock burst no longer brings a credit crunch (4a E2): no bank has lent on shares, and a bank's book capital counts its shares without the premium (4a book-capital rule), so a burst does not reach a bank. The rate lift of a crunch (DEC-134) is then only reachable from a property burst, if Q1 keeps credit on land.

### 3.3 Collateral and calls

- C1 **[Proposal]** Shares of any kind are not collateral: they do not raise the player's credit limit and are not seized or sold for a loan. An overdue loan's seizure order (DEC-130, DEC-037) loses its share step.
- C2 **[Proposal]** `bank.margin_call_permille` and `bank.margin_call_weeks` stay only for what Q1 leaves (land) and for the short desk's own call (S3). If Q1 removes land too, the loan margin call is deleted whole.
- C3 **[Proposal]** A bank's book capital loses the term "margin debt it funded itself" (4a book-capital rule). `PrivateBanks` loses its margin columns; `AssetMarkets` loses margin debt, write-offs and the per-bank split.

### 3.4 Short selling as the brake

- S1 **[Proposal]** The licence is per continent market (it was per exchange, DEC-133): fee, 52 weeks of trading on that market, the deposit at a bank of that continent. Shorts are opened and closed where the share can be traded (U4, U5).
- S2 **[Proposal]** A short is paid in full in advance: the deposit must hold 150% of the cost of buying all shorts back (`short.open_permille`, as today), and that part is blocked. This is a pledge of the seller's own coins, not credit, so it stands with U6.
- S3 **[Proposal]** The call at 130% and the forced buy-back stay. What the deposit lacks is taken from the player's coins on that continent, then from their demand deposits there. What is still missing is a debt to the lender of the shares that the player must pay before any new trade on any market; no bank lends it. (Today the bank lends the rest; that loan ends.)
- S4 **[Proposal]** The brake: new short sales lower the premium through P1, and short interest is published (P4).
- S5 **[Proposal]** The banks' public funds sell short too (D4 in section 4).

## 4. The doctrine check and the questions for the user

The user's goal (2026-12-20) is a market economy run by the sum of the claims of the Friedman monetarist line. The research report `reports/프리드먼 통화주의 정책 정리.md` gathers those claims and grades its evidence; several key texts were read only through summaries, so each line below says what it rests on.

### 4.1 What the doctrine settles

- D1 **[Doctrine]** The authorities do nothing about a stock bubble: no change of the coin path for share prices, no pressure on banks, no rescue after a burst (Friedman and Schwartz 1963 on 1928-29, by summary; Friedman 1999; Fama; Sumner). This is U8, and it confirms P5.
- D2 **[Doctrine]** The state sets no margin ratio and no loan-to-value. A lender sets its own terms and bears its own loss (Friedman 1948, primary; Friedman 1960, by summary). Where a figure such as `bank.margin_call_permille` stays, it is a bank's own rule, not a law of the state.
- D3 **[Doctrine]** The one tool the line offers against credit on rising assets is on the lender's side: the more a lender has out against a fast-rising asset, the more own capital it must hold (Schwartz 2002, by abstract).
- D4 **[Inference]** Short selling is open to more than the player. The line is silent on short selling; the adjacent evidence (Miller 1977; Beber and Pagano 2013) says a market without short sellers is overpriced and that bans hurt price discovery. With the player as the only short seller the brake of U7 is one person's choice. So Q2 is answered: the banks' public funds sell short too, fully paid in advance (S2), with shares lent for a fee and no bank coin borrowed. **[Proposal]** `fund.short_permille` 50 **[Draft]**.

### 4.2 Where the user's decision and the doctrine part

- Q1 **[Open]** U6 ends all credit on assets. The second report (`reports/통화주의 계보 학자별 연구.md`, with primary text of Simons and of Friedman and Schwartz) corrects the first reading: this is not the position of Simons either. Simons (1934, 1936) and the 1933 Chicago memoranda forbid credit made from deposits; a lender that sells its own shares may lend, on shares and on land too. Friedman (1948), Director (1955), Brunner and Meltzer oppose any state choice among kinds of credit. Nobody in the line forbids credit by the kind of collateral. So U6 is stricter than the whole line; it shares the direction of Simons's ideal (as few fixed money contracts as possible) and, as a fixed rule, avoids the discretion Friedman opposed. The 4a design as approved (margin credit only from the bank's own capital, L3) is already the line's own answer. Three consistent choices:
  - **A, total ban (as decided, stricter than the line):** no credit on shares and none on land. A bubble grows on own coins only; a crash forces no sales and breaks no lender. Cost: the ban is evaded unless other credit that can buy shares is closed or tracked too (unsecured bank loans, merchants' credit, bills); the market is thinner. The design then says "a fixed rule of the game, one step past the line", not "Simons".
  - **B, equity-funded credit (Simons and the 1933 plan; closest to 4a as approved):** share and land loans only from a lender's own capital or from bonds of fixed term, never callable on demand, total loans not above the capital raised; no state ratio (D2). Credit exists and creates no money; a crash costs the lender's owners.
  - **C, free private credit (Friedman, Meltzer):** lenders set their own margins, no state rule, no rescue; the lender's capital demand rises with what it has out on rising assets (D3). Most leverage and fastest prices; still no fall in the coin supply.
  - Land: a ban on land credit is further from the line than a ban on share credit (Simons's preferred contract is the very long loan). If land credit is opened while share credit stays closed, the report recommends long fixed-rate loans from equity-funded lenders, with no redemption at face and no state guarantee.
  - Recommended: **keep A for shares, as you decided, and name it honestly as the game's own rule; for land take B** (long loans from lenders' own capital), because the line gives no ground for a land ban and land bought with coins alone gathers with whoever holds the most coins. If you want one rule without exceptions, A for both remains coherent.
- Q3 **[Open]** Timing (not a question of doctrine). Recommended: plan and build after M2, as its own package before C1, since it rewrites share code of lane A (A2 margin credit, A5 share capital) that is still in review. The other choice builds it into lane A before M2 and moves M2 back.

### 4.3 What the report raises outside this design

Not decided here; listed so that they are not lost: near-moneys (Simons: fund units, bills and time deposits that are paid on demand at face act as money, so the rule against them matters more than the mint rule); a tax on the unimproved value of land (Friedman 1978, "the least bad tax"); state bonds in peacetime (Friedman 1948 allows none; 4c has state bonds); publishing the coin path as a rule on mint output, since coin crosses borders.

## 5. What changes in confirmed decisions

| Decision | Change |
|---|---|
| DEC-129 | The player trades a facility's shares at any branch on its continent (was: of its nation's bank), and from another continent only at a unified exchange. |
| DEC-130 | Shares are not collateral; no margin call on shares. Land by Q1. |
| DEC-131 | Stock markets: one per continent; no margin credit; premium by P1 to P3; indicators by P4; a stock burst brings no crunch (P5). Property markets by Q1. |
| DEC-132 | No continental exchange of its own: ventures are on the continent's market; venture shares are not collateral. |
| DEC-133 | Licence per continent market; no loan on a forced buy-back (S3); NPC short sellers by D4. |
| DEC-134 | The groups' rule reads the continent's premium (M6). |
| DEC-145 (4a) | L3 (margin credit from private banks) is deleted; E2 by P5; the book-capital rule by C3. |

## 6. Data and saves

- `AssetMarkets`: one stock market per continent in place of one per nation plus one venture market per continent. Its saved section gets a new version; older saves are refused, with no converter, as in A5. The recorded start saves and run fixtures are re-recorded.
- Config: deleted `market.credit_share_permille`, `market.credit_weight_permille`, `market.repay_permille`, `market.leverage_limit_permille`, `market.venture_idle_weight_permille` (and for land by Q1); added `market.flow_weight_permille` and, by D4, `fund.short_permille`.
- Views and the client: the exchange list gains the share's continent and nation; the indicators change (P4); the refusal texts "trade at its nation's bank" and "trade at the continent's exchange" become "trade at a bank on its continent" and "trade at a unified exchange". Screen work is Codex's.

## 7. How it is checked

- Conservation of coins every week, as today, in the stock, short and cross-continent cases.
- A scripted case: a share of the player's continent is bought at a village branch of another nation of that continent; a share of another continent is refused there and bought at a unified exchange, with the exchange booked through the international banks.
- A scripted case: no household and no bank holds margin debt at any week of a 30-year run; a loan request with only shares as collateral is refused.
- A scripted case: a short sale lowers the premium in the next week against the same world without it; a forced buy-back with a short deposit leaves a debt and no loan.
- Measurement on six seeds over 30 years, against the figures of DEC-131 and DEC-132: how often a continent's market heats and bursts, the highest premium, bankruptcies, population. The draft weights are set from it.

## 8. Not in this design

- A price formed by an order book. The price stays the fundamental value times the premium.
- NPC trade in shares across continents (M5).
- Screens. They follow in the client plan.
