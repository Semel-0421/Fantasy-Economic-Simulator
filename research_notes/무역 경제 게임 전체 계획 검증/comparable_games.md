# Comparable games: deep economic systems in shipped trade and economy games, and what follows for a weekly-turn web trade game

Scope note. The local specs were read for context only (finance UI in full; intent, goals and "what done looks like" of banking, coinage, credibility, precious metals, aid redesign, seasons/manor/patronage; pixel UI design). No local text, project name or user detail was used in any search. The research ran about 15 web calls, as the brief allowed. Several named games (Port Royale, The Guild, Capitalism Lab, X4, Recettear, Vagrus) returned no usable primary source in that budget and are listed as gaps, not covered from memory.

Evidence grades: **[Dev]** developer's own writing or talk; **[Review]** professional review; **[Wiki/Forum]** community wiki or forum, weak evidence; **[Inference]** this researcher's reasoning, not sourced.

## Q1. What did developers and reviewers say about simulated markets, banking, currency and spoilage in the named games?

### Takeaway
The best-documented lessons come from developers: Victoria 3's diaries, Soren Johnson's Offworld notes and Tynan Sylvester's essay. They agree that a system pays only when the player can read it and predict its result. Victoria 3 cut stockpiles, and with them shelf life and seasonal harvests, to keep the market predictable. Offworld redesigned its stock-market victory three times, until share ownership was visible and incremental. Spoilage is documented in Songs of Syx, where players do notice it and plan around it.

### Cited Findings
**Victoria 3 (Paradox)**
- [Dev] The economy designer chose "no stockpiles": goods are sold in the tick they are made, and only money-like value persists (cash, treasury, pop wealth). This cut shelf life, seasonal harvests, quality and inventory as collateral, which the designer said "hurts my heart a bit." — [Game Developer deep dive, Victoria 3 economy](https://www.gamedeveloper.com/design/deep-dive-modeling-the-global-economy-in-victoria-3)
- [Dev] The same piece rejects separate buy and sell prices and fixed prices because they would cause "enormous exploits". It names "iterative imbalancing", small errors compounding over long runs into global collapse, as a design risk the model is built to resist. — [same](https://www.gamedeveloper.com/design/deep-dive-modeling-the-global-economy-in-victoria-3)
- [Dev] The stated test: players must be able to predict results, for example check whether a factory will be profitable before building it. Long-term ripple effects are left for play to teach. — [same](https://www.gamedeveloper.com/design/deep-dive-modeling-the-global-economy-in-victoria-3)
- [Dev] Each state has a Market Access value; goods are not stockpiled; each unit is sold when produced at the price buyers set then. — [Dev Diary #9 National Markets (forum)](https://forum.paradoxplaza.com/forum/threads/victoria-3-dev-diary-9-national-markets.1484917/)
- [Dev] After launch, Dev Diary #61 found players misread the market. They treated red balances as bad and chased green, although imbalances "are not inherently bad". They could not tell which imbalance mattered, and chased high-priced goods such as furniture over food. They could not see trends in cash reserves, and read a construction deficit as a crisis. The fixes: red/green removed from market balances; bars scaled to each good's weight in the market (blue/gold); reserves coloured by trend with trend markers; the income balance turns red only when the fundamentals (fixed revenue against fixed spending) go negative, not for temporary investment. — [Victoria 3 Dev Diary #61 Data Visualization](https://www.paradoxinteractive.com/games/victoria-3/news/victoria-3-dev-diary-61-data-visualization)
- [Dev, via search summary; the page itself returned 404 when fetched] Dev Diary #143 says trade became "unreliable and overly fiddly" after the Local Prices and Market Access changes in 1.5. It was replaced by an autonomous World Market priced by each good's exports against imports. — [DD #143 forum thread](https://admin-forum.paradoxplaza.com/forum/developer-diary/victoria-3-dev-diary-143-trade-rework-the-world-market.1733205/page-11). Unverified beyond the search snippet.

**Victoria 2 (Paradox)**
- [Dev] A developer diary on loans says bankruptcy was changed to impoverish the whole population rather than make money appear from nothing, and that a functioning economy is needed for the game to be fun. — [Victoria 2 Developer Diary 22: Loans and Debt](https://forum.paradoxplaza.com/forum/threads/developer-diary-22-loans-and-debt.473418/post-11065547)
- [Forum, weak] One player's analysis of saved games found that over 90% of the money pool ended up trapped in national treasuries. It calls the resulting cash shortage among pops and stalled industry a "liquidity crisis". Others describe governments and pop savings hoarding without reinvesting, a late-game malaise. — [r/victoria2 "Solving the liquidity crisis" (mirror)](https://lr.in.psf.lt/r/victoria2/comments/aid6ez/solving_the_liquidity_crisis/eenjlb8)
- [Forum, weak] A long-running forum thread asks which mod "fixes the economy the most", a sign that the community saw the base economy as broken. — [Paradox forum](https://admin-forum.paradoxplaza.com/forum/threads/what-mod-in-your-opinion-fixes-the-economy-the-most.1443901)

**Offworld Trading Company (Mohawk, Soren Johnson)**
- [Dev] The stock market is both theme and the main victory condition. The first design, buying out a rival whole at double price, gave the winner unmanageable assets and runaway snowballs. Raising the price made players hoard cash. The fix: bought-out companies become subsidiaries run by simple AI that pay dividends pro rata. Shares are bought one at a time until five remain, then the last five together, with a 20% surcharge per share held by third parties. Johnson says many players did not notice the surcharge, but it "felt better". — [OTC Designer Notes #17: Stock Market](https://www.designer-notes.com/otc-designer-notes-17-stock-market/)
- [Dev] Buying shares one at a time made progress visible: players could see how close the game was to ending as their stock dropped. A player's own stock acted "like hit points". — [same](https://www.designer-notes.com/otc-designer-notes-17-stock-market/)
- [Dev] The GDC talk abstract: the game dropped RTS conventions such as unit selection, de-emphasised micro dexterity in favour of macro strategy, and kept the half-hour match. — [GDC postmortem page](https://www.designer-notes.com/offworld-trading-company-gdc-postmortem/); [GDC Vault](https://gdcvault.com/play/1024297/-Offworld-Trading-Company-An)

**Patrician IV**
- [Review] GameWatcher: so much must be automated at scale that the game can get boring once convoy captains run nearly everything. — [GameWatcher review](https://www.gamewatcher.com/patrician-iv/review)
- [Review] GameZone: "a solid game of trade that loses its momentum quite early" through repetition. — [GameZone review](https://gamezone.com/reviews/patrician_iv_conquest_by_trade/amp). PC Gamer called it plain and short on flavour. — [PC Gamer review](https://pcgamer.com/patrician-iv-review)

**Dwarf Fortress**
- [Wiki, weak] The dwarven economy (coins with value beyond their metal, personal holdings) is disabled. Coins now have no use in Fortress mode except trade. — [DF wiki: Currency](https://dwarffortresswiki.org/Currency)
- [Forum, weak] Player recollections of why: dwarves spent time hauling coins, and ended up "broke all the time and then miserable". No statement by the developer was found. — [Steam discussion](https://steamcommunity.com/app/975370/discussions/0/7093810789008385736)
- [Press] After a patch lowered meal prices, the developers apologised for wrecking players' food-based trade economies. They had not realised how many players relied on the strategy. — [GamesRadar](https://gamesradar.com/games/strategy/dwarf-fortress-devs-apologize-for-destroying-your-food-based-economies-after-nerfing-meal-prices-didnt-realize-so-many-of-you-were-living-that-way). Only the headline could be read.

**EVE Online**
- [Dev] CCP publishes a Monthly Economic Report on ISK faucets and sinks, a price index (CPI), regional trade balances and more, as public information for players. — [MER March 2026](https://forums.eveonline.com/t/monthly-economic-report-march-2026/509891.md); [MER Nov 2024](https://www.eveonline.com/de/news/view/monthly-economic-report-november-2024)
- [Forum, weak] Players question the data: GM actions sit inside the ISK delta, figures are inconsistent, and the report "is not actually capturing" activity. CCP corrected an erroneous sink/faucet total in the November 2024 report. — [MER Feb 2021 thread](https://forums.eveonline.com/t/monthly-economic-report-february-2021/302188); [Nov 2024 report](https://www.eveonline.com/de/news/view/monthly-economic-report-november-2024)

**Songs of Syx (spoilage and seasons)**
- [Wiki/Forum, weak] Each food spoils at its own rate, and warehouses slow it. Wild plants are harvested only in certain seasons. Players note that any larger stock shrinks to spoilage, that bread spoils fast and wheat does not, and recommend grain chains for that reason. — [Songs of Syx wiki: Food](https://songsofsyx.com/wiki/index.php/Food); [Steam thread](https://steamcommunity.com/app/1162750/discussions/0/3759977946668483866)
- [Aggregator, weak] Review summary: deep city building, with a dense and "poorly tutorialized" learning curve. — [Vaporlens summary](https://vaporlens.app/app/1162750/songs_of_syx)

**Anno 1800**
- [Review] Reviewers say the game does not show the trade value of goods, which makes trade confusing, and that working out how much of each good to reserve for needs is tiring micromanagement. — [PCWorld review](https://www.pcworld.com/article/3387965/anno-1800-review.html); [Prima Games review](https://primagames.com/featured/anno-1800-review). No source found on spoilage in Anno 1800.

### Inferences
- [Inference] The strongest pattern: designers cut or abstract a simulated layer when it makes results hard to predict (Victoria 3 stockpiles, the DF dwarven economy). They redesign it when the player cannot see progress (OTC buyouts). Seasons with spoilage are exactly what Victoria 3 chose to drop. A game that adds them takes on legibility and balance work Paradox judged too costly at its scale. At a smaller scale with weekly turns it is more tractable, but only if the harvest calendar and the loss rates are shown.
- [Inference] The Victoria 3 Dev Diary #61 findings apply directly to a "money card" or bank screen: red/green on figures the player cannot act on invites wrong optimisation. Show size, trend and whether a figure is a fundamental problem, not the sign alone.
- [Inference] OTC's lesson for player bank shares and majority control: progress toward control must be visible as a count (shares held against the threshold), and taking control must not hand the player a management burden. The planned "policy" section for a majority holder is the risk point.

### Gaps
- No primary or review source was fetched for Port Royale, The Guild, Capitalism Lab, X4, Recettear or Vagrus. Treat any claim about them from memory as unverified. Capitalism Lab's banking and stock market and Recettear's loan-repayment frame are the most relevant leads for a follow-up.
- No statement by Tarn Adams on why the dwarven economy was disabled was found.
- Dev Diary #143 could not be fetched (404). Its content is a search snippet.

## Q2. What is the evidence on simulation depth against legibility?

### Takeaway
Sylvester's "Player Model Principle" is the clearest statement: what does not reach the player's mental model is worthless. Two big simulated ecologies (Ultima Online, BioShock) were cut because no one could perceive them. Victoria 3's designers made predictability their main test and still had to rework the market display after launch.

### Cited Findings
- [Dev] Sylvester: "Anything in the Game Model that doesn't copy into the Player Model is worthless." Ultima Online's ecology was cut after players wiped out wildlife faster than it respawned and nobody noticed. BioShock's planned Splicer/Gatherer/Protector ecology was dropped. Large interconnected systems become a "gigantic hairball" players cannot parse. He recommends "the minimum representation that supports the kinds of stories you want", plus "hair complexity": flavour that does not feed back into the core. — [The Simulation Dream (Game Developer, 2013)](https://gamedeveloper.com/design/the-simulation-dream)
- [Dev] Sylvester's example: for crop growth he rejected a new yield variable (too complex) and reused an existing health variable (the minimal representation). — [same](https://gamedeveloper.com/design/the-simulation-dream)
- [Press] Coverage of RimWorld summarised his theory: a simulation "not overly complex" that a player can observe and comprehend. — [Game Developer on RimWorld](https://gamedeveloper.com/design/how-i-rimworld-i-fleshes-out-the-i-dwarf-fortress-i-formula)
- [Dev] Victoria 3: predictability before building is the test of the economic model. — [Deep dive](https://www.gamedeveloper.com/design/deep-dive-modeling-the-global-economy-in-victoria-3). Post-launch display fixes in [DD #61](https://www.paradoxinteractive.com/games/victoria-3/news/victoria-3-dev-diary-61-data-visualization).
- [Dev] Johnson: small, elegant choices beat "giving your players the keys to the kingdom". — [When choice is bad (Game Developer)](https://www.gamedeveloper.com/design/when-choice-is-bad-finding-the-sweet-spot-for-player-agency)
- [Dev] OTC: a hidden 20% surcharge that players did not notice still changed how buyouts felt. Some hidden tuning is fine when it shapes feel, not decisions. — [OTC DN #17](https://www.designer-notes.com/otc-designer-notes-17-stock-market/)

### Inferences
- [Inference] Several planned systems work mainly through mechanisms the player never acts on: the k% path, bullion reserves, the yearly mint, fiscal credit, debasement by AI nations. They fall into Sylvester's ecology trap unless their effect reaches a figure the player acts on: the price of goods, the deposit rate, the hoard premium, a newspaper event tied to a price change. The planned money card (supply against path, nations' fineness and credibility, "Happening now") is the right kind of bridge. Its value depends on each line pointing to an action: hoard, move deposits, change routes.
- [Inference] The full-reserve and "no bank owes more than it holds" rules are invariants. Players notice them only when they fail. The visible part is the absence of bank runs and the maturity wording. Cheap to show, low perceived value.
- [Inference] Pre-emption and mining rights, the precious-metals layer, are mostly flows between AI actors, Sylvester's "hairball" risk. Their player-facing surface is the metal price and whether the player can own a mine or sell metal. If neither is true, the layer is a candidate for "minimum representation".

### Gaps
- No source was found for Johnson's "water finds a crack" essay (players optimise along any exploit) or the "optimize the fun out" attribution. A blog footnote credits it to his 2011 post; another account dates it to a 2016 class. Unverified. — [PhD20 blog](https://phd20-com.pages.dev/blog/dont-optimize-the-fun-out-of-your-game); [Substack](https://indianajonas.substack.com/p/you-will-optimize-the-fun-out-of)
- No academic game-studies paper was retrieved.

## Q3. Where did a fully simulated economy collapse, get cut or get replaced, and why?

### Takeaway
The documented cases share a cause: emergent money or stock flows that players could not see or control. Money pooled in treasuries (Victoria 2, forum evidence), dwarves were left broke (DF, forum evidence), an ecology went unnoticed (UO), and trade became fiddly (Victoria 3 1.5 to 1.9). In each case the fix was to abstract or automate the layer and expose one summary figure.

### Cited Findings
- [Forum, weak] Victoria 2: over 90% of money ends in treasuries, leaving pops without cash; hoarding savings cause late-game stagnation. — [r/victoria2 mirror](https://lr.in.psf.lt/r/victoria2/comments/aid6ez/solving_the_liquidity_crisis/eenjlb8)
- [Wiki/Forum, weak] Dwarf Fortress: the dwarven coin economy is disabled; players recall coin hauling and broke, miserable dwarves. — [DF wiki](https://dwarffortresswiki.org/Currency); [Steam](https://steamcommunity.com/app/975370/discussions/0/7093810789008385736)
- [Dev] Ultima Online's ecology and BioShock's AI ecology were cut. — [The Simulation Dream](https://gamedeveloper.com/design/the-simulation-dream)
- [Dev] Victoria 3 removed stockpiles before release to avoid distribution problems and compounding imbalance. — [Deep dive](https://www.gamedeveloper.com/design/deep-dive-modeling-the-global-economy-in-victoria-3)
- [Dev, snippet only] Victoria 3's player-run trade was replaced by an autonomous World Market after it became "unreliable and overly fiddly". — [DD #143 thread](https://admin-forum.paradoxplaza.com/forum/developer-diary/victoria-3-dev-diary-143-trade-rework-the-world-market.1733205/page-11)
- [Dev] OTC's whole-company buyout was replaced by share-by-share buyouts and AI subsidiaries. — [OTC DN #17](https://www.designer-notes.com/otc-designer-notes-17-stock-market/)
- [Press] Dwarf Fortress: a meal-price change broke a dominant food-trade strategy the developers had not known about. — [GamesRadar](https://gamesradar.com/games/strategy/dwarf-fortress-devs-apologize-for-destroying-your-food-based-economies-after-nerfing-meal-prices-didnt-realize-so-many-of-you-were-living-that-way)

### Inferences
- [Inference] The Victoria 2 treasury sink is the closest parallel to a design where the state's cash is separated from deposits, AI nations hold bullion reserves, and players hoard good coin. Every one of these is a place where money can stop moving. The local plans already test conservation of coins. A test for **circulation** (share of coins idle in treasuries, bullion and hoards over a 10-year run) would catch the Victoria 2 failure mode early.
- [Inference] DF's meal-price case warns about processed-food margins. The seasons plan makes processing "the early cash cow". If one chain (preserved food) dominates, a later rebalance will feel like a betrayal. Find that dominant chain with formulas or long runs before shipping, not after.
- [Inference] Hoarding good coin when debasement is near is a classic speculative exploit if the debasement can be predicted. The plan shows a "debasement is near" warning, so the forecast is explicit. Balance the hoard fee and premium so the warning helps without guaranteeing profit.

### Gaps
- No primary post-mortem was found for an MMO currency collapse other than through EVE's MER context. Classic cases such as Ultima Online gold inflation and Diablo III's auction house were not retrieved within the budget.

## Q4. Which planned systems overlap in player effect, so that some could be cut or postponed with little loss? (Per-system verdicts)

### Takeaway
Seasons with spoilage, and coinage seen through hoarding and newspapers, have the clearest player-facing loops and the best support from comparable games. Pre-emption, mining rights, the k% path mechanics and bank policy for majority holders have the weakest. Several systems all produce one player-visible effect, "money or prices drift and I can protect myself", and so overlap.

### Cited Findings
- Comparable support for each verdict is cited in Q1 to Q3. No external source judges this specific combination, so the verdicts below are inference built on those citations.

### Inferences
Per-system verdicts. [Inference] unless a citation is given.

1. **Full-reserve banks and bank shares**
   - Comparables: OTC stock market, shares as victory ([DN #17](https://www.designer-notes.com/otc-designer-notes-17-stock-market/)); Victoria 2 loans and bankruptcy ([DD 22](https://forum.paradoxplaza.com/forum/threads/developer-diary-22-loans-and-debt.473418/post-11065547)).
   - What happened: OTC shares worked once ownership was incremental and visible. Victoria 2's money pooling was invisible to most players.
   - Verdict: deposits and loans **medium** (useful, familiar); time-deposit and fund details **low to medium**; bank shares **medium**; majority control and policy **low** (management burden, the risk OTC removed with AI subsidiaries).
   - Must be visible: the rate comparison across banks on one list (planned B2); the player's share count against the majority threshold; the dividend actually received each year in the log.
2. **National coinage, the k% path, bullion reserve**
   - Comparables: EVE publishes money supply in its MER; Victoria 3 shows no money supply at all.
   - What happened: EVE players read and dispute the money figures. In single-player games money supply is mostly invisible.
   - Verdict: **low** as a mechanic in itself; it is infrastructure for debasement.
   - Must be visible: one bar, supply against path (planned M2), and the price level it causes.
3. **Debasement, credibility, hoarding, recoinage**
   - Comparables: none fetched for a shipped game that models debasement for the player. EVE inflation is the closest.
   - Verdict: **unknown to medium**. It has a clear story ("a nation at war debases, prices rise, hide good coin"), which fits Sylvester's primal stakes of wealth against poverty.
   - Must be visible: a newspaper line naming the nation and the cause, a price change the player can trace to it, and the hoard's value against the face value of the purse.
4. **Mined precious metals, pre-emption, alchemy, treasure**
   - Verdict: **low** for pre-emption and mining rights, which are AI flows. **Medium** for treasure as a store of value and for metal as a tradeable good with a price.
   - Overlaps with hoarding: both are "hold value outside coins".
   - Must be visible: the metal price and who buys it (the mint).
5. **Seasons with spoilage**
   - Comparables: Songs of Syx (players notice spoilage and pick durable chains, [wiki](https://songsofsyx.com/wiki/index.php/Food)); Victoria 3 deliberately omitted it ([deep dive](https://www.gamedeveloper.com/design/deep-dive-modeling-the-global-economy-in-victoria-3)); Patrician-style buy-low/sell-high trading is the genre's core ([GameWatcher](https://www.gamewatcher.com/patrician-iv/review)).
   - Verdict: **high**, if the calendar is readable. It creates the exact weekly decision a trade game lives on.
   - Must be visible: a harvest calendar per place, a forecast, loss per week on each held good (in the cargo row and before buying), and the price change week on week (the pixel UI plan's arrows).
6. **Production aids**
   - Verdict: **low** for the trading player. It is a balance mechanism for AI facilities.
   - Must be visible: nothing beyond its effect on supply and grade. It could remain fully internal, as Sylvester's "hair" would.
7. **Lord's manor and purchasable privileges**
   - Comparables: none fetched. The Guild series is the obvious lead (gap).
   - Verdict: **medium** if privileges change what the player can do (access, fees, licences). The plan's own anti-goal, "a privilege that is only a price list", is correct.
   - Must be visible: standing per house, as a number and its next threshold, and each privilege's concrete effect in the place where it applies (a fee line on the market or bank screen).

Overlap clusters [Inference]:
- **Store of value:** coin hoard, treasure/jewellery, time deposits, funds and bank shares all answer "where do I park money safely". Four to five instruments for one need. Candidates to postpone: funds, and treasure as a separate instrument (or merge treasure with the hoard).
- **Money drift:** the k% path, bullion, debasement and recoinage all show up for the player as the price level and the coin premium. The path and bullion can stay fully internal behind one money card.
- **Supply shocks:** seasons, drought and bumper events, and aids all move supply. Seasons carry the player-facing story; aids can stay invisible.
- **Privileged access:** the manor's dominion, privileges, guild membership and licences. Check that privileges do not duplicate existing guild and licence benefits.

### Gaps
- No player-testing data exists for any of these systems in this project. The verdicts are priors from comparables, not measurements.

## Q5. What is the evidence on onboarding and session length in complex browser and strategy games, and on how financial information is best shown?

### Takeaway
Evidence fetched within the budget is thin on onboarding and session length. What was found points the same way: deep economic games are criticised for poor tutorials (Songs of Syx) and hidden values (Anno 1800). Financial displays work better with trend and size than with sign colour (Victoria 3 DD #61). OTC kept a short, fixed match length, about half an hour, to hold a deep economy inside a known session shape.

### Cited Findings
- [Dev] Victoria 3's fixes: show trend markers rather than snapshots; scale each imbalance by its weight; colour a deficit red only when the fundamentals are negative. — [DD #61](https://www.paradoxinteractive.com/games/victoria-3/news/victoria-3-dev-diary-61-data-visualization)
- [Dev] Victoria 3 Dev Diary #74 added more context in several panels after release. — [DD #74 UX Improvements](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-74-ux-improvements)
- [Dev] OTC kept the "standard half-hour RTS format" and favoured macro over micro. — [GDC postmortem page](https://www.designer-notes.com/offworld-trading-company-gdc-postmortem/). Earlier press gave 20 to 40 minutes (sources disagree). — [PC Gamer](https://www.pcgamer.com/offworld-trading-company-is-an-economic-rts-from-the-designer-of-civ-4)
- [Review] Anno 1800 reviewers found the hidden trade values confusing. — [PCWorld](https://www.pcworld.com/article/3387965/anno-1800-review.html)
- [Aggregator, weak] Songs of Syx is called poorly tutorialized despite its depth. — [Vaporlens](https://vaporlens.app/app/1162750/songs_of_syx)
- [Review] Patrician IV: automation at scale removes the trading decisions, and the game loses momentum. — [GameWatcher](https://www.gamewatcher.com/patrician-iv/review); [GameZone](https://gamezone.com/reviews/patrician_iv_conquest_by_trade/amp)

### Inferences
- [Inference] The planned first-trade guide (buy, travel, sell, receipt) matches the evidence. Gate each new system behind a first use: show the bank tab after the first sale, the money card after the first newspaper money event, the manor after the first contact with a house. Do not show all tabs on week 1.
- [Inference] For the money card, apply DD #61 directly. The planned rule "figures under 1.0 in the warning colour plus a word" is good. Add a trend mark (up, down or flat since last year) to fineness, credibility and the premium, since the player cares about direction. Reserve red for states that call for action ("debasement near", "credit crunch").
- [Inference] The pixel UI decision to show the "last price seen and its age", with no profit estimate, fits the genre's core (finding the trade is the game). For spoilage, the loss per week is a rule the engine knows, not an estimate, and is safe to show.
- [Inference] Patrician's lesson for weekly turns: if late-game trade is automated, the player's remaining decisions must be the deeper systems (season timing, coin hoarding, privileges). Otherwise the deep systems are only seen by a player who has stopped playing.

### Gaps
- No quantitative data (session length, retention, tutorial completion) for complex browser strategy games was retrieved. GDC talks on onboarding and Game Analytics benchmarks would be the next sources.
- No academic study on financial information display in games was retrieved.
