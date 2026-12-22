# Economy flow design: the request board

Date: 2026-11-15. Status: approved by the user on 2026-11-15; section 12 amendment approved 2026-11-16. Korean copy: `2026-11-15-economy-flow-design.ko.md`.

**[User]** marks the user's decisions; **[Call]** marks the planner's proposals.

## 1. Intent

Step 3a put the 98-good catalogue into the game, but its 30-year check failed: raw goods pile up in one
city while the facilities that need them starve in another. In free mode, year-1 bankruptcies are
13/8/22% (seeds 1-3) and a 45-59% wave hits in year 4. Bread, clothes and hand tools are not made every
year, and the cart chain never runs. The teaching scenarios use fibre and salt as stand-ins for hand
tools and jewellery.

This design makes goods flow to where they are needed, in a way that keeps trade at the centre of the
game and fits the fantasy setting.

## 2. Why goods do not flow today

1. **Where a facility buys.** It buys inputs only from its own node's market and its ancestors' (DEC-004).
   It never sees a sister city or its own villages.
2. **Where output goes.** A producer sells to the nearest market that trades the good, which is often a city
   with no facility that uses it.
3. **What merchants see.** Merchants choose trades from yearly published statistics (DEC-043), and sellers
   are paid only from the traders' float, which refills every 4th turn. A shortage this week cannot pull
   goods this week.

## 3. What others did (sources in section 11)

- **Victoria 3**: one market per nation; buildings buy inputs from it, and poor infrastructure lowers market
  access, so a state leans on local goods.
- **Victoria 2**: domestic demand first, leftovers on a world market.
- **X4: Foundations**: a station short of resources posts buy offers; traders act on live offers and haul the
  goods.
- **OpenTTD (cargodist)**: demand between stations is set first, then cargo is routed to meet it.
- **Spatial price equilibrium** (Samuelson; Takayama and Judge): goods move between two markets only when the
  price gap exceeds the transport cost; at equilibrium the gap equals that cost. This is the test of
  success here.

## 4. Approaches

| | Approach | Trade-off |
|---|---|---|
| A | Regional market pool (Victoria): facilities buy from every market in their region, paying transport. | Flows for sure; removes most price gaps the player trades on. |
| B | Buy requests (X4): short facilities post requests; merchants and the player fill them. | Keeps trade central; the largest merchant-AI and performance change. |
| C | Catchment plus request signal: buy from nearby markets directly; post the rest as requests. | Smaller; regions with no raw goods still depend on merchants. |

**Picked: B, with part of C. [User]** The part of C kept is that reach is measured by physical distance,
**along roads** (travel time over the route graph), not by the node hierarchy. **[User]**

## 5. Goals, non-goals, anti-goals

**Goals**
- A body short of goods posts a public request; NPC merchants judge whether to take it and travel the roads
  to deliver it, like a quest on a guild board. **[User]**
- Requests are one more option for merchants; free arbitrage stays. **[User]**
- Only organisations post requests, not individuals. **[User]**
- The 30-year free-mode check passes the step-3a criteria: year-1 bankruptcies under 10% on seeds 1-3, and
  bread, clothes and hand tools traded every year. Raw-goods price gaps between cities settle near the
  transport cost.
- The teaching scenarios can go back to hand tools and jewellery.

**Non-goals**
- Eras changing in play, upgrades, research (their own specs).
- Household and industry demand kept apart (step 3b).

**Anti-goals**
- Goods that teleport. Every delivery travels the road and takes its travel time. **[User]**
- A board so generous that free trade dies, or so thin that nothing changes.
- A turn over the one-second web budget.

## 6. Design

### 6.1 Road distance **[User: roads]**

- Distance between two nodes is the shortest total `travel_turns` over `map_routes.csv`. Ties are broken by the
  lower total `cost_per_unit`, then by node index. **[Call]**
- Distances are computed once per world, from each node out to the largest reach any rule needs, and kept as
  a sparse table. Routes do not change in play today; if road building changes travel time (SYS-INFRASTRUCTURE),
  the table is rebuilt that week.

### 6.2 Who posts **[User: organisations, not individuals]**

| Poster | When it posts | Reward paid from | Notes |
|---|---|---|---|
| Facility (any owner) | its input store will run out within 4 weeks at its recipe's rate (section 6.8) | the facility's cash | a player-owned facility posts only if the player turns it on for that facility **[Call]** |
| Town (a node's lord) | a necessity's supply fell under a share of demand for 2 weeks | the purse of the noble house that holds the node (DEC-076: village noble, city holder; the royal house for its domain) **[User]** | stands for households as a body; a house with no purse left posts nothing |
| State | a state project needs goods (when such projects exist) | the treasury | none in step 3a data; the rule is ready for it |
| Interest group | goods for founding or upgrading its facilities (when upgrades cost goods) | the group's cash | used once the upgrade spec lands |

Never posters: a household, the player in person, a merchant group (merchants fill requests; letting them post
would loop). **[Call]**

### 6.3 A request

Fields: poster, node, good, lowest grade accepted, quantity, reward per unit, week posted, deadline week,
escrow.

- **One open request per poster and good.** A new shortfall raises its quantity. **[Call]**
- **Quantity.** A facility asks for what brings its input store back to 4 weeks of its recipe's need. A town
  asks for the week's shortfall times 4. **[Call]**
- **Escrow.** The reward × quantity leaves the poster's cash when posted and is held by the board. A facility
  escrows only what it has above 4 weeks of its upkeep, so posting never starves it into bankruptcy; it posts a
  smaller quantity if that is all it can cover, and it does not borrow for escrow. Delivery pays from the
  escrow, so the traders' float plays no part. Unfilled escrow returns at the deadline. **[Call]**
- **Reward.** It starts at the poster's local price plus a premium, and rises each week it stays unfilled, up
  to a cap. For a facility, the cap is the price at which its recipe still breaks even. For a town, it is the
  necessity's anchor price times a factor. Numbers are config. **[Call]**
- **Deadline.** The default is 8 weeks. **[Call]**
- **Visibility.** A request is seen by merchants and the player within a road distance of its node:
  `request.reach_turns`, default 4. **[Call]** In the sample maps a village is 1 week from its city, and a
  city reaches its region and nation in 2-week hops, so 4 weeks covers a region and its neighbours. Farther
  places are reached through the aggregate flows of section 6.5 and through free trade.

### 6.4 Taking a request (NPC merchants) **[User: the merchant algorithm judges]**

- Each week a detailed merchant group with no cargo compares its best free trade with its best visible request.
  It uses one measure: expected profit per week of the trip.
- Request profit = reward × lot − buying the goods at the cheapest market it can reach − fees, per-unit
  charges and tolls on the road to the poster − upkeep for the weeks of the trip. The trip must arrive by the
  deadline.
- **Lots.** A merchant reserves a lot: the request's open quantity, capped by what its vehicle carries. Several
  merchants may share one request. **[Call]**
- **Bond. [User: a guarantee system]** Whoever takes a lot, the player or an NPC merchant, pledges a bond of
  10% of the lot's reward (`request.bond_permille`). It comes back with the payment on delivery. Past the
  deadline the reservation ends, the lot goes back on the board, and the bond goes to the poster. A taker
  that cannot pledge the bond cannot take the lot. Applying the bond to NPC merchants too is **[Call]**: it
  keeps them from hoarding lots they will not deliver.
- **Priority.** A group already bound to a supply contract (DEC-087) serves that first. Otherwise it takes the
  better of its best free trade and its best request by expected profit per week. The free-trade search
  today ranks loads by profit for one trip, so that number is divided by the trip's weeks, and the request
  side uses the same measure. **[Call]**
- **Delivery.** On arrival the merchant hands over the goods and is paid from the escrow. Goods go to the
  poster:
  - a facility: into a new per-facility **input store**, used before the market is bought from;
  - a town: into its market's stock;
  - a state or group: into its project's or facility's store. **[Call]**
- The merchant picks requests from what it can see now. Requests are live, not yearly statistics.

### 6.5 Far regions (aggregate merchants)

Regions whose merchants are not stepped one by one keep their flow model. **[Call]** Each week an open request
there is filled by a share of the quantity:
- The share follows the margin of the reward over the cheapest source plus transport, like today's flow share
  (`merchants.flow_permille`), and stays within the region's pooled capacity.
- The units are taken out of that source market's real stock and paid for at its price from the escrow; the
  remainder of the reward for those units is the aggregate merchants' margin, kept as today's flows keep theirs.
  Nothing appears from nowhere.
- Filled units arrive after the road travel time. No bond applies to aggregate fills.
This keeps the full-scale world inside the turn budget.

### 6.6 The player

- The board is a screen: requests within reach of the player's node, with reward, lot, deadline and distance.
- Taking a request makes a lot reservation on the board, like a merchant's, with the bond of section 6.4.
  The player's contract list shows it with the same fields the scenario contracts show (good, quantity,
  deadline, reward); payment comes from the escrow on delivery. **[Call]**
- The player's own facilities may post requests (opt-in per facility).

### 6.7 What stays

- Facilities still buy first from their own node's market and its ancestors (DEC-004). The board covers only
  the shortfall. **[Call]**
- All-or-nothing inputs (DEC-004) apply to the market and the input store together.
- Free arbitrage, aggregate flows, supply contracts (DEC-087) and their configs are unchanged.

### 6.8 The facility input store **[Call]**

- Each facility gets a store per input and aid good, by grade, capped at 8 weeks of its recipe's need.
- Each week the facility uses the store first, then buys the rest from its market (section 6.7); the
  all-or-nothing rule applies to the two together.
- The store does not spoil (market stock rules are unchanged).
- When a facility closes, is seized or changes owner, the store goes with the facility like its warehouse
  (DEC-052 for the player's lost facilities).

### 6.9 The start of a world **[User: as recommended]**

Every facility starts with 4 weeks of its recipe's inputs and aids in its input store, so the economy starts
as if it had been running and the first deliveries have time to arrive.

A facility founded or converted later to a recipe with seed (an input it makes itself) buys one run's seed at
level 1 from goods on sale in the input reach, paid by its founder on top of the founding cost; without that
seed in reach, or the money for it, the project drops out while weighed (user, 2026-12-22); a finished state
farm project waits week by week until its seed is on sale and the reserve can pay, holding back none of the
nation's other projects, and gives up at the next new year's planning, freeing its land and room; the work
already paid is not refunded (lead's decision, pending the user's word).

### 6.10 Determinism and budget

- Requests are processed in poster index order, and merchants in their table order. A lot goes to the first
  merchant that reserves it. There is no randomness.
- Bounds: one open request per poster and good. Boards are indexed by node, and a merchant scans only the nodes
  within its reach. The bench gate is unchanged: worst under 1 s, average under 0.7 s.

## 7. Data and config

- `config.csv`:
  - `request.reach_turns` (4), `request.deadline_weeks` (8);
  - `request.start_premium_permille`, `request.weekly_rise_permille`, `request.town_cap_permille`;
  - `request.town_short_permille` and `request.town_short_weeks` (2);
  - `request.bond_permille` (100), `request.store_weeks` (4 target, 8 cap), `request.start_store_weeks` (4);
  - per-poster on/off switches. **[Call]** values, tuned in balancing.
- No new CSV file. The board is world state and is saved.
- Saves made before this change are refused (content hash), as before.

## 8. What changes in the engine (for the plan)

1. A road-distance table (world service).
2. The board: requests, escrow, reservations, deliveries (world state, saved).
3. Posting rules for facilities and towns (towns paid by the noble house's purse, `agents/nobles.rs`). State
   and group posting comes when their goods needs exist.
4. A per-facility input store, consumed before market buying, filled with 4 weeks at world start; and bonds,
   pledged on taking a lot, returned on delivery, forfeited to the poster when late.
5. Merchant choice: requests weighed beside free trades. Aggregate regions fill requests by flow.
6. Player commands and views: list requests, take one, opt a facility in. A web board screen.
7. Fixtures re-recorded; the 30-year check rerun; scenarios S1 and S3 moved back to hand tools and jewellery
   if the economy now makes them.

## 9. Success test

- 30-year free mode, seeds 1-3:
  - year-1 bankruptcies under 10%;
  - no later year above 20%;
  - bread, clothes and hand tools traded every year;
  - the cart chain produces.
- Raw-goods price gaps between cities with a road between them are at most the transport cost plus the
  traders' margin by year 3. **[User, 2026-11-16]** Measured per raw good on each road-linked city pair:
  transport cost includes the per-unit charges, tolls and the trip's cost per unit, as a merchant weighs them;
  at least 80% of those (pair, good) entries pass. If exclusive specialty raws still fail, their distribution
  goes to step 3b.
- Bench: worst under 1 s, average under 0.7 s.

## 10. Left to the builder

- Exact reward formula constants and the town shortage threshold, tuned to the success test.
- How the board screen looks, within the existing UI style.
- Whether a lot reservation needs a cap per merchant group (one active request at a time is the default).

## 11. Sources

- Victoria 3 Dev Diary 9 (national markets): https://www.gamewatcher.com/victoria-3-dev-diary-9-national-markets-open-economic-model
- Victoria 3 Dev Diary 10 (infrastructure): https://www.gamewatcher.com/victoria-3-dev-diary-10-infrastructure
- Victoria 3 Dev Diary 143 (trade rework): https://admin-forum.paradoxplaza.com/forum/developer-diary/victoria-3-dev-diary-143-trade-rework-the-world-market.1733205
- Victoria II markets (player discussion): https://steamcommunity.com/app/42960/discussions/0/4907188445911410881
- X4: Foundations, Trading and Mining: https://wiki.egosoft.com/X4%20Foundations%20Wiki/Manual%20and%20Guides/X4%3A%20Foundations%20Manual/Trading%20And%20Mining/
- OpenTTD cargo distribution: https://wiki.openttd.org/en/Manual/Passenger%20and%20cargo%20distribution
- Spatial price equilibrium (Nagurney lecture): https://supernet.isenberg.umass.edu/courses/OIM413-Fall2018/OIM413lecture12.pdf
- Spatial modeling in transportation (UVA): https://economics.virginia.edu/sites/economics.as.virginia.edu/files/2025-04/spatial-modeling-in-transportation.pdf

## 12. Amendment 2026-11-16: money and distribution **[User: as recommended]**

Task 8 tuning could not meet section 9. A measured diagnosis (planner workspace `diagnosis-distribution.md`) found
causes that no config value reaches. These rules are added; everything above still holds unless named here.

### 12.1 What was measured

- The traders' float (one per nation) is 0 from week 5 to the end in seeds 1-3, at the Task-8 config and at the
  original one. The home-surplus sale (DEC-117/118) pays the households' uneaten home-grown goods out of the float:
  2.1M coins in week 0. Village households end up holding 7-11M against about 15k of wishes a week. Producers and
  merchants who sell to traders are paid from the float, so they are paid 20-50% of their sales and merchants cannot
  sell raws at all.
- Village raws are sold into the village's own cell (DEC-016 layout), where nothing uses them: price at the floor (3),
  thousands in stock, one road hop from cities paying 34-74. City merchants do not search village stock.
- The trader spread is a no-trade band of 1/(1 - spread): 1.33x at 250, 2.5x at 600.
- Hand tools: 2 toolsmiths (core-only) make about 16 a week against about 130 needed. Each Primary buys its aid only
  from its village cell, while the toolsmith's stock sits in its city at 19 coins. Aid lines never post requests, and
  hand tools are licensed, so 80% of merchants may not carry them.
- The year 4-5 bankruptcy wave follows from the above: facilities run at a loss on paid-short sales and live on group
  top-ups, which run out together.

### 12.2 Home surplus is sold on consignment **[User: as recommended]**

- The households' uneaten home-grown goods go into their market's stock as a consigned share owned by the node's
  households. The float pays nothing when they arrive.
- When the cell sells (to households, merchants or facilities), units come from the consigned share first. The buyer
  pays as today; the households get the trader offer for those units (price less the traders' spread) and the float
  keeps the spread.
- Spoilage takes consigned and traders' stock in proportion. Saved per cell.
- **[Call, 2026-11-16]** A cell's consigned stock may not exceed `request.store_weeks` weeks of the cell's buyers'
  demand (last price step). Surplus beyond that is eaten or spoiled at home: no goods enter, no coins move.

### 12.3 Village raws sell at the market town **[User: as recommended]**

- A facility's output goes to its own node's cell only when something at that node uses the good (household demand,
  or an input or aid line of a facility there). Otherwise it goes to the nearest ancestor's cell that carries the good
  (normally the parent city), and the producer pays the road's per-unit charge for the hop(s).
- Layout: a city carries every good its villages produce for sale. Village cells for goods nobody in the village uses
  are no longer required by DEC-016 (specialty effects on production stay).

### 12.4 Inputs and aids reach up the chain; aids post requests; tools are common **[User: as recommended]**

- An input or aid line uses its store, then its own cell, then each ancestor's cell in order (DEC-004 reads "own node
  and its ancestors" for the stock actually used, not only the cell first resolved). The all-or-nothing rule counts all
  of them together.
- Aid lines post requests like input lines (section 6.2-6.3), with the quantity that tops the aid store up to
  `store_weeks` of the line's need.
- Catalogue: `toolsmith` is no longer core-only; `hand_tools` loses the `licensed` tag. Toolsmith count follows the
  normal spawn rules; Task 8 tuning checks supply against Primary need.

### 12.5 Trader spread back to its earlier value **[User: as recommended]**

- `markets.trader_spread_permille` returns to 250. Task 8's carrier counts return to 8/6/2 before re-tuning.

### 12.6 Success test

Section 9 is unchanged. After 12.2-12.5 are built, Task 8's tuning reruns with a fresh budget of 12 runs.

## 13. Amendment 2026-11-17: households reach the market town; inputs take any grade **[User]**

A measured diagnosis of the living start (planner workspace `diagnosis-money.md`) found that the traders' float is
refilled only by household purchases, and households buy only from their own node's shelf: 75-80% of their
anchor-price demand sits in markets with no stock, so the coins they earn (wages) never come back to the float, and
producers and merchants paid from it go unpaid.

### 13.1 Households buy up the chain **[User: as recommended]**
- When a household's own cell for a good is short, the rest of its wish is bought from its ancestor markets in order
  (nearest first), the same reach inputs use (12.4), paid into that market's traders' float at that market's price.
- Demand, supply and price signals are booked on the market that sold. **[Call]**

### 13.2 Inputs take any grade **[User: as recommended]**
- A recipe's input and aid lines accept any grade of their good, preferring the recipe's grade, then the nearest
  grades. The output grade is capped by the lowest input grade used. **[Call]**

### 13.3 Checked afterwards **[User]**
- Fixed facility wages paid whether or not goods sell (the facility sector loses about 1.5M a year): re-measured after
  13.1-13.2, then decided.
- `currency.coin_supply` is not cut (cutting it alone seeds negative floats). A build guard fails when start balances
  exceed the supply. **[Call]**

### 13.4 Utilisation wages **[User, 2026-11-18]**
- Measured (living-start Task 11): fixed wages leave the facility sector about 0.7M a year short per continent and
  drive later-year bankruptcy (60/59/68%). The fixed wage term becomes `base * min(handed, capacity) / capacity`:
  `base` is today's `facility_upkeep[tier] * level`, `handed` the units of output handed to a market that week,
  `capacity` the week's output capacity; zero capacity pays zero. Output-linked wages are unchanged; money is
  conserved (the same amount debited and credited to households).
- Probe result: worst later-year bankruptcy 10.3 / 17.6 / 9.4%, year-1 0%. Year-3 raw price gaps (68-70%) are
  not fixed by wages and are ruled on separately.

