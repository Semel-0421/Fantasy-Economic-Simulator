# Era change during play: knowledge opens, owners change their workshops one by one (design)

Date: 2026-12-27. Status: **approved by the user on 2026-12-27, the research system included, with one change: a right lasts 5 years. The lead reviewed it by the user's order and blocked it on four points (`.superpowers/sdd/2026-12-27-era-change/design-review.md` on `rust-port`). This version repairs all twelve points of that review, marked [Review 2]; the lead reads those places again. The user has settled the one point that set a new rule: the plot of a closed workshop (X2). Nothing is built before the plan has passed its own reviews.** The first approval was on the same day ("설계 승인"). After it the user answered three open points and brought in research (section 17), and picked its form ("추천안으로 설계"). This version carries that out. **New:** 7.2, 7.7, 7.8 and section 15. **Changed by it:** sections 1 to 4, 6, rules M2, M6, M9 and N1, 7.9 to 7.12, and sections 8 to 17. **As approved before:** loading (7.1), goods that do not exist yet (7.3), machines and hands (the rest of 7.4), N2, N3 and usual prices (7.6). Korean copy: `2026-12-27-era-change-design.ko.md`. Research behind it: `../research/2026-12-27-era-change-research.md` ("the research").

It carries out what the industry structure design of 2026-11-14 left to a later design (`2026-11-14-industry-structure-design.md`, lines 38-41: research, an advantage for the first developer, the era setting of free mode, the quality track of the upgrades).

Marks: **[User date]** the user said it. **[Rec]** my recommended answer to a question of the research (section 9 there), confirmed by the approval. **[Draft]** a rule proposed here. **[Call]** a technical or small choice of the planner. **[Review]** changed after the first review of 12-27, **[Review 2]** after the lead's review of the same day, **[Review 3]** a word made clear after the lead's review of the plan (12-28). Every number is a placeholder in a data file, set in the balancing. Code was read at `0a4e7868`; nothing was run. Code paths are under `engine/fes-sim/src/` unless another folder is named. Figures in 5.2 were worked out from the data tables at base prices.

## 1. Intent and why

A game should be able to live through the change from handwork to mills, and from mills to engines, without a week in which the world is swapped for another. A new way is first somebody's costly bet, then a right that others pay for, then what every neighbour does. The player should see it coming, carry what it needs, put money into research, live on a right or pay for one, lend to the first and buy the plot of the last.

Success is: over a long game the player can name the year the mill gears came, who held the right to them, and the town that missed them.

## 2. What was decided

| # | Decision | Source |
|---|---|---|
| E1 | All eras are loaded, knowledge opens by a rule, and each owner decides when its workshop changes (way 3 of the research) | [User 12-27] "추천안으로 설계 진행해" |
| E2 | Four eras, entered in order | [User 11-14] |
| E3 | Knowledge opens by research: a tree of trades by eras, in each nation its own, worked on by private owners and the state side by side | [User 12-27]. Replaces "shared by everyone" of 11-14 |
| E4 | A workshop keeps its type and changes its recipe by era; the change is slow, because what the new way needs is scarce at first | [User 11-14] for the first half; lines 91-93 and 190-193 |
| E5 | The first new way comes after about 10 years of play, and the workshops follow over about 15. Eras 3 and 4 belong to long games | [Rec] question 1. Now the cost of research sets it, not a date |
| E6 | Research pays whoever did it: royalties for the state, a patent for a private owner, who keeps the way to itself for a time or sells its use | [User 12-27] |
| E7 | Only the state digs strategic resources: ore and aether | [User 12-27] |
| E8 | Workshops that were left behind close; they do not turn into another trade | [User 12-27] |
| E9 | A game may start in a later era | [Rec] question 5 |
| E10 | Research also raises quality, per company and trade | [User 12-27] |
| E11 | State money may buy the machines of a way its nation has researched | [User 12-27] |

Earlier words that bind this design: nothing touches money growth, the base rate, minting or the bond rule (D10 of the dispositions design); no coin is created outside minting.

## 3. The picture

```
 research house of a company ──┐
 money of the state ───────────┼──► one bar of points for each trade and era, in each nation
 other research houses ────────┘                    │ full
                                                    ▼
              the largest giver holds the right for 5 years
                ├─ the state, or an owner who sells: everybody may use it and pays a royalty
                └─ an owner who keeps it: nobody else in that nation may
                                                    │
                                                    ▼
 the toolsmiths change first ──► mill gears on the shelf ──► others buy gears and change
        │                              ▲        │
        │                              └─ more toolsmiths (gears are dear, N3)
        ▼
 new workshops: paper, glass ... ──► first soap on a shelf ──► households start to want soap
        │
        ▼
 more goods from the same hands ──► cheaper goods ──► the old way earns less ──► change, or close
```

**A life of one bakery.** Year 8: the research of the tool trade is finished. The state gave most, so every toolsmith of the kingdom may make mill gears and pays the treasury a twentieth of what it makes. Year 13: a company finishes the food trade and keeps it. Its own bakeries bake half as much bread again from the same flour. The bakery next door goes on the old way, for bread itself is nobody's right. Year 15: bakeries have opened in other towns and the company would earn more by selling, so now everybody may. The owner next door, a calculating one, buys 26 gears, pays the builders, and gives the company its twentieth. Year 18: the right has ended. The customary owner follows and pays nobody. The thrifty one waits until it has the coins itself.

## 4. Goals, non-goals, anti-goals

**Goals.** One world, no conversion. Old and new ways side by side for years, different from town to town. A cause for every change that the player can see: a bar of points, a right, a gear, a price, a neighbour. Research as a business: who pays for it earns by it. Prices that follow the cost of making things. Eras 1 to 4 by the same rules, with the differences in data.

**Non-goals.** A tree of single inventions: a node is a whole trade in one era. Selling a right itself from hand to hand, spying, and a gift of points for deeds, as Civilization has it. The output track of the 11-14 upgrades (the quality track is in, R15). War or disease as a cause of an era. Forms of company by era (`2026-12-23-merchant-exits-design.md:92`, `:96`), decided when era 2 is balanced.

**Anti-goals.** A year in which everything changes. A state order to modernise. State money for a way that its nation has not researched. New money to hold prices up. Hunger for a good that nobody makes, or because one owner holds a right. An era that stands still for want of one lucky mine or because of one stubborn holder.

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

The way itself (E1) was picked by the user from three in the research. Inside it, two choices were open.

**What makes the change slow?**

| | Approach | Trade-off |
|---|---|---|
| A | Profit only, with a high cost of change | No new rule. The cost would have to be 15 times higher, for many types far more, to slow anything, and then only the rich change at all |
| **B** | **Machines and hands: a change uses up machine goods of the new era, and a place can only rebuild so many workshops a year** | One more purchase and one limit. The pace follows the supply of machines, so it starts slow and gathers speed; the merchant has something to carry. That supply does not grow by itself: it needs N3 **[Review]** |
| C | A timetable: every year a fixed share of workshops changes | Exact pace, no causes; nothing for the player to do |

**Picked: B [Draft].** It is what the 11-14 design described, and it reuses the way a farm buys its first seed.

**What does one piece of research open?**

| | Way | Trade-off |
|---|---|---|
| 1 | A whole era: three bars in all | Least work. But one right for everything, and nothing to choose |
| **2** | **A trade in an era: 41 nodes, and quality per company beside it** | Owners choose their own trade, rights are many and small, and quality is what a company has for itself |
| 3 | Every product: more than 180 | Closest to Capitalism Lab. Far more than two companies and some town enterprises per nation could ever research |

**Picked: 2 [User 12-27]** "추천안으로 설계".

## 7. The rules

### 7.1 Loading

- **L1 [Call]** Loading takes two eras: `start`, in use in week 0, and `last`, the last one held. A type keeps all its recipes up to there, its **methods**; today it keeps one. With `last` = 1 nothing changes in numbers or results (one exception: N2), so scenarios, tests and tools of era 1 stay as they are. Only the data hash changes once, because data files change (section 8).
- **L2 [Call]** Free mode loads `last` = 4. The hash holds `last` when it is 2 to 4, as today, so a save never opens with the wrong set of eras. Older saves are refused, as before.
- **L3 [Call]** If the measurement of step 1 (section 11) says that four eras are too heavy, free mode starts with `last` = 2 (189,000 market cells in the large world instead of 260,500; today 145,500). The rules are the same; eras 3 and 4 then come with a later version and a new game.
- **L4 [Call]** A cell of a good that is not in trade yet (U1) is skipped by the weekly loops, so that it costs memory but hardly time.

### 7.2 Research

How it is done follows Capitalism Lab: a house, a time chosen beforehand, points, catching up, quality per company. The tree follows Civilization: eras, and what must come before what. **[User 12-27]**

**The tree**

- **R1 [User]** A **node** is one trade in one era, such as "metal, era 2". It opens the methods of that era for all types of the trade, the types that appear first there, and their goods. The trade of a type is the category of what it makes; in the data no type changes it. That gives 41 nodes: 13 in era 2, 14 in era 3, where power joins, and 14 in era 4. Each nation has its own tree.
- **R2 [User, order Draft]** Before a node come the node of the same trade one era earlier and those whose goods or machines its first workshops cannot do without. The order comes from the recipes and stands in the data:

| Era | First | Second | Third | Last |
|---|---|---|---|---|
| 2 | tools (mill gears) | animal, crops, drink, fish, food, metal, mineral, textile, vehicle, wood | household, specialty | |
| 3 | power (aether fuel) | tools (rune gears) | all others | household (needs the oil of crops) |
| 4 | mineral (reagent) | metal, power (cells) | tools (precision tools) | all others |

- **R3 [User, share Draft]** When half of an era's nodes are finished in a nation (7 of 13, 7 of 14), that nation **enters** the era, the news says so, and the nodes of the next era open there. No date is set.

**The work**

- **R4 [User, form Draft]** A company or a private enterprise founds a **research house** in its home town: one plot, the price of a new workshop, levels and upkeep like a workshop. A house works on one thing at a time, a node or the quality of its owner in one trade (R15). Points count in the nation where the house stands. An owner other than the player closes a house that has had no project for two years; its plot goes the way of X2 **[Review 2]**.
- **R5 [User, numbers Draft]** The owner chooses the time beforehand: 1, 2, 4 or 8 years. It pays every week, and the coins go as wages to the households of the place. A project carried to its end gives more points on top, the more the longer it was. One that is broken off, by wish or because nothing was paid for 13 weeks, keeps its points and loses the extra. A full bar ends every project on it.
- **R6 [User]** All points for a node go into one bar per nation, whoever gives them, and the book keeps each giver's part. Everybody can see the bars and the givers. When a giver ends, its points stay in the bar in nobody's name. When a node is finished and its right has ended, the list of its givers is dropped **[Review 2]**.
- **R7 [User, form Draft]** **The state gives points too.** At each new year it picks one node: the open one on which no private owner is at work and for which most other nodes wait. If private owners are at work on all of them, it takes the one nearest to its end, and there it stops short of the largest private giver. **[Review 2]** It pays week by week, as wages to scholars in its capital, and needs no house: each week a 52nd part of a tenth of what its reserve then holds above target, at most the work of three houses. Its turn comes after the service of its debts and before the weekly wages it pays from the same excess; projects, subsidies and the rest see what is left. Nothing is set aside, and a state behind on its bonds gives nothing. So the state opens the trunk of the tree and the trades nobody cares for, helps the others along, and does not snatch a right from an owner who is at work for it.
- **R8 [Draft] What a private owner researches.** Once a year a group with nothing running compares all it could research. *A node* brings, over the years of the right, the gain of its own workshops and the royalty of the others in that nation, as many of them as it expects to change in that time: evenly more each year until the whole trade has changed after 15 years **[Review 2]**. *Quality* brings, over the same years, what its own workshops would take in on top. Against it stands the pay for the points still missing, and a house if it has none. It takes what brings most per coin, if that is at least twice the cost, if it can still become the largest giver, and if it can pay the first year from what it holds above its reserve. It chooses the longest time it can pay for and has two houses at most. A calculating owner looks at every trade, a customary one at the trades it has workshops in, a thrifty one at quality only.
- **R9 [User, form Draft] Those behind are faster.** Points for a node count more by the share of the other nations that have finished it, up to double.

**The right**

- **R10 [User]** When the bar is full, the node is finished in that nation for ever, and the largest giver holds the **right** for 5 years **[User 12-27, a value before the balancing]**. Whoever gave at least a tenth of the points uses it free of charge **[Draft]**. Where nobody gave a tenth, because the gift of R13 filled the bar, there is no right and everybody uses the node free of charge at once **[Review 2]**.
- **R11 [User, choice Draft]** If the state holds it, everybody in the nation may use it and pays the treasury. A private holder has a patent. It **keeps** it, and then nobody else there may take up the new methods or found the new types; or it **sells** the use to everybody. A holder may go from keeping to selling at each new year, never back. An owner other than the player weighs two sums for the time that is left, both as if the whole trade used the node **[Review 2]**: the royalties of all others, and what it loses by being no longer alone, which is the gain of each of its workshops times the others' share of what is made of that good for the same market. It sells when the first is greater. So it sells when its rivals sit in other towns and keeps when they sit next door. Two examples with bakeries at base prices, 3.0 M gain and 306,000 royalty a year each: one of twelve, two to a town, would lose 1.5 M and take in 3.4 M, so it sells; an owner of three of five, with one rival in each of its two towns, would lose 3.5 M and take in 0.6 M, so it keeps.
- **R12 [User, form Draft] The royalty** is 50 permille of what a workshop makes by the method, counted at the usual price and paid each week beside the wage on output, after wages and upkeep. What a workshop cannot pay that week is lost, as with its wages, and never becomes a debt **[Review 2]**. The old way stays free for everybody: a patent never takes a good off the shelf that was there before. A workshop that already runs the method when a right begins or when it changes hands may go on and pays. The state's own mines are never shut out; they pay too.
- **R13 [User, form Draft] The end.** After 5 years the right ends, the state's as well, and everybody in the nation uses the node free of charge. From then on every nation that has not finished it gets a tenth of its points each year for nothing, in nobody's name. If a holder closes or goes bankrupt, the state holds the right until its end.
- **R14 [User, form Draft] Abroad.** An owner in a nation without the node may buy its use for its own workshops from a holder that sells: an entry fee of a tenth of what the node costs, then the same royalty. **[Review 2]** The royalty ends with that right; the use stays. Of several sellers it takes the one where fee and royalties together cost least, then one with the same coin, then the lower number. If the two have different coins, both payments go through the exchange, within what it can change that week, and the buyer pays its fee. The entry fee is paid whole or not at all; if the exchange cannot, the buyer asks again at its next review. What it cannot change of a week's royalty is not owed. When the buyer's own nation finishes the node, the royalty abroad ends and the right of the place counts from that day.

**Quality**

- **R15 [User, form Draft]** Every owner has a **level** in each trade: the share of its workshops' output that comes out one grade higher. It adds to what a specialty and a quality aid do, by the same step in production. The limit is 100 permille in era 1 and 100 more with each finished node of the trade. The poorest material still sets the highest grade, as today, so fine goods need both knowledge and good material. Coin metals have no level. The level belongs to the owner: a workshop that is sold takes the level of its new owner.
- **R16 [Draft]** The level rises with the points of quality projects and never falls. Whoever is behind learns faster, by the rule of Capitalism Lab: points times 1 + (highest level in the world - own level) / highest level.

**The numbers** (all in config or data):

| Number | Placeholder | What it is meant to give |
|---|---|---|
| Work of a house | 100 points a week and level, for 20,000 coins | about the weekly profit of a small workshop, such as a mill |
| Growth that an owner expects | the whole trade after 15 years (`adoption_years`), evenly | over a right of 5 years a sixth of the others pays, on average (R8) |
| Points of a node | era 2: tools 80,000, others 25,000; era 3 half as much again, era 4 double | with three houses at work in a nation: the first node after 5 to 8 years, era 2 entered about year 15, its last nodes about year 25 |
| Extra for the time | none, 5%, 15%, 30% for 1, 2, 4, 8 years | patience pays, but only at the end |
| Quality | 25,000 points for 100 permille | about 8% more for goods of middle grade, since the next grade sells at 1.8 times the price (food: 2.5 times, but few buy it); it costs as much as a node of era 2 |
| Right, royalty | 5 years **[User]**, 50 permille | **[Review 2, worked out again]** At base prices and full work a workshop gains 1.6 to 3.7 M coins a year by the new way in most trades (median of its types; specialty 5.9 M, vehicles 8.3 M), and a node of era 2 costs 5 M. So by R8 one workshop of its own is about enough to draw an owner (two in minerals), and two for tools, whose node costs 16 M. Another workshop owes 280,000 to 530,000 a year in most trades; an owner without one of its own would need 13 to 43 others, for tools 79, and so hardly ever researches. In play workshops run and gain less, so more are needed |

A trade in which no private owner has a workshop will hardly draw one, and power, which has none before era 3, never will. That is what the state's part is for (R7).

### 7.3 Goods that do not exist yet

- **U1 [Draft]** A good has three states. **Unknown:** in no list, not founded, not planned, not placed at the start. **Known:** it may be made, where the nation has finished its node or an owner has bought the use abroad (R14). **In trade:** the week after the first unit stood on any shelf in the world, households everywhere begin to want it. A good made to order (cart, furniture, wagon) never stands on a shelf first; it is in trade the week after the first open workshop that makes it exists.
- **U2 [Draft]** Until then its price stays at the usual price and no town asks for it. So no price climbs for a good that nobody can sell, and the first maker finds a world that wants it.
- **U3 [Call]** Merchants start with the best vehicle whose good is *known*; the rule for it exists and reads what is loaded (`merchants.era_start_vehicle`). The wagon is an era 2 good.

### 7.4 A workshop changes its method

- **M1 [Draft]** Every workshop has a method, the era of the recipe it runs. Except for the player's, it looks at its method once a year, in the week that fits its number, so that the reviews and the purchases are spread over the year.
- **M2 [Draft]** It weighs every method that its owner may use at that place (R10 to R14), older ones too, with today's prices where it buys and sells, its owner's habit with aids, and the royalty. An entry fee still to be paid counts as part of the cost. A method is out when the shelves within reach do not hold four weeks of every input it cannot run without. So an owner whose fuel has failed may go back to the old way. A mine of a coin metal counts only what its right lets it dig **[Review]**: under a full quota the new way brings it nothing.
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
| Customary (3 in 10) | as above, and a quarter of its trade in its nation already does it, or the right to it has ended there |
| Thrifty (2 in 10) | the gain repays the cost within 2 years, without the aid it never buys, and from its own coins, never with a bond |

  Under all three, the new method must itself be in profit: a present method in loss counts as 0, so a smaller loss is no gain **[Lead 12-29, from the review of package C]**.

- **M7 [Draft]** The owning group pays, from what it holds above its reserve, with company bonds if its habit allows. A workshop without a group pays from its own cash and counts as calculating. A change that cannot be paid whole does not begin. Three years pass before the next change of the same workshop, except back to an older method when an input has failed.
- **M8 [Call]** The new method runs from the next week. Level and quality stay. What the new recipe does not use is put up for sale. A crop in the field stays: every crop and its seed are the same in all eras. A workshop that is seized, closing or under auction does not change.
- **M9 [Draft]** The state's ore mines follow the same rule from the coins of their own enterprise, as calculating owners. The state orders nobody.

### 7.5 New workshops

- **N1 [Draft]** An owner who founds a workshop (investor, player) picks the method that earns most among those it may use there, royalty counted. A type older than the era needs the machines of M3 as well; otherwise founding would be cheaper than changing. **[User 12-27]** What the state founds with its own money (subsidised workshops, farmland) takes the newest method its nation has finished and buys the machines from the same money, if they are to be had; otherwise it starts with the type's first method. It pays the royalty like everybody, and a patent that is kept shuts it out as well. A farm that a noble house builds (G6 of the dispositions design) follows the same rule by what its owner, a private enterprise of the place, may use; the machines belong to the price that the house pays **[Review 2]**.
- **N2 [Call]** Planning is kept per market cell *and* recipe, so that the old and the new bakery of a town each have their own plan. This also settles the open point of 12-26 (hunting lodge and butchery both sell meat). It is the one change of this design that era 1 feels, so it is built and shown on its own.
- **N3 [Draft, Review] Makers of machines.** A workshop whose method makes a machine good beside something else is founded for the machine good alone, and runs for whichever of its goods the market wants more **[User 12-29]** "추천안대로 바꿈". Unsold machines pile up and their price falls. A founder counts what else it makes only while less than 26 weeks of it lie unsold. At the yearly look (M1) the good it does not run for counts at no more than its market takes of it, under the same limit of 26 weeks.

Why N3 is needed: the toolsmith of era 2 makes 12 hand tools and 6 mill gears in one run, and no method of era 2 uses hand tools. Today its plan is the average over both, so with hand tools unwanted it would run at a third just when gears are wanted most, and an investor founds no second one while hand tools lie unsold. With N3 it runs for the gears. Where hand tools are wanted and few gears are, it runs for the tools: first N3 had it run for the gears alone, so by the figures it would nearly stand still there, and its owner would go back to the older method and forth again every few years. (Building sites will buy hand tools for farmland and mines, BM1 of the building race; that demand comes and goes, so the rule stays.) With hand tools worth nothing it still earns 17,500 a week at base prices, and a new one (500,000) pays for itself within seven months.

### 7.6 Usual prices follow the cost of making

Each good has one base price for all eras. It pulls the market price (2% a week), sets part of the wages, and an investor builds only at or above it. If goods become cheaper to make and the base price stays, the market is pulled up for ever and, once prices do fall, nobody invests again.

- **P1 [Draft]** The **usual price** of a good is its base price times a cost figure, 1000 at the start of era 1. Once a year the figure moves by three tenths of the way toward the average cost of the methods in use, weighted by what they make. The figure of a good nobody makes that year stays. A run with two outputs has one cost, and both goods get the same figure from it.
- **P2 [Call]** The cost of a method is its inputs and aids at their usual prices, plus what a run of the type's first recipe leaves above its inputs at base prices, over what the run makes. The second part is the same in every era: the same hands, the same building. So wages per run stay as they are while goods get cheaper: people gain because bread falls, not because wages rise. A royalty is left out: it is paid from the gain of the new way, and it ends.
- **P3 [Draft]** The usual price is used by the pull on the market price, the wage on output, the investor's gate, the worth of a workshop and the state's view of what is dear. How much households want at a price still goes by the old base price. So cheaper bread is eaten more, and the coins that are left buy other things.
- **P4 [Call]** The figure is one for the world, is stored as an integer per good, and is never under 100.
- **P5** It looks at methods only, never at money. The price index still follows money only. **D10 holds.**
- **P6 [Draft, Review]** Solith and argen keep their base price, whatever a mine costs. Their price stands against the mint's fixed par: if it fell with the cost, each year's quota would shrink (`economy/mining_rights.rs:353`), and an era would reach into minting. DEC-147 holds.
- **Open:** jewellery and plate are made of these metals and are kept as treasure. By P1 their price falls too (jewellery to a little over half in era 4, about 48,000, with metal for 20,000 in it). Whether a treasure should lose value that way is looked at in the balancing.

### 7.7 The first aether

- **A1 [User 12-27]** Only the state digs aether, as it does ore. DEC-055 stands, and so does the mark in `facilities.csv`. The mine stands only on a vein: 4 villages in the small world, two in each nation; 43 in the large one, in 18 of its 25 nations. Solith and argen stay with private owners who buy the right (DEC-147).
- **A2 [Draft]** When a nation has finished power, era 3, and has a vein but no aether mine, the mine comes first among its projects of the new year, before roads, harbours and all other works. **[Review 2]** Only farmland goes ahead of it, while the nation is short of necessities. As long as a site is permitted and the mine cannot be paid yet, nothing but farmland is started; without a permitted site the rule rests. It is a type new in this era, so it needs no machines (M4). Without this rule era 3 would never start: today a state opens a mine when its ore is dear, and aether that nobody asks for yet is not dear.
- **A3 [Draft]** Later mines follow the rule for ore: when stone is dearer than usual. The state sells the stone on the market like ore, at home and abroad.
- **A4** From there the chain goes on by itself (5.1): a refinery follows where stone lies on the shelf, workshops follow where fuel does. One mine feeds about three refineries, and these about 70 workshops. A nation without a vein buys stone or fuel.

### 7.8 Those who are left behind

The research recommended switching the old closing rule on again. Its own record speaks against that: with it, 38 to 90 of about 500 workshops were left after 30 years, whether it closed after 2, 3, 5 or 10 years of loss (DEC-120, measured in November on an older economy). Losses are common for other reasons. So:

- **X1 [Rec E8, form Draft]** The general rule stays off. A private workshop is **left behind** when it lost money three years running, and either uses an older method than half of its trade in its nation, or its market can use less than 300 permille of what it can make: what the last quarterly forecast wants from all makers of that recipe at that market, over what they can make, before the forecast's least plan.
- **X2 [User 12-27]** It closes at the end of that year in the way of DEC-120: its goods go to its owner, its cash to all who hold shares of it. It does not turn into another trade. Plots are few, so the next owner founds there what the place wants, and that is how a town renews itself. Two things are new work **[Review 2]**:
  - *The plot* **[User, after the review]**. Today a closed workshop keeps its plot for ever (DEC-128). From now on the plot is for sale from the day of closing. It stays its former owner's until then, but the owner cannot refuse: whoever founds next at that place takes it before any other free plot and pays the day's land price to the former owner instead of the households. Of several the one closed longest goes first. The former owner may found something else there and then pays the building only. A tile it stood on comes free in the same way. This holds for every way of closing.
  - *Not free yet.* A workshop with a loan, an unpaid bill, an open contract, a crop in the field, or a debt its owner cannot cover waits, as today. From the day it is due it takes no new loan and no new contract, and it closes in the first week it is free. Nobody has to pay its loan for it: the loan runs 26 weeks, and if it stays unpaid for more than four, the bank takes the workshop and auctions it, as today. Then the buyer decides anew (DEC-125).
- **X3 [Draft]** By this rule at most one workshop (`closures_per_place`) closes at a place in 52 weeks, the greatest loss first, so that a farm village does not lose its work at once.
- **X4 [Call, Review]** The player's workshops are never closed by these rules. They count in every share (M6, X1). A workshop bought out of a bankruptcy may change its use, as today (DEC-125).
- **X5 [Call, Review 2]** A closed row does not stay in the table for ever. The next founding anywhere takes the row closed longest, once it has been closed for two years, its plot is sold and nothing refers to it any more.

### 7.9 State, guilds, banks

- **S1 [Call]** The duty to use aids and the subsidy for them follow the method in use.
- **S2 [Call]** Licence fees and similar charges keep the data's base price.
- **S3 [Call]** A bank values a workshop by the method it runs.
- **S4 [Call]** No new guild is founded for new kinds of goods here; that belongs to the guild design. Guilds and banks do not research.
- **S5 [Call]** Royalties are ordinary income: of the treasury, or of a group, where they count for tax, dividends and share price. For the workshop they are a cost, so its worth and its share price fall by what it pays. A group issues no shares of its own: what it gets reaches its owners through its payout, not through a share price **[Review 3]**. What the treasury gets is income of its own and not tax: it does not raise the bond limit, which follows expected tax **[User 12-22, Review 2]**.

### 7.10 Statistics

- **T1 [Draft]** For each nation and era: the share of workshops with that method, and the share of output. This is the curve the player watches.
- **T2 [Draft]** Price index and real output get a new basket two years after the first nation enters an era, joined to the old series in that year, so that growth from new goods is seen. Today both keep year 2 for ever.
- **T3 [Call]** The price history counts every consumer good from the start, unknown ones as empty, so that its length never changes.
- **T4 [Draft]** For each nation: the bars and their givers, the rights with their holder and end, royalties paid and received (a kind of payment of its own in the books), and the average quality by trade.

### 7.11 Starting in a later era; scenarios

- **B1 [Rec E9]** A free game chooses its first era. Every node up to it is finished everywhere without a right, its goods are in trade, and its methods are in use in every workshop; usual prices start at the cost of that era, and the nodes of the next era are open. Levels of quality start at 0. **[Review]** In era 3 or 4 aether mines of the state stand on veins from week 0, spread as other mines are; refineries and stocks of fuel come from the start's own sizing, like those of every input. A workshop on a continent where nobody makes its fuel starts with the newest method that needs none. **Open:** whether that fuel is enough for the 47 types that burn it in era 3; it is the first check of such a start.
- **B2 [Call]** The scenarios load `last` = 1: no tree, no research house, no quality research, no change of era.

### 7.12 What the player does and sees

- **C1 [Draft]** A command to change the method of an own workshop, at the price of M3, under the same limits, whenever it can be paid. The habit does not bind the player.
- **C2 [Draft]** The workshop's page shows its method, what a known newer one would earn and need, and what is missing: "26 mill gears, 9 on the shelf at Aurelia City 1-1".
- **C3 [Draft]** Lists hold known goods only. Trade screens need nothing new: gears, fuel and paper are goods.
- **C4 [Draft]** Commands of research: found a research house, start a project (what, how long), break it off, keep or sell a right, buy a use abroad. The player follows the same rules as every owner and has no say in what the state researches.
- **C5 [Draft]** A research screen: the tree of the nation by eras, each node with its bar, its givers, its holder and the year the right ends, what it opens and what it would bring; beside it the own level of quality by trade against the best. News tells of a finished node, a patent kept or sold, and an era entered, at home and abroad: "In the Borealis Kingdom a company holds the right to glass."
- **C6 [Call]** Names of all later goods and types exist in the client, except that of the transmutation works.

## 8. What changes in the engine

| Part | Change |
|---|---|
| `fes-data` `database.rs`, `defs.rs` | `FacilityDef.recipe` becomes `methods`, up to four; `def.method(era)` gives the recipe. With the field gone, the compiler lists every reader |
| `eras.csv`, new `research.csv` | new columns `machine_good`, `machine_units`; one row per node: trade, era, points, what comes before. The loader refuses a circle and a node without a method |
| New `agents/eras/` | `TradeState` (what is in trade), `MethodReview` (M1 to M9), `LeftBehind` (X1 to X3) |
| New `agents/research/` | `ResearchTree` (points by nation, node and giver; what is finished), `ResearchHouses` (a table of its own, not a facility type, since a house has no recipe), `ResearchChoice` (R8), `StateResearch` (R7), `Rights` (holder, kept or sold, end, uses bought abroad, royalties), `QualityLevels` (R15, R16). One question, `may_use(owner, nation, node)`, is asked by review, founding, player and lists alike |
| `FacilityTable` | two columns: `method`, `method_turn`; the years of loss are there already; `recipe_of(db, f)` is the one way to a workshop's recipe |
| `agents/investment.rs` | the profit of a recipe at a site moves into a type of its own, used by investor, review and player preview alike |
| `agents/production/first_costs.rs` | machines beside seed and right: the same quote, the same purchase |
| `agents/production/lines.rs`, `lines_cache.rs`, `job/output.rs` | the method joins the key of the cached lines and of the copy for twins; without it a changed workshop would go on with its old lines. Every output gets its next higher grade, and the owner's level joins specialty and aid in `plan_output`; the royalty stands beside the wage on output |
| `agents/demand_forecast.rs` | plan per cell and recipe; its list of makers is already kept that way. Makers of machines run by whichever of their goods is wanted more (N3) |
| `MarketStore` | `good_usual_price` beside `good_base_price`; `good_base_demand` is 0 until a good is in trade; four readers that go to the data directly are moved to it (`agents/order_system.rs:545`, `agents/demand_forecast.rs:49`, `agents/merchants/needs.rs:115`, `agents/requests/town.rs:65`) |
| New `economy/usual_prices.rs` | P1, P2 |
| `agents/state_projects.rs` | a project of its own for the first aether mine (A2) |
| `agents/facilities/closing.rs`, `agents/land.rs`, founding **[Review 2]** | the plot comes free and is sold for the former owner (X2); a workshop that is due waits without new loans or contracts; closed rows are used again (X5) |
| `economy/settlement/exchange.rs` **[Review 2]** | used as it is, for fees and royalties between two coins (R14) |
| `stats/journal.rs` | a new kind of payment: royalty |
| Statistics, views, client | 7.10, 7.12 |

## 9. Saves, determinism, cost

- **Saved:** per nation and node the points of each giver (until the right has ended), whether it is finished, the right with holder, kind and end; the houses with their projects; the levels of quality; the uses bought abroad; the node the state works on; per base good "in trade" and the cost figure; per workshop method, turn and whether it is due to close. A save in the week of a change holds no half state: decision, payment and change happen in one step.
- **Same result with one or eight threads:** research, rights, reviews and figures run on one thread in index order, in integers. No random draw is added.
- **Coins:** building work and research pay go to households, machines to their sellers, royalties and entry fees to the holder, the exchange's fee to where it goes today. Nothing is created or lost.
- **Cost:** a review costs one profit calculation per usable method and workshop a year, and a choice of research one per node and group a year, both spread over 52 weeks. The extra cells are the real question (step 1).

## 10. How we know that it works

| Check | Wanted |
|---|---|
| `last` = 1 | the whole existing suite passes without a changed number |
| `last` = 4, no node finished, small world, 5 years | coins exact; bankruptcies, supply of necessities and prices as sound as with era 1 |
| Era 2 in the small world, 40 years, three seeds | first tenth, half and four fifths of the workshops reached in that order and years apart; never more than a fifth in one year; consumer prices fall by at most 3% a year on average; supply of necessities never lower than before the first node; coins exact |
| Research in the same runs | the first node finished between year 5 and 10; at least half of the nodes of era 2 held by private owners; both keeping and selling occur; a holder earns back what it paid in more than half of the cases; no nation without a single finished node after 25 years; royalties paid equal royalties received |
| Eras 3 and 4, small world, started there and reached by play | the aether chain starts in every seed; no trade stands still for want of fuel for more than a year |
| Tests of the rules | first toolsmith needs no gears; no gears, no change; two changes at a place and no third; change back when fuel fails; the largest giver gets the right, and the state never overtakes a private giver who is still at work on the node; a node filled by the gift alone is free at once; an unpaid royalty leaves no debt; a royalty across coins is paid through the exchange or not owed; the plot of a closed workshop is founded on again and its former owner is paid; a workshop with a loan waits and takes no new one; after many closings and foundings the table of workshops is no longer than before; a kept patent stops a neighbour's new way and not its old one; the right ends on its day; a workshop sold keeps its method; the level of quality never lifts a good above its material; a good nobody makes stays at its usual price and in nobody's wish; saves in each stage reload to the same bytes; one and eight threads agree |

If prices fall too fast, the levers are, in this order: `changes_per_place`, `machine_units`, the points of the nodes. Not money.

Every run over years needs the user's yes first, in the small world too **[Review]**; so does a run of the large world longer than a few weeks. All numbers above are targets of the balancing and stand in config; the user need not fix them.

## 11. Order of work

1. **Loading.** Methods per type, `last`, closed goods, `recipe_of`; nothing opens. Then measure the large world for a few weeks: time and memory with 2 and with 4 eras. **Here it is decided whether free mode starts with four eras or two.**
2. **Methods.** The column, lines and plans per method, the shared profit type, the command of the player. Tested by setting methods by hand.
3. **The change.** Reviews, machines, goods in trade, usual prices. Tested by setting nodes finished by hand.
4. **Research and rights.** The tree, houses, the state's part, choice, patents and royalties, uses abroad.
5. **Quality.** Levels, and their step in production.
6. **Aether and those left behind.**
7. **Statistics and client.**
8. **Balancing** of era 2 in the small world, then of 3 and 4.

Steps 1 and 2 change no result of era 1 and touch many files that the approved packages also touch (dispositions, guilds, splendour, building race), so they are best done **before** those. Steps 3 to 8 belong **right before the balance patch**, together with them. **[Call]**, the lead decides.

## 12. Where it meets other approved designs

- **DEC-137** (only era 1 is loaded into a world) is superseded for free mode; the scenarios keep it. **[Review]**
- **DEC-128** ("A closed facility keeps its plot") is amended by X2 for every way of closing. **DEC-120** stays off as a general rule; X1 is a rule of its own that uses its way of closing. **[Review 2]**
- **DEC-055** (state enterprises hold strategic goods) and **DEC-125** (a change of use only after a bankruptcy) stand. **[User 12-27]**
- **The industry structure design of 11-14:** "shared by everyone in a scenario" gives way to E3. Of its two upgrade tracks quality is settled here and in another form (research of the owner, not parts built into a workshop); the output track stays open.
- **Guilds, names of origin** (`plans/2026-12-27-regional-guilds-opinion-hedge.md`, Q-s): "a recipe of the loaded era" must become "a method the nation has finished", since all eras will be loaded. Its fee for the use of a name is not a royalty of research; the two need different words on the screen.
- **Dispositions:** no new disposition and no new byte. The aid habit does the work. Farms of noble houses (G6): N1 says which method they start with, and their payback counts that method's profit. **[Review 2]**
- **Building race:** its line 241 says that a mod's switch stands in the save "as the era does". From now on that is true: the era is in the save. **[Review 2]** Its three further candidates for the state's plan (BC5: temple, wall, checkpoint) come after farmland and the first aether mine (A2). Mines and farmland there buy lumber and hand tools week by week (BM1, BM2). So "can be paid" in A2 means that the whole price lies above the state's target when the site begins; a site that waits for wood or tools keeps its turn until BM4 gives it up.
- **"Base price" in those designs [Review 2]:** where something is *paid or stored* by it, the usual price is meant (the limit of BM2, the poor chest of BK2), or the limit would grow loose while goods get cheaper. Where it is a fixed *measure of worth*, the price in the data stays (splendour SP1 and BK5, the price of a work and its bill BM1).
- **Merchant exits:** the forms of company by era stay open.
- **Art (Codex):** a picture of the research house, and the icons of the tree that `Docs/assets/asset-worklist.md` (D-7) holds back for this design.

## 13. Risks

- **Machines stay scarce.** One toolsmith makes six gears a week, and a workshop also uses up about one a week as an aid. What speaks for the change: at base prices the aid stops paying when a gear costs about 4 times its usual price (median of 43 types), while a change still pays for itself within 8 years at about 24 times (median of 53; the lowest, the goldsmith, at 1.4). So when gears are short their price should rise until they go into changes rather than daily use, and draw new toolsmiths by N3. **This is worked out from tables, not played.** The check over 40 years shows it. The lever is the recipe: more gears and fewer hand tools, which would otherwise pile up unsold.
- **Too much food.** When all farms change, far fewer are needed (the research, 2.4). They close and their plots go to others, one a year and place (X3), but people in farm villages may still lose income faster than towns take them in. This is the largest unknown of the whole design.
- **A rush in the first year.** Several investors may found the same new workshop on hope. That happens today too; there is no brake for it here.
- **Too few researchers.** A nation has two companies and the enterprises of its towns, and most of these are poor. What draws an owner is the gain of its own workshops, and one or two of them are enough at base prices **[Review 2]**; what stops it is the first year's pay, about a million coins for one house. A trade whose owners cannot pay that falls to the state, which works at its own pace. A right of 5 years brings half as much as one of 10. The levers are, in this order: the pay per point, the points of a node, the "twice the cost" of R8, the state's share.
- **Quality first.** Quality pays at once, a node only years later, so owners may take all quality first. The limit of 100 permille per era ends that.
- **A trunk that is kept.** If a private owner keeps tools, era 2, only its own toolsmiths make gears and all other trades wait. Gears may come from abroad, others who gave a tenth may make them, by R11 it sells unless its rivals sit in its own markets, and after 5 years the right is over. If the runs still show a standstill, one way out is that the trunk nodes (first column of R2) may only be sold, never kept. That would narrow the patent the user allowed in words, so it is taken only by the user's decision.
- **Coins gather at holders.** Royalties flow from many workshops to few groups, and since R8 counts own workshops, the owners with most of them win most rights **[Review 2]**. They leave again as dividends, wages of research and new workshops; the runs watch how much lies still.
- **The first nation stays first.** It researches with the most money. R9, R13 and R14 pull the others along; if that is too little, the gift of R13 can start earlier.

## 14. Left to the builder

Names of types and files, the layout of the save sections, how the skipped cells are marked, the exact arithmetic of P2 for recipes with two outputs, how everything kept by row number starts anew when a row is used again (X5), texts of the news, and the grouping of commits. Any rule that turns out impossible goes back to the planner.

## 15. The questions that are the user's

**Answered on 2026-12-27.** The three points that were asked again and research itself: section 17. The others by the approval; they are written out so that they can be taken back.

| Question | Answer | Other options |
|---|---|---|
| How fast do eras come? | the first new way after about 10 years, spread over about 15 | faster (prices fall quicker), slower |
| How many workshops of one town may change in a year? | a small number (2), as a backstop | no limit |
| May a game start in a later era? | yes | no |
| Do prices follow the cost of making? | yes, and no money is added against the fall | base prices stay |

**What I filled in for the research.** The user's words left these open. Approved on 2026-12-27 except F2, which the user set.

| # | Point | In this design | Other ways |
|---|---|---|---|
| F1 | Who gets the right when several gave points | the largest giver; whoever gave a tenth uses it free (R10) | royalties shared by points |
| F2 | How long a right lasts | **settled by the user: 5 years**, before the balancing. For the state as well; then free in that nation (R13) | the state's royalty never ends |
| F3 | How much a royalty is | 5% of what is made by the new way (R12) | a yearly fee per workshop |
| F4 | What the state researches | what nobody works on, first what most others wait for; elsewhere it helps without overtaking a private owner who is at work on it (R7) | the state competes for every right |
| F5 | How the backward catch up | faster points, a use bought abroad, and a gift after the right has ended somewhere (R9, R13, R14) | no gift: who does not research stays behind |
| F6 | What a patent may not do | it never bars the old way and never the state's own mines, which pay (R12) | it bars the good itself |
| F7 | Whose quality it is | the owner's, in all its workshops of a trade (R15) | the workshop's, sold with it |
| F8 | When a workshop left behind closes | after three years of loss, one a year and place (X1 to X3) | at once; no limit per place |

## 16. Small points settled after the approval

All **[Call]**. The first three were found while planning, the others by the review or while writing the research.

| Point | Settled |
|---|---|
| Gain of a new method that makes more (M2) | It counts no more sales than the market takes. A market that already has enough gives nothing for a bigger harvest, so not every farm of a full region changes |
| An owner who would change but finds too few machines (M3) | The missing number shows as demand at the nearest market that carries them, so that their makers plan for it |
| A change back after an input failed (M5, M7) | It is never refused for rest or for lack of a place, but it takes one of the year's places |
| Two givers with the same points | The lower number holds the right; the state comes last |
| A nation that declines | A finished node is never taken back |
| A royalty that cannot be paid **[Review 2]** | It is lost that week, like wages (R12). Making it a debt would be a decision of its own (overdue-interest design, section 3) |
| A house that closes or is seized | Its project ends, its points stay in the bar in its owner's name |
| The shares of a holder are bought | The right stays with the group; only a group that ends loses it to the state (R13) |
| Nations without the player | All nations follow the same rules; what a state researches is a rule (R7), nobody decides for it, and the player's own has no privilege |
| A place outside every nation | It uses, free of charge, what every nation has finished |
| Highest level of a workshop | One number for the whole world and all eras, as today (`facility.max_level`). `facility_level_cap` in `eras.csv` is read only when a world is laid out. If eras ever differ in it, the method of the workshop decides |
| What a save must tell before the data is loaded | Its header holds the data hash; the client finds the pair of eras that gives this hash. No pair fits: refused, as today |

## 17. The user's answers of 2026-12-27

**[User 12-27]**, in the user's words, then what they change here.

| # | Answer | Where it is now |
|---|---|---|
| Q1 | "국가 전략 자원은 국가만 캠." | E7, A1 to A3 |
| Q2 | "시설을 바꾸려면 문을 닫아야함. 한정 지역 내에서 문을 닫아야 순환이 이뤄짐." | E8, X2, X3. Read as: another trade needs a new workshop; a new method for the same goods is building work and does not close the workshop (M3) |
| Q3 | "시대와 연구는 민간과 국가가 병렬로 이뤄짐. 국가 주도 연구는 해당 연구트리에 포인트를 더해주며 기술 발전을 가속시킴. 그러므로 그 국가에서 연구가 됐다면 국가지원이라는 설정에 맞게 국가의 자산으로 살 수 있음." | E3, E11, R6, R7, N1 |
| Added | "연구는 민간이 주도적으로 이루고 연구의 성과는 직접적으로 이익을 얻어야만함. 그 예로 국가가 완성하면 국가는 해당 연구를 사용하는 시설로부터 로열티를 얻거나 하는 방식임, 민간이 완성하면 민간은 특허권으로 같은 상품을 생산하지 못하게 일정기간 독점하는 특허를 갖거나 로열티 판매의 수입이 생김. 연구 시스템은 품질도 향상됨. 연구 방식은 캐피탈리즘 랩을 중점으로, 테크트리는 문명 시리즈를 참고함." | E6, E10, 7.2 |
| Form | "추천안으로 설계", to the choice of three ways in section 6 | way 2: R1, R15 |
| Approval | "권리권 행사 기간은 5년으로 함. 선 밸런싱임. 이 외에는 승인함. 상위 세션에 설계 검토 받음" | R10, R13, F2. 5 years is a value set before the balancing, which may still move it. Everything else stands. The lead session reviews the design |
| Plot | "전 주인 몫으로 팔림 (추천)", chosen from three: sold for the former owner, back to the households for nothing, or bought by the households at once | X2, section 12 (DEC-128) |

Sources for the two models, read on 2026-12-27: Capitalism Lab (`www.capitalismlab.com`: technology research, new product research list, tech-focused AI companies): a project runs 6 months to 10 years and a longer one gives more; whoever is behind gains more; who finds buying cheaper than research buys the technology; new products have others before them; quality comes from technology and material together. Civilization VI (fan sources): a tree by eras in which each node names those before it.
