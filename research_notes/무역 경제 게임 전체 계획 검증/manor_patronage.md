# Manor (lord's dominion) and patronage (standing, privileges): historical support and player incentives

Scope: the design of 2026-12-15 (spec sections 1-4, 5.5, 5.6, 5.7, 6, 8, 10, 11; draft Tasks 7-9). Rule IDs (M1-M10, P1-P8, U-numbers, F-checks) are the spec's.
Method: 17 web searches (search-result summaries only; no full papers fetched, so all figures below are as the search tools reported them from the pages listed). Figures marked "snippet" were not read in context and should be confirmed before use.
Verdict scale: supported / plausible simplification / contradicted / no evidence found.

## 0. The rules under test (as written)

| ID | Rule | Number |
|---|---|---|
| M2/U12 | Every industrial facility at a node is under the dominion of its house and the lords above it up to the crown; without an edict dominion = tax right (existing income-tax shares) | - |
| M3 | A house can operate facilities; costs and sales go through the purse of the house seated at that node; pays tax like anyone | - |
| M4/U9 | At start, the village lord operates round(bound share x primary facilities), at least 1; villages start 20% free (80% bound) | so about 80% of village primary facilities are lord-run at start (e.g. 2 of 3) |
| M5/U10/U11 | Bound people work only at the lord's facilities (and corvée-grant holders), for `corvee_wage_permille` 250 of the weekly wage; jobs beyond bound people are paid in full; unpaid corvée wages become arrears paid first from next sales | 25% of wage |
| M7 | A bound household's cash = corvée wage + plot-surplus sales; owes labour only | - |
| M8/U17 | House sells harvest by purse and temperament: pressed (purse < 8 weeks of outgoings) sells all; else Calculating 50% (holds while last year's later price, less rent and spoilage, beats today), Customary 30%, Open-handed 20% (sells all) | 8 weeks; 500/300/200 permille |
| M9 | Half of village wages leaving for towns (DEC-077) applies to full wages, not corvée wage | - |
| D6 (Task 7) | Seasonal facilities keep a dividend buffer of at least 52 weeks | 52 weeks |
| P1 | Standing 0-1000 per (house, party); NPC parties earn it the same way | - |
| P2 | Yearly gain = tax/100 + jobs/10 (average jobs over the year) + 20 per request met; then standing = (standing + gain) x 0.9; steady state 9G | thresholds need G = 34-67 |
| P2/Task 8 | Tax paid at a node counts in full for EVERY house of that node's tax shares (village lord, city holder, crown) | - |
| P3 | Donation: +1 per 50 coins, any time. Investment: loan to house, 5 years, half the bank rate, +1 per 200 coins per year while it stands, cap = one year of house income (Task 8: last year's tax receipts); unpaid accrues. Sponsorship: yearly pledge = 3 x the typical-year saving, holds a corvée grant / tax relief / guild favour without the threshold; crown kinds not sponsorable | 50; 200; 5 y; 3x |
| P4 | Grant for one year when the 52-week average standing is at the threshold; renews while it holds; per-house quotas, highest first | - |
| P5 | Corvée grant (village lord, 400, 1/house, up to 20 jobs at corvée wage); Tax relief (village/city lord, 300, 2/house, grantor's own share halved); Guild favour (city lord, 300, 3/house, fees and warehouse rent -30%, warehouse share up to 40%); Royal favour (crown, 500, 2/house, national licences half price, first in line for mining rights); Trade priority (crown, 600, 1/house, international licences half price, loaded first when border carriage is short) | see table |
| P7 | Events moving standing only in scenario mode | - |
| F15 (sec. 10) | Holding a privilege needs 3,333-6,667 coins of tax, 333-667 jobs, or 1,667-3,333 coins of gifts a year | - |

---

## 1. Lords' shares of peasant output (demesne, rent, tithe, banalities, labour) vs M4, M5, M7, U11

### Takeaway
The spec's manor is far more "demesne-heavy" than the best-documented case (England c.1300), where the seigniorial sector was always smaller than the peasant sector and lords took roughly 14-18% of national/rural income; labour services were a small share of tenant labour in England but rose to about 3 days a week in East-Central Europe's "second serfdom". A lord running ~80% of a village's primary production with bound workers at 25% of a wage is a strong stylisation, closer to 17th-18th-century Bohemian/Polish robot estates than to the medieval West.

### Cited Findings
- Seigniorial income was about 14% of English national income and 18% of rural income c.1300 (Campbell, Past & Present 2005, Table 3, as reproduced by Munro) — [Munro, EngLordsPeasants.pdf](https://www.economics.utoronto.ca/munro5/EngLordsPeasants.pdf) (snippet)
- "The non-seigniorial sector was always larger than the demesne sector", with the balance shifting over time — [Campbell, Oxford ORA working paper](https://ora.ox.ac.uk/objects/uuid:7492273c-857d-45b4-9702-3716fca15418/files/rj9602229v) (snippet); see also [Campbell, English Seigniorial Agriculture 1250-1450, Cambridge](https://www.cambridge.org/core/books/english-seigniorial-agriculture-12501450/scale-and-composition-of-the-seigniorial-sector/96577499B05092499ED64E7F05790FE6)
- Crops were 84% of gross demesne output c.1300 in ten counties around London; arable was ~60% of demesne land-use by value nationally — [Campbell ch. 5, Cambridge](https://www.cambridge.org/core/product/identifier/CBO9780511522215A028/type/BOOK_PART)
- On one bishop's estates villeins paid 29-33% of net output to the lord; on other estates the load was much lighter — [Cambridge excerpt 9780521304122](https://assets.cambridge.org/97805213/04122/excerpt/9780521304122_excerpt.pdf) (snippet)
- Labour services may have covered as little as 8% of demesne labour; on Ramsey Abbey manors only some 10% of tenants' labour resources were owed to demesne services — [same Cambridge excerpt](https://assets.cambridge.org/97805213/04122/excerpt/9780521304122_excerpt.pdf) (snippet)
- Tithe: conventionally one-tenth of the harvest to the church (general-audience source) — [World History Encyclopedia, Serf](https://www.worldhistory.org/Serf)
- Kosminsky estimated about 60% of peasants unfree in 1279 (six counties); Campbell argues free tenants may have been as numerous as servile ones — [Project MUSE review](https://muse.jhu.edu/article/231509/summary); Kosminsky 1950 — [EconPapers](https://econpapers.repec.org/RePEc:bla:ehsrev:v:3:y:1950:i:1:p:16-44)
- Mill banality (multure) was a share of grain taken at the lord's mill, ranging from about 1/12 to 1/30 (Yorkshire 1368: one-twentieth) — [UK Flour Millers](https://ukflourmillers.org/items/a-new-economy); [Yorkshire Dictionary, multure](https://yorkshiredictionary.york.ac.uk/words/multure); few recorded violations in England suggest coercion was weaker than presumed; around Lyon compulsory milling had largely gone by the 14th c. — [Cambridge article on seigneurial monopolies](https://www.cambridge.org/core/product/662B8BD90DE96B3502F7DF1EBB19F64F/core-reader) (snippets)
- Bohemia: corvée reached 2-3 days a week in places in the later 16th c., common only after 1620; fixed at 3 days a week per holding in 1680 — [Encyclopedia.com, Serfdom in East Central Europe](https://encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/serfdom-east-central-europe)
- Poland: 1-2 man-days a week common in the 16th c.; in the 18th c. almost all peasant time could be demanded (extreme: 8 man-days a week per holding) — [Wikipedia, Serfdom in Poland](https://wikipedia.com/wiki/Serfdom_in_Poland) (general source); Kamiński argues the "demesne-and-robot dominated" picture needs revision — [Slavic Review, Neoserfdom in Poland-Lithuania](https://resolve.cambridge.org/core/journals/slavic-review/article/neoserfdom-in-polandlithuania/42CA0565509396A1E9E80E64061F8DA5)
- Quantitative Bohemian evidence: Klein and Ogilvie, 11,000+ serf villages in 1757, measuring labour coercion — [Kent discussion paper](https://www.kent.ac.uk/economics/repec/1717.pdf)

### Inferences
- M4 (lord operates bound share x primary facilities, ~80% at start): **contradicted** for the medieval West (demesne sector smaller than peasant sector; lords' take ~14-18% of income), **plausible simplification** for early-modern East-Central European Gutsherrschaft. The spec should say which model it stylises. In history, bound people mainly farmed their own holdings and paid labour as a rent on land; in the spec they are effectively full-time workers on the lord's facilities. M7 gives them plot-surplus sales, which partly restores the holding, but the lord's share of village primary output is still ~80% at start.
- M5 (25% of wage): read as a burden, bound workers forgo 75% of the wage they would earn for the same work. That is above the heaviest English estate figure found (29-33% of net output) and comparable to 3 robot days out of a 4-6-day work week. **Plausible simplification** only for heavy East-European serfdom; heavy for an era-1 Western-style manor. Whether households survive is exactly F14, which has not been run (sec. 10).
- U11 "labour only, no cash dues, no share of plot": historically burdens were mixed (cash rent, labour, kind, tithe, mill, entry fines, heriot). Dropping tithe and banalities is a **plausible simplification**, but it means the lord's only take is the corvée discount; the size of that discount carries the whole burden, so 250 permille is load-bearing.
- Banalities (mill/oven monopolies) are absent from the spec. They are a well-documented, cheap-to-model lord's right (a fixed 1/12-1/30 cut of grinding). No evidence says they must be included; flagged only as an option if processing (U2) needs a lord's stake.

### Gaps
- No clean single estimate of total extraction (rent + labour + tithe + dues) as a share of peasant output by region/period was found; the Kosminsky demesne share of arable was not confirmed.
- Whether corvée was paid at all: no source found on food/allowances at boon works; the spec's "corvée wage" has no direct historical analogue found.

---

## 2. Lords' spending, debt and revenue; defaults on merchants and financiers (vs M3, M5 arrears, M8 pressed selling, P3 loans)

### Takeaway
Princes borrowed heavily from merchant bankers and repeatedly stopped payment, but the best quantitative study (Drelichman and Voth on Philip II) finds defaults were liquidity crises, quickly renegotiated with modest haircuts, and lending was profitable overall. The famous Bardi/Peruzzi collapse is now disputed as a pure royal-default story. Lenders were often repaid in privileges (wool licences, mining rights, revenue grants) rather than cash, which matches the spec's link between loans and standing/privileges.

### Cited Findings
- Philip II suspended payments four times; debts reached about 60% of GDP; payment stops were liquidity crunches, not insolvency; restructurings were quick with relatively modest haircuts; losses in defaults were more than compensated by profits in normal times — [Drelichman and Voth working paper](https://eml.berkeley.edu/~webfac/cromer/e211_f08/mauricio.pdf); [CEPR DP8492](https://repec.cepr.org/repec/cpr/ceprdp/DP8492.pdf); book *Lending to the Borrower from Hell* (Princeton 2014) — [De Gruyter](https://www.degruyterbrill.com/document/doi/10.1515/9781400848430/html)
- Genoese bankers supplied about two-thirds of short-term lending; syndicate cohesion let them cut off the king (in 1575 they stopped all transfers); many contracts were contingent on events such as silver-fleet arrivals — same sources
- Bardi and Peruzzi: traditionally ruined by Edward III's default in the 1340s (popular figures ~900,000 and ~600,000 florins); Hunt argues Edward never formally repudiated, the Peruzzi never had that much capital to lend, and some loans were repaid with cash or wool grants — [Hunt, JEH, "A New Look at the Dealings of the Bardi and Peruzzi with Edward III"](https://www.cambridge.org/core/journals/journal-of-economic-history/article/new-look-at-the-dealings-of-the-bardi-and-peruzzi-with-edward-iii/2AD04842FACDAE9D0A660EDCD72EC097); [Wikipedia, Compagnia dei Bardi](https://en.wikipedia.org/wiki/Compagnia_dei_Bardi) (figures are popular, treat with caution)
- Fugger: 1487 loan to Archduke Sigismund secured on Tyrolean silver and copper; at times entitled to all Tyrol silver and copper; consortium lent Charles V ~850,000 florins in 1519 for the imperial election (Fugger share ~543,000); in return received e.g. Almadén mercury mines and (1525) revenues of the Spanish knightly orders; Tyrol mines returned to the Habsburgs in 1657 — [Wikipedia, Fugger family](https://en.wikipedia.org/wiki/Fugger_family); [habsburger.net, "Sponsored by Fugger"](https://www.habsburger.net/en/chapter/sponsored-fugger-trading-houses-financial-backers); [Atlas Obscura](https://www.atlasobscura.com/articles/3973)
- Welsers: no source retrieved in this run (gap).

### Inferences
- P3 investment (loan to a house, repaid, earns standing): **supported** in spirit. Real lenders were paid partly in privileges, mining rights and revenue assignments; the spec pays in standing that may lead to privileges, and caps the loan at one year of house income (historically sovereigns borrowed far more: ~60% of GDP for Philip II).
- M5 arrears ("a house that cannot pay owes it, paid first from next sales") and Task 8 "a house that cannot pay accrues the amount": **supported** by Drelichman-Voth (payment stops followed by rescheduling). The spec has no haircut and no lender coordination; a never-repaying house just accrues. That is a **plausible simplification** but removes the real risk (haircuts) and the real lender weapon (cutting off credit).
- M8 "pressed" house sells all stock: no direct evidence found on lords' harvest marketing by liquidity; consistent with the general picture of cash-strapped rulers (inference only).
- Exploit risk (inference): if standing from a loan keeps accruing "while it stands" and an unpaid loan stays standing indefinitely, a default makes the loan a permanent standing generator. Also, a loan returns principal plus interest at half the bank rate, while a gift is gone: per standing point a loan costs only its opportunity cost (e.g. at a 10% bank rate, 200 coins lent cost about 10 coins a year per point vs 50 coins per point for a gift). The loan route dominates gifts whenever the house is solvent; it dominates even more if default does not stop the accrual.

### Gaps
- No source on Welser defaults or on lords' (not princes') debt composition was retrieved.
- No source found on how often small lords (not sovereigns) defaulted on merchants.

---

## 3. Privileges sold or granted to merchants (vs P3 sponsorship, P5 table, P6)

### Takeaway
Merchant privileges (toll exemptions, staple rights, monopolies, tax farms, venal offices) were real, often bought by loans or payments, renegotiated after disputes, and could be lost. The scholarly debate is whether they were efficient (Greif-Milgrom-Weingast: guilds let rulers commit to protect alien merchants) or rent-seeking that shrank trade (Ogilvie; Dessí and Ogilvie: collusion between guilds and rulers). Both sides agree privileges were exclusive and that rulers sold them for revenue, which fits P5's quotas and P1's contest.

### Cited Findings
- Greif, Milgrom and Weingast (JPE 1994): merchant guilds let rulers of trade centres commit to alien merchants' security by threat of collective boycott — [EconPapers](https://econpapers.repec.org/RePEc:ucp:jpolec:v:102:y:1994:i:4:p:745-76)
- Dessí and Ogilvie: evidence supports a "collusion model" (guilds and rulers sharing rents) and refutes the "commitment model"; most guilds were local, not alien — [UT Capitole PDF](https://publications.ut-capitole.fr/1463/1/political_guilds.pdf)
- Ogilvie: merchant-guild privileges reduced the total volume of exchange; guilds persisted because both merchants and the rulers granting privileges profited — [Cambridge, Institutions and European Trade, chapter](https://www.cambridge.org/core/product/identifier/CBO9780511974410A010/type/BOOK_PART); [book page](https://www.cambridge.org/core/product/identifier/9780511974410/type/book)
- Hansa: kontors (London Steelyard, Bruges, Bergen, Novgorod) had toll privileges and legal autonomy; Edward I's 1303 Carta Mercatoria promised foreign merchants exemption from levies; the Hansa used it to win exemption from Edward III's 1337 cloth duty, which became a Hansa-only privilege — [Wikipedia, Hanseatic League](https://www.wikipedia.com/wiki/Hanse)
- Bruges kontor: privileges renewed after disputes; a blockade and move to Antwerp ended with privileges restored and compensation — [Wikipedia, Kontor of Bruges](https://www.Wikipedia.com/wiki/Kontor_of_Bruges); attempts to regain London privileges continued to William III with limited success — [Gresham College](https://www.gresham.ac.uk/node/11761)
- France: about 70,000 venal offices by the 18th c. (another count ~51,000); kings preferred selling privileged offices to taxing the rich directly; by the late 18th c. unsold offices and falling prices; the state paid fixed interest on office capital, holders also earned fees; abolished and reimbursed 1789 — [OUP, Venality](https://academic.oup.com/book/26164); [Doyle, Price of Offices, Historical Journal](https://www.cambridge.org/core/journals/historical-journal/article/price-of-offices-in-prerevolutionary-france/808677C1D4DB5DA7A1EDC4DFA4BDC93C); [Wikipedia, Venality](https://en.wikipedia.org/wiki/Venality)
- Tax farming (ferme générale): collection rights contracted to private collectors for a fixed rent — [Wikipedia, Ferme générale](https://www.wikipedia.org/wiki/Fermes_du_Roi); [UCSD lecture notes](https://pages.ucsd.edu/~bslantchev/courses/ps143a/06%20Revenue%20Collection.pdf)

### Inferences
- P5 Tax relief (grantor halves its own share), Guild favour (fee cut, larger warehouse share), Royal favour/Trade priority (cheaper licences, priority): **plausible simplification**. Historical analogues: toll/levy exemptions (Hansa 1337), staple and kontor rights, priority access to mining (Fugger-Tyrol). Real privileges were usually exclusive and often total (exemption, monopoly), not 30-50% discounts; the spec's partial effects are a deliberate softening.
- P3 Sponsorship at 3x the yearly saving: historical privileges were bought at a price below their expected value (venal offices earned interest plus fees; Fugger loans repaid with mining rights). Paying 3x the saving every year is a pure loss unless the privilege's unpriced parts (40% warehouse share, priority) or growth of the base are worth more than 2x the saving. **Contradicted** as an incentive model (no rational buyer pays 3x a recurring benefit); historically, a sponsor bought a privilege to profit from it. Inference: sponsorship will be a money sink that is never worth it, except (a) to block an NPC rival, (b) where the player's volume grows fast and the price, computed on last year, lags.
- P4 duration of one year, renewed while standing holds: historical privileges were often multi-year or perpetual charters, revoked by disputes and renegotiated (Bruges). A one-year renewable grant is a **plausible simplification**; consider multi-year grants for stability.
- Ogilvie's point (privileges cut total trade) suggests that a credible economic model should make privileges costly to others (NPC rivals, consumers). The spec's P1 contest and quotas capture exclusivity, but its effects are all discounts to the holder; nothing harms the losers except relative cost. Inference: fine for a game; worth stating that the design follows the distributional, not the efficiency, view.

### Gaps
- No typical prices or durations of toll exemptions or staple charters found (only venal-office price decline and qualitative Hansa renewals).

---

## 4. Gifts and patronage as investment; decay of standing; rivalry (vs P2, P3 donation, P4, P1)

### Takeaway
Historical evidence found is qualitative: credit and gifts to rulers were repaid in privileges, and loyalty bought with money could be fragile. No quantitative study of "returns to gifts" or "decay of favour" was found. The spec's 10% yearly decay and 52-week lag are design choices without direct historical calibration.

### Cited Findings
- Fugger's 1519 election finance, partly paying electors, was repaid by Habsburg grants of mines and revenues — [Wikipedia, Fugger family](https://en.wikipedia.org/wiki/Fugger_family); [habsburger.net](https://www.habsburger.net/en/chapter/sponsored-fugger-trading-houses-financial-backers)
- Lenders who were paid in grants: Edward III repaid some Italian loans with wool grants — [Hunt, JEH](https://www.cambridge.org/core/journals/journal-of-economic-history/article/new-look-at-the-dealings-of-the-bardi-and-peruzzi-with-edward-iii/2AD04842FACDAE9D0A660EDCD72EC097)
- Collusion of merchants and rulers sharing rents (patronage as a two-sided deal) — [Dessí and Ogilvie](https://publications.ut-capitole.fr/1463/1/political_guilds.pdf)

### Inferences (on the spec's arithmetic; my own)
- P2 steady state: standing settles at 9G. Thresholds 300/400/500/600 need G = 34/45/56/67 a year: 3,400-6,700 coins of tax, or 340-670 average jobs, or 1,700-3,350 coins of gifts. Gifts cost 50 per point vs 100 coins of tax per point; tax is a cost already paid, so for an operator who pays tax anyway the tax route is free, and gifts only top up.
- Tax counted in full for every house above the node (village lord, city holder, crown): a large operator's whole national tax bill counts at the crown. The crown thresholds (500, 600) are the highest, but the crown sees the biggest base, so the biggest operator likely reaches royal favour and trade priority before most village privileges at places where it is small. That rewards scale (snowball, sec. 6).
- Jobs: +1 per 10 average jobs vs +1 per 100 coins of tax: a 20-job facility gives 2 points a year; unless facilities are very large, jobs matter little next to tax. Requests: 20 points each = 1,000 coins of gift; if requests are frequent and cheap to fill this is the cheapest route.
- Decay 10% a year (half-life about 6.6 years) plus a 52-week average: slow to gain, slow to lose. Players will feel privileges as multi-year projects; fine for a long game, risky if the game horizon is short.
- Rivalry: per-house quotas (1-3) with NPCs earning by the same rules gives real contest; there is no mechanism for one patron's favour to cost standing with a rival house (no cross-house rivalry). No historical source found to calibrate this.

### Gaps
- No peer-reviewed estimate of returns on gifts to lords, or of how fast favour decayed, was found.

---

## 5. How comparable games handle favour, titles and privileges; documented criticism

### Takeaway
Games that let money buy relation or office get two recurring complaints: a grind (repeated small actions to raise a number) and inflation or exploits (money converts too easily into loyalty that then means little). Paradox explicitly cut opinion sources to stop "opinion inflation" and snowballing.

### Cited Findings
- Crusader Kings II (Conclave): developers halved many positive vassal opinion modifiers to reduce "positive opinion inflation" and slow blobbing — [Paradox forum, Conclave dev diary 1](https://admin-forum.paradoxplaza.com/forum/developer-diary/conclave-dev-diary-1.902002/post-20491573); dev diary "Stopping the Snowball" — [Paradox forum](https://admin-forum.paradoxplaza.com/forum/developer-diary/dev-diary-11-stopping-the-snowball.896247/page-6)
- Crusader Kings III 1.1: diplomacy opinion modifier halved; refusing an ally's defensive war gives -50 opinion decaying over 25 years; strong hooks required to force some acceptances — [patch notes via devtrackers](https://devtrackers.gg/crusader-kings/p/9804b0c8-patch-1-1-is-out-now); [Gamewatcher patch notes](https://www.gamewatcher.com/crusader-kings-3-update-1-1-patch-notes)
- CK3 historian's analysis: vassal compliance via opinion or a strong hook (owed favour/blackmail) — [ACOUP, Teaching Paradox CK3 part III](https://acoup.blog/2022/10/07/collections-teaching-paradox-crusader-kings-iii-part-iii-constructivisting-a-kingdom/)
- Mount & Blade: player reports that buying relation costs about 1,000 gold per point in Warband — [Steam discussion](https://steamcommunity.com/app/48700/discussions/0/2912094978025468849) (community, not official); Bannerlord: lords bought for large sums may leave the next day; reported barter exploit where the AI accepts lopsided trades — [Gamepressure](https://www.gamepressure.com/newsroom/bannerlord-disloyal-lords-becoming-a-serious-issue-in-the-game/za1c60); [Steam discussion](https://steamcommunity.com/app/261550/discussions/0/2264689848033643229) (community)
- The Guild 2: office-seeking by bribes and flattery; a player complaint that "getting into politics is cool but when you are there, there's nothing much to do"; micromanaging production crowds out politics — [GamesRadar review](https://gamesradar.com/the-guild-2-review); [GOG user reviews](https://www.gog.com/en/game/the_guild_2_renaissance?page=2); [Hooked Gamers, Pirates of the High Seas](https://www.hookedgamers.com/pc/the_guild_2_pirates_of_the_high_seas/review/article-133-2.html)
- Patrician IV: GameSpot calls the daily routine of keeping goods flowing monotonous and notes a few bad purchases can dig an inescapable hole; PC Gamer calls it dry; a critic says trading becomes a continual grind — [GameSpot](https://www.gamespot.com/patrician-iv/reviews/patrician-iv-review-6280912); [PC Gamer](https://pcgamer.com/patrician-iv-review); [Metacritic](https://www.metacritic.com/game/pc/patrician-iv)

### Inferences
- The spec's P7 (no standing events in free play) and the 52-week lag avoid the CK-style opinion spam, but leave standing as a slowly filling bar; Guild 2's "nothing to do once there" warns that privileges must keep mattering after they are won.
- Mount & Blade's 1,000 gold per point shows players accept a steep but linear price; the spec's donation (50 coins per point, any time) is linear and uncapped, so a rich player can buy any non-crown threshold outright subject only to the 52-week averaging.

### Gaps
- No developer statements found for Anno (attainment/privileges) or Port Royale (reputation, letters of marque); no Patrician reputation-specific review found.

---

## 6. Likely dominant strategies, never-worth-it sinks, and village drains (inference unless cited)

1. **Loan dominates gift (P3).** Per standing point per year: gift 50 coins (sunk); loan 200 coins lent, returned with interest at half the bank rate, so cost = opportunity cost only (about 10 coins at a 10% bank rate). Capped at a house's yearly tax receipts, but every house in the chain can be lent to. If an unpaid loan keeps "standing", default does not end the accrual. Fix ideas: standing only while the loan is current; standing from a loan proportional to forgone interest; haircut on default (Drelichman-Voth).
2. **Sponsorship at 3x saving is never worth it (P3).** It pays three units for one unit of saving every year. Only worth it to deny an NPC a quota slot, or when the unpriced warehouse share (40%) is worth more. Historically privileges were bought because they paid (venal offices earned interest plus fees). Consider a multiple below 1 (e.g. 0.5-0.8 of the saving) or a one-off price for a multi-year charter.
3. **Crown privileges snowball.** National tax counts in full at the crown; royal favour halves licences; trade priority halves international licences and gives loading priority. The largest trader gets cheaper licences, trades more, pays more tax, keeps the privilege. Only 1-2 slots per crown, so the first big player locks them. CK2's developers had to cut opinion sources for this reason. Counter-ideas: crown standing from tax counted at a fraction, rising thresholds for incumbents, or term limits.
4. **Requests may dominate (P2).** +20 per request = 1,000 coins of gifts or 2,000 coins of tax. If requests are cheap and frequent, filling them is the best route; F15 did not price it.
5. **Village drain risk (M4, M5, M7, M9).** At 80% bound, the lord runs most primary facilities and pays bound workers 25% of wage; their cash is that plus plot surplus. Historically heavy burdens (29-33% of net output on one estate; up to 3 robot days a week in Bohemia) left peasants with most of their own holding's output; the spec gives them a quarter wage plus plot sales. F14 is not run. Risk: bound villages cannot afford necessities, rely on alms, and village demand collapses; lord purses accumulate (M9 keeps corvée wages from leaking, but the house's revenue leaves via its spending rules).
6. **Blocked entry for the player (anti-goal "no way into primary industry").** With ~80% of village primary facilities lord-run at start, the remaining ~20% plus new builds are the player's way in, at full wages versus the lord's quarter wages. A player farm cannot compete on cost with a manor farm until villages are freed or the player holds a corvée grant (threshold 400, 1 per village). So the corvée grant is close to mandatory for primary industry: a single-best-choice risk.
7. **Calculating houses (M8, 50%)** withhold stock when last year's later price beats today: with half of lords doing so, harvest gluts are damped by design. No historical evidence found either way; risk that lords' holding amplifies lean-month prices if their forecast is last year's price (self-reinforcing).
8. **Decay and averaging (P2, P4)** make standing slow both ways; with 9G steady state and a 6.6-year half-life, a player who stops contributing keeps a privilege for years. Low risk of thrashing; moderate risk of "set and forget".

## 7. Verdict summary

| Rule | Verdict | Main reason |
|---|---|---|
| M2 dominion = tax right up the chain | plausible simplification | Real dominion carried many dues; reduced to tax shares |
| M3 house as operator via purse | supported | Demesne farming by lords is well documented (Campbell) |
| M4 lord runs bound share (~80%) of primary | contradicted for medieval England; plausible for 17th-18th c. Bohemia/Poland | Seigniorial sector smaller than peasant sector; lords' income ~14-18% |
| M5 corvée at 25% of wage | plausible simplification (heavy) | Heavier than English labour services (~8-10% of tenant labour); near East-European 3 days/week |
| M7/U11 labour only, no dues | plausible simplification | Real burdens were mixed (rent, tithe, mill) |
| M5 arrears / Task 8 unpaid loans accrue | supported, without haircut | Sovereign payment stops were rescheduled |
| M8 temperament selling | no evidence found | - |
| P1 NPC contest, quotas | supported | Privileges were exclusive and contested (Ogilvie; Hansa) |
| P2 standing from tax, jobs, requests, 10% decay | no evidence found (design choice) | - |
| P3 donation | plausible simplification | Money for favour existed; linear price unlike history |
| P3 loan for standing | supported in spirit; exploit risk | Lenders paid in privileges (Fugger, Edward III) |
| P3 sponsorship at 3x saving | contradicted as incentive | Real buyers expected a return |
| P4 one-year renewable grants | plausible simplification | Real charters multi-year, renegotiated |
| P5 effects (relief, fee cuts, licence discounts, priority) | plausible simplification | Real privileges often total exemptions or monopolies |
