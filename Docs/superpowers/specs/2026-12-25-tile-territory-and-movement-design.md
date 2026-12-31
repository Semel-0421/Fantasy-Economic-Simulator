# Tile territory and tile movement: land first, roads on tiles, travel by the week (design)

Status: **approved by the user on 2026-12-25** ("승인"), with the lead's calls of section 3 and the changes to approved texts of section 8. Not in the approval: how a place's trading capacity is shared over its ways out (8.4, fault a), which gets a short design of its own. The user's decisions of 2026-12-25 are in section 2, the lead's calls to check in section 3. Three of those calls meet an approved rule. The user decided B and C one by one, A with the whole. Korean copy: `2026-12-25-tile-territory-and-movement-design.ko.md`. After approval a planner writes the implementation plan from this text.

Every number is marked:

- **measured**: counted on the checked-in files on 2026-12-25 (tree `a49cb928`);
- **history** with the mark of the research report (`Docs/superpowers/research/2026-12-25-early-modern-transport-territory-works.ko.md`): ● read on the page, ●* read, weak source, △ seen in a search summary only, [calc] calculated there, [inferred] the researcher's reading, [proposed] a proposal for the game. A △ or [proposed] value is not a fact;
- **placeholder**: a value to build with. The balancing pass sets it.

Money is in silver (1 gold = 100 silver). "Settlement" means a city or a village. "Office" means a region, nation or continent node.

## 1. Intent and why

Today the map is drawn on tiles, but the game is not played on them.

- The roads of the large map are the tree of parents: 1,575 pairs, one per parent link (measured). No road joins two neighbouring cities. None joins two continents.
- A road's time ignores its length. A village is 1 week from its city whether it lies 1 tile or 8 tiles away (measured).
- Terrain follows the tags of the places, and the tags are a hash of the place's key. So terrain is scattered: 25% of the land tiles have no neighbour of their own terrain (measured).
- State projects stand "at a node" or "on a route". Nothing of them is on the land.

The user wants a map that is played: offices administer, land has a holder, the player presses a way over the tiles and spends the week's movement, and the works of crowns and nobles stand on tiles and draw their legitimacy from it. The rules rest on the real world of about 1450 to 1800.

## 2. What the user decided (2026-12-25)

1. **Base of the work.** "M2 육각 지도". The hex map of the M2 client source, not the schematic map of the built client.
2. **Generator.** "A안 생성 순서 뒤집기". Land and terrain are made first, places are sited on fitting tiles, and a place's terrain tags follow its tile, not the reverse.
3. **The plan.** "각 노드는 행정적 역할만 하게하고 타일과 이동은 배너로드, 크루세이더킹즈, 문명처럼 지역노드는 일정 범위의 영토를 가지게 할거야. 조세는 하위노드에서 상위 노드로 흐르니까 문제가 없고, 유저가 노선을 직접 눌러 주간 이동력을 소모하게 하는 게임 방식으로 전략성을 늘리는 방향이 내 기획이야. 이 방식으로 귀족과 왕족이 국가/지역사업을 벌이고 실제로 타일에 적용되는 정당성도 확보하게 되는게 설계지". In short: nodes only administer; tiles and movement as in Bannerlord, Crusader Kings and Civilization; a region holds a territory of some extent; tax flows from lower to upper nodes and stays; the player presses a route and spends a weekly movement; nobles and royals run projects that apply to tiles, which gives them legitimacy.
4. **Two ways of travelling.** "모드로 설정 가능하게 하는 절충안 냄. 자유 이동 설정과 계획 이동 설정으로 마을 안에서 도시 떠나기를 누르면 선택가능하게 함. 기본적으로 온오프 버튼 하나를 놓고 계획 이동을 기본으로 잡되, 계획 이동은 목적지를 정하고 최저가격 추천 타일을 지나는 방식으로 함." In short: a mode, chosen when the player presses "leave town"; one on/off button; planned movement is the default, and it takes a destination and follows the recommended cheapest tiles.
5. **Ranking of the recommended way.** "가장 싼의 우선 순위는 기본적으로 1. 비용 2. 시간 3. 안전이며 유저가 우선순 설정 변경 가능하게 함." Cost, then time, then safety; the player can change the order.
6. **Basis.** "현실 대항해시대와 식민지 확장기 사이 자료를 기반으로 하고 싶음." Real material from between the Age of Discovery and the colonial expansion.
7. **Land outside a region's range.** "왕령 황무지로 둠". Crown waste: not some region's, not ownerless.
8. **Toll (call B).** Asked whether the toll is due per territory entered by road and at a port, or at every settlement a road passes: "영토마다". Per territory. This replaces the place of the charge in DEC-014.
9. **Danger of free movement (call C).** Asked whether it is rolled once per week of movement, or once on reaching a settlement: "주마다". Once per week. Planned movement keeps one roll per trip (DEC-026).

Earlier decisions that stay in force: DEC-151 (the toll is a travel pass paid at departure, no refund), D12 (no turning back; a loaded cart never waits), DEC-072 (state land development), DEC-075 (hex tiles; state development moves onto them), DEC-054 (roads are built, owned, kept up and decay). Section 8 names every place where a detail of an approved text has to change.

## 3. Lead's calls to check

The user can overrule each.

**First: three calls that meet an approved rule.** B and C are decided by the user (section 2, points 8 and 9).

| | Call | Rule it meets |
|---|---|---|
| A | **Original rule. The gate stands on the road.** A toll and the licence check apply when a *road* leads into a territory or across a border. Who crosses the same border off the road pays nothing, needs no licence, cannot be insured and runs the highest danger. This holds on land only: a port is a gate as well (W15). | The lead's outline says "a toll is paid on entering a territory". The user decided on 2026-12-22 that the back way pays no toll (hex trails 5.5). Building race BK4 and K6 extend land gates to watched entries (7.5). |
| B, **decided by the user 2026-12-25** | **The toll is charged per territory entered, no longer per node entered.** Inside one region there is no toll. | DEC-014 charges at every node and rejected "only at jurisdiction borders". Follows from "nodes only administer". State income from tolls falls. The other way, a toll at every settlement a road passes, keeps the words of DEC-014, but tolls pile up on a web of roads where a village stands every few tiles. |
| C, **decided by the user 2026-12-25** | **In free movement the danger is rolled once per week of movement.** Planned movement keeps one roll per trip. | DEC-026 rejected "roll per travel turn". A free journey has no known end, so one roll at departure cannot price it. The other way, one roll with the whole sum when the player reaches a settlement, keeps the words of DEC-026, but the loss then falls at the town gate and not where the danger was, and the player cannot answer it by turning round. |

**The lead's outline.**

| | Call | Section |
|---|---|---|
| L1 | One tile is about 30 km. A label for now; no rule reads it. | 5 |
| L2 | The tiles are the truth. The tile file gains each tile's holder and road. The engine derives time and cost between places from tile paths at load and again when a road tile changes, and keeps them in the tables NPC merchants read today. The player moves on tiles. | 6, 7.3 |
| L3 | Region, nation and continent are offices at their core city: no tile, no road. The 1,575 parent links stop being roads. What reads prices, taxes and markets through `parent` keeps doing so. | 7.2, 7.3 |
| L4 | A region's territory is the union of the tiles within a range of its settlements (placeholder: city 2 tiles, village 1; history: 1 to 2 [proposed]). The rest of a nation's land is crown waste: no toll, open to the neighbours, granted by the crown for works. | 7.2 |
| L5 | The land grows so that waste exists: from 1.66 land tiles a place (measured) to the smallest number between 3 and 4 that leaves enough waste (W10). If 4 does not, the tool stops and reports. | 7.1 |
| L6 | Generator repairs ride along: no terrain from a tag, a stated terrain mix, the wrap seam, coast only at the open sea, and holder, river edges and coastal flag in the file. | 7.1 |
| L7 | A village's terrain tags are read from its own tile and its neighbours. | 7.1 |
| L8 | The starting roads form a web (shortest tree plus each city's two nearest), not the ladder. | 7.3 |
| L9 | Ports and sea lanes follow the sea overlay of the M2 client. | 7.8 |
| L10 | Planned movement keeps DEC-151 and D12. The way runs over tiles; the pass is the sum of the tolls on the way. | 7.4 |
| L11 | Free movement stands outside D12: the player may stop on any tile and turn. Tolls are paid on entry, risk comes from the tiles crossed. | 7.4 |
| L12 | Arriving at a settlement ends the week's movement in both ways. The weekly allowance is one week of tile time and does not carry over. | 7.4 |
| L13 | The ranking is strict: the next criterion only breaks ties, with a stated tolerance so that ties happen. NPC merchants use the default order. | 7.4 |
| L14 | One rule for a place beyond the 8-week reach. Both free hauls in `production/lines.rs` end there. | 7.9 |
| L15 | Rights on tiles are recorded as contracts: who granted, what duty, what term, how lost. M3 carries the data shape and today's state projects. Noble projects come with the manor and patronage design. | 7.7 |
| L16 | Stages and scope as in sections 4 and 10. | 10 |

**Added while writing this text** (W1 to W14, points the outline left open) **and after a first check by a fresh reader** (W15 to W24).

| | Call | Section |
|---|---|---|
| W1 | "Arriving" means that the pressed way ends at a settlement. Passing through one does not end the week. | 7.4 |
| W2 | The tolerance is 5% of the cost (placeholder), applied among three candidates: the cheapest, the fastest and the safest way. | 7.4 |
| W3 | The tables of the NPC merchants change from "fastest, then cheapest" to "cheapest of the ways that take at most 8 weeks, then fastest". | 7.3 |
| W4 | Two places have a direct entry in the route table when a road joins them without passing another city, or when their lands touch. The entries are worked out again when a road changes. | 7.3 |
| W5 | Danger grows with the time spent on each kind of ground, from today's values. | 7.6 |
| W6 | Insurance is sold only for a planned way that is road from end to end. | 7.6 |
| W7 | An unpaved road needs no upkeep and does not vanish, as today. Paving decays as today. | 7.7 |
| W8 | `BuildRoad` lays a road on open tiles as well, and paves where a road lies already. | 7.7 |
| W9 | The specialty surcharge stays at the settlement that has the specialty. | 7.5 |
| W10 | Villages stand within 3 tiles of their city, and at least 10% of a continent's land must be waste (both placeholders). | 7.1 |
| W11 | The tool gives the five landmasses to the five continent keys by latitude, so that a "cold" continent lies far from the equator. | 7.1 |
| W12 | The small free map (`data/free`) is converted too. Test samples without tiles keep their written roads. | 7.1 |
| W13 | Ships stay port to port. A journey over sea is a land way, a voyage and a land way. | 7.8 |
| W14 | The three scenarios are cut anew inside M3 for the new map and use planned movement only. | 8.5, 10 |
| W15 | A port is a gate. Goods landed from the sea or from a river route pay the region's toll and the port's specialty surcharge at each landing, and need the licence that is needed today. Land gates follow 7.5. | 7.5, 7.8 |
| W16 | The discounts of paving and highway lower the charge and the danger of the tile. The table, the choice of the way, facility haulage and the payment then use one number. The condition of paving counts in four steps (quarters), and a change of step counts as a change of the road. | 7.3, 7.6 |
| W17 | A gate has a memory. A toll is due on entering a region different from the last one visited by road or onto a watched tile. Crown waste does not change "last in". | 7.5 |
| W18 | A state project takes a tile that fits the terrain tag of its facility type. A type without a terrain tag takes any free land tile of the settlement's land. | 7.7 |
| W19 | The land of a settlement is worked out once, from the open-ground costs and never from roads. | 7.3, 7.7 |
| W20 | No step takes more than one week. The time of a step is capped at 1000 permille. | 7.3, 7.4 |
| W21 | The map tool gets its own copy of the generator. Nothing under `web/` changes until the web client is refitted after M3. | 7.1 |
| W22 | An NPC merchant pays each territory its own amount. The rates are not added up. | 7.5 |
| W23 | On the small map each region takes over the toll of its core city, and the cities have none. | 7.1 |
| W24 | Two places may have one land entry and one water entry. Every lookup by a pair of places says which it wants. | 7.3 |

## 4. Goals, non-goals, anti-goals

Goals

- Land and terrain come first; places, tags, ports and roads follow from them.
- Every land tile has a holder: a region, or the crown of a nation.
- Time and cost between places come from the tiles between them, for the player and for NPC merchants alike.
- The player travels over tiles in two ways, planned and free, and spends a week's movement.
- A road or a work built during play changes the tiles, and through them the trade of everybody.
- Each work on a tile has a recorded right behind it.

Non-goals (not built in M3)

- Conquest or inheritance that changes a territory. Holders do not move in M3.
- Noble projects, and rights that pay their holder (toll rights, grants of land with rent).
- Boats on rivers, winter roads, limits for carts on mountains, inns, encounters with a place of their own.
- Contents of a tile without a settlement: nothing is bought, sold or visited there.
- Drawing, screens and any client code. Section 13 lists what the client must know. The web client and its tests stay as they are until their refit after M3 (W21).
- Final numbers.

Anti-goals

- A second route-finding system for NPC merchants beside `RouteTable` and `RoadDistances`.
- Two truths about a road: one in the tile file and one in `map_routes.csv`.
- Ways out of a place that grow without bound. The merchant search costs about (ways out)^`merchants.judge_hops`, and that value is 3 in both data sets (measured).
- A way that is priced over one path and walked over another.
- A tile whose open ground is cheaper or faster than its road.

## 5. Constraints: how it works today

**Scale.** One tile is about 30 km (tolerance 30 to 45 km [inferred]; area about 779 km² [calc]). A pack train went 43 to 45 km a day on plains and about 30 km in hills ●. That gives about 6 tiles a week on a road [proposed]. Off the road no speed was ever measured; 4 tiles a week on plains is the placeholder in the engine and fits at 30 km [inferred].

**The map today (measured).** Grid 107 x 76, joined east to west, 8,132 tiles, 2,625 of them land (32.3%). Places: 5 continents, 25 nations, 50 regions, 250 cities, 1,250 villages. 92 river tiles, no river route. 273 coast tiles, 158 of them touch water. All 115 others carry a village with a `coast` tag: the generator makes no such tile by itself.

**Offices.** With `core.absorb,1` (both data sets) the offices hold no people. Only cities and villages have a market: `market_profiles.csv` has rows for these two levels only. The office is read at its core town: the first city in table order unless the data names one (`world/nodes.rs:408`, `:439`). Only cities and villages must have a tile (`fes-data/src/tiles.rs:231`).

**Tables.** `RouteTable` holds directed routes. `RoadDistances` holds all pairs within 8 weeks (`world/road_distance.rs:12`) and picks the *fastest* way, then the cheapest (`:14-16`, `:176-208`). A build number tells caches that the table is new (`:31`). Merchants walk hop by hop (`agents/merchants/job_trip.rs:162`); carriage, requests and forecasts read the all-pairs table.

**Rounding.** Every route takes at least 1 week (`fes-data/src/map.rs:67`) and a merchant stops at the end of each. So the length of each hop is rounded up to whole weeks.

**Markets visited per week.** No text of the GDD or the decisions states a number. It follows from the engine: every route takes at least 1 week, and the player and each merchant stand at one place, so each sees **at most one market a week**. `06_Design_Additions.md` section 6 says only that direct trade is available each week. The price and profit rules lean on this, so both ways of travelling must keep it.

**Trails** (hex trails, built and joined on 12-24). Neighbouring places without a road have a trail over the tiles. Tile time in permille of a week and charge in silver: section 7.3. In the original rule a trail pays no toll, needs no licence, cannot be insured and is the most dangerous way. For watched tiles under building race BK4 and K6, see 7.5.

**Saved data that names a route.** `RoadState` (one entry per route), `DevelopmentState.route_grade` and `StateProject.route` (`agents/development.rs:120`), `RoadChange` of the history log (`agents/start/history/save.rs:53`).

## 6. Approaches

1. **The tiles are the truth, the engine derives the tables (chosen; lead's call L2).** The tile file carries terrain, holder and road. The engine works out time, cost, toll gates and danger between places from tile paths, at load and when a road tile changes. NPC merchants read the same tables as today. The player moves on the tiles. A road built in play reaches everybody.
2. **A tile layer for the player only, beside today's fixed roads.** Smallest for the engine. Dropped: a work on tiles would never reach the economy, and the player and the merchants would live on two maps.
3. **Roads worked out in the data tool only.** The tool writes `map_routes.csv` from tile paths; the engine stays as it is. Dropped: the engine could not follow a road built during play, and state and noble projects are the reason for the plan.

Approach 1 costs more: about 34 source files of the engine read `RouteTable` and 28 read `RoadDistances` (measured, tests not counted). Most keep working, because the tables stay and only their origin changes. Section 8.1 and section 9 say which must be looked at.

## 7. Design

### 7.1 Generator and data

**Where it runs.** As today: a tool (`Tools/map-tiles/export_tiles.mjs`) makes the map once per data set, and the files are checked in. The engine reads files and generates nothing. The generator uses floating-point numbers, so the checked-in file is the source.

**Whose generator (W21).** Today the tool uses the generator of the web client in `web/src/map/`. It gets its own copy under `Tools/map-tiles/`, and every change below is made in that copy. The places in `web/src/map/` cited here say where a thing is today.

**New order.**

1. Land, sea, elevation, rivers and terrain from the seed. The only input from the places is how many settlements each continent has.
2. The landmasses go to the continent keys by latitude (W11). Today `climate` and `hemisphere` are fixed per continent in `map_nodes.csv` (one cold north, one temperate north, one temperate south, one warm north, one warm south; measured) while the generator puts the landmass anywhere.
3. Each continent is parted among its nations by their number of settlements. Every nation must hold a stretch of sea shore, because it gets a port. If a variant fails, the next variant of the seed is tried, as the generator does today. (Today all 25 nations have a city on the shore; measured.)
4. Inside a nation: region by region, first the cities, then the villages. The first city of a region, nation and continent in table order is its core, so it is sited first and gets the best site.
5. Villages are sited within 3 tiles of their city (placeholder), one settlement a tile. Their sites are drawn by the stated terrain mix, not only by the best soil. Otherwise nearly all would stand on plains and shores, and mines and forests would have no village.
6. Tags, ports, holders and roads are read off the result.

Offices get no tile. Today the generator puts them on tiles of their own and counts them in the land it needs.

**What leaves the generator.** The override at `web/src/map/hex_layout.ts:159-161` ("a node's own hex takes the terrain its tags name") goes: it is the cause of the scattered single tiles. The bonus for a tile that matches the tag (`:210`) goes too. The site scores by terrain, river and shore (`:64`, `:210`) stay for cities.

**Land size (L5).** The constants that move:

| Constant | Place | Today | Direction |
|---|---|---|---|
| land each continent needs | `hex_layout.ts:71` (`continentNeeds`) | 1.2 tiles per node, offices counted | per settlement, offices not counted, up |
| crust per needed tile | `gen/world.ts:46` (`continentSizeRange`) | 1.3 to 2.1 | up only if the first is not enough; above 2.5 it is refused (`:93`) |
| grid from the land needed | `gen/world.ts:198` (`gridFor(total * 1.4, 0.33)`) | 107 x 76 | follows |

At today's land share the grid grows to about 144 x 102 tiles for 3 land tiles a place and 166 x 118 for 4 (calculated). The tool takes the smallest land between 3 and 4 tiles a place that passes the check of 10% waste (W10). If 4 does not pass, it stops and reports.

**Growth alone does not make waste.** Today 98.7% of the land lies within the ranges of L4 (measured). A sketch with even cities on a flat field, 1,580 places counted as in the figure of 1.66:

| Land tiles a place | Villages within 2 tiles of the city | within 3 | within 4 | anywhere |
|---|---|---|---|---|
| 3 | 11% waste | 5% | 3% | 2% |
| 3.5 | 15% | 8% | 6% | 4% |
| 4 | 19% | 12% | 9% | 6% |
| 5 | 29% | 19% | 15% | 13% |

(calculated, four random draws each, no terrain; real coasts will differ.) So the tool needs both the growth and the rule of step 5, and it checks the outcome: at least 10% of each continent's land is waste (W10, placeholder). With villages within 3 tiles, the sketch reaches 10% only between 3.5 and 4. So expect a size near the top of the range.

**Terrain mix.** The tool aims at a stated mix and prints what it got.

| Terrain | All land today (measured) | Land without a place today (measured) | Target for all land (placeholder) |
|---|---|---|---|
| plains | 8% | 8% | 25% |
| pasture | 17% | 23% | 18% |
| forest | 31% | 42% | 25% |
| hills | 17% | 13% | 15% |
| mountain | 16% | 12% | 8% |
| coast | 10% | 2% | 9% |

The numbers that steer it are the height ranks for mountain and hills (`gen/climate.ts:99-100`, 0.93 and 0.8) and the wetness limits for forest and pasture (`:90-91`, 0.55 and 0.30). A second check matters more to the economy: a facility stands only where the terrain tag allows it, and today each terrain is carried by 291 to 314 villages (measured). No terrain may fall below 120 villages (placeholder).

**Coast means the open sea.** Today plains and pasture beside any water become coast, also beside a lake (`gen/climate.ts:103-106`). On today's map 5 coast tiles touch only the lake (measured). In the copy, land beside a lake keeps its terrain. The tool checks that every coast tile touches the open sea.

**The seam.** The map is a cylinder and the terrain itself has no fault at the seam. The fault is that land lies across it: 27 pairs of neighbouring land tiles cross the edge of the file, and one landmass is cut in every flat view. Turning the map is not enough: there is no column of today's map that land does not cross (measured). The generator must leave one strip of open sea from north to south, and the tool turns the map so that the strip is at the edge.

**Tags (L7).** For each village:

- First tag: the terrain of its own tile.
- Second tag: `coast`, when the tile has the coastal flag and its terrain is another. Otherwise the most frequent other terrain among the six neighbours, when at least 2 of them carry it (placeholder). Ties go by the fixed order of `TERRAIN_TAG_ORDER`. Otherwise none.
- The tool reports how many villages have two tags. Today 588 of 1,250 do (measured). If almost every village gets two, the "2" goes up.
- The specialty tags (`sp_*`) and `aether_vein` keep their rule by key, and so do the added sites of solith and argen (U4m-2). They are not terrain.

This replaces the terrain part of `data/tools/tag-fullscale.mjs`. The `coast` tag means the sea in both data sets from here on.

**Files.** `map_tiles.csv` gains four columns:

| Column | Meaning |
|---|---|
| `holder` | key of the region, or key of the nation for crown waste; empty on water |
| `road` | empty, `1` road, `2` paved, `3` highway |
| `flow` | on a river tile: the direction (0 to 5, in the engine's order of neighbours) the river leaves by; the river edges |
| `shore` | `1` when the tile touches the open sea. A lake does not count, so the engine cannot work it out from the terrain alone |

`node` holds settlements only. `map_nodes.csv`: the tool rewrites `tags`, the port columns and, for `data/free`, the toll column; keys, names, parents and other columns are not touched. `map_routes.csv`: only water routes remain. A set whose tile file has a `road` column and whose `map_routes.csv` still lists a land route is refused, so that there are never two truths.

**Which sets.** `data/fullscale` and `data/free` are both converted (W12). For `data/free` the tool must also meet the rules of the catalogue: each terrain on both continents, `coast` at ports. A set without a tile file, or without the new columns, loads as today; the test samples stay.

**Tolls of the small map (W23).** In `data/free` the tolls stand on the cities (`tariff_permille`), and the regions have none of their own. The tool gives each region the value of its core city and clears the cities. The specialty surcharges stay at the settlements. An empty field does not mean "no toll": the engine then takes the value of the config, 30 permille (`world/extras.rs:74`). Regions and villages of the small map have that value today.

**Checks of the loader.** Known holder keys; a region's tile lies in that region's nation; every land tile has a holder and no water tile has one; no road on water; every city and village on land and joined to the road web of its continent; `flow` points to a river tile or water; every node with a port has the coastal flag; every port nation has one. A bad file is a `DataError`, as today.

### 7.2 Tile holders and crown waste

- **Nation.** The generator parts each continent among the nations (step 3 above). The range rule never moves a national border.
- **Region.** A land tile belongs to the region whose settlement is nearest, if it lies within that settlement's range (city 2, village 1; placeholders). On a tie the settlement with the lower node index wins. A tile that belongs to no range is crown waste of its nation.
- **Offices.** The region's office is its core city; likewise the nation and the continent. An office holds land, grants rights and receives taxes. It has no tile and no road, and nobody travels to it: the player goes to the city.
- **Taxes, prices, shares of markets** climb `parent` as today. Nothing there changes.

What crown waste means in M3:

| | Territory | Crown waste |
|---|---|---|
| Holder | region | nation |
| Toll on entry by road | yes (7.5) | none |
| Who may cross | everybody | everybody |
| Who may use it | the region's settlements | the neighbouring settlements in common |
| Works | the region's office grants the right | the crown grants the right |
| Danger | the region's factor | the default factor |

History: Castile's *baldíos* were the crown's, used in common by the neighbours, and sold from 1557 with about 10% down and the rest over three years ●. The size of a town's own land is [calc] from △ areas. "Used in common" has no effect in M3, because tiles have no yield of their own; it is recorded so that the noble projects can build on it.

### 7.3 Roads and derived tables

**Starting roads.** The tool lays them along the fastest tile path between two places, and a tile that already has a road counts as road, so ways join instead of running side by side.

- Each village to its own city.
- The cities of a continent: the shortest tree over all of them, plus each city's two nearest. National borders do not matter.

| | Ladder (today's tree, each office at its nearest city) | Web |
|---|---|---|
| Continent k0, the lead's sketch by straight distance | 49 city roads, longest 37.5 tiles; two cities within 8 tiles are 6.01 times their distance apart by road | 62 roads, longest 7.0 tiles, 1.48 times |
| All five continents, counted over land tiles | | 66 to 71 roads each, longest 5 to 9 tiles, mean 2.7 to 3.8 (measured on today's positions) |

After the land grows, distances grow by about 1.45 (calculated for 3.5 tiles a place).

**What a tile costs.** Each tile has one time and one charge: the road values if it has a road, else the open values. A step between two neighbouring tiles costs the mean of the two, on doubled whole numbers, as in hex trails 5.2. The time of a step is at most 1000 permille, so no step takes more than one week (W20). On today's map the cap would touch 4 pairs of neighbouring tiles, all of them between two mountain tiles with a river (measured).

| Terrain | Open: time (permille of a week) | Open: charge per unit | Road: time | Road: charge per unit |
|---|---|---|---|---|
| plains, pasture, coast | 250 (today; fits at 30 km [inferred]) | 100 (today) | 166, six tiles a week [proposed] from ● (167 until 12-25: six tiles were 1002 and did not fit) | 17 |
| forest | 400 (today; no evidence found) | 200 (today) | 166 (no evidence found; as plains) | 17 |
| hills | 500 (today; history 400 [proposed], about 1.5 times plains ●) | 200 (today; about 2 times plains ●) | 250 (about 1.5 times ●) | 34 (about 2 times ●) |
| mountain | 1000 (today; 1.8 to 6.2 times plains [calc]) | 400 (today) | 333, a pass road [proposed] | 68 |
| river on the tile | +250 (today; no evidence found) | 0 | 0: a road has a bridge or a ferry [proposed] | 0 |

All are placeholders. The open values are the ones in `fes-data/src/config/trail.rs:14-20` and do not change here. The road charge of 17 keeps a week on the road at today's charge of about 100 a unit. New keys: `road.time.<terrain>`, `road.charge.<terrain>`, `road.base_fee` (placeholder: 0 for the large map and 200 for the small one, as in today's data).

A config whose open ground is not dearer than its road is refused: for every terrain, open time above road time, and open charge at least `trail.min_cost_per_unit` (1500 permille, today's floor) times road charge. This replaces the floor of hex trails 5.4, which reads the cheapest road of the map data. That road no longer exists.

For balancing: the open charge was set when 1 gold was the smallest charge. It is now about 6 times the road on plains, while history knows no ratio of 6.

**What a grade does.** A road (1) gives the road time and charge. Paving (2) lowers the charge and the danger as today and does not shorten the time: that part of DEC-054 stands. A highway (3) lowers the charge further as today.

**The discounts belong to the tile (W16).** Today they are taken off at the payment (`agents/travel_costs.rs`), and the all-pairs table does not know them. From here on they lower the charge and the danger of the tile itself. The table, the choice of the way, facility haulage and the payment then use one number.

- The condition of paving counts in four steps: the condition, rounded up to the next quarter. Paving at 751 to 1000 has its full effect, at 501 to 750 three quarters of it, and so on.
- A change of step counts as a change of the road. At today's decay of 5 permille a week, a step lasts 50 weeks without upkeep (calculated). So a decaying road does not force a new table every week, and it still decays slowly (DEC-054).
- The discount of a highway does not hang on its condition, as today.
- The tile charge is counted in thousandths of a silver and rounded once for the whole entry. Otherwise the discount on a charge of 17 would be lost in rounding.
- The harbour bonus stays where it is.

**Entries of the route table** (W4), worked out from the tiles:

1. *Road entries.* From every city along the roads to each next city; other cities stop the walk, villages do not. Each village met on the way gets an entry with that city. So a merchant from city to city is not halted at every village.
   **Amended 2026-12-25 (user, "A안으로"): a detour over a city replaces the entry.** A walk gets round a city on the next road tile, so the rule above gave a city of the large map 110 ways out on average (231 at most), against the "villages along its roads and up to about five cities" of section 9. A land entry is therefore dropped when a chain over one city takes at most (1000 + k) permille of the entry's own time, in exact time before rounding to weeks. `road.entry_detour_permille`, k = 250 (placeholder for balancing; 0 drops an entry only when the chain is no slower). Counted on the first new map: 14.8 ways out of a city on average (27 at most), 10,268 land entries for 53,556, and 88.2% of the city pairs of a continent within 8 weeks for 93.7%. The pairs that lose their entry are reached over the city, up to a quarter slower before rounding.
2. *Open entries.* Two settlements of one continent whose lands touch and that have no road entry: today's trail rule with its limits (3 weeks, 4 per place).
3. *Water entries* from `map_routes.csv`.

**The land of a settlement is fixed (W19).** It is the set of tiles nearest to the settlement over open ground, as in hex trails 5.3. It is worked out once from the open-ground costs and never from roads. So neither a finished work nor a neighbour moves when a road is built.

**One land entry and one water entry a pair (W24).** Two ports can be joined by a road and by a sea lane. Every lookup by a pair of places says which of the two it wants. `find_route` exists twice (`commands/travel.rs:109`, `agents/places.rs:68`). Its callers are `commands/travel.rs:267`, `commands/places.rs:295-330`, `agents/state_projects.rs:602` and `scenario/script.rs:57`.

Every land entry carries: whole weeks (time rounded up, at least 1), charge per unit, base fee, its tile path, whether it is road from end to end, the territories it enters by road, counted from the region of its settlement (7.5), the national borders it crosses by road, and its danger (7.6). The kind is `Road` when every step is road, else `Trail`. The path of an entry is the direct way, chosen as in hex trails 5.3: the fastest, then the cheapest; a road entry stays on the road. Which chain of entries is best is decided one step later, by the table and by the merchant's own search. If the entry itself were the cheapest path, a trail between two villages would turn into the road around it, and the leak past the toll that the user wants (hex trails 5.5) would close. The terrain is already in the tiles, so the extra turn and the multiplier of hard routes (`terrain_extra_turns`, `terrain_cost_multiplier`) are not added on top.

The all-pairs table is built from these entries as today. An office has the distances of its core town.

**Which way the table keeps** (W3): the cheapest of the ways that take at most 8 weeks; on a tie the faster, then the safer. This is L13 for NPC merchants, without a tolerance: a table keeps one way. The cost in the table is the charge per unit. A toll depends on the good, so the merchant adds it by route, as today. Rows stay sorted by weeks, since "nearest first" readers use that order. The table and `next_hop` must agree: whoever follows the hops needs the weeks and pays the charge that the table states. One effect to know: open ground costs about 6 times the road, so the cheapest way can be a detour by road that takes weeks longer than the direct trail. The user's order asks for that; how often it happens hangs on the ratio, which is for balancing.

**How far that reaches** (sketch, share of city pairs of one continent within 8 weeks, six tiles a week, no terrain):

| | Within 8 weeks |
|---|---|
| Today's ladder, without trails | 18% (measured) |
| Web, today's positions | 45 to 73% (calculated) |
| Web, land grown to 3.5 tiles a place | 39 to 70% (calculated) |

The web is better than today, but not every city reaches every other. A merchant loses time because each hop is rounded up. The player rounds once for the whole way (7.4), so over several cities the player is faster. The loss shrinks as hops come near a full week's walk.

**When a road tile changes** (built, paved, decayed to another step or grade), the entries and the all-pairs table are built again, at most once a week, after the systems that finish works. The new build number clears the caches. A trip under way keeps its arrival week and what it paid.

### 7.4 The two ways of travelling and the ranking

The choice is made when leaving a settlement. The button and its wording are client work; the engine offers both as commands.

| | Planned (default) | Free |
|---|---|---|
| The player presses | a destination | tiles |
| Destination | any settlement on the same continent | none |
| Way | the recommended one, or another of the offered ones | the player's own |
| Time | total tile time, rounded up once to whole weeks | up to 1000 permille of tile time a week; the rest is lost |
| Tolls | all at departure, as the travel pass; no refund (DEC-151) | each on entry |
| Carriage and base fee | at departure | carriage with each step; the base fee once, with the first road step after a settlement |
| Turning, stopping | no (D12) | yes, on any tile |
| Waiting | only with an empty cart (DEC-151, `WaitOnRoad`) | yes; a week without a step |
| Danger | one roll at departure | one roll a week of movement |
| Guards | hired for the trip | hired for the week |
| Insurance | if the way is road from end to end | none |
| History | the Italian carrier's contract for a whole journey, about 1600 ● | paying at each station passed ● |

Planned movement is never slower than walking the same tiles freely, because the free traveller loses the rest of each week. No step takes more than one week (W20), so this holds without exception.

**Arriving** (L12, W1). When the pressed way ends at a settlement, the week's movement is over and the player stands in that settlement when the next week opens, as after a one-week route today. [Lead 12-25: the timing is exactly that of a one-week route, `arrival_turn` = turn of the order + 1; "when the next week opens" claims nothing beyond it.] Passing through a settlement does not end the week and opens no market. So the player still sees at most one market a week. A player who wants to trade on the way plans to that town first.

**Free movement, step by step.**

- A command gives a list of neighbouring tiles from where the player stands. The engine checks the path, the week's allowance, licence, tolls and carriage, takes the money and moves the player. Several commands in one week are possible while allowance is left.
- A step that is longer than what is left waits for the next week. A step at the cap of 1000 permille (open mountain) needs the full allowance.
- The danger of the week is rolled when the week closes, before an arrival.
- On a tile without a settlement the player counts as "on the road" for every rule that asks (`PlayerState.is_travelling`). `node` keeps the settlement last left, as during a trip today.
- The player's last region is saved, because the next gate asks for it (7.5).
- Without the coins for a toll the gate stays shut: the step is refused. The player may go around.
- Without the coins for carriage the step is refused too. An empty cart pays none. So that a loaded player is never stuck, a new command leaves goods on the spot; they are lost and booked like goods lost in an encounter.

**The recommended way** (L13, W2). The engine finds three ways over the tiles for the present cart:

- the cheapest: charge for the cart, base fee and tolls;
- the fastest: tile time;
- the safest: danger (7.6).

Each uses the other two criteria, in the player's order, to choose among equals. Then, in the player's order:

1. Of the three, drop those worse than the best by more than the tolerance in the first criterion.
2. Do the same with the second criterion, then the third.
3. The first one left, in the order cheapest, fastest, safest, is recommended.

| Criterion | Equal when |
|---|---|
| cost | within 5% of the lowest (placeholder) |
| time | the same number of whole weeks |
| safety | within 10 permille points of danger (placeholder) |

Default order: cost, time, safety. The player's order is an argument of the quote; the client keeps the setting. The quote returns all three ways, each with tiles, weeks, carriage, base fee, tolls by territory, danger, whether it can be insured and which licence it needs. The game may show the other two beside the recommended one.

Considered and not taken: one sum as the cost, "carriage + toll + danger x value of the cargo + capital cost x weeks" [proposed]. It would lift the safe way by itself for a dear cargo. History supports cost first, and safety before time for dear cargo and in war [inferred]. But the user set an order that the player can read and change, and a sum hides it. The quote shows the danger, so the player can put safety second.

### 7.5 Tolls and licences

- A toll is due on entering a region other than the last region visited if the step is by road or its destination tile is watched (W17, building race BK4 and K6). A step is by road when both tiles have a road. A standing checkpoint watches its own tile and the adjacent tiles belonging to its region. Crown waste does not change the last region. Going from a region over waste back into the same region owes no toll. Entering a different region through a gate and returning through a gate triggers both tolls.
- An entry of the table and a planned way start from the region of their settlement. In free movement the player's last region is saved. An off-road entry onto an unwatched tile pays nothing and still sets the last region.
- A port is a gate (W15). Goods landed from the sea or from a river route pay the toll of the port's region and the port's specialty surcharge on arrival, as today, and need the licence that is needed today. A voyage that touches several ports pays at each landing; the memory exempts nobody here. A landing also sets the last region.
- The rate is that of the region node, moved by its nation's policy step as today (`world/extras.rs:74`) and, since DEC-158, by the step of the house that holds the region's core town: from two down to two up, 10% each (`lord.toll_step_permille`, `lord.toll_max_steps`). It goes to the account of that nation, as today; a noble then gets 300 permille of what its territory brought (`lord.toll_share_permille`), a king gets none.
- The cargo is valued at the prices of the region's core town. A good without a market there pays nothing, as today.
- The specialty surcharge is paid where it is paid today: on arriving by road or by water at a settlement that has the specialty (W9). It protects the maker, not the border.
- Inside a territory and on crown waste there is no toll.
- Bringing cargo through a gate into another nation requires the trade licence of the nation being left (`commands/travel.rs:327`). A planned way for which it is missing is unavailable, and a free step is refused. Crown waste has no gate. Where the border lies on waste, the toll and licence check apply on entry into the other nation's first region if that entry passes a gate.
- An unwatched off-road entry remains free of tolls and licence checks. Off-road steps keep their off-road travel costs and insurance rules. A watched step triggers a gate only on entry into a different region and does not itself trigger a specialty surcharge.
- NPC merchants: `arrival_levies_apply` (`world/routes.rs:27`) becomes the list of territories a route enters through a land gate or by landing. Each of them charges its own amount: its rate on the price at its core town, paid to its nation (W22). Adding up the rates would be wrong, because the prices and the nations differ.

Today the code knows one rate, one price and one nation for each route. These places quote or pay and have to follow the list:

| What | Places |
|---|---|
| a merchant's own trip | `agents/merchants/job_trip.rs:128-133`, `:174` |
| requests; the first adds up the rates of the legs today | `agents/merchants/job_requests.rs:263`, `agents/merchants/flow_requests.rs:241` |
| search for a trade | `agents/merchants/job_search.rs:433`, `:707`, `agents/merchants/job_beyond.rs:308`, `:338`, `agents/merchants/job_carry.rs:81` |
| trade in flows and imports | `agents/merchants/flow_job.rs:543`, `:611`, `agents/merchants/flow_job/imports.rs:64` |
| carriage, freight and facilities | `agents/merchants/aggregate/carriage.rs:423`, `agents/merchants/job_freight/payments.rs:259`, `agents/merchants/job_facility.rs:189`, `agents/intermediation/carriage/quote.rs:647` |
| the player | `commands/travel.rs:191` |

An entry mostly has 0 or 1 gate, so the cost stays small. On today's positions, 93% of the 1,589 ways from a city to its neighbours in the web and from a village to its city have 0 or 1 (measured).

Rates: 30 permille and a surcharge of 70 today (`fes-data/src/config/defaults.rs`). History proposes 1% per territory and 2% at a strait or a great bridge [proposed]; that is drawn from the Danish Sound toll of 1 to 2% ●*, and no rate for a road was found. No change now.

**Effect to expect.** Today every node on the way takes a toll, also the own city from its own village. After this only borders of regions and ports do. Toll income falls and trade inside a region gets cheaper. On the list for balancing.

One effect to watch: where the way of a village to its own city crosses another region and comes back, it pays two tolls or more. On today's positions that is 87 of 1,250 villages (measured). The tool prints the number for the new map.

### 7.6 Risk

Land danger has no numbers in history: no rate of robbery, no loss, no price of an escort was found. The values stay design values.

- Danger is counted by time spent. Each kind of ground has a danger per week: road 50, mountain road 100, open ground 200 permille. These are today's values per trip (`defaults.rs`, `terrain_danger`), so no new number is needed.
- A tile adds its share of a week times the danger of its kind, times the factor of the region that holds it. Crown waste uses the default factor. The danger of a way is the sum.
- Paving halves the danger of the paved tiles, by the steps of its condition (W16). The army lowers the danger as today. Its share changes in play, so it is applied when the danger is read and is not in the table.
- Planned: one roll at departure with the sum (DEC-026). Free: one roll a week with the week's sum (call C).
- The value of the cargo raises the chance as today. Losses stay as today.
- NPC merchants use the danger of the table entry. Remote ones take the expected loss, as today.

A longer way becomes more dangerous than a short one. Today a road of 2 weeks and one of 1 week carry the same danger.

### 7.7 Projects and rights

**A right is a contract** (L15). History: a fief, a toll, a charter each says who gave it, what must be done and when it ends; the right is lost when the duty is not met ●/△. Each work on tiles has one record:

| Field | Meaning | State project in M3 | Player's road in M3 |
|---|---|---|---|
| kind | farmland, mine, harbour, road, paving, highway; later canal, drainage, new settlement | as built | road or paving |
| tiles | the tiles it applies to | listed | listed |
| granted by | the office that holds the land | the region's office; the crown on waste | the same |
| holder | who has the right | the nation | the player |
| right | what the holder gets | nothing beyond the effect of the work | nothing (DEC-054: a builder charges no toll) |
| duty | what must be done | upkeep of paving; no duty on the others | upkeep |
| finished by | week of completion | today's building time | today's building time |
| term | when it ends | none | none |
| lost when | what ends it | paving decays to nothing | the same (`RoadLost`) |

M3 fills only the last two columns. **[Built, DEC-158]** A noble or royal house can be a holder too. It paves up to 3 tiles of a road that starts at its place (`lord.road_tiles`), with the upkeep of that paving as its duty, or lays out one farmland tile in the land of its place, without a duty. The office of the region or, on waste, the crown grants it. The house gets no toll for it. No screen shows them yet, but the views carry them (7.11). Nobody is refused a right in M3; the record only names the grantor.

**Today's five state projects on tiles.** Choice, scores, yearly plan, money and building time stay (`agents/state_projects.rs`).

| Project | Today | On tiles |
|---|---|---|
| farmland | raises `land_level` of a node | one fitting tile in the land of that settlement |
| mine | raises `land_level` of a node | one fitting tile in the land of that settlement |
| harbour | raises `harbor_level` of a port | the port's own tile |
| road | paves a land route between two towns | the tiles of the way between them |
| highway | a route out of a port or from the end of a highway | the tiles of the way to the next city |

- A tile fits by the terrain tag that the facility type of the project needs (`terrain` in `facilities.csv`), not by the words farmland and mine (W18). Today a mine is any primary type owned by the state, and farmland is every other primary type (`state_projects.rs:41-48`). So a quarry, a logging camp and a fishery count as farmland and need hills, forest and coast. For `coast` a tile with the coastal flag fits as well. A type without a terrain tag (aether vein, specialties) takes any free land tile of the settlement's land. A tile is free when it carries no such work and no settlement.
- "The land of a settlement" is fixed: the tiles nearest to it over open ground (W19, 7.3). If no fitting tile is free inside the territory, a fitting tile of crown waste in that land is taken, granted by the crown. If there is none either, the project is not possible at that place and the next best is taken.
- The effect on the economy stays: the level of a settlement is the number of finished farmland and mine tiles in its land, at most 5, 10% each. A tile holds one such work. A road and a farmland work may share a tile.
- Roads and highways cost by tile. Placeholder: today's price of a week divided by six (road 5,000, highway about 16,700 a tile).
- Today the large map has no port, so no harbour and no highway can ever be built there (`state_projects.rs:291`, `:409`). With the ports they become possible. New state spending, for balancing.

**Roads of the player and in history.**

- `BuildRoad` names a neighbouring place, as today. It lays a road on the open tiles of the way. If the whole way is road already, it paves the tiles that are not paved. Today a trail refuses it (`commands/places.rs`); that refusal goes (W8).
- Condition, owner and building time belong to a *stretch*: the tiles of one work. This replaces the entry per route in `RoadState`. The order of upkeep (roads of core towns first) stays.
- An unpaved road has no upkeep and stays, as today. Paving that nobody keeps decays and leaves the road (W7).
- The `NewRoad` of prehistory lays or paves a road between the two places it picks, in place of changing a route's numbers (`agents/start/history/effects.rs:197`).

**Scale, for later.** Noble works 1 to 3 tiles, royal works about 8 tiles [proposed]. The table of works, rights, duties and losses in the research report is the start for the manor and patronage work.

### 7.8 Sea

The M2 client source carries a sea overlay (decision log, entry of 12-25 on ports and sea lanes). It is on the client branch, not in this tree:

| | Overlay | In the engine's data |
|---|---|---|
| port cities | 25, one per nation | the same |
| hubs with an international bank | 5, one per continent | the same |
| hub to hub, across continents | 4 weeks, charge 6, base fee 20 | 4 weeks, 600, 2,000 |
| hub to the four other ports of its continent | 2 weeks, charge 3 | 2 weeks, 300 |
| directed sea routes | 60 | the same |

The overlay was written on 12-22, before money moved to silver, so its amounts are multiplied by 100. All are placeholders.

- The rule moves into `map_nodes.csv` (`port`, `international_bank`) and `map_routes.csv`. The engine reads both already.
- The generator puts the named port city on a tile with the coastal flag.
- A voyage goes from port to port with ship or passage, as today (DEC-053). A planned land way ends at the port (W13). Each landing pays as today (W15, 7.5).
- History: one licensed port per nation follows Iberian, Qing and Japanese practice ●*/△/●. Two weeks inside a continent fit. Four weeks between continents are shorter than any ocean crossing found (about 6 weeks from Seville to the Antilles ●); 6 to 8 weeks are proposed [proposed]. For balancing.
- With this the large map gets trade between continents for the first time: exchange, ventures (`agents/securities.rs:151`), licences between continents. That is a large change for the balancing pass.

### 7.9 A place out of reach

**What the engine does today.** Beyond 8 weeks the table has no entry. Then:

- a facility skips that market as a source (`agents/production/lines.rs:34`), except one: its own nearest market for the good **costs no haulage at any distance** (`:44-52`). This is the first fault;
- a facility that sells looks for an ancestor market in reach, and if none is in reach it takes the nearest ancestor that carries the good and **pays no carriage** (`:247-252`, `unwrap_or(0)`). This is the second fault;
- households leave that market out (`economy/pricing/mod.rs:335`), and so do the forecasts (`agents/demand_forecast.rs:779`).

On the shipped data only a village's own city matters here, since offices have no market. On today's map nothing is out of reach.

**One rule: a market more than 8 weeks away is no market.** Nothing is bought there and nothing is sold there. A facility without another market sells at its own place if the good is traded there; if not, the line has no market (`Cell -1`, `lines.rs:65`), as for a good that nobody carries. `unwrap_or(0)` goes. Buying at the own nearest market without haulage is a rule written down in the code. Within 8 weeks it stays; beyond 8 weeks that market does not exist either. Taxes, wages and offices do not ask for distance and are not touched.

The tool also checks that no village is more than 3 weeks from its city by road (placeholder). Today the farthest is 10 tiles over land, the mean 2.1 (measured).

### 7.10 Saves and determinism

- Saved: the road grade of the tiles, the stretches with condition and owner, the rights, and the player's tile and last region. Sized by the number of tiles; a save with another count is refused.
- Not saved: holders (from the file, since they do not change in M3), entries of the route table, distances, tile paths. They are built again at load, with whole numbers and in a fixed order.
- No saved record names a route any more. `StateProject.route`, `route_grade` and `RoadChange` become tiles.
- Earlier saves do not load. Fixtures are recorded after the map work (section 10).
- The new columns are part of the data hash, as the tile file is today.

### 7.11 What the client needs from the engine

- Map: terrain, river and flow, coastal flag, settlement, holder, road grade, works and their rights.
- For a destination and an order: the ways of 7.4.
- For free movement: the tiles in reach with the rest of this week's allowance, each with time, carriage, toll and danger.
- The player's place: settlement, tile, or planned way with the week reached.
- The two commands (planned journey, steps), the command that leaves goods, and `BuildRoad` with its tiles and price.

## 8. What changes in approved texts

Nothing here is changed by this file. The user approves these points with the design; then the texts are amended.

### 8.1 Hex trails design (`2026-12-22-hex-trails-design.md`)

Its non-goals (lines 19-26), one by one:

| Non-goal there | Here |
|---|---|
| Standing or stopping on a tile | Becomes a goal, for the player in free movement (7.4). Merchants still stand at places. |
| Recomputing time or charge of existing routes from tiles | Becomes a goal. All land routes come from tiles (7.3). |
| Building a road along a trail | Becomes a goal (7.7). |
| Improving a tile, tile ownership | Become goals, limited: holders are fixed, works are the five state projects and the player's road (7.2, 7.7). |
| Tile contents | Stays out. |
| Generating the map inside the engine | Stays out. The tool generates, the engine reads. The order inside the tool turns around (7.1). |
| Sea or river travel over water tiles | Stays out. Ports appear on the large map (7.8). |
| Screens | Stay out; list for Codex in section 13. |
| Final numbers | Stay out. |

Sections that change: 3 ("the engine has no positions"); 5.1 (new columns; roads are stored now); 5.2 (road values beside the open ones; a river costs nothing on a road); 5.3 (trails only where no road entry exists; "one route a pair" becomes one land entry and one water entry a pair, W24); 5.4 (the kind comes from the tiles; the floor becomes a check of the config; `BuildRoad` no longer refuses); 5.5 (the rule stays and is told by step, not by route); 5.6 (road state per stretch); own calls 1, 5, 6 and 9. The sentence of its section 1, "the routes between places stay as they are", was the user's request of 12-22 and is replaced by the user's decision of 12-25.

### 8.2 Catalogue (`2026-11-14-goods-and-tags-design.md`, section 5)

- Lines 407-410: "Tags are assigned by a fixed rule from the node key" holds only for the specialties and `aether_vein`. Terrain tags are read from tiles.
- Lines 399-405 (small map): terrain tags are read from tiles as well; the rules on both continents and on `coast` become checks of the tool.
- Tests that hold the old rule: `engine/fes-sim/tests/fullscale_tags.rs` (its comment "the full-scale map has no ports"; its limits still fit) and `web/tests/tag_tiles.test.ts:35` (a node's tile takes the terrain of its tags). The second stays until the web client is refitted after M3 (W21).
- One effect reaches the web client all the same. It copies both data sets before every build and test run (`web/scripts/prepare.mjs:9-22`). Once the data is switched (section 10, stage 3), it reads a map without land routes and with new tags, and some of its tests may fail. Which ones was not checked (section 12). The lead accepts this: the web checks run only on a push to `rust-port` and on a release tag (`.github/workflows/web.yml`, `release.yml`), so nothing is held up during M3. From the merge to `rust-port` until the web refit they may be red, and no release tag can pass until then.

### 8.3 Decisions (`Docs/GDD/03_Decisions.md`)

| Decision | Line | What changes |
|---|---|---|
| DEC-014 | 1707 | Toll per territory entered through a land gate (call B and 7.5). A landing at a port pays as today (W15). The surcharge stays. |
| DEC-016 | 1690 | "nodes carry terrain tags": they carry them because their tile does. |
| DEC-017 | 1683 | Stays. In free movement the base fee falls with the first road step after a settlement. |
| DEC-025 | 1622 | The extra week and the higher charge of mountain routes come from the tiles now. |
| DEC-026 | 1612 | Free movement rolls once a week (call C). Planned movement stays. |
| DEC-027 | 1604 | Valued at the core town of the territory entered. |
| DEC-022, DEC-053 | 1647, 1373 | Stay: water is crossed from port to port only. The large map gets ports. |
| DEC-054 | 1363 | Paving still decays slowly; its effect falls in four steps (W16). "Fewer travel turns" stays rejected for paving. A new road where none was does shorten the time. "Nations building over time" was already replaced by DEC-072. "Easing mountain penalties" was rejected as well; a road over a mountain tile does ease them here, because the road, not the paving, is the pass. "Builders charging tolls" stays rejected in M3; the noble projects will ask for it again. The player may lay a road as well as pave one. |
| DEC-072 | 1147 | "The map has no tiles, so the land around a node stands for them" ends. |
| DEC-075 | 1123 | Taken up. "Generated from the random seed" is met by the tool: the seed is chosen once per data set, not per game. |
| DEC-151 and D12 | 418 | Stay for planned movement. Free movement stands outside them. |
| D2 (cancel a purchase in the same turn) | plan 4 execution, 170 | Not touched. After the first step the player is on the road, and a cancel is refused as after a departure today. |

### 8.4 Other texts

- `Docs/superpowers/research/2026-12-24-m3-join-checklist.md`: the map work stands there as step 2.3, before the long runs (amended 12-25). Its step 7 holds two road faults of hex trails that the user wants designed anew at M3. Both sit on the tables that change here, so the lead's proposal is to settle them with stage 3. (a) `share_capacity` (`agents/merchants/flow_job.rs:459`) divides a place's capacity evenly over all ways out. A city gets more ways out here, so this fault grows. It needs its own short design before stage 3 ends (section 12). (b) A request is refused where the best way in the table is a trail out of the group's range. The table now keeps the cheapest way, and open ground costs about 6 times the road, so a road wins nearly everywhere it exists. That makes the case rare, not impossible (reasoned, not measured).
- `SYS_TRAVEL_COSTS.md`, `SYS_ROUTE_HAZARDS.md`, `SYS_INFRASTRUCTURE.md`, `SYS_STATE_ECONOMY.md` (line 61), roadmap phase P18, `06_Design_Additions.md` section 5.1 (entry cost and tiles, partly answered).

### 8.5 Scenarios

The three scenarios (`data/scenarios`) are played on the large map, and two of them tell the old tree. Scenario 3 sends the player "through k0n0r0, k0n0, k0, k0n1 and k0n1r0", starts an event when the player is at `k0`, and puts a raid on the road from `k0` to `k0n1`. Scenario 1 does the same with `k0n0r0`. Offices can no longer be visited, and a script whose raid names a road that does not exist is refused (`scenario/script.rs:57`, `:106`). So these two do not start as written. Scenarios 2 and 3 name a facility by town, kind and level (joined 12-25); where the new tags put no such facility in the town, the build refuses the script.

Decided (W14): the three are cut anew inside M3, in two steps.

- **At the end of stage 3**, together with the switch of the data: the smallest change that lets them start again. That is the names of places and roads, and the town of a facility that now stands elsewhere. The tests that play them through walk over the same places (`engine/fes-sim/tests/scenario_play/drivers.rs`, `scenario_s1.rs` to `scenario_s3.rs`), so their trips change with the names. The tests that play a whole path are long gates outside the normal run; their marks for profit are judged in stage 6.
- **In stage 6**: the texts and the lessons, with the same lessons as today: ways by cities, raids on a stretch between two cities. They use planned movement only; `WaitOnRoad` is refused in scenarios today as well.

## 9. What it should change, and how it is checked

Expected in play: neighbouring cities trade directly; far places are truly far; prices differ by terrain and distance; goods leak around toll borders off the road, at a risk; a road built by the state or the player pulls trade to it; the large map trades across the sea.

Checks, mechanical and short; no recorded number is a gate:

- **Tool.** Prints and checks: land a place, share of waste per continent, terrain mix, villages per terrain, villages with two tags, neighbours of the same terrain, every coast tile touches the open sea, a strip of sea at the seam, every nation has a port on the shore, every settlement on the road web, longest road, longest way from village to city, villages whose way to their own city crosses another region.
- **Loader.** A good file loads; each fault of 7.1 is refused with its error; a set without the new columns loads as today.
- **Holders.** Every land tile has one; a region's tiles lie within range of its settlements; no tile of a range is waste.
- **Tables.** On random small maps: an entry equals the fastest path found by brute force; the table equals the cheapest chain of entries within 8 weeks found by brute force; both directions have the same weeks and charge; following the hops gives the weeks and the charge of the table; a second build is equal; a road tile laid on the path of an entry never makes that entry slower. The land of every settlement is the same before and after a road is built. On a paved way the table, facility haulage and the payment give the same charge. Decay within a step builds no new table, a change of step builds one. Two ports with a road and a sea lane give the entry that was asked for.
- **Two ways.** The pass equals the sum of the tolls met one by one on the same tiles; planned movement is never slower than free, without exception; no step takes more than one week; the allowance is never exceeded; no carry-over; at most one market a week; no turning on a planned way; the order of the criteria changes the way where it should; coins and goods are conserved.
- **Gate.** Entry into another region by road or onto a watched tile incurs that region's toll. Unwatched off-road entry, travel within one region and travel on waste incur no toll. A return to the same region over waste incurs no toll. Entering a different region through a gate and returning through a gate incurs both tolls. Ports charge at every landing. A route with two land gates pays two amounts to the respective nations. Cargo entering another nation through a gate requires the licence of the nation being left.
- **Works.** Each of the five state projects changes a tile that fits its facility type, has a right, and gives the same effect as today; a road built between two places makes the merchant's way shorter; paving decays and the road stays.
- **Out of reach.** A facility 9 weeks from every market neither buys nor sells there for free. Within 8 weeks its own nearest market still costs no haulage.
- **Size and time.** The builder reports entries, ways out per place (mean and most) and the time of a table build, at load and after a change. A city gets more ways out than today: villages along its roads and up to about five cities. The time of the merchants' step is measured with the long runs of M3.

## 10. Stages

**M3**, in this order. Each stage ends with a tree that builds and passes its tests.

1. Generator and data: the tool's own generator, new order, land, mix, seam, tags, holders, ports, roads, sea routes; the report. The new files of both data sets are written beside the shipped ones. The shipped data stays as it is.
2. Loader and tile state: columns, checks, saves. Tested on samples and on the new files.
3. Derived tables: tile costs, entries, all-pairs table, gates, danger, the rule for places out of reach, the two road faults of the checklist (8.4). The stage ends with the switch of both data sets to the new files, together with the smallest change of the three scenarios that lets them start again (8.5).
4. Projects and rights on tiles, upkeep by stretch, `BuildRoad`, history roads.
5. The two ways of travelling, the ranking and the views.
6. The three scenarios: their texts and lessons are told anew.

Two things follow for the time between the stages. From stage 3 on, whatever changes the numbers of a route today (paving, highway, `NewRoad` of prehistory) must write to the tiles of its path, because the next build of the table would wipe the change out. And until stage 5 the player travels along the entries of the table, as today.

**Place inside M3** (lead's order, 12-25): the map work comes **before the long runs, the recorded fixtures and the balancing pass**. It changes travel times, roads and tags, so the three would otherwise be done twice. Balancing starts later for it.

**After M3.** Screens by Codex in the native client (section 13).

**Later.** Noble projects and rights that pay, with the manor and patronage design. Boats on rivers, winter, carts and mountain passes when wanted.

**Out of scope.** Conquest or inheritance changing a territory; drawing; any client code; balancing values.

## 11. Left to the builder

- How the generator parts the land and places the sites, as long as the checks of section 9 hold.
- The search for the cheapest way within 8 weeks and how `next_hop` stays true to it. One way: keep the best charge for each number of weeks.
- How the search for the cheapest way carries the last region along, since the toll depends on it (7.5).
- Where the new files lie until the switch at the end of stage 3.
- Whether the tables are built again in full or only around the changed tile. The result must be equal.
- Form and names of the tile state, the stretch, the right, the commands, the config keys and the views, in the style of the existing ones.
- How sets without tiles keep their paved routes. One way: a stretch without tiles.

## 12. Open points

For the user:

- How a place's trading capacity is shared over its ways out (8.4, fault a). No rule is proposed here; the user set this apart as a design of its own. It is needed before stage 3 ends.

For balancing, nothing decided here:

- Open charge against road charge; time in hills (500 today, 400 [proposed]).
- Toll rates after call B, and the state income that is lost.
- Sea lanes of 4 weeks against 6 to 8.
- Army spending makes routes safer by their number (`agents/defense.rs:155`); the number of routes changes.
- The danger of open ground.
- The tolerance.

Not known:

- How large the waste gets on real coasts, and so whether 4 land tiles a place are enough; the sketch in 7.1 is a flat field.
- Which tests of the web client fail once the data is switched (8.2).
- How long a build of the tables takes on the larger map.
- Whether every seed leaves an open strip of sea; if not, how many variants the tool must try.
- No history was found for forest, coast and river crossings, robbery on land, escort prices and tolls on roads.

## 13. For the client (a list, no design)

For Codex after M3. Faults of the M2 drawing:

- Roads are straight lines from centre to centre that fan out of the hubs; about 4% cross water.
- Offices are drawn as towns.
- Coast art stands inland.
- The terrain canvas is drawn small and stretched.
- Places are 4 to 5 pixels wide when the whole world fits the screen.
- Zoom 1 shows about 1% of the world.
- The client makes its own map at run time. It has to read the engine's tile file, or the player walks on another map than the merchants.

New for the client: territory borders and waste, roads as tiles, the on/off button for the two ways, the order of the three criteria as a setting, the pressed way with its price, the tiles in reach this week.
