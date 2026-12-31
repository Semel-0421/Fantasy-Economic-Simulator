# Dispositions of the participants: strategies per kind, houses that consume, invest and rule (design)

Date: 2026-12-27. Status: **approved by the user on 2026-12-27 ("승인").** Rules marked [Draft] are approved as proposed; their numbers stay placeholders. Korean copy: `2026-12-27-participant-dispositions-design.ko.md`.

**Built right before the balance patch stage, not earlier (user, 2026-12-27).** Documents only until then.

Marks: **[User date]** the user said it. **[Draft]** a rule proposed here, for the user to accept or change. **[Call]** a technical or small choice made here by the planner. Every number is a placeholder in a data file, set in the balancing. References L1-L5, R1-R8, S1-S7, F1-F10 are the numbered findings of `../research/2026-12-27-participant-links.md`.

## 1. Intent and why

The user's order: sort the participants of the economy by kind and give them dispositions in the manner of game theory, and check whether a participant of the web is not connected.

The check found two gaps that one design can close.

- **Most decisions react to nobody.** Banks do not look at their rival's rate, nations not at each other's tariffs, guilds do not compete, all owners lobby alike (R1-R8). A disposition that only changes a number would leave this as it is. So here a disposition is a *strategy*: a value, plus an answer to what the other side did last.
- **Some participants are cut off.** The wholesaler's coins never leave it, the two royal purses never meet, noble houses neither trade nor invest nor rule (L1-L3).

What it is for: two worlds from different seeds should differ in who lives in them. A player should be able to say "this lord milks the road, that one builds" and act on it.

## 2. What the user decided

| # | Words | Date |
|---|---|---|
| D1 | "신규 세션 열어서 게임이론식 경제참여자의 분류별로 성향을 분류하여 나누게하는 플랜 기획함. 기획 이후 적용은 밸런스 패치단계 직전에 구현함. … 유기적으로 이어지는 경제 참여자들 중 연결이 이어지지 않는 참여자가 있는지도 같이 체크함." | 12-27 |
| D2 | Approach: "종류별 고유 성향" (each kind its own set) | 12-27 |
| D3 | "실물 시장의 소비자로서 기능하고 경제 참여에서 채권, 주식 등을 매매하여 차익 실현을 노리는 집단으로 귀족과 왕족도 가계와 비슷하게 움직이게 하는거야." | 12-27 |
| D4 | "그리고 해당지역 노드의 정책 결정자로서의 역할도 겸하고." | 12-27 |
| D5 | "도매상은 집단과 상인, 가계의 교두보로서 역할을 하길 원해. 시장을 대리하는 역할이니까." | 12-27 |
| D6 | How far a lord's policy goes: "지역 사업까지" (tolls, tax relief and local works) | 12-27 |
| D7 | Royals and nobles are NPCs with characters; each may place its capital with the state as a free loan or a loan with interest; that raises its voice; the royal house puts the state first, a noble its own manor | 12-22 |
| D8 | Each kingdom's king has a different character. Three ways to fill the treasury: transfer (양도), free loan (무상임대, only the principal is repaid once the finances are stable), loan (대출) | 12-24 |
| D9 | Tolls are due per territory (a region), not per place: "영토마다" | 12-25 |
| D10 | Policy follows the Friedman monetarist line: fixed money growth, no mint lobby, bonds only as tax drawn forward, no default | 12-20, 12-22 |
| D11 | "정부 정책으로 기준이자율 정하고 그에 기반한 각자의 이자율로 함": the government's base rate stands under every rate | 12-26 |

Kept as approved: the merchants' nine types with their yearly selection (DEC-099 and the merchant plan) and the owners' aid habit (DEC-149).

## 3. The picture

| Kind | Dispositions | The game it plays | Gets it |
|---|---|---|---|
| Households of a place | investing: trend, value, safe | buyers against sellers of the same fund | drawn from the seed |
| Noble house | investing (same set) and ruling: improver, extractor, matcher | works, relief and, where it holds a territory, tolls against its neighbours; capital for the state against its own land | drawn |
| King (royal house and crown purse) | investing and ruling (same sets) | tariffs against other nations; the state's need against his own purse | drawn |
| Wholesaler | thin margin, stockpiler | bargaining with sellers who can walk on | drawn |
| Trade bank and its fund | expander, prudent, matcher | rate competition with the postal bank | drawn |
| Guild | undercutter, cartel | premium competition or tacit agreement | drawn |
| Company, private enterprise | the aid habit they have | paying for lobbying or riding free | as today |
| Carrier, trading company | bold, normal, cautious | repeated game with a reputation | from the founder |
| Merchant | the nine types it has | arbitrage, selected by success | as today |
| State enterprise, facility, mint, treasury, postal bank, venture, player | none | section 7.11 says why | - |

## 4. Goals, non-goals, anti-goals

**Goals.** Every kind with an open decision has 2 or 3 strategies that a player can tell apart. Each strategy answers one stored number of the other side. Houses consume, invest and rule. The coins of the wholesaler and of the crown have a way on. All of it cheap and the same on every machine.

**Non-goals.** The manor and the corvée, standing and privileges for one party, requisition, price control, export bans (they stay with the seasons, manor and patronage design). War, marriage, succession. Learning or evolution of any kind but the merchants'. New screens: the engine offers views, the client comes later.

**Anti-goals.** A disposition nobody can notice. One that always wins. A lord who starves his village for rent. A toll war that stops trade. Any path by which a character makes money, moves the money rule or breaks the bond rule. A tuning table so large that the balancing cannot finish.

## 5. How it works today (what the change touches)

- **Purse of a house.** Each city and village has a house, each nation a royal house (`agents/nobles.rs`). A house gets a share of the tax of its places, spends 2% of its purse a week, all of it as wages to the households, buys treasure with a tenth of its outflow, and pays the town's requests. It holds no security.
- **Savings of households.** Each week a place puts part of its idle money into the better bank's term deposit, then part of the rest into units of one fund (`private_banks/fund.rs`, `step`). It takes money out only when it is short. Funds buy new shares and bonds. `subscribe` and `redeem` take any `Account` as holder; the player uses them too.
- **Share price.** One premium per continent moves with credit, last quarter's change, short sales and idle money (`asset_markets.rs`, `reprice`).
- **Tolls.** On the tile map a toll is due where a road leads into another territory (a region) and at each landing in a port, at the rate of that region times the nation's step (`world/gates.rs`, `world/extras.rs`). Inside a territory there is none (D9). All of it goes to the treasury. No house sits on a region: houses belong to cities, villages and nations.
- **National policy.** Once a year influence from assets, jobs and lobbying is summed; a policy moves one step when the net is at least 10% of the total. Each step already taken in either direction adds another 10% (`policy_system.rs`, `resisted`; DEC-058).
- **Works.** `world/works.rs` keeps one record per work on tiles: kind, tiles, grantor, holder (nation, player, nobody), duty, loss. The state plans up to three works a year and builds one at a time (`state_projects.rs`).
- **Crown purse.** It gives the treasury each week what it lacks to its target plus its arrears, as a gift. The bond design calls this a stopgap "until the rules of character exist" (8a).
- **Wholesaler.** One per market with opening stock. It buys from merchants and facilities with its own coins; households, facilities and merchants can all buy its stock. So the bridge of D5 stands on the goods side. On the money side it is a dead end (L1).
- **Size of the full map.** 25 nations, 50 territories, 250 cities, 1,250 villages. The first city of each nation is the king's own.

## 6. Approaches

1. **Each kind its own set (picked, D2).** 2 to 4 strategies from the kind's own competition or bargaining, with a reaction. Costs more rules and more numbers. It fits the king's three ways and "a noble puts its own manor first" as they are, and it fills the gap that the check showed.
2. **One shared set for all** (cautious, reciprocal, self-interested). Easy to learn and small. Dropped: the same word would mean something else for a bank and for a lord, and the user's own rules for kings do not fit into it.
3. **Only different numbers per member, no reaction.** Cheapest. Dropped: participants would differ and still not look at each other.

Within approach 1 two sets are shared where the decision is the same **[Call]**: *investing* by households, nobles and kings (D3: "similar to households"), and *ruling* by nobles and kings.

## 7. Design

### 7.1 Rules for all dispositions

- **C1 [Call]** One byte per row, drawn once: `DetRandom::for_key(seed, 0, det_hash::of(<stream>), row, 0)`, one `next_fx01` against shares in permille from the data. Shares that do not add up to 1000 are refused at load. This is the pattern of `aid_habit`.
- **C2 [Call]** Fixed for the life of the row. Only merchants change by selection. With two banks or a handful of guilds in one place, selection would have nothing to select from.
- **C3 [Call]** A reaction reads only what was stored at the last review (last quarter, last year), never a move of the same week. So the order of rows cannot matter.
- **C4 [Call]** Every value a strategy moves has a floor, a ceiling and a step of one per review.
- **C5 [Call]** Whatever the player controls has no disposition; the player's own setting holds.
- **C6 [Call]** No rule here creates or destroys a coin. All of it is `transfer`.

### 7.2 Investing: households, nobles, kings

**The game.** Buyers and sellers of the same fund. If all follow the trend, the price runs away and falls; if all wait for a bargain, nothing moves. A mix has both sides.

| Type | Puts idle money into the fund | Takes gains |
|---|---|---|
| Trend (추격형) | while the market's expectation is above 0 | when it is below 0: sells a quarter of its units each quarter |
| Value (가치형) | while the premium is at or under the buy line (1000 permille) | when the premium is at or over the sell line (1200): a quarter of its units |
| Safe (안전형) | never; term deposits, and for a house bonds | sells what units it has, a quarter of them each quarter |

- **I1 [User D3, form Draft]** Households keep today's order: deposit first, then fund, out when short. The type only decides whether the fund step happens. Money not put into the fund stays with the household and may go into a deposit the next week.
- **I2 [Draft]** A house uses its purse in this order: (1) its **keep**, `house.keep_weeks` (39) weeks of its average income of last year (tax, aid, tolls, dividends); (2) what it has set aside for works that serve (G4); (3) help for the state (G13, G14); (4) the splendour race (N1 and G4, including savings for a villa or castle); (5) of the rest, `house.invest_permille` (500) goes into the fund once a quarter, in week `node % 13`. The keep hangs on income, not on the purse, so that investing does not shrink it. At the ordinary pace of 2% spending a week it leaves about three quarters of the income for consumption and wages and one quarter for the rest. The first year counts a full year of the house's expected tax as last year's income. **[Call, re-check]** It was the opening purse at first, but the full map starts houses with an empty one.
- When the purse at that week is under what the house still needs until the next tax, it gives back units for the gap, whatever its type. What it needs is the keep times the weeks left in the year over 52. **[Call, re-check]** Household tax comes in once a year, in the first week. Measured against the whole keep, a house would buy in spring and sell most of it back in autumn, every year.
- **I3 [Draft]** A safe house also offers for bonds, state and company, as groups do at the bond desk, and resells them there when it is short.
- **I4 [Draft]** Units bought less units sold by these rules join the week's flow on the continent's stock market, as short sales do today, with a weight of their own (`invest.flow_weight_permille`). Without it a sale at the top would not press the price. **[Lead 12-29]** This flow is divided by the market value plus the value of the continent's funds (units times unit price, before the week's buying and selling), because the money goes into the funds, which the market value does not count, so that against the market value alone the result hung on the size of the world.
- **I5 [Call]** Houses trade through fund units, not single shares. The share table is searched row by row, so 1,500 houses with rows per facility would be a scan that grows with houses times facilities. The one exception is a farm the house built itself (7.4, G6).
- **I6 [Draft]** The crown purse invests too, by the king's type. It keeps as much as the treasury's own target; half of what is above goes into the fund each quarter. When the treasury needs more than the purse holds (G10), it gives units back; it sells for no other reason. Without this the purse of a solvent nation would only buy treasure, or pile up where none is on offer, as it does today (L2). A safe king's two purses buy company bonds instead **[Call, re-check]**; otherwise three kings in ten would keep both purses out of the market.
- **I7 [Call] Investing and national credibility.** The figure of Plan 4c, 5.1b counts the custody and the placeable money of groups and of the player only (`national_credibility.rs`, `entrusts_at`). The purses of houses, of the crown and of households stand on neither side of it, so what they buy or sell by type does not move it. Two rules keep the king out of the bond spread for good: a house and the crown purse open no term deposits (households do), because the deposit rate sets how much custody the groups keep; and the king's two purses buy no bonds of their own state, whatever his type. What he gives the state goes by G10 alone. What remains is wanted: his votes and works change the tax that comes in, and through it the debt ratio, as any policy does.
- The household shares a nation holds directly from earlier sales stay as they are. The same holds for facility shares that a player sells and the owning group cannot pay (user, 12-27; order U, under review): the households of the nation bid for them with their weekly offer at the bond desk, as one holder, and the investing type does not filter that bid **[Call]**. A place that keeps out of the fund has more idle money and so offers more, by today's rule.

### 7.3 Houses as consumers

- **N1 [User D3, form Draft]** Of what a house spends in a week, `house.goods_permille` (600) buys goods for itself on its own market. The tenth for treasure stays. The rest stays wages of its servants. A royal house buys in the capital. The ordinary weekly pace is 2% of the purse. Under [SR4](2026-12-27-splendour-and-voice-design.md#82-the-race), a house can spend more on High and Best goods, Best first, from spare coins after the keep, works and the state's needs. The king adds nothing while the treasury is short.
- **N2 [Draft]** It buys what a rich household wants beyond necessities, better grades first.
- **N3 [Draft]** It buys no necessity while the place's households get less than their full supply. A lord does not eat the village's bread.
- **N4 [Draft]** What it wanted and did not find counts as unmet demand of that market, so prices, makers and merchants see it. What it did not spend stays in the purse.

### 7.4 Ruling: nobles and kings

**The games.** Between neighbouring lords: a merchant pays at every gate, so each lord gains by a higher toll and all lose when trade goes elsewhere. Between vassal and lord: aid for protection (built). Between house and state: capital for the state or for one's own land. Between kings: tariffs answered by tariffs.

| Type | In a word | Answers |
|---|---|---|
| Improver (육성형) | cheap roads, works, relief; earns through growth | the need of its place |
| Extractor (징수형) | takes what the road bears | its own toll income of last year |
| Matcher (맞대응형) | does what its neighbours did | the neighbours' steps of last year |

**Who rules what (D4, D6, D9).** Every house decides relief and works for its own place. The toll belongs to the territory, so **the house that holds the territory's core town sets it**. On the full map that is 25 noble houses and, for the 25 territories with a capital, the king. The lords of the other places have no toll to set. **[Draft]**, because it joins two of the user's decisions: lords set tolls (12-27), and tolls are per territory (12-25).

**The lord's policy.** Once a year, right after the national review.

- **G1 [Draft] Toll.** A step of the house's own on the rate of its territory, -2 to +2, 10% each, on top of the map's rate and the nation's step.
  - Improver: one down while its purse covers its keep, one up when it does not.
  - Extractor: keeps going in the direction of its last change while the toll income of its territory rose, and turns when it fell. The first move is up.
  - Matcher: one step toward the mean step of its neighbours: the territories its roads lead into, whoever holds them, abroad too.
  - For relief and works the neighbours are the places at the other end of the roads that start at the place.
- **[Built, DEC-159] G1 and discontent.** An improver does not raise his toll while the mean figure of the cities in his territory is over 300, even with an empty purse; he holds. An extractor reads toll and tax together, so a toll that costs more tax than it brings turns him round.
- **G2 [Draft] The lord's part.** `lord.toll_share_permille` (300) of the toll of its territory goes to the noble house that sets it, the rest to the treasury as today. The king takes no such part: his house puts the state first (D7), and in his territory the treasury's target stands where a noble's keep stands in G1. The house's part is not the state's tax and does not count for the bond limit (bond design, A2). The treasury loses that part; the balancing has to weigh it.
- **G3 [Draft] Relief.** A house may forgo part of its *own* share of the tax at its place, in steps of a quarter up to half. The payer pays that much less; the shares of the lords above and of the state are untouched. An improver gives one step more in a year when the necessity supply of the place is under 900 permille and its purse covers its keep, else one less. An improver gives that step also when the discontent of the place is over 300 (`discontent.answer_permille`, DEC-159). An extractor gives none. A matcher moves toward its neighbours' mean. It holds for everyone at the place; relief for one party stays with the patronage design. Relief covers the yearly tax of households, facilities and merchants, which is split by place in one function (`nobles.rs`, `collect_tax`); the quarterly tax of trading companies and carriers stays as it is **[Call]**. A royal house can forgo its share as holder of the city, not the royal share it takes everywhere.

**Local works (D6).** Paving and farmland keep the state's placeholder prices, building time and limits. The other buildings use the building race rules.

- **G4 [Draft]** A house builds one work at a time from its own purse. The work usually stands in the land of its place. A checkpoint may stand on a free tile at the edge of its territory, outside that place's land. At the yearly review after toll and relief, the house saves the share below from what is above its keep, up to the price of the work. With nothing to build the sum is free again. Once the sum covers the price, the house can open a site. The site pays for materials and wages week by week (BM1–BM4). Paving still covers up to 3 tiles of a road from the place, and farmland takes one tile. Harbours, mines and highways stay state works. The historical scale was 1 to 3 tiles for nobles and about 8 for royal works (tile design, 7.7).

  **[Lead 12-30, company founding NC5]** In New Year week, built farms open, waiting farms may be given up, and the yearly works review sets aside this year's share after taxes and aid, before investment checks the first place. A house can put only the money above its keep and the total set aside for works into a company.

| Type | Sets aside, of what is above the keep | Builds |
|---|---|---|
| Improver | 800 permille | farmland while necessities are short and a tile is free, then a temple while discontent is over 300, then a road. Never a villa or castle |
| Extractor | 400 permille | alternates a work that pays and a building that shows (BC2). Of wall, checkpoint, farmland and road, takes the one that pays back soonest within 8 years. Farmland counts the house's share of expected profit, and roads require a toll share. If either list has no candidate, takes from the other |
| Matcher | 500 permille | the last kind a neighbour or its rival finished within a year, if it may stand here |

For the lists and savings, see [BC1–BC4](2026-12-27-building-race-design.md#82-who-builds-what). A house applies the base share above to works that serve. For a villa or castle it saves after helping the state and multiplies the share by its race pace. The king saves nothing for show while the treasury is short.

- **G5 [Draft] Road.** Its site pays for materials and wages weekly under G4. Once the paving is finished, the holder in the record is the house, the duty is upkeep, paid weekly from its purse to the households where the road starts. Paving that is not kept decays and is lost, as today. The house gets no new right by it: a better road brings trade, and with it tax, to its place.
- **G6 [Draft] Farmland.** Same tile, seed and cap rules as the state's. The house pays the cost of preparing the field weekly through the site. When the field is ready and the farm can open, the house pays the opening cash and seed. The farm belongs to a private enterprise of the place, not to the state enterprise; the house gets `lord.farm_share_permille` (400) of its shares and with them its dividends. This is one row in the share table per farm built.
  - **[Call] Who holds the rest.** The enterprise holds the other 600 permille as its own shares and pays no coins for them. It brings the work and carries the farm from then on: upkeep, seed of later years, debts. That is the bargain of share tenancy: the lord gives land, seed and the first coins, the family gives the labour.
  - **[Call] What kind of company.** By the user's rule of 12-23 (liability per stake, form of the stake) the farm is a **limited partnership**: the enterprise is the working partner with unlimited liability, the house a silent partner who can lose no more than it put in, and the stakes are closed. The house does not sell its stake, and the farm issues no traded shares while the house holds it. A share row held by a house means exactly this, so no new column is needed.
  - **[Call]** Where the place has no private enterprise, the house founds one with its opening stake, as the state's works do today; the opening stake is reserved with the field cost and paid when the farm opens.
- **G7 [Call]** State and house do not plan the same tile; the state's plan runs first in the year.

**The king.**

- **G8 [User D4, form Draft] National policy.** The review of DEC-058 stays: yearly, weighted, one step. The king now has a weight of his own: half of all others together (`king.weight_permille` 500), a third of the whole. Alone he carries a policy to step 3 of 5; starting from the middle, about two thirds of the others against him move it the other way. So lobbying, the player's too, stays worth its price. An improver votes for lower tolls and fewer licences while the treasury is at its target, else for higher ones. An improver king whose cities have a mean discontent over 300 does not vote for higher tolls (DEC-159). An extractor votes on in the same direction while the income from tolls and licences and the tax of the king's house together rose, else the other way (DEC-159; one reading for the nation). A matcher votes toward the mean toll step of the other nations of the continent. That is the first time one nation reads another's policy (R5). The national step is one number for all territories of the nation, as today: a king who answers a foreign tariff raises his inner gates with it. A border tariff of its own is left out **[Call]**.
- **G9 [Draft] Royal works.** The type tilts the share of the treasury's excess that goes into state works: improver +200 permille, extractor -200, matcher 0. State works use the same weekly sites (G4). The three additional candidates in [BC5](2026-12-27-building-race-design.md#82-who-builds-what) fit within the existing limits of three works per year and one site at a time. An improver can propose a temple in the most discontented eligible city above 300. An extractor can propose a city wall or a checkpoint in royal territory, whichever repays the treasury soonest within 8 years. A matcher can copy the latest of those buildings finished by a neighbouring nation within the year. Walls and checkpoints in royal land are state works.
- **G10 [User D8, mapping Draft] Filling the treasury.** The amount and the time stay as today: what the treasury lacks to its target plus arrears, each week, as far as the crown purse reaches, and the emergency bill. Only the form changes.

| King | Form | What follows |
|---|---|---|
| Improver | transfer (양도) | nothing is owed |
| Matcher | free loan (무상임대) | the principal is repaid once the finances are stable |
| Extractor | loan (대출) | principal and interest, at the rate of the state's bonds, are repaid once the finances are stable |

- **G11 [Draft] A king's loan is not a bond.** Free loan and loan stand in one small ledger, one row per lender. They count neither in the bond limit nor in the debt ratio. If they did, the king's type would decide whether the state debases its coin: a debt ratio of 900 permille is one of the two tests (`credibility_math.rs`, `should_debase`), and D10 keeps character out of that. This departs from the lead's proposal in section 8 of the bond design ("a contract like a bond"), which was never decided. No king withholds help while the purse has coins, and none asks his money back early: the royal house puts the state first (D7).
  - **[User 12-27, by the approval]** With G11 no figure of the state shows which way the king chose. The summary of 12-24 (a reference, not a decision) notes that the three ways read differently from outside: a transfer is good for the state's credit, a free loan signals a passing shortage. So G11 stays, and the state **publishes what the state owes the crown and the nobles** as a figure in V1. The player can read the signal; no rule reads it.
- **G12 [Draft] Repayment.** "Stable" is 13 weeks in a row at or above target without arrears. Then at most half of the week's excess repays what is owed, split by the sums; interest first. A loan of this ledger has no date, so it is never late and bears no statutory interest (D11).
- **G13 [Draft] Two purses, one hand.** When the crown purse falls short of G10, the king adds from the royal house's purse above its keep. The accounts stay apart, as the bond design wants.

**Nobles and the state.**

- **G14 [User D7, mapping Draft]** Only when the treasury is still short after the king, and only from what is above the keep and the sum set aside for its next work: its own manor first. At most `house.lend_permille` (250) of that, once a quarter.
  - Extractor: buys state bonds that the state offers anyway, as any buyer does, inside the bond limit.
  - Matcher: free loan, if its lord kept the contract last year.
  - Improver: free loan, only when there is nothing left to build.
  - **[Draft] Asking back.** A noble may ask its loan back in the quarter in which its purse is under what it needs until the next tax (I2) and it has no fund units or bonds left to give back. Asking changes only the order: the money is that of G12 and no more, and nobles who asked are paid from it first, before the other nobles and the king. So a recall can cause no arrears and never comes before bond service. The voice (G15) shrinks with what is repaid.
- **G15 [User D7, form Draft] Voice.** What a house has placed with the state (bonds, free loans, on the average of the year; a gift in the year it is made) counts as influence in the national review, with the weight of lobbying. Its vote follows its type as the king's does. A house also gets its share of the national splendour pot, even if it placed nothing with the state. The share uses the four quarterly readings (SV1–SV3) and follows the same vote direction.

**What a character never touches (D10) [User].** Money growth, the base rate and the statutory rate of late debts (D11), minting, debasement, the bond limit, the order of service, default. None of these rules reads a disposition or the ledger of G11.

### 7.5 Wholesaler

**The game.** Bargaining. In its market it is the only dealer, but a merchant can carry on to the next place.

| Type | Least margin on a purchase | Stock it aims at |
|---|---|---|
| Thin margin (박리다매형) | 20 permille | 4 weeks of sales |
| Stockpiler (비축형) | 80 permille | 12 weeks |

- **W1 [Draft]** The margin of the type replaces the fixed one of 1 gold where it is larger. A dealer pays sellers less by that much; the sale price is the market's as today.
- **W2 [Draft] Reaction.** Each quarter: if it bought fewer units than the quarter before while buyers went unserved, its margin is halved, twice at most; else it returns one step.
- **W3 [User D5, form Draft] The bridge has no hoard.** The dealer acts for the market. Once a quarter it keeps its working money, `wholesale.keep_weeks` (13) of its weekly purchases and at least its opening coins. On the rest it pays the company-tax rate at its place, and what remains goes to the households of that market. This closes L1 and answers the open owner question of DEC-143: the dealer has no owner, the market it serves has the gain. **[Lead 12-29]** In a quarter in which a dealer bought nothing it pays nothing out, neither tax nor to the households: opening coins are 0 in the code, so the floor of the draft does not exist, and an idle dealer with an empty shelf could never buy again.
- **W4 [Draft]** It serves all three sides at the same price, has no vote and buys no securities. An agent of the market takes no side.

### 7.6 Trade bank and its fund

**The game.** Rate competition between two. The postal bank is half national and keeps to the data's defaults, so it is the fixed yardstick.

| Type | Loan rate | Term margin | Own money invested |
|---|---|---|---|
| Expander (확장형) | -100 permille of the rate | 150 | 40 |
| Prudent (보수형) | +50 | 250 | 10 |
| Matcher (맞대응형) | each quarter, just under the postal bank's last rate, at most 200 either way | 200 | 20 |

- **B1 [Draft]** These are three of the four fields of `BankPolicy`, which today only a player's bank uses. The bounds stay. The dividend stays the default. The fund fee stays the same for all **[Call]**: households pick the lower fee before anything else (`chosen_fund`), so a cheaper fund would take every new coin for good.
- **B2 [Draft]** The fund of a prudent bank buys no new shares while the premium is over 1100 permille. The others buy as today (R2).
- **B3 [User D11, form Call] What the offsets apply to.** The government's base rate stands under every loan rate (`loan_interest_per_year`, one for all nations today). A lender's own rate is the base rate, raised when its reserves run low (`finance_system.rs`, `loan_rate`). The offsets of the table are permille of that own rate. The matcher reads the postal bank's own rate of the last quarter and sets its offset so that it ends just under it. No type moves the base rate, nor the statutory rate of late debts, which hangs on it.
- Full reserves (DEC-144) stay: a bold bank lends its coins sooner, it makes none.

### 7.7 Merchant guild

**The game.** Insurance of a trip: undercutting against tacit agreement. **[Built, DEC-159]** The rules belong to the merchant guilds, one a region. The rivals are the guild where the trip starts, the guild where it ends and the merchant's own.

- **U1 [Draft]** Each of these guilds with enough cash offers insurance: at least what it paid in claims last year. The merchant takes the cheapest, its own at the member rate, wherever the trip goes; on a tie its own guild, then the lower row. A guild that keeps another coin is paid through the exchange, and passed over when the exchange cannot reach that coin. With no able guild the household insures, as today.
- **U2 [Draft] Undercutter (할인형):** 10% cheaper each year while its premiums covered its claims, at most 30%; else 10% dearer again.
- **U3 [Draft] Cartel (담합형):** keeps the standard premium while no undercutter in the regions its roads lead into is under it. When one is, it goes to that rate the next year, and back after a year without undercutting. It never follows another cartel.

### 7.8 Company and private enterprise

**The game.** Lobbying is a common good: every maker of a good gains by its protection, whoever pays (R7).

- **O1 [Draft]** No new byte: the aid habit says it. Customary owners pay 5% as today. Calculating owners ride free: they pay only when their influence last year was at least 50 permille of the nation's. The owner's own influence and the national total both include their allocations from the splendour pot (SV1). Frugal owners pay nothing. What they want still follows from their own trade; DEC-059 stands.
- Guilds, state enterprises and the player are customary there and stay as they are.

### 7.9 Carrier and trading company

**The game.** A repeated one. Today they ask the lowest price that gains, always, so a good name earns nothing (R3).

- **T1 [Draft]** The style comes from the founder: the personality of the merchant who founded it (bold, normal, cautious). Firms of the opening world draw by thirds. Markup on the least price: bold 0, normal 50, cautious 100 permille, never so much that the customer gains nothing.
- **T2 [Draft]** A firm's record: loads carried and loads late or lost by its own fault, halved each year. The expected damage from it goes into the customer's comparison, in the place that exists for it and is always empty (`CarriageFaultForecast`). So a dearer firm with a clean record can win.

### 7.10 Merchants

Nothing changes in the nine types. They gain two choices, both by price: the insurer (7.7) and the carrier by its record (7.9). The idle wandering by personality (merchant plan, decision 5) stays in its own plan.

### 7.11 Kinds without a disposition

| Kind | Why |
|---|---|
| State enterprise | does what the nation's policy says; the king's type reaches it that way |
| Facility | its owner decides |
| Mint, treasury | bound by rules (D10); a character there would be a mint lobby |
| Postal bank | half national; the yardstick of 7.6 |
| Sea venture | one decision, by a profit test |
| Households, beyond investing | the rich of a place race by their existing investing type (SR3–SR4), which affects demand for High and Best luxuries after necessities. The rest of the households still buy by price and income from the place's shared purse |
| Player | chooses |

### 7.12 How two kinds meet

Tolls are between territories; relief and works between places.

| Pair | What happens | Settles? |
|---|---|---|
| Extractor beside extractor | tolls rise until income falls, then turn back | swings within the bounds |
| Matcher beside matcher | both go to the middle | yes |
| Matcher beside improver | tolls fall together | yes, best for trade |
| Extractor on the only road | milks it; the merchant plans around it | yes, at the top |
| Undercutter and cartel guild | a year of cheap premiums, then truce if the undercutter runs losses | in cycles |
| Two cartel guilds | standard premium | yes; the merchant pays |
| Expander bank and postal bank | cheap loans until the bank's own coins run low | bounded by reserves |
| Trend and value investors | trend lifts the price, value sells into it | the wanted tension |
| All trend on one continent | heats and bursts under the rules of DEC-131 | no; rare by the shares |
| Thin-margin dealer and passing merchants | merchants stop more often | yes |
| Calculating owners only | nobody lobbies, the king decides alone | yes |
| Extractor king, poor treasury | the debt to him grows, paid only from later excess | bounded by his purse |

### 7.13 What the player sees

- **V1 [Draft]** Shown in one line: the ruling and investing type of the house of a place and of the king, the type of a bank, a guild and a wholesaler, with the current step (toll +1, relief a quarter, premium -10%). What a ruler is known for is public. Also what the state owes the crown and the nobles (G11).
- **V2 [Draft]** Not shown: owners' habits, founders' styles, merchants' types. The player learns them by dealing with them; a firm's record is shown.
- The engine offers views only. The screens are a later client task.

### 7.14 Saves, sameness, cost

- **Save [Call].** New section `agents.dispositions`, version 1: per place the ruling and investing type of the house and the investing type of the households, per group one style byte. New section `agents.local_rule`, version 1: per territory toll step and direction and the toll income of this and last year; per place relief step, sum set aside, income of this and last year; per lender what the state owes. New section `agents.trade_books`, version 1: per guild premium step, premiums and claims of the year; per wholesaler margin step and units bought of two quarters; per carrier and trading company loads and faults. The works section goes up one version for the holder "house". A save from before these sections does not load, as with every such change today; the engine says so and no converter is written (corrected on 2026-12-27).
- **Same everywhere [Call].** Keys by row, ordered maps, no hash order. Results must not depend on the number of workers.
- **Cost [Call].** About 120 houses act a week for investing; tolls are one pass a year over 50 territories, relief and works one over places and their roads. Per trip the insurer is a look-up of two values. The search in `FundUnits` goes row by row and would get twice as many rows; it needs an index by fund and holder.

### 7.15 Data keys (new, placeholders)

| Key | Value | Rule |
|---|---|---|
| `invest.household_trend/value/safe_permille` | 300/200/500 | 7.2 |
| `invest.house_trend/value/safe_permille` | 300/400/300 | 7.2 |
| `invest.value_buy_permille`, `invest.value_sell_permille` | 1000, 1200 | 7.2 |
| `invest.sell_permille`, `invest.flow_weight_permille` | 250, 250 | 7.2, I4 |
| `house.goods_permille`, `house.lend_permille` | 600, 250 | N1, G14 |
| `house.keep_weeks`, `house.invest_permille` | 39, 500 | I2, I6 |
| `rule.improver/extractor/matcher_permille` | 400/300/300 | 7.4 |
| `lord.toll_step_permille`, `lord.toll_max_steps`, `lord.toll_share_permille` | 100, 2, 300 | G1, G2 |
| `lord.relief_step_permille`, `lord.relief_max_permille`, `lord.relief_need_permille` | 250, 500, 900 | G3 |
| `lord.work_improver/extractor/matcher_permille` | 800/400/500 | G4 |
| `lord.road_tiles`, `lord.payback_years`, `lord.farm_share_permille` | 3, 8, 400 | G4-G6 |
| `king.weight_permille`, `king.project_tilt_permille` | 500, 200 | G8, G9 |
| `crown.stable_weeks`, `crown.repay_permille` | 13, 500 | G12 |
| `wholesale.thin/stock_permille` | 500/500 | 7.5 |
| `wholesale.margin_thin/stock_permille`, `wholesale.weeks_thin/stock`, `wholesale.keep_weeks` | 20/80, 4/12, 13 | W1-W3 |
| `bank.expander/prudent/matcher_permille` and the values of the table in 7.6 | 400/300/300 | 7.6 |
| `bank.prudent_premium_permille` | 1100 | B2 |
| `guild.undercut/cartel_permille`, `guild.premium_step_permille`, `guild.premium_max_steps` | 400/600, 100, 3 | 7.7 |
| `policy.free_ride_permille` | 50 | O1 |
| `partner.markup_bold/normal/cautious_permille` | 0/50/100 | T1 |

## 8. What changes in approved texts

| Text | Change |
|---|---|
| DEC-058 | the king gets a weight of his own, houses a voice by what they placed and their share of the splendour pot; yearly, weighted, one step stay |
| DEC-143 | the wholesaler's gain goes to the market it serves (W3) |
| Bond design, 8 and 8a | the stopgap gift is replaced by G10-G13; a king's loan is no bond (G11); the purse no longer only piles up (I6); A2 counts tolls without the lord's part |
| Tile design, 7.5 and 7.7 | a territory's rate gets the step of the house that holds its core town; where tolls are due stays as decided. A house can hold a work; paving and farmland of nobles come forward from the manor stage |
| Kinds of company (decision log, 12-23) | the lord's farm is the first limited partnership; that kind was planned for the manor and patronage design |
| Seasons, manor and patronage design, 5.6 and 11 | "a lord's policy for a fief" was taken off hold in this design for toll, relief, paving and farmland. Further works follow the building race design. The other manor policies stay on hold. The harvest temperament (M8) should follow the ruling type when stage 2 is built, not draw a second one |
| Plan 4a, O4 and P-rules | a trade bank run by an NPC uses its type's policy |
| DEC-057 | the merchant picks its insurer |

The decisions get their DEC numbers when the lead enters them at the build.

## 9. How it is checked

**Mechanical tests, short.** Each draw gives its shares over 10,000 rows within 2%. Each rule table above as a vector test: input numbers, expected step. Coins are conserved over a year with all rules on. Same result with 1 and 8 workers. Save, load and go on gives the same week. With the same books, money growth, the debasement test and the bond limit give the same answer for every type of king and any sum owed to him; so do the base rate, the statutory rate and national credibility. A noble who asks its loan back leaves the week's total repayment unchanged. A lord's toll never leaves its bounds. Works share a tile only where the tile design allows it (a road over farmland).

**For the balancing (long runs, asked for first).** Coins held by wholesalers over years fall to their working money. No type of any kind holds over 60% of its kind's coins after ten years (a trial line, to be set then). Trade over places with extractors is lower but not zero. The treasury is not poorer than before by more than the lords' toll part. Share premiums stay inside the bounds of DEC-131 at no more bursts than before.

## 10. Build order

Built right before the balance patch stage. Each stage can stand alone; a later one may be dropped.

1. The table of dispositions, the draws, the save sections, the views.
2. Houses as consumers and investors; households' investing types.
3. Wholesaler: margin, reaction, way out for its coins.
4. King and treasury: the three forms, free loans, king's weight, voice of the houses.
5. Lord's toll and relief.
6. Lord's works.
7. Trade banks and funds; owners' lobbying.
8. Guild insurance.
9. Carriers' and trading companies' markup and record.

Stages 2 to 6 carry what the user asked for by name; 7 to 9 are the other kinds of the list.

## 11. Left to the builder

- How a house's purchase enters the market. Proposed: the pattern of `treasure_demand.rs`, with the unmet wish added where facilities' unmet input demand is (`MarketStore.input_bid`).
- Where the toll of a territory is counted. The payments run through several paths; one counter per territory and one weekly transfer to the house may be simpler than splitting each payment.
- How a trip already under way remembers its insurer, since that guild owes the claim.
- The holder ids of houses in the bond and share tables, apart from groups, nations, funds and the player.
- How the founder of a firm is found, and what stands for "weeks of sales" in the dealer's forecast.
- Names of types in code, file cuts within the limits of the refactoring standards.

## 12. Open points

- **Markets without a dealer.** A market without opening stock never gets a wholesaler (L1). How many there are on the full map is not counted. If it is many, a founding rule is needed; that would be a question for the user.
- **How large the wholesalers' hoards are** is not measured (F2). It decides how much W3 pays out in the first quarter; it may need to be spread over a year.
- **Houses pay no income tax** on dividends and gains. Kept so; a tax would change the noble privileges, which belong to the patronage design.
- **Claims that a guild cannot pay** (decision log, 12-26) become smaller when several guilds insure, but the rule for them is still open there.
- **What a house can afford.** Whether purses reach the price of a road or a farm at today's placeholder prices is not checked. Balancing.
- **Territories without tiles.** On maps without tile roads every place is still a gate. There the step holds for all places of the territory.
- Nothing here was simulated. The tables in 7.12 are reasoning, not results.
