# Regional craft guilds, one public request board, discontent of cities, and hedging merchants (design)

Date: 2026-12-27. Status: **approved by the user on 2026-12-27** (second version; the first had notices without a reward, which the user removed, D19). The user made the examination for names strict later that day (D20: CG6, PN1-PN3, PN7). Plan: `../plans/2026-12-27-regional-guilds-opinion-hedge.md`. Korean copy: `2026-12-27-regional-guilds-opinion-hedge-design.ko.md`.

It adds to the approved `2026-12-27-participant-dispositions-design.md` (here: "the dispositions design") and is built in the same stage, right before the balance patch. Documents only until then.

Marks: **[User date]** the user said it. **[Draft]** a rule proposed here, for the user to accept or change. **[Call]** a technical or small choice made here by the planner. Every number is a placeholder in a data file, set in the balancing. Rule ids without a letter pair (G1, U1, V1, ...) are those of the dispositions design. Code was read at `208abbc6`; nothing was run.

## 1. Intent and why

The second check of the links left three open ends: a hungry town posts no request when no noble has coins; households have no say in policy; guilds have no tie to the makers of their trade. The user's answer deals with all three (a town where neither households nor lord have coins still orders nothing, by D19), and adds a fourth link, from merchants to the private banks.

What it is for: makers hear what households want before they make it. A player can open one board and see what other towns lack. A lord who squeezes his city collects less. A region can become known for something.

## 2. What the user decided

| # | Words | Date |
|---|---|---|
| D12 | "의뢰 게시판을 지역길드 위탁금 형식으로 바꾸면 어때. 지역 길드는 생산시설 운영자들의 모임이면서 가계의 생산품 수요 요청도 받게 하는거야." | 12-27 |
| D13 | "길드는 지역 범위로. 다만 직능 길드가 중세-근대 사이 고증에 더 잘맞으니까 생산자끼리의 길드를 하나로 묶는 방법 대신 지역 직능길드 시스템으로 감." | 12-27 |
| D14 | "현 유럽의 지역특산물에만 이름을 붙이는 제도도 이를 따르므로 고증과 프리미엄화로 수요 창출도 가능 할 듯함." | 12-27 |
| D15 | Opinion in villages: "가계가 정책에 의견을 못내지만 자유민으로 전환하는 것으로 여론을 보여주는 것으로 하고" | 12-27 |
| D16 | Opinion in cities: "자유민 이상만 기거하는 도시의 경우 불만 수치를 넣어 불만 수치에 비례하여 조세 징수 역량을 깎는 식으로" | 12-27 |
| D17 | "의뢰 게시판은 모든 지역 길드의 통합게시판으로 운영 … 실질적으로 다른 마을에서 무엇을 원하는지 알 수 있는 정보 공개 수단으로서 사용해야함." | 12-27 |
| D18 | "상인도 민간 은행 금융을 이용하게 만드는 헷지 전략을 쓰게 하는거지" | 12-27 |
| D19 | "어떤 의뢰든 의뢰에는 보상이 따르게 만듬. 게시판은 최소 의뢰자 주변 마을 시세보다 높아야함." | 12-27 |
| D20 | "길드 지역 특산품 조건을 까다롭게 심사한다는 설정으로 하자. 최소 상등품 이상에만 적용되도록 사치재 조건에 부합하는 상품만 가지도록해." | 12-27 |

## 3. The picture

```
 households ──order + coins──► craft guild of the region and trade ──► its members (makers) plan output
     ▲                                     │                                    │
     │                                     ▼                                    │ own market: straight from output
     │                        ONE BOARD, seen by everyone                       │
     │                                     │                                    ▼
     └──────── goods ◄──── merchants, other makers, the player ◄───────── goods for elsewhere

 supply short, tolls high, no work ──► discontent of the city ──► less tax collected ──► lord and king answer
 merchants ──spare coins, price cover──► private banks
```

## 4. Goals, non-goals, anti-goals

**Goals.** One guild per region and trade, with the makers as members. Household money can call for goods. One board that everybody reads. Discontent that costs the ruler tax. A name for a region's specialty that is worth money. Merchants who use a bank when it pays.

**Non-goals.** Guilds that block new workshops (DEC-143 "entry"): it would cut supply before the economy is balanced. Riots, strikes, votes of households. Counterfeits. Movement from town to town. Screens: the engine offers views, the client comes later.

**Anti-goals.** An entry on the board that nobody gains from filling. A guild that can hold back bread. A name that makes food dearer where people are short. A spiral in which poor collection, higher tolls and more discontent feed each other. Any new coin. Discontent that touches money growth, the bond rule or minting (D10).

## 5. How it works today (what the change touches)

- **Guilds.** One row per city and category of goods, made from the facilities found there (`agents/groups.rs`). The facilities are not members; merchants are. The rows insure trips, keep a hall, recommend for licences, lobby, and lend their own coins on bills (`credit/secured.rs`).
- **Requests.** Two posters (`requests/mod.rs`): a facility, paid from its own cash, and a town short of a necessity, paid **only** from the purse of a noble. The reward lies in an account of its own. It starts 10% above the price of the poster's own market; prices around are not read, and goods from that same market may fill it. Delivered goods belong to the households of the town, who also get what the sale brings.
- **Who sees a request.** Merchants and the player, within 4 road turns. Seeing and taking are the same number (`request.reach_turns`).
- **Output plan.** Each quarter makers plan from the wants of the markets they sell to (`demand_forecast.rs`). The plan asks what could be filled, not who has paid for it.
- **Specialties.** A terrain tag gives more output, a chance of a better grade and a lower local price (DEC-016). Goods carry a grade, but once sold they carry no origin.
- **Tax.** Three ways of collecting: the yearly tax, split by place (`nobles.rs`), the quarterly company tax, and the luxury tax on household spending. No measure of unrest exists.
- **Free people.** Villages start at 20% free, towns at 100%. Once freed by law, every village goes the same 10% a year (DEC-079). Nothing in policy reads it.
- **Merchants and banks.** They borrow, and buy price cover from one of the nation's two private banks, at a fixed expected chance of 6%. They keep all coins on the road, where robbers take 30% of them. Bank vaults are open to the player and to groups only.

## 6. History, checked

Read for D13 and D14, mostly in search extracts, not whole works. Summaries in my words.

- **Craft guilds beyond one town.** Guilds with members in the countryside are documented for Central Europe. In Wildberg in the Black Forest more than half of the worsted weavers lived outside the town in 1750 ([Ehmer on rural guilds](https://www.cambridge.org/core/services/aop-cambridge-core/content/view/5C27A4314BF1CBBE77A79356518C6267/S0020859008003647a.pdf/rural_guilds_and_urbanrural_guild_relations_in_early_modern_central_europe.pdf)). So one trade organised beyond the town wall is well founded. That a guild covered a whole region as large as ours is the game's step, not a finding.
- **Names of places.** A French king gave the village of Roquefort the sole right to its cheese in the 15th century ([FAO](https://fao.org/4/i0576e/i0576e09.pdf)). In 1716 the Grand Duke of Tuscany drew the borders of four wine areas, Chianti among them, and set up a body to watch the wine sold abroad ([Chianti Classico](https://www.chianticlassico.com/en/?p=2140)).
- **Today's rule.** In the EU a group of producers applies. For a designation of origin every step of production lies in the area; for the weaker form one step is enough ([Regulation 2024/1143, Article 46](https://eur-lex.europa.eu/eli/reg/2024/1143/oj/eng)).
- **What a name is worth.** A study for the Commission (data to 2017) put the sales value of named products at about twice that of comparable ones, and at 1.5 times for farm goods and foods ([Commission](https://agriculture.ec.europa.eu/common-agricultural-policy/cap-overview/cmef/products-and-markets/study-economic-value-eu-quality-schemes-geographical-indications-gi-and-traditional-specialities_en)).

**One nuance on D14.** The likeness holds: producers of one trade in one region, common rules, inspection. I found no source for a direct line from guilds to today's names. In the early cases the *ruler* granted the name and a body supervised it. The design follows that: the guild applies and inspects, the crown grants.

## 7. Approaches

**Guild rows.**
1. **Region and trade (picked by the user, D13).** At most 50 x 14 rows on the full map.
2. One guild per region for all makers. Fewest rows. Dropped by the user: not true to the time.
3. City and trade, as today, with makers added. Smallest change. Dropped by the user's choice of the region. It would also put a maker in one city and a buyer in the next into different guilds **[Call]**.

**Names.**
1. **A mark on the lot (recommended).** A lot of goods remembers its name, a market counts named units. Buyers can want *this* cheese. Costs a field on lots and a small table.
2. A good of its own per name. Everything works at once, but up to 100 new goods, each with cells in many markets. Dropped: the market table would grow for every turn.
3. The seal only lifts the grade. No new state. The name would end at the border of the region, so it creates no demand for that region. This is the way back if 1 proves too costly in the build.

**The least reward.**
1. **Above the highest price around (recommended, D19).** Delivering always beats selling nearby. Dear where one neighbour is dear.
2. Above the average around. Cheaper, but the goods still go to the dearest neighbour first.
3. The cheapest source plus the road. Just enough for one carrier. It does not do what the user asked: a neighbour may pay more.

**Discontent.**
1. **One stored figure per city, moved each quarter (recommended, D16).** Visible, and slow enough that rulers can answer.
2. Worked out anew at each tax payment. No state, but the figure would jump and nobody could see it coming.

## 8. Design

### 8.1 The regional craft guild

- **CG1 [User D13, form Draft]** One craft guild per region and trade in which a facility works. The trade is the category of the facility's main output, as today (14 categories).
- **CG2 [Draft] Members** are all facilities of that trade in the region, without a choice, as compulsory membership was the rule. Two exceptions: facilities of state enterprises stand outside; the player's facility is a member while the player pays the yearly fee.
- **[12-30, company founding NC28]** When local founders cannot pay, families of the same nation with workshops in this craft guild may found a limited company of its trade. Families join in order of spare cash, largest first. The smallest group able to cover the cost, at least two families, contributes in proportion to spare cash. The guild pays nothing and takes no stake. A family keeps its stake even if it later loses its workshop.
- **CG3 [Draft] What it does.** It receives orders (8.3), tells its members what is ordered, seals named goods (8.4), recommends for licences and lobbies as today.
- **CG4 [Call] Entrusted coins are never the guild's.** The reward of an order lies in the account of that order, as today. The guild's own cash, its bills and its debts do not see it.
- **CG5 [Draft] Dues, no hoard.** A member pays `guild.dues_permille` (2) of its last year's sales. What the guild holds above a year of its spending goes back to the members, by dues paid. The same idea as W3 for the wholesaler.
- **CG6 [Draft] Two types, drawn like all others (C1-C6).** The game: makers against the households that order.

| Type | First right of members on an order | Seals from | Its strength |
|---|---|---|---|
| Open (개방형) | none, open to all at once | High (상등품) and Best (최상품) | many orders filled, more named goods, small premium |
| Closed (폐쇄형) | 3 weeks | Best only | few named goods, high premium |

  Reaction: a closed guild gives up its first right for the next year when more than half of the orders of last year ran out unfilled. **A necessity is open to everybody at once, whatever the type.** So no guild can hold back bread. **[Lead 12-29]** The order of a workshop that itself makes a necessity is open to everybody at once too, for every input it consumes.

### 8.2 The merchant guild

- **MG1 [Draft]** One merchant guild per region, in every region. It takes over what is not a maker's business: insurance of trips, the halls, the membership of merchants. DEC-143 already separates the two kinds; without this step craft guilds would have to insure traders.
- **MG2 [Draft]** A hall stands in every city of the region, on today's terms. The recommendation for licences covers the goods of the region's craft guilds.
- **MG3 [Draft] Insurance still has rivals.** The dispositions design lets the guilds of one city compete (U1-U3). With one merchant guild per region the rivals are now **the guild where the trip starts, the guild where it ends, and the merchant's own**. The types undercutter and cartel belong to merchant guilds; a cartel looks at the guilds of the regions its roads lead into. All else in U1-U3 stays.
- **MG4 [Call] Opening coins.** The sum over all guilds stays what it is today. In each region 300 permille of it goes to the merchant guild, which carries the claims, the rest to the craft guild of the same trade as today's row.

### 8.3 Orders of households and the one board

- **RB1 [User D12, D17, form Draft] One board.** Every request of a facility and every order of a place stands on it. An entry names the guild that received it: the craft guild for that good in the region of the wanting place, or the merchant guild where the region has no such maker.
- **RB2 [User D17, form Draft] Everyone sees everything.** On the same continent from the next week on, across the sea after `board.sea_weeks` (4). **Taking** an order stays limited to 4 road turns, for merchants and for the player, because goods still have to travel. A player who sees a far order can go there and take it.
- **RB3 [Draft] Who may order.** A place whose market covers less than 700 permille of a wish for 2 weeks may order any good households buy, in the lowest grade its market carries that a recipe makes. Necessities come first, then the largest gap. The limit is `order.max_open` (4) orders per place, with the last slot reserved for a necessity. Where villages share a core town's purse, that town orders for them. A construction site may post a request for each missing material on the same board, with at most one open request per material, in the lowest grade a recipe makes (building race BM2 and K3). For both kinds of order, if no candidate grade is made by a recipe, use the lowest candidate grade.
- **RB4 [Draft] Who pays.** The households first pay up to half of the coins they could not spend this week beyond one week's wants, before deposits and fund units. For necessities, the temple's chest then contributes up to half of what it held at the start of the week, and the lord covers the remaining shortfall. A construction site's requests are paid from its builder's available purse. The rules for increases, ceiling, deadline and bond follow the minimum reward in RB9.
- **RB5 [User D19] No entry without a reward.** There is one way to make an entry: its reward is paid into its account. An entry without paid-in coins, with a reward of zero or for less than one unit cannot be made and is refused in a save. This holds for facilities and places alike. Who is short of coins orders fewer units, as many as they pay for at the least reward (RB9). Who cannot pay for one unit orders nothing. That want then shows in the figure of the place (8.5, 8.6) and in the yearly numbers (RB8), not on the board.
- **RB9 [User D19, form Draft] The reward beats the prices around.** It starts 10% (today's premium, at least 1 gold) above the **highest** price of that good and grade among the place's own market and the markets at the other end of the roads that start there. Sea ways do not count, and a market that does not trade the good is skipped. Own market 14, around it 16 and 18: at least 19.8. So bringing the goods pays more than selling them anywhere nearby.
  - Each week the least reward is worked out again. When prices around have overtaken it, the poster pays the difference in. Without the coins it takes back open units until the rest is paid for: 100 units at 20 become 80 at 25.
  - While a part is taken the reward stands, as today: the taker agreed to it. The check comes back when that part is delivered or given up.
  - The least reward goes before the ceiling. Where prices around are higher than twice the normal price, the ceiling gives way.
  - It reads market prices, never other rewards **[Call]**. So two hungry neighbours do not bid each other up through the board.
  - **[Draft] Goods bought where the same good is on order fill no request.** That covers the wanting place's own market and any other place that is short of it too. Else goods could be bought there and handed back at a profit. Or they could go to and fro between two hungry neighbours, each paying above the other's price, until both purses are empty. Today nothing forbids it. What counts is the week of buying. New output of a member (RB6) is not meant, and plain trade between the two markets stays free.
- **RB6 [Draft] How makers answer.**
  - A member that sells at the market of the wanting place fills the order straight from its week's output, before the shelf, at the reward.
  - An order lifts the output plan of the members at once, up to their capacity, not only at the next quarter.
  - A member elsewhere may bring the goods itself where it has a load of its own; merchants and the player do the rest.
- **RB7 [Call]** The player's facilities do not follow the plan, as today; the player reads the board and decides.
- **RB8 [Draft]** Once a year the statistics office publishes per region what was ordered, filled and left open (DEC-142).

What the player reads (sketch, not a screen):

```
 Wanted          Where            How many  Reward   Weeks  Received by                 You
 Bread           Harwick (NE)        120       14     6     Food guild of Northmoor     can take it
 Clothes         Port Ellin           40       61     3     Textile guild of the Coast  members first, 1 week
 Salt fish       Dunmere              35       22     7     Food guild of the Coast     can take it
 Tools (good)    Smithy at Varn       15       95     5     Tool guild of Varn          too far: 7 turns
```

### 8.4 Protected names

- **PN1 [User D14, D20, form Draft] A strict examination.** The guild lets a good pass only when all four points hold:
  1. **Luxury.** Its class in the data is luxury or semi-luxury. No necessity ever gets a name. Building material (tag `capital`), coin metals and treasure are left out **[Call]**: nobody shows off a brick, and the price of metal belongs to the coin rules.
  2. **Grade.** Only High and Best units. At these grades the data counts a semi-luxury as 90 and 100% luxury, so both classes meet the condition.
  3. **Origin.** It is a specialty of the region, or a member makes it there and **every ingredient** comes from the region too, down to the raw good. Engine fuel (tag `power`) and tools (the aid of a recipe) are not ingredients; barrels and charcoal are.
  4. **Proof.** It sells outside the region (PN2).
- **PN2 [Draft] How a guild gets it.** At the yearly review, when its members sold at least 200 permille of last year's High and Best output of the good outside the region. At most **two names a region**, larger exports first. The guild pays a charter fee to the treasury once. The nation grants by this rule alone; no character has a say.
  - How strict that is, counted from the map and the recipes: in the first era a region has 0 to 4 goods that can pass points 1 to 3 (median 1), and 16 of 50 regions have none. In the second era it is 0 to 10 (median 4) and one region has none; in the third 0 to 14 (median 5), in the fourth 0 to 19 (median 6). Under the older rule it was 7 to 16 in the first era, with porridge and pickles in 47 regions.
- **PN3 [Draft] The seal.** The guild also examines each batch by the maker's books. An ingredient counts as regional when the maker grew it itself or bought it straight from a maker of the region; bought from a dealer it does not count **[Call]**, since goods on a shelf carry no origin. Of a batch, only that share gets the seal which its least regional ingredient has: 100 High units of ale, with malt three quarters regional and all else fully, give 75 seals. The books of the maltster himself are not examined **[Call]**. Only the grades of CG6 are sealed. A name is lost after two years in a row with exports under half the line.
- **PN4 [Draft] Demand.** Outside its region a named good has a wish of its own: `name.want_permille` (100) of the place's ordinary wish, **on top of it**, paid from coins that are left when all other wishes are met. Noble houses count it among their better goods (N2). So the new demand comes out of savings, not out of new coins. A protected name also multiplies an eligible good's contribution to splendour by 1.5 (`splendour.named_permille` 1500, splendour design SP1).
- **PN5 [Draft] Premium.** Highest when there is little, none when the shelf holds four weeks of that wish: `highest x (1 - stock / (4 x weekly wish))`. Highest is 300 permille for a closed guild, 150 for an open one. Example: a wish of 20 a week and 20 on the shelf give 225 permille. This stays under what the study in section 6 found for foods. The premium is part of the price: luxury tax and the shop's commission are taken from the whole amount **[Lead 12-30]**.
- **PN6 [Draft] The maker's part.** Whoever carries a named unit out of the region pays the maker 100 permille above the shelf price. Without it only traders would gain.
- **PN7 [Draft, by PN1] Never against the hungry.** Since no necessity can have a name, a name never makes the food dearer that a place is short of. The check for short places that stood here is no longer needed.
- **PN8 [Call]** The name is the region's name plus the good's, by one pattern per language. No new proper names.

### 8.5 Discontent of a city

- **DC1 [User D16, form Draft]** Every city has a figure from 0 to 1000. Three causes, each 0 to 1000:

| Cause | Weight | Reads |
|---|---|---|
| Want | 500 | twice the missing supply of necessities; at 750 supplied it is 500 |
| Burden | 200 | Steps above normal: 250 for each toll step of the lord and 100 for each of the nation. Add 125 per full wall level and 125 per finished checkpoint in the city's region before capping the burden at 1000. A wall's contribution scales with its condition. |
| Work | 300 | Twice the share of people without a job. Construction jobs count as employment. |

  Relief by the house (G3) takes 100 off for each step. A temple then reduces that target by 100 permille per full level, up to 300 permille, scaled by the condition of its finished levels (building race BK2 and K4).
- **DC2 [Draft] It moves slowly.** Each quarter it goes a quarter of the way to what the causes say. Taxes read the figure of the last quarter.
- **DC3 [User D16, limit Draft] Collection.** `collected = due x (1 - figure / 1000 x 0.5 x (1 - 0.25 x wall strength))`, where each finished wall level contributes its condition as a fraction from 0 to 1 to wall strength (building race BK3 and K4). The loss remains proportional to discontent, up to half the tax with no wall and up to a quarter with two fully maintained levels.
- **DC4 [Draft] What it touches.** The yearly tax of households, facilities and merchants of the city, the quarterly company tax, and the luxury tax. All shares fall alike: crown, lord and state. Tolls, licences and mining rights do not: they are paid at a gate or a desk.
- **DC5 [Draft] What is not collected stays with the payer.** It is no debt and bears no interest. No coin is lost.
- **DC6 [Draft] Rulers answer**, by the types they have:
  - An improver gives a step of relief also when the figure of its place is over 300. It does not raise tolls while the mean of the cities in its territory is over 300, even with an empty purse; it holds. The same for the vote of an improver king, by the mean of the nation's cities.
  - An extractor reads **toll and tax together** instead of the toll alone (G1, G8). A toll that costs more tax than it brings now turns him round. That is the lesson the user's rule teaches him.
  - A matcher stays as it is: it copies neighbours who have learned.
- **DC7 [Call] No spiral.** The figure never reads the treasury or the collection. Cap, slow step and DC6 do the rest.
- **DC8 [Call]** Money growth, base rate, minting, debasement and the order of service do not read it (D10). The bond limit reads tax that came in, so it falls by itself. Debasement is no cause of discontent on purpose: it would close a circle through the debt ratio.

Example. Necessities at 750, the lord's toll two steps up, one in ten without work: 250 + 100 + 60 = **410**, so 795 of 1000 are collected. One step of relief: 310, and 845.

### 8.6 Opinion of a village

- **VF1 [User D15, form Draft]** The same three causes are worked out for a village, with "work" as how much better the best town pays, a number migration already has. The result cuts no tax. It sets **how fast people become free**: once the law stands, the yearly 10% is multiplied by 0.5 at a figure of 0, by about 1 at 333, and by 2 at 1000.
- **VF2 [Draft]** Before the law, the same factor applies to those who run away (1% a year, 3% from a lord who broke the contract), and after the law to those who still run away **[Lead 12-29]**. In town they are free.
- What it costs the lord: hands, and later tax. What it brings him, the redemption of 5% for 49 years, is unchanged.
- **VF3 [Draft]** A village whose people are all free follows 8.5 like a city. Otherwise freedom would end its voice.

### 8.7 Merchants use the private banks

No new disposition. The caution of the nine types (3, 2, 1) decides, as for insurance.

- **MH1 [Draft] Price cover by real swings.** Instead of a fixed 6%, the expected chance is the average weekly price change of that good in the nation, times the weeks of the trip, times 2, at most 500 permille. At a swing of 10 permille and a trip of 3 weeks it is today's 60. Wild markets make even bold merchants buy cover.
- **MH2 [Draft] Coins stay at the bank.** Before a trip a merchant leaves what the trip does not need in the vault of its nation's trade bank, on the terms the player has, and takes it back at any branch in that nation. What it needs at the destination goes by money order when its fear of robbery is higher than the fee of 1%: from a risk of about 2% for a cautious, 3% for a normal and 7% for a bold merchant.
- **MH3 [Draft] An order is a hedge.** Its reward is fixed and already paid in. When a merchant compares it with a free load, the free load loses its expected fall in price, weighted by caution, unless it is covered. So cautious merchants serve the board, bold ones the open market.
- **MH4 [Call]** Merchants' coins in a vault count on neither side of national credibility, like those of households (I7). A vault lends nothing out (DEC-144), so no money is made.

### 8.8 How it plays out

| Situation | What happens | Settles? |
|---|---|---|
| Hungry town with savings | orders bread; makers of the region raise output; outsiders may bring it | yes |
| Hungry town without savings, poor lord | orders what its coins pay for, or nothing; discontent rises, tax falls, an improver gives relief | slowly |
| Two hungry neighbours | each reward stands above the other's market price; goods on order at one cannot be bought to fill the other's request, so they come from makers and from places that have enough | yes |
| Closed guild, impatient buyers | orders run out; next year it gives up its first right | in cycles |
| Two regions with a named ale | both sell; the premium falls where both pile up | yes |
| Extractor on a busy road | toll up, discontent up, tax down, he turns back earlier than before | yes |
| Toll lord and the other cities of his territory | they feel his toll in their tax and cannot change it | a wanted conflict |
| Village beside a rich town, high tolls | people leave or are freed faster; the lord loses hands | yes |

### 8.9 What the player sees

- **V3 [Draft]** The board (8.3). For a city the figure, its three causes and what share of tax is collected. For a village the pace of freeing. For a guild: trade, region, type, members, orders open and filled, names held. For a craft guild also show the parts of its member workshops held by companies and by the largest owner in permille (NC29). The player counts as one owner. With no members both parts are zero. For a market: named goods, stock and premium.
- The player can join the craft guild with a facility and the merchant guild as a trader, in any city of the region.

### 8.10 Saves, cost, sameness

- **Save [Call].** New section `agents.regional_guilds` (member dues, orders of the year, names, export of two years) and `agents.discontent` (figure per place, swing per nation and good). Requests get the receiving guild and "members first until"; lots get an optional name; the inputs a maker holds remember whether they are regional.
- **Old saves [Call, corrected while the plan was written].** Nothing is merged. The engine refuses saves from before such a change already today, with a message, and this stage adds sections and data keys. The game is not released, so no converter is written.
- **Cost [Call].** No more craft guilds than guild rows today, plus one merchant guild a region. The board is capped by RB3: 1,500 places x 4 would be 6,000 entries, under the 9,600 that slowed the first weeks of an earlier trial (DEC-139). At most 100 names. The least reward takes one price look per road of the place, for each entry each week. The vault table is searched row by row and needs an index before thousands of merchants use it.
- **Same everywhere [Call].** Ordered maps, no hash order, no dependence on the number of workers. Every payment is a `transfer`.

### 8.11 Data keys (new, placeholders)

| Key | Value | Rule |
|---|---|---|
| `guild.dues_permille`, `guild.merchant_start_permille` | 2, 300 | CG5, MG4 |
| `guild.open/closed_permille`, `guild.first_right_weeks` | 500/500, 3 | CG6 |
| `board.sea_weeks`, `order.max_open`, `order.purse_permille` | 4, 4, 500 | RB2-RB4 |
| `name.export_permille`, `name.per_region`, `name.charter_fee` | 200, 2, open | PN2 |
| `name.want_permille`, `name.cover_weeks`, `name.maker_permille` | 100, 4, 100 | PN4-PN6 |
| `name.premium_open/closed_permille` | 150/300 | PN5 |
| `discontent.want/burden/work_permille` | 500/200/300 | DC1 |
| `discontent.lord_step`, `discontent.nation_step`, `discontent.relief_step` | 250, 100, 100 | DC1 |
| `discontent.cut_permille`, `discontent.answer_permille` | 500, 300 | DC3, DC6 |
| `migration.pace_least/most_permille` | 500/2000 | VF1 |
| `merchants.hedge_swing_factor`, `merchants.hedge_chance_max_permille` | 2, 500 | MH1 |

## 9. What changes in approved texts

| Text | Change |
|---|---|
| Dispositions design, 4 and 7.7 | "two kinds of guild" is no longer a non-goal; U1-U3 belong to the merchant guilds of a trip's two ends and the merchant's own |
| Same, G1, G3, G8 | improvers also answer discontent; extractors read toll and tax together |
| Its plan, Task 12 | **to be built in the regional form from the start**, else it is built twice |
| DEC-055 | guilds are associations of a region and trade, not of a city and trade |
| DEC-143, point 3 | built: craft and merchant guilds apart; "entry" stays out |
| DEC-138 | seeing a request is no longer bound to the reach; households pay first; orders for all household goods; the reward starts above the prices around, not only above the own market's; goods bought where the same good is on order fill no request |
| DEC-057 | benefits come from the merchant guild. "Price information from other cities" was rejected there; the board now shows wants and rewards of other towns, by D17. It shows no market prices, but one knows that those around the place are lower than the reward |
| DEC-016 | a fifth effect: a specialty can earn a name |
| DEC-079 | the pace of freeing follows the village's figure |
| DEC-099 | the expected fall comes from real swings |
| Plan 4a, D3 | merchants are the first NPCs with coins in a private vault |

## 10. How it is checked

**Mechanical tests, short.** One guild per region and trade, one merchant guild per region; the opening sum is unchanged. An order's account always equals reward times units, also when its guild is out of cash. An entry without paid-in coins can be neither made nor loaded. Each week every entry that is not taken pays more than any market price at the place and its road neighbours, with the vectors 14, 16, 18 (19.8) and 100 at 20 without coins (80 at 25). Goods bought at the wanting place, or at a neighbour that has the same good on order, are refused; two hungry neighbours with goods only in their own markets lose no coins to carriers. A necessity is open to all in its first week under both types. An entry is visible on the continent the next week, and cannot be taken from 5 turns away. Vectors for the figure (the example above: 410 and 310), for collection (795 and 845), premium (225), pace and cover chance (60). Collected plus kept equals due. With the same books, money growth, minting and the base rate do not change with the figure. No necessity, no middle grade and no good with a foreign ingredient gets a name or a seal; a batch from three quarters regional malt gets seals for three quarters. Same result with 1 and 8 workers; save and load give the same week.

**For the balancing (long runs, asked for first).** Orders filled within the deadline. How often the ceiling gives way, and what facilities lose by the higher least reward. The mean figure of cities settles and does not climb year after year. Tax lost to discontent. Debasements are not more frequent than before. Share of named goods in household spending. Coins that merchants keep in vaults.

## 11. Build order

After Task 11 of the dispositions plan. Each stage can stand alone; a later one may be dropped.

1. Regional craft guilds and merchant guilds, all present users of guild rows.
2. Insurance between merchant guilds (Task 12 in its new form), then Tasks 13 and 14.
3. Orders of households and the one board.
4. Types of craft guilds, dues.
5. Discontent, collection, answers of the rulers, pace of the villages.
6. Merchants and the banks.
7. Protected names.

Names come last: they change the most code (lots and markets) and nothing else waits for them.

## 12. Left to the builder

Settled in the plan (its table Q-a to Q-t):

- Where in `demand_forecast.rs` or `production/job.rs` an order lifts the plan (`market_output` reads one share per market cell).
- How a named unit keeps its owner on the shelf, and what aggregate flows do with names (proposed: the same share as in the stock they take from).
- Whether the export share is read from the freight statistics, which know origin and destination.
- How a load shows that it was bought where the good was on order (merchants choose the market when they take the request, so a test there is enough for them; the player's goods need a mark on the lot).
- The index of the vault table; what happens to a merchant's claim at bankruptcy (proposed: it joins the estate).
- Names of types in code, file cuts within the refactoring standards.

## 13. Open points

- **Numbers are guesses.** Nothing was simulated. The weights of the three causes and the cap of one half decide how hard the rule bites.
- **Charter fee** has no value yet; it needs the new price level of the balancing.
- **Names in the first era are rare.** 16 of 50 regions have nothing that can pass, and how much High and Best output there is has not been measured. If hardly any name comes about, the export line is the number to lower, not the examination.
- **How many regions lack a trade** is not counted. There the merchant guild receives the orders.
- **Whether spare household coins are enough** to pay for orders is not measured. If not, hungry places order little or nothing, and the board shows less than people want.
- **How dear the least reward gets.** An earlier trial saw raw specialties at 3 to 7 times the maker's price in other cities (DEC-138). Next to such a market an order gets dear and small.
