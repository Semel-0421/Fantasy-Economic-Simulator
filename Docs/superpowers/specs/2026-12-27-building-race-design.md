# The building race: temples, walls and castles, and works that buy their stone (design)

Date: 2026-12-27. Status: **approved by the user on 2026-12-27** (second version, the temple by D25 and D26). Implementation plan: `../plans/2026-12-27-building-race.md`. Korean copy: `2026-12-27-building-race-design.ko.md`.

It extends `2026-12-27-splendour-and-voice-design.md` ("the splendour design", rules SP, SR, SV, SB) and leans on `2026-12-27-participant-dispositions-design.md` ("the dispositions design", rules I, N, G) and `2026-12-27-regional-guilds-opinion-hedge-design.md` ("the guild design", rules RB, DC, VF). All three are approved. Documents only until the balance patch stage.

Marks: **[User date]** the user said it. **[Draft]** a rule proposed here. **[Call]** a technical or small choice of the planner. Every number is a placeholder in a data file, set in the balancing. Code was read at `a14441cf`; nothing was run.

## 1. Intent and why

A lord should be known by what he builds. One raises a temple because his people grumble, one a wall and a checkpoint because he wants his tax, one a castle because his neighbour has one. The choice shows his character on the map, and rivals answer it.

The second half of the wish is the harder one: building has to be **part of the economy**. Today a work is a sum of coins handed to the households of a place. No stone is cut for it. In this design a building is a customer: it buys stone, brick and lumber, hires hands, needs upkeep, and changes tax, trade or voice, which pays for the next one.

## 2. What the user decided

| # | Words | Date |
|---|---|---|
| D24 | "위엄에 시설 건축 경쟁도 포함시키자. 성향에 따라 주민의 불만을 잠재우는 신전을 지을 수도 있고, 세수를 늘일 성벽과 검문소를 짓는다던가, 위엄을 높게 올려주는 영주의 별장이나 성 증축같은 것도 생기는거지. 이런 건축, 토목사업도 유기적으로 연결 될 수 있도록 방안 생각해서 정리해줘" | 12-27 |
| D25 | "신전은 차후 확장 패치로 만들 계획임. 그리스의 12주신 만신전과 각자의 신을 모신 신전에 따른 부가 효과를 넣을 기획임. 이건 모드로서 작동하게 만듬. 모드가 꺼져있을 때 신전은 유럽의 교회처럼 커뮤니티 겸 사회안전망 역할을 겸하는 용도로서만 기능함." | 12-27 |
| D26 | "그리스신은 예시임 우리 세계관에 맞는 신을 넣을 것임" | 12-27 |

Earlier words that bind this design: households have no say in policy (D15); discontent cuts what is collected, in proportion (D16); no order without a reward above the prices around (D19); nobles and royals rule their place (D4); the royal house puts the state first (D7); nothing touches money growth, the base rate, minting or the bond rule (D10); a trail is a back way that pays no toll (12-22).

## 3. The picture

```
                       ┌──────────── orders on the board ◄── what the market lacks
                       ▼                                          │
 lord's purse ──► BUILDING SITE ──► stone, brick, lumber ──► makers ──► wages
     ▲                 │
     │                 ├──► wages, jobs ──► households ──► less discontent
     │                 ▼
     │     temple ......... discontent falls ──► more tax ──┐
     │       its chest .... bread for the poor in bad weeks │
     │     wall ........... tax comes in in spite of it ────┤
     ├─────checkpoint ..... no more toll-free back way ─────┘
     │
     └──── villa, castle .. splendour ──► voice in tolls and licences
                                └──► the rival builds too
```

**The world.** Every house writes its name in stone. The gentle write it over a temple door, the greedy over a gate, the vain over their own. Nobody asks which was needed. **[Draft]**

## 4. Goals, non-goals, anti-goals

**Goals.** A lord's character can be seen on the map. Every building does one clear thing. All public works, old and new, buy their material on the market. Building is a second field of the splendour race.

**Non-goals.** War, sieges, garrisons. Gods and what they give: they come later, as an expansion that is a mod (8.10). Tithes: nobody is forced to give. Town houses of merchants. Loans for castles. New building of workshops by the same way (open point).

**Anti-goals.** A temple that makes a hungry town content without feeding it. A castle that takes the stone from the road. Splendour by paying oneself a high price. A toll without a way round it. A circle in which buildings pay for ever more buildings. Any new coin.

## 5. How it works today (what the change touches)

- **Works buy nothing.** State works (farmland, mine, harbour, highway, road) are paid at the start, whole, as coins to the households of the place (`agents/state_projects.rs`). Paving upkeep is a weekly wage (`agents/roads.rs`). The approved plan for lords' roads and farms copies this (G4 to G6). New workshops and their enlargement pay the same way (`agents/investment.rs`, `commands/facility.rs`).
- **Nobody but households buys building stone.** No recipe takes cut stone or brick, and no rule reads their tag `capital`. Lumber goes to joiners, toolmakers, coopers and cartwrights.
- **So one reason in the approved splendour plan is not true yet.** Decision S-c leaves stone out of the show because the race "would bid for the stone of works and workshops". No work buys stone today. With this design it does, and the decision stands on its reason.
- **What a work already has** (`world/works.rs`): kind, tiles, holder, duty of upkeep, condition from 1000 to 0, and a level by counting the finished works of a kind at a place. That is nearly all a temple or castle needs.
- **Tolls.** A toll is due where a *road* leads into another territory. Whoever comes over open land pays nothing (tile design, 7.5). Off the road the danger is four times that of a road (200 against 50 permille a week).
- **Discontent** (guild design, 8.5): want, burden and work make a figure from 0 to 1000; half of it, in permille, is lost to the tax collector.
- **Alms exist already** (DEC-127). What the lower four fifths of a place's households cannot pay of the week's necessities, its top fifth pays, up to 2% of what it holds a week. It works week by week: nothing is put by in good times, and it pays for bread, it does not bring any.
- **There is no temple, wall, castle or checkpoint** in the engine or in the game design document, and no religion in the setting. The temple is a new thing in this world.

**Not measured:** how long a house saves for 500,000 silver; how much stone is cut today; how much cargo comes over open land.

## 6. What history offers

- **Walls that collect.** The wall of the Ferme générale around Paris (1784 onwards) was built to make goods entering the city pay their duty, not for defence. Its gates were burned in July 1789 ([Wikipedia](https://en.wikipedia.org/wiki/Wall_of_the_Ferme_g%C3%A9n%C3%A9rale)). For English towns an essay argues that collecting tolls and stopping smuggling may have mattered more for walls than attack ([Gatehouse](https://www.gatehouse-gazetteer.info/murage/muressay.html)). So a wall brings tax *and* anger, as here.
- **Toll for safety.** German lords sold safe passage and had to make good what robbers took; Japan's barrier posts watched the roads and some domains taxed goods at theirs (own research note of 12-25).
- **Houses built against each other.** Christopher Hatton modelled Holdenby on Lord Burghley's Theobalds ([Holdenby](https://thegardenhistory.blog/2023/10/07/holdenby/)). Both men built to receive the queen, that is, to be heard.
- **Palaces feed a trade.** Goldthwaite ties the palaces of Florence to private fortunes that wanted to be seen, and to a building trade that grew with them ([Google Books](https://books.google.com/books/about/The_Building_of_Renaissance_Florence.html?id=O_85aO3wuwoC)).
- **Churches follow wealth.** Between 700 and 1500, church building per head moved with income per head in Western Europe ([RePEc](https://ideas.repec.org/a/eee/exehis/v76y2020ics0014498319302268.html)).
- **The parish as safety net.** In England the parish passed help on to the poor well before the Tudor poor laws, and churches had a box for such gifts (McIntosh, [Cambridge](https://www.cambridge.org/core/books/poor-relief-in-england-13501600/F8D8DE618CBC1317803F5F2EF12B7BEA)). This is the model for the temple's chest.
- **Building in a famine.** The Bara Imambara in Lucknow (finished 1784) was raised to give work in a famine ([Wikipedia](https://en.wikipedia.org/wiki/Bara_Imambara)). That is why hunger does not forbid a site here (BB2).

(Read from search summaries, not from the full texts. I found no source with figures for how far a temple calms a town.)

## 7. Approaches

**How a building comes about.**
1. **A site that buys and hires, week by week (recommended).** It needs a bill of materials, buys on the market, orders on the board what is missing, pays wages, and stands still when coins or stone run out. All old works go the same way. This is the organic link the user asks for.
2. Coins to the households, as today, with new effects on top. Much less work, but a castle would then be a gift to the village: no quarry, no merchant, no road matters for it.
3. Buildings as workshops. Hands and inputs would come for free, but a castle sells nothing, and every rule for prices, shares, bankruptcy and auctions would have to skip it.

**How character decides.** Each type has its own list (recommended). A common sum of all advantages would make all lords alike, and chance would tell the player nothing.

**What a checkpoint does.** It turns the back ways near it into gates (recommended). A higher toll for all would only repeat the lord's toll step. A chance of being caught, with fines, is a system of its own.

## 8. Design

### 8.1 The five buildings

- **BK1 [User D24, form Draft] Kinds.**

| Building | Where | Levels | What a level does | Price of a level, weeks |
|---|---|---|---|---|
| **Temple** 신전 | village or city | 3 | meeting place and safety net: takes a tenth off the discontent of the place, and adds four weeks of bread money to its chest for the poor | 500,000, 16 |
| **Wall** 성벽 | city | 2 | a quarter less of the tax is lost to discontent; adds 25 to the figure | 800,000, 26 |
| **Checkpoint** 검문소 | a free tile at the edge of the territory | 1 each, 4 a territory | back ways beside it pay the toll and are safer; adds 25 to the figure of the territory's cities | 60,000, 8 |
| **Villa** 별장 | a free tile in the house's land | 3 | shows | 300,000, 16 |
| **Castle** 성 (in a village: manor house 영주관) | the seat | 5 | shows | 600,000, 26 |

- **BK2 [User D25, form Draft] Temple.** It does what a parish church did, and nothing else:
  - *Community.* The three causes (DC1) and relief are worked out first, then the figure is cut by 100 permille a level, 300 at most. In a village the calmer figure also slows how fast people become free (VF1), at the third level by about 15%. A temple keeps people in their place, for better and for worse.
  - *Safety net.* It keeps a **chest for the poor**. In a week in which the alms of today do not reach their limit, the top fifth puts part of the rest into the chest, up to 5 permille of what it holds. So the rich never give more than the 2% set in DEC-127. The chest holds four weeks of the necessities of the lower four fifths for each level, at base prices; when it is full nobody gives.
  - *In a bad week* the chest pays, in this order: what the poor still cannot pay after the alms; and where bread itself is missing, part of the town's order on the board, after the households and before the lord (RB4), with at most half of what it holds. So it does not only pay for bread, it brings some, and the lord's coins stay free for his site.
  - The coins are entrusted, as the coins of an order are (CG4): they belong neither to the lord nor to the state. If the temple decays, its chest shrinks and what no longer fits goes to the poor.

  Example. A week of necessities for the poor costs 1,000, they can pay 500, and the rich hold 100,000. The chest of one level holds 4,000 and fills in 8 weeks. Then the price of bread trebles: 3,000 are needed, 500 are there, alms give their most, 2,000. The missing 500 come from the chest, for 8 weeks.
- **BK3 [Draft] Wall.** `collected = due x (1000 - figure / 2 x (1000 - 250 x levels) / 1000) / 1000`. Still in proportion to discontent (D16), but at two levels only half as steep. It stands under "burden": 125 a level there, 25 in the figure.
- **BK4 [Draft] Checkpoint.** It watches its tile and the six around it. A way that enters the territory over a watched tile counts as if by road: the toll of the territory is due and at a border the licence is checked, once, by the memory of the last territory that gates have today. In return the danger on watched tiles, on the road and beside it, is a quarter lower. Every other back way stays free, so merchants and the player can still go round it, at the price of a longer way.
- **BK5 [User D24, form Draft] Everything built shows.** Splendour gets a fourth part beside used up, lasting and treasure: **buildings**, at the price in the data (bill at base prices plus work), times a weight, times their condition:

| Weight | Buildings |
|---|---|
| 1000 | villa, castle |
| 500 | temple |
| 250 | wall, checkpoint, road, farmland of a house; a road the player had paved |
| 0 | what the state pays for |

  A building does not go out of fashion, so it is far the strongest way to shine: a house that spends 1,000 a week on silk stands at 208,000 after some years; one level of castle adds 600,000. And an improver, who never joins the race, is seen for his temples and roads.
- **BK6 [Draft] The king.** His castle and villa are four times the size, at four times the price and splendour (`building.royal_scale`). They are paid by the royal house, never by the treasury.

Two towns, to see the difference. The angry one stands at 410 (the example at the end of 8.5 in the guild design), the quiet one at 60:

| | Angry: figure | Angry: collected of 1000 | Quiet: collected of 1000 |
|---|---|---|---|
| nothing | 410 | 795 | 970 |
| temple, 1 level | 369 | 815 | 973 |
| temple, 3 levels | 287 | 856 | 979 |
| wall, 2 levels | 460 | 885 | 972 |
| both, full | 322 | 919 | 980 |

The wall collects more, the temple heals. In a quiet town neither is worth its stone. The chest is not in this table: where it feeds people, want falls as well, and the figure with it.

### 8.2 Who builds what

- **BC1 [User D24, form Draft] By type.** Once a year, after toll and relief, a house without a site picks the first that applies:

| Type | List |
|---|---|
| **Improver** 육성형 | farmland while the place is short of necessities; temple while the figure is over 300; road. Never villa or castle |
| **Extractor** 징수형 | in turns: one building that pays, then one that shows. *Pays:* wall, checkpoint, farmland or road, whichever returns its cost to the house's purse soonest, within 8 years. *Shows:* BC2. If one kind has no candidate, the other gets the turn |
| **Matcher** 맞대응형 | the kind that a neighbour or its rival finished last within the year, if it may stand here |

  So walls, temples and castles spread from land to land through the matchers.
- **BC2 [Draft] Villa or castle.** Whichever is cheaper and lifts the house above its rival (SR1). If neither does, the castle.
- **BC3 [Draft] Out of which money.** Buildings that serve are saved for as approved (G4: 800, 400 or 500 permille of what is above the keep). Buildings that show belong to the race: the share is multiplied by the pace (SR2), and this money comes only after the help for the state. An extractor with a close rival (900 against 1,000) puts 760 instead of 400 permille aside. The king saves for none while the treasury is short.
- **BC4 [Draft] One site at a time**, for each house, as approved. A castle therefore delays the farm. That is the choice that shows character.
- **BC5 [Draft] The state's plan** gets three more candidates, within today's limits (three works a year, one at a time): an improver king a temple in the city with the highest figure over 300; an extractor king a wall in a city, or a checkpoint in his own territories, whichever returns its cost to the treasury soonest within 8 years; a matcher king what a neighbour nation finished last. Walls and checkpoints in the king's own land are always built by the state, because the toll there is the treasury's (G2).

### 8.3 The site: how building joins the economy

- **BM1 [User D24, form Draft] A bill.** Half of a price is material, half is work. Old works keep their prices and get a bill too:

| Work | Material |
|---|---|
| Paving, highway | cut stone |
| Farmland, mine | lumber, hand tools |
| Harbour | cut stone, lumber |
| Temple | cut stone, brick, lumber |
| Wall | cut stone, lumber |
| Checkpoint | brick, lumber |
| Villa | brick, lumber, furniture |
| Castle | cut stone, lumber, furniture |

  Example: a temple level is 96 cut stone, 38 brick, 28 lumber and 250,000 in wages. Over its 16 weeks that is a ninth of what one small stoneyard cuts.
- **BM2 [Draft] It buys week by week.** Each week it wants its part of the bill and pays the market price, up to one and a half times the base price. What the market lacks counts as unmet demand (N4), so makers and merchants see it, and is ordered on the common board by the rules there: reward paid in first and above the highest price around (RB5, RB9). A merchant, a carrier or the player can live on a castle far away.
- **BM3 [Draft] It hires.** Wages go to the households of the place as the work goes on. The hands on the site count as people with a job, for discontent and for migration. A site calms a town before the temple stands.
- **BM4 [Draft] It can stand still.** The coins stay in the builder's purse, set aside. If a hungry town asks its lord for help (as today) or the stone does not come, the site rests; it goes on when both are there. After 52 weeks without progress it is given up; what was used is lost, what is left is free.
- **BM5 [Draft] It must be kept.** Upkeep is 20 permille of the price a year, weekly, as wages to the place, from the purse of the holder. Unpaid, the condition falls as with paving, from full to nothing in about four years, and with it effect and splendour. The newest level goes first.
- **BM6 [Call] Whose it is.** What a house built goes with the place: who holds the place holds, keeps and shows it. What the state built stays the state's, and the treasury pays its upkeep. The limit of levels counts both together at a place.

### 8.4 The links

| From | To | Through |
|---|---|---|
| site | stoneyard, brickworks, sawmill, joiner, and from them quarry, clay pit, forest | BM2 |
| site | merchants, wholesalers, carriers, the player | orders on the board, RB |
| site and upkeep | households | wages, jobs |
| jobs, temple | discontent | DC1, BK2 |
| the rich of a place | the poor of the place, and orders for bread | the temple's chest, BK2, RB4 |
| discontent, wall | tax of crown, lord and state | DC3, BK3 |
| tax and toll | the next building | G4, BC3 |
| road | trade, then toll, then a reason for a checkpoint | G2, BK4 |
| checkpoint | the merchants' way, the danger, and the premiums on the road it guards | BK4, U1 |
| castle, villa | voice, and with it tolls, licences and company tax | SV1, SV6 |
| a rival's building | one's own building | SR2, BC1 |
| many castles | dearer stone, dearer roads | the market; BB1 |

### 8.5 What keeps it in bounds

- **BB1 [Draft] Useful first.** Where stone is short in one market, sites that serve buy before sites that show.
- **BB2 [Draft] Hunger does not stop a castle, help does.** Stone is no bread, and the wages feed people. But a town's call for help comes first and takes the coins (BM4).
- **BB3 [Draft] Everything ends.** Levels are few and upkeep grows with them. Whoever has built it all goes back to racing at table, and still pays masons every week.
- **BB4 [Draft] No faked splendour.** The price in the data counts, not what was paid.
- **BB5 [Call] No spiral.** A temple brings tax and tax may bring another temple, but only three times. A wall raises discontent, so an extractor who reads toll and tax together (DC6) turns round later than without one, but he does turn. No figure here reads the treasury (DC7).
- **BB6 [Call]** No coin is made. Prices of stone and lumber will rise. The money rule does not answer that (D10).

### 8.6 How it plays out

| Situation | What happens | Settles? |
|---|---|---|
| Two equal extractors | castles rise in turns with walls; stone gets dear, stoneyards grow; one touches his keep and falls behind | in waves |
| Improver in a hungry town | farm, then temple, then road; the figure falls, tax rises by itself | yes |
| Bread gets three times as dear | alms up to their limit, then the chest; without a temple the poor go short | until the chest is empty |
| Extractor in an angry town | a wall; tax comes in, the anger stays and grows a little | yes, badly for the people |
| Extractor in a quiet town | a wall does not pay; checkpoint or castle | yes |
| Matcher between the two | copies whoever finished last | follows them |
| Village without a quarry | the site orders; stone comes on carts; a road is worth more | yes |
| House runs out of coins | site rests; later the temple decays and the figure climbs back | slowly |
| Smugglers' path is watched | the next free path is longer, or they pay | yes |

### 8.7 What the player sees and can do

- **[Draft]** Buildings and sites on the map, with holder, level, condition and what the site still lacks. The ladder of splendour shows the part that comes from buildings. A town's page shows the temple's chest and what it paid. A house's page says what it builds next and why ("Temple: discontent 410").
- **[Draft]** The player supplies sites through the board, can go round checkpoints, and shines for roads he had paved. Giving coins for a temple belongs to the patronage draft, which has gifts already (open point).

### 8.8 Saves, cost, sameness

- **Save [Call].** `world.works` gets the five kinds and, for an open site, what is delivered and paid (version 2, once for the whole stage: K-m of the plan). A place with a temple has its chest. Untolled cargo by watched-tile candidate is counted for the year. Old saves stay refused, as in the other designs.
- **Cost [Call].** At most one site for each house and nation, each reading at most three goods a week. Checkpoints change the table of ways only when one is finished or lost, on the path that new roads use.
- **Same everywhere [Call].** Ties go to the cheaper, then to the lower id. Every payment is a `transfer`.

### 8.9 Data (new, placeholders)

| Key | Value | Rule |
|---|---|---|
| `buildings.csv`: price, weeks, levels, weight, bill | see BK1, BK5, BM1 | BK, BM |
| `temple.calm_permille` | 100 | BK2 |
| `temple.gift_permille`, `temple.chest_weeks`, `temple.order_permille` | 5, 4, 500 | BK2 |
| `wall.keep_permille`, `wall.burden` | 250, 125 | BK3 |
| `checkpoint.burden`, `checkpoint.safety_permille`, `checkpoint.max` | 125, 250, 4 | BK4 |
| `building.royal_scale` | 4 | BK6 |
| `site.material_permille`, `site.price_cap_permille`, `site.idle_weeks` | 500, 1500, 52 | BM1, BM2, BM4 |
| `building.upkeep_permille` | 20 | BM5 |

### 8.10 Later: the pantheon, as a mod (not built here)

- **[User D25, D26]** A later expansion patch brings gods, temples dedicated to each of them, and an extra effect for each. They are gods of this world, not the Greek ones, which were only the example. The expansion is a mod: with it off, a temple does what BK2 says and nothing more.
- **[Draft] What the mod has to keep.** With it off, the world runs week by week as if it did not exist. On or off is chosen when a game starts and stands in the save, as the era does.
- **[Call] What is left ready now.** All a temple does sits in one place in the code and reads its numbers from the data, so the mod has one place to add to. The section of works has a version, so a dedication can be added then. No empty field and no switch are built today.
- Names, number and effects of the gods, who chooses the dedication and whether it can change are for a design of its own. Nothing of it is invented here.

## 9. What changes in approved texts

| Text | Change |
|---|---|
| Splendour design, SP2 | a fourth part: buildings |
| Same, SB3 | "a loud year, not a throne": buildings last, so an old house can stay ahead. Pot, king's limit, few levels and upkeep still bound it |
| Same, SR4 | the race also sets coins aside for villa and castle |
| Splendour plan, S-c | its reason holds from this design on; loose stone still shows nothing |
| Dispositions design, G4 | "two kinds only" becomes the lists of BC1; a checkpoint may stand outside the land of the place |
| Same, G4 to G6, plan Tasks 9 and 10 | works are paid week by week through a site, not whole at the start |
| Same, G9 and today's state works | same site, three more candidates |
| Guild design, DC1, DC3 | temple, wall and checkpoint enter; with two levels of wall at most a quarter is lost, not half |
| Same, RB3 | sites may order too, one order for each material |
| Same, RB4 | the temple's chest pays between the households and the lord |
| DEC-127 | the temple receives the least of 5 permille of top-fifth holdings, the balance of the weekly 2% alms limit and the room left in its chest |
| Hex trails 5.5 and tile design 7.5 | a back way over a watched tile pays toll and needs the licence |

## 10. How it is checked

**Mechanical tests, short.** The table of BK (410 and 60, all rows). The chest: the example of BK2 (full after 8 weeks, empty after 8), the rich never give more than 2% in a week, without a temple nobody gives, an order takes at most half. A back way over a watched tile pays what the road pays, beside it nothing, over two watched tiles once. Paying double for stone gives the same splendour. A site with half its stone is at most half done. No stone, no wages, no progress. A call for help stops the site and it goes on later. Coins are conserved every week. A purse at its keep starts nothing. A king with a short treasury saves for no castle. An improver never builds one. Unpaid upkeep brings effect and splendour to nothing, newest level first. With the same books, money growth, base rate and minting do not change with any building. Same result with 1 and 8 workers; save and load in the middle of a site give the same week.

**For the balancing (long runs, asked for first).** Price and output of stone, brick and lumber. Whether joiners and toolmakers still get lumber. How many of each building after 10 and 30 years, by type. Discontent and tax by type of ruler. How often a chest is empty when it is needed, and what the gifts take from the demand for fine goods. How much of all splendour is buildings. Whether houses can pay for this at all.

## 11. Build order

After the splendour plan, in the same stage before the balance patch.

1. **The site** for works that exist: bill, weekly buying, wages, jobs, orders, standing still. Nothing new is built, but stone gets a customer.
2. **Buildings that serve:** temple with its chest, wall, checkpoint, the lists of BC1.
3. **Buildings that show:** villa, castle, the fourth part of splendour, the pace on savings.
4. **Views** for map, ladder and house page. Pictures come from the client's design session.

The pantheon mod is not part of this stage.

Stage 1 stands alone and is worth having even without the rest.

**A wish for the order [Call].** Tasks 9 and 10 of the dispositions plan build lords' roads and farms with today's way of paying. If this text is approved before they start, stage 1 should come first, so that they are written once.

## 12. Left to the builder

- Where the weekly site runs in the turn, so that it buys before prices are set and after the harvest is in.
- Under which kind of transfer a site's purchases stand in the national accounts (they are investment, not consumption).
- How a site's order and a place's order share one market without counting a want twice.
- How the untolled cargo is counted without a row for each tile.
- How the chest enters the share of necessities that a place can pay. Three places read that share with the alms in it: the weekly pricing, the demand forecast and the forecast's pass over bids.

## 13. Open points

- **Nothing was simulated.** Whether a house can save for 500,000 is unknown; if not, prices come down, not the rules.
- **Castles may outshine everything else.** The weight of 1000 is the number to lower.
- **The gods** need a design of their own before the expansion (8.10).
- **The player's gift for a temple** is left to the patronage draft. A site and a chest could take coins from anyone.
- **Workshops** could be built through the same site: the industry design already wants timber, stone and brick for low levels. It would touch all investment, so it is not in here.
