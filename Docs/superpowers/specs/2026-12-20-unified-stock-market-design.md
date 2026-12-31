# Unified stock market and private credit on assets: design

Date: 2026-12-20. Status: **approved by the user on 2026-12-20; the plan follows when M2 is near**. Korean copy: `2026-12-20-unified-stock-market-design.ko.md`.
Marks: **[User 12-20]** is decided by the user on that day; **[Doctrine]** follows from the monetarist line the user set as the goal; **[Approved 12-20]** is a Planner's proposal the user approved that day; **[Draft]** is a value that only works for now and is set in the final balancing pass, after all building (user 12-20). This package fixes rules, not values.

**[User 12-23, reaffirmed 12-28] Later amendment, not built.** The target is one pan-continental stock market that lists every share, beside stock markets that each cover only their own continent. This document describes the package as built, in which the continent's market stands in for it. Open: its premium, NPC access (M5) and its relation to the unified exchanges (U5). See DEC-152 in `Docs/GDD/03_Decisions.md`.

## 1. Why

Plan 4 is monetarist: the price level is steered by coin issue alone, and banks hold full reserve (4a design, section 1). One stock exchange per nation splits share trading into small markets, so the user decided on 2026-12-20 to trade shares on one market per continent.

On credit the user decided twice that day. First: no credit on assets at all. Then, after reading the two research reports on the monetarist line (`reports/프리드먼 통화주의 정책 정리.md`, `reports/통화주의 계보 학자별 연구.md`): **credit from private lenders is allowed; the state gives none. Money is the measure by itself, and credit must work as credit, without a bubble of money.** The second decision stands and replaces the first. It is what both wings of the line share (Simons and the 1933 Chicago memoranda; Friedman, Director, Brunner, Meltzer): lending is done with money that bears the risk, never with money made from deposits, and the state does not choose which lending is good.

Speculative overheating stays in the game as a thing that happens; short selling stays as its brake.

## 2. What is decided

- U1 **[User 12-20]** Each continent has one stock market. The stock exchanges of its nations and its continental exchange for ventures (DEC-131, DEC-132) become that one market.
- U2 **[User 12-20]** Facility shares, venture shares and private-bank shares of a continent are all on its market. They are priced the same way: the fundamental value of one share times the market's premium.
  Joint-stock company shares also trade on that market while the issuer is open (NC22), with the same premium and minimum share price. They are booked in the issuer’s nation.
- U3 **[User 12-20]** The market has one premium, so one heating and one burst for the whole continent.
- U4 **[User 12-20]** The player trades the shares of the continent they stand on at any bank branch on that continent.
- U5 **[User 12-20]** Shares of another continent are traded only at a unified exchange. Every nation has one unified exchange. At a unified exchange the shares of every continent can be traded.
- U6 **[User 12-20, second decision]** Private credit on assets is allowed: margin credit on shares and loans against shares and land stay (DEC-130, DEC-131, 4a L3). The state lends nothing on assets and sets no terms for such credit.
- U7 **[User 12-20]** Short selling stays, as the brake on overheating.
- U8 **[User 12-20]** Overheating itself is allowed. No rule is added to prevent a bubble.
- U9 **[User 12-20, second decision]** Credit creates no money. Whatever is lent on an asset is coin that already exists and that its lender puts at risk.

## 3. Rules that fill the gaps

### 3.1 The market

- M1 **[Approved 12-20]** Holdings stay where they are booked today: a facility's outside shares are held by the households of its nation (through the funds for a paid issue, 4a P3b), a venture's by the households of its port's nation, a bank's by its holders. Only the market, its premium and its indicators become continental. This keeps dividends, paid issues, rights and bankruptcy payouts (DEC-129 as amended, 4a K-rules) unchanged.
- M2 **[Approved 12-20]** The market's value is the sum of the fundamental values of all shares on it. Its idle money is the idle money of the households of all its nations; its margin debt is the margin debt of all of them.
- M3 **[Approved 12-20]** A unified exchange stands at the nation's capital, at its bank branch there. A nation without a bank branch in its capital has none until it has one.
- M4 **[Approved 12-20]** At a unified exchange a share of another continent is paid in that continent's coin, exchanged through the international banks at the rate of the week, as a venture pays the far traders today (DEC-132). Dividends and sale proceeds on such a share go, as today, to the player's deposit at the bank of the share's nation, in its coin.
- M5 **[Approved 12-20]** NPC households and funds buy only shares of their own continent. Trade across continents is the player's.
- M6 **[Approved 12-20]** The groups' rule of DEC-134 stays and reads the continent's premium: at 1.3 or more a group lists what it may, at 0.8 or less it buys back. (It never compared two exchanges; it compares the premium with fixed marks.)

### 3.2 The premium

The premium moves each week by momentum, by the week's net margin credit over the market's value, and back toward one; each quarter the buyers' expectation takes in the new idle money of the market's households (DEC-131). That stays.

- P1 **[Approved 12-20]** The weekly move keeps its three terms, read for the continent's market: momentum, net margin credit of the week over the market's value (`market.credit_weight_permille`), reversion. New short sales of the week count against the credit term and shorts bought back count for it, so that short selling pushes the premium down (S4).
- P2 **[Approved 12-20]** The weekly cap, the bounds 0.2 to 10 and the quarterly expectation from idle money stay. One idle weight for the market: `market.idle_weight_permille` (400 **[Draft]**, today's value for exchanges); `market.venture_idle_weight_permille` is deleted.
- P3 **[Approved 12-20]** Heated at 1.5 and burst at 2.5 stay, and so does the second burst trigger (heated, credit shrinking, leverage above 0.6). No dice, as today.
- P4 **[Approved 12-20]** Published each quarter per continent: price over the fundamental, leverage, credit growth, short interest (value of open shorts over market value), phase.
- P5 **[Approved 12-20]** A stock burst can bring a credit crunch as in 4a E2, now for the continent's market. It costs the lenders' capital and no coin disappears (K1).

### 3.3 Credit that creates no money

- K1 **[Doctrine]** Credit on an asset is paid only from the lender's own capital or from money its owner has given up for a fixed term. It is never paid from demand deposits, which stay fully backed by coin (4a). The plan re-reads every loan and margin path of 4a against this line; a path that fails it is changed, and the change is listed for the user.
- K2 **[Doctrine]** The state sets no margin ratio and no loan-to-value, and it lends nothing on assets. The figures in the configuration (`market.credit_share_permille`, `market.leverage_limit_permille`, `bank.margin_call_permille`, `bank.margin_call_weeks`) are the lenders' own practice, shown to the player as the bank's terms and not as law.
- K3 **[Doctrine]** A lender bears its own loss. After a burst no lender is rescued: a bank whose capital is gone fails by the rules of 4a, and its depositors still hold their coin.
- K4 **[Approved 12-20]** Shares stay collateral and stay under the margin call (DEC-130); a venture's shares follow the same rule as a facility's on the unified market.

### 3.4 Short selling as the brake

- S1 **[Approved 12-20]** The licence is per continent market (it was per exchange, DEC-133): fee, 52 weeks of trading on that market, the deposit at a bank of that continent. Shorts are opened and closed where the share can be traded (U4, U5).
- S2 **[Approved 12-20]** Opening at 150% and the call at 130% stay (`short.open_permille`, `short.call_permille`). On a forced buy-back the bank lends what the deposit lacks, as today; that loan is private credit under K1.
- S3 **[Approved 12-20]** The banks' public funds sell short too when the market is heated, with the same deposit rule and with shares lent for a fee: `fund.short_permille` 50 **[Draft]** of a fund's assets at most. The line is silent on short selling; the adjacent evidence (Miller 1977; the 2008 bans) says a market without short sellers is overpriced, and with the player alone the brake is one person's choice.
- S4 **[Approved 12-20]** The brake: new short sales lower the premium through P1, and short interest is published (P4).

## 4. The doctrine behind it and the timing

- D1 **[Doctrine]** The authorities do nothing about a stock bubble: no change of the coin path for share prices, no pressure on lenders, no rescue after a burst. Friedman and Schwartz (The Great Contraction, primary text) record the Board's "direct pressure" of 1929 as tried without success, find the crash of October 1929 confined to the stock market, and put the disaster in the fall of the stock of money, not in the losses. Under full reserve that fall cannot happen here. This is U8.
- D2 **[Doctrine]** Both wings forbid only credit made from deposits, and neither forbids credit by the kind of collateral. Simons (Economic Policy for a Free Society, primary text) lets a lender that sells its own shares lend; Friedman (1948, primary text) wants the controls over stock-market credit gone. This is U6 and U9, K1 and K2.
- D3 **[Doctrine, not added]** Schwartz (2002, by abstract) would raise a lender's capital demand as its credit on fast-rising assets grows. It is the one tool the line offers on the lender's side. It is not in this design, since U8 adds no rule against a bubble; it is named so that it can be added later.
- D4 **[Evidence]** The texts read in full: Friedman 1948, 1962 and 1968, Simons 1948, The Great Contraction, "Has Government Any Role in Money?" (1986), Cochrane 2014. Read only through summaries: Friedman 1960, A Monetary History chapters 6 and 8, Schwartz 1986 and 2002, Brunner and Meltzer's papers. The reports grade every claim.
- T1 **[User 12-20]** Timing: planned and built after M2, as its own package before C1. With credit left as it is, the package does not rewrite the margin code of lane A (A2); it changes the market's scope, the trade places, the idle weight, the licence and the funds.

What the reports raise outside this design, listed so that it is not lost: near-moneys (Simons: fund units, bills and time deposits paid on demand at face act as money, so the rule against them matters more than the mint rule); a tax on the unimproved value of land (Friedman 1978); state bonds in peacetime (Friedman 1948 allows none; 4c has state bonds); publishing the coin path as a rule on mint output, since coin crosses borders.

## 5. What changes in confirmed decisions

| Decision | Change |
|---|---|
| DEC-129 | The player trades a facility's shares at any branch on its continent (was: of its nation's bank), and from another continent only at a unified exchange. |
| DEC-130 | Unchanged. Venture shares follow it on the unified market (K4). |
| DEC-131 | Stock markets: one per continent, with one premium, one idle weight and continental indicators (P1 to P4). Margin credit and the crunch stay. Property markets unchanged. |
| DEC-132 | No continental exchange of its own: ventures are on the continent's market. |
| DEC-133 | Licence per continent market (S1); the banks' public funds sell short too (S3). |
| DEC-134 | The groups' rule reads the continent's premium (M6). |
| DEC-145 (4a) | L3 stays, read against K1 in the plan; E2 is for the continent's market (P5). |

## 6. Data and saves

- `AssetMarkets`: one stock market per continent in place of one per nation plus one venture market per continent. Its saved section gets a new version; older saves are refused, with no converter, as in A5. The recorded start saves and run fixtures are re-recorded.
- Config: deleted `market.venture_idle_weight_permille`; added `fund.short_permille`. The credit keys stay.
- Views and the client: the exchange list gains the share's continent and nation; the indicators are per continent; the refusal texts "trade at its nation's bank" and "trade at the continent's exchange" become "trade at a bank on its continent" and "trade at a unified exchange"; margin and call figures are shown as the bank's terms (K2). Screen work is Codex's.

## 7. How it is checked

- Conservation of coins every week, as today, in the stock, margin, short and cross-continent cases.
- A scripted case: a share of the player's continent is bought at a village branch of another nation of that continent; a share of another continent is refused there and bought at a unified exchange, with the exchange booked through the international banks.
- A check for K1: in a 30-year run the demand deposits of every bank are covered by its coin in every week, and the sum of credit on assets of a bank never exceeds its capital plus its fixed-term money.
- A scripted case: a burst wipes out a bank's capital; the bank fails, no coin is created or destroyed, and its depositors are paid in full.
- A scripted case: a short sale lowers the premium in the next week against the same world without it; a heated market makes the funds sell short up to their limit.
- No balancing in this package: the draft values (`market.idle_weight_permille` 400, `fund.short_permille` 50) only have to let the cases above run. How often a market heats and bursts, the highest premium, bankruptcies and population are measured and tuned in the final balancing pass.

## 8. Not in this design

- A price formed by an order book. The price stays the fundamental value times the premium.
- NPC trade in shares across continents (M5).
- A lender's capital demand that rises with asset prices (D3), and rules on near-moneys.
- Screens. They follow in the client plan.
