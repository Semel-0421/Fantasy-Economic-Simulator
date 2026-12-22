# Technology research and era change in Paradox grand-strategy / economy games

Method note: the official wikis (*.paradoxwikis.com) and forum.paradoxplaza.com pages returned a bot-challenge/"required part couldn't load" page to every fetch, so no wiki page or dev diary body was read directly (I did not try to bypass this). Findings below come from search-result summaries that quote the dev diaries, plus a few fetched secondary pages (TheGamer, CommonSenseGamer, Game Developer, a Steam thread). Where a number comes only from a snippet of a dev diary or a fan guide it is marked. All numbers are patch-dependent unless stated. The Vic3 production-method switching cost, the Vic2 formulas and Imperator details are weakly sourced (see Gaps).

## Q1. Victoria 3: production methods (PM) per building — automatic or chosen, cost, old method, new inputs

### Takeaway
In Vic3 a technology does not rewrite a building's recipe. It unlocks additional PMs in per-building groups; the owner/player picks one PM per group, and a newer PM usually trades more inputs (coal, engines, tools) or fewer jobs for more output. I found no source confirming a money cost to switch; only a player-reported employment reset and a community request for a switching cost.

### Cited Findings
- Buildings have several PM groups, usually 2 to 5, and only one PM is active per group at a time — [Dev Diary 5 via search summary](https://forum.paradoxplaza.com/forum/threads/victoria-3-dev-diary-5-production-methods.1480760) (as quoted by search results).
- Designers wanted "flexible upgrade paths" instead of permanent, linear, "no-brainer" improvements; "no actions without reactions" — newer methods have side effects — [Dev Diary 5](https://forum.paradoxplaza.com/forum/threads/victoria-3-dev-diary-5-production-methods.1480760) (search summary quote).
- Player-side controls: per-building PM change, or set a PM for all buildings of one type in the country with one click; profitability is shown per building; predictive tooltips show the change in balance (production, consumption, wage needs) and employment — [Dev Diary 5](https://forum.paradoxplaza.com/forum/threads/victoria-3-dev-diary-5-production-methods.1480760) and [GameWatcher summary](https://www.gamewatcher.com/victoria-3-dev-diary-5-buildings-production-methods).
- Example of input swap: Iron Mine pumping — more advanced pumps open more deposits and mine faster but burn more Coal or Oil and need more Engineers/Machinists; an automation PM "costs the building some money in the form of Coal and Engines" but cuts wage payments — [Dev Diary 5 via search summary](https://forum.paradoxplaza.com/forum/threads/victoria-3-dev-diary-5-production-methods.1480760). Exact per-PM quantities not obtained.
- Production technologies unlock new PMs for existing buildings and sometimes new buildings; Military tech adds PMs to military buildings; some government-building PMs sit behind Society tech. Examples: Aniline (era 3) makes Dye without a Dye Plantation; Steam Turbine (era 4) improves Power Plant; Mutual Funds (era 3) unlocks the "Publicly Traded" PM for most buildings — [TheGamer](https://www.thegamer.com/victoria-3-technology-tree-eras-best-spread/).
- Economy core: no stockpiles; each tick all goods flow, prices come from flows; undersupply mostly cuts profitability → wages → workers, except a severely short manufacturing input which caps output — [Game Developer deep dive](https://www.gamedeveloper.com/design/deep-dive-modeling-the-global-economy-in-victoria-3).
- Switching cost: a forum proposal states fixed switching costs are "totally unmodelled in V3" and suggests paying from the building's reserves — [Steam/Paradox proposal thread via search](https://forum.paradoxplaza.com/forum/threads/partially-remove-player-control-of-production-methods.1555604/) (community proposal, not official).
- Player anecdotes: changing a PM resets the building's employment factor and can damage the economy; a "reset production methods" action exists under political lens → state actions — [Steam comments via search](https://steamcommunity.com/sharedfiles/filedetails/comments/2892482848) (unverified anecdote).
- Players disagree on automatic upgrades: some want self-switching for privately funded buildings (respecting local input supply); others note upgraded PMs are not always better (more inputs, fewer jobs, more radicalism) and that firms historically did not adopt better methods immediately; the bigger complaint is missing tools (default PM for new buildings, bulk upgrade, seeing what is outdated) — [Steam thread](https://steamcommunity.com/app/529340/discussions/0/4034724996305916164).
- Modders claim the AI uses the "most productive" PM by default and that an erroring PM falls back to a default — unverified — [search summary of mod pages](https://steamcommunity.com/app/529340/discussions/0/4693406471885508562).

### Inferences
- The "choose a PM per group, keep old ones available" model maps directly onto a recipe table with several era variants per facility; the old variant stays selectable unless a design rule removes it.
- The recurring player complaint (micromanagement, no default/automation) suggests that if the owner (not the player) chooses, a simple rule such as "switch when expected margin exceeds the old one by X" is wanted.
- Output-up/input-up/jobs-down trade-offs make advances non-strictly-better, which keeps old recipes economically alive when the new input is scarce.

### Gaps
- Whether a PM switch costs money or enforces a cooldown in current Vic3: not confirmed (wiki unreachable). 
- Exact input/output numbers per PM: not obtained.
- Whether owners (AI/private) switch automatically in the player's country: unconfirmed.

## Q2. How technology/institutions spread, and what speeds or slows it

### Takeaway
Every game makes a lagging actor pay a penalty (cost or timer) that spread removes: Vic3 via passive "tech spread" and an ahead-of-time cost penalty; EU4/EU5 via institutions that spread geographically and must be "embraced"; CK3 via exposure from bordering cultures.

### Cited Findings
- Vic3: base Innovation is 50 per week plus bonuses; universities are the main extra source; literacy raises Innovation and caps how much innovation can be used for chosen research; one tech per tree (3 in total) is always passively researched via spread, targets chosen randomly among techs at least one other country has; surplus innovation feeds spread — [TheGamer](https://www.thegamer.com/victoria-3-technology-tree-eras-best-spread/); literacy cap per [Dev Diary 27 via search](https://admin-forum.paradoxplaza.com/forum/developer-diary/victoria-3-dev-diary-27-technology.1502428).
- Vic3 spread is modified by free speech laws, isolationism, great-power status and literacy; each tech past tier 1 carries an ahead-of-time penalty if the previous era is incomplete; constant `TECH_AHEAD_OF_TIME_PENALTY_FACTOR = 0.25` (game-file value quoted by a fan guide, version-dependent) — [gameplay.tips guide via search](https://gameplay.tips/guides/victoria-3-innovation-and-tech-penalties-guide.html).
- Vic3: satisfying Industrialists/Armed Forces/Intelligentsia lowers the cost of the matching tree; falling behind can cost a country its self-determination — [Dev Diary 27 via search](https://admin-forum.paradoxplaza.com/forum/developer-diary/victoria-3-dev-diary-27-technology.1502428).
- EU4 (patch 1.18, 2016): institutions replaced tech-group penalties; the penalty for not embracing grows 1% per year; embrace cost depends on development without the institution; embrace possible once the institution reached at least 10% of your development; sample penalties 20%/30%/50%; spread crosses borders and one sea zone, needs positive relations, depends on province development — [EU4 Dev Diary 26 May 2016 via search](https://forum.paradoxplaza.com/forum/threads/eu4-development-diary-26th-of-may-2016.937696/) (pre-release figures; players noted final implementation was "more forgiving").
- EU5 (Tinto Talks 19/20, 2024 pre-release): six ages of about 100 years from 1337; three institutions per age; embrace needs >10% spread; spreads via adjacent locations, one sea lane, or trade routes from a market center that has it; literacy affects speed; spawn rules rigid in early ages, more flexible later; advances unlock buildings, building levels, production methods and cabinet actions; earlier-age advances are cheaper (catch-up); more than one third of Renaissance/Discovery advances need no institution — [Tinto Talks 19](https://admin-forum.paradoxplaza.com/forum/developer-diary/tinto-talks-19-3rd-of-july-2024.1693447), [Tinto Talks 20](https://admin-forum.paradoxplaza.com/forum/developer-diary/tinto-talks-20-10th-of-july-2024.1694744/page-23) (via search).
- EU5 released institutions (fan guide, check): e.g. Printing Press (Mainz) +5% local max literacy; Manufactories (Derby) −25% building cost, requires Banking and 20,000+ Burghers; Industrialization (Blackburn) +5% production efficiency, requires Manufactories and 2,000+ Burghers; Control and Literacy set the spread speed — [CommonSenseGamer](https://commonsensegamer.com/europa-universalis-v-complete-guide-to-ages-and-institutions/).
- CK3: innovations unlock by exposure (bordering counties of a culture with the innovation; more shared traits and more borders → faster) plus fascination chosen by the culture head; one source gives chance to advance = 5% + 40% with exposure + fascination % — [dev diary 27/65 via search](https://forum.paradoxplaza.com/forum/threads/ckiii-dev-diary-27-cultures-cultural-innovations.1391886/) (the two sources disagree on details).
- Imperator: technology advances automatically from citizens; each tech level in the four fields reduces invention costs by 5% — [Dev Diary 12 via search](https://forum.paradoxplaza.com/forum/threads/imperator-development-diary-12-13th-of-august-2018.1114608/post-24561850).

### Inferences
- A per-actor "ahead-of-time/behind-the-leader" cost term plus a passive spread term (by literacy, trade, adjacency, openness) is the common template; it gives the follower a discount without a hard sync.
- Using trade routes and adjacency as spread channels fits a multi-nation fantasy market naturally.

### Gaps
- EU4 current institution spread formula and exact Vic3 spread weights: wikis unreachable.
- Imperator inventions' spread to other countries: not found.

## Q3. Is the era a global clock, per-nation state, or a label?

### Takeaway
It varies: Vic3 era is a label on tiers that is gated per nation by a cost penalty; EU4 has global Ages (fixed start by date) with per-nation objectives, while institutions are a per-province state; EU5 ages are a global date clock; CK3 eras are per-culture states with a date minimum and a 50% rule.

### Cited Findings
- Vic3: each tech belongs to era 1–5; all techs of one era cost the same innovation; era 1 techs were known widely at the 1836 start — [TheGamer](https://www.thegamer.com/victoria-3-technology-tree-eras-best-spread/).
- CK3: four eras (Tribal, Early Medieval, High Medieval, Late Medieval); progress to the next era needs a minimum year (e.g. High Medieval not before 1050) and at least 50% of the previous era's innovations; a tribal culture head blocks advancement — [CK3 dev diary 27 via search](https://forum.paradoxplaza.com/forum/threads/ckiii-dev-diary-27-cultures-cultural-innovations.1391886/).
- EU5: age start dates are fixed (Renaissance 1342, Discovery 1437, Reformation 1537, Absolutism 1637, Revolutions 1737) with global and per-age modifiers (e.g. levy combat efficiency falling each age) — [CommonSenseGamer](https://commonsensegamer.com/europa-universalis-v-complete-guide-to-ages-and-institutions/). At each age start the nation picks a focus that shapes the advance tree.
- EU4's four Ages with objectives: I could not retrieve a source (wiki blocked).

### Inferences
- The CK3 pattern (date floor + 50% of previous era + shared per-group state) is the closest fit for "four recipe eras" because it avoids a pure timer and avoids requiring 100% completion.
- A global date clock as a floor with nation-level progress above it prevents "era 4 in turn 10".

### Gaps
- EU4 Ages (dates, objectives): not obtained. Vic2 has no era concept found.

## Q4. What players and reviewers say goes wrong

### Takeaway
Complaints are convergence on the same techs, hard catch-up, random card-draw luck, endless repeatables, micromanagement of method upgrades, and AI passivity.

### Cited Findings
- Vic3: "everyone reaches the final techs by 1930" because spread plus rushed preferred trees; leaders keep an innovation-cap advantage; a modder argues universities should not be the main source and spread should represent "keeping pace" — [Steam threads via search](https://steamcommunity.com/app/529340/discussions/0/3489753940069300169).
- Stellaris: no fixed tree, three semi-random choices per research; critics say specialization depends on RNG; developers acknowledged the tree is burned through too fast and in 3.10 beta changed the repeatable cost curve from 1000·2^n to 500·(2^n + 3^n) — [Stellaris Dev Diary 11 and 3.10 diary via search](https://forum.paradoxplaza.com/forum/developer-diary/stellaris-dev-diary-11-research-technology.893377/), [Dev Diary 325](https://admin-forum.paradoxplaza.com/forum/developer-diary/stellaris-dev-diary-325-3-10-3-pyxis-released-d2aa-further-beta-plans.1615735/page-14). Weights drop for options in a category just researched and recover after another; matching scientists raise weights (~25%); rare techs are flagged; repeatables appear when nothing else is available — [Steam guide threads via search](https://steamcommunity.com/app/281990/discussions/0/720115720988446270).
- EU4 institutions: forum reaction mixed on penalties (+30% cost for the second tech in one case; others "more forgiving than the diary") — [thread via search](https://admin-forum.paradoxplaza.com/forum/threads/thoughts-on-the-new-institution-tech-penalty-cost.1497351).
- EU5: reviewers praise depth, criticise learning curve and (pre-release) AI passivity; tech trees only accessible once institutions reach your land; players report default-setting buildings running at a loss until they shut down — [The Sixth Axis review](https://www.thesixthaxis.com/2025/10/31/europa-universalis-v-review/), [Steam thread](https://steamcommunity.com/app/3450310/discussions/0/590692129307651579/).
- CK3: slow innovation unlock while waiting for neighbouring cultures — [Steam discussion via search](https://steamcommunity.com/app/1158310/discussions/0/4358996025345390502) (single complaint).

### Inferences
- Pure timer risk is highest where progress depends only on a clock or a single spend; mixing a date floor, prerequisites such as literacy/infrastructure and a stock of enabling goods (as in EU5 institution requirements) reduces it.

### Gaps
- No long-form design analysis of snowballing in Vic3 tech was found; reports are forum opinions.

## Q5. Per-game metadata

Fields: unit | spent | shape | unlocks | spread | AI | criticism.

- **Victoria 3** (Paradox Development Studio, 2022): nation | Innovation points per week (literacy-capped, 50 base) | three trees (production/military/society) × 5 eras, ahead-of-time penalty | PMs, buildings, laws | passive spread of known techs, modified by laws/literacy | AI picks "most productive" PM (modder claim) | convergence, micromanaging PMs. Sources above.
- **Victoria 2** (2010): nation | research points from literacy and education spending; community formula RP = base × (0.5 + literacy/2) × education spending × modifiers (pre-1.04 test, approximate); inventions fire by chance mainly driven by prestige, and other inventions raise chances — [forum guide](https://forum.paradoxplaza.com/forum/threads/research-rps-and-literacy-concepts-explained.229574/post-6778511), [dev diary 19](https://forum.paradoxplaza.com/forum/threads/development-diary-19-technology.470052/post-10983544) (via search; official wiki unreachable).
- **EU4** (2013; institutions 2016): nation + province-level institution | monarch points; institution embrace cost | tech groups replaced by institutions | tech cost up when not embraced | geographic spread | — | see Q2/Q4.
- **EU5** (2025): nation | advances (points) inside age trees | six ages, institutions | buildings, PMs, building levels | institutions via adjacency/sea/trade, literacy | automation picks PMs monthly by availability and profitability (Tinto Talks 9, pre-release) — [via search](https://admin-forum.paradoxplaza.com/forum/developer-diary/tinto-talks-9-24th-of-april-2024.1670510/page-27) | AI passivity, loss-making default PMs.
- **Imperator: Rome** (2019): nation | automatic technology progress; inventions bought with points (civic); about 200+ inventions, seven offered at a time (gamepressure, secondary) — [gamepressure](https://www.gamepressure.com/imperator-rome/technologies/zfc363); each tech level cuts invention cost 5% (Dev Diary 12) | four fields, three inventions per level | — | players requested gold-based innovation instead of removed gold cost.
- **CK3** (2020): culture | fascination + exposure progress | four eras with date floor and 50% rule | innovations, buildings | exposure from bordering cultures | — | slow unlock.
- **Stellaris** (2016): empire | research points per category (physics/society/engineering) | three cards each draw, weights, rarity, repeatables | — | no spread | — | RNG, power creep.

### Gaps
- Studio/year facts for each game not separately cited; all well known, but not linked to a source here.
- Vic3 "innovation" AI behaviour, EU4 Age objectives, Vic2 numbers beyond the community formula: not verified.
