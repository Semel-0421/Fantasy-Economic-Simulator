# Coinage, precious metals and state credibility: design rules tested against monetary history

Scope: the three local designs, 4b (coinage: k% path and bullion), 4m (precious metals: mines, rights, pre-emption, treasure, alchemy) and 4c (credibility, debasement, hoarding, recoinage), all dated 2026-12-13. Rules are cited by design and rule id (for example 4b K1). "Cited Findings" hold only sourced facts. "Inferences" hold my own reasoning and say so. Numbers marked [Draft] in the designs are compared with sourced ranges where a range exists.

Method note: I read Munro's Toronto working paper 417 in full text (pdftotext) and the full text of Drelichman and Voth's "Lending to the Borrower from Hell". Most other findings come from search abstracts and summaries of the named papers, and those carry less weight. Sargent and Velde (2002), Spufford, Reinhart and Rogoff, and Karaman, Pamuk and Yildirim-Karaman were not fetched this session; see the Gaps sections.

## Q0. What are the main rules?

### Takeaway
The designs make up a closed commodity-money system. Coins come only from mined or transmuted metal, struck at fixed pars into the room under a fixed k% path. The state takes metal by pre-emption at 80% of par. Debasement by reminting is the only way supply crosses the path. Hoarding takes good coin out of the price index, and recoinage restores fineness without shrinking supply.

### Cited Findings (rules as written; source: the local designs, not quoted outside this file)
- 4b K1, K2: k = `currency.k_permille` 30 [Draft], fixed and the same for every continent. The path target starts at the start coin supply and grows by k each year, rounded down.
- 4b K3, K4: room = max(target − supply, 0). Supply after the mint ≤ target. In 4c D4 this becomes: standard minting only into room, and supply = start + standard minted + extra pieces from reminting.
- 4b C1–C4, 4m Y1: the year's room is split by the coin value of each nation's bullion. Metal is struck in whole units, and anything less than one unit's par is not minted.
- 4b M1, 4m U2, U2a: par is 100 coins per fine unit of solith and 80 per fine unit of argen [Draft], and it never moves. A grade's fine content equals its price factor (0.6/1/1.8/3.5). Market prices move with the price index, so when prices are above base, mints find no sellers. The design calls this "the gold standard's own brake".
- 4b M2, 4m P2, P5: start bullion is one bullion target, 1500‰ [Draft] of the nation's even share of the year's path step.
- 4m G2–G5: a mine digs only under a nation's right. The fee is 100‰ of a year's quota share, the term 5 years. The yearly quota steps ±10% on the capital's price against par. Floor 30% of capacity, ceiling equal to capacity.
- 4m P1, P2, P3, P3a, P3b: the crown pre-empts at production at 800‰ of par while bullion is under target, drawing the wallet down to 500‰ of its target. It bids on the market up to 950‰ of par. A standing bid at 800‰ applies even above target, paid from excess. No buying during an emergency.
- 4m Y2: the mint's gain is coins struck minus metal cost. Start bullion is carried at par.
- 4m W2–W7: raw metal, jewellery and plate are kept as treasure and never wear. Nobles spend 10% of purse outflow and the crown 5% of excess on pieces [Draft]. Melting returns 900‰ [Draft]. Owners sell when short of cash. Treasure counts in wealth at market price.
- 4m A1, A2: from era 4, transmutation makes 40 solith a week from 40 reagent and 10 copper. The path still bounds coins.
- 4m G1: each continent without a metal gets 2 sites of it [Draft].
- 4c V1–V6: coin credibility and fiscal credit are separate figures. A debasement cuts coin credibility by 0.2 at once. It recovers by `rise_permille` (20) a year, with a floor of 0.4 [Draft]. The fiscal credit target is 1 − ½·debt ratio − ½·(deficit years ÷ 4), rising at most 0.02 a year and falling at most 0.2. A missed bond payment sets the fiscal score to 0. Bond spread = (1 − fiscal credit) × 10 percentage points [Draft].
- 4c X1–X6: emergencies are drawn at 5% a year and last 3 years. The bill is 30% of the wallet target a year. It is paid from excess, then bonds, then the wallet below target. Metal is sold first via X3a, at most 10% of each metal's reserve a week.
- 4c D1, D1a, 4m C3: a nation debases one step of 100‰ after 2 deficit years with a debt ratio ≥ 0.9. In an emergency it is 1 deficit year, a debt ratio ≥ 0.5, and bullion below one week's bill. Minimum fineness 400‰.
- 4c D2, D3: a debased mint issues coins backed by the metal at the new fineness. Reminting calls in 20% a year of each older row (50% in the year of a debasement). The extra pieces go to the nation's wallet, with no metal added and no share for the coin holder.
- 4c S1–S5: a standard coin per continent. Quality = average fineness ratio of circulating coins. Trust = coin-weighted coin credibility. Exchange rate uses price index ÷ trust.
- 4c H1–H7: hoards are left out of the published money total. Each week households hoard idle × (1 − quality) × 500‰, taking the best rows first. They release when short of cash, or over 2 years once quality is 1. The player buys good coin at the year's premium plus a 1% fee and a 10% risk mark-up.
- 4c R1–R6: recoinage starts after 2 years without a deficit, once bullion covers ≥ 25% of the metal needed. Fineness returns to standard at once. Debased coins are swapped one for one into the standard row as bullion allows, and supply does not fall. Coin credibility is raised to 0.7 at completion.
- 4c T1: per-nation targets and debt limits use the path target, not the actual supply.

### Inferences
- The system's money growth is set by min(k path, metal inflow). The behaviour of the whole system therefore depends on whether metal inflow per continent is above or below k = 3% of the money stock a year (see Q1).

### Gaps
- None for this inventory.

## Q1. Can a money supply limited by mined metal follow a fixed k% path? (4b K1–K4, 4m U2, G1, G4, Y3)

### Takeaway
Historically no. Metallic money stocks grew in bursts and droughts, not along a smooth path. Even the Price Revolution, the largest monetary expansion before 1800, gave roughly 1.1–1.3% a year over the century. A 3% path is about two to three times that. Under 4m most continents will sit below the path most of the time, so the path will rarely bind. Money growth will in practice be set by mines, quotas and pre-emption, which is the outcome 4b was meant to replace.

### Cited Findings
- Expansion: experts estimate, "albeit on shaky grounds", that Europe's stock of monetised silver rose about three to three and a half times during the 16th century. American silver began arriving in the 1540s, and Potosí's output rose steeply in the 1560s once mercury amalgamation was in use. — [Wikipedia: Price revolution](https://en.wikipedia.org/wiki/Price_revolution)
- Hamilton's total of American silver imports is about 3,915 metric tons. By the 1560s–70s European mine production was probably only about half of the New World inflow. — summarised from [Price revolution](https://Www.wikipedia.org/wiki/Price_revolution) and [LSE, rise and decline of the global silver standard](https://researchonline.lse.ac.uk/id/eprint/119883/1/The_rise_and_decline_of_the_global_silver_standard_LSE_002_.pdf) (search summary)
- Munro treats the Central European silver-mining boom from the 1460s–1520s as the first monetary cause of the Price Revolution. Revisionists argue that much of the new money accommodated a growing economy. — [Munro, UT-ECIPA-MUNRO-99-02](https://www.economics.utoronto.ca/workingPapers/UT-ECIPA-MUNRO-99-02.pdf) (search summary)
- Castilian prices rose 53% between 1566 and 1600. In some years American silver was 40% of Crown revenue, and in others almost none arrived. — [Drelichman & Voth, "Lending to the Borrower from Hell", Economic Journal (full text read)](https://econ-papers.upf.edu/papers/1164.pdf)
- Contraction: in the late-medieval bullion famines, mint outputs fell drastically in the 1440s–1470s, with deflation of about 35%. In England a 35% fall in the Phelps Brown–Hopkins index came with the collapse in mint output. Bordeaux mint production fell by half in the 1380s. — [Munro lecture notes L03B](https://www.economics.utoronto.ca/munro5/L03BMedievalMoney.pdf); [Munro, Black Death paper](https://www.economics.utoronto.ca/munro5/MunroBlackDeathCopenhagen.pdf); [Wikipedia: Great Bullion Famine](https://en.wikipedia.org/wiki/Great_Bullion_Famine)
- The causes of the famine are contested: a drain of silver to the East that European mines could not match (John Day, Past & Present 1978), with hoarding as an aggravating factor (Pamuk). — [Wikipedia: Great Bullion Famine](https://en.wikipedia.org/wiki/Great_Bullion_Famine)

### Inferences (mine)
- 3x–3.5x over 100 years compounds to about 1.1–1.3% a year. 53% over 34 years in Castile is about 1.3% a year in prices. A fixed k = 3% is above the best sourced historical money-growth era average. In a metal-limited engine the path will usually be slack (room > 0 every year), so K4 holds trivially and k only matters where metal is abundant.
- Where metal is abundant (continent 1 holds all 20 original solith sites and 11 argen sites), the path will bind. Pre-empted metal then piles up in bullion, and the standing bid P3a keeps buying even above target. Expect continent 1 to accumulate large idle bullion, while continents 2, 3 and 5, with only 2+2 new sites each under G1, run below path. That is a built-in core/periphery split, much like the historical Iberia/Asia drain pattern. It may be good for gameplay but it is not "money growth as a rule".
- The design's "brake" (U2: market price above par, so no sales to the mint) is historically sound, because mint output did collapse when the bullion price exceeded the mint price (Q2, Q5). But in this engine the price index is driven by the money total (4b §5.6). With supply below path and real output growing (4b §7 measures it), the continent's price level falls, which in turn makes metal cheap relative to par and restarts minting. This is a Hume-style self-correcting loop, and it works only if enough metal physically reaches the continent. If it does not, the result is a persistent bullion-famine deflation. The design already names more veins (G1) as the first remedy.
- Deflationary trap risk: HIGH on the metal-poor continents, and higher still when combined with treasure accumulation (Q5) and hoarding (Q3).

### Gaps
- I found no sourced year-by-year money-stock growth series (for example Glassman/Redish, or Velde-Weber's European stock estimates) in this session. The 1.1–1.3% a year figure is my arithmetic on a "shaky" estimate.
- No sourced estimate of pre-industrial real output growth to compare with k. 4b §7 plans to measure it in-engine.

## Q2. What did debasement at face value do to prices, mint output and revenue? (4c D1–D5, V2, S4, approach 1 "face value")

### Takeaway
The face-value approach and the existence of real fiscal gains are well supported: the English Great Debasement yielded about £1.0–1.3 million against roughly £1 million of taxation. Two details differ from history. Prices rose much less than the metal fell, and with a lag of years in Munro's data. And debasement drew coin to the mint because the public was paid part of the gain. In the designs the state calls coins in and keeps all of the gain.

### Cited Findings
- Great Debasement, England: between May 1542 and April 1551 the fine silver in the penny fell from 0.639 g to 0.108 g, an 83.1% cut. It was restored to 0.477 g in October 1551 and was 0.480 g at the Elizabethan recoinage of November 1560. — [Munro, "The Coinages and Monetary Policies of Henry VIII", UofT WP 417, 2010 (full text)](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)
- Prices: allowing three years for full effect, the Phelps Brown–Hopkins CPI rose 123.04% (163.21 in 1541 to 364.03 in 1556), against the 491.72% that strict reciprocity with silver content would predict. By five-year means it rose only 77.06% (153.69 in 1536–50 to 272.12 in 1551–55). Inflation was "almost never proportionate" to a debasement. — [Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)
- Seigniorage rates: mint charges on silver were 61.11% by the April 1545 debasement and stayed above 50% (one exception at 45.83%) until April 1551. They fell to 2.50% after 1553. Normal charges were small: 0.51% on 1526 gold and 2.22% on some silver. Edward IV's 1464 debasement had taken a 12% fee, and later fees were lowered to raise mint intake. — [Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)
- Revenue: Challis put total mint profits from July 1542 to Michaelmas 1551 at about £1,285,000 including the Irish mints, while Dietz estimated £1,014,500. Over 1544–51, tax revenue was about £976,000, plus £1,048,255 from crown lands (1544–54). Military spending was about £3.5 million, and the rest was borrowed in the Low Countries. Mint output in 1544–51 was 1,091,666 lb of silver (face £3.02 million) and 44,016 lb of gold (face £1.32 million). — [Munro WP 417, n.77–78](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)
- Munro: "aggressive" debasements were fiscal policy aimed at mint profit through both higher output and a higher seigniorage rate, ultimately to pay for war. — [Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)
- Debasement puzzle: in the Great Debasement minting rose by a factor of 2.8, and debasements attracted a lot of metal. Coinage charges often rose after a debasement. Prices did not adjust instantly, but Rolnick, Velde and Weber argue the lag was weeks, not years, so it cannot explain years of high mint volume. — [Rolnick, Velde & Weber, "The Debasement Puzzle", Minneapolis Fed QR](https://www.minneapolisfed.org:443/research/qr/qr2142.pdf) (search summary; full text was refused with 403)
- Velde, Weber and Wright model light and heavy coins with imperfect information and bargaining. After a debasement, depending on the incentives offered, there are equilibria with positive seigniorage in which old and new coins circulate together. Whether Gresham's law holds depends on whether coins pass by weight or by tale. — [Velde, Weber & Wright, Minneapolis Fed SR 215 / RED 1999](https://www.minneapolisfed.org/research/staff-reports/a-model-of-commodity-money-with-applications-to-greshams-law-and-the-debasement-puzzle)
- Kipper und Wipper (c. 1619–23): German princes debased small coin to finance the Thirty Years' War. The Bundesbank calls it the highest inflation in the Empire's history. One source reports food prices rising about eightfold from 1620 to 1623 on sparse data. Peasants refused to bring goods to market for fear of debased coin, and the episode ended when the public stopped accepting the coins and authorities restored the old system in 1623–24. — [Bundesbank data note](https://bundesbank.de/resource/blob/616858/314894679a92f4ba2c07263311c2c900/472B63F073F071307366337C94F8C870/the-german-economic-crisis-of-1618-to-1623-data.pdf); [NY Fed Liberty Street](https://libertystreeteconomics.newyorkfed.org/2013/06/crisis-chronicles-300-years-of-financial-crises-1620-1920); [Wikipedia](https://en.wikipedia.org/wiki/Kipper_und_Wipper)
- Castilian vellón: Motomura's data cover minting, seigniorage and money supply in Castile from 1597 to 1643. Seigniorage at the royal mints is cited at about 10%. Deflationary "crydowns" came in 1628, 1642, 1659, 1664 and 1680, and the disorder ended with Charles II's reforms of the 1680s. — [Motomura 1994, JEH](https://ideas.repec.org/a/cup/jechis/v54y1994i01p104-127_01.html); [Motomura 1997, EEH](https://ideas.repec.org/a/eee/exehis/v34y1997i3p331-367.html); [García de Paso, 1628 crydown](https://documentos.fedea.net/documento/eee-110/texto) (abstracts and summaries only)

### Inferences (mine)
- Verdict on face value (4c approach 1): SUPPORTED. Coins passed by tale, debasement paid, and the payer was the public through inflation.
- Verdict on D3 (state calls in 20%/50% of old rows a year and keeps all extra pieces): PLAUSIBLE SIMPLIFICATION with a sign error in incentives. Historically holders brought coin voluntarily because the mint price rose, which is the public's share of the gain. Forced call-in has no historical counterpart except demonetisation decrees. The engine gives the state 100% of the gain. Historical seigniorage was 50–61% of the face value coined even at the extreme, and the rest went to the coin holder. Suggestion: give holders a share (for example the rest after a seigniorage of 50–60%), or accept that the state's gain is about 1.6–2x the historical one.
- Verdict on prices: the engine's price index follows the published money total, so prices rise in proportion to extra pieces, minus hoards (H1). That gives proportional or more-than-proportional inflation, while history shows less than proportional (123% vs 492%). The hoarding rule pulls toward history. Whether it overshoots depends on the H2 rate (Q3).
- Verdict on D1 step and floor: a step of 100‰ with a floor of 400‰ is milder than England (92.5% to 25%) and far milder than Kipper und Wipper. It is a reasonable game bound.
- Verdict on V2 coin floor 0.4: NO EVIDENCE FOUND for a floor on trust. Kipper und Wipper shows acceptance can collapse (refusal of coin). The floor is defensible only because fineness itself cannot go below 400‰.
- Runaway-inflation risk: LOW. Steps are capped, reminting adds a bounded share each year, and D5 stops all standard minting until the path catches up. The real risk is the reverse: D5 freezes sound neighbours' minting on the continent, which together with hoarding could turn a debasement into deflation for everyone else.

### Gaps
- Sargent and Velde's "The Big Problem of Small Change" (2002) and Velde's work on French debasements were not fetched. I have no sourced French seigniorage share of royal revenue, although it is commonly cited as large in the 14th century.
- No sourced share of Castilian Crown revenue from vellón seigniorage. The Motomura figures are behind a paywall.
- The Rolnick-Velde-Weber full text was refused (403), so the "weeks" price lag comes only from the search summary.

## Q3. When does Gresham's law hold, and does the hoarding rule match? (4c H1–H7, S1–S3)

### Takeaway
The designs set up exactly the conditions under which the modern literature says Gresham's law does hold: a fixed legal rate (face value) and costly use of good coin at a premium. Hoarding of good coin is therefore SUPPORTED in direction. Two points are not: the size of the weekly hoarding rate, and leaving out melting and export of good coin.

### Cited Findings
- Rolnick and Weber argue the popular law ("bad drives out good") has many exceptions. Without legal restrictions, good money circulates at a premium. Bad money drives out good only when using good money at a premium is costly. Undervalued small-denomination coin tends to leave circulation, while large-denomination coin circulates at a premium. Their examples include US coinage from 1792 to 1853. — [Rolnick & Weber, "Gresham's Law or Gresham's Fallacy?", JPE 1986](https://ideas.repec.org/a/ucp/jpolec/v94y1986i1p185-99.html); [Minneapolis Fed](https://minneapolisfed.org/research/staff-reports/greshams-law-or-greshams-fallacy)
- Velde, Weber and Wright: whether Gresham's law holds depends on whether coins trade by weight or by tale. Mixed circulation of old and new coins can be an equilibrium. — [SR 215](https://www.minneapolisfed.org/research/staff-reports/a-model-of-commodity-money-with-applications-to-greshams-law-and-the-debasement-puzzle)
- 1690s England: silver was worth more as bullion abroad than at face value in London, so coin drained abroad, and clipped and worn coin stayed in circulation. — [Wikipedia: Great Recoinage of 1696](https://en.Wikipedia.com/wiki/Great_Recoinage_of_1696); [NY Fed Liberty Street](https://libertystreeteconomics.newyorkfed.org/2013/09/crisis-chronicles-the-not-so-great-re-coinage-of-1696/)
- Fifteenth-century contemporaries blamed the bullion famine on hoarding, and Pamuk says hoarding made it worse. — [Wikipedia: Great Bullion Famine](https://en.wikipedia.org/wiki/Great_Bullion_Famine)

### Inferences (mine)
- H2, H3 (hoard the best rows first): SUPPORTED. Under face value (4c non-goal: one coin is one unit in every wallet) there are no premia in ordinary trade, which is the restricted case in which Rolnick and Weber accept Gresham's law.
- H5 (the player buys good coin at a premium from the money changer): SUPPORTED. It mirrors the Rolnick-Weber point that good coin trades at a premium where a market for it exists.
- Missing channel (plausible simplification): historically the good coin was melted and exported as bullion, not just held. The designs keep hoards as coins, and a hoard cannot be melted into bullion for a mint or sold abroad. This loses the 1690s mechanism, where good coin leaves the continent and the money supply contracts.
- Rate risk: H2 hoards idle × (1 − quality) × 0.5 EVERY WEEK. At quality 0.9 that is 5% of idle money a week, so about 93% of the idle stock would be hoarded within a year (1 − 0.95^52 ≈ 0.93). Even at quality 0.97 (a single 100‰ step on 30% of coins) it is 1.5% a week, about 54% a year. Hoarded coins leave the published money total. The anti-inflation effect could therefore exceed the debasement's inflation and produce DEFLATION on the continent after a debasement, which is the opposite of the historical record (Q2). It also takes money from 4a lending. I would call this the rule most likely to overshoot. Consider a yearly rate, or a target hoard share that is approached gradually.
- H4 releases hoards over 2 years only once quality is exactly 1.0. Quality is 1.0 only after every circulating coin is recoined. If recoinage never completes (Q6), hoards are never released and stay as a permanent money sink.

### Gaps
- No quantitative historical estimate of how fast or how much good coin was hoarded after a debasement was found.
- The Sargent-Velde treatment of small change and Gresham (coin shortages of small denominations) was not fetched.

## Q4. Mint pre-emption, mining royalties, mining rights (Bergregal), and bimetallic par and its drift (4m P1–P3a, G2–G5, U2; 4b M1)

### Takeaway
A crown claim of about 20% on newly mined precious metal has a strong precedent in Spain's royal fifth (quinto). Pre-emption at 80% of par is economically a 20% royalty. History also shows that such rates were cut to 10%, and later to 3%, when ore quality and profits fell, so a fixed 20% claim with a rising market price would push real-world miners to evade. Fixed par with moving market prices reproduces the historical mint-price problem. With two fixed pars and no coin-level ratio, though, the bimetallic drift will show up only as one metal never reaching the mint.

### Cited Findings
- A 1504 decree set the royalty on American bullion at one fifth (quinto) to encourage mining. In Mexico it was effectively replaced by the tenth (diezmo) by the mid-1600s. In Peru the quinto stayed until 1736, though another source gives 1723 for a cut to 10%, and the royalty was cut further to 3% in 1777. The reduction was motivated by declining ore quality and profits. — [Wikipedia: Royal fifth](https://en.wikipedia.org/wiki/Royal_fifth); [Encyclopedia.com: Quinto real](https://www.encyclopedia.com/humanities/encyclopedias-almanacs-transcripts-and-maps/quinto-real); [IRSH article on Potosí labour 1680–1812](https://www.cambridge.org/core/journals/international-review-of-social-history/article/dynamics-of-continuity-and-change-shifts-in-labour-relations-in-the-potosi-mines-16801812/D71140DC3C8D3AB2D160B89264812FA0) (dates conflict across sources)
- Mint price versus market: Elizabeth's 1560 recoinage offered £3.162 per Troy pound of pure silver, below the £3.191 offered for debased coin. Munro says this is why a restoration ("renforcement") was much harder than a debasement and needed a ban and demonetisation of earlier coins. Princes lowered mint fees in order to attract bullion (for example to 2.67% by 1492). — [Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)
- Bimetallic ratio: the English gold:silver mint ratio of 11.158:1 was re-established by the 1560 recoinage and kept for a long time after. — [Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)
- Undervalued coin at the mint leaves circulation (US 1792–1853). — [Rolnick & Weber](https://ideas.repec.org/a/ucp/jpolec/v94y1986i1p185-99.html)

### Inferences (mine)
- P1 at 800‰ of par is a 20% levy when market price equals par. That matches the quinto: SUPPORTED as a magnitude. But when market prices stand above par (U2 expects this whenever the price index is above base), the effective levy is above 20% and can exceed 40%. Historically that is the setting in which royalties were cut or evaded. The engine forbids evasion (P1 takes the metal at production), so the cost lands on mine owners' profits. Player mines may become unprofitable, which would make mine ownership a dead mechanic for the player. G4 steps quotas up when price > par but does not raise the pre-emption price.
- Normal mint charges were 0.5–3% (Munro). The state's mint gain under Y2 (par minus a cost of 80% of par, about 25% on cost) is therefore much larger than a historical mint charge. It is better read as royalty plus seigniorage together. That is a plausible simplification, but the "mint gain" statistic should not be compared to historical seigniorage rates.
- G3 (rights as a fee per mine, 5-year term) resembles concession systems: PLAUSIBLE. I found no sourced Bergregal fee levels.
- Bimetallic par (100 vs 80 coins per unit) is a value par per unit, not a weight ratio. Each metal's market price drifts with its own supply, which is concentrated in a few nations. When one metal's market price exceeds par and the other's does not, only the cheaper one reaches the mint (P3 bids fail for the dearer). This is the historical bimetallic outcome, where the overvalued metal is coined and the undervalued one leaves the mint. It is SUPPORTED in direction. Because all coins pass as 1 unit regardless of metal, there is no coin-level Gresham between metals. Expect bullion composition to drift toward one metal. C3's split by bullion composition handles this without breaking.

### Gaps
- No sourced data on German Bergregal rates (the Zehnt, a tenth) or on mint pre-emption (Vorkaufsrecht) of silver from Saxon/Tyrolean mines. Not fetched this session.
- Karaman, Pamuk and Yildirim-Karaman on monetary systems (including Ottoman mint practice) were not fetched.

## Q5. Plate and jewellery as a wealth store, and its monetisation in crises (4m W1–W7, C1; 4c X3a)

### Takeaway
Treating precious objects as non-wearing stores of value matches national accounts and the broad historical pattern of melting plate in emergencies. But the designs give treasure a permanent inflow (nobles 10% of outflow, the crown 5% of excess, households' raw metal) and an outflow only when owners are short of cash. That makes treasure a growing sink for coin metal that competes with the mints.

### Cited Findings
- The designs cite SNA 2008 §10.13 (valuables are stores of value that do not deteriorate). I did not verify it this session.
- Contemporaries of the fifteenth-century bullion famine blamed hoarding, and Pamuk says hoarding made the famine worse. — [Wikipedia: Great Bullion Famine](https://en.wikipedia.org/wiki/Great_Bullion_Famine)

### Inferences (mine)
- Direction: PLAUSIBLE. The W5 melt floor (a piece is worth at least its metal at the pre-emption price) fits a world where mints bought plate.
- Sink risk: every unit of solith or argen held as treasure is metal that cannot be coined. Treasure demand grows with noble and crown income and never wears (W3). On metal-poor continents this drains the same small inflow the mint needs, which deepens the Q1 deflation. Measure the treasure share of metal outside coins over 30 years. Historically, plate and hoards were a large share of the metal stock, but I have no sourced number.
- C1/X3a (sell bullion before borrowing in an emergency): PLAUSIBLE. Selling at up to 10% of reserve a week into a single capital market will press the local metal price down, and the sale proceeds are limited by market depth. Depending on liquidity this may be a weak mechanic.

### Gaps
- No sourced figures on plate melting in crises (for example the English Civil War mints or Spanish church silver) or on the share of the metal stock held as plate. I know of these episodes but did not verify them, so they stay here as a gap and not as findings.

## Q6. Recoinage episodes (England 1560–61, 1696): cost, speed, contraction; compared with 4c R1–R6

### Takeaway
Historical recoinages were costly, needed demonetisation, and (in 1696) caused a sharp monetary contraction. 4c's recoinage is costless to holders, does not demonetise, and never shrinks supply. That is a deliberate simplification (anti-goal: no coins taken from wallets). It removes the main historical cost and replaces it with a slow, bullion-limited swap.

### Cited Findings
- 1560: the Elizabethan recoinage restored silver at a lower mint price than the debased coin had offered (£3.162 vs £3.191 per pound fine). A restoration therefore had to rely on a ban and demonetisation of old issues. Elizabeth's reformed coinage held only 75.12% as much silver as before the debasement. — [Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)
- 1696: clipped and worn hammered silver made up most of the coin, and forgeries were about 10% of the currency. Lowndes proposed a lighter new standard to cut costs and avoid price dislocation. Locke insisted on full weight, and Parliament sided with Locke. The cost to the state was about £2.7 million, covered by a window tax. Another source gives about £11 million face value of old coin against £6.8 million actually struck. In the second half of 1696 the economy "essentially stopped": the monetary contraction led to unemployment, poverty and unrest, and there was a shortage of small silver. — [NY Fed Liberty Street, "The Not-So-Great Re-Coinage of 1696"](https://libertystreeteconomics.newyorkfed.org/2013/09/crisis-chronicles-the-not-so-great-re-coinage-of-1696/); [Wikipedia](https://en.Wikipedia.com/wiki/Great_Recoinage_of_1696); [Oxford, Newton and the Mint: recoinage theories](https://newtonandthemint.history.ox.ac.uk/great-recoinage/recoinage-theories); [Birnie via Taylor & Francis](https://www.taylorfrancis.com/chapters/mono/10.4324/9781315019413-23/money-banking-public-finance-arthur-birnie) (cost figures differ across sources)
- Kipper und Wipper ended with debased coins declared illegal and withdrawn, and a return to the old system in 1623–24. — [Wikipedia](https://en.wikipedia.org/wiki/Kipper_und_Wipper); [Bundesbank](https://bundesbank.de/resource/blob/616858/314894679a92f4ba2c07263311c2c900/472B63F073F071307366337C94F8C870/the-german-economic-crisis-of-1618-to-1623-data.pdf)
- Castile's vellón deflations (1628 and later) were repeated "crydowns", that is, reductions of face value. — [García de Paso](https://documentos.fedea.net/documento/eee-110/texto)

### Inferences (mine)
- R3 and R4 (one-for-one swap, the state pays the metal, supply unchanged): the state bearing the cost matches 1696 (Locke's full weight, with the cost met by tax). The absence of contraction does NOT match 1696. History offers a cheaper alternative (Lowndes's devaluation) and a crydown alternative (Castile). The designs take neither. Verdict: PLAUSIBLE SIMPLIFICATION, but it drops the most salient historical cost.
- R1 requires bullion cover of ≥ 25% of the metal needed plus 2 deficit-free years. A nation that debased did so because it had no bullion (D1a requires bullion below one week's bill), and in an emergency P3b forbids metal purchases. Afterwards it must rebuild bullion through pre-emption and bids while its coin credibility is low and its wallet is weak. On a metal-poor continent recoinage may NEVER start or finish. If so, H4 never releases hoards (Q3), and quality stays below 1 for good. This is a dead-mechanic and money-sink risk.
- R5 (credibility to 0.7 on completion) has no sourced analogue. I found no quantitative evidence on reputation recovery after restoration.

### Gaps
- No sourced cost or duration for the 1560–61 recoinage. I recall it was completed within about a year and showed a crown profit, but did not verify this, so it stays a gap.
- No time series of English money supply around 1696 was fetched.

## Q7. Credibility and sovereign interest rates (4c V1–V6, X1–X6)

### Takeaway
Splitting coin credibility from fiscal credit is well supported by Spain, which defaulted repeatedly while lending continued. The size and shape of the spread rule are unsourced. History suggests default costs fell on bankers as haircuts and on access to credit, not mainly on smoothly rising spreads.

### Cited Findings
- Philip II stopped payments four times yet kept borrowing. Lending was sustained by the Genoese bankers' coalition, which could impose lending moratoria ("cheat the cheater"). The 1596 default affected 5.4 million ducats of asientos (62% of annual revenue), was settled in 1597 with a "medio general", and bankers lost on average 20% of claims. — [Drelichman & Voth, Economic Journal (full text)](https://econ-papers.upf.edu/papers/1164.pdf)
- About 60% of Crown spending went to the military, and Philip II was at war every year of his reign. — [Drelichman & Voth](https://econ-papers.upf.edu/papers/1164.pdf)
- Juros (long-term debt) were never formally rescheduled, but juros secured on a failing tax stream (Granada silk after the 1568–71 revolt) traded 40–50% below par. — [Drelichman & Voth](https://econ-papers.upf.edu/papers/1164.pdf)
- A Genoese bank's failed deposit was converted into a perpetual rent at 8% interest (1567). — [Drelichman & Voth](https://econ-papers.upf.edu/papers/1164.pdf)
- Drelichman and Voth argue the defaults were liquidity crises and that lending was profitable. Álvarez-Nogal and Chamley dispute this for 1575, reading it as a political move against the Cortes. — [Drelichman & Voth CEPR DP8492](https://repec.cepr.org/repec/cpr/ceprdp/DP8492.pdf); [Álvarez-Nogal & Chamley](https://people.bu.edu/chamley/history/castilla/PaperII-150529.pdf) (search summary)
- Henry VIII's war spending (about £3.5 million) exceeded tax, land and debasement revenue together, and the gap was filled by foreign borrowing in the Low Countries. Debasement was one of three sources, not a replacement for borrowing. — [Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)

### Inferences (mine)
- V1 (two separate figures): SUPPORTED, as Spain shows defaults without debasing its main silver coin. Note that Spain did debase its copper vellón (Q2). History suggests a nation under pressure debases a subsidiary token coin first. The designs have one coin per nation.
- X6 and D1 (borrow first, debase only when credit is exhausted): partly contradicted. England borrowed and debased at the same time, and debasement was one of several revenue streams during a war (Munro). Requiring a debt ratio ≥ 0.9 (≥ 0.5 in an emergency) is a stricter sequence than history.
- V5 spread at 10 points × (1 − fiscal credit): no sourced comparison. The sourced cost of default is a 20% haircut, the 40–50% discount on juros secured on bad revenue, and episodes of credit cut-off. None of these is a modelled consequence: missed payments set fiscal score 0, which raises the spread, but there is no haircut and no moratorium. PLAUSIBLE SIMPLIFICATION.
- X1 (a 5% yearly chance of an emergency): history suggests war was nearly continuous for major monarchies (Philip II at war every year). Five per cent is mild, and with emergencies this rare, debasement may be a rarely seen (near-dead) mechanic unless the measurement shows otherwise. The 4c measurement report already counts emergencies and debasements per seed.

### Gaps
- Reinhart and Rogoff's default counts and Venetian or Dutch sovereign rate series were not fetched, so I have no sourced range for "normal" vs "distressed" sovereign rates to calibrate the 10-point spread.
- No sourced study linking debasement to higher sovereign borrowing costs was found.

## Q8. Spec numbers against sourced ranges, and the rules most likely to cause a deflationary trap, runaway inflation or a dead mechanic

### Takeaway
The biggest risks are deflation and dead mechanics, not runaway inflation. The k path is above any historical metal growth rate. Metal is concentrated on one continent. Treasure and the weekly hoarding rate both drain circulating money. Recoinage depends on bullion that the debasing nation, by construction, lacks.

### Cited Findings (comparison table; historical side sourced above)
- k = 3%/yr vs a 16th-century silver stock growth of about 1.1–1.3%/yr (derived from 3–3.5x per century, [Price revolution](https://en.wikipedia.org/wiki/Price_revolution)). The path is above history.
- Pre-emption 800‰ (a 20% levy) vs the quinto of 20%, later 10% and 3% ([Royal fifth](https://en.wikipedia.org/wiki/Royal_fifth)): matches the early-period rate.
- Normal mint charge: in the designs it is implicit (par minus cost) vs a historical 0.5–3%. Debasement seigniorage: 100% of the extra pieces in the designs vs 50–61% in England ([Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)). The designs are more generous to the state.
- Debasement step 100‰, floor 400‰ vs England's 83% cut in silver over 9 years ([Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)): milder.
- Price response: engine roughly proportional to money (less hoards) vs history 123% against a 492% "expected" ([Munro WP 417](https://www.economics.utoronto.ca/public/workingPapers/tecipa-417.pdf)).
- Bullion-famine deflation of about 35% over decades ([Munro L03B](https://www.economics.utoronto.ca/munro5/L03BMedievalMoney.pdf)) as a benchmark for a metal-starved continent.
- Default haircut of about 20% ([Drelichman & Voth](https://econ-papers.upf.edu/papers/1164.pdf)) vs no haircut mechanism in the designs.

### Inferences (mine), ranked
1. Deflationary trap, HIGH: on continents 2, 3 and 5 (2+2 new sites each, 4m G1), with prices tied to money and a falling money share caused by treasure (4m W2/W3) and hoards (4c H2). Watch for a decades-long price decline of 35% or more, which would be a bullion-famine analogue. Remedies already listed: more veins (G1). Others to consider: a yearly hoarding rate, a cap on or decay of treasure demand, and P3 bids at the market price when bullion is far below target.
2. Dead mechanic, k path, MEDIUM–HIGH: if metal never fills the room, K1–K4 never bind except on continent 1. Check how often room = 0.
3. Dead or never-finishing mechanic, recoinage, MEDIUM: R1 needs bullion, while D1a debases only without bullion and P3b blocks purchases in an emergency. Hoard release (H4) waits on quality = 1, so it inherits the same stall.
4. Overshoot, hoarding, MEDIUM: a weekly rate of 0.5 × (1 − quality) can hoard most idle money within a year. Debasement could then produce deflation rather than inflation, which contradicts Q2.
5. Dead mechanic, player mines, MEDIUM: a 20% (or higher when prices exceed par) pre-emption with no escape, plus right fees, may make precious-metal mines unprofitable for the player.
6. Rare mechanic, debasement, LOW–MEDIUM: a 5%/yr emergency chance and a strict debt-ratio gate. The measurement report will show the frequency.
7. Runaway inflation, LOW: fineness floor 400‰, one step a year, reminting capped by row share, and D5 freezes standard minting.

### Gaps
- All of the risk rankings are inferences from the rules plus the historical ranges. Only the planned 30-year measurement runs can confirm them.
