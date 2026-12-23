# Banking design (full reserve, national bank, private banks) checked against economic history and monetary economics

Scope: the 2026-12-13 banking design (sections cited as §x / rule ids). The design is a game spec, not a historical claim; the question is whether its rules have historical or theoretical backing and how they are likely to behave in simulation.

Main rules of the design, listed for reference:
- §6.1 F1-F3: full reserve. No bank creates money by lending; each custody account equals its holders' claims every turn; bank capital and customer accounts are kept apart.
- §5.1: the treasury and the national bank share one wallet. Custody deposits for collective actors carry no interest and sit outside the wallet. Policy loans may use only the wallet's excess over the state reserve target. Deposit interest is abolished.
- §6.2 D1-D5: demand deposits pay no interest and are never lent. NPCs hold none.
- §6.3 T1-T9: time deposits of 26/52/104 weeks. A loan may draw on a bucket only if the loan ends by the bucket's maturity minus M (grace plus auction length). Depositors bear losses pro rata (T4). Interest is whatever the loans earned, less the bank's margin (T5). No early withdrawal (T7). The advertised rate is the loan rate × average utilisation (T8).
- §6.4 L1-L7: private-bank loans are funded from eligible buckets first, then own capital. Margin credit comes from capital only (L3). Bill discounting moves to the private banks (L4). Each lender sets its own rate (L5).
- §6.5 I1-I3: banks invest their own capital in shares and bonds above a liquidity floor.
- §6.6 P1-P6: each private bank runs one public (mutual) fund. From then on, all new household buying of shares and bonds goes through the funds (P3), and the funds take up new share issues (P3b).
- §6.7 C1: private banks sell price cover from their own capital.
- §6.8-6.9 O1-O9, B1-B2: 10,000 small shares per bank; the player can gain control above 50% (O4). Dividends, bonus issues, consolidations and buy-backs. Below 10% of start capital (B1) a bank stops new business, and recapitalisation (B2) is paid for from households' idle money.
- §6.10 E1-E4: the bank run is removed. The credit crunch after a stock burst is kept (E2).
- §6.12 N1-N8: a postal bank with a monopoly of the postal network. Postage is paid per head and per facility, money orders are fully held, and it invests in its own state's bonds first (N6).
- §6.13 G1-G7: the trade bank guarantees bills with a 100% reserve of the face (G3). Bills with a face above a threshold must be guaranteed (G5).
- §5.2 start capital: private banks together get 10% of the continent's coin supply (`private_start_capital_permille` 100), about 500,000 per bank. The floor is 10% of start capital (`min_capital_permille` 100).
- §12: the historical cases the design cites are the Thurn und Taxis post, the British POSB of 1861, Japanese postal savings (1875), Austrian postal savings (1883/1887), the Bank of Amsterdam (1609, the 600-guilder bill rule) and London accepting houses (commission of about 1-5%).

Note: the spec states no numerical interest rates. Loan rates use "today's formula" (§6.4 L5), so rate comparisons below are against historical ranges only.

## Q1. Did the historical "full-reserve" public banks really hold full reserve, and where did it break? What does full-reserve theory predict when the coin stock is fixed?

### Takeaway
No major early public bank kept a strict 100% reserve for long. Amsterdam averaged about 82% metal cover. Venice's Banco del Giro was monetised state debt from the start. Hamburg and Genoa lent, mostly to their own city or republic. Each break came from lending to the sovereign or a privileged company in wartime, or from maturity mismatch. Modern full-reserve proposals (the Chicago Plan as modelled by Benes and Kumhof, and SFC models) all assume a government that can issue new money and lend it to banks. The design deliberately has neither: only minting creates coins, and the state's lending is capped by its surplus. The theory's "no credit crunch" results therefore do not carry over automatically.

### Cited Findings
**Bank of Amsterdam (1609)**
- The charter required bills of exchange over 600 guilders to be payable through the bank. It outlawed private cashiers and made deposits redeemable on demand, with withdrawal fees capped at 2.5% and averaging about 1.5%. This confirms the spec's §12 citation for F1 and G5. — [Roberds & Velde, Early Public Banks, FRB Atlanta WP 2014-09](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- "Chartered as a '100 percent reserves' institution, the bank quickly began lending": to the East India Company from 1615 and the city treasury from 1624. Its loans/assets ratio reached 60% in the 1620s, then fell below 20%. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- Metallic reserves averaged 82% of deposits over the bank's whole life (Dehing and 't Hart). Bank profits were quietly transferred to the city, "leaving the bank with little or no capital reserve." — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- In the 1683 receipt system, a negotiable receipt let the holder reclaim the deposited coin within six months for 1/4% (silver) or 1/2% (gold). The old right of withdrawal fell out of use and was abolished around 1685. Bank money became "quasi-fiat" and traded at an agio of about 4-5%. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf); [BIS WP 902](https://www.bis.org/publ/work902.pdf)
- Where it broke: in the Fourth Anglo-Dutch War (1780-84) the bank made large credits to the VOC, provincial governments and a municipal loan facility. Metal was withdrawn and the agio could not be held. A unilateral 9% depreciation in 1790 pushed the agio below zero and forced a recapitalisation in 1791, followed by near-total collapse in 1795. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- By 1784 the bank's accommodative policies had made it "policy insolvent", and the VOC was in no position to repay. — [Quinn & Roberds, Death of a Reserve Currency](https://allucgroup.ucdavis.edu/uploads/5/6/8/7/56877229/deathofareservecurrency.pdf)
- The Amsterdam bank offered no Lombard window. Collateral credit was left to a separate Lending Bank (Bank van Leening). — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- The outlying Dutch exchange banks held less cash: Middelburg's lifetime cash ratio was 54%, against 82% for Amsterdam. Illiquid loans forced long shutdowns at Middelburg and Rotterdam after the French invasion of 1672. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

**Bank of Hamburg (1619-1875)**
- It was split into an exchange bank and a lending bank (Lehnbank). Loans were limited to 75% of collateral value, but the bulk of lending went to the municipal treasury to smooth tax revenue. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- "Expansive lending and heavy cash demands" closed it from May 1672 to June 1673. Collateral was then restricted to gold, silver and copper (1710/1719). It closed again from 1755 to 1761, reopening only after loans were called in. After a renewed loosening of lending it suspended withdrawals from 1766 to 1768. A 1770 reform put deposits on a silver-bullion basis (buy at 27.625, sell at 27.75 marks per mark fine). After that it thrived until unification. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

**Venice, Banco del Giro (1619-1797/1800)**
- It was "not intended as a deposit bank, but rather a way to make a government debt easily transferable". The Senate authorised 500,000 ducats of balances to pay creditors and repaid them by monthly transfers from the Mint. "the backing was not 100%". — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- Officials learned that balances should not exceed 800,000 ducats. In wartime and plague balances rose to 2.6m ducats (June 1630) and the agio collapsed. The cure soaked up balances by offering 7% Mint deposits and 14% life annuities. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

**Genoa, Casa/Banco di San Giorgio**
- The Casa was formed in 1404 to consolidate the public debt. Its reopened bank (1530) did not allow overdrafts except, with the Protectors' authorisation, for the Republic, its magistrates or charities. The only loans were short-term and to the City. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- In 1746, under Austrian occupation and a war indemnity, the State "begged" San Giorgio for a loan. Payments were suspended and the agio fell to −16.7% in 1750. 13.3m lire of accounts were converted into redeemable bonds in 1751 and redeemed by 1777. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

**Stockholm (Palmstruch's bank)**
- Exchange-bank deposits bore no interest. Lending-bank deposits paid 4-5% and were renewable every six months, funding loans of indefinite maturity at 6-8% on land collateral. "The maturity mismatch inherent in these arrangements left the bank open to liquidity and credit risks." It was disrupted in 1664. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

**General lesson**
- Public banks were "subject to runs, lengthy suspensions, and occasional outright liquidation": Genoa 1444, Barcelona 1468, Nuremberg 1635, Venice 1638, Stockholm 1664, Hamburg 1672. Many failed for lack of merchant support, whatever their legal mandates. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

**Full-reserve theory**
- Chicago Plan as modelled: banks fund credit with "a combination of equity and loans from the government treasury" and no private debt instruments. A money growth rule controls the money supply. The authors find output gains approaching 10% and zero steady-state inflation without problems. Under the plan "banks would become ... pure intermediaries that depend on obtaining outside funding before being able to lend." — [Benes & Kumhof, IMF WP/12/202](https://imf.org/external/pubs/ft/wp/2012/wp12202.PDF)
- Benes and Kumhof list two private alternatives to treasury loans. One is debt-funded investment trusts; they warn these risk becoming near-monies. The other is equity-funded investment trusts, whose savers bear the losses. Neither is in their formal model. — [Benes & Kumhof](https://imf.org/external/pubs/ft/wp/2012/wp12202.PDF)
- An SFC model of full-reserve banking finds that claims of a credit crunch or volatile interest rates "are found to be baseless". In steady state it can accommodate zero growth with full employment and zero inflation. — [Lainà, Levy WP 851](https://www.levyinstitute.org/publications/money-creation-under-full-reserve-banking-a-stock-flow-consistent-model/)
- Contrary view: full reserve has an "inherent deflationary bias", gives "little consideration for the financing needs" of the economy, and "would soon be undermined by the development of alternative near-moneys". — [Fontana & Sawyer, Cambridge J. Econ. 2016](https://ideas.repec.org/a/oup/cambje/v40y2016i5p1333-1350..html). Rebutted by Dyson, Hodgson and van Lerven in [CJE 2016](https://ideas.repec.org/a/oup/cambje/v40y2016i5p1351-1361..html).

### Inferences
- **F1-F3 and E1 (full reserve, no runs): plausible simplification.** History supports the goal: every failure above traces to lending deposit money to the sovereign or the VOC, or to maturity mismatch (Stockholm). History does not support the claim that a public bank actually held 100%. The design is stricter than any real early bank. That is legitimate for a game, but the spec's §12 line "Bank of Amsterdam: a full-reserve exchange bank" should be qualified as "chartered as full reserve; 82% average cover in practice."
- **§5.1, custody outside the wallet and policy loans only from surplus: supported by the failure record.** It closes exactly the channel that broke Amsterdam, Hamburg, Genoa and Venice: state or war borrowing from depositors' money. Expected behaviour: no bank crises from state finance. The price is that the state loses the emergency borrowing source that real republics used in war; it must rely on bonds (and on 4b minting).
- **Chicago Plan analogy: partly contradicted.** In Benes and Kumhof, credit is funded largely by treasury credit, and the money stock grows by a policy rule. The design has a fixed or slowly minted coin stock and no treasury-credit window beyond `state_excess`. The design's T4 time deposit (depositors bear losses pro rata, no guaranteed principal) is closest to the equity-funded investment trust. That variant is the one Benes and Kumhof chose not to model, and it gives the least lending.
- **Expected simulation behaviour:** credit supply = bank capital + maturity-eligible term money + funds. That is roughly bounded by voluntary saving out of a near-fixed coin stock. If real output grows faster than minting, prices must fall (Fontana and Sawyer's deflationary bias). Lainà's no-crunch result depends on a monetary authority that can add money, which the design only provides through minting (4b).

### Gaps
- The Hamburg Lehnbank's loan rates and the Giro's operating costs were not found.
- No study was found that models full reserve with a commodity (fixed) money stock rather than fiat. This is the design's actual case.

## Q2. Full reserve plus maturity-matched time deposits: what credit shortage or deflation to expect, and how did real economies cope?

### Takeaway
Late-medieval and early-modern Europe had a chronic shortage of circulating medium. The main adaptation was credit that economised on coin: bills of exchange circulating by endorsement, ledger transfers between merchants, and short bills rolled over. Banks that funded long loans with short deposits (Stockholm) failed. Banks that kept deposits and lending in separate entities (Amsterdam with its separate Lending Bank, Hamburg's split) lasted longer. The design keeps the separation but also closes the elastic credit channel: G3 requires 100% reserve on guaranteed bills, and G5 forces large bills to be guaranteed. Expect credit to be scarcer than history and some mechanics to sit idle.

### Cited Findings
- Kohn describes a "chronic shortage of circulating medium" through the medieval and early-modern period, from bullion supply problems and poor monetary policy. — [Kohn 1999](https://Www.Gwern.net/doc/economics/1999-kohn.pdf)
- Bills of exchange cut the transport cost of specie, got around export bans, and let many more transactions run on the same specie. They carried hidden interest through the exchange rate, which sidestepped usury rules. — [Munro, The Bill of Exchange](https://www.economics.utoronto.ca/wwwfiles/archives/munro5/THE%20BILL%20OF%20EXCHANGE.pdf); [Kohn 1999](https://Www.Gwern.net/doc/economics/1999-kohn.pdf)
- Revisionist view: for English Baltic and Levant merchants, bills mainly authorised reassignment of debts inside merchant ledgers. The role of specie has been overstated. — [Gagie, EHS 2026 paper](https://ehs.org.uk/wp-content/uploads/gravity_forms/81-6d02190d1772a958e3a611aef29300f0/2026/01/NR2A-Gagie.pdf)
- The Great Bullion Famine (worst 1457-64): one school (Day, Nightingale, Spufford, Miskimin) holds that silver shortage caused deflation and "a withdrawal of credit at all levels", with hoarding as a rational hedge. Others call this "extremely controversial" and point to demographic causes instead. — [Wikipedia, Great Bullion Famine](https://en.wikipedia.org/wiki/Great_Bullion_Famine); [Munro lecture notes](https://www.economics.utoronto.ca/munro5/L03BMedievalMoney.pdf)
- Holland funded its debt heavily with bills of up to 12 months that were rolled over. By 1635 roll-over was so routine that receivers lost the fee for it, and redemptions were small (56,000-148,000 guilders a year in 1621-23). — [Gelderblom & Jonker, JEH 2011](https://people.bu.edu/chamley/HSFref/GelderblomJonkerJEH11.pdf)
- Under strain, short-term debt was the weak point: in 1653 billholders giving notice "squeezed several receivers". — [Gelderblom & Jonker 2011](https://people.bu.edu/chamley/HSFref/GelderblomJonkerJEH11.pdf)
- Stockholm's six-month deposits funding indefinite-maturity land loans produced the 1664 failure. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

### Inferences
- **T1/T3 maturity matching: plausible simplification, and conservative.** Stockholm shows that mismatch is fatal. But no historical bank matched maturities bucket by bucket. They relied instead on roll-over (Holland's bills, Stockholm's six-month renewals) and on separate collateral lenders.
- **Expected T3 behaviour.** A bucket of term W is created at week t and matures at t+W. A loan of length Lₗ starting at week s is eligible only if s + Lₗ ≤ t + W − M. Every bucket therefore spends roughly its last Lₗ + M weeks unable to fund anything new. If M (grace plus auction) is near 8-12 weeks, a 26-week bucket can fund at most about 14-18-week loans, and only early in its life. Average utilisation will be well under 1, so T8's advertised rate (loan rate × utilisation) will be low, especially for 26-week money. Likely outcomes: 26-week deposits are a near-dead product, and most term lending comes from 104-week buckets. Repaid coins (T3a) mostly sit idle. This is our arithmetic, not a sourced finding; the actual size depends on loan terms in the existing code.
- **L3 margin credit funded only by bank capital.** Margin debt competes for capital with own-funded loans, price cover (C1) and guarantee reserves (G3). Once margin credit is used, capital will be the binding constraint on all four.
- **Deflation.** Historically, coin scarcity was offset by credit instruments circulating as near-money: endorsed bills, bank money at an agio, ledger transfers. The design allows unguaranteed small bills "as today" but requires a 100% reserve for guaranteed large ones. So the main historical elastic channel exists only for small bills. If the economy grows faster than the mint, expect a falling price level and rising real debt burdens. Fontana and Sawyer's deflationary-bias prediction would then show up in the game. Whether bills circulate by endorsement in the engine (and so act as near-money) is not stated in the spec; it should be checked.
- **Coping mechanisms the design lacks or limits.** Missing or limited are roll-over of short debt, Lombard collateral lending at fractional loan-to-value by a separate lender (Hamburg 75%), and acceptance credit leveraged on capital. Trade credit between merchants is not mentioned in the spec.

### Gaps
- No quantitative study of credit volume per unit of specie for early-modern economies was found.
- Whether the engine's bills circulate by endorsement could not be checked (outside scope: code not read).

## Q3. Are the products historically consistent with each other? Which are anachronistic, and does it matter?

### Takeaway
Most elements existed together by the late 17th to 18th century in Holland, Hamburg and London: exchange banks, collateral lenders, public annuities, joint-stock shares, and the acceptance of bills. Postal savings banks (1861 onward) are clearly 19th-century. A merchant-ruled "postal monopoly" did exist earlier (Thurn und Taxis), but it was not a bank. Mutual funds for households are late 18th to 19th century. In a fantasy setting this is a period blend, not an error. Its main cost is that the historical cases cannot be used to calibrate how the blend behaves.

### Cited Findings
- Holland's public debt instruments by 1600-1713 were redeemable annuities (losrenten), life annuities (lijfrenten), bearer bills, wealth-levy forced loans and, by 1711-13, lottery loans. — [Gelderblom & Jonker 2011](https://people.bu.edu/chamley/HSFref/GelderblomJonkerJEH11.pdf)
- A VOC-era capital market existed by 1609, strong enough "to dictate terms for new public debt issues". — [Gelderblom & Jonker, "Completing a financial revolution"](https://www.cambridge.org/core/journals/journal-of-economic-history/article/abs/completing-a-financial-revolution-the-finance-of-the-dutch-east-india-trade-and-the-rise-of-the-amsterdam-capital-market-15951612/452246ECA55A3BC0018327431BAB30EF)
- An acceptor's commission "can vary widely and depends primarily upon the acceptor's assessment of the credit standing of the party responsible". The cost of bill finance = acceptance commission + discount rate. — [Bank of England QB 1961, "Commercial bills"](https://www.bankofengland.co.uk/-/media/boe/files/quarterly-bulletin/1961/commercial-bills)
- Accepting houses specialised in accepting and guaranteeing bills. Bills they had accepted were eligible for rediscount at the Bank of England. — [Wikipedia, Accepting house](https://en.wikipedia.org/wiki/Accepting_house). (The "1-5%" commission figure the spec cites is not on that page; not verified.)
- Early public banks were often run by or for the state (Venice from the Mint, Genoa by the creditors' consortium), and the Bank of England was privately owned. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- The Hamburg exchange bank's deposits paid no interest, and Naples-type irregular deposits "could not pay interest". Both support D1. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

### Inferences
- **D1 / §5.1 (no interest on demand or custody deposits): supported.** Exchange-bank money paid no interest. Its users paid fees and accepted an agio because the money settled bills safely.
- **N1-N8, postal bank: anachronistic but internally plausible.** The 1861 POSB, Japan 1875 and Austria 1883 dates are the spec's own. Here they were not independently re-verified, but the 19th-century date is widely known. Post-office savings historically paid interest by investing in state debt, which matches N6. A postal monopoly as a capital source has no historical precedent as a *bank*; Thurn und Taxis ran a post, not a bank.
- **N3 postage as income per head and per facility: in effect a head tax paid to a half-state bank.** Expect the postal bank's capital to grow steadily and without economic cause. Its buy-back is barred (O9), so the surplus must go to dividends (half to the treasury) or to investment (state bonds first). The result is a growing captive buyer of state bonds; this is inference.
- **P1-P3, public funds as the sole channel for households' new security buying: anachronistic and strong.** There is a terminology hazard. In 18th-19th-century English, "the public funds" meant government debt, not mutual funds; this is inference from general usage, not sourced here. P3 removes direct household buying, so the funds become the residual buyer of every paid issue (P3b). In a stress week with fund redemptions (P4), that leaves issues unfilled. See Q5.
- **G1-G7, guarantees: concept supported** (acceptance houses, commission varying with standing, BoE QB). **The 100% reserve in G3 is contradicted by practice.** Acceptance was a leveraged business on the acceptor's reputation and capital; the BoE QB describes no full-face reserve. The design's 100% reserve is a game choice consistent with its anti-goal, but it is unhistorical.
- **Does it matter in fantasy? For flavour, no.** For calibration, it does: historical numbers come from regimes with fractional cover. They overstate how much credit the design's rules can produce.

### Gaps
- The London acceptance commission range (spec: 1-5%) was not verified. Search found only qualitative descriptions.
- The Thurn und Taxis revenue and postal-savings interest rates were not checked. The spec itself notes there are no revenue figures.
- The first investment trust or mutual fund date (commonly given as Amsterdam 1774) was not verified in this session.

## Q4. Parameter ranges with sources, compared with the spec

### Takeaway
Sourced rates: early-modern state debt ran from 12% for fledgling or war-stressed borrowers down to 3-4% for mature Holland. Private merchant loans fell to 2.5-4% in 17th-century Amsterdam. Land-backed bank loans were 6-8% (Stockholm), and life annuities 11-14%. The spec states no rates and uses "today's formula", so these give sanity bounds. Its 10% capital floor sits between UK and Swiss historical capital ratios. Its 26-104-week terms are longer than typical early-modern deposit or bill terms (6-12 months, rolled over).

### Cited Findings
**Holland public debt**
- Issuing rates were 12% (1590), 8.3% (1597), 6.25% (from 1608), 5% (planned 1640) and 4% (1655). Annuities priced at 75% in 1712 gave a 3% yield. Wartime free loans needed 5-6% in 1673-78. Twenty-year bills of 1710-11 carried 9% (4% interest plus 5% amortisation). — [Gelderblom & Jonker 2011](https://people.bu.edu/chamley/HSFref/GelderblomJonkerJEH11.pdf)
- Life annuities paid 14.3% (c.1603) and 11.1% (1620). — [Gelderblom & Jonker 2011](https://people.bu.edu/chamley/HSFref/GelderblomJonkerJEH11.pdf)
- Holland's debt rose to 125.5m guilders by 1648 and 300m by 1713. Interest took 60% of revenue in 1648. — [Gelderblom & Jonker 2011](https://people.bu.edu/chamley/HSFref/GelderblomJonkerJEH11.pdf)

**Private and commercial rates**
- Amsterdam private rates were 4.5% by 1655 and under 4% by 1660. Orphan trustees lent at 3.5-4%, and leading merchants borrowed at 3-3.5%. VOC bonds fell from 4% to 3.5% (1662-65). Loans on VOC-share collateral fell from 3.5% (1677) to 2.5% (1683). Wealthy merchants' returns may have been about 12.5% around 1600. — [Gelderblom & Jonker 2011](https://people.bu.edu/chamley/HSFref/GelderblomJonkerJEH11.pdf)
- Stockholm: loans at 6-8% on land, lending-bank deposits at 4-5%, six-month roll-over. Venice in 1630 offered 7% Mint deposits and 14% life annuities. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- City-states borrowed long-term earlier and more cheaply than territorial monarchies. Loans to monarchs such as Edward III were short and dear. — [Stasavage, Int. Organization 2007](https://cambridge.org/core/journals/international-organization/article/cities-constitutions-and-sovereign-borrowing-in-europe-12741785/8A4544CEA6BED5452451CC0FD0B11041)

**Fees**
- Amsterdam withdrawal fees were capped at 2.5% and averaged about 1.5%. Receipt (repo-like) fees were 1/4% for silver and 1/2% for gold per six months. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)
- Holland charged a 3.3% duty on transferring annuities, plus withholding taxes on interest of 0.5-2%. — [Gelderblom & Jonker 2011](https://people.bu.edu/chamley/HSFref/GelderblomJonkerJEH11.pdf)

**Loan-to-value**
- The Hamburg Lehnbank lent at most 75% of collateral value. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

**Bank equity ratios**
- US banks held about 40% equity in 1850 and 7% in 2000. In 1918 the ratio was 9.3% in Germany, 13.1% in Switzerland, 5.5% in the UK and 13.3% in the US. Swiss big banks targeted about 25% around 1900, while British joint-stock banks hovered around 10%. — [Cambridge, "Capital ratios in the long run"](https://resolve.cambridge.org/core/services/aop-cambridge-core/content/view/2534839397B584E9B23324774BC135F5/9781009276894c2_18-40.pdf/capital-ratios-in-the-long-run.pdf)
- The Bank of Amsterdam itself ran with "little or no capital reserve" because its profits went to the city. — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf)

### Inferences
- **Equity ratio in the design.** Customer accounts are pass-through: term buckets bear their own losses and demand money is never lent. So a bank's "leverage" is effectively 1:1 on own-funded assets, like a 100%-equity bank. That is far more conservative than any 19th-century bank (5-40%). The B1 floor of 10% of *start* capital is a capital-loss trigger, not a capital ratio; it is roughly comparable to the British joint-stock norm.
- **Rates.** If the engine's formula produces rates far outside about 3-9% for secured commercial or state lending in peacetime, it is outside historical bounds. Wartime or stressed rates of 12-14% are historical, as are life-annuity-like yields of 11-14%.
- **Deposit fee.** The spec charges no deposit fee and pays no interest. History charged fees of about 1-2.5% on withdrawal (Amsterdam), or about 0.5-1% a year via receipts. A small fee would be historically supported and would give the bank income without lending.
- **Term lengths.** Historical deposit and bill terms were 6-12 months with roll-over. The 104-week bucket is longer than typical, but annuities were perpetual or redeemable, so long saving did exist; it went into state annuities rather than bank deposits.
- **Default rates: no evidence found.**

### Gaps
- Default or loss rates on early-modern commercial loans and bills were not found.
- Homer and Sylla's tables were not accessed directly. The Dutch figures come from Gelderblom and Jonker instead.
- The spec's numeric loan-rate formula is not in the document, so no direct comparison was possible.

## Q5. Which rules most likely cause instability or a dead mechanic?

### Takeaway
The main risks are idle capacity and procyclicality, not runs. Maturity matching idles term money. The 100% guarantee reserve, margin credit, price cover and own lending all compete for one pool of bank capital. Recapitalisation and fund-financed share issues both rely on households' idle money, which is scarcest in a crisis. The postal bank accumulates capital from a per-head levy. Several of these are model inferences; history mainly shows which failure modes the design successfully removes.

### Cited Findings
- Historical breaks came from lending to the sovereign or the VOC in war (Amsterdam 1780-95, Genoa 1746, Hamburg 1672, Venice 1630) and from maturity mismatch (Stockholm 1664). — [Roberds & Velde 2014](https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2014-09.pdf); [Quinn & Roberds](https://allucgroup.ucdavis.edu/uploads/5/6/8/7/56877229/deathofareservecurrency.pdf)
- Full reserve may be "undermined by the development of alternative near-moneys" and has a deflationary bias. — [Fontana & Sawyer 2016](https://ideas.repec.org/a/oup/cambje/v40y2016i5p1333-1350..html)
- Debt-funded intermediaries under full reserve risk becoming near-monies. Equity-funded ones avoid this. — [Benes & Kumhof](https://imf.org/external/pubs/ft/wp/2012/wp12202.PDF)
- In crises, Holland's securities traded at 30-85% of par in 1672 and bills found no buyers. Public securities markets dry up exactly when issuers need them. — [Gelderblom & Jonker 2011](https://people.bu.edu/chamley/HSFref/GelderblomJonkerJEH11.pdf)

### Inferences (all ours, for testing in the 30-year runs)
1. **T3/T8, short-term deposits: likely dead mechanic.** 26-week buckets can rarely fund anything after M is subtracted, and utilisation falls through each bucket's life. Advertised rates will be low, so the bank earns little margin. Test: measure the utilisation of each term bucket. Possible mitigations, for the user to judge: allow roll-over into a new bucket, or let the safety margin be covered by bank capital instead of the bucket.
2. **G3 + G5 + L3 + C1, capital lock-up and a trade-credit choke.** The trade bank must reserve the full face of every guaranteed bill, and large bills *must* be guaranteed. Once its capital is committed, no large bills can be issued at all. That is a hard ceiling on large-scale trade credit equal to one bank's free capital per nation. Historical acceptance houses were leveraged, so the design is far tighter than reality. Watch for G5 refusals clustering after any loss, since a loss cuts capital, which cuts guarantees, which cuts trade, which causes more losses. This is a procyclical loop.
3. **B2 and P3b/K4a, recapitalisation and issues depend on households' idle money.** In a downturn idle money is low, so recapitalisations fill only partly and the bank stays below B1, unable to lend. That is a self-perpetuating credit freeze, like the Hamburg closures that lasted years (1755-61). P4 fund redemptions sell holdings exactly when funds are also asked to absorb issues.
4. **E2 credit crunch on top of full reserve.** The crunch stops new lending at all lenders, so in a crunch the only credit left is none. Combined with item 3, recovery may be slow.
5. **Deflation drift.** With a fixed coin stock, growth in real activity forces the price level down. Debt contracted in nominal coins becomes heavier, so seizures and auctions (K9) rise. Fontana and Sawyer's deflationary bias appears here; the Lainà SFC no-crunch result does not apply, because there is no money-issuing authority outside 4b minting.
6. **Near-money re-emergence.** If unguaranteed small bills can circulate, they become the system's elastic money. This is historically realistic (bills as the "invisible currency"), but it reopens the credit channel F1 is meant to close. Decide deliberately whether that is wanted.
7. **N3, postal bank as a capital sink.** Per-head postage accumulates capital that N6 steers into state bonds. That is a structural, automatic financing of the state, the very link history shows to be dangerous. Here it is equity-funded, so it is not run-prone, but it does mean the state has a captive bond buyer.
8. **Duopoly tie-breaks.** Ties go to the lower-numbered bank (T8, L5, C1, D4 default). In a symmetric start, ties are common, so bank 1 may systematically win. Watch for one bank dominating.
9. **What history says the design does well:** separating custody from the state wallet, banning lending of demand money, and passing term-deposit losses to depositors rather than promising principal. These remove the three historical failure channels: sovereign borrowing, maturity mismatch and promised convertibility.

### Gaps
- The quantitative size of items 1-8 depends on engine parameters not in the spec (M, loan terms, loan-rate formula, postage amounts). These can only be settled by the spec's planned 30-year measurement (§8).
