---
doc: SYS-MARKETS
title: Market demand and elasticity
status: draft
updated: 2026-10-27
related: [SYS-PRODUCTION, SYS-BANKING, DEC-045]
---

# Market demand and elasticity

## Purpose
Prices should react the way people buy: bread sells in a crisis, silk does not.

## Rules
- [Draft] With `world.prehistory_weeks > 0`, `world.history` draws 2-4 seeded events per continent in nonadjacent city-and-village regions (no direct route, including an intercontinental sea link, joins two event regions), capped at the number of nonadjacent regions available and logs successful applications with their calendar turn. `history_events.csv` sets crop production yield to 40% for 26 weeks; a worked-out ore/salt facility uses the permanent closing path (requests refunded, existing input-store rules retained); one directed road halves per-unit cost and travel weeks (floor, at least one week), rebuilding road distances; a boom pays for 2-3 facilities of one trade from an NPC group's money through investment's placement path. Road changes and the chronicle survive saves. With prehistory off, no history component is registered and existing fixtures stay unchanged.
- [Draft] With `world.sized_start=1`, facilities hold `start.facility_cash_weeks` (14; DEC-139) of level-scaled upkeep plus recipe inputs and aids at the nearest market's anchor (catalogue anchor if absent); each region holds `start.stock_weeks` (2) of computed supply, split equally over its carried cells/grades with the remainder in the first cell in node/good order. Stock belongs to traders, is not consigned, and moves no coins. Seated noble houses hold `start.noble_purse_weeks` (52) of expected household income-tax receipts under the existing royal/city/village shares. Facility cash and noble purses are held out before the ledger splits the remaining coin supply; the switch off preserves the previous start. The quarterly forecast plans each maker at the cell it sells to (the production output cell); year-3 raw price gaps pass 92/95/90 of 140 after bulk trade (per-unit carriage falls with vehicle capacity; the node cap counts processors only) and stay open (DEC-139).
- [Confirmed] Necessities follow a constant-elasticity curve: each quintile buys in proportion to (price / anchor) to the power of minus its elasticity, nothing from five times the anchor (DEC-126). Luxuries keep the straight line. The top quintile pays for the lower quintiles' necessities up to a share of its holdings, buys more luxuries the more it holds, and luxury purchases pay a tax to the state (DEC-127).
- [Confirmed] Ordinary market goods are necessities or luxuries, with different price elasticity (DEC-045).
- [Confirmed] Market demand includes weights that follow from that class (DEC-045).
- [Confirmed] Each good is classed individually; higher grades lean toward luxury (DEC-048). A semi-necessity such as ale is closer to a luxury from mid grade up (DEC-091).
- [Confirmed] Demand weights follow node size, local wealth (money totals) and population (DEC-048).
- [Confirmed] A price rise lowers quantity demanded, more strongly for luxuries (DEC-048).
- [Confirmed] Household income follows a Pareto split: the top 20% move 80% of market money (DEC-049).
- [Confirmed] A basic price index (Big Mac style) will be added later and affects household purchasing
  power (DEC-049); its basket is deferred (Q-030).
- [Confirmed] Every node has five income quintiles; the Pareto split sets their shares (DEC-049, DEC-050).
- [Confirmed] Population starts from a default per node size, adjustable per node in map data (DEC-050).
- [Confirmed] Luxuries are bought in proportion to income, with no class split (DEC-050).
- [Confirmed] Population and income change yearly with economic conditions (DEC-050).
- [Confirmed] Households hold cash per node and pay for their consumption, split by the quintile shares;
  demand follows their budget (DEC-061).
- [Confirmed] Markets pay sellers only from traders' floats; when a float runs short, payouts are capped
  (DEC-061).
- [Confirmed] At the start, household cash makes each continent's money total equal its starting coin
  supply (DEC-061). Built in P13a and P13b.
- [Draft] Default population per level, quintile shares and yearly change rates start as placeholder
  config values.
- [Confirmed] A necessity counts toward population change if its market offered it (supply or stock) in the
  last 52 weeks (`households.need_memory_weeks`, [Draft] value): a good that stops arriving is a famine,
  one never sold there is not (DEC-067).
- [Confirmed] Continents, nations and regions hold no market; their people buy at their core towns (DEC-104, which replaces DEC-068).
- [Draft] P13d: income per head starts at 0.3 / 0.3 / 0.3 / 0.5 / 2.0 coins a week per continent /
  nation / region / city / village (`households.<level>.income_permille`; was 4 / 4 / 3 / 3 / 2 coins as
  `households.<level>.income`), near what households measurably earn in the sample world, so luxury
  demand starts where measured income keeps it.
- [Draft] Elasticity values per class start as placeholder config values.
- [Draft] Claude's proposals, built in P10:
  - `goods.csv` marks each base good `necessity` (default) or `luxury`. A necessity's grades are bought
    like a luxury by a share: Low 0%, Mid 0%, High 50%, Best 100% (`demand.<grade>.luxury_share_permille`).
  - Demand curve, linear around the anchor price (the price the market is pulled toward): quantity =
    1 - elasticity x (price / anchor - 1), never below 0 and at most twice the anchor quantity when cheap
    (`demand.max_cheap_permille`). It reaches nothing at the choke price, so a good nobody supplies stops
    rising there instead of running away.
  - Elasticity: necessities 0.6 on average, from staple food studies (DEC-112), luxuries 1.5 (`demand.necessity_elasticity_permille`,
    `demand.luxury_elasticity_permille`).
  - Quintile income shares, poorest first: 2 / 3 / 5 / 10 / 80% (`households.q1..q5.income_share_permille`).
    For necessities each quintile reacts on its own, its elasticity scaled by the square root of the
    average share (20%) over its own, then against the mean of the five, so the poor give up necessities first
    (Q1 about x1.6, Q5 about x0.26) while demand as a whole moves by the stated elasticity. Demand is the average over the quintiles. Luxuries have a single curve and scale with total income.
  - A market's demand at the anchor is the old base demand times its level weight, times population over
    the level's default for the necessity part, and total income over the default for the luxury part.
  - Population starts at 20,000 / 10,000 / 4,000 / 2,000 / 500 per continent / nation / region / city /
    village node, or the map's `population`; income per head at 4 / 4 / 3 / 3 / 2 coins a week
    (`households.<level>.population`, `households.<level>.income`).
  - Yearly, after the statistics: population changes by 0.5% plus 5% of how far the year's necessity
    demand stood above or below the need at anchor prices, within +-3% (`households.base_growth_permille`,
    `growth_response_permille`, `max_change_permille`).
  - Income per head (P13c, replacing the P10 rule that followed the nation's real money growth within
    +-5%): every node's income per head moves half the way to what its households measurably received over
    the year per head and week (cash at the year's end, less cash at its start, plus what they spent),
    by at most 50% of the larger of the two (`households.income_response_permille`,
    `income_max_change_permille`, 500 and 500; the cap was 50 before). Income is never below zero.
  - In the sample world over ten years, prices now stay within about 6 to 14 times their base price
    (the price index reaches 1.8); before P10 some reached the integer limit within three years.
- [Draft] Claude's proposals, built in P13b (households pay):
  - A household budget: each week a node's households spend at most their cash over 13 weeks
    (`households.budget_weeks`). Their wished consumption is scaled by one share so that last week's
    wished purchases the markets could have delivered (supply and stock left after other demand) fit
    the budget; goods nobody sells do not count against it. The share is the same for every good and
    quintile, and scales the necessity units met that drive population change.
  - Households pay a market's price for the units it actually delivers to them, when it reprices: every
    other unit of demand is a purchase already taken from the stock, so they get what supply and stock
    leave. They never pay more than they hold. The payment goes to the traders' float of their nation.
  - Payout caps: facilities, merchants, the player and the bank sell only as many units as the float where
    they stand can pay for. NPC facilities keep no stock, so their unsold output is lost, like a player
    warehouse's unsold overflow; merchants and the player keep theirs.
  - Aggregate merchant flows between nations: the destination's traders pay the origin's for the units at
    the origin price, and move no more than their float pays for.
  - Wages go to the households of a node: facility, merchant and road upkeep, trip fees, passage and
    guards, road building and ships.

## Unity implementation notes
- `HouseholdState` (persistent, economy module): population and income per head per node, and the year's
  necessity units wanted and met. `HouseholdDemand.Weekly` turns a cell's base demand into household
  consumption at its price.
- `economy.consumption` is gone. Markets that reprice every turn (cities and villages by default, about
  three quarters of the cells) consume inside `PriceUpdateJob`; slower markets get a per-turn
  `ConsumptionJob` pass from `PricingSystem`, so a short demand event still reaches them. Pricing takes
  about 9 ms of an 18 ms full-scale turn (consumption and pricing took 5.4 ms before), mostly one more
  division per cell.
- `HouseholdCash` (persistent, economy module, P13b) holds each node's cash, what it paid this turn, last
  week's deliverable wish and each cell's household units awaiting payment. `PricingSystem` computes the
  budget shares; the jobs scale consumption and settle payments per market (each market writes only its
  own node, so the parallel job is safe); markets that reprice every turn settle the same turn without
  the pending array. `HouseholdSpendingSystem` (agents module, Markets phase, Late + 1) hands the turn's
  payments to the floats. At full scale pricing takes about 11.3 to 12.0 ms (8.7 before; about 1 ms is
  the budget and payment bookkeeping) while merchants fall from 7.4 to about 4.8 ms, since capped floats
  stop sales; a turn takes 18.4 to 19.3 ms (18.0 before).
- `HouseholdGrowthSystem` (agents module, Finance phase after the statistics) applies the yearly change
  and starts the next year's income measure (`HouseholdCash` version 2 adds the year's spending and the
  cash at its start; a P13b save starts its year at the saved cash). The view exposes population and
  income per head.
- Burst jobs must use `Fx.OneRaw`, not `Fx.One`, inside helpers they call: the static field failed with a
  null reference in Burst.

## Open questions
- Q-036 (resolved by DEC-062, built in P13d): the price index follows the published money total.
Q-030 (deferred)

## Labor market and income tax
See SYS-STATE-ECONOMY (DEC-070, DEC-071). Measured income per head is after the income tax.

## Population and necessity supply
- [Confirmed] Population growth follows the necessities actually there to buy: what households could afford, capped by
  what the market holds (DEC-072), scaled on Victorian Europe (DEC-074).
- [Draft] 1% a year at full supply (`households.base_growth_permille`), falling 2% per full shortfall (`households.growth_response_permille`) (DEC-112, DEC-118), at most 1.3% (England and
  Wales 1851-1901, checked) and at least -4% (Ireland's famine, from memory, not checked).
- [Confirmed] Continental goods are never necessities; they may be far dearer where they are scarce (DEC-103).
- [Draft] Town requests (economy-flow spec 6.2): a town (any market of the node's households) whose offer of a necessity (stock, supply and what its households grew at home) stayed under `request.town_short_permille` of what its households wish to buy at the current price for `request.town_short_weeks` weeks in a row posts a request on the board for four times the week's shortfall (once for treasure, which fills no shelf), one request per town and good, in the lowest grade its market carries that a recipe makes (the lowest carried where no recipe makes one of them; [Lead 12-30]). A necessity is a good of class necessity (not semi, not luxury) with households' base demand above zero. The reward starts at the market price plus `request.start_premium_permille` and rises `request.weekly_rise_permille` a week while unfilled, up to the good's anchor price (base price times the continent's price index, lowered for a specialty) times `request.town_cap_permille`/1000 (never below the start reward). The escrow comes from the purse of the noble house seated at the node (a city's holder, a village's noble), else from the nearest lord up the chain whose purse holds coins, and the request remembers which house paid so a refund goes back there. A house with no money posts nothing and nothing is borrowed (a smaller quantity if the purse covers no more). Goods delivered to a town go into its market's stock; treasure joins what its households keep. Merchants and the player deliver in the later steps of the plan.
- [Draft] Home surplus on consignment (economy-flow spec 12.2, DEC-117): households' uneaten home-grown goods enter their market's supply as a consigned share owned by the node's households; the float pays nothing on arrival. Whenever units leave a cell (the pricing step's `min(demand, supply + stock)` and contract deliveries), consigned units go first: buyers pay as before, and the float then pays the node's households the trader offer (price less `markets.trader_spread_permille`) for them, as far as it holds (the rest stays owed), so it keeps the spread. Spoilage, where it applies, takes consigned and traders' units in proportion (the consigned share loses `floor(lost * consigned / pool)`). Saved per cell (`economy.markets` version 3; older saves read with 0 consigned).
- [Confirmed, user 2026-12-27] Order of sale on a shelf: household surplus first, then by arrival, counted by quarter. Inside one quarter an owner's deliveries to a shelf sell together, in the place of the first one; between quarters the order of arrival stays. The week's deliveries join at the end of the week. Lots of another currency or kind of cost stay apart, and so does a lot that is reserved, pledged, in custody, tagged by a receipt or part of an estate. Lots of different intake prices join at the mean of their intake prices, weighted by units and rounded to the nearest coin (user, 2026-12-28); a lot without an intake price joins only lots without one. Facilities offer the rest of a lot again after each load that was sold away from home or took a row; a load that finds neither ends the offers of that lot for the pass.

## Asset markets (DEC-131)
- [Confirmed] A stock exchange per nation and a property market per node: shares and land trade at their fundamental
  value times the market's premium, which households' margin credit, new idle money and the last quarter's change
  move, and which is pulled back toward one.
- [Confirmed, user 2026-12-20] As built: one stock market per continent in place of the exchange per nation and the
  continental exchange for ventures below (DEC-152). Property markets stay one per node.
- Shares of a joint-stock company trade on its continent. Its home nation records the holdings (NC22). The quote is the company’s net worth per share times the continental premium, subject to the minimum share price. At a bank branch, a player’s buy order draws first from the issuing nation’s households, then from its funds. The shares cease trading when the company stops. For fund valuation and player collateral they then count at net worth per share, bounded below by zero. The shares cannot be sold short.
- [Confirmed, user 2026-12-23 and 2026-12-28] Target, not built: one pan-continental stock market that lists every
  share, and beside it stock markets that each cover only their own continent. Until then the continent's market stands
  in for it and the banks assist with the share business. Its premium and NPC access are open (DEC-152).
- [Confirmed] Each quarter a market publishes its price over the fundamental, leverage, credit growth and its bank's
  cover; it heats and bursts on published lines, never by chance.
- [Confirmed] Trading ventures at ports with a route across the sea buy a far port's good and sell it at home, and pay
  their profit by share; their shares trade on a continental exchange per continent, the third kind of asset market
  (DEC-132).
- [Confirmed] The player sells short on an exchange whose licence they hold (a year of trading there and a deposit at
  its bank), with a margin in the deposit that a rising price calls (DEC-133).
- [Confirmed] Land under houses earns rent, part of a plot's value; groups list their shares on a dear exchange and
  buy them back on a cheap one (DEC-134).
- [Draft] Spoilage (DEC-154): every week each shelf loses `spoil_permille` of a good's stock, in whole units with the rest drawn by chance, from all owners in proportion.
- [Draft] Fresh first (DEC-155): greens, meat and fish are food groups. A group's need is met from home produce, then bought fresh while fresh is no dearer than preserved food (each against its anchor), and preserved from a premium of `households.fresh_premium_permille` on; between the two the share moves in a straight line.
- [Draft] Kept stock (DEC-156): a market offers its grain, with the harvest still due, spread over the weeks to the next harvest, so a harvest does not crash the price.
- [Draft] Consigned surplus is capped by sales (economy-flow spec 12.2): a cell's consigned stock may not exceed `request.store_weeks` weeks of the buyers' demand at its last price step (`MarketStore.weekly_demand`, the step's demand divided by the turns it covered, saved per cell; `economy.markets` version 4, older saves read 0 and consign nothing until the cell steps). Home surplus beyond the cap is eaten or spoiled at home: no goods are made and no coins move.
- [Draft] Households buy up the chain (economy-flow spec 13.1): when a household's own cell for a good cannot deliver the units its households wish (after the home-grown food they eat), the rest is bought from the markets above the node that are within road reach, nearest first (the same reach a facility's inputs use), each as far as it holds. The households pay that market's price, as far as they hold coins, into the traders' float of the market that sold; the units' demand is booked on the selling market and not on the own cell, so the price signal, the consignment sale and the weekly demand are the seller's. The wish a node can have delivered (which sets its budget) and the necessities it met count the units those markets offer. The luxury tax and the node's own float see only what the own cells sold. The purchases settle in the turn they are paid: every due market first consumes and serves its own households, then the shortfalls are bought up the chain (as many units as the households can pay for at the seller's price), and only then every market's price is stepped, so the units leave the seller's stock and its demand and price signal are stepped that turn. Nothing is saved: the hand-over to the floats happens in the turn of the purchase, and each continent's coins stay constant.
