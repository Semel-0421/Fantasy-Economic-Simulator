# Era change during play: knowledge opens, owners change their workshops one by one (design)

Date: 2026-12-27. Status: **approved by the user on 2026-12-27** in the session that wrote it ("설계 승인"; the way itself before that: "추천안으로 설계 진행해"). A review on the same day, after the approval, found errors and three points that touch earlier decisions or a goal of this document. What was changed for it is marked **[Review]**; the three points were asked again and **answered the same day (section 17)**. The answers bring in a research system that replaces 7.2 and changes E3, E5, E6, N1, 7.7 and 7.8. **Those parts are out of date until they are rewritten and approved; nothing is built before that.** Korean copy: `2026-12-27-era-change-design.ko.md`. Research behind it: `../research/2026-12-27-era-change-research.md` ("the research").

It carries out what the industry structure design of 2026-11-14 left to a later design (`2026-11-14-industry-structure-design.md`, lines 38-39: shared research, an advantage for the first developer, the era setting of free mode).

Marks: **[User date]** the user said it. **[Rec]** my recommended answer to a question of the research (section 9 there), confirmed by the approval, except where section 15 asks again. **[Draft]** a rule proposed here. **[Call]** a technical or small choice of the planner. Every number is a placeholder in a data file, set in the balancing. Code was read at `0a4e7868`; nothing was run. Code paths are under `engine/fes-sim/src/` unless another folder is named. Figures in 5.2 were worked out from the data tables at base prices.

## 1. Intent and why

A game should be able to live through the change from handwork to mills, and from mills to engines, without a week in which the world is swapped for another. New ways are first a rumour, then one rich man's gamble, then what every neighbour does. The player should see it coming, carry what it needs, lend to the first and buy out the last.

Success is: over a long game the player can name the year the mill gears came, the nation that had them first, and the town that missed them.

## 2. What was decided

| # | Decision | Source |
|---|---|---|
| E1 | All eras are loaded, knowledge opens by a rule, and each owner decides when its workshop changes (way 3 of the research) | [User 12-27] "추천안으로 설계 진행해" |
| E2 | Four eras, entered in order | [User 11-14] |
| E3 | Knowledge is shared by everyone; the first developer has an advantage | [User 11-14] |
| E4 | A workshop keeps its type and changes its recipe by era; the change is slow, because what the new way needs is scarce at first | [User 11-14] for the first half; lines 91-93 and 190-193 |
| E5 | Era 2 comes after about 10 years of play at the earliest; most workshops follow over 10 to 15 years. Eras 3 and 4 belong to long games. This design aims at the later end, 15 years (5.3) | [Rec] question 1 |
| E6 | The first developer is a nation: it knows the next era a few years before the others | [Rec] question 2 |
| E7 | Aether is dug by private owners who buy the right | [Rec] question 3, **asked again**: it meets DEC-055 |
| E8 | Workshops that were left behind close in the end | [Rec] question 4, **narrowed here**, see 7.8. The change of use is **asked again**: it widens DEC-125 |
| E9 | A game may start in a later era | [Rec] question 5 |

Earlier words that bind this design: nothing touches money growth, the base rate, minting or the bond rule (D10 of the dispositions design); no coin is created outside minting.

## 3. The picture

```
 years pass, and one nation is industrious
        │
        ▼
 KNOWN in that nation ──(4 years)──► known everywhere
        │
        ▼
 the toolsmith changes first ──► mill gears on the shelf ──► others buy gears and change
        │                              ▲        │
        │                              └─ more toolsmiths (gears are dear, N3)
        ▼
 new workshops: paper, glass ... ──► first soap on a shelf ──► households start to want soap
        │
        ▼
 more goods from the same hands ──► cheaper goods ──► the old way earns less ──► change, new use, or close
```

**A life of one bakery.** Year 10: mill gears are known in the Borealis Kingdom, not here. Year 14: known here; no gears for sale within reach. Year 16: 30 gears on the shelf at twice the usual price; the owner, a calculating one, buys 26, pays the builders, and from the next week bakes half as much bread again from the same flour. Year 21: the customary owner next door has seen a quarter of the trade do it, and follows. The thrifty one waits until it has the coins itself.

## 4. Goals, non-goals, anti-goals

**Goals.** One world, no conversion. Old and new ways side by side for years, different from town to town. A cause for every change that the player can see: a date, a gear, a price, a neighbour. Prices that follow the cost of making things. Eras 1 to 4 by the same rules, with the differences in data.

**Non-goals.** A tree of single inventions. Patents and trade in methods. The two upgrade tracks (output, quality) of the 11-14 design. War or disease as a cause of an era. Forms of company by era (`2026-12-23-merchant-exits-design.md:92`, `:96`), decided when era 2 is balanced.

**Anti-goals.** A year in which everything changes. A state order to modernise, or state money for it. New money to hold prices up. Hunger for a good that nobody makes. An era that stands still for want of one lucky mine.

## 5. How it works today (what the change touches)

### 5.1 Four facts that shape the rules

- **A type has one recipe.** `FacilityDef.recipe` is a single number, read in 22 files of `fes-sim`. Investment, planning, production lines, taxes on mines, seed and share prices all go through it.
- **Investors build on hope.** A market cell without a maker counts as fully wanted (`START_PLAN`), and a price equal to the base price is enough (`agents/investment.rs:894-937`). So a first paper mill is founded without a buyer in sight, as soon as fibre and timber are at hand. No special rule is needed to start a chain, except where the state alone may build: the aether mine.
- **Households already ignore what was never on sale.** A necessity counts as wanted only when it was offered to that market in the last 52 weeks (`economy/pricing/consumption.rs:412-425`, `economy/household_cash.rs:13`). *The research said the opposite (its table row 18 and rule 3); it is corrected there.* What does go wrong without a rule is the price: it climbs week after week when households want a good that nobody sells.
- **The scenarios play in era 1.** They, all tests and all tools load era 1. That must keep working unchanged.

### 5.2 Profit alone would not make the change slow

The research expected that profit sets the pace. The data say otherwise. At base prices, with half the price of a new building as the cost, **each of the 183 possible changes (53 into era 2, 60 into era 3, 70 into era 4) pays for itself within seven months**, 164 of them within two. A calculating owner accepts eight years. So if knowledge were the only gate, nearly every owner with the cash would change in the first year.

| Type | Profit a week, era 1 | Era 2, without / with mill gear | Pays back in |
|---|---|---|---|
| Grain farm | 90,000 | 108,000 / 146,000 | 0.05 years |
| Mill | 18,000 | 21,000 / 34,000 | 0.50 years |
| Bakery | 17,000 | 75,000 / the gear only raises quality | 0.08 years |
| Toolsmith | 46,000 | 105,000 / 158,000 | 0.04 years |

Two things follow. The brake must be something real that is scarce, as the 11-14 design said: machines and hands. And prices must be able to fall, or these profits stay for ever.

### 5.3 How far prices would fall

If every workshop of the world used the era's way and passed on all it saves, the usual price of a consumer good would fall to 0.56 of today's in era 2 (median), 0.41 in era 3 and 0.42 in era 4. Two consequences:

- **The pace is a question of money.** With the money left alone and every workshop changed, a fall to 0.56 in 12 years is 4.7% a year; in 20 years it is 2.9%. Debts do not fall with it. So this design sets a limit on the yearly fall (section 10), and the balancing slows the change until it is kept. With four fifths of the workshops changed after 15 years the fall is about 2.9% a year; after 10 years it would be 4.2%. That is why the design aims at 15 years. It never prints money.
- **Era 4 saves almost nothing over era 3** in this data, because an aether cell costs twice what aether fuel costs and two thirds of the types burn it. That is a finding for the balancing, not a fault of the rules.

## 6. Approaches

The way itself (E1) was picked by the user from three in the research. Inside it, one choice was open: what makes the change slow?

| | Approach | Trade-off |
|---|---|---|
| A | Profit only, with a high cost of change | No new rule. The cost would have to be 15 times higher, for many types far more, to slow anything, and then only the rich change at all |
| **B** | **Machines and hands: a change uses up machine goods of the new era, and a place can only rebuild so many workshops a year** | One more purchase and one limit. The pace follows the supply of machines, so it starts slow and gathers speed; the merchant has something to carry. That supply does not grow by itself: it needs N3 **[Review]** |
| C | A timetable: every year a fixed share of workshops changes | Exact pace, no causes; nothing for the player to do |

**Picked: B [Draft].** It is what the 11-14 design described, and it reuses the way a farm buys its first seed.

## 7. The rules

### 7.1 Loading

- **L1 [Call]** Loading takes two eras: `start`, in use in week 0, and `last`, the last one held. A type keeps all its recipes up to there, its **methods**; today it keeps one. With `last` = 1 nothing changes in numbers or results (one exception: N2), so scenarios, tests and tools of era 1 stay as they are. Only the data hash changes once, because two data files change (section 8 and A1).
- **L2 [Call]** Free mode loads `last` = 4. The hash holds `last` when it is 2 to 4, as today, so a save never opens with the wrong set of eras. Older saves are refused, as before.
- **L3 [Call]** If the measurement of step 1 (section 11) says that four eras are too heavy, free mode starts with `last` = 2 (189,000 market cells in the large world instead of 260,500; today 145,500). The rules are the same; eras 3 and 4 then come with a later version and a new game.
- **L4 [Call]** A cell of a good that is not in trade yet (U1) is skipped by the weekly loops, so that it costs memory but hardly time.

### 7.2 How an era becomes known

- **K1 [Draft]** At a new year the next era opens when (a) at least `known_after_years` have passed since the last one opened, or since the start of the game: 10 for era 2, 20 for eras 3 and 4; and (b) in some nation at least half of the workshops whose type has one use the newest known method (`used_permille`, 500; farms and mines count here). For era 2 only the years count, and every nation is in the running for K2. The years stop an era from coming too early, the share from coming before the last one has arrived.
- **K2 [Rec E6, form Draft]** The nation that learns it first is the most industrious among those that meet (b): the levels of its open workshops with the newest known method, farms and mines left out, per 1,000 people. The lower number wins a tie. The others know it `lead_years` (4) later.
- **K3 [Call]** Knowledge belongs to the place. A foreign owner may build the new way in the leading nation, and may not at home.
- **K4 [Draft]** The player hears of it as news: "In the Borealis Kingdom they talk of mills with geared wheels", and again when the own nation knows it.
- **K5 [Call]** Eras cannot be lost. Only one era opens in a year.

### 7.3 Goods that do not exist yet

- **U1 [Draft]** A good has three states. **Unknown:** in no list, not founded, not planned, not placed at the start. **Known:** it may be made, where the nation knows its era. **In trade:** the week after the first unit stood on any shelf in the world, households everywhere begin to want it. A good made to order (cart, furniture, wagon) never stands on a shelf first; it is in trade the week after the first open workshop that makes it exists.
- **U2 [Draft]** Until then its price stays at the usual price and no town asks for it. So no price climbs for a good that nobody can sell, and the first maker finds a world that wants it.
- **U3 [Call]** Merchants start with the best vehicle whose good is *known*; the rule for it exists and reads what is loaded (`merchants.era_start_vehicle`). The wagon is an era 2 good.

### 7.4 A workshop changes its method

- **M1 [Draft]** Every workshop has a method, the era of the recipe it runs. Except for the player's, it looks at its method once a year, in the week that fits its number, so that the reviews and the purchases are spread over the year.
- **M2 [Draft]** It weighs every method its nation knows, older ones too, with today's prices where it buys and sells, and its owner's habit with aids. A method is out when the shelves within reach do not hold four weeks of every input it cannot run without. So an owner whose fuel has failed may go back to the old way. A mine of a coin metal counts only what its right lets it dig **[Review]**: under a full quota the new way brings it nothing.
- **M3 [Draft] What a change costs.** (a) Building work: half the price of a new workshop, times its level, paid to the households of the place, as a change of use today. (b) Machines: `machine_units` of the era's machine good, times its level, bought from the shelves within reach and built in.

| Era | Machine good | Units | At the base price |
|---|---|---|---|
| 2 | mill gear (방아 톱니) | 26 | 390,000 |
| 3 | rune gears (룬 톱니) | 26 | 533,000 |
| 4 | precision rune tools (정밀 룬공구) | 13 | 1,031,000 |

  Even with the machines every change would pay for itself within two years at base prices. So the machines do not slow by their price but by their number: there are few, and the price rises until only those who gain most still buy.
- **M4 [Draft] Who needs no machines.** A workshop whose new method makes the machine good itself (the toolsmith in era 2), a change back to an older method, and a type that appears first in this era. Without this the first gear could never be made.
- **M5 [Draft] Hands.** At one place at most `changes_per_place` (2) workshops change in 52 weeks, new workshops of an older type on a later method included. This is the backstop that holds the pace even when gears are plenty. The player's workshops count too. A command of the player is carried out at the start of the week, before the owners look, so the player is never last in line.
- **M6 [Draft] The three habits** (those that exist, drawn per owner):

| Habit | Changes when |
|---|---|
| Calculating (half of the owners) | the gain repays the cost within the investor's limit of 8 years |
| Customary (3 in 10) | as above, and a quarter of its trade in its nation already does it, or it has been known there for 10 years |
| Thrifty (2 in 10) | the gain repays the cost within 2 years, without the aid it never buys, and from its own coins, never with a bond |

- **M7 [Draft]** The owning group pays, from what it holds above its reserve, with company bonds if its habit allows. A workshop without a group pays from its own cash and counts as calculating. A change that cannot be paid whole does not begin. Three years pass before the next change of the same workshop, except back to an older method when an input has failed.
- **M8 [Call]** The new method runs from the next week. Level and quality stay. What the new recipe does not use is put up for sale. A crop in the field stays: every crop and its seed are the same in all eras. A workshop that is seized, closing or under auction does not change.
- **M9 [Draft]** The state's ore mines follow the same rule from the coins of their own enterprise, as calculating owners. The state orders nobody and pays for nobody.

### 7.5 New workshops

- **N1 [Draft]** An owner who founds a workshop (investor, player) picks the method that earns most among those known there. A type older than the era needs the machines of M3 as well; otherwise founding would be cheaper than changing. **[Review]** What the state founds with its own money (subsidised workshops, farmland) starts with the type's first method, as today, and buys no machines; its owner changes it later from its own coins. **Asked again** in section 15.
- **N2 [Call]** Planning is kept per market cell *and* recipe, so that the old and the new bakery of a town each have their own plan. This also settles the open point of 12-26 (hunting lodge and butchery both sell meat). It is the one change of this design that era 1 feels, so it is built and shown on its own.
- **N3 [Draft, Review] Makers of machines.** A workshop whose method makes a machine good beside something else is planned and founded by the machine good alone. What else it makes counts in its profit only while less than 26 weeks of it lie unsold.

Why N3 is needed: the toolsmith of era 2 makes 12 hand tools and 6 mill gears in one run, and no method of era 2 uses hand tools. Today its plan is the average over both, so with hand tools unwanted it would run at a third just when gears are wanted most, and an investor founds no second one while hand tools lie unsold. With N3 it runs for the gears. With hand tools worth nothing it still earns 17,500 a week at base prices, and a new one (500,000) pays for itself within seven months.

### 7.6 Usual prices follow the cost of making

Each good has one base price for all eras. It pulls the market price (2% a week), sets part of the wages, and an investor builds only at or above it. If goods become cheaper to make and the base price stays, the market is pulled up for ever and, once prices do fall, nobody invests again.

- **P1 [Draft]** The **usual price** of a good is its base price times a cost figure, 1000 at the start of era 1. Once a year the figure moves by three tenths of the way toward the average cost of the methods in use, weighted by what they make. The figure of a good nobody makes that year stays. A run with two outputs has one cost, and both goods get the same figure from it.
- **P2 [Call]** The cost of a method is its inputs and aids at their usual prices, plus what a run of the type's first recipe leaves above its inputs at base prices, over what the run makes. The second part is the same in every era: the same hands, the same building. So wages per run stay as they are while goods get cheaper: people gain because bread falls, not because wages rise.
- **P3 [Draft]** The usual price is used by the pull on the market price, the wage on output, the investor's gate, the worth of a workshop and the state's view of what is dear. How much households want at a price still goes by the old base price. So cheaper bread is eaten more, and the coins that are left buy other things.
- **P4 [Call]** The figure is one for the world, is stored as an integer per good, and is never under 100.
- **P5** It looks at methods only, never at money. The price index still follows money only. **D10 holds.**
- **P6 [Draft, Review]** Solith and argen keep their base price, whatever a mine costs. Their price stands against the mint's fixed par: if it fell with the cost, each year's quota would shrink (`economy/mining_rights.rs:353`), and an era would reach into minting. DEC-147 holds.
- **Open:** jewellery and plate are made of these metals and are kept as treasure. By P1 their price falls too (jewellery to a little over half in era 4, about 48,000, with metal for 20,000 in it). Whether a treasure should lose value that way is looked at in the balancing.

### 7.7 The first aether

- **A1 [Rec E7, asked again]** An aether mine is private and stands only on a vein (4 villages in the small world, 43 in the large one). This changes DEC-055, by which state enterprises hold the strategic goods; `facilities.csv` marks the mine as strategic and the state's.
- **A2 [Draft]** Its owner buys a right from the nation and renews it as solith and argen mines do; the fee is the same share of a year's output, counted at the usual price. There is no quota: aether is no coin metal.
- **A3** With this the chain starts by itself (5.1): the mine pays at the usual price, a refinery follows where stone lies on the shelf, workshops follow where fuel does. One mine feeds about three refineries, and these about 70 workshops.
- **A4 [Call]** State mine projects look at ordinary ore only.

### 7.8 Those who are left behind

The research recommended switching the old closing rule on again. Its own record speaks against that: with it, 38 to 90 of about 500 workshops were left after 30 years, whether it closed after 2, 3, 5 or 10 years of loss (DEC-120, measured in November on an older economy). Losses are common for other reasons. So:

- **X1 [Rec E8, form Draft]** The general rule stays off. A private workshop is **left behind** when it lost money three years running, and either uses an older method than half of its trade in its nation, or its market can use less than 300 permille of what it can make: what the last quarterly forecast wants from all makers of that recipe at that market, over what they can make, before the forecast's least plan.
- **X2 [Draft, asked again]** First it may **change its use**, once, at today's price for that. Today only a workshop bought out of a bankruptcy may (DEC-125). So the farm that is no longer needed grows fibre, and the toolsmith whose hand tools nobody buys does something else.
- **X3 [Draft]** Two years later, still left behind and still losing, it closes by the existing rule: goods and coins to its owner, the plot free.
- **X4 [Call, Review]** The player's workshops are never closed or changed by these rules. They count in every share (K1, M6, X1).

### 7.9 State, guilds, banks

- **S1 [Call]** The duty to use aids and the subsidy for them follow the method in use.
- **S2 [Call]** Licence fees and similar charges keep the data's base price.
- **S3 [Call]** A bank values a workshop by the method it runs.
- **S4 [Call]** No new guild is founded for new kinds of goods here; that belongs to the guild design.

### 7.10 Statistics

- **T1 [Draft]** For each nation and era: the share of workshops with that method, and the share of output. This is the curve the player watches.
- **T2 [Draft]** Price index and real output get a new basket two years after an era opens, joined to the old series in that year, so that growth from new goods is seen. Today both keep year 2 for ever.
- **T3 [Call]** The price history counts every consumer good from the start, unknown ones as empty, so that its length never changes.

### 7.11 Starting in a later era; scenarios

- **B1 [Rec E9]** A free game chooses its first era. Everything up to it is known everywhere, in trade, and in use in every workshop; usual prices start at the cost of that era. The years of K1 count from the start. **[Review]** In era 3 or 4 aether mines stand on veins from week 0 with a right, spread as the solith mines are; refineries and stocks of fuel come from the start's own sizing, like those of every input. A workshop on a continent where nobody makes its fuel starts with the newest method that needs none. **Open:** whether that fuel is enough for the 47 types that burn it in era 3; it is the first check of such a start.
- **B2 [Call]** The scenarios load `last` = 1 and never change era.

### 7.12 What the player does and sees

- **C1 [Draft]** One command: change the method of an own workshop, at the price of M3, under the same limits, whenever it can be paid. The habit does not bind the player.
- **C2 [Draft]** The workshop's page shows its method, what a known newer one would earn and need, and what is missing: "26 mill gears, 9 on the shelf at Aurelia City 1-1".
- **C3 [Draft]** Lists hold known goods only. Trade screens need nothing new: gears, fuel and paper are goods.
- **C4 [Call]** Names of all later goods and types exist in the client, except that of the transmutation works.

## 8. What changes in the engine

| Part | Change |
|---|---|
| `fes-data` `database.rs`, `defs.rs` | `FacilityDef.recipe` becomes `methods`, up to four; `def.method(era)` gives the recipe. With the field gone, the compiler lists every reader |
| `eras.csv` | new columns: `known_after_years`, `used_permille`, `lead_years`, `machine_good`, `machine_units` |
| New `agents/eras/` | `EraState` (what is known where, what is in trade), `EraOpening` (K1, K2), `MethodReview` (M1 to M9), `LeftBehind` (X1 to X3) |
| `FacilityTable` | three columns: `method`, `method_turn`, `left_since`; `recipe_of(db, f)` is the one way to a workshop's recipe |
| `agents/investment.rs` | the profit of a recipe at a site moves into a type of its own, used by investor, review and player preview alike |
| `agents/production/first_costs.rs` | machines beside seed and right: the same quote, the same purchase |
| `agents/production/lines.rs`, `lines_cache.rs` | the method joins the key of the cached lines and of the copy for twins; without it a changed workshop would go on with its old lines |
| `agents/demand_forecast.rs` | plan per cell and recipe; its list of makers is already kept that way. Makers of machines by the machine good (N3) |
| `MarketStore` | `good_usual_price` beside `good_base_price`; `good_base_demand` is 0 until a good is in trade; four readers that go to the data directly are moved to it (`agents/order_system.rs:545`, `agents/demand_forecast.rs:49`, `agents/merchants/needs.rs:115`, `agents/requests/town.rs:65`) |
| New `economy/usual_prices.rs` | P1, P2 |
| `economy/mining_rights.rs` | a third mineral, without quota; a private aether mine must not count as farmland in `agents/state_projects.rs` |
| Statistics, views, client | 7.10, 7.12 |

## 9. Saves, determinism, cost

- **Saved:** per era the year it opened, per nation the era it knows, per base good "in trade" and the cost figure, per workshop method and turn. A save in the week of a change holds no half state: decision, payment and change happen in one step.
- **Same result with one or four threads:** openings, reviews and figures run on one thread in index order, in integers. No random draw is added.
- **Coins:** building work goes to households, machines and rights to their sellers. Nothing is created or lost.
- **Cost:** a review costs one profit calculation per known method and workshop a year, spread over 52 weeks. The extra cells are the real question (step 1).

## 10. How we know that it works

| Check | Wanted |
|---|---|
| `last` = 1 | the whole existing suite passes without a changed number |
| `last` = 4, no era opens, small world, 5 years | coins exact; bankruptcies, supply of necessities and prices as sound as with era 1 |
| Era 2 in the small world, 40 years, three seeds | first tenth, half and four fifths of the workshops reached in that order and years apart; never more than a fifth in one year; consumer prices fall by at most 3% a year on average; supply of necessities never lower than before the opening; coins exact |
| Eras 3 and 4, small world, started there and reached by play | the aether chain starts in every seed; no trade stands still for want of fuel for more than a year |
| Tests of the rules | first toolsmith needs no gears; no gears, no change; two changes at a place and no third; change back when fuel fails; a good nobody makes stays at its usual price and in nobody's wish; saves in each stage reload to the same bytes; one and four threads agree |

If prices fall too fast, the levers are, in this order: `changes_per_place`, `machine_units`, `known_after_years`. Not money.

Every run over years needs the user's yes first, in the small world too **[Review]**; so does a run of the large world longer than a few weeks. All numbers above are targets of the balancing and stand in config; the user need not fix them.

## 11. Order of work

1. **Loading.** Methods per type, `last`, closed goods, `recipe_of`; nothing opens. Then measure the large world for a few weeks: time and memory with 2 and with 4 eras. **Here it is decided whether free mode starts with four eras or two.**
2. **Methods.** The column, lines and plans per method, the shared profit type, the command of the player. Tested by setting methods by hand.
3. **The change.** Openings, reviews, machines, goods in trade, usual prices.
4. **Aether and those left behind.**
5. **Statistics and client.**
6. **Balancing** of era 2 in the small world, then of 3 and 4.

Steps 1 and 2 change no result of era 1 and touch many files that the approved packages also touch (dispositions, guilds, splendour, building race), so they are best done **before** those. Steps 3 to 6 belong **right before the balance patch**, together with them. **[Call]**, the lead decides.

## 12. Where it meets other approved designs

- **DEC-137** (only era 1 is loaded into a world) is superseded for free mode; the scenarios keep it. **[Review]**
- **DEC-055** (state enterprises hold strategic goods) and **DEC-125** (a change of use only after a bankruptcy) are changed only if the user says so in section 15. **[Review]**
- **Guilds, names of origin** (`plans/2026-12-27-regional-guilds-opinion-hedge.md`, Q-s): "a recipe of the loaded era" must become "a method known in the nation", since all eras will be loaded.
- **Dispositions:** no new disposition and no new byte. The aid habit does the work.
- **Building race:** its line 241 says that a mod's switch stands in the save "as the era does". From now on that is true: the era is in the save.
- **Merchant exits:** the forms of company by era stay open.

## 13. Risks

- **Machines stay scarce.** One toolsmith makes six gears a week, and a workshop also uses up about one a week as an aid. What speaks for the change: at base prices the aid stops paying when a gear costs about 4 times its usual price (median of 43 types), while a change still pays for itself within 8 years at about 24 times (median of 53; the lowest, the goldsmith, at 1.4). So when gears are short their price should rise until they go into changes rather than daily use, and draw new toolsmiths by N3. **This is worked out from tables, not played.** The check over 40 years shows it. The lever is the recipe: more gears and fewer hand tools, which would otherwise pile up unsold.
- **Too much food.** When all farms change, far fewer are needed (the research, 2.4). X2 moves some to other uses, but people in farm villages may lose income faster than towns take them in. This is the largest unknown of the whole design.
- **A rush in the first year.** Several investors may found the same new workshop on hope. That happens today too; there is no brake for it here.
- **The first nation stays first.** It has the most new workshops, so it may win every era. Four years are a small lead. If one nation wins all, K2 can count growth instead of level.

## 14. Left to the builder

Names of types and files, the layout of the save sections, how the skipped cells are marked, the exact arithmetic of P2 for recipes with two outputs, texts of the news, and the grouping of commits. Any rule that turns out impossible goes back to the planner.

## 15. The questions that are the user's

**Answered by the approval of 2026-12-27.** They are written out so that they can be taken back.

| Question | Answer | Other options |
|---|---|---|
| How fast do eras come? | era 2 after about 10 years, spread over about 15 | faster (prices fall quicker), slower |
| Who has the advantage of the first developer? | a nation knows the era 4 years earlier | a person or a company |
| How many workshops of one town may change in a year? | a small number (2), as a backstop | no limit |
| May a game start in a later era? | yes | no |
| Do prices follow the cost of making? | yes, and no money is added against the fall | base prices stay |

**Asked again**, because the document did not say what they change.

| # | Question | Options | Recommended, and why |
|---|---|---|---|
| Q1 | Who digs for aether? | (a) private owners who pay the nation for the right; (b) the state alone, as DEC-055 has it, with a rule that makes it build the first mine | (a). Without such a rule (b) never starts era 3: a state builds a mine when its ore is dear, and aether nobody asks for yet is not dear |
| Q2 | What becomes of a workshop left behind? | (a) it may change its use once and closes two years later if that did not help; (b) it only closes; (c) it stays for ever | (a). It widens DEC-125. With (b) farm villages lose their work faster, with (c) farms nobody needs stay for ever |
| Q3 | May state money pay for the machines of a new era? | (a) no: what the state founds starts the old way; (b) yes, in what it founds anyway | (a). It is what section 4 promises |

## 16. Small points settled after the approval

All **[Call]**. The first three were found while planning, the others by the review.

| Point | Settled |
|---|---|
| Gain of a new method that makes more (M2) | It counts no more sales than the market takes. A market that already has enough gives nothing for a bigger harvest, so not every farm of a full region changes |
| An owner who would change but finds too few machines (M3) | The missing number shows as demand at the nearest market that carries them, so that their makers plan for it |
| A change back after an input failed (M5, M7) | It is never refused for rest or for lack of a place, but it takes one of the year's places |
| Several nations meet K1 | The most industrious learns it, by K2; a tie goes to the lower number |
| The first nation declines or loses its workshops | Nothing is taken back; the others learn on the date set by the opening |
| Nations without the player | All nations follow the same rules; nobody decides for one, and the player's own has no privilege |
| A place outside every nation | It knows an era when all nations do |
| Highest level of a workshop | One number for the whole world and all eras, as today (`facility.max_level`). `facility_level_cap` in `eras.csv` is read only when a world is laid out. If eras ever differ in it, the method of the workshop decides |
| What a save must tell before the data is loaded | Its header holds the data hash; the client finds the pair of eras that gives this hash. No pair fits: refused, as today |

## 17. The user's answers of 2026-12-27

**[User 12-27]**, in the user's words, then what they change here.

| # | Answer | What it changes |
|---|---|---|
| Q1 | "국가 전략 자원은 국가만 캠." | Only the state digs strategic resources. A1 to A3 fall; DEC-055 stands. The state needs a rule that makes it open the first aether mine |
| Q2 | "시설을 바꾸려면 문을 닫아야함. 한정 지역 내에서 문을 닫아야 순환이 이뤄짐." | No change of use for those left behind: they close, and the plot goes to somebody else. X2 falls; DEC-125 is not widened |
| Q3 | "시대와 연구는 민간과 국가가 병렬로 이뤄짐. 국가 주도 연구는 해당 연구트리에 포인트를 더해주며 기술 발전을 가속시킴. 그러므로 그 국가에서 연구가 됐다면 국가지원이라는 설정에 맞게 국가의 자산으로 살 수 있음." | Private owners and the state research side by side, and the state's part adds points. Where the nation has finished a piece of research, state money may buy the machines. The last part of N1 falls |
| Added | "연구는 민간이 주도적으로 이루고 연구의 성과는 직접적으로 이익을 얻어야만함. 그 예로 국가가 완성하면 국가는 해당 연구를 사용하는 시설로부터 로열티를 얻거나 하는 방식임, 민간이 완성하면 민간은 특허권으로 같은 상품을 생산하지 못하게 일정기간 독점하는 특허를 갖거나 로열티 판매의 수입이 생김. 연구 시스템은 품질도 향상됨. 연구 방식은 캐피탈리즘 랩을 중점으로, 테크트리는 문명 시리즈를 참고함." | Research becomes something that is paid for and that pays: royalties for the state, a patent (monopoly for a time, or royalties) for a private owner. It raises quality too. Model: Capitalism Lab for how research is done, Civilization for the tree. This ends two non-goals of section 4 (a tree; patents) and replaces "known everywhere after some years" (E3, E6, K1, K2) |

What stays: loading and methods (7.1), goods that do not exist yet (7.3), machines and hands (7.4), usual prices (7.6), statistics.
