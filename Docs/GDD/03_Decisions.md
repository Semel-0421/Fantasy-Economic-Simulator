---
doc: DECISIONS
title: Decision log and open questions
status: draft
updated: 2026-10-27
related: [SYS-MARKETS, SYS-MERCHANTS, SYS-PRODUCTION, SYS-INVENTORY, SYS-TRAVEL-COSTS, SYS-LICENSES, SYS-ROUTE-HAZARDS, SYS-BANKING, SYS-PLAYER-START, SYS-INFRASTRUCTURE, SYS-INTEREST-GROUPS, ROADMAP]
---

# Decision log and open questions

## Open questions

### Q-042 [resolved] Cross-continent trade by NPC merchants
- Registered: 2026-10-27 (Claude added, from the design review)
- Context: merchant groups hold one continent's coin and never cross continents; only the player trades
  between them.
- Options: A) large groups trade directly, exchanging coins  B) aggregate flows only  C) the player only
- Claude's recommendation: B at 25% of the normal flow share
- Impact: SYS-MERCHANTS, SYS-BANKING
- Resolved: DEC-066

### Q-041 [resolved] Growth of the NPC economy
- Registered: 2026-10-27 (Claude added, from the design review)
- Context: the 8,500 starting facilities are never built, upgraded or closed; group cash only lobbies.
- Options: A) groups invest  B) upgrades only  C) demand-driven spawning · who invests in what · closing
  unprofitable facilities
- Claude's recommendation: A; companies anything, state enterprises roads and strategic goods, private
  enterprises local facilities, guilds none; close after two losing years
- Impact: SYS-INTEREST-GROUPS, SYS-PRODUCTION, SYS-INFRASTRUCTURE
- Resolved: DEC-065

### Q-040 [resolved] Automation as the business grows
- Registered: 2026-10-27 (Claude added, from the design review)
- Context: player facility output always goes to the warehouse and must be hauled by the player; there is
  no way to hire merchant groups.
- Options: managers, hired merchant groups, regional agencies, contracts · a company treasury or cash
  per asset · arbitrage or standing orders · wages
- Claude's recommendation: managers and hired groups, agencies later; a company treasury; both modes,
  arbitrage first; wages a share of upkeep
- Impact: SYS-AUTOMATION, SYS-PRODUCTION, SYS-MERCHANTS
- Resolved: DEC-064

### Q-039 [resolved] The game's goal, progression and failure
- Registered: 2026-10-27 (Claude added, from the design review)
- Context: nothing ends the game, measures progress or defines losing.
- Options: A) sandbox with ranks  B) scenarios  C) dynasty · F1) ruin and restart  F2) game over  F3) no
  failure · rank measures
- Claude's recommendation: A, F1, reach and influence first
- Impact: OVERVIEW, SYS-PROGRESSION
- Resolved: DEC-063

### Q-038 [resolved] How the money loop closes
- Registered: 2026-10-27 (Claude added, from the design review)
- Context: money enters when markets pay any seller and through auctions nobody pays for; fees, tolls,
  upkeep, licenses and purchases vanish. Measured in the sample world: money totals x6.3 in six years
  against x1.46 coin supply (PROPOSALS_2026-10-27, removed 2026-11-09; see git history, item 1).
- Options: A) full circular flow with household cash and trader floats  B) route sinks and cap payouts
  C) keep the loop open, index from totals  D) A's ledger with one purse per nation
- Claude's recommendation: A, built through D first
- Impact: SYS-MARKETS, SYS-BANKING, SYS-PRODUCTION, SYS-TRAVEL-COSTS, SYS-MERCHANTS, SYS-INTEREST-GROUPS
- Resolved: DEC-061

### Q-037 [resolved] Status-quo bias in the policy review, and who opposes minting
- Registered: 2026-10-27 (Claude added)
- Context: with a fixed move threshold, P12b's sample world pushed every policy one way each year to its
  limit within five years; minting could only rise, since only state enterprises take a side on it
  (DEC-059).
- Options: A) the threshold rises with every step a policy stands from its start  B) A, plus a step back
  toward the start when pressure falls short  C) no bias · strength per step +50% / +100% / +200% ·
  minting: the same bias only, or other groups opposing minting once prices rise
- Claude's recommendation: A at +100%, minting under the same bias only
- Impact: SYS-INTEREST-GROUPS
- Resolved: DEC-060

### Q-036 [resolved] When measured money totals drive the price index
- Registered: 2026-10-27 (Claude added)
- Context: DEC-042 makes the continent total drive inflation. P9b measured the totals growing about
  twentyfold every half year because unmet demand drove prices without bound. P10's demand curve stopped
  that: prices now stay bounded. But markets still pay every seller at the current price, whatever
  households can afford, so facility cash and the totals still grow by roughly the starting total each
  year in the sample world (the coin supply grows under 10% a year). Fed into the price index, that growth would
  read as heavy inflation. The index stays on the minted coin supply.
- Options: A) keep the coin supply as the index's money measure; totals are published only  B) switch the
  index to the published continent total once household spending is limited by income (wages from
  facility upkeep paid to households, purchases capped by their budget)  C) a mix of both
- Claude's recommendation: B, after a phase that closes the money loop between households and markets
- Impact: SYS-BANKING, SYS-MARKETS
- Resolved: DEC-062

### Q-035 [resolved] What each kind of interest group wants
- Registered: 2026-10-27 (Claude added)
- Context: groups push policy each year (DEC-058), but nothing says which way each kind pushes.
- Open: per kind (company, guild, state enterprise, private enterprise) and per policy (tolls and
  surcharges, licensed goods and license prices, minting rate), whether it pushes up or down, or decides
  case by case from its own trade
- Claude's recommendation: guilds push for protection (higher tolls and surcharges, more licensed goods,
  dearer licenses); companies for open trade (the opposite); state enterprises for more minting; private
  enterprises follow their own trade (protection where they produce, open trade where they buy)
- Impact: SYS-INTEREST-GROUPS
- Resolved: DEC-059

### Q-034 [resolved] How interest groups influence policy
- Registered: 2026-10-27 (Claude added)
- Context: groups are political forces too (DEC-055), but nothing says what they can change or how.
- Open: which policies move (tariff and surcharge rates, which goods need licenses, license prices, road
  building, minting) · where influence comes from (assets, cash spent on lobbying, guild membership) · how
  a nation decides (strongest group wins, weighted vote, yearly review) · whether the player can lobby
- Impact: SYS-INTEREST-GROUPS, SYS-TRAVEL-COSTS, SYS-LICENSES
- Resolved: DEC-058

### Q-033 [resolved] How the player relates to interest groups
- Registered: 2026-10-27
- Context: asked in the interest group form without a recommendation; the user accepted only the
  recommended answers, so this stays open.
- Options (several can apply): A) found a company (the existing command becomes the player's company)
  B) join guilds for a fee, for their benefits  C) buy and sell company shares  D) bid when state
  enterprises are privatized
- Claude's recommendation: A and B first; C and D later
- Impact: SYS-INTEREST-GROUPS
- Resolved: DEC-056, DEC-057

### Q-032 [resolved] When a facility counts as out of cash, and what happens to its warehouse
- Registered: 2026-10-27 (Claude added)
- Context: P4 needs a trigger for bankruptcy (DEC-028, DEC-035). Facilities have no running costs yet, so
  cash never goes below zero; it only falls short of the inputs' price.
- Open: bankrupt after N consecutive weeks unable to pay for inputs that are in stock (built as a [Draft]
  with N = 4, `facility.bankrupt_weeks`), at once, or only with upkeep costs (wages) that can push cash
  below zero · whether goods in the warehouse of a lost player facility are lost with it (built as a
  [Draft]), moved to the player, or sold
- Impact: SYS-PRODUCTION, SYS-INVENTORY
- Resolved: DEC-051, DEC-052

### Q-031 [resolved] How households are modelled
- Registered: 2026-10-27 (Claude added)
- Context: household income follows a Pareto split, the top 20% moving 80% of money (DEC-049), and demand
  weights use population and local wealth (DEC-048). Nodes have no population or households yet.
- Open: households as two income classes per node (top 20% / bottom 80%) or finer brackets · where
  population comes from (map data, derived from node level) · whether luxuries are bought mostly by the
  top class
- Impact: SYS-MARKETS, map_nodes.csv
- Resolved: DEC-050

### Q-030 [open] Contents of the basic price index basket (deferred)
- Registered: 2026-10-27
- Context: a Big Mac-style basic price index fitting the setting is to be added later (DEC-049).
- Open: which goods and quantities form the basket · whether it is per nation or per continent
- Impact: SYS-MARKETS, SYS-BANKING

### Q-029 [resolved] Necessity and luxury elasticity, and demand weights
- Registered: 2026-10-27 (Claude added)
- Context: goods are classed as necessities or luxuries with different price elasticity, and market demand
  carries matching weights (DEC-045).
- Open: how goods are classed (per category or per good; are higher grades luxuries) · what the demand
  weight depends on (node level, population, local wealth or income) · whether elasticity changes demand
  quantity, price response, or both
- Impact: SYS-MARKETS, goods.csv
- Resolved: DEC-048

### Q-028 [resolved] When a randomly triggered financial event ends
- Registered: 2026-10-27 (Claude added)
- Context: events trigger at random but last "until conditions recover, at least one quarter" (DEC-044);
  with a random trigger there is no triggering condition to recover from.
- Options: A) until the bank's reserve ratio returns above a config threshold  B) a random duration with
  a one-quarter minimum  C) until quarterly defaults fall below a threshold
- Impact: SYS-BANKING
- Resolved: DEC-047

### Q-027 [resolved] Financial event triggers and effects
- Registered: 2026-10-27 (Claude added)
- Context: money totals can trigger financial events such as bank runs and credit crunches (DEC-042).
- Open: what triggers each event (reserve ratio, defaults, price index jumps) · its effects (withdrawal
  limits, frozen lending, rate spikes) · duration
- Impact: SYS-BANKING
- Resolved: DEC-044

### Q-026 [resolved] Do banks lend only from a finite reserve
- Registered: 2026-10-27
- Options: A) only from the bank's reserve, so a nation can run out of credit  B) unlimited
- Note: left unselected in the money totals form and again in the follow-up form.
- Impact: SYS-BANKING
- Resolved: DEC-046

### Q-025 [resolved] What the national and continental money totals count, and what they drive
- Registered: 2026-10-27 (Claude added)
- Context: banks belong to a nation or a continent, and money is aggregated per nation and per continent
  (DEC-041).
- Open: what a total includes (cash held by everyone, bank deposits, bank reserves, money in transit) ·
  whether banks lend from a finite reserve, so a nation can run short of credit · whether the totals feed
  anything (interest rates, the price index, events) or are statistics only
- Impact: SYS-BANKING
- Resolved: DEC-042

### Q-024 [resolved] What happens to a seized facility
- Registered: 2026-10-27 (Claude added)
- Context: after the grace period the bank seizes collateral facilities (DEC-037).
- Options: A) the bank sells it to a new NPC operator at once  B) it is auctioned, and the player may
  bid  C) the bank holds it and the former owner can buy it back
- Also open: whether the sale proceeds beyond the debt go back to the borrower.
- Impact: SYS-BANKING, SYS-PRODUCTION
- Resolved: DEC-039

### Q-023 [resolved] Collateral for borrowers without facilities
- Registered: 2026-10-27 (Claude added)
- Context: NPC merchant groups may borrow (DEC-037), but the loan limit is based on collateral facilities,
  which merchant groups and a starting peddler do not own.
- Options: A) no facility, no loan  B) cargo, ships and deposits also count as collateral
  C) a small unsecured limit from config
- Impact: SYS-BANKING, SYS-MERCHANTS
- Resolved: DEC-038

### Q-022 [resolved] Loan terms and default
- Registered: 2026-10-27 (Claude added)
- Context: banks lend, and unpaid debt brings penalties such as facility seizure (DEC-033).
- Open: who can borrow (player only, or NPC merchants and facilities too) · loan limit and collateral ·
  interest rate and term · default process (grace period, what is seized first, other penalties)
- Impact: SYS-BANKING, SYS-PRODUCTION
- Resolved: DEC-037

### Q-021 [resolved] Deposits, international bank location and exchange fee
- Registered: 2026-10-27 (Claude added)
- Context: national bank branches are linked within a nation; each continent has one international bank
  where coins are exchanged (DEC-032).
- Open: whether deposits earn interest · whether purchases can be paid from deposits or only from cash ·
  which node hosts each international bank (the continent node or a designated city) · whether exchange
  charges a fee (DEC-019 had one in config before it was superseded)
- Impact: SYS-BANKING, SYS-TRAVEL-COSTS
- Resolved: DEC-036

### Q-020 [resolved] A player-owned facility running out of cash
- Registered: 2026-10-27 (Claude added)
- Context: bankrupt facilities get a new operator (DEC-028); for a player-owned facility that means losing it.
- Options: A) same rule, the player loses the facility  B) it draws from the player's cash or bank first
  C) it idles until the player funds it
- Impact: SYS-PRODUCTION, SYS-BANKING
- Resolved: DEC-035

### Q-019 [resolved] Ships for sea and river routes
- Registered: 2026-10-27 (Claude added)
- Context: sea and river routes need a ship (DEC-025).
- Open: how the player gets one (buy, rent, pay for passage) · its capacity versus the cart · whether NPC
  merchants need one
- Impact: SYS-ROUTE-HAZARDS, SYS-INVENTORY, SYS-MERCHANTS
- Resolved: DEC-034

### Q-018 [resolved] Player facility output when its warehouse is full
- Registered: 2026-10-27 (Claude added)
- Context: player-owned output always goes to the site's warehouse (DEC-005), and capacity is limited
  (DEC-009).
- Options: A) the facility stops producing  B) the overflow is sold at the market  C) the overflow is lost
- Impact: SYS-PRODUCTION, SYS-INVENTORY
- Resolved: DEC-029

### Q-017 [resolved] Rate between the gold-weight unit and each continent's coin
- Registered: 2026-10-27 (Claude added)
- Context: the player's purse is held in a gold-weight unit (DEC-019); every trade converts it to and
  from the local coin.
- Options: A) fixed mint ratio (`currency.coins_per_gold`)  B) market rate that follows the continent's
  price index, so inflation makes a continent's coin worth less gold
- Impact: SYS-TRAVEL-COSTS, SYS-INVENTORY
- Resolved: DEC-030

### Q-016 [resolved] Facility cash flow and running out of cash
- Registered: 2026-10-27 (Claude added)
- Context: every facility holds cash (DEC-018) and must buy inputs (DEC-004).
- Open: starting cash · how NPC facilities earn (output sold at the market's current price?) · at zero
  cash: A) idle until it can buy again  B) bankrupt and replaced, like merchants (DEC-011)
- Impact: SYS-PRODUCTION
- Resolved: DEC-028

### Q-015 [resolved] Price used to value cargo for tariffs
- Registered: 2026-10-27 (Claude added)
- Context: tariffs are a share of goods value, charged on entering every node (DEC-014); the node may not
  trade the good.
- Options: A) the entered node's market price, falling back to the nearest ancestor market that trades it
  B) the good's base price (stable, ignores local scarcity)
- Impact: SYS-TRAVEL-COSTS
- Resolved: DEC-027

### Q-014 [resolved] Random encounter rules
- Registered: 2026-10-27 (Claude added)
- Open: when it is rolled (per trip or per travel turn) · what sets the danger (route terrain, region,
  lawlessness) · loss size (share of cash, share of cargo) · countermeasures (guards, escorts, safer
  routes) · whether NPC merchants face it too
- Impact: SYS-ROUTE-HAZARDS, SYS-MERCHANTS
- Resolved: DEC-026

### Q-013 [resolved] What hard terrain does to a route
- Registered: 2026-10-27 (Claude added)
- Open: how a route's terrain is recorded (sea, river, mountain...) · its effect: longer travel, higher
  cost, lower carrying capacity, a required vehicle (ship, pack animals), or impassable without one
- Impact: SYS-ROUTE-HAZARDS, SYS-TRAVEL-COSTS, map_routes.csv
- Resolved: DEC-025

### Q-012 [resolved] License rules
- Registered: 2026-10-27 (Claude added)
- Open: which goods need a license (by category, good or grade) · who issues it and where it is valid
  (node, nation, continent) · how it is obtained (price, duration) · whether it gates buying, selling or
  both · whether NPC merchants need one
- Impact: SYS-LICENSES, SYS-MERCHANTS
- Resolved: DEC-024

### Q-011 [resolved] Buying from an empty or short market stock
- Registered: 2026-10-27 (Claude added)
- Options: A) fill partially up to stock  B) reject the whole order
- Impact: SYS-INVENTORY, SYS-PRODUCTION, SYS-MERCHANTS
- Resolved: DEC-020

### Q-010 [resolved] Currency the player's cash is held in
- Registered: 2026-10-27 (Claude added)
- Open: which coin the single purse is held in and whether conversion charges a money-changer fee.
- Impact: SYS-TRAVEL-COSTS, SYS-INVENTORY
- Resolved: DEC-019

### Q-009 [resolved] Who pays for facility inputs
- Registered: 2026-10-27 (Claude added)
- Options: A) NPC facilities hold no cash  B) every facility keeps cash and earns from its output sales
- Impact: SYS-PRODUCTION
- Resolved: DEC-018

### Q-008 [resolved] Unit of the route base fee
- Registered: 2026-10-27 (Claude added)
- Options: A) once per trip  B) per travel turn
- Impact: SYS-TRAVEL-COSTS
- Resolved: DEC-017

### Q-007 [resolved] How node location is described, and what a specialty gives
- Registered: 2026-10-27 (Claude added)
- Options: A) terrain/feature tags per node  B) explicit specialty goods per node; effects: production
  bonus · always carried · higher grade · lower local price
- Impact: SYS-PRODUCTION, map data
- Resolved: DEC-016

### Q-006 [resolved] Do NPC merchants pay tariffs and travel costs
- Registered: 2026-10-27 (Claude added)
- Options: A) yes, same rules as the player  B) no
- Impact: SYS-MERCHANTS, SYS-TRAVEL-COSTS
- Resolved: DEC-015

### Q-005 [resolved] Tariff basis and shape
- Registered: 2026-10-27 (Claude added)
- Options: basis A) share of value B) coins per unit; shape A) one rate per node B) per node and category
- Impact: SYS-TRAVEL-COSTS
- Resolved: DEC-014

### Q-004 [resolved] Where tariffs are charged
- Registered: 2026-10-27 (Claude added)
- Options: A) on entering any node along the route  B) when selling into a node's market  C) only at
  jurisdiction borders
- Impact: SYS-TRAVEL-COSTS, SYS-MERCHANTS
- Resolved: DEC-014

### Q-003 [resolved] Capacity values
- Registered: 2026-10-27 (Claude added)
- Needed: cart max size and weight · merchant group capacity per level · warehouse capacity
- Impact: SYS-INVENTORY, SYS-MERCHANTS
- Resolved: DEC-013

### Q-002 [resolved] Granularity of weight and size
- Registered: 2026-10-27 (Claude added)
- Options: A) per base good  B) per grade item
- Impact: SYS-INVENTORY, goods.csv
- Resolved: DEC-012

### Q-001 [resolved] What happens when a merchant's cash runs out
- Registered: 2026-10-27
- Options: A) bankrupt, then replaced by a new merchant group  B) unlimited cash
- Impact: SYS-MERCHANTS
- Resolved: DEC-011

### Q-043 What a core node does
- Resolved by DEC-104.

## Decision log

### DEC-148 A state in trouble lowers its coin: credibility, emergencies, debasement, hoards, recoinage
- Date: 2026-12-24 (the user's decisions of 2026-12-13, 12-22 and 12-23; Plan 4c, packages C1, C2, C3 and C4)
- Context: spec `Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md`, plan `Docs/superpowers/plans/2026-12-13-finance-4c-credibility.md`. It builds the third layer of DEC-144. Values are in `02_Data_Formats.md`; every one of them is [Draft] until the measurement of milestone M3.
- Decision:
  - Three figures a nation. Coin credibility follows the coin's record only, and a clean record adds up to a tenth over 1; fiscal credit follows debt, deficits and missed payments only; national credibility is the share of the money they could place that groups and the player's company keep in custody at the national bank. A coin is worth its metal and its issuer's clean record. Fiscal credit sets the spread on state bonds, and national credibility relieves it.
  - Emergencies: a war or a disaster may come at a new year. The state pays a weekly bill to its towns from the wallet's excess, the crown's grant, new bonds and at last the wallet under its target; what is left is dropped. It offers metal, then pieces of treasure, ahead of each bill, and buys no metal meanwhile.
  - Debasement: after deficit years, and deep in debt or unable to borrow, a state lowers its fineness by a step. It calls in its finer coins and pays them out as more pieces, which go to its wallet. There is no lobby and no command on it.
  - Each continent has a standard coin, a quality and a trust, fixed for a year. Exchange rates read trust.
  - Hoards: while quality is under 1, households put part of their idle money by, best coins first, before they save. The player may hoard at a trade bank, at the year's premium and a fee. A hoard is no money, earns nothing and secures no loan.
  - Recoinage: after sound years, with enough metal, a state strikes at the standard again and buys in its debased coins at its own cost, one for one, hoarded coins included. Nobody's wallet changes. A deficit year pauses it.
  - The papers print six new kinds of article, in the Gazette, each naming the nation. The `credibility` view carries the figures.
- Amends DEC-146: "never over the path" now holds for standard minting only. Reminting may take the supply over the path; the supply is the start supply, the standard coins minted and the extra pieces, and no nation of the continent mints standard coin until the path has grown past it.
- Amends DEC-145: groups may keep custody at the national bank, so national custody has many holders. DEC-030: rates use the price index divided by trust.
- [Draft] Every value: the keys `credibility.*`, `custody.*`, `emergency.*`, `hoard.*`, `recoin.*`, `coinage.debase_*`, `coinage.min_fineness_permille`, `coinage.deep_deficit_permille`, `coinage.remint_*` and `coinage.standard_*`.
- Not measured yet: how often emergencies, debasements and recoinages come, and what hoarding does to lending.
- Impact: [SYS-BANKING](systems/SYS_BANKING.md), 02_Data_Formats

### DEC-147 Mining rights, physical metal and treasure
- Date: 2026-12-21
- DEC-147 replaces numeric deposits and automatic extraction in the coinage design (DEC-146). Mines need national rights. The capital's annual price guides each metal's quota. The crown can buy output before storage or sale, then bid at the capital. Only purchased metal and melted pieces replenish starting bullion.
- Households, nobles and the crown keep treasure without wear. Unsold lots remain the seller's wealth. A mint can melt jewellery and plate. Smiths must cover the metal in their pieces even in a short batch.
- A mine's first right costs a part of its share of a year's quota, at the pre-emption price. [Confirmed, user 2026-12-27] A renewal costs the same part of what the mine dug in the last whole year; a mine that dug nothing renews for nothing, so a mine without a right comes back after an idle year.
- [Draft] Rights last 5 years and cost 10%. Pre-emption pays 80% of grade-adjusted par, market bids reach 95% and melting recovers 90%. See [data formats](02_Data_Formats.md) for all provisional settings and recipes.

### DEC-146 Annual coin ceiling and national mints
- Date: 2026-12-21
- The path starts at the seeded coin supply. Each year a continent with nations raises its target by the rounded-down product of the previous target and k. Nations share the gap to actual supply in proportion to available bullion value. Each strikes whole units within its share and keeps the proceeds in its wallet. Unused room remains in the gap for later years.
- [Draft] Annual k is 30‰. A fine unit of solith strikes 100 coins and argen 80. Starting bullion targets 1.5 years of an equal national share of the annual increment, half by value in each metal, rounded down. DEC-147 supplies physical metal after that, replacing abstract deposits.
- DEC-146 replaces the international bank distribution in DEC-042 and the minting provisions of DEC-058 and DEC-060. No lobby, policy or event changes k.

### DEC-149 One aid per recipe, aid kinds and the profit test
- Date: 2026-12-14 (built 2026-12-19)
- Decision: a recipe has at most one aid. A necessity's aid raises quality, every other aid raises volume. Seed and barrels are required inputs, and a farm keeps its own seed from the harvest before anything reaches the market. An NPC facility buys, bids for or requests an aid only when what it adds is worth more than it costs this week and the cash covers it; a player's facility buys whenever it can.
- Reason: spec `Docs/superpowers/specs/2026-12-14-aid-redesign-design.md`
- [Draft] `facility.aided_grade_up_permille` 200 (share of a necessity's output an aid moves one grade up) is a placeholder. Without its aid a volume recipe still makes 70% (DEC-081), a quality recipe makes all of its output at the plain grade.
- Impact: SYS-PRODUCTION, 02_Data_Formats

### DEC-150 Owner habits and state aid policy
- Date: 2026-12-14 (built 2026-12-22)
- Decision: every owner group has a habit toward aids, drawn once from the world seed: a calculating owner buys an aid when the profit test of DEC-149 passes, a customary one whenever it is in stock and the cash covers it, a frugal one never. State enterprises, guilds and the player are customary; a facility with no owner group is calculating. A nation may enact two aid policies per base good, each for a number of years: an aid mandate, under which every facility of the nation whose first output is that good buys as a customary owner does (no fine), and an aid subsidy, under which the state pays a share of the aid's cost from the week's product-subsidy room and the profit test sees the lower cost. In the yearly review, after the product subsidies, a nation puts one mandate a year on the necessity whose mid grade at its capital is dearest over its anchor past the trigger, and, with money above its reserve target and no product subsidy enacted that year, subsidises the aid of the necessity with the lowest aided share of last week's runs (every facility of the nation whose first output is that good and that ran counts, with or without an aid line). [Confirmed, user 2026-12-22] Both policies consider only a necessity that at least one facility of the nation that ran last week makes as first output with a recipe that has an aid line; the aided share is unchanged. Eligibility follows the recipes in use, so a later era's recipes widen it.
- Reason: spec `Docs/superpowers/specs/2026-12-14-aid-redesign-design.md`, stage 3
- [Draft] Placeholders: habit shares `aid.habit_calculating_permille` 500, `aid.habit_customary_permille` 300, `aid.habit_frugal_permille` 200; `aid.subsidy_share_permille` 500; `aid.policy_years` 3; `aid.mandate_price_permille` 1200 (the mandate trigger). Tuned from the formula checks' part B, not before.
- Impact: SYS-PRODUCTION, SYS-INTEREST-GROUPS, 02_Data_Formats

### DEC-151 A trip is a commitment: the toll is a travel pass, a trade trip never waits
- Date: 2026-12-19
- Decision: [Confirmed, user 2026-12-18 and 2026-12-19] Once the player sets off there is no turning back; a trip with goods in the cart goes straight to the end. Only a plain move with an empty cart may wait a week on the road. The toll is paid at departure, as a travel pass bought in advance, and is never refunded. Waiting costs nothing and rolls no second encounter (DEC-017, DEC-026).
- Alternatives: hold the toll at departure and pay it on entry (the V44 consultation's plan, replaced)
- Impact: [SYS-TRAVEL-COSTS](systems/SYS_TRAVEL_COSTS.md); details DEC-014
- Amended 2026-12-25 (tile design 7.4, approved by the user): from the tile map on, this decision (and "no turning back", D12) holds for planned movement; free movement stands outside it, so the player may stop on any tile and turn, and pays each toll on entry.

### DEC-152 One stock market per continent; asset credit is private
- Date: 2026-12-22 (the user's decisions of 2026-12-20 and 2026-12-22; built on `claude/stock-market`)
- Context: spec `Docs/superpowers/specs/2026-12-20-unified-stock-market-design.md`, plan `Docs/superpowers/plans/2026-12-21-unified-stock-market.md`. Values are in `02_Data_Formats.md`.
- Decision: [Confirmed, user 2026-12-20]
  - U1 Each continent has one stock market; the nations' stock exchanges and the continental venture exchange become it. U2 Facility, venture and private-bank shares of a continent are on it, priced as fundamental value times the market's one premium. U3 One premium, so one heating and one burst for the continent.
  - U4 The player trades the shares of the continent they stand on at any bank branch of it. U5 Shares of another continent trade only at a unified exchange; every nation has one (the branch at its capital), and the price is brought across through the international reserves.
  - U6 Private credit on assets stays (margin credit, loans against shares and land). The state lends nothing on assets and sets no terms for such credit; the margin figures are each bank's terms (K2). U7 Short selling stays, as the brake. U8 Overheating is allowed. U9 Credit creates no money: what is lent on an asset is coin that exists and that its lender puts at risk.
  - [Confirmed, user 2026-12-22] A half-national enterprise (the postal bank) is outside U6 and K3. Shares, funds, short selling and company bonds are the private capital market: the state may take part in it and is not its keeper.
  - Change A: the national bank lends to a company without counting shares or land as collateral; national and private loans share one credit limit. Change B: a forced buy-back of a short, and a dividend owed on one, is lent by the bank that holds the margin, from its own capital, up to its room. Change C (4a D4): the player's dealing account in a nation is a private bank's demand vault, one of its funds, or (for a company) the national bank; income paid to a fund is subscribed as units.
  - The funds sell short (S3): while their continent's market is heated a bank's public fund sells short facility shares of its nation up to `fund.short_permille` of its value, margined in its own coins at the opening and call shares, and buys back once the market cools. A fund gets no loan and no call weeks. The fund's value counts its open shorts at their buy-back cost.
  - The player's share income is taxed (DEC-107): gains on shares closed (sales, write-offs, short buy-backs) and dividends received, less dividends paid on shorts, are summed per nation through the year and taxed at the household rate at the year's income tax. Nothing reaches the state at the trade itself.
- Amended 2026-12-23, reaffirmed 2026-12-28: [Confirmed, user] **target design, not built.** There is one pan-continental stock market, on which every share is listed, and beside it several stock markets that each cover their own continent only. Everything above describes the engine as built: until the pan-continental market exists, the continent's market stands in for it and the banks assist with the share business.
  - Open, not decided: the premium of the pan-continental market; how NPCs reach it (today NPC households and funds buy only shares of their own continent, spec M5); how it relates to the unified exchanges of U5.
- Amendments: DEC-129 (trade at any branch of the continent, far shares at a unified exchange); DEC-131 (one stock market per continent, continental indicators; property markets unchanged); DEC-132 (no exchange of its own: ventures are on the continent's market); DEC-133 (licence per continent; the margin, the proceeds and the licence's deposit are at a private bank's demand vault, the licence fee goes to that bank and the weekly fee to the shares' lender; short selling needs no company; the funds sell short); DEC-134 (the groups read the continent's premium); DEC-130 unchanged; DEC-145 (L3 stays, read against K1; E2 is per continent market; 4a 5.1 custody credibility).
- Impact: [SYS-BANKING](systems/SYS_BANKING.md), 02_Data_Formats

### DEC-153 Harvests follow a calendar, with a forecast
- Date: 2026-12-23 (the user's decisions of 2026-12-15; built as stage 1 of the seasons plan)
- Context: spec `Docs/superpowers/specs/2026-12-15-seasons-manor-patronage-design.md`, 5.1 and 5.2; plan `Docs/superpowers/plans/2026-12-15-seasons-manor-patronage.md`, Tasks 1, 2, 3 and 7. Values are in `02_Data_Formats.md`.
- Decision: [Confirmed, user 2026-12-15] A node has a climate and a hemisphere, set in the map data. Farms work all year and yield only at harvest, and the harvest shifts a little by year. A forecast comes before it.
  - [Draft] `harvest.csv` names the seasonal goods (`grain`, `produce`). A place's fixed offset and the year's shift are drawn from the world seed. The yield of a harvest is 810 to 1210 permille; `drought` and `bumper_harvest` are no longer events but names for a poor and a rich harvest.
  - [Draft] What a farm makes goes to a standing crop, which is not stock: it cannot be sold, moved, seized or spoiled. At the start of the season the crop times the yield becomes the harvest, released over the weeks of the season; what finds no room stays due. A farm keeps 52 weeks of costs before it pays a dividend.
  - [Draft] The start puts every farm where its calendar has it: a crop in the field, a harvest in progress, grain on the shelves to the next harvest.
- Planner's decisions: a change of use is neither offered nor allowed while a crop stands. The opening crop has a known cost of 0, so it deducts nothing from company tax. A release that only fills the seed store is not counted as output on the market.
- Departures: a crop's cost is the common inventory cost, not a type of its own; a release takes its share of the cost that is left.
- Deferred: seasons for specialty crops and fibre; land quality; corvée and the manor (stage 2).
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md), 02_Data_Formats

### DEC-154 Every good spoils at its own rate; `market.decay` ends
- Date: 2026-12-23 (the user's decisions of 2026-12-15; built as stage 1 of the seasons plan)
- Context: spec `Docs/superpowers/specs/2026-12-15-seasons-manor-patronage-design.md`, 5.3; plan `Docs/superpowers/plans/2026-12-15-seasons-manor-patronage.md`, Task 4.
- Decision: [Confirmed, user 2026-12-15] Grain keeps, other fresh food spoils fast, and spoilage drives processing.
  - [Draft] `goods.csv` gains `spoil_permille`, the share of a stored lot lost each week, whatever the cover. Shelves and facility input stores spoil every week, whether their market reprices or not. A loss is booked with its kind and its cost; a store's loss has a class of its own (`StoreSpoilage`).
  - [Draft] An input that spoils faster than `seasons.keep_spoil_permille` is stored for one week only.
  - `market.decay_permille` and `market.decay_cover_weeks` are removed.
- Deferred: spoilage on the road, in the player's cart and in warehouses (until then a player's warehouse keeps fish for ever); warehouse capacity (R4).
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md), [SYS-PRODUCTION](systems/SYS_PRODUCTION.md), 02_Data_Formats

### DEC-155 Fresh food first, in three food groups
- Date: 2026-12-23 (the user's decisions of 2026-12-15; built as stage 1 of the seasons plan)
- Context: spec `Docs/superpowers/specs/2026-12-15-seasons-manor-patronage-design.md`, 5.4; plan `Docs/superpowers/plans/2026-12-15-seasons-manor-patronage.md`, Task 5.
- Decision: [Confirmed, user 2026-12-15] Households prefer fresh food, inside a premium over preserved food.
  - [Draft] `food_groups.csv` has three groups: greens, meat and fish. A group's need is the sum of its members' needs and is met from home produce first. The rest is bought fresh while fresh costs no more than preserved (each against its anchor), not at all fresh from `households.fresh_premium_permille` on, and in a straight line between. Pricing, merchants, towns and forecasts read one rule.
  - [Draft] `fish` gets a base demand of 4, so that the fish group has a fresh member households buy.
- Departures: the split is made in whole units per cell, not by a demand multiplier.
- Deferred: substitution between groups; a change of the necessity elasticity.
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md), 02_Data_Formats

### DEC-156 Kept grain is offered until the next harvest
- Date: 2026-12-23 (built as stage 1 of the seasons plan)
- Context: spec `Docs/superpowers/specs/2026-12-15-seasons-manor-patronage-design.md`, 5.5; plan `Docs/superpowers/plans/2026-12-15-seasons-manor-patronage.md`, Task 6. A price that reads a quarter of the stock as a week's supply crashes at harvest.
- Decision: [Draft] A seasonal good that spoils at most `seasons.keep_spoil_permille` a week is kept: its market offers the shelf plus the harvest still due, divided by the weeks to the next season (at least `seasons.min_offer_weeks`). The production plan, the investment check and supply contracts leave the same stock out of what is spare.
- Departures: a player's crop is not counted as due, because it goes to their warehouse.
- Deferred: how a lord sells the harvest by temperament (stage 2).
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md), [SYS-MERCHANTS](systems/SYS_MERCHANTS.md)

### DEC-145 Banking under full reserve: the national bank, two private banks a nation, share counts
- Amended by DEC-152 (2026-12-22): L3 read against K1; E2 per continent market; Change C dealing account (D4).
- Date: 2026-12-20 (the user's decisions of 2026-12-13 and 2026-12-14; built as Plan 4a)
- Context: the first part of project 4 (DEC-144). The spec is `Docs/superpowers/specs/2026-12-13-finance-4a-banking-design.md`; its rule numbers (F, D, T, L, I, P, C, O, B, E, N, G, K) are used below. The values are in `02_Data_Formats.md`.
- Decision: [Confirmed, user 2026-12-13] for the rules marked so; every number and every rule not marked is the Planner's and is [Draft].
  1. **Full reserve** [Confirmed]. No bank creates money by lending; a loan moves existing coins (F1). [Draft] In every customers' account (national custody, a bank's demand vault, each term bucket, each fund's coins, the postal transit account, the guarantee reserve) the coins equal the claims on them every turn, and a bank's own capital and its customers' coins never pay for each other but for fees and the interest margin (F2, F3).
  2. **Treasury and national bank** [Confirmed]. They share one wallet. Only collective actors use the national bank: companies, guilds and other groups, and the player only after founding a company (DEC-056). It offers them a custody deposit without interest, payment from it at its branches, and policy loans from the treasury's surplus. [Draft] A policy loan uses at most half (`bank.policy_loan_share_permille` 500) of the wallet's excess over the state's reserve target. Deposit interest is abolished (DEC-036): coins that are not lent earn nothing. The national bank gives up household margin credit, bill discounting and price cover to the private banks.
  3. **Two private banks a nation** [Confirmed]. A private bank is an economic actor and a kind of interest group, with a branch in every city of its nation; households may use it. One is a **postal bank**, about half the state's, which holds the monopoly of the nation's postal network and grows its capital from it; the other is a **trade bank**, funded by private investors, which takes on the paying of promissory bills for a fee. [Draft] A continent's private banks start with as much again as its national wallets (`bank.private_start_capital_permille` 100), split evenly; the total of coins at the start is unchanged. Each has 10,000 shares (`bank.shares`): the nation's households hold all of the trade bank's and half of the postal bank's, the treasury the other half, which it never sells.
  4. **Time deposits by maturity** [Confirmed]. A time deposit has a fixed term and funds a loan only when the loan ends before the deposit matures; its depositors bear a loss in proportion, because a guaranteed principal would be a promise beyond the coins held (T1, T4). [Draft] Terms of 26, 52 and 104 weeks (`bank.term_weeks`); a loan draws on the earliest bucket that matures after its last instalment plus the grace period and the auction length (T3); the interest is what the bucket's loans paid less the bank's margin of 20% (`bank.term_margin_permille`), and the advertised rate is an estimate (T5); no early withdrawal (T7). Demand deposits pay nothing and are never lent (D1); NPCs hold none (D3).
  5. **Loans** [Draft]. The player, NPC facilities, NPC merchant groups and households on margin borrow from a private bank under today's rules of collateral, term, grace and seizure. A term loan is funded from eligible buckets first, then from the bank's capital, and interest and losses are split as each funded (L2). Margin debt has no end date and is funded from capital alone (L3). Each lender has its own rate, and a borrower takes the cheapest lender with the money and a branch in reach, a private bank before the national bank on a tie (L5). A loss is a write-off that names who bears it, never coins (L7).
  6. **A bank invests, and gathers households in funds** [Confirmed]. A bank is an investor in shares and bonds and can grow its capital (I1); public funds gather the households' investing (P1); new shares of a paid issue are taken up by the funds (P3b, user 2026-12-14). [Draft] A bank offers 2% a week (`bank.invest_share_permille`) of its capital above half its start capital (`bank.liquidity_floor_permille`); it buys neither its own shares nor its rival's. Each bank runs one fund; households' new buying of shares and bonds goes through the funds, a unit is worth the fund's coins, bonds at face and shares at the exchange price over its units, and the bank takes 1% a year (`bank.fund_fee_permille`). A redemption is paid as far as the fund's coins and that week's sales go; nothing is promised (P4).
  7. **Ownership** [Confirmed]. The player gains control of a bank only by buying its shares, and is paid its profit as a holder; a bank's shares are small, so a holding is built in steps (O1, O2). [Draft] A share's price is the bank's book capital over its shares, times the exchange's premium. Half of a quarter's profit is paid as dividends (`bank.dividend_permille`). With more than half the shares the player sets, within bounds, the time-deposit margin, an offset on the loan rate, the dividend share and the investing share (O4). The player may hold at most half of the postal bank and never controls it (N7).
  8. **A share count changes in three ways, kept apart** [Confirmed]: an issue (paid or bonus), a consolidation and a cancellation, each its own event shown to the player, for banks and for ordinary companies alike (O6, K1). In a paid issue the player, if a holder, has the first refusal in proportion to the shares held (K4a). A joint-stock company that raises capital for a project in the same week sells the new shares entirely to its nation's funds, without first refusal (NC22). A facility's share is priced on what belongs to its holders: the asking price less the loans against the facility (K3a). When a facility is lost in bankruptcy the residual is paid to its holders and every share is cancelled (K9); where shares were sold short the holders' loss is the short seller's gain (K9a); both can be traced in what is published (K11). A player's bankrupt facility goes to auction like a seized one. [Draft] A bonus issue of 9 for 1 at ten times the reference price and a consolidation of 10 into 1 at a tenth of it (`share.regroup_ratio` 10); holders other than the group hold at most 49% (`facility.max_outside_permille` 490, which replaces the count of 49); a trade bank above 1.5 times its start capital spends a fifth of a quarter's profit on buying back and cancelling (`bank.buyback_above_permille`, `bank.buyback_permille`), and a facility with cash above twice its working cash half of that excess (`share.buyback_cash_permille`, `share.buyback_permille`).
  9. **A bank in trouble** [Draft]. Under a tenth of its start capital (`bank.min_capital_permille`) a bank stops new loans, investing and price cover; customers' accounts are untouched. After 13 weeks (`bank.resolution_weeks`) it is recapitalised in the mildest way that works: a consolidation if the price asks for one and a paid issue back to the start capital, or, with no capital left, every share cancelled without payment and 10,000 new ones issued (B1, B2). The postal bank's new shares are taken half by the treasury and half by the funds (N8).
  10. **No bank run** [Draft]. Demand deposits are held in full and time deposits cannot be withdrawn early, so the run, its withdrawal limit and the burst trigger on bank cover are removed (E1, E4). A credit crunch still stops new loans, margin credit, bills and state bonds at all three lenders (E2).
  11. **The post** [Draft]. A post office at every populated node, villages included; households and groups pay weekly postage to the postal bank (`post.postage_per_1000_people` 2, `post.postage_per_unit` 1); a money order within a nation costs 1% (`post.order_fee_permille`) and its coins are held in full until paid out (N2 to N5). Deposits, loans and funds stay at city branches, so DEC-040 holds.
  12. **Bill guarantees** [Confirmed]. The trade bank guarantees only as much as the capital it has set aside: the full face of every bill (G1). [Draft] The commission is 1% to 5% of the face (`bills.guarantee_fee_min_permille`, `bills.guarantee_fee_max_permille`), higher with the issuer's past defaults; a bill above 1,000 (`bills.guarantee_required_face`) is issued only with a guarantee (G5).
  13. **Choices of the build, accepted in the lead's review of 2026-12-20** [Draft].
      - A bank rests (rule 9) from the weekly count of its weeks under the floor on, so up to one turn after its capital fell.
      - The loan rate's offset multiplies: rate × (1000 + offset) / 1000, between −200 and +200 permille.
      - Setting a bank's policy and taking up a right of first refusal ask no branch; trading a bank's shares does.
      - No bonus issue or consolidation while the holders' value is 0 or less.
      - A venture's issue price has no floor: after a wreck it issues at the price, as K5 says.
- Alternatives: one pool of time deposits with loans of any term (a waiting line, which is a run under another name); the bank's wallet bearing a time deposit's loss first; a national bank that deals only with the state and the banks (against DEC-144 item 2); guarantees of several times the capital.
- Limits: measured on seeds 1, 2 and 3 over 30 years (`.superpowers/sdd/plan4a/measurement.md`); full reserve, the coins of each continent and the share counts held every turn. No bank was recapitalised and no bank's share count changed, so rule 9 has run only in tests. The private banks' loans stay under 8,000 a continent beside 0.16M to 0.5M of time deposits. Every write-off was margin debt borne by a bank's capital, 9,000 to 103,000 a continent. On five of six continents the funds could not pay the households' redemptions in full in 7 to 12 of the 30 years; a fund cannot sell venture shares. No value was tuned from the measurement. A save from before 4a does not load. The screens are not drawn yet.
- Impact: [SYS-BANKING](systems/SYS_BANKING.md), SYS-MARKETS, SYS-INTEREST-GROUPS, statistics, 02_Data_Formats; amends DEC-036 (deposit interest), DEC-044 (bank run), DEC-099 (price cover), DEC-129, DEC-131, DEC-133

### DEC-157 Public game title and introduction
- Date: 2026-12-22
- Decision: [Confirmed, user] **Why Save the World When You Can Buy It?** / **세상을 살 수 있는데 굳이 구해야 할까?**. Internal name stays Fantasy Economic Simulator (FES).
- Use the [English pitch](09_Title_and_Pitch.md) and [Korean pitch](09_Title_and_Pitch.ko.md) for the exact subtitles, introductions and review criteria. Preserve the choice to remain a traveling merchant (DEC-063).
- Number: recorded as DEC-152 on `rust-port` on 2026-12-22; renumbered to DEC-157 at the M3 merge (2026-12-25), because DEC-152 was given to the stock market on the plan branch the same day.


### DEC-158 Dispositions of the participants; houses consume, invest and rule
- Date: 2026-12-27 (approved by the user; built 2026-12-28 to 2026-12-30)
- Context: spec `Docs/superpowers/specs/2026-12-27-participant-dispositions-design.md`, whose rule numbers are used below; plan `Docs/superpowers/plans/2026-12-27-participant-dispositions.md`. Values are in `02_Data_Formats.md`.
- Decision: [Confirmed, user 2026-12-27] Each kind of participant has dispositions of its own. A disposition is a strategy: a value and an answer to what the other side did last. Nobles and royals act in the economy as households do, buy and sell shares and bonds, and decide the policy of their place. The wholesaler stands between groups, merchants and households for the market. The rules below are [Confirmed] in their form; every number is [Draft].
  1. **Types** are drawn once from the world seed and kept in the save. Households and houses invest by trend, by value or safely. Houses and kings rule as improver, extractor or matcher. A wholesaler works with a thin margin or a large stock; a trade bank expands, is prudent or matches the postal bank; a merchant guild undercuts or keeps the standard premium. A carrier or trading company has its founder's character (bold, normal, cautious). Merchants keep their nine types, owners their aid habit (DEC-150).
  2. **Houses as consumers.** A house spends 600 permille of its week on goods at the market it lives by, luxuries first; the rest stays wages. Necessities it buys only where its people had enough of them this year.
  3. **Investing.** Households, houses and the crown purse place what they can spare in the fund of their nation, safe ones in bonds. What flows in or out moves the premium of the continent's share market, weighed against the shares households hold and the funds together. The crown purse keeps the treasury's target and invests half of the rest each quarter.
  4. **Filling the treasury.** Amount and time are as before; the form follows the king's type: an improver gives, a matcher lends free, an extractor lends at the rate of the state's bonds. The crown's coins come first, then its fund units and bonds, then the royal house above its keep, then once a quarter the nobles. Such a loan is no bond: it counts neither in the bond limit nor in the debt ratio. After 13 weeks in a row at the target without arrears, half of the week's excess repays it.
  5. **Toll and relief.** Once a year a lord moves the toll of his territory by one step of 10%, at most two either way; a noble gets 300 permille of what the territory's tolls bring, a king none. Each house may forgo up to half of its own share of the tax of its place, in steps of a quarter. What is forgone is no debt.
  6. **Works of a house.** It saves for one work at a time at its own place: it paves up to 3 tiles of a road, or lays out a field and opens a farm. The farm belongs to a private enterprise of the place; the house holds 400 permille of its shares, which nobody trades.
  7. **The national review** (DEC-058) stays yearly, weighted, one step. The king weighs half of all the others together; a noble has a voice for what it placed with the state. The king's type tilts the share of the excess that goes into state works.
  8. **The wholesaler keeps no hoard.** At the end of a quarter it keeps 13 weeks of its purchases, pays the company-tax rate on the rest, and the households of its market get what remains. It halves its margin, twice at most, after a quarter with fewer purchases while buyers went unserved.
  9. **Banks, lobbying, firms.** A trade bank run by an NPC takes its type's policy each quarter. A calculating owner pays for lobbying only with 50 permille of its nation's influence or more, a frugal one never. At the first review nobody has influence yet, so every calculating owner pays. A firm adds 0, 50 or 100 permille to its least freight and comes down when the customer would gain nothing; its record of faults raises what shippers expect to lose.
  10. **Insurance** of a trip is offered by the merchant guilds of its two ends and the traveller's own (DEC-159).
- Planner's decisions: P-a to P-r of the plan. The premium's divisor counts the funds too. An idle dealer pays nothing out. A cartel follows only an undercutter.
- Departures: the player's tolls are `RoadToll` and its lobbying `LobbyFee`, so that every rule reads them like anyone's; the player's lobbying is no longer deducted from the company tax. A noble's part of the toll leaves the treasury before the state reads it. The luxury tax a shop withholds is deducted from the company tax.
- Deferred: a border tariff of its own; relief for one party, the corvée and the harvest temperament (manor stage).
- Limits: in the data no city has fields, so houses that hold a city and kings never found a farm. No measurement over years was made; the balancing sets the numbers.
- Amendments: DEC-057, DEC-058, DEC-143.
- Impact: SYS-STATE-ECONOMY, SYS-INTEREST-GROUPS, SYS-BANKING, SYS-MARKETS, SYS-TRAVEL-COSTS, 02_Data_Formats

### DEC-159 Guilds of a region and trade, one request board, discontent, names, and merchants at the bank
- Date: 2026-12-27 (approved by the user; built 2026-12-29 to 2026-12-30)
- Context: spec `Docs/superpowers/specs/2026-12-27-regional-guilds-opinion-hedge-design.md`, whose rule numbers are used below; plan `Docs/superpowers/plans/2026-12-27-regional-guilds-opinion-hedge.md`. Values are in `02_Data_Formats.md`.
- Decision: [Confirmed, user 2026-12-27] for the subject of each point; its form is [Confirmed] as proposed, every number is [Draft].
  1. **Guilds.** A region has one craft guild for each trade worked in it and one merchant guild. The workshops of the trade are the members, without a choice; those of the state and those held by a bank stand outside, the player's is one while the yearly fee is paid. The merchant guild insures trips, has a hall in every city of the region and takes merchants as members. A member pays its craft guild 2 permille of last year's sales, and what the guild holds above a year of its spending goes back.
  2. **One board.** Every order of a workshop or a place stands on it, and everybody sees all of them: on the continent from the next week, across the sea after 4 weeks. Taking one stays limited to 4 road turns.
  3. **No order without a reward.** The reward lies in the order's own account. It starts at least 10% and 1 gold above the highest price of the good at the place and at the other end of its roads, and is raised when those prices overtake it, or units are given up; it rises only while nobody has reserved a part of the order. Goods bought where the same good is on order fill no order.
  4. **Orders of households.** They may order every good they buy when its supply stays short for 2 weeks, in the lowest grade of their market that a recipe makes ([Lead 12-30]): at most 4 orders a place, the last one kept for a necessity, paid with at most half of the coins they have over. For a necessity the noble house adds what is missing.
  5. **Makers answer first.** A member at that market fills the order from the week's output before the shelf, and an order lifts the plan of the members at once.
  6. **Open and closed guilds.** Under a closed craft guild an order belongs to its members for 3 weeks. It loses that right for a year when more than half of its orders ran out. A necessity, and what a maker of a necessity orders for its recipe, is open to all at once.
  7. **Protected names.** A luxury or semi-luxury of High or Best grade, made from goods of the region down to the raw good, gets a name when a fifth of the year's good output leaves the region; at most two names a region. Of a batch the share with proven origin is sealed. Outside its region a name has a wish of its own, paid from coins that are left, and a premium of up to 150 (open) or 300 (closed) permille that ends at four weeks of stock. The premium is part of the price. Who carries named goods out of the region pays the maker 100 permille of the shelf price.
  8. **Discontent.** Every place has a figure from 0 to 1000, made of want (half), work (three tenths) and burden (one fifth), and it goes a quarter of the way each quarter. In a city the taxes are collected in proportion, at the very worst half; what is not collected is no debt. An improver answers with relief and holds his toll, an extractor reads toll and tax together.
  9. **Villages.** The figure cuts no tax there. It sets how fast people leave bondage, from half the pace of DEC-079 to twice. A village whose people are all free counts as a city.
  10. **Merchants and banks.** The chance of a fall in price follows how far the price of that good really moved in the nation. A merchant weighs an order against a free load less that risk. Before a laden trip inside the nation it leaves the coins it does not need at its bank's branch; on a trip without goods it sends them ahead by post when the fee is less than its fear of robbers.
- Planner's decisions: Q-a to Q-t of the plan. The members' first right covers three full weeks after the week of the making. The luxury tax is due on orders too. What a due asks for is drawn from the coins at the bank, so that the bank is no shelter from tax.
- Departures: old saves are refused, not converted. Makers answer in a step of their own before the building sites.
- Deferred: guilds that block new workshops ("entry"); counterfeits; votes and riots of households; the charter fee (0 until the new price level stands).
- Limits: ordinary buyers take named goods at the shelf price once the others are gone, and no merchant plans a trip for a name. No measurement over years was made.
- Amendments: DEC-016, DEC-055, DEC-057, DEC-079, DEC-099, DEC-138, DEC-143.
- Impact: SYS-INTEREST-GROUPS, SYS-MARKETS, SYS-MERCHANTS, SYS-STATE-ECONOMY, SYS-BANKING, SYS-PRODUCTION, 02_Data_Formats

### DEC-160 Founded companies: a legal person in four kinds
- Date: 2026-12-30 (approved by the user; built in packages from 2026-12-30)
- Context: spec `Docs/superpowers/specs/2026-12-30-npc-company-founding-design.md`, whose rule numbers are used below; plan `Docs/superpowers/plans/2026-12-30-npc-company-founding.md`. Values are in `02_Data_Formats.md`.
- Decision: [Confirmed, user 2026-12-30] NPC merchants, the noble house of a place and its family business found companies that own workshops, alone where one can pay and together where none can. A founded company is a legal person: it owns its workshops, coins, goods and securities and owes its debts; its members own stakes in it, not its things. Every number is [Draft].
  1. **Four kinds** (NC19), kept for life:

     | Kind | Who answers for its debts | Stake |
     |---|---|---|
     | General partnership | all members, without limit | closed |
     | Limited partnership | merchants and families without limit, the house only with its stake | closed |
     | Limited company | nobody beyond the stake | closed |
     | Joint-stock company | nobody beyond the shares | traded |
  2. **Creditors** are paid from the company's property first. Only what is then missing is asked of members who answer without limit.
  3. **One company at a time** (NC3): who has a stake in one founds and joins no other until it has ended.
  4. **Three states** (NC30), in one direction: *open*; *winding up*, once no workshop works for it; *bankrupt*, once one of its debts is `credit.company_default_weeks` late. The week's last step judges it, after the late debts were collected.
  5. **Behind** (NC11): from the first week in which it owes something late, an open company keeps no reserve, takes its coins out of national custody and entrusts, deposits, buys, lobbies, invests and pays out nothing.
  6. **The freeze** (NC32): from the week a company is bankrupt until its last payment no coin leaves its account, and its workshops pay only what they need to go on working. So no creditor is better off by chance.
  7. **Companies of the opening world** and those the state stakes have no owner and stay as they are (L9): their payout goes to households.
- Built in packages A–D: the company book, weekly judgement, freeze, view and events, payout, tax, rescue, winding up, bankruptcy and locally funded founding.
- Planner's decisions: C-a to C-ac of the plan.
- Limits: a member cannot leave or sell a closed stake; the player is no member.
- Amendments: DEC-055, DEC-061, DEC-074, DEC-087.
- Impact: SYS-INTEREST-GROUPS, SYS-BANKING, SYS-STATE-ECONOMY, 02_Data_Formats

### DEC-161 Research and the adoption of new production methods
- Date: 2026-12-31. The user approved the design on 2026-12-27. The build implements the decisions in [the era design](../superpowers/specs/2026-12-27-era-change-design.md), including the clarifications in sections 12 and 16.
- Scope: Free mode selects the starting and last eras. A campaign keeps its prescribed catalogue. The saved span and the definition set must agree. The restriction to loading only era 1 in DEC-137 is superseded for free mode.
- Knowledge: Each nation has its own tree. A company can fund a node or research quality in one trade. The state can contribute to a node from its surplus, subject to the private leader's protection. The largest qualifying contributor gets the right. If none qualifies, the method is free. A private holder can keep the patent or sell access. Contributors with a free share remain exempt. A foreign entry fee and a recurring royalty are separate payments. An unpaid royalty creates no debt. The right expires on its scheduled turn.
- Production: A workshop changes its method within its trade. It needs the knowledge, the right to use it, materials and a viable return. The first toolsmith can start without gears. Later changes buy the machinery and can fall back when fuel fails. The material grade caps the result of quality research. Unavailable goods stay outside demand. The state retains strategic extraction under DEC-055. Food security precedes the first aether mine.
- Closure: The general loss rule in DEC-120 stays off. X1 separately selects obsolete or weak workshops after repeated losses. A workshop finishes its existing obligations before closing. Under X2 a closed plot can be bought for a new workshop, with the price going to its previous owner. This amends DEC-128 for every kind of closure. Changing the use of a surviving workshop still requires the bankruptcy takeover in DEC-125.
- Evidence: Annual shares use active workshop counts and installed output at base prices. The price and real output series link across changes of base. The research report measures settlements in each currency. Adoption, cost recovery and timing remain balancing targets. The build does not change the approved values in response to a run.

### DEC-162 Splendour and a voice in the national review
- Date: 2026-12-31. See [Splendour and voice](../superpowers/specs/2026-12-27-splendour-and-voice-design.md) D21–D23 and the [build decisions](../superpowers/plans/2026-12-27-splendour-and-voice.md) S-a to S-r.
- Houses, private owners and the rich of a place can spend more to catch a rival. The pace is bounded between 1,000 and 2,000 permille. The player can put goods on show. Consumed goods fade, lasting goods wear and treasure counts while held for show. A protected name increases the weight of eligible goods.
- The last four quarters divide a national pool among those with a voice. The draft pool is 300 permille of influence before the pool and the king's weight. The public ladder shows last quarter's figure, annual share, rival and gap. Pace and zeal stay private. DEC-058 and DEC-127 are amended. The money rule stays separate.

### DEC-163 The building race and weekly construction
- Date: 2026-12-31. See [The building race](../superpowers/specs/2026-12-27-building-race-design.md) D24 and the [build decisions](../superpowers/plans/2026-12-27-building-race.md) K-a to K-v.
- A house chooses works according to its disposition. A site buys materials and pays wages as it progresses. An idle site can be abandoned. Finished works add the fourth part of splendour at listed price, weighted by kind and condition. The state earns no splendour. Saving for a villa or castle follows the race after state aid.
- Temples calm the place and keep a chest for relief within DEC-127. Walls protect tax receipts and add to discontent. A checkpoint can subject a watched entry to toll and licence checks. A building gives no direct change to interest, credit limits, debasement or issuance. Weights, prices, upkeep and thresholds remain draft values.

### DEC-144 Money and finance: two-layer currency, k% rule with metal minting, national credibility, credit suppressed
- Date: 2026-12-08
- Context: review of the engine's finance system (treasury, bank and central bank merged in `BankState.reserve`; loans move coins and create none) and research on the Chicago Plan (1933), Friedman's k% rule, the Roman antoninianus collapse (260s–270s), the solidus (c. 309 to the 1030s, 72 to the pound of gold, the Western "bezant"), the Byzantine reform of 1092 and the English Great Debasement (1544–51, recoined 1560).
- Decision: [Confirmed, user 2026-12-08] Base of project 4 (finance and currency), after projects 1–3.
  1. **Credit economy suppressed, in the spirit of the Chicago Plan.** Full reserve: no bank creates money by lending. Loans only move existing coins.
  2. **Treasury and national bank.** Only the treasury and the national bank share a wallet. Only collective economic actors (companies, guilds and other groups) may use the national bank. Households and individuals do not.
  3. **Two layers of money.**
     - Layer 1, continental unit of account: prices, ledgers and statistics stay in the current continental currency. The **k% rule** targets the continental money stock in this unit.
     - Layer 2, national coins: each nation holds minting rights and mints its own mined gold and silver at its own fineness. A coin's rate in the unit of account = metal content × issuer credibility. Coins circulate mixed across the continent; the engine tracks only each continent's composition by issuer and fineness, never single coins.
  4. **Gold and silver mining and minting stay.** Metal beyond the k% path goes to a bullion reserve instead of circulation.
  5. **National credibility** comes from fiscal soundness (treasury, bonds/revenue, run of deficits) and the fineness record. A long clean record earns a bonus: credibility builds slowly and falls fast.
  6. **Standard coin.** The most credible coin becomes the continent's standard coin and the basis of exchange rates, with no separate hegemony rule. It can last centuries while its issuer keeps faith.
  7. **Debasement.** A nation under fiscal pressure may lower fineness for seigniorage; its coin's rate and credibility fall. Gresham's law: good coins are hoarded or exported, bad ones stay in circulation.
  8. **Recoinage reform.** A nation may buy back debased coin with its reserves and issue a new standard. It costs the treasury and restores credibility.
  9. **Newspapers** (DEC-142 follow-up) report debasements, reforms and changes of the standard coin.
- Impact: SYS-BANKING, SYS-CURRENCY, SYS-STATE (treasury), SYS-INTEREST-GROUPS, statistics (M0 by issuer), 02_Data_Formats, UI. No engine change until the project 4 spec.

### DEC-143 Economic actors refined: wholesalers, trading companies and carriers apart, two kinds of guild, statistics by scope
- Date: 2026-12-08
- Context: the proposal `Docs/GDD/reviews/ECONOMIC_ACTORS_2026-12-08.md`, based on the 2008 SNA sectors and on historical commerce.
- Decision: [Confirmed, user 2026-12-08]
  1. **Part of the wholesaler system replaces the market trader float, but the wholesaler's power is limited.**
     - Cash stays with the parties that actually trade.
     - Sellers own their goods at the market on consignment, and buyers pay sellers directly.
     - The 2026-12-08 proposal (§6) established agency matching, custody and fees. Consigned goods and client money retain their owners.
     - **User clarification, 2026-12-09.** The wholesaler administers inventory and currency in its jurisdictional market. Its main business connects itinerants to household demand through local purchase and resale, including purchase of residual merchandise from bankrupt traders. It trades voluntarily where it expects a local economic profit, pays from its own funds and takes title and resale risk when it buys. All parties must perform contracts they enter according to the agreed terms. See the [project 2 design](../superpowers/specs/2026-12-09-wholesaler-design.md).
     - **User approval, 2026-12-09.** Ordinary business bills carry recourse by default. After actual collateral proceeds are credited, a deficiency remains a borrower liability and a matching creditor claim. Explicitly non-recourse instruments extinguish the remaining debt at liquidation, with the shortfall recognised by the lender.
  2. **Trading companies and carriers are separate kinds.** Groups and individuals differ in scope.
  3. **Guilds split in two:**
     - craft guilds: producing trades; quality, licences, entry
     - merchant guilds: insurance, hall warehouses, trade interests
  4. **Statistics by scope.** The statistics office (DEC-142) publishes at four scopes:
     - world, including foreign trade
     - continent
     - nation
     - region

     The player picks the scope and finds the table they want. Detail stays macroeconomic only.
- Changed by: DEC-158 (the wholesaler has no owner: what it holds above its working money goes to the households of the market it serves, after the company-tax rate); DEC-159 (point 3 is built: craft and merchant guilds of a region apart; 'entry' stays out)
- Impact: SYS-INTEREST-GROUPS, SYS-MARKETS, SYS-MERCHANTS, SYS-BANKING (statistics), 02_Data_Formats, UI

### DEC-142 National statistics office: every movement of goods and money observed
- Date: 2026-12-08
- Decision: [Confirmed, user 2026-12-08] A national statistics office is added before the DEC-141 spec is written.
  - It aims to observe every movement of goods and money.
  - It is modelled on real national economic statistics.
  - It is a convenience feature for the player in game.
- It builds on DEC-043, quarterly records and yearly published statistics that NPCs use too. It also builds on DEC-044, the price index.
- The DEC-141 intermediaries give each flow a named counterparty, which the office records.
- [Draft] Details by Claude, to settle in a spec. The standard for the statistics is the user's analysis workbooks of 2026-12-08:
  - national accounts by sector: income, spending, saving, balances
  - a stock-flow-consistent money matrix with zero residual, covering households, merchants, facilities, floats, the bank reserve, companies and nobles
  - an industry ledger and value added (output − intermediate use = pay + dividends + retained + distribution margin)
  - supply and use tables and an input-output table with multipliers
  - a CPI (Laspeyres) and real GDP by double deflation
  - facility idleness by cause: missing inputs, short of cash, no demand
  - goods supply and use by good
- The engine records each transfer at its source, as payer, payee, good, quantity, value and purpose. Sums are kept at nation and continent level, so the save and turn-time cost stays bounded.
- Publication follows DEC-043.
- [Confirmed, user 2026-12-08] Resolved:
  - **When the player sees the tables.** From the first year. The market situation is then published yearly and quarterly, and the player can check it.
  - **Where the player can look.** The player can check it at any time once in contact with a node of village size or larger.
  - **Level of detail.** No detailed statistics are given: no per-facility, per-merchant or per-node breakdown. Only macroeconomic statistics are published, down to nation and region (a city with its villages).
  - **Turn time.** The one-second web turn budget is abolished. Loading is covered by animation, such as merchants moving.
- Impact: SYS-BANKING (statistics), SYS-MARKETS, SYS-PRODUCTION, SYS-INTEREST-GROUPS, UI, 02_Data_Formats

### DEC-141 Intermediaries for group-to-group trade: companies in-house or outsourced, and trading companies
- Date: 2026-12-08
- Context: The probe measures (`.superpowers/sdd/2026-12-06-merchant-algorithm/심층분석_경제통계_2026-12-08.md`) trace three problems to the market trader float. The float is a shared pot that settles every producer sale and owns no stock or risk. The three problems:
  - the 17% float-shortage cut on producer sales, where goods pass but money does not
  - running deficits at facilities
  - company bond defaults of about 580 a year
- Decision: [Confirmed, user 2026-12-08] The engine changes so that money moves in a readable direction, buyer → intermediary → seller, and every flow has a named counterparty.
  - [Confirmed] **A.** Companies (DEC-055) act as intermediaries in group-to-group trade (DEC-087). A company runs this trade either in-house, with its own employed merchants, or outsourced, by paying an outside carrier or trading company. It chooses by comparing the cost of each way. When the two costs are equal, the company treats this as the point to switch to direct employment and hires its own.
  - [Confirmed] **B.** Trading and carrying companies become a new kind of interest group. They buy, carry and resell goods, or carry for a fee. They are the outside party that A outsources to.
- [Draft] Details by Claude; open until a spec is reviewed:
  - the cost basis of the comparison: wages and upkeep against fee per unit-distance, over the same horizon
  - how often a company reviews the choice
  - what happens to the float, which may be replaced by intermediaries' own cash or kept only for consigned household surplus
  - save-format and golden-hash impact
- Impact: SYS-INTEREST-GROUPS, SYS-MERCHANTS, SYS-MARKETS, SYS-PRODUCTION, 02_Data_Formats

### DEC-139 The living start: a sized base, a short prehistory, history events and a chronicle
- Date: 2026-11-17
- Decision: [Confirmed] The world no longer starts empty. Approach C of `docs/superpowers/specs/2026-11-16-living-start-design.md` (chosen by the user): the base is sized from demand, then a short prehistory runs before the player arrives, with a few history events whose marks settle into the economy; the player arrives at its end and sees a chronicle. Switches: `world.sized_start` 1 and `world.prehistory_weeks` (free mode 26, full scale 20) in both `config.csv` files; small-map unit tests keep the flat start (`tests/common` pins both to 0 unless a test asks).
- [Confirmed] Sizing (spec 5.1, 7.6): per region (a city with its villages) and era-1 good, weekly demand at the anchor price, solved from finished goods back to raws; facility counts follow demand over level-1 output times a balance factor (1000 permille, plus 500 where terrain favours the good, plus a seeded spread of `start.balance_spread_permille` 250); levels rise before slots overflow; each demanded good keeps a terrain-eligible maker per continent; hand-tool makers round up. The per-era scale table is `eras.csv` (era 1 used). [Confirmed, user 2026-11-16] Populations and the demand weights are both divided by 28 (spec 7a) so that the solver places about as many primaries as today's start (free mode 65 and 60 per continent, full scale about 1,000).
- [Confirmed] Money is not minted (spec 7.3): facility cash (`start.facility_cash_weeks` of upkeep and inputs at anchor prices), noble purses (`start.noble_purse_weeks` of expected household tax) and the stock's value are held out of each continent's supply before households and traders' floats split the rest. Stock is `start.stock_weeks` 2 of the computed supply.
- [Confirmed] History (spec 5.3): 2 to 4 events per continent (`start.history_events_min/max`), in non-adjacent regions: crop failure, worked-out mine, new road, boom; `history_events.csv`. The calendar runs through the prehistory (a save records `world.start_mark`); opening protection, objectives and the player's ledger start at arrival. The chronicle lists each applied event in 21 languages.
- [Draft] Tuned values (budget 12 runs of free mode seeds 1 to 3; 4 used, plus about 60 short screening probes of bankruptcies only): free mode `start.facility_cash_weeks` 20 (14 until the Task 9 fix round raised it so that arrival price gaps stay above 30% once households buy up the chain; spec 8), `start.stock_weeks` 2, `start.noble_purse_weeks` 52, `start.balance_spread_permille` 250, `world.prehistory_weeks` 26; full scale `start.noble_purse_weeks` 0 and `world.prehistory_weeks` 20, the rest as free mode. Full scale takes no noble purse because the funded town-request burst (about 9,600 live town requests in the first weeks) costs about half of a turn on the web: with 52 weeks of purse the sized full-scale turn averaged 960 ms and peaked at 1,603 ms in the browser; with none, 350 ms and 540 to 635 ms. Twenty weeks of prehistory build in about 7.8 s in the browser (limit 12 s); free mode builds in about 0.2 s native. Other levers tried and dropped (bankruptcies in years 2 to 4 stayed at 40 to 70% in every case): `request.*` (reach, deadline, store weeks, start premium, town cap and shortfall), stock weeks 0 to 20, balance spread 0 to 800, noble purses 0 to 260 weeks, prehistory 13 to 104 weeks, history events off.
- [Draft] Final-review fixes (2026-11-18; free-mode seeds 1, 2, 3): arrival price gaps above the merchant band 53/140, 56/140 and 55/140 (37.9, 40.0, 39.3%; limit 30%); year-1 bankruptcies 0, 0, 0%; worst later-year bankruptcies 11.8, 14.6, 14.2% (all <=20%, now asserted by `economy_health`). Against 06b67b2 the worst later-year shares move from 10.3/17.6/9.4%; no tuning was applied. Year-3 raw price-gap passes improve from 95/98/96 to 100/100/98 of 140 (71.4, 71.4, 70.0%; target >=80%, still OPEN). Bread, clothes and hand tools trade every year; carts made by year 5 are 521, 388, 219 (previously 579, 569, 240), now asserted nonzero. Every continent passes hand-tool coverage; the chronicle lists 4/4 applied events in free mode and 16/16 in full scale. Fixed wages follow market-handover utilisation (economy-flow 13.4); output wages and the equal facility debit/household credit are retained. Seed-1 national floats stay nonnegative and empty in 1 week (week 1168), better than 5 weeks beginning at week 76. Full-scale long-term balance remains unmeasured.
- [Draft] Forecast at the output market (2026-11-21; free-mode seeds 1, 2, 3): the quarterly demand forecast plans each maker at the cell it sells to (the production `Lines` output cell; village raws sell at the market town, economy-flow 12.3), so the town cell's plan is read and its raw glut stops growing. The price-gap measure counts the trip's upkeep. Later-year bankruptcies improve from 11.8/14.6/14.2% to 0.6/1.2/0.9% (year-1 0/0/0%); carts by year 5 from 521/388/219 to 577/597/350; arrival gaps 41.4/40.7/37.1%. Year-3 price convergence is 97/99/93 of 140 (69.3/70.7/66.4%; was 100/100/98) and stays OPEN against the 80% target. Failing entries by kind (A: a glut of 1,000 or more at one end with the other end dearer; B: both stocks 10 or less; C: the rest): A 17/18/23, B 11/12/14, C 15/11/10. A gluts no longer grow: the largest sit flat at 4,000 to 10,000 units with the plan at the 100 permille floor. Kind B (exclusive raws with no supply in reach) goes to step 3b. The one lever `production.forecast_min_permille` was not changed (kept 100; 0 gave no change before the fix).
- [Draft] Remaining concerns: (1) year-3 price convergence stays OPEN at 71.4/71.4/70.0%. (2) The consignment float invariant (no empty national float after the first weeks) still fails once in seed 1 and is pinned to that measured trajectory; the economy-flow plan must restore the invariant. (3) Web UI tests remain pinned to the flat start, with six scenario viewport cases and scenario UI goldens skipped; economy-flow Task 9 remains open to retune the scenarios and restore those tests. Historical Task 8 bankruptcy and cart concerns are superseded by the asserted measurements above. The Task 12 bench passed the stored 500 ms ceiling; the final-fix report records the new isolated measurement.
- [Draft] Bulk trade (2026-12-05; free-mode seeds 1, 2, 3; plan `2026-11-22-bulk-trade`): (1) A merchant's per-unit carriage is the route's per-unit charge times vehicle cost over vehicle capacity (pack animal 1.2, cart 1.0, wagon 0.6 of a cart); the per-trip base fee, upkeep, danger and premium stay on the cost multiplier. Aggregate (undetailed) merchants use the per-node mean of the groups' factors. The player's quote has no vehicle multiplier and prices the reference cart (cost 1.0 / capacity 1.0 = 1.0), so DEC-015 holds exactly for a cart; a wagon or pack merchant deviates by its vehicle, as it already did for the base fee. (2) `investment.max_per_node` (24) counts only non-primary facilities; primary producers are bound by free plots, planned land projects still hold places, closed facilities free theirs. (3) Result: year-3 price gaps pass 92/95/90 of 140 (65.7/67.9/64.3%), worse than 97/99/93 before and far from 112 (80%); failing entries A 19/22/20, B 15/14/9, C 14/9/21. Year-1 bankruptcies 0/0.3/0%, worst later year 2.0/0.6/0.3%, bread, clothes and hand tools traded every year, carts by year 5 363/166/103 (were 577/597/350), arrival gaps 45.0/43.6/36.4% (limit 30%), consignment dry weeks two (1047 and 1489 of nation 1) instead of three. (4) Poor merchants (class3, who start with packs), same-host baseline a7f9efc against the change, years 1/3/5, seeds 1/2/3 (groups 32/27/21): solvent groups 29/27/29, 23/25/22, 21/21/21 against 29/30/26, 22/25/20, 20/21/20; mean cash 1001/1979/1159, 1151/1224/1159, 1602/1323/1604 against 1892/935/1089, 647/1042/579, 1302/1461/1964; group bankruptcies 19/29/22, 20/23/14, 12/9/11 against 22/34/34, 20/25/21, 16/9/14; pack share of departures 93/86/80%, 95/91/84%, 94/72/83% against 96/77/88%, 93/81/90%, 95/81/85%. Packs did not break a criterion, so no special case. (5) Wagon-share lever (`merchants.classN.vehicle`, 5 runs of 6): class1 to wagon 93/93/95; class1 and class2 to wagon 89/90/99; all classes wagons 101/95/84; no wagon class 87/91/92 (year-3 pass per seed). None reaches 112 and the spread between runs is the size of the effect, so the shipped assignment stays. No (node, def) pair gained more than 2 facilities in a year, so no same-type guard. Price gaps stay OPEN; the node cap fix did not add processors at the four capped glut towns in years 1 to 6 (new facilities went to bor_n1_r2_c2 and aur_n1_r1_c2), so the gluts need another rule (proposal C or step 3b). Scenario 1 fell to 1260 coins (target 1.3 x 1000), so its `warmup_weeks` went from 6 to 11, the shortest value that clears (1335); scenario 2 now 1,960 and scenario 3 5,630 coins, goldens re-pinned. Turn bench, same host, interleaved: average 196-225 ms for both trees (+1%), worst turn 332-427 ms before and 355-448 ms after in the quiet runs, with host spikes to 1.0-1.6 s in both trees; hash after turn 11 matches.
- Limits: results move by 10 points a seed with small changes; the full-scale economy is not measured (only start, sizing and turn time). Saves from before the living start are refused (`MissingSection`). The household share of the start money (about 5%) was checked: after the prehistory households hold more than the traders, so it is not what hurts demand.
- Impact: SYS-PRODUCTION, SYS-MARKETS, SYS-PLAYER_START, 02_Data_Formats (`eras.csv`, `history_events.csv`)

### DEC-138 The request board: goods flow by posted requests, and the first balance against the health test
- Date: 2026-11-15
- Decision: [Confirmed] Goods that a facility or a town is short of are posted as public requests that merchants (and the player) take by road, in addition to the free trade of DEC-003. Spec `docs/superpowers/specs/2026-11-15-economy-flow-design.md`. Facilities hold an input store (target `request.store_weeks` 4, cap `request.store_cap_weeks` 8, start `request.start_store_weeks` 4). A facility short of an input posts a request with its reward in escrow (above `request.facility_upkeep_floor_weeks` 4 of upkeep and inputs); a town short of a necessity (`request.town_short_permille` 700 for `request.town_short_weeks` 2) posts one paid from the noble house's purse. A request is seen `request.reach_turns` 4 road turns around its node, lasts `request.deadline_weeks` 8, starts `request.start_premium_permille` 100 over the market price and rises `request.weekly_rise_permille` 50 a week (towns up to `request.town_cap_permille` 2000 of the anchor). A merchant that reserves a lot pledges `request.bond_permille` 100 of the reward; the bond comes back on delivery and goes to the poster when the lot is late. Aggregate regions fill requests by flow.
- Reasons: the 98-good catalogue (DEC-137) broke the chains: inputs lay unsold in villages while cities paid many times the base price. A posted reward tells merchants what is short and where, within the horizon they can see, with escrow so the reward is real and a bond so a lot is not hoarded.
- Alternatives considered: wider purchase reach by node graph (facilities buy from markets farther away without posting; rejected: no price signal for merchants, no limit on how far a buyer can reach, and facilities would buy from markets that cannot refill); a pure flow model without agents (rejected: the player cannot take part, and detailed regions would differ from aggregate ones).
- [Confirmed] Amendment 2026-11-16 (spec section 12): Task 8's tuning could not meet the test because of money and distribution rules, so the engine changed first (Tasks 8a to 8c): home surplus is sold on consignment and capped by demand (12.2); village raws sell at the market town (12.3); inputs and aids reach up the chain, aid lines post requests, `toolsmith` is no longer core-only and `hand_tools` is no longer `licensed` (12.4); `markets.trader_spread_permille` is back at 250 and `merchants.region/city/village` at 8/6/2 (12.5).
- [Draft] Tuned values (free mode, rerun with a fresh budget of 12 runs; 11 used; `engine/fes-sim/tests/economy_health.rs`). No `request.*` value moved. What moved the result, in order: (1) workshop yields to the top of the catalogue table (1.2) for mill, malthouse, spinnery, weavery, sawmill, charcoal kiln, stoneyard and tannery (recipes.csv `out` lines, all eras); (2) household demand raised inside the catalogue ranges (`base_demand`): bread 25, clothes 25, candles 25, porridge, cheese, salt fish, sausage, pottery, cookware and shoes 20, pickles 16, furniture 12; (3) `cut_stone` and `brick`, which no recipe or household bought, became semi goods with `consumer` and `base_demand` 12 (households buy building materials; the catalogue spec 6.6 upgrade cost still stands for later); (4) `markets.producer_float_permille` 500 to 1000 (producers may draw on the whole float; with half of it left aside, producers late in the week were paid nothing and went bankrupt, and the float is only about 50,000 a week against 200,000 of offers); (5) `merchants.judge_coin_units` 20 to 5 (a small gain in raw-goods price gaps). Tried and dropped: fewer producers per city (`producers.city.*`: worse later years), merchant counts 12/12/4, halved vehicle costs (hand tools untraded in 13 years of seed 2), `merchants.risk_aversion` (no effect: traits off). The catalogue files are mirrored in `data/fullscale` (a test requires it); full-scale config is untouched.
- [Draft] Result (seeds 1, 2, 3): year-1 bankruptcies 5.2, 2.8, 4.2%; worst later year 15.9, 17.3, 13.4% (mean of later years 10.0, 9.1, 8.5%); bread, clothes and hand tools traded every year; carts made by year 5: 574, 420, 675. The price-gap criterion is not met: 0 of 7 city pairs pass when every raw good must (100, 91 and 98 of 140 raw goods pass singly). The failing goods are the specialty raws (one village makes each; the other cities' price climbs to 3 to 7 times the maker's, which a merchant's margin, tolls and trip costs do not close at a 250 spread) and sometimes ore and salt. This needs an engine rule (for example a flow for exclusive raws), not a config value.
- [Confirmed] Amendment 2026-11-16 (Task 8e): (a) the user decided that `cut_stone` and `brick` are household goods (class `semi`, tags `capital` and `consumer`), as tuned in Task 8d; goods spec section 2 notes it. (b) The price-gap test (spec section 9): at year 3 in free mode, for each road-linked city pair and each raw good both markets carry, the entry passes when the price gap is at most the route's per-unit charge, plus the destination's toll on the dearer price, plus the route's base fee spread over a typical lot (a cart of the middle merchant level), plus the traders' margin (`trader_spread` of the dearer price); the criterion is at least 80% of entries per seed. Result: 71%, 65% and 70% (100, 91 and 98 of 140): still OPEN; the failures are the exclusive specialty raws plus, by seed, ore, salt and a few common raws (step 3b). (c) Full-scale shares the catalogue edits but its config was not tuned; its balance is unmeasured. (d) Test pins kept: `systems_finance_c` pins `markets.trader_spread_permille` 600 and carriers 12/12/4 because at 250 the calm review raises tolls (to be checked); the lender test pins `bond_buy` 100.
- Limits: `markets.trader_spread_permille` also sets the margin in the price-gap check, so a larger spread widens what counts as a pass. Results move by 10 points a seed with small changes, so one seed is weak evidence. Full-scale config is untouched.
- Changed by: DEC-159 (seeing a request is no longer bound to the reach, taking it is; households pay first, the noble house adds for a necessity; places order every good households buy; the reward starts above the prices around, not only the own market's; goods bought where the same good is on order fill no request)
- Impact: SYS-PRODUCTION, SYS-MARKETS, SYS-MERCHANTS, SYS-AUTOMATION

### DEC-137 Industry structure and the 98-good catalogue (free mode, era 1)
- Superseded in part by DEC-161. The era 1 loading limit no longer applies to free mode. Campaigns retain their catalogue.
- Amended by DEC-147. Raw solith and argen, jewellery and plate are treasure. Later smith recipes require more metal. Exclusive sites constrain primary mines only. Era 4 adds the transmutation works, which makes solith without a vein.
- Date: 2026-11-15
- Decision: [Confirmed] The industry structure (`docs/superpowers/specs/2026-11-14-industry-structure-design.md`) and the catalogue (`docs/superpowers/specs/2026-11-14-goods-and-tags-design.md`, approved 2026-11-14) replace the old goods and facilities. Free mode now carries 98 goods (53 at era 1; 16, 13 and 16 more at eras 2 to 4) and 81 facility types, with a recipe for every era (`recipe_e1` to `recipe_e4`: ladder x1, x1.5, x2.5, x4, power line at eras 3 and 4). Only era 1 is loaded into a world; later eras load in tests. Goods carry `stage`, `era` and `tags` (`consumer`, `capital`, `power`, `crop`, `precious`, `upgrade_part`, `licensed`, `made_to_order`). Facilities carry `terrain`: a primary facility stands only on a node with one of its tags, and a specialty raw only on its own `sp_<key>` tag. The `continent` rule and the continental spawn are gone.
- DEC-016 now reads through `specialties.csv` (`tag,good,kind`): `affinity` tags favour a good as before (four effects), `exclusive` tags (`aether_vein`, the ten `sp_` tags) are the only places their good can be made. The old `smithing` tag is gone.
- [Draft] Numbers follow catalogue section 4. Where the catalogue left a gap: `cut_stone` and `brick` carry the tag `capital` (their use is the low-level upgrade cost of the structure spec 6.6, so no recipe needs them); `pickles` keeps the `preserved` tag (households keep their garden pickles); at era 4 the lampworks and the clockmaker both take `mana_wire` where era 3 took `copper`; specialty raws give 40 a week, as other raws do.
- [Draft] Planner rulings after review: (A) at era 1 only primary facilities (raw and specialty raw) take `hand_tools` as an aid; workshops and services carry none (later-era ladder lines unchanged), because a toolsmith makes about 8 a week against about 220 wanted. (B) Villages also carry the `tools` category (Low and Mid), so village producers can buy their aid. (C) Profit test counts aid goods; the material markup stays 1.3 (only the pickler needed more output). (D) After the random spawn, every loaded facility type without a producer on a continent gets one at the first node of that continent where it may stand and its level has a slot for its tier. Hunted meat comes out at Low, Mid and High; processed specialties spread over grades at any quantity.
- [Draft] Market profile tag (planner ruling, round 2): `market_profiles.csv` has an optional `tag` column; a rule matches a good only if the good carries that tag (empty = any; an unknown tag is a load error; files without the column behave as before). Free-mode villages carry Low and Mid of every category but only goods tagged `consumer`, plus the whole `tools` category, so industrial raws skip village markets and reach the city market where processors buy. Charcoal's base demand falls from 10 to 3 (still a consumer necessity) so households leave charcoal for the smelters.
- Saves from before this change are refused with the data-hash message.
- Limits: the free-mode world still starts with random producers per node (DEC-076, DEC-069 spirit); long chains (clothes, hand tools) are not guaranteed at the start. Measured in the Task 5 report of the plan `2026-11-15-economy-step3a`.
- Impact: SYS-PRODUCTION, 02_Data_Formats, specs 2026-11-14 (both)

### DEC-136 The Rust port's C# reference is 4bf3804
- Date: 2026-11-04
- Decision: [Confirmed] The Rust port (spec `docs/superpowers/specs/2026-11-04-rust-web-port-design.md`) takes commit `4bf3804` as its C# reference. From this commit the C# simulation code is frozen; rule changes happen in Rust.
- Web turn baseline for the port (DEC-110): Chrome, turns 0 to 53 after `c4470e2`, average 1.03 s, worst 1.64 s.

### DEC-135 The state's openings keep to a cap a node; subsidised workshops spread over the core towns
- Date: 2026-11-04
- Decision: [Confirmed] Option B of PROPOSAL_SUBSIDY_CAP_2026-11-04 (removed 2026-11-09; see git history), with a cap of the subsidies' own, as the owner chose. A subsidy's yearly producer (DEC-074) opens at the node shortest of necessities where its type may stand, with a free plot (DEC-128), fewer facilities than the cap and the money for it all; a fine workshop that only a core town may hold (DEC-104) goes to the core town shortest of necessities, not always the capital. Where no node qualifies, none opens that year; the subsidy still pays output. The owner then had the same cap kept by the state's land projects (DEC-072): farmland and mines are planned only at a node with room under it. A land project planned at a node holds its place until it opens, for investment, subsidies and other land projects alike. [Draft] The cap is 24 (`state.max_per_node`), as investment's (DEC-080).
- Reason: cities held up to 45 facilities, above investment's cap of 24, because subsidies had none: 56 to 80 of their 150 openings in 30 years went to cities already at it.
- Limits: measured on seeds 1 to 3 over 30 years: the most at a node fell from 45 to 24, and all eight cities stand at 24, from 400 to 419 facilities in all. Land projects still open farms, pastures, dairies, fisheries and mines in cities, where investment builds primary producers only in villages; not changed.
- Impact: SYS-STATE-ECONOMY, SYS-PRODUCTION, 02_Data_Formats

### DEC-134 What the bubble steps left out: rent, crunches that lift rates, groups trading their shares
- Amended by DEC-152 (2026-12-22): the groups read the continent's premium.
- Amended by DEC-160 (NC22): quarterly listing and buybacks skip the facilities of joint-stock companies. Joint-stock companies do not buy back their own shares.
- Date: 2026-11-03
- Decision: [Confirmed] The parts of PROPOSAL_BUBBLES_2026-11-03 (removed 2026-11-09; see git history) that steps 1 to 6 left out, built before balancing, which the owner set for the very end.
  - [Draft] Rent (proposal section 1): a plot not under a facility, under houses, earns 30 parts per million of its node's households' yearly income (`land.rent_ppm`), split over those plots, so rent per plot rises as facilities take land and as the town earns more. A plot's fundamental value is its scarcity price (DEC-128) plus ten years of rent (`land.rent_years`). The households pay rent on the player's plots each week, as far as their coins go, into the player's deposit at the nation's bank; on their own plots they pay themselves, and a facility's plot belongs to its owner, so no rent moves there.
  - A credit crunch lifts loan rates as a rate spike does (proposal section 4, `finance.crunch_lifts_rates`).
  - [Draft] Supply and buyers (proposal section 3): each quarter, on an exchange at 1.3 or more (`share.group_list_premium_permille`) groups list what they may of their facilities' shares to the nation's households, for their own cash; at 0.8 or less (`share.group_buyback_premium_permille`) groups with cash above twice their starting cash buy back the households' shares with half of what is above.
- Reason: the owner's instruction to go on with the next step and leave balancing and measurement to the last.
- Limits: not measured. Land is not yet bought to be resold, and groups do not borrow on margin. With the shipped values a city plot's rent is about 260 over ten years and a village's about 2,700, beside scarcity prices of about 2,400 and 800: first values for the balancing step.
- Impact: SYS-BANKING, SYS-MARKETS, SYS-PRODUCTION, 02_Data_Formats

### DEC-133 The player sells short under a licence; the markets' screens
- Amended by DEC-152 (2026-12-22): licence per continent; margin, proceeds and licence deposit at a private bank's demand vault, licence fee to that bank; no company needed; the funds sell short.
- Date: 2026-11-03
- Decision: [Confirmed] Step 6 of PROPOSAL_BUBBLES_2026-11-03 (removed 2026-11-09; see git history), with the owner's condition for short selling: a licence per exchange (a nation's stock exchange, or a continent's), bought at the exchange for a fee once the player has traded there for a year and holds a deposit at its bank.
  - [Draft] The licence costs 1,000 (`short.licence_fee`), paid to the bank; it needs 52 weeks since the player's first trade on that exchange (`short.licence_weeks`) and a deposit of 5,000 at its bank (`short.licence_deposit`). Buying, selling, selling short and buying back all count as trading.
  - [Draft] A short sale borrows a facility's shares from its group, or a venture's from its households, at most 20 on one asset (`short.max_lent_shares`), and sells them to the nation's households at the price, as far as their idle money goes. The proceeds go into the deposit at the exchange's bank (the facility's nation's, or the continental exchange's), which must then hold 150% of what buying back all the shorts there would cost (`short.open_permille`); that part of the deposit cannot be withdrawn and is not collateral for loans. A group's lent shares still count as its own for control; while they are out they count against what it may list. The player pays the lender 5% of the shorts' value a year, weekly, from the deposit (`short.fee_permille`); the lender keeps the dividends it gave up only through that fee.
  - [Draft] Buying back pays the households at the price from the deposit and returns the shares. When the deposit falls under 130% of the shorts' value (`short.call_permille`), the bank calls for margin; after the call's weeks (DEC-130) it buys them all back, from the deposit, then the coins of its continent, and lends the rest as a loan.
  - The screens (`SimulationView`, `PlayerActions`): every exchange's and property market's premium, published indicators (price over the fundamental, leverage, credit growth, bank cover), phase, bursts and margin debt; the published lines; a facility's share price, fundamental and holdings; land price and plots; ventures; the player's shorts and licences; and actions to trade shares, land and venture shares, buy a licence, sell short and buy back. There is no screen drawn yet: these are what one reads and calls.
- Amended 2026-12-20 (DEC-145, spec K7 and K9a): when a facility whose shares were sold short is lost in bankruptcy, the short closes at the residual. The short seller pays the households the residual on those shares from the deposit, and the bank lends what the deposit lacks; the gain is the price at the start of that week less the residual a share, and it is recorded beside the holders' loss. The dividend on shares sold short is paid by the short seller from the deposit. A position follows a bonus issue or a consolidation by the same ratio, and `short.max_lent_shares` is read as a part of the starting count.
- Reason: the owner's choice that the player may take part in bubbles and sell short once a condition is met, with the indicators in view so a burst can be foreseen.
- Limits: NPCs do not sell short. A forced buy-back takes shares back from the households as far as they hold them; the rest of what was lent is not returned to the group. Tested on the sample, not measured over 30 years: nothing changes for NPCs unless the player sells short. The web turn was not measured.
- Impact: SYS-BANKING, SYS-MARKETS, 02_Data_Formats

### DEC-132 Trading ventures and the continental exchange
- Amended by DEC-152 (2026-12-22): ventures are on the continent's stock market.
- Date: 2026-11-03
- Decision: [Confirmed] Step 5 of PROPOSAL_BUBBLES_2026-11-03 (removed 2026-11-09; see git history). A venture is a company with no facility, based at a port with a sea route to another continent; the sample has one on each continent.
  - [Draft] Up to 3 per continent, at its ports in route order (`venture.per_continent`), 100 shares each (`venture.shares`) held by the households of the port's nation and the player. In port a venture raises its capital, 20,000 (`venture.capital`), from those households' idle money; from half of it, it buys the far port's good that sells at home for the most over its price there, by at least 20% (`venture.min_margin_permille`), as many as the far market holds and the stake buys. It pays the far traders, in their coin through the international banks, and sails for 26 weeks (`venture.voyage_weeks`); a tenth of voyages are lost (`venture.loss_permille`, a deterministic draw at departure). Home, it sells the cargo at its port as far as the traders there can pay, and once all is sold pays the profit to its holders by share (the player's part into their deposit at the port's nation's bank).
  - [Draft] Fundamental value: its cash, the cargo at cost, and two years of the profit a year holders expect (`venture.value_years`), the average of the last voyage's and the expectation before.
  - The continental exchange is a third kind of asset market (DEC-131), one per continent, at its international bank or else its seat, the continent's core town. Its households borrow from that nation's bank; what buyers expect takes in the continent's new idle money at 3% (`market.venture_idle_weight_permille` 30). A burst stops credit in every nation of the continent when the bank has lent at least a tenth of its loans on venture shares (`market.crunch_debt_share_permille`); a property market's burst follows the same rule.
  - The player buys venture shares from the households and sells them back at the exchange; they are collateral at their price and sold on a margin call or a default after shares and before land (DEC-130).
  - `agents.asset_markets` version 2 saves the continental exchanges after the rest; an older save starts them fresh.
- Reason: the owner's choice of ventures among the assets (C), the furthest from production, so their bubbles hurt production least.
- Limits: measured on six seeds over 30 years. The continental exchanges heat 12 to 17 times and burst 5 to 12 times, spread over the 30 years; none reached the banks enough to start a crunch, so the 2 or 3 crunches all came from stock bursts. Facility bankruptcies 2,200 to 2,772, population 21.4M to 22.3M. A venture's profit swings much from voyage to voyage, and so does its fundamental value. Ventures take no part in the guild's insurance or route hazards (DEC-034); their cargo is not in the cargo table. In the credit tests, whose traders start with a tenth of their coins, a venture's purchase lets the far traders pay without bills, so those tests turn ventures off. The web turn was not measured.
- Impact: SYS-BANKING, SYS-MARKETS, SYS-MERCHANTS, 02_Data_Formats

### DEC-131 Asset markets: a price over the fundamental, published indicators, bursts
- Amended by DEC-152 (2026-12-22): one stock market per continent with one premium.
- Date: 2026-11-03
- Decision: [Confirmed] Step 4 of PROPOSAL_BUBBLES_2026-11-03 (removed 2026-11-09; see git history). Each nation has a stock exchange for its facilities' shares, and each node whose households live there a property market for its land (a class's land trades at its core, DEC-104). Each market has a premium: its price over the fundamental value (a share's DEC-129 price, a plot's DEC-128 price by scarcity). Shares and plots trade at the fundamental times the premium, for the player, for groups listing shares and for groups buying a plot to build.
  - [Draft] Credit: each week the market's households pay interest at their nation's loan rate and a fifth of their margin debt a year (`market.repay_permille` 200), from their idle money; on a market not expected to fall and outside a credit crunch they borrow 0.5% a week (`market.credit_share_permille` 5) of their room under the loan-to-value of what they hold at its price (DEC-037), from the bank's spendable reserve. Above the call share (DEC-130) they pay back to the loan-to-value from their idle money, and what they cannot pay is written off.
  - [Draft] Price: each week the premium moves by 90% of the last quarter's change spread over a quarter (`market.momentum_permille` 900), by a quarter of the week's net credit over the fundamental value (`market.credit_weight_permille` 250), and back toward one by 30% a year (`market.reversion_permille` 300), at most 3% a week (`market.weekly_move_permille` 30), between 0.2 and 10. Each quarter what buyers expect is the quarter's change plus the new idle money of the market's households over its value, at 40% on an exchange and 2% on land (`market.idle_weight_permille`, `market.property_idle_weight_permille`).
  - Indicators, published each quarter per market: the price over the fundamental, leverage (margin debt over market value), credit growth over the year, and the bank's cover (reserve over loans, DEC-043; margin debt now counts as lent). [Draft] A market is heated at 1.5 (`market.heated_permille`) and bursts at 2.5 (`market.burst_permille`), or when heated and either credit shrinks with leverage above 0.6 (`market.leverage_limit_permille`) or the bank's cover is under its floor (`finance.run_cover_permille`, 0 for none). No dice: the same state always gives the same burst. A burst drops the price by 30% at once (`market.burst_drop_permille`) and turns what buyers expect to a fall; the bust ends when a quarter no longer falls.
  - Reach and events: a stock burst brings a credit crunch on its nation; a property burst only when the bank has lent at least a tenth of its loans on that land (`market.crunch_debt_share_permille` 100). A bank whose cover is under the floor has a run. The random draw of financial events (DEC-044) is set to none in the shipped data (`finance.event_chance_permille` 0).
- Amended 2026-12-20 (DEC-145, spec L3, E1 and E4): the households' margin credit comes from the nation's two private banks, from their own capital only, not from the national bank's reserve; a market's margin debt is split between the two by what each lent, and what a call cannot take back is written off against that bank's capital. There is no bank run, and the burst trigger on the bank's cover (`finance.run_cover_permille`) is removed.
- Reason: the owner's choice to go on to step 4, with bursts that follow published indicators and can be foreseen, and a reach that follows how far each market is shared.
- Limits: measured on six seeds over 30 years. Stock exchanges heat 4 or 5 times and burst 2 or 3 times, all in years 3 to 6, when groups list their shares and households first borrow on them; they heat again until year 13 but cool without bursting, and are quiet after. The 28 property markets with credit burst 39 to 48 times in all, about 1.5 each. 2 or 3 credit crunches in all, from stock bursts; bank cover stayed above 0.67. 0.2M to 0.5M of margin debt written off. Facility bankruptcies 2,038 to 2,997 (1,429 to 2,985 before), population 21.3M to 22.6M, necessities met 27% to 36% at level 3. A crunch does not lift loan rates; a rate spike is never started now. Groups do not borrow on margin; the player buys a whole facility at its DEC-114 price, not at the exchange's. The web turn was not measured; at full scale in the editor the markets take 1.3 ms a turn.
- Impact: SYS-BANKING, SYS-MARKETS, 02_Data_Formats

### DEC-130 Shares and land are pledged; margin calls
- Date: 2026-11-03
- Decision: [Confirmed] Step 3 of PROPOSAL_BUBBLES_2026-11-03 (removed 2026-11-09; see git history). The player's shares (DEC-129) and plots (DEC-128) count as collateral at their price, so the credit limit (the loan-to-value, 50%, DEC-037) rises and falls with them. [Draft] When the debt rises above 75% of the collateral (`bank.margin_call_permille`), as when shares or land fall, the bank calls for margin; after 2 weeks (`bank.margin_call_weeks`), unless the player has brought the debt back under the call, it sells shares and then land, week after week, until the debt is within the loan-to-value. Shares go back to their group as far as its cash goes, the rest to the nation's households; plots go to the node's households, one at a time at the price, so a thin market falls as it sells. The proceeds repay the loans; what is left goes to the player's deposit with the lender. An overdue loan's seizure (DEC-037) takes shares and land after the ship and before facilities, and keeps what is left, as with other collateral (DEC-039).
- Reason: the owner's choice to go on to step 3; credit on assets is what lets a rise in price feed itself and a fall force sales.
- Limits: only the player borrows on shares and land. No NPC holds them on credit: households and groups buying on margin come with step 4's demand, as does a market price apart from the fundamental one. The call is judged on all the player's loans and collateral together. Nothing in the NPC economy changed: the world's state without the new section matches the previous commit's for seeds 1 and 2 over five years.
- Impact: SYS-BANKING, 02_Data_Formats

### DEC-129 Facilities are split into shares
- Amended by DEC-152 (2026-12-22): shares trade at any branch of their continent, far shares at a unified exchange.
- Date: 2026-11-03
- Decision: [Confirmed] Step 2 of PROPOSAL_BUBBLES_2026-11-03 (removed 2026-11-09; see git history). A facility is split into shares; its group holds those no one else does. [Draft] 100 shares (`facility.shares`); the group lets others hold at most 49, so it keeps control (`facility.max_listed_shares`). A share's price is the facility's asking price (DEC-114) over its shares; no market price yet. A group feeding a facility short of working cash (DEC-097) uses its own money, then lists shares to the nation's households' idle money (the same offers as bonds), then sells bonds; state facilities list none. Each week the holders get their part of the facility's dividends, by share, taken from what its group received: the nation's households by population, the player into their deposit at the nation's bank, a group into its cash. The player buys shares from the group and sells them back at any branch of the facility's nation's bank (DEC-032), which is where the nation's exchange is for now, rather than only at the capital; the group pays only as far as its cash goes. Shares stay with a facility through bankruptcy, auction and a change of use.
- Amended 2026-12-20 (DEC-145, user 2026-12-13):
  - Shares no longer stay with a facility through bankruptcy and auction (spec K9). When a facility is seized and sold, the loan is repaid from the proceeds, the residual is paid to every holder by share, every share is cancelled, and the facility starts again with `facility.shares` shares held by the buyer. An NPC facility that its own group refills is not lost: the coins become a paid issue to the group.
  - A player's facility that goes bankrupt is auctioned like a seized one, and the player is paid the residual on the shares they hold; a family of the node no longer takes it for the cost of refilling its cash.
  - A share's price takes the loans against the facility off the asking price, and is at least 1 (K3a). The asking price itself is unchanged.
  - Listing shares for working cash becomes a paid issue of new shares, and in a paid issue of facility shares the player, if a holder, has the first refusal in proportion, as a right that lapses at the end of the next turn (K4, K4a). The limit of 49 shares becomes 49% of the shares outstanding (`facility.max_outside_permille`).
- Amended 2026-12-27 (user): the player's sale of shares goes on to the households. The group buys first, as many whole shares as its cash pays for at the share price; what it cannot pay is offered to the households of the facility's nation at the same price, by the path of a forced sale (DEC-130), out of what they offer that week. What nobody takes stays with the player; no order stands for a later week. The preview names the shares each side takes and the coins; a sale of which nobody can pay one share is refused. The group's own listing and buying back (DEC-134), forced sales and venture shares are unchanged.
- Amended by DEC-160 (NC22): facilities of a joint-stock company do not list shares or make paid issues. The facility’s 49% outside-holding limit does not apply to the company’s own shares.
- Reason: the owner's choice to go on to step 2.
- Limits: households hold shares as a nation, not by node or quintile; their dividends reach the quintiles by income share (DEC-115). No price moves and no speculation: those come with steps 3 and 4.
- Impact: SYS-PRODUCTION, SYS-BANKING, 02_Data_Formats

### DEC-128 Land: plots per node, needed to build
- Amended by DEC-161 (X2). After any closure the plot can be sold for the former owner and used for a new workshop.
- Date: 2026-11-03
- Decision: [Confirmed] Step 1 of PROPOSAL_BUBBLES_2026-11-03 (removed 2026-11-09; see git history), which the owner chose with its assets (facility shares, ventures, land), bursts by published indicators that can be foreseen, reach by how far a market is shared, the player taking part and selling short under a condition, and new stock and property markets. Each node has plots; a facility stands on one, the player may hold some, and the node's households hold the rest and sell them. [Draft] 40 plots in a city and 12 in a village (10 at higher levels), never fewer than the facilities standing there at the start (`land.<level>.plots`). A plot's price is a value by level (city 1,500, village 500) times all the plots over those the households still sell (`land.<level>.value`), so it rises as land gets scarce. A group founding a facility needs a free plot and pays its price with the building, to the households; a subsidised state producer pays it from the reserve; a state land project opens a new plot. The player buys and sells plots where they stand, from and to the households there, at the price. A facility keeps its plot when it changes hands.
- Reason: the owner's choice, to start the bubble work with land, measured before any speculation.
- Limits: no rent yet, so land earns nothing and its price follows only scarcity. A closed facility (DEC-120, off) keeps its plot. In the sample, cities reached 58 facilities by year 30 although investment caps a node at 24 (`investment.max_per_node`): not looked into.
- Impact: SYS-PRODUCTION, SYS-MARKETS, 02_Data_Formats

### DEC-127 The rich pay alms, spend with their wealth, and pay a tax on luxuries
- Amended by DEC-162 and DEC-163. The fourfold cap applies to the wealth factor alone. The pace then scales the luxury share of High and Best demand. Within the weekly 2% limit, ordinary alms come first. A temple can receive at most the unused allowance, 5 permille of top-fifth holdings or the space in its chest, whichever is least.
- Date: 2026-11-03
- Decision: [Confirmed] DEC-115's 80% income share stays. Directions B and D of PROPOSAL_REDISTRIBUTION_2026-11-03 (removed 2026-11-09; see git history), and luxury purchases carry a tax. Alms: what the lower quintiles of a node cannot pay of their fifths of the week's necessities, its top quintile pays. Wealth: luxury demand grows with what the top quintile holds. Tax: what households pay beyond the week's necessities pays a share to the state. [Draft] Alms up to 2% of the top's holdings a week (`households.alms_permille`), taken from whoever holds money as the settlement does (DEC-115). Luxury demand +100% for each year of the node's income the top holds, at most four times (`households.luxury_wealth_permille`, `households.luxury_wealth_cap_permille`). The tax is 10% of what households pay beyond the week's deliverable necessities (`households.luxury_tax_permille`), to the nation's reserve, or the continent's international bank outside any nation; the traders get the rest.
- Reason: the owner's choice. Every coin a node earns is split 80% to the top again, so only money sent to the lower quintiles directly reaches them; in the trial, villages were fed and population rose by 0.6 to 1.1M, while level 3 did not move as its markets lack goods.
- Limits: the wealth multiplier applies where markets price household demand; the forecast, made-to-order and merchants' household needs still read the plain luxury weight. The tax is reckoned on the week's deliverable necessities, not on each good.
- Impact: SYS-MARKETS, SYS-BANKING, 02_Data_Formats

### DEC-126 Necessities follow a constant-elasticity curve
- Date: 2026-11-03
- Decision: [Confirmed] Each quintile buys necessities in proportion to (price / anchor) to the power of minus its elasticity (DEC-112's 0.6, scaled per quintile), instead of the straight line of DEC-048. Hungry households keep buying as prices climb. [Draft] Up to the cap below the anchor, as before, and nothing from five times the anchor (`demand.necessity_choke_permille`), which keeps a good nobody supplies from climbing without end. Luxuries keep the straight line. Computed in integers (log2 and 2^x in fixed point), the same on every platform.
- Reason: the owner's choice of direction C in PROPOSAL_SHORTAGE_AUCTIONS_2026-11-03 (removed 2026-11-09; see git history). The proposal's C (normalise the quintiles) was already in (12dc576); what starved level 3 was the line: at 0.6 it reaches nothing at 2.67 times the anchor, and level 3 prices stood at about three times. On the new curve households take about half at three times the anchor.
- Limits: at ten times the anchor an unsupplied good went past 20 times its base price within three years, as prices step 15% a week before demand stops; hence five.
- Impact: SYS-MARKETS, 02_Data_Formats

### DEC-125 A facility taken over after a bankruptcy may change its use
- Date: 2026-11-03
- Decision: [Confirmed] A facility that another owner took over after a bankruptcy may change its use. [Draft] Taken over means won at the bank's auction, by the player or a local family, or passed to a family from a ruined player; an NPC group that keeps its facility under a new manager has taken nothing over. The use changes once, to any type a group could found there (DEC-096, DEC-104; primary producers only in villages), at level one, for half the new type's value (`facility.repurpose_cost_permille`), paid to the builders of the node. The player does it with a command; an NPC owner weighs it at the year's investment against growing and founding, for what the new use earns over the old.
- Reason: the owner's instruction. A bankrupt facility otherwise goes on making what ruined it.
- Limits: the warehouse, cash and books stay as they were. A change of use is weighed only by the group that owns the facility, at its node; since 2026-12-27 by every family that holds one there, seated in the town or elsewhere (DEC-080).
- Impact: SYS-PRODUCTION, SYS-BANKING, 02_Data_Formats

### DEC-124 Merchants sell necessities to households first
- Date: 2026-11-03
- Decision: [Confirmed] Direction A of PROPOSAL_TRADER_COINS_2026-11-03 (removed 2026-11-09; see git history). An arriving group sells necessities to the households first, paid from their cash at the price; the rest of the load goes to the market's traders as before (DEC-061). [Draft] The households take what they wish for this week at the price that their own stores, the stock and this week's supply do not cover, as far as their cash goes; the goods go to their stores (DEC-117), which they eat first. Groups judge a market worth the trip when such households hold the price of a lot. Only at home on the group's continent. `merchants.sell_to_households`.
- Reason: necessities piled up at half price where they were made while another level starved at three times the price with coins in hand; merchants could not be paid there, as the traders' coins fill only when households buy.
- Limits: market modifiers are left out of the households' wish. What households pay merchants does not enter their year's spending records.
- Impact: SYS-MERCHANTS, SYS-MARKETS, 02_Data_Formats

### DEC-123 Traders owe on bills no more than the coins they hold
- Date: 2026-11-03
- Decision: [Confirmed] A nation's traders may owe on bills, in all, no more than the coins they hold, besides the weeks of households' wishes of DEC-097.
- Reason: over two years traders were given 740,000 to 880,000 of bills and paid about 5%; 450,000 to 620,000 were protested (three seeds). Their coins came to 0.3 to 0.4% of what they owed, so the bills sold on the market of DEC-122 for about 2% of face.
- Limits: six seeds, 30 years: bills are paid (none protested in two years), 20.0M to 20.5M people at -0.26 to -0.38% a year, against 18.7M to 19.4M before. But merchant failures over 30 years nearly doubled (7,352 to 8,550, against 3,918 to 5,352), and by year 20 no group has a cart or wagon. Groups now find fewer traders who can pay.
- Impact: SYS-BANKING

### DEC-122 Groups in the red sell their bills; loads leave two weeks of upkeep
- Date: 2026-11-03
- Decision: [Confirmed] A merchant group below zero sells the bills it holds on a bill market, so that a group owed more than it owes is not ruined waiting for them. A bill sells below its face, at a price that follows whether it can be collected. A group buying a load keeps at least two weeks of upkeep in coins. [Draft] The buyers are the households of the owing nation, from the idle money they offer for bonds (DEC-097); they then hold the bill and collect its face. The price is the face as far as the traders' coins cover all bills they owe, less 15% (`credit.bill_sale_discount_permille`). The group sells bill by bill until it is out of the red; what buyers do not pay for stays with it. Reserve weeks: `merchants.reserve_upkeep_weeks`.
- Reason: bills fall due in 8 weeks and a group fails after 5 weeks below zero. Over two years, 25 to 39% of merchant failures held bills, almost all worth more than the group's debt, 210,000 to 260,000 coins of face in all (three seeds). Groups spent all their cash on a load, so one slow sale put them below zero. Nearly every group failed within three years, and its vehicle went with it.
- Limits: only households buy, not groups or banks. A holder's share is rounded down by node, as in bond sales, so a few coins of face can stay with the group.
- Impact: SYS-BANKING, SYS-MERCHANTS, 02_Data_Formats

### DEC-121 Each capital class starts with its vehicle
- Date: 2026-11-03
- Decision: [Confirmed] The top class starts with a wagon, the average and most common classes with a cart, and the class with the player's start on pack animals. Vehicle shares by chance at the start are gone. A group replacing a bankrupt one still starts on pack animals, as the old group's vehicle was sold.
- Reason: the user's instruction, after DEC-119 left vehicles and capital unlinked.
- Limits: a group of 100 coins starts with a cart it cannot afford to replace once worn.
- Impact: SYS-MERCHANTS, 02_Data_Formats

### DEC-120 Losing facilities close, switched off for now
- Amended by the user's two decisions of 2026-12-23: the unsold goods of a facility that closes go to its owner, and so does its cash. Amended again on 2026-12-24: holders outside the group get their part of that cash by their shares.
- Date: 2026-11-03
- Decision: DEC-065's closure is built and off (`facility.close_loss_years` 999). [Draft] A group's facility with two losing tax years in a row closes: level 0, the row kept, no reopening or sale. [Confirmed] What it holds goes to its owner, the group: its goods (on the market, in its stores) under the group's name, its cash as a last dividend, split by shares as every weekly dividend: holders outside the group get their part, the group the rest and the rounding (DEC-129). The holders get no part of the goods. [Confirmed, user 2026-12-24] A farm with a crop in the field (DEC-153) does not close at once: it stops sowing, brings the crop in and sells it, and closes in the week the crop is in. [Draft] A profit in between does not take the closing back; a sale or a seizure does, as the new owner decides anew. If it is not free to close that week, it waits for the year's end like any other, still without sowing. Then every share and short sale of the facility ends without another payment; a short seller owes the dividend on the shares sold short and keeps the proceeds. If the cash is zero or below, the holders get and pay nothing. A facility without a group leaves both to the households of its node. [Draft] The owner pays in what the facility lacks if its cash is below zero; if the owner cannot, or anything is still tied to the facility (a loan, a bill, an open contract), the closing waits for the next year's end. Player, bank-held and state facilities and those with a loan stay open.
- Reason: at 2 years, about 90% of facilities close within 30 years (38 to 43 of about 450 to 510 left open, three seeds); at 3, 5 and 10 years 42 to 90 are left. With closure off, 278 of 348 private facilities had lost money ten years running at year 30 (seed 1), and few go bankrupt. The losses come first.
- Limits: why facilities lose money has not been examined. A closed row stays in the table.
- Impact: SYS-PRODUCTION, 02_Data_Formats

### DEC-119 Merchants start in four classes of capital
- Date: 2026-11-03
- Decision: [Confirmed] Merchants start in four classes, by what merchants earn at year 20: top, average, most common, and the same start as the player. [Draft] The values are coins held at year 20, three seeds, closure off, since a year's income averaged -585 to 546 and its mode was near zero: top tenth 9,500, mean 1,800, mode 100, player 500. Shares 10/30/40/20%, drawn from the seed and the row, whatever the node. A replacement after bankruptcy starts in its group's class. Capital by node level (5,000 to 1,000) is gone.
- Reason: the user's instruction, as a group with a wagon and one on foot at the same level started with the same money.
- Limits: six seeds, year 30: 18.77M to 19.42M people, -0.36 to -0.43% a year; the classes' averages draw together but keep their order at the top. At year 20 before this change almost no group had a cart or wagon, against 50% at the start, so vehicles and capital are not linked here. Year 20 was measured on the old start.
- Impact: SYS-MERCHANTS, 02_Data_Formats

### DEC-118 Only villages grow food at home; preserved food
- Date: 2026-11-03
- Decision: [Confirmed] households make food at home only in rural nodes (village level); a node judged a city makes none. [Confirmed] A new category, preserved food, holds dried and pickled foods: they do not spoil, take less room and are worth more than fresh food, and households can make them too. [Draft] Pickled vegetables (price 14, size 2) and dried beans (price 13, size 2), base demand 4 each, 10 units per thousand villagers a week at home, and new facilities pickler and bean_dryer. Traders' unpaid surplus of preserved food waits at home instead of spoiling.
- Reason: the user's request.
- Limits: home preserving uses no fresh food. Six seeds, year 30: 21.8-22.3M people, +0.11 to +0.15% a year, no falling year; necessities met 16-18% and 61-78% in the two levels measured (28-36% and 56-71% before), the lower level now under the 17% where numbers start to fall; failures 0-222. Then the user had `households.growth_response_permille` restored to 20 (base growth stays 10), leaving necessity supply for later: 19.2-19.8M, -0.31 to -0.45% a year and falling at year 30, supply 16-18% and 61-100%, failures 0-208. This reverses the softening in DEC-115 and the DEC-112 goal is not met for now.
- Impact: SYS-MARKETS, 02_Data_Formats

### DEC-117 Households grow some of their own food
- Date: 2026-11-03
- Decision: [Confirmed] households produce necessities at home, like the crops and animals of medieval homes: low output, in proportion to population, and what they do not need goes to market. [Draft] Beans and vegetables 40 and cheese 10 units per thousand people a week (`home_output` in goods.csv), in the lowest grade the market carries. They eat it before buying, free of budget; the surplus sells at the traders' offer, what traders cannot pay for spoils, and nothing keeps to the next week.
- Reason: the user's request, as the poorest quintile could not pay for necessities under DEC-115.
- Amended 2026-11-16 (economy-flow spec 12.2): [Draft] the surplus no longer sells to the traders for float coins, and nothing spoils or waits at home. It goes into the market's stock as a consigned share owned by the node's households, and the float pays nothing on arrival. When units sell out of the cell, consigned units go first: the buyer pays as before, the float pays the node's households the trader offer (price less the spread) for those units and keeps the difference. This stops the float draining to 0 by week 5. The consigned share is saved per cell.
- Limits: a surplus in one grade does not feed wishes for another. Six seeds, year 30: 21.9-22.1M people, +0.19 to +0.24% a year, no falling year; necessities met 28-36% and 56-71% in the two levels measured (26-27% and 46-53% before); failures 0-225. Output does not vary by season, land or town size.
- Impact: SYS-MARKETS, 02_Data_Formats

### DEC-116 Continental goods, and licenses to trade across borders
- Date: 2026-11-03
- Decision: [Confirmed] spice, silk, fur and amber are called continental goods; 'special goods' means only what DEC-021 licenses. [Confirmed] Trade between nations and between continents needs its own license, apart from the licenses for goods. [Draft] The nation a load leaves issues it, for a year, at its core towns: 300 coins between nations, 1,500 between continents. An empty cart crosses freely. Half of merchant groups hold each, picked from the seed; a group may always go home.
- Reason: the user's ruling on C35, and the user's request for a separate license.
- Limits: continental goods themselves still need no license. Aggregate flows, used only away from the player when `lod.mode` is not 1, ignore this license. The sample world has one nation per continent, so the license between nations on one continent has not been played.
- Impact: SYS-LICENSES, SYS-MARKETS, SYS-MERCHANTS

### DEC-115 Households hold and spend by income quintile
- Date: 2026-11-03
- Decision: [Confirmed] household cash is split by income quintile in each node. [Draft] Node cash stays the total; each turn income since the last settlement goes by income share (2/3/5/10/80%), spending falls first on each quintile's fifth of the necessities, the rest on whoever holds money. Each quintile wants a fifth of the necessities and buys luxuries with what is left.
- Reason: the user's ruling on C33 and DEC-061.
- Limits: all income shares alike, wages and dividends. Two seeds, year 30, with DEC-116: 15.2-15.4M people, -0.84 to -0.90% a year and still falling, necessities met 27-28% in one level and 51-53% in the other measured, which breaks the DEC-112 goal of growth within 20 years. With shares 5/9/15/23/48%: 17.1-17.4M, -0.15 to -0.27%, still falling. The user kept the 80% share, so growth was softened instead: `households.base_growth_permille` 10 (was 5), `households.growth_response_permille` 12 (was 20). Numbers fall only below 17% of necessities met, so growth says little about how well a town is fed. Six seeds, year 30: 20.8-20.9M people, +0.15 to +0.17% a year, no falling year; necessities met 26-27% and 46-53% in the two levels measured; failures 0-238.
- Impact: SYS-MARKETS, 02_Data_Formats

### DEC-114 A facility's price follows its earnings
- Date: 2026-11-03
- Decision: [Confirmed] A seller's price follows what the facility earns, by the user's choice. [Draft] It asks the facility's value, two years of weekly earnings at today's nearest prices, offer basis, and its cash. Losses count as zero.
- Reason: closes the price part of C17: a wheat farm paid for itself in about five weeks.
- Limits: two years is unmeasured. At anchor a level one wheat farm asks about 63,000 against 500 starting coins, so early play may change; the first purchase may now need a loan or trading. Warehouse overflow still sells against the whole float. Prices are read when asked and can move before a queued order applies, when the order is refused.
- Impact: 04_Roadmap

### DEC-113 The player acts on the spot and on the same terms
- Date: 2026-11-03
- Decision: [Draft] Buying a facility, bidding at auction and founding a company need the player standing there, not travelling, like every other act on a place. The state does not sell its facilities until privatization (P12c). During a bank run, paying from a deposit is held to the same share and once-a-week limit as a withdrawal (DEC-044). Insurance refunds cargo only, since its premium is on the cargo, as for merchants. An owned ship docked at the player's node sets how much the load may hold (DEC-034); a load too big for the cart can then leave only by ship. Guidance axes and control modes outside their range are refused.
- Reason: step 6 of [META_2026-11-02](reviews/META_2026-11-02.md) (C05, C06, C07, C16, C17), at the user's request. That report lists presence, the ship and insurance as the owner's to decide; these are Claude's choices following the rules already there, and easily changed.
- Limits: the asking price was unchanged here (see DEC-114). A warehouse overflow still sells against the whole float. No golden hash changes, since those runs issue no player commands.
- Impact: SYS-ROUTE-HAZARDS, SYS-INVENTORY, SYS-BANKING, SYS-INTEREST-GROUPS

### DEC-112 The margin reaches decisions and recipes; people grow below full supply
- Date: 2026-11-03
- Decision: [Confirmed] Direction A of PROPOSAL_STEP5_2026-11-03 (removed 2026-11-09; see git history): the 25% margin stays. Group payout 50%. Starting income as documented: 0.3 / 0.3 / 0.3 / 0.5 / 2.0 coins. Necessity elasticity from real cases. Population turns to growth within 20 years, with a gentler rule. [Draft] The numbers that carry these out: output is valued at the traders' offer in investment, working cash, input bids and aids, and seized cargo and contract deliveries are paid the offer. Seven processing recipes and the copper smelter give more per input, so every recipe pays at anchor prices, which a test holds. Necessity elasticity 0.6, as the mean over quintiles, where the old curves acted as about 0.97. Population change is base +0.5% a year plus 2% of the supply gap (was 0 and 4%), so it breaks even at 75% of necessities met.
- Reason: the user's choices. Elasticity sources: cereals 0.60 ([Andreyeva, Long and Brownell 2010](https://pmc.ncbi.nlm.nih.gov/articles/PMC2804646)); cereals 0.61 in low-income and 0.43 in high-income countries, poorer households hit hardest ([Green et al. 2013](https://pubmed.ncbi.nlm.nih.gov/23775799)). The game's households are poor, so the upper figure. These are modern studies: whether pre-industrial grain was more inelastic is debated ([Barquin 2005](https://ideas.repec.org/a/cup/reveco/v23y2005i02p241-267_01.html)), and no historical figure was confirmed.
- Results, sample map, year 30, six seeds: people 19.5M to 20.5M, growing 0.24 to 0.46% a year; the last falling year is 10 to 14 in every seed. Necessities met: cities 73 to 85%, villages 114 to 130%. Groups 2.2M to 5.7M, households 11.2M to 15.6M. Three seeds to year 60: 21.3M to 22.8M.
- Limits: failures over 30 years range from 0 to 77 by seed, wider than before. Cities stay below the 90% first proposed, which the user did not set as a target. At year 60 one seed has growth near zero and cities at 67%. Inflation (C22) is untouched.
- Impact: SYS-MARKETS, SYS-INTEREST-GROUPS, 02_Data_Formats, 04_Roadmap, Sample config, recipes

### DEC-111 Loading is one guarded step; lost warehouses stay claimable; defense buys from thin stock
- Date: 2026-11-03
- Decision: [Draft] A load is atomic through the rebuilding of derived state: a failing listener restores the previous state and rebuilds from it. A save with the player off the map is refused. Directories, money totals and the week's bond offers do not outlive a load. Loading leaves bank-held facilities without an owner, and a family founded for an older save is staked by the households. A later operator's failure keeps the player's warehouse claim; an NPC buying a facility seized from the player starts one, and the player buying it back ends it. A defense purchase carries the part of a unit a cell did not reach to the next cell, within what the nation has to spend.
- Reason: the user asked for steps 3 and 4 of [META_2026-11-02](reviews/META_2026-11-02.md) (C08, C11, C12, C15, C40). The stale bond offers and the claim running on after a buy-back were found while fixing them. Before this, a nation whose purchase came to under a unit per cell bought nothing.
- Limits: all eight golden hashes change, from the defense purchase. Its effect on balance was not measured apart from the rest. With stock even across cells the carried units can fall on the cheaper goods: a test nation spent 78% of its share, never more than all of it.
- Impact: SYS-STATE-ECONOMY, SYS-BANKING, 00_Architecture, 04_Roadmap

### DEC-110 One second a turn on a web build, with everything computed
- Date: 2026-11-02
- Decision: [Confirmed] The target is one second a turn on a web build. Every node and agent is computed: the budget is not reached by aggregating nodes or by cutting what merchants weigh, because lumped calculation stops the system working as intended. The web joins the platforms. [Draft] Speed-ups keep the results, so golden hashes stay; `FullScale_ShippedRules_StayWithinTurnBudget` tests the shipped rules through a new year, and `TurnBenchmark` measures a real web player.
- Reason: the user's instruction. The scale test had measured code defaults, not the shipped game.
- Limits: met on the development desktop only. A web player in Chrome over turns 0 to 53 averages at most 0.49 s a turn, worst 0.84 s over two runs (turn 26), new-year turn 0.77 s, with every golden hash unchanged; at the decision it averaged about 5.2 s, worst 11.3 s. Later turns and weaker devices are unmeasured, and the margin is about 16%. The Editor averages 0.63 s, worst 1.17 s: it runs slower than the web player here, so its scale test still fails against the same one second and does not show whether the target holds. The shipped config has 4,460 merchant groups on the full-scale map, against 9,250 in the target table.
- Impact: 00_Architecture, 01_Overview, INDEX, 01_Extension_Guide, 05_Refactoring_Standards, 04_Roadmap

### DEC-109 Fixes from the meta-analysis: defense purchases, bank-held facilities, old-save cash
- Date: 2026-11-02
- Decision: [Draft] Defense purchases pass through the turn's supply into its demand like every other purchase, so the goods leave once. A facility held by the bank counts no weeks toward bankruptcy; its sale settles any arrears. The old-save migration marks unset facility cash with a value no facility can reach, so a real cash of -1 survives loading.
- Reason: reproduced defects C01, C03 and C02 of [META_2026-11-02](reviews/META_2026-11-02.md), fixed at the user's request.
- Limits: all eight golden hashes change, from the defense fix. Its effect on balance was not measured, and roadmap balance figures predate it. Related C11 and C12 are not fixed.
- Impact: SYS-STATE-ECONOMY, SYS-BANKING, 04_Roadmap

### DEC-108 Refactoring follows published standards, and tests enforce them
- Date: 2026-11-02
- Decision: [Confirmed] Refactoring is checked against standards from outside the project, and enforced. [Draft] The standards are Fowler's definition (behaviour unchanged, small steps) and the default limits of Sonar's and Microsoft's rules, in 05_Refactoring_Standards. `CodeStandardsTests` fails on a method or file over a limit, a duplicated block or an unused private method; `GoldenRunTests` fails when a seeded run's saved state changes by a byte, so a change meant to alter the simulation records new hashes in the same commit. Exemptions need a reason in the test, and none are in use.
- Reason: the user's instruction. The code had 48 methods over the cognitive limit, the worst at 113 against 15.
- Limits: the check reads source without a compiler and can differ from the real analyzers on unusual syntax. The golden hashes change with every rule or data change, which is the point, and costs a line in those commits. Bugs found while refactoring were left in, as a refactoring changes no behaviour.
- Impact: 05_Refactoring_Standards, 01_Extension_Guide, 04_Roadmap

### DEC-107 Fixes from the code review: what counts as income, and who pays
- Amended by DEC-152 (2026-12-22): the player's share income (gains on closing, dividends) is taxed at the year's income tax.
- Date: 2026-11-02
- Decision: [Draft] A company's taxed profit leaves out loans and their repayment, interest included (so interest is not deducted), and what its owner or association puts in or takes out. The player cannot withdraw the tax on a facility's profit so far. Savings migrants carry are no income of the households on either end. A family set up to take over an asset (an auction with no winning bid, a player's lost facility) starts with the coins of the households around. A subsidised workshop's family and guild are placed where it stands. A group abroad counts in its home continent's money total. Seizures and winning bids draw only on the deposit coins the bank still holds, and a nation keeps its roads from its reserve less the player's deposits. Only auctions for the player's own loan count against seizing more of its facilities. Buying an NPC facility costs at least its value plus the cash it holds. Forced trips (DEC-106) go by the trip's full fee and tolls, a group that cannot pay them stays where it is, and groups remember the markets they have been to, so the "market it does not know" rule works with rumors off. A save without a section for every component loads only into a newly built simulation, and a section not read to its end is refused.
- Reason: findings of the code review, fixed at the user's request.
- Limits: a group too poor for any trip stays idle, the exception DEC-106 now states. Interest paid is taxed as profit. A running game can no longer load a save from before a section existed. Whether the state's own facilities can be bought is unchanged.
- Impact: SYS-STATE-ECONOMY, SYS-BANKING, SYS-MERCHANTS, 00_Architecture, 02_Data_Formats, 04_Roadmap

### DEC-106 Every merchant acts each turn
- Date: 2026-11-02
- Decision: [Confirmed] every merchant group must take at least one action each turn, except a group too poor for any trip, which stays idle (confirmed by the user 2026-11-03). [Draft] Selling, buying or travelling counts. A group that did none sets off: to a market it does not know if it can, else by the cheapest fee within its range and continent, paying the trip's costs. Only automated groups run this; a group under manual control is the player's to move.
- Reason: the user's rule.
- Limits: forced trips cost money: failures rise to 4.8% from 3.5%, three seeds, year 30. Supply and people do not clearly change.
- Impact: SYS-MERCHANTS, 02_Data_Formats

### DEC-105 Nothing is built on a class
- Date: 2026-11-02
- Decision: [Draft] state projects, subsidies and investors build only at towns and villages. A state project had put a mine on a region node, whose upkeep left coins with no people.
- Reason: fixing the coins left at region nodes, at the user's request.
- Impact: SYS-PRODUCTION

### DEC-104 Classes hold no market; core towns take them on and carry five roles
- Date: 2026-11-02
- Decision: [Confirmed] continents, nations and regions are classes only: their markets, people and routes move to their core towns. Core towns carry administration, finance, trade, infrastructure and workshops. [Draft] Details: a core takes its classes' people, producers and groups, and their demand per head, the continent's excepted. Wages per head +10% and demand +5% per point of strength. Bank branches and license sales stand only at cores; prices at cores are known to all merchants; roads touching a core are kept first; smithies, coppersmiths, cartwrights and wagonworks stand only at cores, while food and clothing workshops stay in every town. Strength: continent 3, nation 2, region 1. [Confirmed] A town that is core of several classes takes the highest (user's choice after comparing both); [Draft] stacking stays a config option, off.
- Ruling, 2026-11-03: [Confirmed] bank branches and smithies stand only at core towns, over DEC-032 and DEC-069.
- Reason: the user's instruction. The user had the two strength rules measured and chose the highest.
- Limits: people fall 0.29% a year at year 30, against 0.13% before, and core towns are less well supplied than ordinary ones.
- Impact: 00_Architecture, 02_Data_Formats, SYS-BANKING, SYS-LICENSES, SYS-PRODUCTION, SYS-MERCHANTS, SYS-INFRASTRUCTURE, sample map_nodes.csv, map_routes.csv, market_profiles.csv, facilities.csv

### DEC-103 Continental goods are no necessity
- Date: 2026-11-02
- Decision: [Confirmed] the continents' continental goods (called special goods until DEC-116) sit between semi-necessities and luxuries and are never necessities, and a wide price gap while they are scarce abroad is expected. [Draft] All four stay in the luxury class at every grade, because the semi class counts part of a good as a necessity.
- Reason: the user's instruction.
- Impact: SYS-MARKETS; goods.csv unchanged

### DEC-102 The player trades bonds only
- Date: 2026-11-02
- Decision: [Confirmed] bonds are the only credit open to the player; bills are closed to them, against abuse and error. [Draft] The player buys new bonds of the state or of a group based in the nation at that nation's bank, within the issuer's debt limit and not in a credit crunch; the coins go where a sale's would. They sell at face to those with idle money that week, as far as those offer. What bonds pay goes to the player's account with that bank. Traders never pay the player's merchant groups or facilities in bills. The player's own group cannot be dealt with.
- Reason: the user's instruction.
- Impact: SYS-BANKING

### DEC-101 Nodes are classes with one core node
- Date: 2026-11-02
- Decision: [Confirmed] nodes are classified large to small: continent, nation, region, city, village. Each class has one core node, where its seat stands, such as a capital or city hall. [Draft] A core is a town or village inside the class, named in the `core` column of map_nodes.csv, or else its first town. A town or village is its own core. What a core does is not decided (Q-043): for now it is only recorded, and nation and region nodes keep their own markets and people.
- Reason: the user's instruction; the weight of a core is to be discussed separately.
- Impact: 00_Architecture, 02_Data_Formats, sample map_nodes.csv

### DEC-100 Every node is detailed in play
- Date: 2026-11-02
- Decision: [Confirmed] the game calculates every node in detail; the mode around the player is no longer used. `lod.mode` defaults to 1. [Draft] The aggregate code stays for now, and some tests use it.
- Reason: the user's instruction.
- Impact: 00_Architecture, 02_Data_Formats, sample config.csv

### DEC-099 Merchant spending, loss aversion and price cover
- Date: 2026-11-02
- Decision: [Draft] merchants' spending is counted by item. Loss aversion is by personality: cautious 3, normal 2, bold 1. A group counts a trip's upkeep and expected losses when it chooses a load. It buys the policy first and hires guards for what it still fears, coins at risk included. As a hedge it may buy price cover from the bank at its destination: for 0.8% of a load's offer the bank makes up a sale below 90% of that offer, as far as 10% of its spendable reserve goes in a week. It buys when the 6% chance it expects, weighted by its aversion if a 15% fall would mean a loss, beats the fee. Not abroad.
- Reason: the user asked what merchants spend, for an algorithm that spends less, and for hedges following loss aversion. The details are Claude's proposal.
- Limits: this does not make merchants' spending clearly smaller. Protection and theft come to 819k a year, 6.9% of sales, against 792k, 6.3%; the mix moved to policies. The largest costs are goods at 41% and wages at 28%, and wages are paid out of cash above a buffer, as households' income. Price cover is little used, at 6k of fees and 5k of claims a year.
- Changed by: DEC-159 (the expected chance of a fall comes from the real weekly change of the good's price in the nation, no longer a fixed 6%)
- Impact: SYS-MERCHANTS, SYS-BANKING, 02_Data_Formats, sample config.csv

### DEC-098 Traders keep a margin and spend what they do not need; far flows pay their carriers
- Date: 2026-11-01
- Decision: [Confirmed] traders pay any seller the price less 25% (first 30%; the user asked to adjust it, and at 30% bills nearly stopped): merchants, producers and the player. Buyers still pay the price. A float above eight weeks of households' wishes pays 2% a week of the excess to the nation's households. Aggregate flows pay their whole margin as wages at the origin, out of the float. This changes the selling side of DEC-006 and DEC-028, which paid sellers the current price.
- Reason: Claude's proposal, under the user's instruction to analyze the remaining problems and act on them; the user confirmed the margin of 25%.
- Causes found. With every node detailed, producers and merchants were paid about 4M a year more than households paid for the same goods, and banks covered the gap through protested bills. Stock is not the cause, growing only 0.2M a year. A seller was paid the price standing before its load arrived, and households paid the lower price after, and traders had no margin to cover that. Around the player, aggregate flows took no margin and paid no wages, so traders kept the whole gap between village and city prices and held 6-7M idle while households held 1.3-1.6M.
- Limits: the margin has a narrow range. At 25% 10% of bills are lost, at 30% 2-15%, and at 35% bills stop and floats swell to 7.8M while groups fall to 3.6M. Around the player cities remain short of money, with a week's budget of 86-94k against 111-124k of necessities, and floats still hold about 6M; a lower keep or faster payout sends the coins to facilities and groups, not to cities.
- Impact: SYS-MARKETS, SYS-MERCHANTS, SYS-PRODUCTION, SYS-INVENTORY, SYS-BANKING, 02_Data_Formats, sample config.csv

### DEC-097 Bills of exchange, government and corporate bonds
- Date: 2026-11-01
- Decision: credit widens to bills, government bonds and corporate bonds, among NPCs. The player has no credit commands yet.
- Reason: the user's decision. Traders' money was the largest limit found, and idle money sat with nation and village households.
- [Draft] Bills. A nation's traders who cannot pay give a bill for the rest of a merchant's sale, due in 8 weeks, up to 8 weeks of what households wish to buy, less what they already owe. The bank pays the seller the face less 2% as far as it has coins above half its reserve target; otherwise the seller holds the bill. Due bills are paid from at most 25% of the float a week. A bill 26 weeks overdue is protested and the holder takes the loss. Bills apply at home only, and producers do not take them (`credit.bill_producers`, off).
- [Draft] Government bonds. A nation whose towns fall short of necessities sells bonds up to that shortfall, up to 30% of its share of the coin supply, and pays the towns with the coins. 4% a year, paid off over 20 years from the bank's spendable reserve. It sells none while it is behind on its bonds or in a credit crunch.
- [Draft] Corporate bonds. A group feeds a facility short of 4 weeks of working cash, if its output is worth more than its inputs: from its own money above its starting cash, then from bonds, up to 50% of the value of its facilities. New facilities may be part paid the same way. 7% a year, paid off over 10 years. A group 26 weeks behind defaults and its holders lose what is left.
- [Draft] The lower bond limit for a founded company is 25% of its facilities' value (`credit.limited_debt_permille`). The 50% limit (`credit.company_debt_permille`) applies when members with unlimited liability hold at least 25% of the founding stake by base value (`company.unlimited_part_permille`). Estates do not count toward that share. A company above its limit keeps repaying on schedule and issues no new bonds (DEC-160, NC27).
- [Draft] A founded company uses a family's starting cash as its reserve for ordinary help and investment. One behind on a debt or stopped keeps no reserve. Before a working facility is seized, its open company may spend the whole reserve to rescue it, even with a loan. It must cover the full shortfall, any loan payment due and any cost of consolidating shares before any money moves. The rescue and loan payment are capital movements and leave the year's profit intact (DEC-160, NC10 and NC25).
- [Draft] A founded company winds up when it loses its last working facility. Once only coins remain and its hires have ended, it pays senior debts, redeems bonds at face plus accrued interest and pays capital debts. A shortfall means bankruptcy. In bankruptcy, interest stops and the company sells its property. Unpaid claims end only after the creditors have received the proceeds and any contributions from members with unlimited liability (NC11, NC13).
- [Draft] Holders. Households offer 0.5% a week of their cash beyond 26 weeks of spending, and groups 0.5% a week of their cash beyond twice their starting cash.
- Limits, before DEC-098 cut protests to 8-15%: at year 30 about half of the bills' face is protested, and at year 60 about 60%. The traders' float does not cover what they owe, so banks in effect pay merchants out of reserves, which taxes and minting refill: reserves were 3.2-3.5M at year 30, against 7.0M without credit, and 4.1M at year 60. A higher repayment share drains the floats and does worse: 50% 13.31M, 100% 12.56M, against 14.49M at 25% (three seeds). Bonds change supply little on their own; bills and working cash do most of the work (04_Roadmap).
- Impact: SYS-BANKING, 02_Data_Formats, sample config.csv

### DEC-096 Each continent makes its own goods, and groups carry them across the sea
- Date: 2026-11-01
- Decision: each continent has continental goods made only there, so that trade between continents forms: spice and silk on Aurelia, fur and amber on Borealis. Builds P17 (DEC-066).
- Reason: the user's decision
- [Draft] Goods. `exotic` category, luxury class, traded at every level (Low and Mid at villages). `facilities.csv` gains a `continent` column; such facilities stand only there, 3 of each type at the start, in villages, and are never built elsewhere by groups, states or subsidies.
- [Draft] Who sails. Groups based at region level or above (`merchants.cross_level`), and not of the cautious personality unless based at a port (`merchants.port_crossers`). Abroad a group goes anywhere; it buys no guards or insurance and sells for coins only. It values a sale after the rate and the 3% fee, and coins pass through both international banks. Aggregate flows cross at 65% (`merchants.cross_flow_permille`).
- [Draft] What it took for trade to form. Built with only the rules above, 6 ships sailed out and 8 back in ten years, for 130 units a year, in one seed: 9 of the 10 groups allowed to sail were stranded for good on the foreign continent node. The following came from tracing that:
  - A group abroad with nothing worth doing sails home with whatever it holds.
  - A market whose traders cannot pay for 20 units is no market to a group judging a load (`merchants.judge_coin_units`): high prices at the top nodes come from nobody supplying them, not from anybody being able to pay.
  - A group leaving with one load still bids for a better one it could not find (`merchants.bids` 2), which draws goods to the port. Without that the port rarely held them.
  - Nations keep their international bank between 2% and 4% of the coin supply, out of and into their reserves (`bank.international_balance`). A one-sided surplus otherwise emptied one bank and stopped its exporters.
  - The sea route takes 4 weeks at 6 a unit (previous: 8 weeks at 12).
- Limits: with every node detailed, about 34 ships sail out a year and 2,300-3,000 units of continental goods cross, plus 6,700-7,700 units of other goods. The prices stay far apart, with special goods at 66-90% of anchor at home and 154-168% abroad, and only 65-230 units in foreign stock at a time. Around the player, aggregate flows carry much more: prices fall to 12-15% of anchor at home and 26-73% abroad.
- Alternatives: city-level groups sailing as well (`merchants.cross_level` 3): more ships, no more continental goods, people no better. Not kept.
- Impact: SYS-MERCHANTS, SYS-BANKING, 02_Data_Formats, goods.csv, recipes.csv, facilities.csv, market_profiles.csv, map_routes.csv, sample config.csv

### DEC-095 The market package: judging three markets ahead, bids, sister-city roads, merchants in towns, a 13-week budget
- Date: 2026-11-01
- Decision: apply the best mix from the supply trials, with merchants judging three markets ahead instead of two.
- Reason: the user's decision, after the review of real supply rigidities (04_Roadmap)
- [Draft] Details by Claude.
  - Households spend at most their cash over 13 weeks a week (previous: 26).
  - A group values a load at the best price within three markets, after each hop's charge and toll, even through a market that does not trade the good (`merchants.judge_hops`).
  - A group with nothing to buy bids for what it would carry if the market had it (`merchants.bids`). The bid raises the price and stops when the margin closes.
  - Direct roads join sister cities: 2 weeks, 3 a unit, fee 5, paved.
  - Merchants: 2 per continent, 2 per nation, 8 per region, 6 per city, 2 per village (`merchants.<level>`).
  - A group stranded above its home with nothing to carry comes back down empty (`merchants.return_home`). As first built it could go up rather than down, and looked unhelpful; once fixed, groups idle at nation nodes fell from 14 to 2.
- Impact: SYS-MERCHANTS, SYS-MARKETS, 02_Data_Formats, map_routes.csv, sample config.csv

### DEC-094 Traders start with most of the free money, and households lend to them
- Date: 2026-11-01
- Decision: switch on the loans of DEC-092, households lending 1% a week of what they can spare at 5% a year, and give the traders' floats 90% of the starting money nobody holds (previous: 10%). The bank does not lend to them.
- Reason: the user's decision, on Claude's recommendation: it kept the most people at years 30 and 60, and traders' money was the largest limit found
- Limits: every node detailed it works; around the player, where far merchants do not draw on the float, the gain is small and coins sit idle there (04_Roadmap). Supply does not reach 100% in cities.
- Impact: SYS-BANKING, 02_Data_Formats, sample config.csv

### DEC-093 Merchants weigh a sale against carrying the load on
- Date: 2026-11-01
- Decision: a group with a load works out what it brings here at the current price and what it would bring elsewhere after the trip's costs, and does the better of the two, selling below cost when that is still better. A group that would not last the trip sells here, whatever it loses.
- Reason: the user's decision. Until now a group sold everything on arrival without comparing anything, and a group with no cash paid for trips to markets whose traders could not pay either.
- [Draft] Details by Claude. Worth elsewhere: the load's value as far as the traders there can pay, less toll, base fee, per-unit charge, upkeep for the trip's weeks and the expected cargo loss. Worth here: the load's value as far as the traders here can pay. A group would not last the trip when its cash does not cover those costs and its weeks below zero plus the route's turns reach merchants.bankrupt_weeks. With no market worth the trip it waits and tries again each week. What was paid for the load is kept for its profit and loss and for counting losses; it does not change the choice, since that money is gone either way.
- Limits: only groups stepped one by one. Aggregate flows carry no load to weigh.
- Alternatives: a group below zero selling to its node's households at a discount when traders cannot pay, tested and not kept: failures fall further, people and supply do not rise (04_Roadmap).
- Impact: SYS-MERCHANTS, 02_Data_Formats
- Amended (merchant exits design, 2026-12-23): the age of the oldest unpaid debt replaces the weeks below zero in the test whether a group would last a trip.

### DEC-092 Loans to the traders' float, on trial
- Date: 2026-11-01
- Decision: test moving households' idle money to traders as loans rather than a grant. Built and switched off at first; switched on by DEC-094.
- Reason: the user's decision to test; traders' money was the largest limit found
- [Draft] Details by Claude, numbers placeholders. Each week the float pays simple interest and a 52nd of each loan, interest first, within 25% of the float. While it pays all that fell due, each node's households lend 1% of their cash beyond 26 weeks of spending. Unpaid interest is not income, and lending is neither income nor spending. The bank can lend a share of its reserve above target the same way.
- Limits: a loan does not help a merchant directly, since the float is what pays sellers. No defaults or write-offs, because lending stops while traders are behind.
- Impact: SYS-STATE-ECONOMY, 02_Data_Formats

### DEC-091 Plans led by households, raw goods included; ale a semi-necessity; population holds at full supply
- Date: 2026-11-01
- Decision: the demand forecast gives household demand the highest weight. Raw goods follow the same forecast. Ale becomes a semi-necessity, closer to a luxury from mid grade up. Population holds at 100% supply.
- Reason: the user's decision; the quarterly plan read only what sold, so a shortage looked like low demand and throttled makers up the chain
- [Draft] Details by Claude, numbers placeholders. Forecast of a market's good: 70% what consumers would take at settled prices, 30% smoothed off-take. Consumers are households and, up the chain, the makers they set running, through six passes. Makers serve their own market first, with two quarters' cover (open orders added, none for goods made to order), less that market's stock. What they cannot serve, and demand at markets without makers, goes to the nation's makers with spare capacity, less what its markets hold beyond their own needs. Plans stay at 10-100% of capacity; a recipe's plan is the sum over its output grades. Semi-necessity luxury shares 25/65/90/100% by grade; ale's demand and prices split by grade like foods; a brewery makes 18, 24, 2, 1 of 45 by grade. Population change is 4% of the supply gap, with no base growth or urban penalty. Investors do not build for a good whose makers run below 80%. The price step no longer applies its one-coin pull to the anchor against the market's pressure: on cheap goods that coin cancelled the rise, so a market short by more than half still showed a price near the anchor.
- Limits: nation-wide stock counts against makers with spare capacity even where merchants do not carry it; supply is well under 100% until traders have money (see the roadmap).
- Impact: SYS-PRODUCTION, SYS-MARKETS, 02_Data_Formats

### DEC-090 Food grades
- Date: 2026-11-01
- Decision: best and high grade foods are priced well apart from mid and low, and made in smaller amounts, so scarcity forms by itself.
- Reason: the user's decision
- [Draft] Details by Claude, numbers placeholders. Provisions only (`food.*` keys). Price low 0.7, mid 1, high 2.5, best 6 times base. Demand split 36/50/10/4%. Output about 40/53/4-5% and low, mid, high; only bread makes best (18, 24, 2, 1 of 45). Cheese and salt fish demand rose from 3 to 5, so the food total is 54.
- Impact: SYS-MARKETS, SYS-PRODUCTION, 02_Data_Formats

### DEC-089 More foods on the market
- Date: 2026-11-01
- Decision: a larger share of food comes from alternatives. Wheat must still be milled, bread stays preferred over other foods, and markets sell more kinds of goods.
- Reason: the user's decision; bread was half of the need and short while wheat sat idle
- [Draft] Details by Claude, numbers placeholders. Household demand: bread 22 (was 40), porridge 8, beans 8, vegetables 6, cheese 3, salt fish 3, wheat 0 (was 10), the same 50 in all. New producers: bean farm, vegetable farm, dairy, fishery (primary), porridge kitchen (tertiary, from barley). Fish need no coast yet.
- Impact: SYS-MARKETS, SYS-PRODUCTION

### DEC-088 Contract terms that fit, and a deposit
- Date: 2026-11-01
- Decision: a contract's term follows what each party needs. A deposit of 20% of the whole contract's value is paid in advance to sign.
- Reason: the user's decision
- [Draft] Details by Claude, numbers placeholders. Term is the shorter of the weeks the seller's stock lasts at the volume and the weeks the buyer's money covers the deposit on, from 8 to 104 weeks. Each delivery draws 20% of its bill from the deposit. At the end the undelivered part returns from the seller, as far as it holds. A buyer who cannot pay breaks the contract and forfeits what is left, the first penalty for breaking.
- Impact: SYS-MERCHANTS, SYS-INTEREST-GROUPS, 02_Data_Formats

### DEC-087 Strategic grants and supply contracts
- Date: 2026-11-01
- Decision: the state grants part of its money to groups producing important national resources, to grow those industries. Supply contracts run person to person, group to person and group to group: the unit price scales with volume, below market, and the buyer must buy for the whole term.
- Reason: the user's decision; part of the safety-net proposal was accepted, so merchant bodies get no state money
- [Draft] Details by Claude, numbers placeholders. Strategic: mines, smelters, smithy, cartwright, wagonworks (facilities.csv `strategic`); 20% a year of the reserve above target, by facility levels. Contracts: up to 8 a year per nation on the widest gaps between a market with 200 or more in stock and the settled price (the anchor, or less) of one with less; weekly volume is the lesser of stock over 26 weeks and half what the buyer's market takes; 52 weeks; discount off the settled price 5%, plus 0.1% per unit, to 25%, never below the seller's price; the buyer must hold 8 weeks of the bill to sign. Each week the seller buys from its market, the buyer pays the contract price and sells into its own. A buyer unable to pay breaks the contract, with no further penalty. Delivery has no transit time, toll or risk.
- Changed by: DEC-160 (an open founded company gets the grant like every owner; one that winds up or is bankrupt gets none and signs no supply contract)
- Impact: SYS-STATE-ECONOMY, SYS-MERCHANTS, SYS-INTEREST-GROUPS, 02_Data_Formats

### DEC-086 Fewer merchants in associations
- Date: 2026-11-01
- Decision: a third as many merchants. As a supply safety net, merchants may belong to guilds and other bodies; members can draw on the body's budget and pay half the insurance premium when using carts and wagons.
- Reason: the user's decision; with every node detailed, trade earned about 29% of merchants' running costs
- [Draft] Details by Claude, numbers placeholders. Groups per node 17, 17, 10, 3, 1. Each year a 30% chance to join the richest guild of the home's city, else the richest company of the nation. Fee 5% a year of cash above starting cash; below 20% of starting cash a member draws up to 10% of the body's cash a week. Running costs are unchanged.
- Impact: SYS-MERCHANTS, SYS-INTEREST-GROUPS, 02_Data_Formats

### DEC-085 Orders, factory plans, vehicle costs and risks
- Date: 2026-11-01
- Decision: carts, wagons and some luxuries are ordered at a node with stock and collected after a period. Factories change output to demand, checked and forecast each quarter. Pack animals cost least to run and wagons most, to lengthen upgrades. Higher grades draw more raids, cost more to insure, and lead merchants to hire guards.
- Reason: the user's decision; vehicle factories had overproduced
- [Draft] Details by Claude, numbers placeholders. Made to order: cart, wagon, cookware. An order takes the nearest node's stock, else waits at the nearest market; it reserves when stock is there, is collected and paid after 8 weeks, and lapses unfilled after 52. Households order cookware quarterly with what is left after necessities. Secondary and tertiary factories run at 10-100% of capacity: forecast is the mean of last forecast and last quarter's net off-take; target adds a quarter's cover (not for ordered goods) and open orders, less stock. Pack, cart, wagon: running cost 0.6, 1, 1.8; raid chance 0.7, 1, 1.6; premium 0.8, 1, 2; next vehicle at cash of 6 and 20 times its price. Merchants hire guards when four times the expected saving beats their cost, and insure when the refund beats the premium.
- Limits: orders are seen only by factories selling to that same market, so factories cannot stop completely (stopping them removed carts from the world in a test); away from the player, raids apply as expected loss, with no guards or insurance; the player's own peddler is unchanged.
- Impact: SYS-MERCHANTS, SYS-PRODUCTION, SYS-MARKETS, 02_Data_Formats

### DEC-084 Merchant vehicles
- Date: 2026-11-01
- Decision: each merchant group has its own carrying capacity. Merchants invest money to change vehicle, such as carts and wagons, and factories make and sell the vehicles.
- Reason: the user's decision; moving more goods was the best tested lever for the nation node's supply
- [Draft] Details by Claude, numbers placeholders. Pack 0.5x, cart 1x, wagon 3x; start 50/35/15%. They multiply cargo limits, and in aggregate also the share of stock a node's merchants move. Yearly: 10% chance to wear down a step, then buy the next vehicle at cash of 3 times its price, or bid if none is in stock. A replacement after bankruptcy starts on pack animals. New goods cart (150) and wagon (500), factories cartwright and wagonworks. Player-hired automated groups buy too; there is no player command yet, and the player's own peddler is unchanged.
- Impact: SYS-MERCHANTS, SYS-PRODUCTION, 02_Data_Formats

### DEC-083 Necessities first, then luxuries
- Date: 2026-11-01
- Decision: households buy necessities first and extend to luxuries gradually as money allows.
- Reason: the user's decision; a short budget used to cut every good alike, so luxuries took money from food
- [Draft] Details by Claude. The week's budget pays wished necessities first; what is left pays luxuries in proportion. A good's necessity and luxury parts follow its existing luxury share. Public wages (DEC-082) now answer the shortfall on necessities only.
- Impact: SYS-MARKETS, SYS-STATE-ECONOMY

### DEC-082 Wages that follow output and public wages in towns
- Date: 2026-11-01
- Decision: wages rise with what a facility produces (not its sales), and reserve above target is paid as public wages in towns. Weights are set by test.
- Reason: the user's decision; a city's supply rose from 29% to 129% with the household budget limit removed, so city households are short of money.
- [Draft] Output wage is 2.5% of output at base prices, public wages 3% a week of the excess, split by how far each town's cash falls short of what it would buy. Numbers are the best of a thirty-year grid, within noise of its neighbors; output wages of 10% and above shrank facilities and worsened population.
- Impact: SYS-STATE-ECONOMY, 02_Data_Formats

### DEC-081 Primary producers buy tools and seed
- Date: 2026-11-01
- Decision: farms, mines and pastures buy tools, and farms seed. Labor stays the weekly upkeep, which is paid as wages.
- Reason: the user's decision
- [Draft] Details by Claude, numbers placeholders. Recipe role `aid`: all bought or none, and without them output is 70%, so the tools-bars-ore-mines cycle cannot deadlock. Wheat farm 15 wheat and 1 tool, barley farm 12 barley and 1 tool, mine and pasture 1 tool. A missing aid bids its price up, within the output's worth and the cash.
- Amended 2026-12-14 (DEC-149): a recipe has one aid at most, so "all bought or none" no longer applies; seed is a required input; an NPC buys the aid only when it pays.
- Impact: SYS-PRODUCTION, 02_Data_Formats

### DEC-080 Paid expansion and NPC investment on every node
- Date: 2026-11-01
- Decision: factories can be expanded with money, upkeep rises and output rises much more. NPCs may found and manage facilities on every node, and the founder takes the income.
- Reason: the user's decision; measured finished goods capacity was about 20-30% of demand, close to the supply rate
- [Draft] Details by Claude, numbers placeholders. Secondary and tertiary to level 5 for tier value times level, paid to the node's households. Output is level times (1 + 0.25 per level above one), so 1, 2.5, 4.5, 7, 10; upkeep is the level. Yearly on every node, up to 2 projects by the richest of the node's private enterprise, the nation's companies and its state enterprise: payback within 8 years, output at or above its anchor price, under 26 weeks of stock, 4 weeks of inputs at hand, 24 facilities a node, primary only in villages. This widens DEC-076, which kept villages from tertiary work, for investment only. Groups now pass on 25% of dividends rather than 80% so they have capital. Player command: `ExpandFacilityCommand`.
- Emancipation (DEC-079) now waits 5 years and 30% open jobs; it was enacted in year 2.
- Amended 2026-12-27 (user, "투자하게 함" for families from other towns, then "마을 가문도 투자"): every family invests in the facilities it holds, not only the richest group of a town. In each town, after the town's own investor, every private enterprise that holds a facility there takes its turn, seated in the town or elsewhere, the lowest group first: expansions and changes of use (DEC-125) of its own facilities, by the same rules, from its own cash and its bonds at the nation of its seat, up to the same number of projects for each family in each town. What a family did as the town's investor counts toward that number. The works are paid to the households of the facility's town. This family turn is for existing facilities only.
- [Draft] After the town's investor, open founded companies seated there invest in ascending group ID order. Each builds, expands or changes use until it can do no more or the shared project limit is reached. If room remains, local founders may pay for one new company and its first facility, first trying the candidate with the most spare cash alone, then the smallest group that can pay the full cost from its stakes. These steps share the town's project limit. The families then improve facilities they already hold, under their own limits. The new company gets its own investment turn the following year. A company behind on debt cannot invest (DEC-160, NC4, NC6–NC7).
- Impact: SYS-PRODUCTION, SYS-STATE-ECONOMY, SYS-INTEREST-GROUPS, 02_Data_Formats

### DEC-079 Free people and rural-urban migration
- Date: 2026-11-01
- Decision: town labor markets offer better jobs, free people may move, and villagers leave for towns, on real cases. Urbanization takes about
  fifteen years. Half of village wages still leaves (DEC-077).
- Reason: the user's decision; earlier the start population was urban with no movement
- Real cases used: Harris-Todaro (people weigh wage times the chance of a job); England and Wales about 35% urban in 1801 and 77% in 1901; town air frees after a
  year and a day; the English labor statutes of 1349 and 1351 (lords resist movement); Prussia's edict of 1807 taking effect in 1810; Russia's 49 years of redemption from 1861; the urban penalty.
- [Draft] Details by Claude, numbers placeholders. Start: 65% rural (nation 0.7M, regions 0.35M, cities 0.525M, villages 0.65M), demand the same per head. Villages 20% free. Up to 8%
  of a village moves a year on the widest gap; jobs are 100,000 per facility level; bound people run away at 1% a year, 3% from a lord who broke the contract. 20% of town jobs open brings emancipation: after 3
  years 10% more of each village is freed yearly, paying 5% of income to the noble for 49 years. Migrants carry their share of cash. Towns grow 0.3% a year less. Emancipation is automatic; the player cannot yet enact or lobby it.
- Changed by: DEC-159 (the yearly share freed, and the share that runs away, follow the village's figure of discontent: half at 0, twice at 1000)
- Impact: SYS-STATE-ECONOMY, SYS-MARKETS

### DEC-078 A facility short of inputs bids their price up
- Date: 2026-11-01
- Decision: what a facility could not buy counts as demand in its market, so the price rises and merchants bring the input.
- Reason: measured deadlock: raw goods piled in villages, while city prices stayed low because unmet input needs left no trace; the user's go-ahead
- [Draft] Details by Claude: it bids only while it could pay and the output is worth more than the inputs; without this limit prices ran away and overflowed within three years.
- The bid is kept apart from demand: it moves the price only, so it neither crowds households out nor removes unpaid stock.
- Impact: SYS-PRODUCTION, SYS-MERCHANTS

### DEC-077 Village wages partly leave for towns; a supply ladder of processing facilities
- Date: 2026-11-01
- Decision: part of a village facility's wages goes to the nation's towns, as absentee landlords' rents. Processing facilities
  in several categories stand at city level and above, completing a supply ladder.
- Reason: the user's decision; villages hoarded while towns lacked cash
- [Draft] Details by Claude, all numbers placeholders: 50% of village wages leaves, split by DEC-076's wage weights. Ladder: wheat to
  flour to bread; barley to malt to ale; iron ore to bars to tools; copper ore to bars to cookware; wool to yarn to clothes. Raw
  and half-made goods have no household demand, except wheat at 10. Cities have 6 secondary and 8 tertiary slots.
- [Draft] Later, by the user: raw output doubled, processing up 50%. Claude scaled processing inputs by the same 50% to keep recipe ratios.
- Impact: SYS-PRODUCTION, SYS-MARKETS

### DEC-076 Ten-million continents, city industry, town wages, and nobles under bilateral contracts
- Date: 2026-11-01
- Decision: a continent holds ten million people, with fewer in villages and most in cities. Cities grow industries that
  work inputs. Wages rise with development at city level and above. Noble and royal houses manage villages and cities; the
  royal blood collects a city's tax first; lord and vassal are bound by a two-way contract, as in European feudalism.
- Reason: the user's decision, after measuring towns short of both income and goods
- [Draft] Details by Claude, all numbers placeholders. Sample world per continent: nation node 2.5M, regions 1M, cities
  1.25M, villages 50k, the continent node 1,000 (it has no market). Demand weights follow people (nation 8, region 3.2, city
  4, village 0.16). Villages have no tertiary slots; cities have 8. Wage weights: above region 3, region 2.5, city 2,
  village 1, for merchant and public wages and for what royal houses spend. Each nation's first city is the royal domain. Income
  tax: royal house 10% first, then the city's holder 10%, then the village's noble 10%, the state the rest. Yearly a
  vassal pays 20% of its purse as aid and its lord owes 50% of that back as protection, paid to the vassal's households; a
  lord who cannot pay it in full loses that vassal's aid for a year. Houses spend 2% of their purse a week on their fiefs.
- Impact: SYS-STATE-ECONOMY, SYS-MARKETS, SYS-PRODUCTION

### DEC-075 The map becomes hexagonal tiles, generated from the seed (before front-end work)
- Decision: like Civilization, the map is a grid of hexagonal tiles; the map and its nodes are generated from the random
  seed. To be taken up before front-end development; nothing is built yet.
- Reason: the user's decision
- Impact: the hand-written map_nodes.csv and map_routes.csv and the sample world; state land development (DEC-072), which
  stands in for tiles with the land around a node, should move onto tiles
- Amended 2026-12-25 (tile design 7.1, approved by the user): from the tile map on, this is taken up: the map tool meets "generated from the random seed" with a seed chosen once per data set, not per game.

### DEC-074 State subsidies; the army's safety; reserved construction
- Decision: a nation can enact a subsidy on a good, paid by output, so existing producers take it up and new companies and
  guilds appear. Army spending makes routes safer in proportion; a war system comes later. State projects are planned
  yearly and built in order. Population growth follows Victorian Europe.
- Reason: the reserve must return to the market; the user's decision
- [Draft] Details by Claude, all numbers placeholders: with money above target a nation enacts on its dearest good, at most
  2 at a time for 3 years, paying 20% of the output's value out of 30% of the excess a year. Each year of a policy one
  producer opens at the node shortest of necessities, under a group already making the good or a newly founded company;
  a guild is founded where the site's city has none of that trade. Safety is yearly defense per route over 15,000, at
  most 60%. Up to 3 projects are planned a year, 16 weeks each; those not started by the next plan are dropped.
  Population: 0.8% at full supply (Europe's rate, from memory, not checked), at most 1.3% (England and Wales 1851-1901,
  births 35 and deaths 22 per thousand, checked), at most -4% in a famine (Ireland, from memory).
- Changed by: DEC-160 (the producer a subsidy opens never goes to a founded company)
- Impact: SYS-MARKETS, SYS-PRODUCTION, SYS-ROUTE-HAZARDS, SYS-INFRASTRUCTURE

### DEC-073 (number unused)
- No decision has this number; references skip from DEC-072 to DEC-074.

### DEC-072 The state defends, develops land and draws on state facilities; population follows necessity supply
- Decision: a nation spends a fixed 5% of its budget on defense (standing army and mercenaries), with maintenance on
  top, directly in its own markets. It runs a land development plan (ports, coast-to-inland highways, paved roads
  between towns, mines, farmland), choosing from what holds production back and what it spends on imports. These
  projects give a bonus to land outside the nodes, and state facilities pay the state part of their profit.
  Population growth rises and falls with the supply of civilian necessities.
- Reason: the reserve must return to the economy and surplus should go where it helps; the user's decision
- [Draft] Details by Claude, all numbers placeholders: the budget is the reserve at the year's start less the player's
  deposits; maintenance is 20% on top; purchases every 4 weeks from all stock by value, with no effect from the
  army yet. Half the reserve above target funds up to 3 projects a year, one of each kind, done in 26 weeks. The
  map has no tiles, so the land around a node stands for them: +10% primary output per level, at most 5; harbors -10% per
  level on water routes from there; highways -20% on the route's charge. Farmland and mines also open a facility of
  the state enterprise; the state collects 50% of its dividends. Growth numbers moved to DEC-074 (previously: 1% at full supply, 6% less per
  full shortfall, within 4%).
- Impact: SYS-BANKING, SYS-INFRASTRUCTURE, SYS-PRODUCTION, SYS-MARKETS
- Amended 2026-12-25 (tile design 7.7, approved by the user): from the tile map on, "the map has no tiles, so the land around a node stands for them" ends: the state projects take tiles.

### DEC-071 A yearly income tax on households and companies
- Decision: every node's households and every facility and merchant group pay 10% of the year's income, once a
  year, into the bank reserve of their nation.
- Reason: the state needs income to spend; the user's decision
- [Draft] Details by Claude: households' income is the measured income the income-per-head rule uses; a company's
  profit is its change in cash plus dividends paid; losses carry no relief; nobody pays beyond the cash held; a
  new operator starts new books; bank-held facilities, interest groups and the player's own purse pay nothing.
- Impact: SYS-MARKETS, SYS-BANKING

### DEC-070 A labor market takes merchants' surplus; employment follows the economy
- Decision: merchant groups pay wages into a labor market from their surplus cash, and the employment rate
  rises and falls with an economic indicator.
- Reason: with merchants paid at last (producers leave them half the float), group cash grew from 97k to 1,134k
  with no way back; the user's decision
- [Draft] Details by Claude: one rate per nation, starting at 90%, within 50 to 100%; the indicator is real
  household spending per head against its own long-run level, read each quarter; wages are 10% a week of cash above
  starting cash, times the rate, paid to the nation's households by population. Facility upkeep stays as it was.
- Impact: SYS-MARKETS, SYS-MERCHANTS
- Amended (merchant exits design, 2026-12-23): a member of a trading company or carrier pays on its own capital above the buffer, never on its company's coins. Direct hires pay nothing.

### DEC-069 Facility slots without local inputs; four smithies per city
- Date: 2026-10-31
- Changed by: DEC-104 (smithies only at core towns, no count kept; the user's ruling, 2026-11-03)
- Decision: a facility type with inputs is drawn only where some facility makes every input in the node's
  subtree; a slot with no such type goes to a primary producer. Cities keep four smithies, and iron tools'
  base demand rises from 4 to 12 to absorb them ([Draft] value).
- Reason: smithies glutted tools and bakeries stood in villages without wheat. Measured: tripling the
  demand only cut smithy defaults from 377 to 330 in ten years (one smithy per city gave 74), since city
  households' budgets bind.
- Alternatives: leave the slot empty (recommended, rejected) · random placement (rejected) · one or two
  smithies per city (one recommended, rejected)
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md)

### DEC-068 Continent and nation markets are supplied
- Date: 2026-10-31
- Changed by: DEC-104 (classes hold no market)
- Decision: households at continent and nation nodes buy like any others, so goods must reach them. Maps
  connect a region to its nation and a nation to its continent by routes.
- Reason: those nodes had no routes, so about 2M coins sat with households who could buy nothing.
- Alternatives: send wages and starting cash only to nodes that can buy (recommended, rejected) · fewer
  people at those nodes (rejected) · leave them (rejected)
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md), [SYS-MERCHANTS](systems/SYS_MERCHANTS.md)

### DEC-067 Population needs count usually traded goods
- Date: 2026-10-31
- Decision: a necessity counts toward population change if its market offered it within the last 52 weeks.
  A good that stops arriving is a famine; a good never sold there is not.
- Alternatives: only goods offered that week (rejected: a total famine would not count) · every good the
  market carries (rejected: population fell 2.7% a year)
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md)

### DEC-066 Large merchant groups trade across continents
- Date: 2026-10-27
- Decision: large NPC merchant groups also trade between continents, changing coins at international
  banks. Flows on routes between continents run at 65% of the normal flow share.
- Alternatives: aggregate flows only (recommended, rejected) · the player only (rejected) · 25% share
  (recommended, rejected)
- Impact: [SYS-MERCHANTS](systems/SYS_MERCHANTS.md), [SYS-BANKING](systems/SYS_BANKING.md)
- Resolves: Q-042

### DEC-065 Interest groups invest; losing facilities close
- Date: 2026-10-27
- Decision: interest groups invest the cash they receive (DEC-061): new facilities, level-ups and road
  paving, at most one project per group a year. Every kind of group may invest in anything. A facility
  that loses money two years in a row closes.
- Alternatives: upgrades only (rejected) · demand-driven spawning (rejected) · no growth (rejected) ·
  investment rights per kind (recommended, rejected) · no closures (rejected)
- Impact: [SYS-INTEREST-GROUPS](systems/SYS_INTEREST_GROUPS.md), [SYS-PRODUCTION](systems/SYS_PRODUCTION.md),
  [SYS-INFRASTRUCTURE](systems/SYS_INFRASTRUCTURE.md)
- Resolves: Q-041

### DEC-064 Delegation: managers and hired merchant groups, each with its own cash
- Date: 2026-10-27
- Decision: the player can put managers on facilities and hire merchant groups; regional agencies for
  distant continents come later. Each delegated asset keeps its own cash (no company treasury). Hired
  groups trade by free arbitrage and by standing orders, arbitrage first. Wages are a share of the
  asset's upkeep ([Draft] +20%).
- Alternatives: managers only (rejected) · agencies only (rejected) · contracts with NPC groups
  (rejected) · a company treasury (recommended, rejected) · one trading mode only (rejected) · fixed wages
  (rejected)
- Impact: [SYS-AUTOMATION](systems/SYS_AUTOMATION.md), [SYS-PRODUCTION](systems/SYS_PRODUCTION.md),
  [SYS-MERCHANTS](systems/SYS_MERCHANTS.md)
- Resolves: Q-040

### DEC-063 An endless sandbox with seven ranks; ruin ends the game
- Date: 2026-10-27
- Decision: the game has no victory or fixed end. Seven ranks mark the player's standing and unlock
  nothing; they are measured by reach and influence first, net worth once the economy is balanced. Ruin
  ends the game.
- Alternatives: scenarios with win conditions (rejected) · a dynasty (rejected) · ruin and restart as a
  peddler (recommended, rejected) · no failure (rejected) · net worth, reach or influence alone (rejected)
- Impact: [OVERVIEW](01_Overview.md), [SYS-PROGRESSION](systems/SYS_PROGRESSION.md)
- Resolves: Q-039

### DEC-062 The price index follows published money totals once households spend
- Date: 2026-10-27
- Decision: once households pay for their consumption (P13b), each continent's price index follows its
  published money total instead of the minted coin supply.
- Alternatives: keep the coin supply (rejected) · a mix of both (rejected)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md), [SYS-MARKETS](systems/SYS_MARKETS.md)
- Resolves: Q-036

### DEC-061 A closed money loop
- Date: 2026-10-27
- Decision: money is created only by minting and moves between holders otherwise. Built in two steps: a
  purse per nation first, then cash per node.
  - Households hold cash per node and spend it on consumption split by the quintile shares; demand
    follows their budget.
  - Facility upkeep is paid as wages to the households of the facility's node.
  - Tolls and license prices go to the nation's bank reserve; trip fees, passage and guards are wages
    at the trip's origin; insurance premiums go to the guild; a ship's price goes to the households of
    the port.
  - Markets pay sellers only from traders' floats; when a float runs short, payouts are capped.
  - Facility profit above 26 weeks of costs is paid out at 10% a week to the owning group, which passes
    about 80% of it to the top quintile of its home node.
  - The state spends reserves above a target as public wages.
  - Auction buyers and new operators pay from their group's cash; withdrawals in a bank run go to the
    nation's households.
  - At the start, household cash is set so that each continent's money total equals its starting coin
    supply.
- Reason: measured in the sample world, money totals grew x6.3 in six years against x1.46 coin supply;
  an emulation of this loop kept the total equal to the coin supply with prices nearly unchanged
  (PROPOSALS_2026-10-27, removed 2026-11-09; see git history, item 1)
- Alternatives: route sinks and cap payouts only (rejected) · open loop with the index from totals
  (rejected) · nation purses only (rejected as the end state; kept as the first step) · dividends to
  groups only, or none (rejected) · market payouts from nothing (rejected) · no state spending (rejected)
  · household cash per nation (rejected) · small starting household cash (rejected)
- Changed by: DEC-160 (a founded company pays its owners in place of the households)
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md), [SYS-BANKING](systems/SYS_BANKING.md),
  [SYS-PRODUCTION](systems/SYS_PRODUCTION.md), [SYS-TRAVEL-COSTS](systems/SYS_TRAVEL_COSTS.md),
  [SYS-MERCHANTS](systems/SYS_MERCHANTS.md), [SYS-INTEREST-GROUPS](systems/SYS_INTEREST_GROUPS.md)
- Resolves: Q-038

### DEC-060 Status-quo bias in the policy review; inflation turns groups against minting
- DEC-146 replaces the minting stance. The status-quo bias remains.
- Date: 2026-10-27
- Decision: a policy needs more weight to move the further it already stands from its start: each step
  away raises the move threshold by 100% of itself. Groups other than state enterprises oppose minting
  once prices have risen over the published year (changes DEC-059, where none of them took a side).
- Alternatives: also stepping back toward the start when pressure falls short (rejected) · no bias
  (rejected) · +50% or +200% per step (rejected) · minting under the bias only (recommended, rejected)
- Impact: [SYS-INTEREST-GROUPS](systems/SYS_INTEREST_GROUPS.md)
- Resolves: Q-037

### DEC-059 Interest groups' stances
- Date: 2026-10-27
- Decision: guilds, companies and private enterprises decide tolls and licenses from their own trade: they
  push for protection where they produce and for open trade where they buy, and for licenses they hold to
  be protected and licenses they lack to be relaxed. None of them takes a side on minting. State
  enterprises push tolls up, licenses wider and dearer to protect their monopolies, and minting up.
  Stances change with each group's business: a group losing money leans toward protection.
- Alternatives: guilds always protectionist and companies always for open trade (recommended, rejected) ·
  state enterprises staying out of tolls (recommended, rejected) · stances fixed per kind (recommended,
  rejected)
- Impact: [SYS-INTEREST-GROUPS](systems/SYS_INTEREST_GROUPS.md)
- Resolves: Q-035
- Changed by: DEC-060 (groups other than state enterprises now oppose minting when prices rise)

### DEC-058 Policy influence: yearly weighted review
- Amended by DEC-162. Splendour adds a fourth source of influence before the king’s weight is applied. The review stays yearly, weighted and one step at a time.
- DEC-146 removes minting from policy review and lobbying.
- Date: 2026-10-27
- Decision: interest groups can move toll and specialty surcharge rates, which goods need licenses and
  license prices, and the minting rate. Influence comes from the value of a group's assets, its lobbying
  spending, and its membership and employment. Each nation reviews policy once a year and moves each
  policy one step, weighted by influence. The player can lobby in their company's name.
- Alternatives: nation road building as a policy (rejected) · the strongest group's demand wins (rejected)
  · quarterly reviews (rejected) · lobbying only through guilds, or not at all (rejected)
- Changed by: DEC-158 (the king has a weight of his own, half of all the others together; a noble house has a voice for what it placed with the state; yearly, weighted and one step stay)
- Impact: [SYS-INTEREST-GROUPS](systems/SYS_INTEREST_GROUPS.md), SYS-TRAVEL-COSTS, SYS-LICENSES,
  SYS-BANKING (minting); open: Q-035
- Resolves: Q-034

### DEC-057 Guild membership benefits
- Date: 2026-10-27
- Decision: guild members get cheaper insurance, use of the guild hall warehouse in that city, and the
  guild's recommendation for licenses in its trade, which makes them cheaper.
- Alternatives: price information from other cities (rejected)
- Changed by: DEC-158 (a trip is insured by the cheapest of the merchant guilds at its two ends and the traveller's own, whose member rate holds wherever the trip goes); DEC-159 (the benefits come from the merchant guild of the region and count in all of it; the board shows the wants and rewards of other towns, never their market prices)
- Impact: [SYS-INTEREST-GROUPS](systems/SYS_INTEREST_GROUPS.md), SYS-ROUTE-HAZARDS (insurance),
  SYS-INVENTORY (warehouses), SYS-LICENSES
- Resolves: Q-033

### DEC-056 How the player relates to interest groups
- Date: 2026-10-27
- Decision: the player founds a company (the existing command becomes the player's company) and can join
  guilds for a fee. Trading company shares and bidding when state enterprises are privatized come in a
  later phase.
- Impact: [SYS-INTEREST-GROUPS](systems/SYS_INTEREST_GROUPS.md)
- Resolves: Q-033

### DEC-055 Economic interest groups
- Date: 2026-10-27
- Decision: interest groups are both asset owners and political forces. Companies run facilities and
  merchant groups across regions (the player's company is one); guilds are city and trade associations
  with membership, running insurance, guild halls and license recommendations; state enterprises belong
  to nations (the state banks, monopolies on strategic goods); private enterprises are small personal or
  family businesses. At the start every NPC facility and merchant group belongs to a group.
- Reason: user requirement (memo: companies, guilds, state and private enterprises); details from the
  decision form's recommendations
- Alternatives: asset owners only (rejected) · political forces only (rejected) · some NPC businesses left
  independent (rejected)
- Changed by: DEC-159 (guilds are associations of a region: one craft guild for each trade, its workshops as members, and one merchant guild with the insurance and the halls)
- Changed by: DEC-160 (merchants, noble houses and families found companies that are legal persons, in four kinds)
- Impact: [SYS-INTEREST-GROUPS](systems/SYS_INTEREST_GROUPS.md); open: Q-033, Q-034

### DEC-054 Paved roads
- Date: 2026-10-27
- Decision: paving lowers a route's per-unit charge and its encounter chance. Some roads are paved in the
  map data from the start; the player and interest groups can pay to build more. A road whose upkeep is
  not paid slowly decays.
- Reason: user requirement (memo: paved roads); details from the decision form's recommendations
- Alternatives: fewer travel turns (rejected) · easing mountain penalties (rejected) · nations building
  over time (rejected) · permanent roads (rejected) · builders charging tolls (rejected)
- Impact: [SYS-INFRASTRUCTURE](systems/SYS_INFRASTRUCTURE.md), SYS-TRAVEL-COSTS, SYS-ROUTE-HAZARDS
- Amended 2026-12-25 (tile design 7.3 and 7.7, approved by the user): from the tile map on, paving still decays slowly, its effect falls in four steps and does not shorten the time, but a new road where none was does, and over a mountain tile the road eases the penalty; the player may lay a road as well as pave one, and builders still charge no toll in M3.

### DEC-053 Ports
- Date: 2026-10-27
- Decision: the map data marks ports. Ships are bought and sold only at ports, water routes connect ports
  only, and a ship stays docked at the port where the player lands.
- Reason: user requirement (memo: ports); details from the decision form's recommendations
- Alternatives: ports from a coast tag (rejected) · every end of a water route (rejected) · harbour dues
  (rejected) · port market bonus (rejected)
- Previous: ships bought in any city and travelling with the player (P8 draft, replaced)
- Impact: [SYS-INFRASTRUCTURE](systems/SYS_INFRASTRUCTURE.md), [SYS-ROUTE-HAZARDS](systems/SYS_ROUTE_HAZARDS.md)

### DEC-052 A lost facility's warehouse can be emptied for a while
- Date: 2026-10-27
- Decision: when the player loses a facility to bankruptcy, they can still take the goods out of its
  warehouse for a period; whatever is left after that is gone.
- Amended 2026-12-27 (user): the facility's free goods on its own town's shelf go back into the warehouse when the player loses it, so they count among what the player left there. Goods that are reserved, under an agent or on another town's shelf stay and go with the facility.
- Alternatives: lost with the facility (Claude's earlier draft, rejected) · sold, proceeds to the player
  (rejected) · sold, proceeds to the new operator (rejected)
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md), [SYS-INVENTORY](systems/SYS_INVENTORY.md)
- Resolves: Q-032

### DEC-051 Upkeep, and bankruptcy after five weeks below zero
- Date: 2026-10-27
- Decision: facilities pay a weekly upkeep (wages), which can push their cash below zero. A facility whose
  cash stays below zero for 5 consecutive weeks goes bankrupt.
- Alternatives: bankrupt after N weeks unable to pay for inputs in stock (Claude's earlier draft, rejected)
  · bankrupt the first week it cannot pay (rejected) · bankrupt as soon as cash is below zero (rejected)
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md), config `facility.bankrupt_weeks`
- Resolves: Q-032

### DEC-050 Households and population
- Date: 2026-10-27
- Decision: every node has five income quintiles. Population starts from a default per node size and can be
  adjusted per node in the map data. Luxuries are bought in proportion to income, with no class split.
  Population and income change yearly with economic conditions.
- Alternatives: two classes per node (recommended, rejected) · population entered per node or from size only
  (rejected) · luxuries mostly by the top class (recommended, rejected) · fixed population (rejected)
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md), map_nodes.csv
- Resolves: Q-031

### DEC-049 Basic price index and Pareto household income
- Date: 2026-10-27
- Decision: a Big Mac-style basic price index fitting the setting will be added later; it affects
  household purchasing power. Household income follows the Pareto principle: the top 20% account for 80%
  of all money moving through the market.
- Reason: user requirement (lending and elasticity form, memo)
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md); open: Q-030 (deferred), Q-031

### DEC-048 Elasticity classes and demand weights
- Date: 2026-10-27
- Decision: each good is classed individually, and higher grades lean toward luxury. Demand weights follow
  node size (village to continent), local wealth (from money totals) and population. A price rise lowers
  the quantity demanded, more strongly for luxuries.
- Alternatives: per category (rejected) · per good ignoring grade (rejected) · only price response speed
  differs (rejected)
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md); open: Q-031
- Resolves: Q-029

### DEC-047 Random financial events end when the reserve ratio recovers
- Date: 2026-10-27
- Decision: a financial event ends once the bank's reserve ratio returns above a config threshold, after at
  least one quarter.
- Alternatives: random duration (rejected) · default rate falling (rejected)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md)
- Resolves: Q-028

### DEC-046 Banks lend only from a finite reserve
- Date: 2026-10-27
- Decision: banks lend only from their reserves, so a nation can run out of credit.
- Alternatives: unlimited (rejected) · rates rise beyond the reserve but lending continues (rejected)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md)
- Resolves: Q-026

### DEC-045 Price elasticity for necessities and luxuries
- Date: 2026-10-27
- Decision: ordinary market goods are necessities or luxuries with different price elasticity, and market
  demand includes weights that follow from it.
- Reason: user requirement (financial events form, memo 2)
- Impact: [SYS-MARKETS](systems/SYS_MARKETS.md); open: Q-029

### DEC-044 Financial events
- Date: 2026-10-27
- Decision: financial events trigger with a low random probability. Effects: a bank run limits deposit
  withdrawals, a credit crunch stops new loans, and loan interest rates spike. An event lasts until
  conditions recover, at least one quarter. Statistics also measure the price index and inflation.
- Alternatives: reserve ratio or default-rate triggers (recommended, rejected) · price index spike trigger
  (rejected) · early repayment demands (rejected) · fixed duration (rejected)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md); open: Q-028
- Resolves: Q-027

### DEC-043 Quarterly financial records, yearly public statistics
- Date: 2026-10-27
- Decision: financial state is recorded every quarter. Statistics are published every year for the player
  to consult, and NPC agents use the same published statistics at the same time.
- Reason: user requirement (money totals form, memo)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md), [SYS-MERCHANTS](systems/SYS_MERCHANTS.md)

### DEC-042 Money totals: contents, attribution, minting and effects
- DEC-146 replaces the distribution of newly minted coins only.
- Date: 2026-10-27
- Decision: a nation's money total counts cash held by the player, merchant groups and facilities (in
  transit included), bank deposits and the banks' own reserves. Cash counts toward the nation of the node
  where it is now. Yearly minted coins go to the international bank, which distributes them to national
  banks. Totals drive loan interest (low reserves raise rates), the price index (continent total drives
  inflation) and financial events such as bank runs and credit crunches.
- Alternatives: counting loan balances (rejected) · home nation attribution (rejected) · minted coins kept
  by the international bank or released to markets (rejected) · statistics only (rejected)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md); open: Q-026, Q-027
- Resolves: Q-025
- Changed by: DEC-061 (holders include household cash and traders' floats; money moves instead of
  vanishing), DEC-062 (the price index follows the total once households spend)

### DEC-041 Banks are state-owned; money is aggregated per nation and per continent
- Date: 2026-10-27
- Decision: national banks belong to their nation and international banks to their continent. Money is
  aggregated as each nation's total and each continent's total.
- Reason: user requirement (loan collateral form, memo 2)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md); open: Q-025

### DEC-040 The player always starts in a random village
- Date: 2026-10-27
- Decision: the player always starts in a randomly chosen village. Banks, and therefore loans, exist only
  from city level up, so the player first builds assets that can serve as collateral.
- Reason: user requirement (loan collateral form, memo 1)
- Impact: [SYS-PLAYER-START](systems/SYS_PLAYER_START.md), [SYS-BANKING](systems/SYS_BANKING.md)

### DEC-039 Seized facilities are auctioned; leftover proceeds go to the bank
- Date: 2026-10-27
- Decision: a seized facility is auctioned and the player may bid; with no winning bid it is sold to a new
  NPC operator. Proceeds left after repaying the debt go to the bank, not the former owner.
- Amended 2026-12-27 (user): without a winning bid the family of the node buys, then the richest family seated in the nation, then the richest on the continent; while nobody buys, the reserve falls in steps to a floor. A winning bid also brings a facility cash below zero to zero, else it does not win that week. A bankrupt NPC facility without a loan whose group cannot fill its cash is auctioned too. Details in SYS-BANKING; the step, the cut and the floor are [Draft].
- Alternatives: immediate sale to an NPC (rejected) · bank holds it for buy-back (rejected) · leftover to the
  former owner (recommended, rejected)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md), [SYS-PRODUCTION](systems/SYS_PRODUCTION.md)
- Resolves: Q-024

### DEC-038 Assets besides facilities count as collateral
- Date: 2026-10-27
- Decision: borrowers without facilities can still borrow: bank deposits, owned ships, cargo stored in
  warehouses and cargo on the cart also count as collateral.
- Alternatives: small unsecured limit only (rejected) · no facility, no loan (rejected) · licenses as
  collateral (rejected)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md), [SYS-MERCHANTS](systems/SYS_MERCHANTS.md), [SYS-INVENTORY](systems/SYS_INVENTORY.md)
- Resolves: Q-023

### DEC-037 Loan rules
- Date: 2026-10-27
- Decision: the player, NPC facilities and NPC merchant groups can all borrow. The limit is based on the
  value of collateral facilities. Loans are repaid in weekly instalments; interest rate and term are config
  values. After a grace period, an unpaid loan leads to seizure of the collateral facilities.
- Alternatives: player only (recommended, rejected) · credit rating or fixed limit (rejected) · lump sum at
  maturity (rejected) · immediate seizure or penalty interest first (rejected)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md), [SYS-MERCHANTS](systems/SYS_MERCHANTS.md), [SYS-PRODUCTION](systems/SYS_PRODUCTION.md); open: Q-023, Q-024
- Resolves: Q-022

### DEC-036 Deposits, international bank location and exchange fee
- Date: 2026-10-27
- Decision: deposits earn interest at a config rate. At nodes with a branch, purchases can be paid from
  deposits. Each continent's international bank sits in a city designated in the map data. Exchange charges
  a fee whose rate is a config value.
- Alternatives: no interest (rejected) · cash only (rejected) · the continent node itself (rejected) · no fee
  (rejected)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md), map_nodes.csv
- Resolves: Q-021

### DEC-035 Player facilities go bankrupt like NPC facilities
- Date: 2026-10-27
- Decision: a player-owned facility whose cash runs out goes bankrupt like an NPC facility; the player loses
  it and it gets a new operator.
- Alternatives: covered from the player's cash and deposits (recommended, rejected) · idle until funded
  (rejected)
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md)
- Resolves: Q-020

### DEC-034 Ships: passage first, owned ships later
- Date: 2026-10-27
- Decision: the player crosses sea and river routes by paying for passage, carrying only the cart's load;
  later the player can buy a ship with a larger capacity. NPC merchants need no ship.
- Alternatives: purchase only or rental only (rejected) · always the cart's capacity (rejected) · NPC under
  the same rule (recommended, rejected)
- Impact: [SYS-ROUTE-HAZARDS](systems/SYS_ROUTE_HAZARDS.md), [SYS-INVENTORY](systems/SYS_INVENTORY.md), [SYS-MERCHANTS](systems/SYS_MERCHANTS.md)
- Resolves: Q-019

### DEC-033 Loans and debt, with seizure on default
- Date: 2026-10-27
- Decision: banks offer loans. Debt that is not repaid brings penalties, such as seizure of facilities.
- Reason: user requirement (second open questions form, memo)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md); open: Q-022

### DEC-032 National banks and one international bank per continent
- Date: 2026-10-27
- Changed by: DEC-104 (branches only at core towns; the user's ruling, 2026-11-03)
- Decision: each nation runs a bank with one branch in every node of city level and above; branches within
  a nation are linked. Each continent has one international bank; at its node, local coins are exchanged at
  the exchange rate.
- Reason: user requirement (second open questions form, memo)
- Impact: [SYS-BANKING](systems/SYS_BANKING.md); open: Q-021

### DEC-031 Cash in local coins; exchange only at international banks
- Date: 2026-10-27
- Decision: the player carries cash in continents' coins. Another continent's coins are obtained only by
  exchanging at an international bank node; trades are paid in the market's local coin, with no
  automatic conversion.
- Reason: aligns currency with the banking memo (DEC-032); chosen by the user over keeping the gold-unit
  purse or using gold units for bank accounts only.
- Previous: DEC-019 gold-weight purse with automatic conversion (superseded); DEC-008 automatic conversion
  at the trade (changed)
- Impact: [SYS-TRAVEL-COSTS](systems/SYS_TRAVEL_COSTS.md), [SYS-BANKING](systems/SYS_BANKING.md), [SYS-INVENTORY](systems/SYS_INVENTORY.md)

### DEC-030 Exchange rates follow price indices
- Date: 2026-10-27
- Decision: the rate between currencies follows each continent's price index, so an inflating continent's
  coin weakens.
- Alternatives: fixed mint ratio (rejected)
- Note: asked for the gold-weight purse; that purse was superseded (DEC-031), so the rule now applies to
  exchange between continents' coins.
- Impact: [SYS-BANKING](systems/SYS_BANKING.md)
- Resolves: Q-017

### DEC-029 Warehouse overflow is sold at the market
- Date: 2026-10-27
- Decision: when a player facility's warehouse is full, output that does not fit is sold at the market.
- Alternatives: stop production (recommended, rejected) · lose the overflow (rejected)
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md), [SYS-INVENTORY](systems/SYS_INVENTORY.md)
- Resolves: Q-018

### DEC-028 Facility cash flow and bankruptcy
- Date: 2026-10-27
- Decision: starting cash per industry tier comes from config; NPC output is sold at the market's current
  price; a facility whose cash runs out goes bankrupt and gets a new operator.
- Alternatives: idle until funded (rejected) · start with a few weeks of input value (rejected)
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md); open: Q-020
- Resolves: Q-016

### DEC-027 Tolls valued at the entered node's market price
- Date: 2026-10-27
- Decision: cargo is valued at the entered node's market price, or the nearest ancestor market that trades
  the good when the node does not.
- Alternatives: base price (rejected)
- Impact: [SYS-TRAVEL-COSTS](systems/SYS_TRAVEL_COSTS.md)
- Resolves: Q-015
- Amended 2026-12-25 (tile design 7.5, approved by the user): from the tile map on, the cargo is valued at the prices of the core town of the territory entered.

### DEC-026 Encounter rules
- Date: 2026-10-27
- Decision: one encounter roll per trip. Danger depends on route terrain, regional safety and cargo
  value. A loss hits cash or cargo at random, with ratios in config. Countermeasures: hiring guards and
  merchant-guild insurance. Detailed regions roll for NPC merchants; far regions apply the expected loss.
- Alternatives: roll per travel turn (recommended, rejected) · cargo only or cash only (rejected) · no
  countermeasures (rejected) · NPC exempt (rejected)
- Impact: [SYS-ROUTE-HAZARDS](systems/SYS_ROUTE_HAZARDS.md)
- Resolves: Q-014
- Amended 2026-12-25 (tile design 7.4 and 7.6, approved by the user): from the tile map on, free movement rolls once per week of movement; planned movement keeps one roll per trip.

### DEC-025 Hard terrain: longer, costlier, ships on water
- Date: 2026-10-27
- Decision: hard terrain adds travel turns and cost; sea and river routes need a ship.
- Alternatives: terrain changing encounter risk directly (recommended, rejected; terrain still feeds danger
  through DEC-026) · reduced capacity on mountain paths (rejected)
- Impact: [SYS-ROUTE-HAZARDS](systems/SYS_ROUTE_HAZARDS.md); open: Q-019
- Resolves: Q-013
- Amended 2026-12-25 (tile design 7.3, approved by the user): from the tile map on, the extra week and the higher charge of mountain routes come from the tiles.

### DEC-024 License rules
- Date: 2026-10-27
- Decision: licenses are per individual good, issued by a nation and valid inside it, bought and renewed
  every year, and required for selling only. Only some NPC merchant groups hold licenses.
- Alternatives: per category (recommended, rejected) · higher grades only (rejected) · city or continent
  scope (rejected) · permanent or earned (rejected) · gating buying too (recommended, rejected) · NPC buys
  like the player or exempt (rejected)
- Impact: [SYS-LICENSES](systems/SYS_LICENSES.md)
- Resolves: Q-012

### DEC-023 Random encounters on the road
- Date: 2026-10-27
- Decision: bandits, monsters and similar dangers occur as random encounters while travelling and reduce
  the traveller's cash or cargo.
- Reason: user requirement (open questions form, memo 3)
- Impact: [SYS-ROUTE-HAZARDS](systems/SYS_ROUTE_HAZARDS.md); open: Q-014

### DEC-022 Hard terrain shapes travel
- Date: 2026-10-27
- Decision: crossing hard terrain such as sea, rivers and mountains is treated differently from ordinary
  roads.
- Reason: user requirement (open questions form, memo 2)
- Impact: [SYS-ROUTE-HAZARDS](systems/SYS_ROUTE_HAZARDS.md); open: Q-013

### DEC-021 Special goods need a license
- Date: 2026-10-27
- Decision: trading special goods requires a license.
- Reason: user requirement (open questions form, memo 1)
- Impact: [SYS-LICENSES](systems/SYS_LICENSES.md); open: Q-012

### DEC-020 Orders beyond market stock fill partially
- Date: 2026-10-27
- Decision: an order larger than the market's stock fills up to the stock; the rest is not bought.
- Alternatives: reject the whole order (rejected)
- Impact: SYS-INVENTORY, SYS-PRODUCTION, SYS-MERCHANTS
- Resolves: Q-011

### DEC-019 [superseded] Player purse in a gold-weight unit, exchange fee in config
- Date: 2026-10-27
- Decision: the player's single purse is held in a gold-weight reference unit and converted to the local
  coin for every trade. Conversion charges a money-changer fee whose rate is a config value.
- Alternatives: the starting continent's coin (rejected) · no fee (rejected)
- Impact: [SYS-TRAVEL-COSTS](systems/SYS_TRAVEL_COSTS.md)
- Resolves: Q-010
- Superseded by: DEC-031 (cash in local coins, exchange only at international banks); the exchange fee carries over to Q-021

### DEC-018 Every facility holds cash
- Date: 2026-10-27
- Decision: all facilities, NPC and player-owned, hold cash and pay for their inputs.
- Alternatives: only player facilities pay; NPC inputs leave stock for free (recommended, rejected)
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md); open: Q-016
- Resolves: Q-009

### DEC-017 Route base fee once per trip
- Date: 2026-10-27
- Decision: the base fee is paid once per trip, not per travel turn.
- Alternatives: per travel turn (rejected)
- Impact: [SYS-TRAVEL-COSTS](systems/SYS_TRAVEL_COSTS.md)
- Resolves: Q-008
- Amended 2026-12-25 (tile design 7.4, approved by the user): from the tile map on, in free movement the base fee falls with the first road step after a settlement; the rule of once per trip stays.

### DEC-016 Specialties from terrain tags, with four effects
- Date: 2026-10-27
- Decision: nodes carry terrain tags (coast, mountain, forest...) and specialties are assigned from them
  automatically. A specialty gives: a production bonus, guaranteed presence in the node's market, a chance
  of higher-grade output, and a lower local price.
- Alternatives: specialties set per node by hand (rejected)
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md), map_nodes.csv
- Changed by: DEC-159 (a fifth effect: a specialty, or a good made from the region's own goods, can earn a protected name)
- Resolves: Q-007
- Amended 2026-11-16 (economy-flow spec 12.3): [Draft] "guaranteed presence in the node's market" still holds for the specialty cells, but a village's output no longer sells into its own cell unless something there uses the good (household demand, or an input or aid line of another facility at the village; a facility's own seed does not count). Otherwise it sells in the nearest ancestor's cell that carries the good (the parent city) and the producer pays the road's per-unit charge for the hops to the households at its node. A city carries every good the villages under it can make for sale. Village cells for goods nobody there uses stay in the layout, empty of supply; the production effects of a specialty are unchanged.
- Amended 2026-12-25 (tile design 7.1, approved by the user): from the tile map on, nodes carry terrain tags because their tile does.

### DEC-015 NPC merchants pay the same costs as the player
- Date: 2026-10-27
- Decision: NPC merchants pay travel fees and tariffs under the player's rules.
- Alternatives: exempt (rejected)
- Impact: [SYS-MERCHANTS](systems/SYS_MERCHANTS.md)
- Resolves: Q-006

### DEC-014 Tolls on entering every node, as a share of value with specialty surcharges
- Date: 2026-10-27
- Decision: a tariff is charged each time cargo enters a node along the route. It is a share of the
  cargo's value: the node's base rate, plus a surcharge on goods in the node's own specialty categories
  (protection of local producers).
- Alternatives: charged only when selling (recommended, rejected) · only at jurisdiction borders
  (rejected) · coins per unit (rejected) · single rate per node (rejected) · hand-set rate per node and
  category (rejected)
- Impact: [SYS-TRAVEL-COSTS](systems/SYS_TRAVEL_COSTS.md); open: Q-015
- Resolves: Q-004, Q-005
- Amended 2026-12-25 (tile design 7.5, approved by the user): from the tile map on, the toll is charged per territory entered by road, no longer per node entered, and inside one region there is none; a landing at a port pays as today, and the specialty surcharge stays.

### DEC-013 Capacities start as placeholder values
- Date: 2026-10-27
- Decision: cart, merchant and warehouse capacities start as placeholder config values and are tuned in
  balancing.
- Impact: [SYS-INVENTORY](systems/SYS_INVENTORY.md)
- Resolves: Q-003

### DEC-012 Weight and size per base good
- Date: 2026-10-27
- Decision: weight and size are set per base good; all four grades share them.
- Alternatives: per grade item (rejected)
- Impact: [SYS-INVENTORY](systems/SYS_INVENTORY.md), goods.csv
- Resolves: Q-002

### DEC-011 Bankrupt merchants are replaced
- Date: 2026-10-27
- Decision: a merchant group whose cash runs out goes bankrupt and is replaced by a new group.
- Alternatives: unlimited cash (rejected)
- Impact: [SYS-MERCHANTS](systems/SYS_MERCHANTS.md)
- Resolves: Q-001
- Amended (merchant exits design, 2026-12-23): the age of the oldest unpaid own debt decides, not the cash. Bankruptcy ends the debts. The same merchant starts again when its group can pay the start, else it is dormant until then.

### DEC-010 Node specialty goods
- Date: 2026-10-27
- Decision: every node has specialty goods chosen from its location, so each market stocks goods that fit
  where it is.
- Reason: user requirement (economy rules draft, memo 3)
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md); detailed by DEC-016

### DEC-009 Cargo limited by item weight and size
- Date: 2026-10-27
- Decision: every item has its own weight and size. A carrier (e.g. the cart) has a max total size and a
  max total weight, and cargo must fit both.
- Reason: user requirement (economy rules draft, memo 1)
- Impact: [SYS-INVENTORY](systems/SYS_INVENTORY.md), [SYS-MERCHANTS](systems/SYS_MERCHANTS.md), goods.csv; detailed by DEC-012, DEC-013

### DEC-008 Cross-continent trades in local coin, converted at the exchange rate
- Date: 2026-10-27
- Decision: a trade in another continent's market is priced in that continent's coin and converted with
  the current exchange rate.
- Alternatives: separate purse per continent (rejected) · single currency (rejected)
- Impact: [SYS-TRAVEL-COSTS](systems/SYS_TRAVEL_COSTS.md)
- Changed by: DEC-031 (no automatic conversion at the trade; the player pays with that continent's coins)

### DEC-007 Travel costs a base fee plus a per-unit cargo charge, and nodes levy protective tariffs
- Date: 2026-10-27
- Decision: travelling a route costs a base fee plus a charge per cargo unit. Moving goods between nodes
  is taxed by medieval protective tariffs whose rates differ per node, so tariffs are part of every
  trade decision.
- Alternatives: per-unit charge only (recommended, rejected) · free travel (rejected)
- Impact: [SYS-TRAVEL-COSTS](systems/SYS_TRAVEL_COSTS.md); detailed by DEC-014, DEC-015, DEC-017

### DEC-006 Player trades at the current price; volume feeds supply and demand
- Date: 2026-10-27
- Decision: the player buys and sells at the market's current price. The traded quantity is added to the
  market's demand (buying) or supply (selling), so it moves the price at the next repricing.
- Alternatives: instant price impact by volume (rejected) · fixed price (rejected)
- Impact: [SYS-INVENTORY](systems/SYS_INVENTORY.md)

### DEC-005 Player-owned output always goes to storage; storage is the cart plus owned sites
- Date: 2026-10-27
- Decision: output of player-owned facilities always goes to the player's storage, never straight to the
  market. Player goods live in the cart (travels with the player) and in warehouses at owned sites
  (facilities, guild halls).
- Alternatives: by control mode (recommended, rejected) · always sold at market (rejected) · cart only
  (rejected) · warehouses only (rejected)
- Impact: [SYS-INVENTORY](systems/SYS_INVENTORY.md), [SYS-PRODUCTION](systems/SYS_PRODUCTION.md)

### DEC-004 Facilities buy inputs from market stock; missing any input stops production
- Date: 2026-10-27
- Decision: a facility buys its recipe inputs from the stock of the nearest market that trades them. If
  any input is short, the facility produces nothing that week (all or nothing).
- Alternatives: scale output by the secured share (recommended, rejected) · no input limit (rejected) ·
  record inputs as demand only (rejected)
- Amended 2026-11-16 (economy-flow spec 12.4): [Draft] "the nearest market that trades them" widens to the facility's own market and then each ancestor market that carries the good, nearest first, after its input store; the all-or-nothing rule counts the store and all of those cells together. Units from an ancestor pay the road's per-unit charge to the households of the facility's node. Aids (tools, seed) follow the same reach and post requests.
- Impact: [SYS-PRODUCTION](systems/SYS_PRODUCTION.md)

### DEC-003 NPC merchants trade by arbitrage with real cargo and travel time
- Date: 2026-10-27
- Decision: merchant groups pick trades by price gap minus transport cost; they carry cargo with a
  capacity, and travel takes the route's turns. Merchants of aggregate (far) nodes are approximated by
  node-to-node trade flows proportional to price gaps.
- Alternatives: fixed trade routes (rejected) · abstract supply-demand levelling (rejected) · trade only in
  detailed regions (rejected)
- Impact: [SYS-MERCHANTS](systems/SYS_MERCHANTS.md)

### DEC-002 Quality grades are independent items
- Date: 2026-10-27 (recorded from the architecture phase)
- Decision: 20 categories x 50 goods x 4 grades = 4,000 independent items, each with its own market cell.
- Alternatives: one item per good with a quality multiplier (rejected)
- Impact: [00_Architecture.md](00_Architecture.md), goods.csv

### DEC-001 Hybrid simulation architecture
- Date: 2026-10-27 (recorded from the architecture phase)
- Decision: plug-in modules + sparse SoA markets + Q47.16 fixed-point math, turn = 1 week, LOD between
  detailed and aggregate nodes.
- Reason: modular growth plus determinism and Android-scale cost
- Impact: [00_Architecture.md](00_Architecture.md)
