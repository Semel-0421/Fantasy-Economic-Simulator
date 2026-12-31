# Seasons, the manor and patronage: harvest by calendar, spoilage, the lord's dominion, standing and privileges

Date: 2026-12-15. Status: draft for the user's review. Korean copy: `2026-12-15-seasons-manor-patronage-design.ko.md`.
Second and third of the three specs from `Docs/superpowers/notes/2026-12-14-aid-season-land-works/findings.ko.md`,
written as one because the user found the parts tied together. The first is `2026-12-14-aid-redesign-design.md`.

Marks: **[User]** decided by the user in the discussion of 2026-12-15. **[Proposal]** the Planner's call,
open to correction. **[Draft]** a number that measurement will change.

## 1. Why

**[User]** The player should trade on the season: prices fall at harvest and rise in the lean months,
and buying low to sell high across the year pays. Spoilage is there so that fresh food cannot simply
be stored: it has to be processed. Processing is the early cash cow that funds later, higher business.
Farming without wages through the lean months is the manor of era 1. Building ties with the powerful
of each place is a goal of its own, paid back in privileges.

What the engine does today (`codex/plan3-impl`):

- No season. Every facility makes the same amount every week.
- Storage loss exists and is off (`market.decay_permille` 0, one value for all raw goods above 8 weeks of cover).
  The facility input store never spoils. Carriage and shelves have a spoilage path (`LossCause::Spoilage`).
- Households want each food by its own weight (`base_demand`: produce 12, pickles 16, meat 10, sausage 20, salt fish 20, fish 0)
  and do not switch between them. A food product has that weight once, split over the grades by
  `food.<grade>.demand_permille` (360, 500, 100, 40); a good of another category has it in each grade a market sells: four
  in a city, two in a village. Only `pickles` carries the tag `preserved`.
- Households grow produce and cheese at home and consign the surplus to the market every week.
- Drought halves crop supply in a region for 6 weeks; a bumper harvest raises it by half for 4 (`events.csv`).
- The price reads 25% of a stock as a week's supply, so a harvest glut would crash it (note, section 3:
  0.18 to 5.6 times the anchor and 19 to 20 sold-out weeks a year; throwaway figures, not verified).
- Villages are 20% free at the start; the rest are bound, run away slowly and are freed over the years
  (DEC-079). Noble houses hold villages and cities under a lord and vassal contract and take shares of
  the income tax (DEC-076). Half of village wages leaves for the towns (DEC-077).
- A bound villager is paid like anyone else. Every facility has one owner. No lord owns a farm.
- Influence is counted by nation (assets, jobs, lobbying) and moves national policy once a year (DEC-058).
  Guild members get cheaper insurance, the guild warehouse and a licence recommendation (DEC-057).
  Nothing ties a party to a single house, and no benefit goes to one party alone.
- The web map generator computes latitude (48 north to 48 south), temperature and rain, but the engine
  receives terrain tags only; nodes have no coordinates.

## 2. Goals

- A year that can be read: each place has a harvest calendar a player can learn, and a forecast before it.
- Fresh food spoils, grain keeps, preserved food carries the year. Processing earns the seasonal margin.
- Households prefer fresh food while it is not too dear, so the season shows in what is sold.
- A lord's own facilities run on corvée and the house purse, so farms survive the lean months.
- A lord's dominion covers every facility under the lord's protection and is a tax right unless an edict says more.
- Standing with a house is built by what a party does there, or bought, and returns as privileges.
- Balance is checked by forecast formulas before simulation runs are spent on it.

Non-goals: land quality, reclamation, sluices, a lord's policy for a fief beyond toll, tax relief and
two works (those are built with DEC-158), building warehouses, edicts of
requisition, price control or export ban, scenario events, any change to Plan 4m, any change to the
necessity elasticity 0.6 (measurement first).

Anti-goals: a season so flat that nobody notices it; a season so violent that villages starve every
spring; a privilege that is only a price list; a manor that leaves the player no way into primary industry.

## 3. Approaches

How the three parts are written and built.

1. Three specs, built in order (manor, then seasons, then patronage). Each can be tested alone.
   The Planner recommended this.
2. Two specs: manor with seasons, patronage apart.
3. **One spec, built in one piece (chosen) [User].** The parts are tied: the manor is what lets a
   seasonal farm live, and corvée for others is a privilege. Bugs are fixed first; balance is checked by
   macro formulas, which is cheaper than runs.

Smaller choices made on the way, each with the alternatives the user turned down, are in section 4.

## 4. Decided by the user

| # | Decision | Turned down |
|---|---|---|
| U1 | The season is for trading on price, not mainly for famine | Famine readiness as the centre |
| U2 | Spoilage drives processing; processing is the early cash cow | Storage as the main bridge |
| U3 | Grain keeps; other fresh food spoils fast | Grain spoiling fast too |
| U4 | Households prefer unprocessed food other than grain; eating in season offsets spoilage | Preserved food only when fresh is missing; fresh goods as inputs only |
| U5 | Fresh comes first only inside a premium over preserved food | Fresh first at any price |
| U6 | Each node has a climate zone and a hemisphere, set in the map data for the game's convenience | Raw latitude and temperature per node; one calendar for the world |
| U7 | Harvest time also shifts a little by year, with a forecast | Yield alone varies |
| U8 | Farms work all year and yield only at harvest | Farms idle outside the season |
| U9 | The manor covers every primary facility of a village | Crop farms only |
| U10 | Bound people live on plot sales and a small corvée wage | Plot only; rations in kind |
| U11 | Bound people owe labour only; the rest is kept small for the game | A share of the plot; cash dues |
| U12 | Every industrial facility inside a lord's protection is under the lord's dominion; without an edict that is the tax right; building and running costs fall on the operator | Facilities split into manor and free by plot; leases |
| U13 | Corvée serves the lord's facilities, and may be granted to others as a privilege | Corvée for the lord only; anyone hiring bound people |
| U14 | Ties with the powerful are a game goal: fee discounts, guild favours, special treatment by the state, priority in international trade | — |
| U15 | Standing grows by contribution; investment, donation and sponsorship buy it directly; events are for scenario mode only | Money only; events in free play |
| U16 | Precious metals: Plan 4m stands; mining rights and pre-emption are the crown's standing edicts | Lords owning the metal |
| U17 | Each lord sells the harvest by temperament and by the state of the purse | All at once; all spread evenly |
| U18 | One spec, one build, bugs first, balance by macro formulas | Three specs |

## 5. Design

Every number below is **[Draft]** unless marked otherwise and lives in `config.csv` or a data file.

### 5.1 Calendar

- C1 **[User]** A node has a climate zone (`warm`, `temperate`, `cold`) and a hemisphere (`north`, `south`).
  **[Proposal]** Two new columns in `map_nodes.csv`; a blank inherits from the parent; a continent must
  carry both, and a child may set its own (a continent across the equator sets the hemisphere by nation
  or region). The map drawing follows the data, not the other way round.
- C2 **[Proposal]** A new file `harvest.csv` (`good,climate,start_week,length_weeks`) names the seasonal goods.
  A raw good with no row is not seasonal. First data, in weeks of a 52-week year, northern hemisphere:

  | Good | warm | temperate | cold |
  |---|---|---|---|
  | `grain` | start 32, 8 weeks | start 36, 6 weeks | start 38, 4 weeks |
  | `produce` | start 14, 30 weeks | start 24, 16 weeks | start 28, 10 weeks |

  The southern hemisphere adds 26 weeks. Specialty crops and fibre get rows when they are tuned.
- C3 **[Proposal]** Place offset, fixed for a world: a nation, a region and a village each add a whole
  number of weeks hashed from the world seed and the node (nation ±1, region ±2, village ±1). The three
  are summed first; for a season shorter than 8 weeks the sum is halved toward zero. Siblings share
  their parents' offsets, so neighbours are alike and far places differ.
- C4 **[User]** Year shift. **[Proposal]** Each seasonal good in each region has a harvest year of its own,
  which begins 10 weeks before its unshifted season start (weeks count modulo 52, so a season may cross
  the calendar new year). At that moment the timing shift of that harvest is drawn for the continent and
  for the region (−1, 0 or +1 each, so −2 to +2 together) from `DetRandom` keyed by world seed, the
  harvest's index, the node and the good. Nothing is drawn at the calendar new year.
- C5 **[Proposal]** Inside a season of `L` weeks the harvest follows a triangle: week `i` (from 0) has the
  weight `min(i + 1, L − i)` over the sum of those values.

### 5.2 Growing and harvest

- G1 **[User]** A seasonal facility works every week: it pays wages, upkeep and its aid as today.
- G2 **[Proposal]** What it makes each week goes to a standing crop held by the facility, by good and grade,
  instead of to stock. The standing crop cannot be sold, moved, seized or spoiled. Aids act when the
  week's output is made, exactly as the aid redesign defines, so an unaided week grows less (or a lower grade).
- G3 **[Proposal]** At the start of its season the facility fixes the harvest, per good and grade:
  `target = standing crop × the harvest's yield`, rounded down. The standing crop is then emptied and
  starts growing for the next harvest. Each week of the season releases `target × weight of the week` to
  stock in whole units, the remainder carried, the last week releasing the rest of the target. The
  harvest enters the production accounts in the week it is released.
- G4 **[Proposal]** Yield of a harvest: continent factor × region factor, each a sum of two uniform draws
  mapped to 900 to 1100‰ (so 810 to 1210‰ together, extremes rare), drawn with C4's shift.
- G5 **[Proposal]** `drought` and `bumper_harvest` leave `events.csv`. A region's year is named a drought
  under 880‰ and a bumper year over 1130‰ for the news and the statistics. Other events are untouched.
- G6 **[User]** Forecast. **[Proposal]** 8 weeks before a region's earliest season the year's timing shift
  is published exactly and the yield as one of three bands (poor, fair, good). The newspaper of Plan 4c
  carries it when it exists; until then it is a row on the region's screen.
- G7 **[Proposal]** Home output of a seasonal good (`produce`) follows the node's calendar the same way:
  it accrues weekly and is released over the season. Cheese is not seasonal.
- G8 **[Proposal]** A world starts with standing crops and stocks as if it had run: each seasonal facility
  holds the weeks grown since its last season, and markets hold what an even sale since the last harvest leaves.

### 5.3 Spoilage and storage

- R1 **[User]** Grain keeps, other fresh food spoils fast. **[Proposal]** A new column `spoil_permille` in
  `goods.csv`, a week: `grain` 1, `produce` 80, `meat` 150, `fish` 250, `flour` 2, every other good 0. `market.decay_permille` and
  `market.decay_cover_weeks` are removed.
- R2 **[Proposal]** Spoilage applies to every unit wherever it is held (market, carriage, warehouse,
  facility input store, a player's cart), with no cover, and is booked through the existing loss path
  with its owner. The standing crop is exempt (G2).
- R3 **[Proposal]** The tag `preserved` goes on `pickles`, `salt_fish`, `sausage`, `cheese`, `canned_food`.
  It marks the goods of 5.4 and has no other effect.
- R4 **[Proposal]** Each node has a warehouse capacity by level (`storage.city_units`, `storage.village_units`).
  Goods held back from the market at a node (a merchant's R6 holding, a house's or a facility's unsold
  harvest beyond 4 weeks of its sales) are in the warehouse and pay a rent of 0.25% of the good's anchor
  price per unit and week to the node's holder. Goods on the market shelf, in carriage or in an input
  store are not. One party holds at most 25% of a node's capacity. Building more capacity is on hold.
- R5 **[Proposal]** Offer rule for a seasonal good that keeps (`spoil_permille` 5 or less; `grain` today).
  A holder offers each week `stock ÷ weeks until the next season of that good begins at the holder's node`
  (at least 4 weeks), and the price reads the sum of the holders' offers as the week's supply in place of
  25% of the stock. A lord's temperament changes a house's offer (M8). A seasonal good that spoils faster
  (`produce`) and every other good are offered whole and priced as today.
- R6 **[Proposal]** Merchants trade across time as they trade across space: "this market, 4, 8, 13 or 26
  weeks from now" is a destination whose expected price is that market's price in that week a year
  before, whose cost is rent plus spoilage, and whose room is R4. A 52-week price history per market
  and good is kept and saved. Until a market has a year of history, the expected price is the anchor
  raised by rent plus spoilage for each week since the node's last season ended. A holding is judged
  again each week and may be sold early.
- R7 **[Proposal]** Order inside a week, for every good: release (G3), offer, purchase, spoilage. What is
  bought in a week does not spoil in that week.

### 5.4 Fresh first

- F1 **[User]** Households prefer fresh food other than grain. **[Proposal]** A new file `food_groups.csv`:

  | Group | Fresh | Preserved |
  |---|---|---|
  | greens | `produce` | `pickles`, `canned_food` |
  | meat | `meat` | `sausage` |
  | fish | `fish` | `salt_fish` |

  A group's need per head is the sum of its members' demand weights as the loader gives them: a food
  product has its `base_demand` once, split 36, 50, 10 and 4% over the grades, a fresh good in every grade sold. In a city with all four grades
  that is greens 64 (76 from era 3 with `canned_food` 12), meat 60 and fish 36 after F5; in a village
  with the two lower grades 37, 37 and 25 (a preserved good of 20 counts 17 there, of 16 counts 13). Total food demand changes only by F5. Cheese, bread and porridge stay
  outside the groups.
- F2 **[User]** Fresh comes first inside a premium. **[Proposal]** Let `r` be the fresh good's price as a
  ratio to its anchor, divided by the same ratio of the group's preserved goods on that market
  (averaged by the stock on the shelf). The fresh share of the group's need is 100% while `r` is at most
  1000‰, falls in a straight line to 0 at `households.fresh_premium_permille` (1500), and the preserved
  goods fill the rest in proportion to their weights. With no preserved good on the shelf the fresh
  share is 100% up to the choke price.
- F3 **[Proposal]** The necessity curve and the budget apply to the group's quantity, at the price of
  what fills it (fresh and preserved averaged by quantity), as they apply to one good today. Raw fish
  gains household demand through its group.
- F4 **[Proposal]** What a household eats from its own plot counts against the greens group first.
- F5 **[User, from F12]** `fish` gets `base_demand` 4 and `salt_fish` keeps 20. A raw good that is not
  in the food category has its `base_demand` in every grade it is sold in (section 1), so fresh fish
  weighs 16 in a city and 8 in a village, and the fish group's need is 36 and 25. Fresh fish output must
  then be 2.0 times today's in city terms (16 + 20 ÷ 1.2 against 20 ÷ 1.2 in era 1); the start sizes
  fisheries from that demand. With it the fish salter can pay, before wages:

  | `base_demand` (salt fish 20) | City weight | Fishery output | Era 1 coast | Era 1, 1 week inland | Era 2 coast | Era 1 coast, village weights |
  |---|---|---|---|---|---|---|
  | 0 (today) | 0 | 1.0 | 0.80 | 1.22 | 0.84 | 0.80 |
  | 2 | 8 | 1.5 | 0.93 | 1.28 | 1.04 | 0.89 |
  | 3 | 12 | 1.7 | 0.98 | 1.30 | 1.11 | 0.92 |
  | **4** | **16** | **2.0** | **1.02** | **1.31** | **1.17** | **0.95** |
  | 5 | 20 | 2.2 | 1.05 | 1.32 | 1.22 | 0.98 |
  | 15 | 60 | 4.6 | 1.22 | 1.38 | 1.47 | 1.14 |

  (times the fish anchor; 1 is break-even.) The user's rule of 2026-12-15 is the lowest value at which
  salting pays at the coast in era 1. It was first written as a weight of 15, read as the whole weight;
  in the data that would be 60 in a city. The user set `base_demand` 4 the same day: the same effect as
  was chosen (a total near 15, output about twice, break-even just passed). Salt fish carried inland
  sells above that, which the check does not count. Necessity spending at mid-grade base prices rises
  about 0.9% (192 on 21,656 in a city, Plan 3 prices).
- F6 **[Proposal, from F12]** A seasonal fresh good's weight should be at most `need × season weeks ÷ 52`
  of its group, taken for the temperate season. Plan 3's produce does not fit: `base_demand` 12 is 48 of
  a city need of 64 (eras 1 and 2) and of 76 (eras 3 and 4), against a cap near 20, so 16% (era 1), 29%, 34% and 40% (era 4) of the produce farms' output
  is more than a 16-week season can sell fresh and preserve
  (section 10). The weights are not changed in this build: lowering them changes Plan 3's whole food
  demand. The acceptance run (section 7) shows whether the produce price holds; the user decides then.

### 5.5 The manor and dominion

- M1 **[User]** Every facility has one operator, who pays to build and run it. That is the owner field of today.
- M2 **[User]** Every industrial facility at a node is under the dominion of the house that holds the node,
  and of that house's lords above it up to the crown (the chain of DEC-076). Without an edict dominion
  is the tax right: the income tax shares of today, unchanged.
- M3 **[Proposal]** A house can be an operator. Its costs leave the purse of the house seated at that node
  (one purse per node, as today) and its sales enter it. A facility the state owns is the state as
  operator in the same way. A house or a state that operates a facility pays the same taxes as any
  operator; a share that falls to itself nets out.
- M4 **[User]** The manor is a village's primary facilities operated by its lord. **[Proposal]** At world
  start a village's lord operates `round(bound share × primary facilities)` of them, at least one where
  the village has any, taken in facility order; the rest keep their operators. Lords build and close
  facilities by the same quarterly entry and exit rules as any operator. For a seasonal facility, of any
  operator, those rules read the last 52 weeks, not the quarter.
- M5 **[User]** Corvée. **[Proposal]** Bound people work only at their lord's facilities in their village and
  at facilities holding a corvée grant (P5), in that order, for `manor.corvee_wage_permille` (250) of
  the weekly wage. Jobs beyond the village's bound people are filled by free people at the full wage, so
  a manor turns into a wage farm as its people are freed. A house that cannot pay a week's corvée wages
  owes them as arrears, settled first out of its next sales.
- M6 **[User]** Other operators hire at the full wage. Corvée reaches them only by privilege (P5).
- M7 **[User]** A bound household's cash is the corvée wage and the sale of its plot's surplus. It owes
  labour and nothing else. Its demand is the same list as any household's, bought within its cash.
- M8 **[User]** A lord sells by temperament and by the purse. **[Proposal]** A house whose purse is under
  `manor.pressed_weeks` (8) of its outgoings offers all its stock at once. Otherwise by a habit hashed
  per house: Calculating (500‰) holds stock while last year's price at a later week, less rent and
  spoilage, beats today's; Customary (300‰) follows R5; Open-handed (200‰) offers all at once.
  **[Changed, DEC-158]** Houses have a ruling type now (improver, extractor, matcher). When stage 2 is
  built, this habit follows that type instead of a second draw.
- M9 **[Proposal]** DEC-077's half of village wages leaving for the towns applies to full wages only, not to
  the corvée wage: the lord's revenue already reaches the towns through the house. Emancipation,
  runaways and the 49 years of redemption stay as DEC-079 has them.
- M10 **[User]** Plan 4m is untouched. A mining right and the crown's pre-emption are standing edicts of the crown,
  owed by whoever operates the mine, a lord included.

### 5.6 Standing and privileges

- P1 **[Proposal]** Standing is a number from 0 to 1000 held by a house toward a party (the player, a
  company, a merchant group). NPC parties earn it by the same rules, so privileges are contested.
- P2 **[User]** Contribution builds it. **[Proposal]** Once a year, per house and party, from the year's
  totals: `+1 per 100 coins of tax paid under that house's dominion (counted before any relief),
  +1 per 10 jobs kept there on average over the year, +20 per request of the house met`; then
  `standing = (standing + gain) × 900‰`. A request is a town request (economy-flow spec 6.2) of a node
  the house holds. With this decay a steady gain `G` settles at `9 × G`, so the thresholds of P5 need a
  yearly gain of 34 to 67; F15 must show whether that is reachable before the numbers are kept.
- P3 **[User]** Money buys it directly. **[Proposal]** Three forms:
  donation: a gift to the house purse, +1 standing per `patronage.gift_coins` (50), at any time;
  investment: a loan to the house for 5 years at half the bank's rate, +1 per 200 coins a year while it
  stands; a house borrows at most one year of its income this way;
  sponsorship: a yearly pledge that holds one corvée grant, tax relief or guild favour without the
  threshold, at `patronage.sponsor_multiple` (3) times what it saves in a typical year. A sponsored
  grant is outside the count of P4, one per kind and house. Royal favour and trade priority cannot be sponsored.
- P4 **[Proposal]** A privilege is granted by a house to a party for a year when the party's standing,
  averaged over the last 52 weeks, is at the threshold; it renews while that holds. Each house has a
  limited number of each kind, given to the highest average first.
- P5 **[User]** What is granted, by grantor. **[Proposal]** first set:

  | Grantor | Privilege | Effect | Threshold | Per house |
  |---|---|---|---|---|
  | Village lord | Corvée grant | the party's facilities in that village fill up to 20 jobs with bound people left over by the lord, at the corvée wage | 400 | 1 |
  | Village or city lord | Tax relief | the granting house's own share of the party's tax there is halved; the shares of the lords above are untouched | 300 | 2 |
  | City lord (guild seat) | Guild favour | market fees and warehouse rent for the party in that city cut by 30%; its share of the warehouse may reach 40% | 300 | 3 |
  | Crown | Royal favour | licences of that nation at half price; first in line when mining rights are sold | 500 | 2 |
  | Crown | Trade priority | international and intercontinental licences at half price; the party's cargo is loaded first when carriage across that nation's border is short | 600 | 1 |

- P6 **[Proposal]** An edict is any right beyond tax that a dominion holder exercises. This spec has three:
  the corvée grant, tax relief, and the crown's standing edicts of Plan 4m. The others are on hold.
  **[DEC-158]** The relief a house gives everyone at its place (G3) is not this edict: relief for one
  party stays here.
- P7 **[User]** Events that move standing belong to scenario mode. The engine exposes one call a scenario
  script can use to add or remove standing; free play never calls it.
- P8 **[Proposal]** DEC-058 influence and lobbying are unchanged and separate: they move a nation's policy
  for everyone, standing moves one house toward one party.

### 5.7 Balance by formulas

**[User]** Balance is checked with macro formulas first. **[Proposal]** `fes-forecast` gains these checks,
each read from the data and the placeholders above, each with its own section in the formula-checks spec:

| Check | What it predicts |
|---|---|
| F10 seasonal price path | price of a seasonal good week by week when holders are indifferent between selling now and later (rent and spoilage), and the yearly swing by climate |
| F11 preserving margin | whether a preserving recipe pays when it buys fresh at the harvest price and sells over the lean weeks |
| F12 fresh and preserved shares | weeks of the year a group is filled by fresh food, by climate, and the preserved demand that follows |
| F13 house purse through the year | the lowest point of a lord's purse between harvests, in weeks of outgoings |
| F14 village cash | a bound household's yearly income against the cost of its necessities |
| F15 years to a privilege | years a typical operator needs to reach each threshold by contribution alone, and the price by donation |
| F16 weather | how often a region has a drought year and the isolated price that year |

## 6. Constraints

- Deterministic: every draw is keyed by world seed, year or week, and node; no floating point in the engine.
- Golden hashes are not a gate while the money redesign runs; fixtures are re-recorded.
- Saves gain versioned columns (standing crops, harvest targets, each harvest's draws, the 52-week price
  history, standing, privileges, wage arrears, a house's habit).
- Money is conserved: corvée wages, rent, gifts and loans are payments between existing purses.
- File and function limits of the refactoring standards hold.
- Built after Plan 3, Plan 4 and the aid redesign, on their accepted commit.

## 7. How it is checked

- Unit tests per rule group (calendar, release, spoilage, fresh first, corvée, temperament, standing, privileges).
- Bugs first: the build is accepted when its tests and the package gate pass and a 3-year run of both data
  sets ends without a money residual, a negative stock or a sold-out staple lasting more than 8 weeks.
- Balance second: F10 to F16 are run on the data before any tuning run; a placeholder is changed when a
  formula says so, and a simulation run is spent only to confirm.

## 8. Calls made by the Planner (correct any of these)

- Seasonal goods in the first data are `grain` and `produce` only.
- Meat and fish spoil but have no season.
- `canned_food` sits in the greens group, though it is made of meat and produce.
- Corvée pay is a quarter of the wage; jobs beyond the bound people are paid in full.
- Bound people buy from the same list as others; no rations; hunger falls to the alms rule and the lord's protection of today.
- A lord's revenue reaches the towns by the house's spending rules of today.
- The lord's third habit is "open-handed" in place of the aid spec's "frugal".
- The corvée wage does not lose DEC-077's half to the towns.
- Fresh goods that spoil fast are not spread over the year by their holders; only grain is.
- The numbers of 5.6 (thresholds, counts, rates) and the first set of five privileges.
- Storage capacity is a setting per node level; nobody builds more yet.
- Fresh fish adds to food demand beside salt fish 20 instead of taking from it (F5; `base_demand` 4, a city total of 16, is the user's).
- Produce keeps Plan 3's weights although 16 to 40% of its farms' output is more than the season can sell (F6); the 3-year run decides.
- Grain is not added to the household plot.

## 9. Left to the builder

- How a house or the state is encoded as a facility's operator.
- Where the standing crop, the year's draws, standing and privileges are stored, and the save versions.
- How a party (player, company, merchant group) is identified across the standing table.
- How the web map's drawing follows a node's climate zone and hemisphere.
- Integer rounding wherever a share is split.

## 10. Not known

- Whether the engine limits a facility's output by the workers a node has. M5 and M6 assume jobs can be
  counted against bound and free people; if they cannot, that count is part of the build.
- Whether Plan 3's facility tax already pays a share to the village lord.
- How Plan 4m's implementation plan treats a mine's owner (only its spec was read).
- How the map generator places nodes on its terrain (only its header was read).
- The figures of the note's section 3 were throwaway calculations and are not relied on here.
- None of the placeholders has been run through a formula or a simulation.
- F12 was run on 2026-12-15 (`fes-forecast`, branch `claude/formula-checks-f8`, the data of `rust-port`,
  both data sets alike), with the user's answer to the reviewer: fish needs a fishery, meat a ranch, and
  both spoil faster than other food. Result: preserved food keeps its market. Fresh output is sized by
  today's weights, so fresh meat can fill only 67% of the group's need at the source and 23 to 38% three
  weeks away; sausage fills the rest at 0.86 of its anchor at the source and above it inland, and the
  sausage maker can pay 1.4 to 3.7 times the meat anchor before wages. Two things followed for the data (now F5 and F6):
  **fish** has no fresh weight today, so at the coast salting pays only 0.80 to 0.84 of the fish anchor in
  eras 1 and 2 (it pays from one week inland): fish needs a fresh weight and the fisheries the output for
  it. **Produce** in a 16-week season cannot be eaten fresh at today's 75% share: the year needs 0.84
  (era 1) to 0.60 (era 4) of today's produce output, so produce farms are oversized by that much.
  The check takes one market with every household at the same distance, and leaves out wages, home
  output and the offer and storage rules. F5's table uses the same formulas with the recipe margins of
  `rust-port`, whose food weights are those of Plan 3. A first version of F5 and F6 read the `base_demand`
  column as a good's whole weight; the second Codex review of the plan (2026-12-15) showed the loader
  gives a fresh good that value in every grade, and both were recomputed.
- F15 was run the same day: with 10% decay a privilege holds at a yearly gain of 33 (threshold 300) to
  67 (600), which is 3,333 to 6,667 coins of tax, 333 to 667 jobs or 1,667 to 3,333 coins of gifts a
  year. Whether an operator reaches that is not known: the tool has no figure for a typical operator's
  tax or jobs.
- Whether a bound household can pay for its necessities on a quarter wage and plot sales (F14).
- What Plan 3's quarterly exit rule reads; M4 assumes it can be given a 52-week window.

## 11. On hold

- Land quality, reclamation and sluices, a lord's and a king's granary policy, a lord's policy for a fief
  except what DEC-158 built: the step of the toll, tax relief for all, paving and a farm.
- Building storage. Edicts of requisition, price control and export ban.
- Specialty crops and fibre in `harvest.csv`. Grain in the household plot.
- The necessity elasticity 0.6.

## 12. Review

Reviewed 2026-12-15 by Antigravity (model `pro`) from this text alone: 17 findings (7 blockers, 7 majors,
3 minors). The Planner checked each against the text and the arithmetic and changed the spec for all of
them except the ones recorded as not known in section 10. Changed after review: C1, C3 to C5, G3, G4,
R4 to R7, F1 to F3, M3 to M5, M9, P2 to P5, sections 6, 8, 9 and 10. The reviewer could not assess the
referenced plans, decisions or data values, and nobody has reviewed the text since these changes.
