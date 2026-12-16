# Seasons, spoilage, storage, food demand and production aids: checking the design against history and economics

Scope: the season spec (2026-12-15, sections 1-5.4, 5.7, 8, 10 only) and the aid spec (2026-12-14). Manor and patronage sections are out of scope. "Season spec §x" and "aid spec §x" refer to the local design files; they are the rules being tested, not evidence. Every external claim carries a URL. Text under "Inferences" is my own reasoning or arithmetic, not sourced.

Verdict scale: supported / plausible simplification / contradicted / no evidence found.

## Q0. The rules and numbers being tested

### Takeaway
The designs set a fixed harvest calendar by climate and hemisphere, a mild yield draw (about ±20% at the extremes), weekly spoilage per good, a storage rent, an even-sale rule for grain, fresh-before-preserved substitution inside a 1.5x price premium, seed as a required input, one aid per product (quantity aid: 70% output without it; quality aid: 20% of output one grade up with it), and owner habits plus state mandates and subsidies for aids.

### Cited Findings (local designs; no URLs)
- Season spec §5.1 C1-C2: node has climate zone (warm/temperate/cold) and hemisphere. Northern-hemisphere harvest windows in a 52-week year: grain warm start week 32 for 8 weeks, temperate week 36 for 6, cold week 38 for 4; produce warm week 14 for 30 weeks, temperate week 24 for 16, cold week 28 for 10. Southern hemisphere adds 26 weeks.
- §5.1 C3-C5: fixed place offset (nation ±1, region ±2, village ±1 weeks, halved for seasons under 8 weeks); yearly timing shift −2 to +2 weeks; harvest released on a triangular weekly weight over the season.
- §5.2 G1-G3: seasonal farms work and pay every week, output accrues to a "standing crop" that cannot spoil or be sold, released at harvest as standing crop × yield.
- §5.2 G4-G5: yield = continent factor × region factor, each a sum of two uniforms mapped to 900-1100‰, so 810-1210‰ together. Drought label under 880‰, bumper over 1130‰. The old drought event (crop supply halved for 6 weeks) and bumper event (+50% for 4 weeks) are removed.
- §5.2 G6: forecast 8 weeks before the season: exact timing shift and yield in three bands.
- §5.3 R1: weekly spoilage per mille: grain 1, flour 2, produce 80, meat 150, fish 250, all other goods 0 (so salted, pickled, sausage, cheese, canned spoil at 0).
- §5.3 R4: warehouse rent 0.25% of anchor price per unit per week; one party ≤25% of a node's capacity.
- §5.3 R5: a keeping seasonal good (spoil ≤5‰; grain only) is offered each week at stock ÷ weeks to the next season (at least 4); price reads offers as the week's supply. Produce and other goods are offered whole, priced as today (25% of stock read as a week's supply).
- §5.3 R6: merchants arbitrage across time (4, 8, 13, 26 weeks ahead) with expected price = same week last year; cost = rent + spoilage. No interest term is named.
- §1: without seasons the note's throwaway figures had a harvest glut swing prices 0.18 to 5.6 times the anchor, with 19-20 sold-out weeks a year (flagged as not verified).
- §5.4 F1-F5: food groups (greens: produce vs pickles/canned; meat vs sausage; fish vs salt fish). Food grade split 36/50/10/4%. Fresh share 100% while fresh/preserved relative price r ≤ 1.0, falls linearly to 0 at r = 1.5. Necessity elasticity 0.6 is held fixed. Fish base demand 4 (16 in a city), salt fish 20.
- §5.4 F6: a seasonal fresh good's weight should be at most need × season weeks ÷ 52; produce today is 48 of 64 against a cap near 20, so 16-40% of produce farm output cannot be sold fresh.
- §8: only grain and produce are seasonal; meat and fish spoil but have no season; only grain is spread over the year by holders.
- Aid spec §1, §5.1: seed (grain and produce farms) and barrels become required inputs, not aids; a farm feeds its own output into its seed slot before selling.
- Aid spec §5.2: quantity aid: unaided output 700‰ (so the aid adds ~43%); quality aid for necessities: with aid, 200‰ of output moves one grade up. Purchase by profit test: gain (aided minus unaided output at this week's offer prices) > aid cost.
- Aid spec §5.3: owner habits calculating 50% / customary 30% / frugal (never buys) 20%. State aid mandate when a necessity's mid-grade price > 1.2× anchor (3 years); aid subsidy 50% of cost.

### Inferences
- Several design numbers translate into annual or half-life terms that are easier to compare with the literature: grain 1‰/week ≈ 5.1% lost per year; flour 2‰/week ≈ 9.9% per year; produce 80‰/week has a half-life of about 8.3 weeks; meat 150‰/week ≈ 4.3 weeks; fish 250‰/week ≈ 2.4 weeks. Grain carrying cost from rent plus spoilage ≈ 0.35% of anchor per week ≈ 16% over a 46-week hold, or ≈ 18% a year.
- Yield draw spread: each factor = 900 + 100·(u1+u2) has SD ≈ 40.8‰ (CV ≈ 4.1%); the product has CV ≈ 5.8%. Under a normal approximation the drought label (<880‰) fires in about 2% of region-years and the bumper label (>1130‰) in about 1.3%.

### Gaps
- The season spec states no explicit target ratio of pre-harvest high to post-harvest low price; F10 (§5.7) is meant to compute it. The implied ratio below is my arithmetic from rent and spoilage.

## Q1. Harvest calendar and year-to-year yield variation

### Takeaway
The calendar structure (fixed windows by climate, a southern-hemisphere offset, small timing shifts) is a plausible simplification, though I found no source giving the week numbers. The yield draw is far milder than the historical record: an implied CV of about 6% and a worst case of −19%, against medieval manorial yields that varied by multiples. Removing the old drought event makes it milder still.

### Cited Findings
- The medieval crop yields database (manorial accounts, harvests of 1211 to 1491) reports net yields per acre for wheat and barley ranging from under 4 to over 16 bushels per acre, a fourfold range (across places and years, not only years) — [BAHS crop yields database](https://www.bahs.org.uk/crop-yields-database/the-data/)
- Annual weather reconstructions are highly significant in explaining year-to-year variation in medieval English wheat, barley and oat yields, and weather affected each grain differently — [Schneider, Oxford discussion paper 90](https://www.nuff.ox.ac.uk/economics/history/Paper90/schneider90.pdf)
- Major harvest shortfalls were a significant component of most historical subsistence crises in pre-industrial England — [Campbell and Ó Gráda, QUB record](https://pure.qub.ac.uk/en/publications/harvest-shortfalls-grain-prices-and-famines-in-preindustrial-engl/)
- The extreme cooling of AD 1560-1660 drastically reduced crop yield ratios in Europe (yields co-move over wide areas in climate episodes) — summarised from search results on a 2016 *Agriculture* study; the full text was not read.
- In France, the relative variation (CV) of yields halved over the 20th century, so pre-modern variation was larger than modern — [Scientific Reports 2018](https://link.springer.com/10.1038/s41598-018-35351-1)
- Fresh fish in tropical conditions spoils about 25 times faster at 20-30°C than at 0°C; spoilage begins within a few hours of landing without cooling (relevant to fish having no season but a very short shelf life) — [FAO fisheries technical paper, ch. 6](https://www.fao.org/3/v7180e/V7180E07.HTM)

### Inferences
- Calendar (C2): a temperate grain harvest from week 36 for 6 weeks (early September to mid-October) is a little late for western-European wheat, which was typically cut from August. A source was not fetched, so treat this as background knowledge. Cold start week 38 for 4 weeks and warm week 32 for 8 weeks follow the right direction. The 26-week southern shift is a standard simplification.
- Year shift (C4) of −2 to +2 weeks with an exact forecast (G6) is a game convenience. Real timing varied by weeks with weather, but nobody had an exact forecast; banded yield forecasts are a plausible stand-in for observing the growing crop.
- Yield (G4): the CV of about 6% and floor of 0.81 are contradicted by the historical spread (fourfold manorial range; famines driven by shortfalls). Because continent and region factors are independent, the model has no climate-episode correlation across years either. This is a deliberate choice under U1 (trade, not famine), but the verdict on realism is: **contradicted (too mild)**. The likely market effect: grain price swings between years will be small, the drought label will fire about once in 50 region-years, and the inter-year storage motive (carryover) will be weak.
- G5 removes the drought event that halved supply for 6 weeks. That was the only large supply shock. After the change, almost all price volatility for grain comes from the calendar, not from weather.
- Standing crop that grows weekly and cannot spoil (G2-G3) is an accounting device. Real costs were also front-loaded (ploughing, sowing) and back-loaded (harvest labour peaks), not even. Verdict: plausible simplification.

### Gaps
- I found no published coefficient of variation for pre-industrial grain, produce or fish yields. The database and Schneider's paper would allow one to compute it. A commonly quoted range of roughly 15-25% for pre-modern cereal yields could not be sourced in this session and should not be used without checking.
- No source fetched for harvest weeks by climate, or for fish catch seasonality.

## Q2. Seasonal grain price pattern: harvest low to pre-harvest high

### Takeaway
Measured seasonal gaps for storable staples run from about 16% (rice) to 33% (maize) in modern African markets, and about 61% for tomatoes. The design's carrying cost for grain (rent 0.25%/week plus spoilage 0.1%/week, no interest) implies a rise of about 16% over a 46-week hold. That sits at the bottom of the measured range: **plausible simplification, possibly too flat**, because interest is missing from the cost of carry.

### Cited Findings
- Gilbert, Christiaensen and Kaminski measure the "seasonal gap" (pre-harvest high minus post-harvest low, averaged across years) at 193 markets for 13 foods in seven African countries; seasonality remains sizeable; Malawi (maize) is the most acute — [Food price seasonality in Africa, Food Policy 2017, via EconPapers](https://econpapers.repec.org/RePEc:eee:jfpoli:v:67:y:2017:i:c:p:119-132)
- Working-paper figures: among staples, seasonality is highest for maize (33%) and lowest for rice (16.5%) — [World Bank WPS7539](https://openknowledge.worldbank.org/bitstreams/b260bcef-d616-57b8-b619-de2487f75a10/download) (seen through search snippets only; the PDF returned 403)
- The seasonal gap is highest among vegetables, 60.8% for tomatoes; cassava and eggs have the lowest gaps — [PMC version of the Food Policy article](https://pmc.ncbi.nlm.nih.gov/articles/PMC5384441/) (snippet; the full page was blocked by a browser check)
- Standard dummy-variable and moving-average methods can overstate the seasonal gap — same Food Policy article, via search snippet.
- An earlier seminar deck from the same authors cites a 25% seasonal markup in maize and about 10-15% for a staple food price index — [Kaminski, IMF seminar 2014](https://www.imf.org/external/np/seminars/eng/2014/food/pdf/Kaminski.pdf) (snippet only; these are preliminary numbers)
- Seasonality produced about a 10% seasonal swing in calorie intake among poor urban households and rural net food sellers — same authors, via search snippet on World Bank open knowledge.
- McCloskey and Nash (1984) treat interest as the opportunity cost of holding grain. They argue medieval interest was very high, so stores were low and carryover from one harvest year to the next was minimal — [Corn at Interest, AER 1984, PDF](https://deirdremccloskey.com/docs/graham/nash.pdf); the minimal-carryover reading is restated in the [Cambridge JEH article](https://www.cambridge.org/core/services/aop-cambridge-core/content/view/S0022050711002178)
- The McCloskey-Nash hypothesis has been challenged ("A grain of truth in medieval interest rates?") — [Bristol working paper record](https://research-information.bris.ac.uk/en/publications/a-grain-of-truth-in-medieval-interest-rates-re-examining-the-mccl/)
- Brunt and Cannon, using 14 English farm accounts for 1750-1850: prices were lowest just after harvest; farmers selling September-December typically got less than in June-August; nearly every year had short-term carryover beyond the next harvest; old wheat fetched more than new. They dispute inferring storage from prices alone — [EHS summary](https://ehs.org.uk/english-farmers-wheat-storage-and-sales-in-the-late-eighteenth-and-early-nineteenth-centuries/)
- Claridge and Langdon find 315 cases of mostly urban, small, informal grain storage in 97 communities in England before the Black Death, which probably mattered for commercialisation — [LSE Research Online](https://researchonline.lse.ac.uk/id/eprint/101317)
- A comparison of medieval England with Hellenistic Babylonia finds low inter-annual storage in both, treats storage cost as largely interest and storage benefit as the seasonal price change, and notes that Babylonia's two crops (barley and dates) reduced seasonality — [Cambridge JEH article](https://www.cambridge.org/core/services/aop-cambridge-core/content/view/S0022050711002178) (via search summary)
- Theory of storage: the spread between later and nearer prices of a storable good is bounded by the full cost of carry, namely warehousing, insurance and interest forgone — [CMU theory-of-storage note](https://www.cmu.edu/mscf/commodities-quant-lab/research/files/cql-wp-3_introduction-to-the-theory-of-storage.pdf)
- In a Kenyan field experiment, harvest-time loans let farmers store more (+26% bags in storage), buy low and sell high, with a 28% return on investment. Where many farmers got loans, harvest prices rose and lean-season prices fell slightly, and the gains for each borrower were smaller — [Burke, Bergquist and Miguel, NBER w24476](https://www.nber.org/system/files/working_papers/w24476/w24476.pdf)

### Inferences
- Design price path (R5, R6): with indifferent holders the price should rise at about rent + spoilage per week. 0.35% of anchor per week over about 46 weeks gives about +16% from harvest low to pre-harvest high (ratio about 1.16). That is near rice (16.5%), below maize (25-33%), and well below perishables (61%). If the designers want the season to be "noticed" (anti-goal: too flat), adding an interest term (Plan 4a bank rates) to R6's cost would raise the gap toward the measured range and match the theory.
- The note's 0.18-5.6× swing (§1) has a ratio of about 31×. That is far outside any measured seasonal gap and confirms that reading 25% of a harvest stock as one week's supply would be wrong for a seasonal good. R5's fix (spread the offer evenly to the next season) is consistent with the theory of storage.
- R5 empties grain stock exactly at the next harvest, so the model has no carryover. That fits McCloskey-Nash and the Babylonia comparison, but Brunt and Cannon find regular short-term carryover (and a premium for old wheat). R5 also ignores G6's forecast: real holders hold back when the next crop looks poor and release when it looks good. That forecast response is the main stabiliser in competitive storage models (Q7). Verdict on R5: **plausible simplification**, missing forecast response and carryover.
- R6's expected price is "same week last year". That is backward-looking and can produce cobweb-like over- and under-storage after an unusual year. Inference only, since no simulation was run.
- Burke et al. show that storage arbitrage by many agents narrows the gap. If R6 merchants have deep pockets and the 25% capacity cap binds rarely, they could flatten the season below the cost of carry. The rent and capacity are the real brakes.

### Gaps
- I could not get the actual McCloskey-Nash seasonal price rise per month (PDF was image-only) or Claridge-Langdon price figures (paywalled). No medieval monthly price series was retrieved.
- The published 2017 maize figure was not confirmed; 33% is from the 2016 working paper.

## Q3. Storage loss rates against the spoilage per mille

### Takeaway
Grain at 1‰/week (≈5%/year) matches field data for farm storage: **supported**. Flour at 2‰/week is plausible. Produce at 8%/week is a reasonable blend of leafy greens (days) and roots, cabbages or apples (months in a cellar): **plausible simplification**. Meat at 15%/week and fish at 25%/week are far too slow for unpreserved goods without refrigeration, which spoil in hours to days: **contradicted as physics, maybe acceptable as a game choice**. But it lets fresh fish travel "1 week inland" (F5 table), which history does not support. Preserved goods at 0 are a simplification: they kept for months, not forever.

### Cited Findings
- APHLIS loss profiles: household storage loss is 0% if stored under 3 months, 50% of the profile figure for 3-6 months, 100% for 6 months or more; doubled where the larger grain borer is serious; losses compound stage by stage — [JRC/APHLIS methodology report](https://publications.jrc.ec.europa.eu/repository/bitstream/JRC92152/lbna26897enn.pdf) (via search summary)
- Example APHLIS maize overview: household storage loss about 1.37% for a season — [APHLIS overview](https://www.aphlis.net/en/data/tables/overview/SO/maize/2022)
- Farm storage weight losses for maize: 1.7% over 7 months (Zambia, insects); 3.5% over up to 9 months (Kenya, insects and rodents) — [Royal Society table citing Tyler 1982](https://pmc.ncbi.nlm.nih.gov/articles/PMC2935112/table/RSTB20100126TB5)
- Grain beetle pests seem absent or very rare in Britain from the end of Roman rule to the Norman Conquest and become common again in the High Middle Ages, so medieval storage losses varied by period — [Smith and Kenward 2013](https://research.birmingham.ac.uk/files/8220681/Smith_and_Kenward_2013.pdf); [Britannia article on Roman grain pests](https://www.cambridge.org/core/journals/britannia/article/roman-grain-pests-in-britain-implications-for-grain-supply-and-agricultural-production/CFDE7A85288C2D89571ABEFC884B37E6)
- FAO 2011 estimates for Europe, post-harvest handling and storage losses: cereals 4%, roots and tubers 9%, fruits and vegetables 5% — [FAO table reproduced in PMC](https://pmc.ncbi.nlm.nih.gov/articles/PMC5872071/table/biosensors-08-00023-t001)
- Losses are larger for fruit and vegetables than for cereals and pulses, especially without cold storage or processing — [FAO](https://www.fao.org/docrep/014/mb060e/mb060e05.pdf)
- About 14% of food is lost between harvest and retail worldwide; roots, tubers and oil crops are highest, then fruit and vegetables — [FAO SOFA 2019](https://www.fao.org/interactive/state-of-food-agriculture/2019/en)
- Fresh fish: spoilage begins within hours of landing in warm climates without cooling; it spoils about 25× faster at 20-30°C than on ice; on ice tropical marine fish keep 12-35 days — [FAO fish quality, ch. 6](https://www.fao.org/3/v7180e/V7180E07.HTM); [ICAR seafood spoilage note](https://krishi.icar.gov.in/jspui/bitstream/123456789/83710/1/1.%20SPOILAGE%20MECHANISM%20AND%20QUALITY%20CHANGES%20IN%20SEAFOOD.pdf)

### Inferences
- Grain 5%/year in the design vs 1.7-3.5% over 7-9 months in Africa (about 2.5-5% a year) and APHLIS's duration-weighted profile: same order. Supported. The APHLIS rule that short storage loses nothing and long storage loses more suggests losses accelerate with time. A flat weekly rate overstates early losses and understates late ones, which is a minor issue.
- Flour at about 10% a year: flour goes stale and rancid faster than grain, so a higher rate than grain is right. No direct figure was found.
- Produce 8%/week: an aggregate "produce" good mixes goods with shelf lives from days to months. The FAO Europe 5% figure is a chain loss with some cold storage, not a weekly rate. Plausible as a blend.
- Meat 15%/week and fish 25%/week: unsalted meat and fish without ice were sold within a day or two historically; that is why salting, smoking and drying existed. A realistic weekly loss would be close to 100%. The designers' F5 table (salting pays "1 week inland") and the F12 result ("fresh meat fills 23-38% three weeks away") rest on fresh goods surviving weeks of carriage. That is historically wrong: inland fresh fish was freshwater fish, and meat walked to market alive. If realism matters, either raise these rates sharply (which kills inland fresh trade and makes salting essential, which fits U2) or treat fresh meat as "livestock on the hoof". Verdict: **contradicted**.
- Preserved goods at 0: salt fish, sausage, cheese and pickles kept for months but not indefinitely. With 0 spoilage, preserved stocks can pile up across years. This is a plausible simplification, but a small rate (for example 1-5‰ a week) would stop unbounded hoarding. My inference only; no source gives a weekly rate.

### Gaps
- No primary source found for weekly loss rates of unrefrigerated meat, dairy or salted, smoked, dried or pickled goods in pre-industrial conditions. No medieval granary loss rate was found; McCloskey and Nash and Komlos and Landes could not be read.

## Q4. Food budget shares, elasticities, grade splits and fresh/preserved substitution

### Takeaway
A fixed price elasticity of 0.6 for necessities matches meta-analysis estimates for cereals in low-income countries (0.61): **supported** for grain and bread. Meat demand is more price- and income-elastic (0.78 in low-income countries), and animal foods are the most income-elastic category, so treating meat like a staple understates how fast meat demand falls in a lean, dear season. Fresh-first inside a premium has no direct evidence, but seasonal diet shifts and calorie swings are documented: **plausible simplification**.

### Cited Findings
- Meta-regression of 3,495 own-price elasticities from 162 countries: a 1% rise in cereal prices cuts consumption 0.61% in low-income and 0.43% in high-income countries; for meat, 0.78% and 0.60%. Poorer households are hit hardest by price rises — [Green et al., BMJ 2013 (UCL mirror)](https://ucl.scienceopen.com/document_file/b3c0f2d3-d4f6-4712-94a9-a2a554b29f6c/PubMedCentral/b3c0f2d3-d4f6-4712-94a9-a2a554b29f6c.pdf); [PubMed](https://pubmed.ncbi.nlm.nih.gov/23775799)
- Food demand becomes less income-responsive as countries get richer (Engel's law); meat, fish, dairy and eggs show the sharpest contrast — [IFPRI blog on 2025 meta-analysis](https://www.ifpri.org/blog/the-future-of-food-demand-evidence-from-a-global-meta-analysis-and-trend-projections/)
- African meta-analysis (2,101 estimates, 66 studies): income elasticities are higher for beverages, meat, fish and eggs, and dairy — [JRC report](https://publications.jrc.ec.europa.eu/repository/bitstream/JRC98812/jrc98812_jrc_report_meta_analysis_final.pdf)
- Allen's "bare bones" basket is a physiological minimum built around the cheapest grain; the "respectability" basket reflects what southern English labourers aspired to; non-food spending is added by assuming a fixed food share — [LSE working paper](https://www.lse.ac.uk/asset-library/information/wp353.pdf); [Oxford ORA](https://ora.ox.ac.uk/objects/uuid:3c9df348-d545-43dc-87f2-ae53c840f1d2/files/skd17ct37m)
- Food shares in Indian household budgets ranged from 56% to 79% (Allen) — via search summary of the same literature; the specific paper was not opened.
- Humphries argues the bare-bones basket is too parsimonious — [Humphries, Oxford discussion paper 91](https://www.nuffield.ox.ac.uk/economics/history/Paper91/humphries91.pdf)
- Seasonal price swings come with about a 10% seasonal swing in calorie intake among poor households — Gilbert, Christiaensen and Kaminski (see Q2).

### Inferences
- The F1 grade split (36/50/10/4%) puts 86% of food demand in the two lower grades. That is consistent with pre-industrial budgets where most people were near the bare-bones or respectability line. No source gives a grade split directly.
- F3 applies the 0.6 necessity curve to each group. For the meat group that understates elasticity (0.78 low-income) and ignores income elasticity. A lean season with dear meat should see a larger fall in meat eaten and a move to grain. The model moves demand from fresh to preserved meat (sausage) inside the group but not out of the group, so sausage demand in the lean season may be overstated.
- F2's linear switch from r = 1.0 to 1.5: there is no empirical estimate of a fresh-preserved cross-price elasticity in my sources. The shape is plausible: people ate fresh food in season and preserved food out of it, more from availability than from price. When fresh is absent (out of season), F2 makes preserved fill 100%, which is the dominant real mechanism.
- F6's finding that a 16-week produce season cannot be eaten fresh at today's 75% share is consistent with history: most of the year's vegetables were eaten preserved, as roots or dried pulses. The oversized produce farms would glut the harvest market (produce is offered whole under R5) and spoil at 8%/week. Expect a very low harvest price, then spoilage losses, which is a good thing for the pickler if picklers have capacity.

### Gaps
- No source found for a direct historical seasonal diet study (fresh vs preserved shares by month), or for cross-price elasticities between fresh and preserved foods.

## Q5. Seed ratio and yield ratio: seed as an input

### Takeaway
Making seed a required input (aid spec §5.1) is **supported**. With pre-industrial yield ratios of about 1:3 to 1:10, seed was a large share (10-33%) of the gross harvest. The weekly purchase and the self-supply rule are simplifications of a once-a-year sowing.

### Cited Findings
- Slicher van Bath compiled yield ratios (harvest per seed) for 810-1820 (Wageningen 1963; survey in Acta Historiae Neerlandica 1967) — [Wageningen eDepot](https://edepot.wur.nl/296371); coverage of central and eastern Europe is thin — [Polish critique](https://rcin.org.pl/Content/13935/WA303_30499_1971-24_APH_03_o.pdf)
- Commonly quoted medieval seed-to-output ratios range from 1:3 to 1:10; a textbook claim of Carolingian ratios of 1.5-2:1 rising to 6:1 by the 13th century is criticised as weakly sourced, and the cliché of very low early medieval yields is challenged — [Jarrett, White Rose](https://eprints.whiterose.ac.uk/139905/10/JarrettDarkAges.pdf)
- "The yield ratio can deceive as much as it informs" (Brandon, quoted in a JEH article on Norfolk) — [Cambridge JEH, arable productivity in medieval Norfolk](https://resolve.cambridge.org/core/journals/journal-of-economic-history/article/arable-productivity-in-medieval-england-some-evidence-from-norfolk/75CD5C8160488863D54BA7EBED38EB89)

### Inferences
- At 1:4, seed is 25% of the gross crop. The data recipe's seed share should be checked against that range. I did not see the recipe quantities, so whether the data fall within 10-33% is unknown.
- Real seed demand is lumpy (autumn and spring sowing) and is usually taken from the farm's own harvest. The self-supply rule (farm keeps own output for its seed slot) matches that. With weekly seed use plus a standing crop that releases output only at harvest, a farm whose self-store runs dry between harvests must buy seed on the market in the lean months at the highest price. That is the opposite of history. A seed reserve set aside at harvest for the year would avoid an artificial lean-season seed demand. Inference only.

### Gaps
- No primary yield-ratio table was retrieved. Produce and fish have no equivalent seed ratio in the sources.

## Q6. Production aids: yield response, adoption by owners, and state subsidies

### Takeaway
A quantity aid that raises output by 43% (700‰ without it) is within the range of modern manure-plus-fertiliser trials (+50% to +100%) but above the response to manure alone. Historical evidence on tools and draught animals was not found. Mixed adoption (habits 50/30/20, with a frugal 20% who never buy) is **supported** by field evidence that many farmers skip profitable inputs. Evidence favours small, time-limited, well-timed discounts over a 50% standing subsidy. The 20% quality grade-up has **no evidence found**.

### Cited Findings
- Ethiopia, wheat: recommended NPK raised yield 80% over control; manure alone at 5 t/ha gave a low response; NPK with manure did better — [SLU publication](https://pub.epsilon.slu.se/id/document/20373834) (via search summary)
- Zimbabwe, maize: a little basal manure plus top-dressed nitrogen roughly doubled yield in a good season and raised it up to 50% in drier seasons — [EurekAlert release](https://www.eurekalert.org/pub_releases/2007-04/nofs-fhz041307.php) (via search summary)
- Manure rates needed for a sustained yield rise are generally not achievable by smallholders in sub-Saharan Africa; carting and spreading manure is labour-intensive and costly — [Frontiers in Sustainable Food Systems 2021](https://www.frontiersin.org/articles/10.3389/fsufs.2021.778144/pdf) (via search summary)
- Many Western Kenyan farmers fail to take up fertiliser with a measured seasonal return of about 36% (about 70% annualised). Present-biased farmers put off purchases. Small, time-limited discounts (free delivery) right after harvest raise take-up more than later discounts, and may give higher welfare than laissez-faire or heavy subsidies — [Duflo, Kremer and Robinson, NBER w15131 / AER 2011](https://www.nber.org/papers/w15131)

### Inferences
- Quantity aid +43%: plausible for a combined "tools, draught power, manure" kit. For manure alone the response is smaller. The aid spec's own forecast that necessities lose revenue when everyone buys (inelastic 0.6 demand, §1) is standard agricultural economics (the farm problem / King's law). The quality-aid redesign sidesteps it.
- Profit test (aid spec §5.2) uses this week's offer prices. For a seasonal farm (season spec G2-G3) the aided output is only sold at harvest, often at the year's lowest price. A test using the lean-month price would overrate the aid. A test using the harvest price would underrate it if the owner stores. The interaction between the two specs is not addressed. Inference only.
- Habits: Duflo et al. support a real share of non-adopters even when the aid pays. Customary owners who buy whenever possible match farmers who follow routine. The 20% "never" share is a placeholder with no direct estimate.
- State subsidy 50%: the evidence suggests a heavy subsidy can induce overuse by farmers who would not gain. Timing matters: discounts at harvest, when farmers have cash, work best. A seasonal model could time the subsidy to the harvest weeks. The mandate trigger (price > 1.2 × anchor) will fire more in the lean months now that prices are seasonal. The yearly review date relative to the harvest decides whether it fires. Inference.
- Quality aid (20% one grade up): no historical or agronomic source was found linking tools or inputs to a share of "better grade" output.

### Gaps
- No historical (pre-1900) estimate found for the yield effect of draught animals, iron tools or manuring. No adoption-rate data found for pre-industrial input purchases.

## Q7. Cash buffers, credit and dividends between harvests; storage-model predictions; which rules risk spikes, sell-outs or bankruptcy waves

### Takeaway
Small producers historically lacked the buffer to wait. They sold at harvest because they needed cash, and credit at harvest changes that, so a 52-week cash buffer is unrealistic for small farms. It is realistic only for large estates and lords who could store and spread sales. Competitive storage theory predicts smooth prices rising at the cost of carry while stocks last, with rare violent spikes when stocks run out. In this design the stockout risk sits in produce, meat and fish (no holder spreads them) and in grain only if R5's even sale meets a late harvest (C4 shift) or a short yield.

### Cited Findings
- Credit constraints stop Kenyan smallholders from arbitraging the seasonal gap; they "sell low and buy high". Harvest loans raised storage 26%, gave a 28% return, raised harvest prices and slightly lowered lean prices where many borrowed — [Burke, Bergquist and Miguel, NBER w24476](https://www.nber.org/system/files/working_papers/w24476/w24476.pdf); [J-PAL summary](https://www.povertyactionlab.org/print/pdf/node/1734)
- Large English farms (1750-1850) kept much wheat in stacks and spread sales, with short-term carryover in nearly every year — [EHS summary of Brunt and Cannon](https://ehs.org.uk/english-farmers-wheat-storage-and-sales-in-the-late-eighteenth-and-early-nineteenth-centuries/)
- Deaton and Laroque: competitive storage explains skewed commodity prices, rare but violent explosions, and high autocorrelation in normal times — [Deaton and Laroque 1992, RePEc](https://econpapers.repec.org/RePEc:oup:restud:v:59:y:1992:i:1:p:1-23.); [Princeton PDF](https://www.princeton.edu/~deaton/downloads/Competitive_Storage_and_Commodity_Price_Dynamics.pdf)
- Price spikes are determined by the possibility of stockouts, periods when discretionary stocks are exhausted — [FAO chapter](https://www.fao.org/4/i2107e/i2107e15.pdf)
- With independent harvest shocks, storage alone produces less autocorrelation than observed, and stockholding is typically unprofitable — Deaton and Laroque 1996, via search summary. Cafiero et al. (2011) show that a finer numerical grid yields the observed high autocorrelation — [Fed IFDP 1054 / related](https://www.federalreserve.gov/pubs/ifdp/2012/1054/ifdp1054.htm)
- Seasonal commodity prices tend to peak before harvest and fall at harvest when convenience yields are low; later price rises compensate holders for the cost of carry — [AAEA 2011 paper](https://ageconsearch.umn.edu/record/103888/files/2011%20AAEA_KJ%20DRAFT%201.pdf) (via search summary)
- Wright and Williams note that apparent inversions can come from aggregating different grades or locations under one price — same search summary; [CMU note](https://www.cmu.edu/mscf/commodities-quant-lab/research/files/cql-wp-3_introduction-to-the-theory-of-storage.pdf)

### Inferences
- 52-week cash buffer: realistic for an estate or lord (the season spec's F13 checks the lowest point of a house purse), unrealistic for small operators. If the engine gives every farm a buffer large enough to carry a year of wages and upkeep (G1: farms pay every week but earn only at harvest), it removes the historical mechanism of distress selling at harvest. If it does not, expect a wave of farm cash failures in the weeks just before harvest each year. The cash timing is the main bankruptcy risk the design creates. Bank credit (Plan 4a) at harvest-time is the historical fix (Burke et al.).
- Rules ranked by risk, all inference:
  1. G1 + G2 (pay weekly, earn at harvest): farm cash troughs right before harvest, the worst moment, and synchronised across a region. This is the most likely source of bankruptcy waves.
  2. R5 for produce (offered whole, priced as today) with F6 oversized produce farms: harvest-week price collapse, then 36 weeks with no fresh produce. Sold-out shelves for produce are guaranteed out of season. They are harmless only if F2 moves demand to pickles and canned food and those are stocked.
  3. Meat and fish (no season, fast spoilage, not spread): steady supply, so low risk of seasonal spikes, but high spoilage losses in carriage. If rates are raised to realistic levels (Q3), inland fresh supply disappears and the preserved goods must carry all inland demand.
  4. Grain under R5: the even sale divides stock by weeks to the *expected* next season. A late harvest (C4 shift of +2) or a timing difference between nodes can leave a 1-2 week gap before new grain is released, and the triangle weighting (C5) releases little in the first harvest week. That is the classic stockout window that drives spikes in Deaton-Laroque. Mitigation: a minimum carryover or a few weeks' buffer in R5's divisor.
  5. R6 time-arbitrage on last year's price: after an unusual year, merchants mis-store the next. This could amplify rather than damp swings until the history averages over more years.
  6. The aid mandate trigger (1.2 × anchor) under seasonal prices: lean-month prices for perishables will routinely exceed 1.2. If the yearly review happens in the lean season, mandates could fire every year.
- Storage-model prediction for the grain design: with mild yield variance (CV ~6%), cost of carry about 0.35% of anchor a week, no interest and no carryover, competitive storage theory predicts a regular sawtooth rising about 16% each year, few spikes, and very low inter-year autocorrelation. That fits the "readable year" goal but is flatter than measured African maize and probably flatter than pre-industrial Europe.

### Gaps
- No source found giving historical cash reserves (in weeks of outgoings) for estates or peasant farms, or historical interest rates on harvest-time credit. Manor and lord finance is another researcher's scope.
- No simulation was run; every behaviour prediction above is a reasoned forecast, not a measured result.
