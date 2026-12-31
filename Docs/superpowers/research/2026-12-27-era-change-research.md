# Era change during play: research and a proposal

Date: 2026-12-27. Read from the code and data at `3a07aed8` (contains `rust-port` `54b64fb8`). Status: **research for the user's review. Nothing here is approved, nothing is built from it.** Korean copy: `2026-12-27-era-change-research.ko.md`.

**Order.** How does a running game move from one era to the next? Report with two or three ways and a recommendation; documents only, no code, no runs.

**How sure.** Every statement about the code was read at the line given. Counts come from small scripts that only read the CSV files. Nothing was built, run or measured, so every effect on prices, speed or balance is an inference and is marked as one. Historical figures come from search summaries and abstracts, not from the full papers (section 5).

**Paths.** `D/` = `engine/fes-data/src/`, `S/` = `engine/fes-sim/src/`, `data/` = `data/free/`. The files of `data/fullscale/` for goods, facilities, recipes, specialties, harvests, food groups, eras and market profiles are byte for byte the same as those of `data/free/`.

## 1. Short answer

- **The era is a property of the loaded data, not of the world.** Every program that plays the game loads era 1. No rule reads an era while the world runs, and the save does not hold it as a field.
- **Loading a later era in the middle of a game is the hard way.** Eras are interleaved in the files, so every number that identifies a good, a facility type or a market cell would shift. Nearly every saved table would need translating.
- **Loading all eras from the start is the clean way.** Then the numbers never move, and an era becomes a gate: which goods and types are known. The cost is about 79% more market cells in the large world from the first week.
- **The later recipes give so much more for the same inputs that speed is the real design question.** A thousand loaves need 5.3 farm-weeks in era 1, 1.5 in era 2, 0.31 in era 3 and 0.07 in era 4 (section 2.4). If all workshops changed in one year, most farms would lose their buyers in that year.
- **History did not switch.** Printing, water and wind mills, coke iron and steam spread over decades, first where they paid.
- **Recommendation (way 3): load all eras, open each era's knowledge for the whole world by a rule, and let each owner decide when a workshop changes.** This also fits what the user already approved on 2026-11-14 (four eras in order, knowledge shared by everyone in a world, facilities that change recipe by era, slow change through parallel factories).
- **Three things must be settled before any era after the first can work, whatever way is chosen:** the first aether mine depends on chance today (4.3), base prices do not follow productivity (4.4), and the price and output statistics do not know goods that appear after year 2 (section 3, row 14).

## 2. What depends on the era today

### 2.1 The loader

| What | Where |
|---|---|
| `load` loads era 1; `load_at_era` takes 1 to 4 | `D/database.rs:102-111` |
| Goods of a later era are skipped and only their names remembered | `D/database.rs:273-284` |
| A recipe that names a later good is dropped | `D/database.rs:381`, `:418` |
| A facility type whose first recipe is of a later era is skipped; otherwise the type gets **one** recipe, that of the latest era not after the loaded one | `D/database.rs:479-520` |
| At most one aid per recipe | `D/database.rs:458` |
| Whether an aid raises quantity or quality is derived at load: quality when the first output is a necessity | `D/database.rs:386-389` |
| Specialties, harvests and food groups leave out later goods | `D/database.rs:638`, `D/harvest.rs:33`, `D/food_groups.rs:65` |
| The content hash is the plain hash of all files for era 1 and has the era folded in for 2 to 4 | `D/database.rs:162-167` |

**Tables with an era.** `goods.csv` has a column `era`. `facilities.csv` has four recipe columns, `recipe_e1` to `recipe_e4`; the first one filled is the type's first era. `recipes.csv` carries the era only in the recipe's name. `eras.csv` has one row per era for the size of a new world, and its four rows are identical (`data/eras.csv:2-5`). `config.csv` and the scenario files name no era. Aids have no era of their own: they follow the recipe. Vehicles have none either: a wagon exists when the good `wagon` is loaded (`S/agents/merchant_vehicles.rs:29-36`).

### 2.2 Who reads the era after loading

- **Start of a world only.** Placement and opening balances read the row of the loaded era (`S/agents/start/spawn.rs:28`, `S/agents/start/balances.rs:74`, `S/agents/start/demand.rs:449`, `:779`). One option, off by default, keeps merchants from starting on a vehicle of a later era (`S/agents/merchants/mod.rs:160-172`, `D/config/defaults.rs:196`).
- **One running rule looks at a recipe's name.** The metal in a piece of jewellery is read from the smith's `_e1` recipe, so a piece holds the same metal in every era (`S/economy/treasure.rs:127-145`).
- **Nothing else.** All other rules read "the goods that are loaded" and "the recipe of the type". There are 32 places in 21 files of `S/` that take the recipe from the type (search for `recipes[...recipe]` without tests), among them production (`S/agents/production/lines.rs:386`, `:484`), planning (`S/agents/demand_forecast.rs:342`), investment (`S/agents/investment.rs:851`, `:897`), credit (`S/agents/credit_system.rs:765`) and mining rights (`S/economy/mining_rights.rs:240`, `:286`).

### 2.3 Programs, saves, client

- Every program loads era 1: the client (`Tools/v44/native/src/trade.rs:64`), `fes-golden` (`engine/fes-golden/src/lib.rs:126`, `record_data.rs:44`), the bench (`engine/fes-sim/benches/build.rs:21`) and the reports (`engine/fes-sim/examples/coinage_report.rs:303`, `finance_report.rs:280`, `metals_report.rs:433`). Eras 2 to 4 are loaded by tests only.
- **The save does not hold the era.** It holds the data hash, and a save with another hash is refused (`S/simulation.rs:279-284`). The building race design says a switch "stands in the save, as the era does" (`specs/2026-12-27-building-race-design.md:241`); that is not exact.
- No view that the engine gives the client contains an era. The client lists every loaded good and type (`Tools/v44/native/src/atlas.rs:16-25`, `holdings.rs:66`), so if all eras were loaded it would show unknown goods at once unless it filters. The names of all later goods and types are already in the client's language files (`Tools/v44/native/locale/data/name-data/`), except the transmutation works, which only the web sources name.

### 2.4 What each era brings

| | Era 1 | Era 2 | Era 3 | Era 4 |
|---|---|---|---|---|
| Goods (new) | 53 | 69 (+16) | 82 (+13) | 98 (+16) |
| Facility types (new) | 53 | 60 (+7) | 70 (+10) | 82 (+12) |
| Recipes in use | 53 | 60 | 70 | 82 |
| ... with an aid | 21, all primary: `hand_tools` | 60: `mill_gear` | 70: `rune_gears` | 81: `precision_runetools` |
| ... without an aid | 32 | 0 | 0 | 1 (`transmutation_works`) |
| ... that need fuel | 0 | 0 | 47 `aether_fuel` | 53 `aether_cell`, 4 `aether_fuel` |
| Necessities that exist (of 18) | **16** | 17 (+ soap) | 18 (+ canned food) | 18 |
| ... made only without an aid | **12** | 0 | 0 | 0 |
| Market cells, small world | 3,176 | 4,128 | 4,904 | 5,736 |
| Market cells, large world | 145,500 | 189,000 | 224,500 | 260,500 |

Market cells are counted from `market_profiles.csv` and the number of places; the extra cells for specialties and village goods are not in them.

**"15 of 17 necessities" is outdated, "12 without an aid" is still true.** Fish became a necessity on 2026-12-23 (`data/goods.csv:6`), so it is 16 of 18. The 12 are charcoal, bread, porridge, cheese, salt fish, sausage, pickles, clothes, shoes, pottery, cookware and candles. The other four of era 1 are produce, fish and salt (made with `hand_tools`) and meat (the hunting lodge with, the butchery without).

**What appears.**

- Era 2, goods: copper, paper, glass, pastries, spirits, fine clothes, soap, books, glassware, mirrors, mill gear, millstone, wagon, mirel tea, saffra perfume, argen fittings. Types: copper smelter, paper mill, glassworks, printing house, glassblower, tea house, perfumery.
- Era 3, goods: aether stone, aether fuel, rune gears, sunseed oil, canned food, aether stove, aether lamp, herald sheet, rune clock, aether engine, aether conduit, elowen elixir, keshite bearings. Types: aether mine, aether refinery, gear foundry, oil press, cannery, lampworks, clockmaker, engine works, lapidary, elixir house.
- Era 4, goods: rune steel, alchemic reagent, mana wire, alchemic cement, aether cell, rune cutlery, resonance horn, stitching engine, gear cycle, vigor tonic, rune lathe, precision runetools, aether dynamo, rune frame, mythar alloy, dravine filament. Types: reagent works, steelworks, wire works, cement kiln, cell works, artifice works, apothecary, lathe works, heavy works, mythar forge, filament works, transmutation works.

**What disappears.** No good and no facility type. But an aid loses its use: `hand_tools` is an input of nothing from era 2 on, although the toolsmith still makes 12 of them a week beside 6 `mill_gear` (`data/recipes.csv:836-841`), and households do not buy it. `mill_gear` loses its use in era 3, and `rune_gears` is only an input of the lathe works in era 4. The aid design left open whether the makers of `hand_tools` would lose their buyers (`specs/2026-12-14-aid-redesign-design.md:190`): by the data, they do.

**What changes in the recipes of types that already exist.**

| Step | New input | New output | Other |
|---|---|---|---|
| 1 to 2 | 7 types: stoneyard, bakery, brewery, chandlery, toolsmith, cartwright, silversmith | 8 types: stoneyard, bakery, brewery, tailor, chandlery, toolsmith, cartwright, silversmith | the two smiths take more metal for more pieces |
| 2 to 3 | 39 types take fuel; the printing house also oil | ironmonger, printing house | same |
| 3 to 4 | 47 types change fuel for cells; ironmonger also rune steel; lampworks and clockmaker mana wire in place of copper | ironmonger, clockmaker | same |

The first output of a type never changes. Total output against era 1 is 1.5, 2.5 and 4 times (exactly so for 41, 40 and 42 of the 53 types of era 1; the rest by rounding or because a second product was added).

**The gains multiply along a chain.** The inputs stay the same at every step while the output grows, so each stage saves on the one before it. For 1,000 loaves a week (from `grain_farm`, `mill` and `bakery` in `data/recipes.csv:3-14`, `:115-139`, `:397-434`; seed deducted, second products and aids left out):

| | Era 1 | Era 2 | Era 3 | Era 4 |
|---|---|---|---|---|
| Bakeries | 22.2 | 14.7 | 8.8 | 5.6 |
| Mills | 12.3 | 5.5 | 2.0 | 0.8 |
| Farms | 5.3 | 1.5 | 0.31 | 0.07 |

Households buy only a little more bread when it is cheaper (necessity elasticity 0.6, `data/config.csv:40`). So a full change of era 2 leaves most grain farms without a buyer. No earlier document states this.

**Eras are interleaved in the files.** New goods and types stand between old ones by family, not at the end. The number of a good is its place among the *loaded* goods (times four, plus the grade), and the number of a type is its place among the loaded types (`D/database.rs:513`). A load at era 2 therefore gives nearly every good and type another number than a load at era 1.

## 3. State of a running world

"Reload" = the database is replaced by one of a later era in the middle of a game. "All loaded" = all four eras are in the database from the start and an era only opens a gate. The right column says what goes wrong if the switch is made and nothing is done for that row.

| # | State | Where | Reload | All loaded | If nothing is done |
|---|---|---|---|---|---|
| 1 | Market cells: stock, lots, storage, price, demand | built once at the start of a world (`S/economy/mod.rs:119`, `S/economy/layout.rs:18`); the good of a cell is not in the save (`S/economy/markets.rs:811-870`) | convert: a new layout and every column moved to it | stays; cells of unknown goods exist and are empty | Reload: every column has the wrong length, or a price stands under another good. No function adds cells to a running world |
| 2 | Shelf lots, pledges, liens, orders, contracts by cell | `S/agents/credit/secured.rs:29`, `credit/liens.rs:24`, `orders.rs:13`, `contracts.rs:31-32`, `receipts.rs:86` | convert | stays | Reload: a loan is secured on another good |
| 3 | Goods by number: cargo, receipts, agency goods, requests, licences | `S/agents/cargo.rs:20`, `receipts.rs:110`, `intermediation/agency.rs:42`, `requests/mod.rs:50`, `licenses.rs:51` | convert | stays | Reload: salt becomes another good. The load check only asks whether the number exists (`S/simulation.rs:75-82`) |
| 4 | Contracts and requests that name a recipe | none does | – | – | – |
| 5 | Facilities: type, level, efficiency, cash | `S/agents/facilities.rs:48-53` | convert the type number | extend: the recipe's era and the turn of the last change | Reload: a bakery becomes another workshop. All loaded: every facility of a type runs the same recipe |
| 6 | Production lines | rebuilt from the data and cached; the cache compares type and place, not a recipe of the facility (`S/agents/production/lines_cache.rs:63-84`), and a second workshop of the same type in a place copies the first one's lines (`S/agents/production/lines.rs:411-413`, `:585`) | rebuilt | both keys must also hold the facility's recipe era | All loaded: a changed workshop keeps its old lines |
| 7 | Plans per market cell | `S/agents/orders.rs:206-223` | convert | must become a plan per cell and recipe | Two recipes in one market write to one plan and the last one wins (`S/agents/demand_forecast.rs:148-150`). See 3.1 |
| 8 | Inputs in store at a facility | slots by good (`S/agents/input_store.rs:88-137`) | convert | stays; what the new recipe does not use goes on sale through `consign_unused_store` (`:384-402`) | Old tools and fuel lie in the store for ever |
| 9 | Standing crops | by good with cost (`S/seasons/crops.rs:40-60`) | convert | stays: all crops are goods of era 1 and seed is the same in each era | A change in mid-season alters only the weeks still to come; the rule must say so |
| 10 | Licences and lobbying per nation and good | a table nations × goods, read with fixed length (`S/agents/policy.rs:40-53`, `:87-101`) | extend | stays | Reload: the save does not load |
| 11 | Subsidies and aid policies | by good (`S/agents/development.rs:63-74`) | convert | stays; a policy looks at who really has an aid (`S/agents/subsidies.rs:219-226`), so it follows each change by itself | – |
| 12 | Guilds | founded once, one per city and category made there (`S/agents/groups.rs:208-228`) | extend | extend, or accept | A category that comes later gets no guild |
| 13 | Price records | one entry per cell with demand; the count must be the same for all kept periods (`S/stats/prices.rs:50-63`, `:264-277`) | convert or start again | the count changes when a good opens, because a cell counts only while its good has demand; the record must count all consumer goods from the start | The save after the switch is refused |
| 14 | Price index and real output | the basket is year 2 for ever (`S/stats/price_index.rs:36-44`); real output leaves out goods without a year-2 price (`S/stats/macro_accounts/real.rs:141-144`) | – | extend: chain the basket at each opening | New goods never enter inflation or real output; from era 3 on growth is understated |
| 15 | Journal of goods | by good (`S/stats/journal.rs:134`, `:144`) | convert | stays | – |
| 16 | Mining rights, yearly amounts, capital cells | the yearly amount comes from the recipe (`S/economy/mining_rights.rs:276-300`); the cell is saved (`:57`) | convert | stays; amounts must read the facility's recipe | A solith or argen mine digs 40 a week in era 1 and 60, 100, 160 later (`data/recipes.csv:964-979`): more coin metal, see 4.4 |
| 17 | Treasure and coin metals | metal per piece fixed by the era-1 recipe (`S/economy/treasure.rs:127-145`) | convert the numbers | stays | – |
| 18 | Households: wanted and met necessities | `S/economy/households.rs:16`; growth of population reads them (`S/agents/household_growth.rs:62-75`) | – | nothing | *Corrected 12-27:* a good that was never on sale does not count as hunger (`S/economy/pricing/consumption.rs:412-425`, `S/economy/household_cash.rs:13`). Only its price climbs, since households want it and nobody sells it |
| 19 | Replay steps | a full save plus changes (`S/replay.rs:19-20`) | end at the switch | stays | The recorded sets are gone anyway since 12-25 |

**The same words, shorter.** With a reload, rows 1, 2, 3, 5, 7 to 11, 13 and 15 to 17 all need a translation, and one mistake is a silent one: the number still exists but means something else. With all eras loaded, only rows 5, 6, 7, 13 and 14 need work (and row 12, if later categories are to have guilds), and none is a conversion of old numbers.

### 3.1 A plan per cell and recipe

The lead ruled on 12-26 that this belongs to the era change, "since only era 4 `solith` has two recipes with one first output" (decision log, line 343). By the data there is a second case, in every era: **meat**, made by the hunting lodge and by the butchery. The planner includes primary producers (`S/agents/demand_forecast.rs:346`, `data/config.csv:101`), so where both sell in one market the plan of the cell is that of whichever was listed last. This exists today. It is small now; with owners changing one by one it would happen in nearly every market, because an old and a new bakery are two makers of one cell.

### 3.2 Saves and determinism

- **Same result with one and with four workers.** The change is decided once a year in facility order in one thread, as investment is today (`S/agents/investment.rs:202-204`). No random number is needed: habits are already drawn and saved. The lines cache is the one trap (row 6).
- **A save before and after a switch.** Needed: the turn each era opened, and per facility the era of its recipe and the turn of its last change. Everything else follows from these. A save taken in the week of the switch must hold a finished switch: decide and apply in the same step.
- **Older saves.** Refuse them, as the project does before release (`S/agents/contracts.rs:23-24`). **Trap:** a loader that reads all eras from the same files would give the *same* hash as era 1 today (`D/database.rs:162-167`). An old save would pass the check and then fail on column lengths, or be misread. The new load must have a hash of its own.
- **Not the same world as before.** Placement draws by type number (`S/agents/start/demand.rs:129`). With all eras loaded the numbers differ, so an era-1 game will not be equal, week by week, to today's even before anything opens. No records are compared at present, so this is the right time.

## 4. What the switch meets in the economy

### 4.1 A good without a seller

The first draft found no answer to how a price forms with no supply. In this code: with neither demand nor supply the price returns to its anchor (`S/economy/pricing/reprice.rs:64-93`). With demand and no supply the pressure is at its maximum and the price climbs by up to 15% per step against a pull of 2% (`D/config/defaults.rs:471-474`), so it rises until nobody wants the good any more; for a necessity that is five times the anchor (`data/config.csv:41`).

So a gate that sets demand to zero for unknown goods works, and the engine already has such a zero for goods made to order (`S/economy/layout.rs:143-147`). When the gate opens, the rising price is the signal for a founder.

### 4.2 Who builds the new factories

Private owners found any type whose product is wanted and whose inputs lie on the shelf for four weeks (`S/agents/investment.rs:618-631`, `:894-937`). This goes over all loaded types, so new types are founded without a new rule once the gate lets them through. Changing the use of an existing workshop is possible only after a bankruptcy or a takeover (`S/agents/investment.rs:505`), costs half the new type's value (`S/agents/investment.rs:97-103`, `data/config.csv:193`) and is paid **to the households of the place** (`S/agents/investment.rs:408-415`; the player's command does the same, `S/commands/facility.rs:443-450`). That answers the draft's open question about the payee.

### 4.3 The first aether mine depends on chance

In era 3, 47 of 70 recipes stop without fuel. Fuel comes from the refinery, which needs aether stone, which comes from the aether mine. The refinery needs no fuel itself (`data/recipes.csv:346-349`), so the chain can start, but:

- the mine is state-owned (`data/facilities.csv:14`), so private founders skip it (`S/agents/investment.rs:624`);
- a nation plans a mine only when the goods of its mines are dearer than their base price (`S/agents/state_projects.rs:269-283`, `:676-684`), and aether stone, which nobody can buy before there is a refinery, stays at its anchor;
- the refinery is founded only when four weeks of stone lie on the shelf (`S/agents/investment.rs:924-935`).

So the first aether mine is dug only if ordinary **ore** happens to be dear in a nation and, of the places there where a mine can stand, the neediest is a village on a vein (`S/agents/state_projects.rs:381-411`). There are 4 vein villages in the small world and 43 in the large one. A switch of the whole world without a rule for this can stop most industry.

### 4.4 Money and prices

- **Upper bound by arithmetic, not measured.** With the same coins and the same speed of money, output times 1.5 means prices down by a third. Over one year that is a slump; over 20 years it is 2% a year.
- **Base prices do not follow.** Each good has one base price for all eras (`data/goods.csv`, column `base_price`). The anchor moves with the quantity of money only, not with output (`S/economy/currency.rs:123-124`). After an era change the market price sinks below the anchor and is pulled back up at every step.
- **Investment then stops.** An owner founds or expands only where the price is at least the base price (`S/agents/investment.rs:908`). When a whole trade has become cheaper, this test fails for good. So the test, or the base price, has to follow the cost of the known recipes. This is a balancing decision that every way needs.
- **More metal from the mines.** The mines of solith and argen dig 1.5 to 4 times as much with a later recipe. This works against falling prices, but by accident and not by the coin rules.
- **The monetarist line.** Falling prices from productivity are not a fault to be fought with new coins; a sudden fall under fixed debts is. This argues for a slow pace, for private decision and private credit, and against state orders or state money for changing workshops.

## 5. How it went in history

All figures from search summaries or abstracts; the papers were not read in full.

| Change | What is reported | Pattern |
|---|---|---|
| Printing | About 1450 one city; by 1500 about 260 places with about 1,120 shops ([Mainz](https://www.mainz.de/en/microsite/gutenberg/erfindung/von_mainz_in_die_welt)). Distance from Mainz predicts early adoption, and cities that adopted grew faster in 1500 to 1600 ([Dittmar 2011](https://ideas.repec.org/a/oup/qjecon/v126y2011i3p1133-1172.html)) | 50 years, outward from one place, city by city |
| Wind sawmill | First mill 1594, moved to Alkmaar in 1595 ([Wikipedia](https://en.wikipedia.org/wiki/Cornelis_Corneliszoon_van_Uitgeest)). By 1630 there were 83 north of Amsterdam, 53 of them on the Zaan ([Construction History 14](https://www.arct.cam.ac.uk/system/files/documents/chs-vol.14-pp.83-to-87.pdf)). In London a mill was attacked by sawyers in 1768 ([Bowett](https://regionalfurnituresociety.org/wp-content/uploads/2013/02/london_s-first-commercial-sawmill-adam-bowett.pdf)) | One region in 35 years, another country 170 years later; resistance by those who lost work |
| Coke iron | Darby 1709; hardly used for wrought iron until the mid-1750s, when it became cheaper than charcoal iron ([Lumen](https://courses.lumenlearning.com/suny-hccc-worldhistory2/chapter/changes-to-iron-production/)) | Known for 45 years before it paid |
| Spinning jenny | Quick in Britain, very slow in France; Allen explains it by wages against the price of capital ([Allen](https://economics.web.ox.ac.uk/node/1467141)). Humphries and Schneider dispute the high wages ([LSE](https://eprints.lse.ac.uk/101309)) | The same knowledge, different profit, different speed |
| Steam | 2,191 engines traced in 18th-century Britain; S-shaped growth by county, tied to coal prices, water sites and mills ([Nuvolari, Verspagen, von Tunzelmann 2011](https://ideas.repec.org/a/afc/cliome/v5y2011i3p291-321.html)) | Follows cheap fuel, region by region, over a century |

The older report in `reports/` adds the same picture for hybrid corn and electricity, and that games which forced everyone over at once were criticised most.

**What this suggests.**

1. **Knowledge travelled fast, use travelled slowly.** Knowledge may open for the whole world; use must not.
2. **The pace was set by profit:** price of fuel and tools, wages, distance to the supplier. The engine can already compute these.
3. **Old and new ran side by side for decades.** Old methods were rarely forbidden; they were given up when they no longer paid.
4. **No date did it by itself,** but no later step came without the supplies of the one before. A date as the earliest moment plus a measure of the world fits better than either alone.

**A mismatch to know about.** The rules rest on about 1450 to 1800. Era 2 (geared mills, paper, glass, printing) lies inside it. Era 3 (first industrial revolution) begins only near its end, and era 4 (second industrial revolution) lies after it (`specs/2026-11-14-industry-structure-design.md:101-107`). The four eras are the user's decision (same file, 33-34), so this is no objection to them; it only says that history gives no pace for a game that passes through all four in a few decades. That pace is a choice (question 1).

## 6. What is already decided

The first draft of 12-22 does not mention the approved structure design of 2026-11-14 (DEC-137, `Docs/GDD/03_Decisions.md:621`). It already binds the era change:

| Decision | Mark there | Line |
|---|---|---|
| Four eras, entered in order, all playable | user | 33-34 |
| A research tree **shared by everyone in a scenario, with an advantage for the first developer**, and an era setting for free mode; both in a later design, which was never written | user | 38-39 |
| Most facilities keep their type and change recipe by era; where the change is too great a separate factory runs beside the old one, "so the switch happens slowly" | user | 91-93 |
| A world may build and trade everything up to its current era | not marked as the user's | 111-112 |
| A facility runs the recipe of the era it has been upgraded to and is never forced to change | not marked as the user's | 159-161 |
| No rule closes old facilities; losses are the pressure | not marked as the user's | 190-193 |
| The world's era caps the upgrades of output and quality | planner's call | 238 |

The rule that closes a facility after years of losses exists but is switched off (999 years, `data/config.csv:191`). Without it the farms of section 2.4 that lose their buyers stay for ever.

## 7. Three ways

### Way 1: the whole world switches at a year's end, with a conversion

At a set year the database is replaced by that of the next era and every table is translated. All facilities have the next recipe from that week.

- **Engine work: large, and thrown away.** A translator for rows 1 to 17 of section 3; a database that can be exchanged while the world runs (it is fixed at the start, and the save is bound to its hash); new market cells in a running world; a rule for the fuel, or 47 types stand still on the first day of era 3.
- **Saves:** the hash changes in the middle of a game; the save must hold the era to know which data to load. Every later change of data needs the translator again.
- **Balancing:** one shock per era. All output rises by half in one week, prices follow, debts do not.
- **Player:** one date to prepare for. No choice, and the merchant plays no part in how a method spreads.
- **In favour:** the market stays small in era 1, and each era is a world that can be tested by loading it.

### Way 2: all eras loaded, a rule opens each era, facilities follow by themselves

All goods and types are in the database from the start. An era opens for the world by a rule. A facility uses the newest known recipe in every week in which it can get the inputs, otherwise the old one.

- **Engine work: medium.** Gates for demand, founding, start placement, state projects and the client; a hash of its own; statistics (rows 13, 14); the recipe picked each week in production and in the other places that read it; plans per recipe.
- **Saves:** one field for the world. No conversion.
- **Balancing:** softer than way 1 because supply holds it back, but era 2 needs no fuel and only 7 types need a new input, so nearly all of era 2 arrives at once and free of charge.
- **Player:** sees new goods appear and can carry the missing inputs, but has no decision about his own workshops.

### Way 3: all eras loaded, knowledge opens by a rule, each owner decides (recommended)

As way 2 for the data and the gates. A facility carries its own recipe. Once a year the owner compares the known recipes with the present one and changes when it pays back; the change costs money, and the old recipe stays allowed.

- **Engine work: the most new rules, few of them new in kind.** Way 2's gates, plus two fields per facility, the 32 readers of the type's recipe turned into readers of the facility's recipe, and one yearly review. The parts exist: the payback test (`S/agents/investment.rs:830-843`), the payment to the households of the place, the sale of unused stock, the three habits (`S/agents/production/mod.rs:135-147`).
- **Saves:** two fields per facility and the opening turns. No conversion, now or for later eras.
- **Balancing:** more to tune (cost of the change, thresholds, the closing rule), but each value has a visible effect and a mistake is slow, not a shock.
- **Player:** decides for his own workshops, can carry fuel and tools to places that lack them, lend to early owners and buy from the late ones. This is the role a merchant had.

**A variant: knowledge per nation.** Each nation opens an era by itself. It gives the sharpest regional differences and room for "the first developer", at the price of a gate per nation in every rule that way 3 has once. It can be added later to way 3 as a delay per nation, without a change of its structure.

### Side by side

| | 1: switch | 2: automatic | 3: owners decide |
|---|---|---|---|
| Numbers of goods and cells | shift each time | fixed | fixed |
| Conversion of a running world | everything | none | none |
| Market cells in the large world from week 1 | 145,500 | about 260,500 | about 260,500 |
| Speed of change | one week | weeks to months | years |
| Regional differences | none | by supply | by supply, profit and habit |
| Fits the decisions of section 6 | no: forces everyone | partly: the old way disappears | yes |
| Fits history | no | partly | yes |

## 8. Recommendation

**Way 3.** It is the only one that keeps to "never forced to change" and "the switch happens slowly", it matches how the changes spread in reality, it needs no conversion of saves, and it reuses the rules for investment, credit and habits. Way 2 is its first half: if time runs short, the work can stop there and still be whole.

**The rules, in short (all values open):**

1. **Loading.** All eras at once, with a hash of its own. Each good and each type keeps its first era as a number; each type keeps its up to four recipes.
2. **Knowledge.** An era opens for the whole world at a year's end when both hold: a minimum year has passed, and a set share of the world's workshops runs the methods of the era before. The minimum prevents a rush, the measure prevents an era that nobody can supply.
3. **Unknown means absent.** No demand, no founding, no placement at the start, no entry in lists. When an era opens, a household wants a new good only after it was on sale in its market once, so that its price does not climb while nobody makes it. *(Corrected 12-27: hunger is not the reason, see row 18.)*
4. **The owner's decision.** Yearly, in facility order: the extra gain over the present recipe, with fuel and tools at market prices, must pay back the cost of the change. Inputs that cannot be bought in that market rule the recipe out. Habits: calculating owners go first, customary owners when enough neighbours have changed, frugal owners only from their own cash.
5. **The cost.** A share of the workshop's value, paid by the owner to the households of the place, as for a change of use today. Private credit is allowed.
6. **The old way stays allowed.** Workshops that lose money for years close, once that rule is switched on again.
7. **The state** neither orders nor pays for a change. Aid mandates and aid subsidies stay as they are and follow the workshop's present recipe.

**Order of work if approved.** (a) Load all eras with the gates shut, and show that an era-1 world runs soundly and what it costs in time and memory in the large world. (b) A recipe per facility and a plan per cell and recipe. (c) The opening rule, the yearly decision, the aether mine. (d) Statistics and the client. (e) Balancing: base prices, closing rule, cost and pace. Step (a) decides whether the approach is affordable; if it is not, the cells of an era can be added at its opening, which means converting only what is kept by cell (rows 1, 2, 7, 13 and 16) and leaves the numbers of goods and types stable.

## 9. Questions for the user

1. **How long should a game take through the eras?** History took more than a century per step. *Recommendation: era 2 after about 10 game years at the earliest, and about 10 to 15 years for most workshops to follow; eras 3 and 4 only in long games. The numbers are guesses to start from.*
2. **What is the advantage of the first developer?** You decided on 2026-11-14 that knowledge is shared and that the first one has an advantage. *Recommendation: the nation with the most new workshops learns the next era a few years before the others. Leave a separate tree of single inventions for later.*
3. **Who may dig for aether?** Today only the state, and that makes the start of era 3 a matter of luck. *Recommendation: private owners may lease a vein, as they do for solith and argen. It fits the market line and removes the chance.*
4. **Should workshops that lose money for years close again?** The rule is switched off. *Recommendation: yes, together with the era change, after a test in a small world; otherwise the farms and toolmakers that are no longer needed stay for ever.*
5. **May a game start in a later era?** *Recommendation: yes. Everything up to that era counts as known and all workshops start with its recipes.*

Not asked, because a sensible default exists or it was decided: whether old methods stay allowed (yes, decided in substance on 11-14), whether a change costs something (yes, otherwise everyone changes at once), whether the state may order it (no, by the monetarist line). Which kinds of company exist in which era was put off to this research by the merchant exits design (`specs/2026-12-23-merchant-exits-design.md:92`, `:96`); it does not touch the mechanism and can be decided when era 2 is designed.

## 10. The first draft of 2026-12-22, statement by statement

| Section | Statement | Today |
|---|---|---|
| 1.2 | `load` loads era 1; nothing moves a running game on | **true**; now `D/database.rs:102-111` |
| 1.2 | `fes-golden` and the examples load eras 2 to 4 | **outdated**: they load era 1; only tests load the others |
| 1.2 | Later goods skipped, later types skipped, one recipe per type | **true**; lines moved |
| 1.2 | Era folded into the hash; a save with another hash is refused | **true**; the check is now `S/simulation.rs:279` |
| 1.2 | The four rows of `eras.csv` are identical; read at the start only | **true** |
| 1.2 | `unit_margin` reads the one recipe of the type | **true**; `S/agents/investment.rs:848-851` |
| 1.2 | Change of use after a bankruptcy for half the value | **true**; `repurpose_cost` is at line 97, not 91 |
| 1.3 | 82 types, 265 recipes; 53, 7, 10, 12 types; 53, 16, 13, 16 goods | **true** |
| 1.3 | Output 1.5, 2.5, 4 times for 44, 43, 44 of 53 types | **true in substance**; I count 41, 40, 42 exactly |
| 1.3 | Seven types add an input in era 2; the two smiths take more metal | **true**; per piece the metal stays the same |
| 1.3 | Aids 21, 60, 70, 81; fuel 47, 53, 4 | **true**; the recipe without an aid is named `transmutation_e4` |
| 1.3 | Aid kind derived at load | **true**; now lines 386-389 |
| 1.3 | A quantity aid is worth 30%, a quality aid moves 20% up a grade | **true** |
| 1.3 | 17 necessities, 15 in era 1 | **outdated**: 18 and 16, since fish |
| 1.3 | 12 of them made only without an aid | **true** |
| 1.3 | Produce and salt with tools, meat both ways | **true**; fish with tools must be added |
| 1.3 | Owners' habits and aid policies are on another branch | **outdated**: built and joined |
| 1.3 | `mine` and `aether_mine` are state-owned | **true** |
| 1.3 | Each city has one guild | **outdated**: one per city and category of goods made there |
| 1.3 | Without a cost, every recipe of era 2 beats era 1 at once | **true** (1.5 × 0.7 = 1.05 without the aid) |
| 2 | Summary of the research report | **true** as a summary; its marks "search summary only" still hold |
| 2 | No literature on prices without supply | **answered from the code** in 4.1 |
| 3 | Options A, B, C | **still the right three**; A is close to way 3, C to way 1, B to the variant per nation |
| 3.4 | A reload in the middle of a game is forbidden by the hash | **true**, and it is not the main obstacle: the shifting numbers are |
| 3.4 | A needs all eras loaded and new fields per facility | **true** |
| 4 | "A, with a year as the moment of knowledge" | **mostly kept**; the measure of the world, the shared knowledge and the first developer are missing |
| 4.1 | The start must skip unknown goods and types | **true**; the places are now listed in section 3 and 4 |
| 4.3 | Payee of the conversion cost not traced | **answered**: the households of the place |
| 4.4 | The chain starts because the refinery and the cell works need no fuel | **true for the recipes, not enough**: the mine depends on chance (4.3) |
| 4.7, G1 | Guild workshops change late and get a skill bonus | **no evidence and little effect**: left out here |
| K1, K2 | Year floor, then known everywhere | **kept**, with a measure added |
| K3 | A world may start in a later era | **kept** |
| R1 to R4 | Menu, one recipe at a time, old ones stay, cost of a change | **kept** |
| R5 | A year of learning at 85% | **open**: a value for the balancing; the cost may be enough |
| A1 to A6 | Yearly decision by habit | **kept** in substance |
| S1, S3 | No rule for tools; households want a good after its first sale | **kept** |
| S2 | New types are founded by the existing rules | **true**, except the aether mine |
| P1, P2 | The player changes at the same cost; methods are not traded | **kept** |
| N1 | The state neither orders nor pays | **kept** |
| E1, E2 | The era is only a statistic | **conflicts** with the design of 11-14, where the world has a current era that also caps upgrades; the share can still be shown |
| V1 to V4 | New hash, two fields, index order, no coins created | **kept**; the hash needs care (3.2) |
| 6.2 to 6.4 | Who makes which aid and fuel, what unlocks what | **true** |
| 7.2 | Seasons not on this branch; aid task not built | **outdated**: both joined |
| 7.2 | A change to era 2 brings aid policies to the 12 necessities | **true** |
| 7.3 | Nine questions | **1, 5, 8** remain (questions 1, 3, 5 here); **2, 3, 4, 7, 9** have a default; **6** dropped |
| 8 | Large world not counted | **answered**: same tables, cells in 2.4 |
| 8 | Whether `facility_gain` can take another recipe | **answered**: no, it takes a type (`S/agents/investment.rs:564`) |

The same outdated numbers ("15 of the 17") stand in `plans/2026-12-14-plan4-execution.md`, section 12.

## 11. Not established

- **Time and memory of 79% more cells** in the large world. Nothing was measured; this is the first thing step (a) has to show.
- **Every effect on prices, profits, population and bankruptcies.** No run was made. The bread table is arithmetic on recipes; the third in 4.4 is an upper bound.
- **How fast owners would really change.** *Added 12-27:* the tables show that at base prices each of the 183 changes pays for itself within seven months, so profit alone would not make the change slow. The design draws the consequence (`../specs/2026-12-27-era-change-design.md`, 5.2).
- **Whether a mine of era 3 is ever founded** in a run: only the rules were read.
- **How many places outside the 32 found** depend on "one recipe per type" in another form. The search looked for one spelling.
- **The history sources in full.** Not found: a count of coke and charcoal furnaces by year, and the numbers of jennies in Britain and France. The figure of 1,120 shops is from the city of Mainz, not from a paper.
- **The client.** Only the places that list goods and types were read.
