---
doc: DATA-FORMATS
title: Data formats and config keys
status: final
updated: 2026-12-20
---

# 02 — Data Formats

All files live in `data/free` (the free-mode catalogue) and `data/fullscale` (the full-scale world). CSV with a header row; lines starting with `#` and blank lines
are ignored; quote fields containing commas (a quote only opens a field as its first character).
Integers outside the int range, numeric enum values and unterminated quotes are load errors. Keys are the stable identity; dense ids are assigned in
file order at load. Any change to these files changes the data hash, so older saves are rejected —
except `config.csv`, which is hashed by its effective values (see below).

## goods.csv (required)

| column | meaning |
|---|---|
| key | base good key (unique) |
| category | category key; categories are created in order of first appearance |
| base_price | Mid-grade reference price in coins |
| base_demand | weekly demand of a village market (scaled by level weight) |
| weight | weight of one unit, shared by all grades (optional, default 1) |
| size | size (volume) of one unit, shared by all grades (optional, default 1) |
| stage | `raw`, `material` or `product` (DEC-137) |
| era | 1 to 4: the first era whose world loads the good; a world holds the goods up to its last era |
| tags | `|`-separated: `consumer` (needs base_demand above 0), `capital`, `power`, `crop`, `precious`, `treasure` (kept after purchase), `upgrade_part`, `licensed` (selling needs a license), `made_to_order`, `preserved` (home-grown units are kept, not sold) |
| home_output | units a village's households grow per 1,000 people a week (optional) |
| class | `necessity`, `semi` or `luxury` (optional, default necessity); sets the price elasticity ([Draft], `semi` DEC-091) |

Each row expands to 4 items (`key@low`, `@mid`, `@high`, `@best`) with prices scaled by
`grade.<grade>.price_permille` (defaults 600 / 1000 / 1800 / 3500).
Good id = `baseIndex * 4 + grade`.

`spoil_permille`: share of a stored lot lost each week, 0 to 1000 (DEC-154).

## harvest.csv
`good,climate,start_week,length_weeks` (DEC-153): the season of a good in a climate, in weeks of a northern year; the southern hemisphere adds 26. A good without a row has no season.

## food_groups.csv
`group,fresh,preserved` (DEC-155): one fresh good and the preserved goods that stand in for it, separated by `|`.

## recipes.csv

`recipe,role,good,grade,qty` — one row per input (`in`), aid (`aid`) or output (`out`), weekly at level 1. A recipe has
at most one `aid` row, or it does not load. The aid raises quality when the first output's good has `necessity` written
in its `class`, and volume otherwise (DEC-149).

## facilities.csv

`key,tier,state_owned,strategic,core_only,terrain,recipe_e1,recipe_e2,recipe_e3,recipe_e4` — tier is `Primary`,
`Secondary` or `Tertiary`; `state_owned` (optional, 1) gives facilities of the type to their nation's state
enterprise. `recipe_e<n>` names the recipe used from era n on (empty before the facility exists; the first
non-empty cell is the type's first era). `terrain` (optional, tags separated by `|`) lets the type stand only on nodes carrying one of the
tags; a primary facility stands only on its terrain. Spawn counts per node come from `producers.<level>.<tier>`
in config; the facility type is picked deterministically among that tier's defs that fit the node's terrain and
whose inputs are all made in the node's subtree, or among the primary defs that fit when none qualifies
(DEC-069). A type whose terrain is exclusive (see specialties.csv) is not picked: `producers.per_continent` of it
(default 3) spawn in the villages carrying its tag (DEC-137).
A world keeps every recipe of a type up to its last era as the type's methods; each must make the same good first.

## eras.csv

One row an era, 1 to 4: `population_permille,income_permille,facility_level_cap,merchants_<level>` set the start in
that era. `machine_good,machine_units` (optional): the machine a workshop builds in for a method of the era, and how
many for each level. Without a good the units are 0; the first era has no machine.

## research.csv

`trade,era,points,before` — the research tree. A node is one trade (the category of a type's first output) in one era
from 2 on and opens that trade's methods of the era. `points` is the work until it is finished, `before` the nodes that
must be finished first, as `trade:era` separated by `|`, each of the same era or an earlier one. A world whose last era
is later than 1 needs the file: every method after the first era has a node, every node opens a method, and no node
waits for itself.

A load names the era in use at the start and the last era held (`EraSpan`). Both are part of the data hash, except for
a world of the first era alone, whose hash is that of the files.

## events.csv

`key,level,category,target,mul_permille,duration,chance_permille` — rolled per node of `level` each
turn; `category` may be `*`; `target` is `Supply`, `Demand` or `Value`. Supply/Demand modifiers scale
weekly flows, so any duration >= 1 works. A `Value` event must last at least the longest repricing
period among its level and the levels below it, or loading fails.

## market_profiles.csv (required)

`level,category,grades` — which goods markets of a level carry. `category` and `grades` accept `*`;
grades may be a list such as `Low|Mid`. Drives the sparse market layout and therefore memory. Optional `tag` column: the row matches only goods carrying that good tag (empty = any; an unknown tag is a load error).

## map_nodes.csv / map_routes.csv

- Nodes: `key,name,level,parent,tags`. `core` (optional, DEC-101) names the town or village at the heart of a continent, nation or region; empty takes its first town. Continents have an empty parent. A node's parent must be one level
  up, except villages, which may hang off a city or a region. `tags` (optional) lists terrain tags
  separated by `|`; every tag must appear in `specialties.csv`. `tariff_permille` and
  `specialty_surcharge_permille` (optional, empty = config default) set the node's toll rates.
  `international_bank` (optional, 1) marks the continent's international bank: at most one per continent,
  at city level or above. `danger_permille` (optional, region nodes only) is the region's road danger
  factor. `port` (optional, 1) marks a port; water routes must run between ports. `population` (optional, empty = the
  level's default) sets the node's starting population.
- Routes: `from,to,travel_turns,cost_per_unit,base_fee` (directed; add both directions for two-way
  travel). `base_fee` is optional (default 0) and paid once per trip. `terrain` (optional) is `Road`,
  `Mountain`, `River` or `Sea`; river and sea routes are water. `paved` (optional, 1) paves a land route
  from the start.

`climate` (`warm`, `temperate`, `cold`) and `hemisphere` (`north`, `south`) set the harvest calendar (DEC-153). A blank takes the parent's; a continent must carry both.

## specialties.csv

`tag,good,kind` — a terrain tag makes `good` a specialty of every node carrying the tag. `kind` is `affinity`
(the tag favours the good) or `exclusive` (a primary producer must stand on the matching tag).
Other tiers are exempt under DEC-147. Several rows per tag add up. The tag vocabulary of
`facilities.csv` and `map_nodes.csv` is the set of tags listed here. Optional.

## Precious goods and recipes (DEC-147)

Both maps tag `solith`, `argen`, `solith_jewellery` and `argen_plate` as `treasure`. Households keep purchases and exclude their own listed treasure from available supply. A piece contains two units of its metal at its own grade. Low, Mid, High and Best use the grade price factors of 600, 1000, 1800 and 3500 fine thousandths per unit [Draft]. `argen_fittings` remains an upgrade part outside the treasure balance.

[Draft] The Mid metal input rows in `recipes.csv` cover the following batches. Fittings have a nominal cost of one argen each.

| Recipe | Metal | Era 1 | Era 2 | Era 3 | Era 4 |
|---|---|---|---|---|---|
| `goldsmith_e1` through `goldsmith_e4` | solith | 6 | 10 | 16 | 24 |
| `silversmith_e1` through `silversmith_e4` | argen | 8 | 15 | 25 | 40 |

The `sp_solith` and `sp_argen` sites remain exclusive to their respective primary mines. The maps add 14 sites in fullscale and 3 in free. The core-only Tertiary facility `transmutation_works` has no terrain requirement and only a `recipe_e4` entry. [Draft] `transmutation_e4` takes 40 `alchemic_reagent` and 10 `copper` for 40 `solith`, all Mid. The crown has first refusal. Mining rights, quotas and the extra mine demand from the crown do not apply to the works.

## Merchant exit save sections

| Section | Version | Contents |
|---|---|---|
| `agents.contracts` | 19 | After the earlier books: the partnership book (form of each company, stakes, working accounts, capital debts) and the exit book (per row the weeks of dormancy, bankruptcy, restart, credit loss and wait; its estate with batches, liens, claims and stored goods). Dismissals carry their cause. Version 16 adds, at the end, the damages and delay penalties that open carriages could not pay (first week unpaid, interest of each) (an unpaid agency commission is a debt of the consignor in the debt list). Version 17 adds the part of the company tax that each place collects in the open quarter (DEC-159), version 18 the seals of names on loaded goods; versions 15 to 17 load too: before 16, what is unpaid counts as late from the week of loading; before 17, the open quarter pays whole. A save is refused when the amount of a debt (for a custody claim the whole of it, with the part already paid) or the delay penalty of a carriage is above 140,737,488,355,327 (interest stops there too), when such a penalty is negative, when an agency of version 16 or later holds a commission balance or a version 15 debt list a commission, or when the late damages of a carriage are of a week to come or its cargo is still aboard. |
| `agents.company_members` | 1 | The book of founded companies (DEC-160), lowest group first: per company its kind, its state and the week that began, whether it is behind on a debt, the count of its shares (0 unless a joint-stock company), and its members in the order they joined (holder, stake, base for losses, liability, the week an estate took the stake over). A save is refused when a company, a holder or an amount does not fit |
| `agents.company_shares` | 1 | Joint-stock company holdings: `company` (i32 group ID), `holder` (i32 shareholder ID), `count` (i64 shares), `since` (i32 week a merchant estate acquired the shares, otherwise -1), and `inherited` (u8, 1 for an inherited holding exempt from the one-company founder rule, otherwise 0). A fund may only hold shares of a company in its own nation. Each company and holder pair occurs once, counts are positive, and each company’s holdings sum to its share count in `agents.company_members`. |
| `stats.merchant_exits` | 2 | Counters since the start: bankruptcies and dismissals by cause (version 2 adds those because the company stopped; version 1 loads with 0), write-offs by rank and bearer, recoveries, dormant weeks, calls, distributions, working shares |

Transfer kinds: 49 `ProfitShare`, 50 `PartnerDistribution`, 51 `EstateRecovery`, 52 `BondSale` (what a house or the crown pays another holder for a bond), 53 `CrownLoan` (what a king or a noble lends the state outside the bonds, and its principal coming back), 54 `TollPart` (the noble's part of a territory's tolls), 56 `MakersPart` (what a workshop gets when others carry its named goods out of the region). Debt kinds: 11 `OwnUpkeep`, 12 `OwnRouteFee`, 13 `Claim` (the unpaid part of an insurance claim), 14 `Commission` (an unpaid agency commission). Group kind 11 is the estate of a merchant.

## Coinage and metal save sections (DEC-146, DEC-147)

| Section | Version | Contents |
|---|---|---|
| `economy.coinage` | 3, or 4 with hoarded coins | Continental targets, issuer and fineness ledger, national bullion, carry, offers, costs and flows |
| `economy.currency` | 4 | Currency state without a mint multiplier |
| `agents.policy` | 2 | No mint step. Lobby kind 3 is unused and other kinds retain their numbers |
| `economy.markets` | 15 | The first arrival of the current quarter, from which deliveries join; the lots of an older save stay as they are. Since 14: lots can belong to nobles and nations, and a bullion offer represents the same units as its lot |
| `economy.mining_rights` | 2 | Rights by mine, with the units dug this year and last year, and quotas by nation and metal. Version 1 lacks last year's units: a save from between two years (week 0 after the first year) still holds the ended year as this year's units, which become last year's on loading; every other version 1 save is read with each mine's share in their place |
| `economy.treasure` | 1 | Treasure holdings by owner |
| `economy.metal_flows` | 1 | World physical balance counters by metal |
| `stats.history` | 29 | Filings include outside equity. Annual metal accounts (in-year pre-emption, closing counters and the latest coinage and metals publication) always follow the journal. After them come the statistics series (table below). Only version 29 loads. All other versions are refused without conversion. |

### The statistics series of `stats.history` (version 29)

All values are integers or raw `Fx`. Version 25 added a goods position to the changes of a group's owner and
the money totals to the regional records; version 27 the transfers of the merchant exits; version 28 the numbers of requests, which name three kinds of poster; version 29 the royalties, a kind of transfer. The section is outside the world hash, and no rule of the game reads it.

| Part, in order | Contents |
|---|---|
| Boundary flows | The lines of the GDP boundary by region, for the open week, the open quarter and the closed quarters and years |
| Public wages | The marks that tell which source paid a wage of the national wallet |
| Reference prices | Year-2 mean price of each good and exchange rate of each continent, set once at the close of year 2 |
| Published figures | GDP by production and income with its memo lines, real GDP and deflators, money, velocity, the quantity check and the real rates, by scope, for the closed quarters and years |
| Okun moments (H9) | Yearly moments of unemployment and the output gap by scope, Q32 |
| Bond rates (H3) | The rate each issuer's bonds accrue at, at the last 20 quarter ends |
| Price moments (H1) | Mean and variance of each market cell's weekly log price change, Q32 |
| Demand moments (H6) | Moments of sales and unit value by scope and good |
| Idle reasons (H5) | Capacity weeks by region, facility definition and reason |
| Shares (H2) | Share prices and each continent's share index at the last 20 quarter ends |

DEC-146 removes `currency.mint_permille`, `currency.gold_reserve`, `currency.silver_reserve`, `currency.coins_per_gold`, `currency.coins_per_silver`, `currency.endowment_spread_permille` and `policy.inflation_opposition_permille`.

## Owner habits and aid policies (DEC-150)

| Section | Version | Contents |
|---|---|---|
| `agents.groups` | 2 | Adds `aid_habit` after `is_player`, one byte a group: 0 calculating, 1 customary, 2 frugal, 255 for a group added since the last production week, drawn then. A version-1 section loads with every group customary. |
| `agents.development` | 4 | A project names its places (`node`, `to`), its tiles and whether a road project paves. After `projects`: the aid policies (kind 0 mandate or 1 subsidy, nation, base good, end year), then `aid_runs`, `aid_aided` and `aid_lined` (per float and base good: last production week's facilities whose first output is that good that ran, with or without an aid line; those that ran aided; and those that ran with a recipe that has an aid line, which makes the good a candidate for both aid policies, user 2026-12-22). An older section is refused. |

The event `AidPolicyEnacted` (kind, nation node, base good, turn) is published when a nation enacts an aid policy; it is not yet listed in `event_record.rs`. Production observes the state's part of an aid as `ProductionClass::AidSubsidy`.

## config.csv

`key,value` pairs; every key has a code default (`SimulationConfig`). Unknown keys are load errors
(typos would otherwise fall back to the default silently). The data hash uses the effective value of
every key, defaults included: comments, row order and restating a default do not affect saves, while
changing a default in code does.

| key | default | meaning |
|---|---|---|
| tier.<level>.period / .offset | see 00_Architecture | price-update cadence |
| demand.<level>.weight_permille | continent 40000 ... village 1000 | base demand weight |
| demand.necessity_elasticity_permille, demand.luxury_elasticity_permille, demand.max_cheap_permille | 500, sample data 600; 1500, 2000 | demand curve; necessity elasticity is the mean over quintiles ([Draft], DEC-112) |
| demand.<grade>.luxury_share_permille | 0 / 0 / 500 / 1000 | how far each grade of a necessity is bought like a luxury ([Draft]) |
| households.<level>.population, households.<level>.income_permille | 20000 / 10000 / 4000 / 2000 / 500; 300 / 300 / 300 / 500 / 2000 | default population and weekly income per head in thousandths of a coin ([Draft]; P13d replaced `households.<level>.income`, 4 / 4 / 3 / 3 / 2 coins) |
| households.q1..q5.income_share_permille | 20, 30, 50, 100, 800 | income share per quintile, poorest first; must sum to 1000 ([Draft]) |
| households.income_response_permille, households.income_max_change_permille | 500, 500 | yearly income change toward measured income: share of the gap, cap as a share of the larger value ([Draft]; cap was 50) |
| households.need_memory_weeks | 52 | a necessity counts toward population change if offered within this many weeks (DEC-067, [Draft] value) |
| households.budget_weeks | 26, sample data 13 (DEC-095) | households spend at most their cash over this many weeks a week ([Draft]) |
| markets.trader_float_permille | 100, sample data 900 (DEC-094) | share of the starting money nobody holds that goes to the traders' floats; households get the rest ([Draft]) |
| markets.producer_float_permille | 500 | share of a float, as the week starts, that producers may be paid from |
| labor.base_employment_permille, labor.min_employment_permille, labor.max_employment_permille | 900, 500, 1000 | employment rate at long-run activity, and its limits ([Draft]) |
| labor.response_permille, labor.long_run_response_permille | 500, 125 | quarterly share of the way toward the target rate, and of the long-run level toward activity ([Draft]) |
| labor.merchant_wage_permille, labor.merchant_buffer_permille | 100, 1000 | weekly wage share of a group's cash above the buffer, at full employment; the buffer as a share of starting cash. A member of a trading company or carrier pays on its own capital only; direct hires pay nothing ([Draft]) |
| labor.<level>.wage_weight_permille | 3000 / 3000 / 2500 / 2000 / 1000 | wage per head by level (DEC-076) |
| noble.royal_share_permille, noble.city_share_permille, noble.village_share_permille, noble.aid_permille, noble.protection_permille, noble.spend_permille | 100, 100, 100, 200, 500, 20 | houses' tax shares, yearly aid, protection owed, weekly spending (DEC-076) |
| labor.village_wage_away_permille | 500 | share of village facility wages paid to the nation's towns (DEC-077) |
| migration.max_share_permille, migration.start_free_permille, migration.flee_permille, migration.broken_contract_factor, migration.jobs_per_facility_level | 0, 200, 10, 3, 100000 | migration limits and jobs (DEC-079) |
| migration.vacancy_permille, migration.emancipation_lead_years, migration.freed_per_year_permille, migration.redemption_years, migration.redemption_permille, households.urban_penalty_permille | 200, 3, 100, 49, 50, 0 | emancipation, redemption and the urban penalty (DEC-079) |
| facility.expansion_bonus_permille, facility.max_level, facility.unaided_output_permille | 0, 5, 700 | expansion and output without tools (DEC-080, DEC-081) |
| facility.aided_grade_up_permille | 200 | share of a necessity's output its aid moves one grade up, 0..1000 ([Draft], DEC-149) |
| aid.habit_calculating_permille, aid.habit_customary_permille, aid.habit_frugal_permille | 500, 300, 200 | shares of owner groups by habit toward aids; must sum to 1000 ([Draft], DEC-150) |
| aid.subsidy_share_permille, aid.policy_years | 500, 3 | share of an aid's cost an aid subsidy pays (0..1000), and the years an aid policy lasts (at least 1) ([Draft], DEC-150) |
| aid.mandate_price_permille | 1200 | a necessity whose mid grade at the capital costs more than this share of its anchor gets an aid mandate ([Draft], DEC-150) |
| facility.output_wage_permille, state.public_wage_permille | 0, 0 | wages by output and public town wages (DEC-082) |
| merchants.vehicle{0,1,2}.capacity_permille, merchants.vehicle_cash_times, merchants.vehicle_wear_permille | 1000, 3, 100 | merchant vehicles (DEC-084) |
| merchants.sell_to_households | 1 | an arriving group sells necessities to the households first, at the price (DEC-124) |
| credit.bill_sale_discount_permille, merchants.reserve_upkeep_weeks | 150, 2 | the bill market's discount on what can be collected, 0 closes it; weeks of upkeep a group keeps in coins when it buys (DEC-122) |
| merchants.class<0-3>.vehicle | 0 | the vehicle each capital class starts with: 0 pack, 1 cart, 2 wagon (DEC-121) |
| merchants.era_start_vehicle | 0 | 1: no group starts on a vehicle whose good the era has not loaded; it takes the best loaded one below its class vehicle (merchant plan Task 2) |
| merchants.vehicle{0,1,2}.cost_permille, .danger_permille, .premium_permille, .cash_times; merchants.risk_aversion; orders.lead_weeks, orders.expiry_weeks; production.forecast_enabled, production.forecast_min_permille | 1000, 1000, 1000, 3; 1; 8, 52; 0, 100 | DEC-085; goods.csv gains made_to_order |
| core.absorb, core.stacking, core.demand_weighted | 1, 0, 1 (DEC-104) | classes hold no market; strength by highest or sum; cores keep their classes' demand per head ([Draft]) |
| core.continent.weight, core.nation.weight, core.region.weight, core.wage_permille, core.demand_permille | 3, 2, 1, 100, 50 (DEC-104) | a core's strength, and what a point is worth ([Draft]) |
| lod.mode | 1 (DEC-100) | 0 detail around the player, 1 every node detailed, 2 every node aggregate; for measuring |
| merchants.join_permille, merchants.member_fee_permille, merchants.support_floor_permille, merchants.support_share_permille, merchants.member_premium_permille | 0, 50, 200, 100, 500 | merchant associations (DEC-086) |
| state.strategic_subsidy_permille; contract.per_nation, contract.min_stock, contract.stock_weeks, contract.term_weeks, contract.base_discount_permille, contract.discount_per_unit_permille, contract.max_discount_permille | 0; 0, 200, 26, 52, 50, 1, 250 | DEC-087; facilities.csv gains strategic |
| contract.min_weeks, contract.max_weeks, contract.deposit_permille (replacing contract.term_weeks) | 8, 104, 200 | contract term and deposit (DEC-088) |
| contract.demand_share_permille, contract.credit_weeks | 500, 8 | contract volume and credit check (DEC-087) |
| food.{low,mid,high,best}.price_permille, food.{low,mid,high,best}.demand_permille | 0 (off) | food and drink grade prices and demand split (DEC-090, DEC-091) |
| production.forecast_primary, production.forecast_household_permille, production.forecast_cover_permille; investment.min_plan_permille | 0, 1000, 1000; 0 | market plans that reach raw goods; investors skip goods whose makers run below the share (DEC-091) |
| demand.semi.{low,mid,high,best}.luxury_share_permille | 250, 650, 900, 1000 | how far a semi-necessity is bought like a luxury (DEC-091) |
| traders.loan_share_permille, traders.loan_keep_weeks, traders.bank_loan_share_permille, traders.loan_interest_permille, traders.loan_weeks, traders.loan_repay_permille | 0 (sample data 10, DEC-094), 26, 0, 50, 52, 250 | loans to the traders' float, off while no share is set (DEC-092) |
| investment.payback_years, investment.max_per_node, investment.projects_per_node | 0, 24, 2 | NPC investment (DEC-080); the last one holds for the town's investor and for each family that holds a facility there |
| migration.emancipation_earliest_years | 0 | years before emancipation can be enacted (DEC-080) |
| tax.household_permille, tax.company_permille | 100, 100 | yearly income tax (DEC-071) |
| state.defense_permille, state.defense_maintenance_permille, state.defense_interval_weeks | 50, 200, 4 | defense as a share of the yearly budget, maintenance on top, weeks between purchases (DEC-072) |
| state.project_share_permille, state.projects_per_year, state.project_weeks, state.road_score_permille, state.trade_score_permille | 500, 3, 16, 120, 100 | share of the reserve above target for the year's plan; most per year; weeks each; what paving, and harbors and highways beyond their import bill, score against other needs ([Draft]) |
| state.defense_safety_cost_per_route, state.defense_max_safety_permille | 15000, 600 | yearly defense per route for a full danger cut, and the most it cuts (DEC-074) |
| state.subsidy_share_permille, state.subsidy_rate_permille, state.subsidy_years, state.subsidy_max_per_nation | 300, 200, 3, 2 | share of the excess subsidies may pay in a year; rate on output's value; length; most at once (DEC-074) |
| households.base_growth_permille, households.growth_response_permille, households.max_growth_permille, households.max_decline_permille | 8, 40, 13, 40; sample data 5, 20 (DEC-112) | yearly population change at full necessity supply, per full shortfall, and limits (DEC-074) |
| state.farmland_cost, state.mine_cost, state.harbor_cost, state.highway_cost_per_turn | 5000, 8000, 10000, 1000 | project costs ([Draft]) |
| state.land_bonus_permille, state.land_max, state.harbor_bonus_permille, state.harbor_max, state.highway_bonus_permille | 100, 5, 100, 3, 200 | output and charge bonuses of projects ([Draft]) |
| state.facility_levy_permille | 500 | share of a state enterprise's dividends the state collects ([Draft]) |
| merchants.<level> | 50/50/30/10/3 | merchant groups per node |
| merchants.class<0-2>.start_cash, merchants.class<0-2>.share_permille | 9500/1800/100, 100/300/400 | starting cash and share of the top, average and most common classes; the rest start with player.start_cash (DEC-119) |
| facility.shares, facility.max_outside_permille | 100, 490 | shares a facility starts with, and the share of those outstanding that holders other than its group may hold (DEC-129, DEC-145; replaces `facility.max_listed_shares`) |
| bank.private_start_capital_permille, bank.shares | 100, 10000 | a continent's private banks' start capital as a share of its coin supply, split evenly; shares a bank starts with (DEC-145, [Draft]) |
| bank.term_weeks, bank.term_safety_weeks, bank.term_margin_permille | "26,52,104", -1, 200 | time-deposit terms, a quoted rising list; weeks a bucket must mature after a loan's last instalment, -1 for the grace period plus the auction length; the bank's share of a bucket's interest (DEC-145, [Draft]) |
| bank.policy_loan_share_permille | 500 | share of the national wallet's excess over the reserve target that policy loans may use (DEC-145, [Draft]) |
| bank.invest_share_permille, bank.liquidity_floor_permille | 20, 500 | share of its capital above the floor a bank offers for shares and bonds a week; the floor as a share of its start capital (DEC-145, [Draft]) |
| bank.fund_fee_permille, bank.dividend_permille | 10, 500 | a fund's yearly fee on its value; share of a quarter's profit a bank pays as dividends (DEC-145, [Draft]) |
| bank.min_capital_permille, bank.resolution_weeks | 100, 13 | book capital, as a share of the start capital, under which a bank rests; weeks under it before it is recapitalised (DEC-145, [Draft]) |
| bank.buyback_above_permille, bank.buyback_permille | 1500, 200 | book capital over start capital above which a trade bank buys back; share of the quarter's profit it spends (DEC-145, [Draft]) |
| share.regroup_ratio, share.buyback_cash_permille, share.buyback_permille | 10, 2000, 500 | the ratio of a bonus issue and a consolidation, and the multiple of the reference price that calls for one; a facility's cash over its working cash above which it buys back; share of the excess it spends (DEC-145, [Draft]) |
| bills.guarantee_fee_min_permille, bills.guarantee_fee_max_permille, bills.guarantee_required_face | 10, 50, 1000 | the trade bank's commission on a guaranteed bill's face, lowest and highest; the face above which a bill needs a guarantee (DEC-145, [Draft]) |
| post.postage_per_1000_people, post.postage_per_unit, post.order_fee_permille | 2, 1, 10 | weekly postage per thousand people of a node and per facility or merchant group; a money order's fee (DEC-145, [Draft]) |
| market.credit_share_permille, market.credit_weight_permille, market.momentum_permille, market.reversion_permille, market.weekly_move_permille, market.premium_floor_permille, market.premium_cap_permille | 5, 250, 900, 300, 30, 200, 10000 | margin borrowing a week as a share of the room; the premium's moves by credit, the last quarter's change and the pull back to one; its weekly limit and bounds (DEC-131) |
| market.idle_weight_permille, market.property_idle_weight_permille, market.repay_permille, market.crunch_debt_share_permille | 400, 20, 200, 100 | new idle money's weight in what buyers expect, on an exchange and on land; margin debt paid off a year; a property market's share of the bank's loans for its burst to stop credit (DEC-131) |
| state.max_per_node | 24 | the most facilities standing at a node where the state opens one, a subsidised producer or a land project's (DEC-135) |
| land.rent_ppm, land.rent_years, finance.crunch_lifts_rates, share.group_list_premium_permille, share.group_buyback_premium_permille | 30, 10, 1, 1300, 800 | land rent as parts per million of the node's yearly income and its years in a plot's value; a crunch lifts rates; the premiums at which groups list their shares and buy them back (DEC-134) |
| short.licence_fee, short.licence_deposit, short.licence_weeks, short.open_permille, short.call_permille, short.fee_permille, short.max_lent_shares | 1000, 5000, 52, 1500, 1300, 50, 20 | short selling: the licence's fee, deposit and weeks of trading; the deposit's share of the shorts' value on opening and its call line; the lender's yearly fee; the most shares lent on one asset (DEC-133) |
| venture.per_continent, venture.shares, venture.capital, venture.voyage_weeks, venture.loss_permille, venture.min_margin_permille, venture.value_years | 3, 100, 20000, 26, 100, 200, 2 | trading ventures: per continent, shares, capital, a voyage's weeks, the share lost, the least margin, years of profit in the value (DEC-132); `market.venture_idle_weight_permille` is deleted (DEC-152) |
| fund.short_permille | 50 | the most a bank's fund sells short while its continent's market is heated, per mille of the fund's value (DEC-152 S3) |
| market.heated_permille, market.burst_permille, market.leverage_limit_permille, market.burst_drop_permille | 1500, 2500, 600, 300 | published lines: heated and burst on price over fundamental, the leverage limit, the fall at a burst (DEC-131) |
| bank.margin_call_permille, bank.margin_call_weeks | 750, 2 | the debt's share of the collateral that calls for margin, and the weeks before shares and land are sold (DEC-130) |
| land.<level>.plots, land.<level>.value | 10/10/10/40/12, 2000/2000/2000/1500/500 | plots per node and a plot's value when all are free (DEC-128) |
| households.alms_permille, households.luxury_wealth_permille, households.luxury_wealth_cap_permille, households.luxury_tax_permille | 20, 1000, 4000, 100 | the top quintile's weekly alms limit; luxury demand per year of income held and its cap; the tax on luxury purchases (DEC-127) |
| demand.necessity_choke_permille | 5000 | price / anchor from which households buy no necessities; below it necessities follow a constant-elasticity curve (DEC-126) |
| facility.repurpose_cost_permille | 500 | share of the new type's value that a change of use costs (DEC-125) |
| facility.close_loss_years | 999 | losing tax years in a row that close a facility; 999 is off (DEC-120) |
| merchants.<level>.max_weight, merchants.<level>.max_size | 4000/4000/2000/1000/400, 3200/3200/1600/800/300 | cargo limits per merchant group ([Draft]) |
| merchants.<level>.upkeep, merchants.bankrupt_weeks | 50/40/30/20/10, 5 | weekly upkeep of a detailed group, age in weeks of its oldest unpaid debt that makes it bankrupt ([Draft]) |
| merchants.profit_share_trading_permille, merchants.profit_share_carrier_permille | 500, 500 | the company's part of a member's profit; the rest is the member's working share ([Draft]) |
| merchants.trade_weeks_trading, merchants.trade_weeks_carrier | 8, 8 | weeks of upkeep in a member's working cash above `merchants.reserve_upkeep_weeks` ([Draft]) |
| merchants.capital_ceiling, merchants.loss_limit | 5, 3 | in working cash: the most capital a company puts into a member, and the loss that dismisses it ([Draft]) |
| merchants.partner_reserve_weeks | 13 | weeks of wages a company keeps before it pays its partners ([Draft]) |
| merchants.stall_weeks, merchants.idle_weeks | 13, 26 | weeks below working cash without a trip, and weeks without any work, that dismiss a member ([Draft]) |
| merchants.loan_default_weeks, merchants.bill_default_weeks | 26, 13 | overdue weeks after which a loan or a recourse bill makes its merchant bankrupt; the first must be above `bank.grace_weeks` ([Draft]) |
| merchants.exit_wait_weeks | 13 | longest wait of a bankrupt for its clients' goods or for room at the shelf ([Draft]) |
| merchants.restart_wait_weeks | 52 | least weeks from one bankruptcy to the restart after the next ([Draft]) |
| merchants.loan_wait_weeks | 52 | weeks without a new loan or bill after one was written off ([Draft]) |
| merchants.traits, merchants.rumors | 1, 0 | merchant traits; judging prices by memory and rumor ([Draft]) |
| merchants.weigh_sales | 1 | groups weigh selling here against carrying the load on; 0 sells all on arrival (DEC-093) |
| merchants.judge_hops | 1, sample data 3 (DEC-095) | how many markets ahead a group values a load |
| merchants.bids | 0, sample data 2 | 1: a group with nothing to buy bids for what it would carry (DEC-095); 2: also when it leaves with something else, if the missing load pays more (DEC-096) |
| merchants.return_home | 0, sample data 1 (DEC-095) | a group stranded above its home with nothing to carry comes back down empty |
| merchants.cross_level | -1, sample data 2 (DEC-096) | the lowest level whose groups sail between continents; -1 none |
| merchants.cross_flow_permille | 0, sample data 650 (DEC-066) | share of the normal flow that aggregate trade moves between continents |
| markets.trader_spread_permille | 0, sample data 250 (DEC-098) | traders pay sellers the price less this margin |
| traders.float_keep_weeks, traders.float_payout_permille | 0 off, sample data 8; 20 (DEC-098) | weeks of households' wishes a float keeps; share of the excess paid to the nation's households a week ([Draft]) |
| merchants.flow_wage_permille | 0, sample data 1000 (DEC-098) | share of an aggregate flow's margin paid as wages at the origin ([Draft]) |
| merchants.cautious/normal/aggressive.loss_aversion | 0 uses merchants.risk_aversion; sample data 3, 2, 1 (DEC-099) | how many times a loss weighs against the same gain ([Draft]) |
| merchants.must_act | 1 (DEC-106, DEC-107) | a group that did nothing sets off, if it can pay for a trip |
| merchants.count_trip_costs | 0, sample data 1 (DEC-099) | a trip's upkeep and expected losses count when choosing a load ([Draft]) |
| merchants.hedge_fee_permille, hedge_floor_permille, hedge_fall_permille, hedge_bank_share_permille | 0 off, 850, 150, 100; sample data 8, 900, 150, 100 (DEC-099) | price cover ([Draft]) |
| merchants.hedge_swing_factor, hedge_chance_max_permille | 2, 500 (DEC-099) | the chance of a fall in price: the good's mean weekly change in the nation x weeks of the trip x the factor, at most the second ([Draft]) |
| merchants.judge_coin_units | 0, sample data 20 (DEC-096) | a market whose traders cannot pay for this many units is no market when judging a load; 0 off |
| merchants.port_crossers | 0, sample data 1 (DEC-096) | a large enough group based at a port sails whatever its personality |
| bank.international_balance | 0, sample data 1 (DEC-096) | nations keep their international bank between its starting share of the coin supply and twice that |
| producers.per_continent | 3 | facilities of each continental type (DEC-096) |
| credit.bill_cap_weeks | 0 off, sample data 8 (DEC-097) | a nation's traders may owe this many weeks of households' wishes in bills |
| credit.bill_weeks, credit.bill_discount_permille, credit.bill_repay_permille, credit.bill_default_weeks, credit.bill_bank_floor_permille, credit.bill_producers | 8, 20, 250, 26, 500, 0 | a bill's term; the bank's discount; share of the float that pays due bills a week; weeks overdue before protest; the share of its reserve target the bank keeps; producers take bills too ([Draft]) |
| credit.bond_buy_permille, credit.bond_keep_weeks, credit.bond_group_keep_times | 5, 26, 2 | share of idle money offered for bonds a week; weeks of spending households keep; times its starting cash a group keeps ([Draft]) |
| credit.state_debt_permille, credit.state_bond_interest_permille, credit.state_bond_weeks | 0 off, sample data 300; 40; 1040 | a nation's debt limit as a share of its coin supply; yearly interest; term ([Draft]) |
| credit.company_debt_permille, credit.company_bond_interest_permille, credit.company_bond_weeks, credit.company_default_weeks | 0 off, sample data 500; 70; 520; 26 | a group's debt limit as a share of its facilities' value; yearly interest; term; weeks behind before default ([Draft]) |
| credit.limited_debt_permille | 0, sample data 250 | the debt limit, in place of `credit.company_debt_permille`, of a founded company in which too few answer beyond their stake (DEC-160, [Draft]) |
| company.members_max, company.least_stake | 5, 50000 | the most who found a company together; the least a purse puts in ([Draft], DEC-160) |
| company.merchant_keep_permille | 1000 | what a merchant keeps back when it founds, as a share of the capital it would start with ([Draft]) |
| company.unlimited_part_permille | 250 | share of the stakes that must answer without limit for the full debt limit ([Draft]) |
| company.shares, company.founders_part_permille | 1000, 300 | shares of a new joint-stock company; the part its founders take at least ([Draft]) |
| company.sale_years, company.estate_years | 3, 10 | years a stopped company waits for buyers; years the estate of a bankrupt merchant holds a stake (each 1 to 1000, [Draft]) |
| credit.working_weeks | 0 off, sample data 4 | weeks of upkeep and inputs a group keeps its facilities in cash for ([Draft]) |
| merchants.generation_permille, merchants.mutation_permille, merchants.fitness_capital_permille | 50, 150, 700 | yearly handover share; chance of a random trait; capital's weight in fitness ([Draft]) |
| merchants.<personality>.spend_permille, merchants.<personality>.min_margin_permille | cautious 500 / 200, normal 750 / 100, aggressive 1000 / 0 | share of cash risked, least margin ([Draft]) |
| merchants.<personality>.range_level | cautious Region, normal Nation, aggressive Continent | where a group may trade, under its home's ancestor at that level |
| merchants.<occupation>.capacity_permille, .upkeep_permille, .distance_power | local 1000 / 1000 / 2, expedition 1000 / 1000 / 0, peddler 500 / 500 / 1 | capacity, upkeep, how distance counts ([Draft]) |
| merchants.flow_permille | 500 | aggregate trade: share of stock moved per unit of margin ([Draft]) |
| production.variance_permille | 100 | weekly output variance of detailed facilities |
| facility.<tier>.start_cash | 500/2000/1000 | starting cash of a facility and of a new operator |
| terrain.<terrain>.extra_turns, terrain.<terrain>.cost_permille, terrain.<terrain>.danger_permille | road 0/1000/50, mountain 1/1500/100, river 0/1200/60, sea 0/1500/80 | terrain effects on routes ([Draft]) |
| danger.region_permille, danger.value_scale | 1000, 2000 | default region danger; cargo value that doubles the chance |
| encounter.cash_loss_permille, encounter.cargo_loss_permille | 300, 300 | share lost in an encounter |
| guard.base_cost, guard.cost_permille, guard.reduction_permille | 10, 20, 700 | guards ([Draft]) |
| insurance.premium_permille, insurance.refund_permille | 30, 800 | guild insurance ([Draft]) |
| passage.base_fee, passage.per_unit | 20, 2 | passage on water routes without a ship |
| ship.price, ship.max_weight, ship.max_size, ship.resale_permille | 5000, 3000, 2400, 700 | the player's ship |
| road.cost_reduction_permille, road.danger_reduction_permille | 400, 500 | effect of a fully paved road ([Draft]) |
| households.fresh_premium_permille | 1500 | fresh over preserved price, against the anchors, at which nothing is bought fresh (DEC-155) |
| seasons.harvest_year_lead_weeks, seasons.forecast_lead_weeks | 10, 8 | weeks before a season that its harvest year begins and that its forecast appears (DEC-153) |
| seasons.drought_permille, seasons.bumper_permille | 880, 1130 | yields named a drought and a bumper harvest (DEC-153) |
| seasons.keep_spoil_permille, seasons.min_offer_weeks | 5, 4 | most weekly spoilage of a kept good; fewest weeks its stock is spread over (DEC-154, DEC-156) |
| road.upkeep, road.decay_permille | 5, 5 | weekly upkeep per paved route; condition lost per unpaid week |
| road.build_cost_per_turn, road.build_weeks | 300, 8 | building a road ([Draft]) |
| road.build_cost_per_tile, state.highway_cost_per_tile | 5000, 16700 | a road or paving, and a highway, by tile where the tiles hold the roads ([Draft]) |
| groups.company.start_cash, groups.guild.start_cash, groups.state.start_cash, groups.private.start_cash | 20000, 2000, 50000, 1000 | starting cash per interest group kind ([Draft]) |
| groups.companies_per_nation | 2 | NPC companies founded per nation |
| guild.fee, guild.insurance_discount_permille, guild.license_discount_permille | 200, 300, 300 | yearly guild fee and member discounts ([Draft]) |
| guild.hall_max_weight, guild.hall_max_size | 1000, 800 | a member's guild hall warehouse |
| bank.initial_reserve_permille, bank.exchange_fee_permille | 100, 30 | starting reserves (share of coin supply), exchange fee ([Draft]) |
| bank.loan_interest_permille, bank.loan_term_weeks, bank.loan_to_value_permille, bank.grace_weeks | 100, 52, 500, 4 | loans ([Draft]) |
| statutory.<kind>_permille | 1000 each | a kind of debt's share of the base rate (`bank.loan_interest_permille`): the yearly interest of such a debt while it is unpaid after the week it was due, 0 for none. The kinds: wage, toll, company_tax, company_tax_refund, severance_tax, upkeep, route_fee, advance_refund, shipper_damages, consignor_damages, partner_capital, insurance_claim, commission ([Draft]) |
| bank.auction_weeks, bank.auction_reserve_permille | 2, 800 | auction of seized facilities: weeks to the closing turn, first reserve as a share of the facility's value ([Draft]) |
| bank.auction_cut_weeks, bank.auction_cut_permille, bank.auction_floor_permille | 4, 100, 300 | an auction past its closing turn: every so many weeks (at least 1) the reserve falls by this share of the reserve before, down to the floor, a share of the first reserve (both 0 to 1000) ([Draft]) |
| bank.state_reserve_target_permille, bank.state_spending_permille | 2000, 20 | reserve target as a multiple of the nation's share of the initial reserve share of the coin supply; weekly share of the reserve above it spent as public wages ([Draft]) |
| facility.dividend_buffer_weeks, facility.dividend_permille | 26, 100 | weeks of costs a facility keeps; weekly share of the cash above it paid as dividends ([Draft] values from DEC-061) |
| groups.payout_permille | 800, sample data 500 (DEC-112) | share of its dividends a group passes to its home node's households ([Draft]) |
| bank.international_reserve_permille | 20 | share of a continent's starting coin supply its international bank holds for exchange ([Draft]) |
| bank.target_reserve_permille, bank.max_rate_multiplier_permille | 500, 3000 | reserve ratio below which loan rates rise, and the cap on that rise ([Draft]) |
| bank.npc_loan_term_weeks, bank.npc_buffer_weeks, bank.npc_max_reserve_share_permille | 26, 8, 100 | NPC loans: term, weeks of upkeep borrowed beyond the shortfall, largest share of a reserve one loan takes (0 turns NPC lending off) ([Draft]) |
| finance.history_quarters | 20 | quarterly records kept (at least 4) |
| finance.event_chance_permille, finance.event_end_reserve_permille | 20, 500 | chance of a financial event per nation and quarter; reserve ratio that ends one ([Draft]) |
| finance.rate_spike_permille | 2000 | event effect: rate multiplier of a spike ([Draft]) |
| facility.<tier>.value | 3000/8000/5000 | collateral value of a level-1 facility (times its level) |
| license.price_permille, license.merchant_share_permille | 20000, 200 | license price (x Mid base price), share of licensed merchant groups ([Draft]) |
| guidance.weight.buy_license_permille | 2000 | Trade signal of buying a license |
| toll.tariff_permille, toll.specialty_surcharge_permille | 30, 70 | default toll rates on entering a node ([Draft]) |
| specialty.output_permille, specialty.grade_up_permille, specialty.price_permille | 1250, 200, 800 | specialty output bonus, share one grade higher, local anchor price ([Draft]) |
| facility.<tier>.upkeep | 50/100/50 | weekly upkeep of a level-1 facility (times its level) |
| facility.bankrupt_weeks | 5 | consecutive weeks with cash below zero before bankruptcy |
| cargo.lost_warehouse_weeks | 8 | weeks a lost facility's warehouse can still be emptied |
| producers.<level>.<tier> | village primary 4, tertiary 2; city secondary 4 | producer groups per node |
| grade.<grade>.price_permille | 600/1000/1800/3500 | grade price multipliers |
| price.adjust_permille, price.max_step_permille, price.anchor_permille, price.stock_pressure_permille, price.min | 250, 150, 20, 250, 1 | pricing |
| currency.coin_supply, currency.standard_fineness_permille | 5000000, 1000 | starting supply setting and standard fineness |
| currency.k_permille, coinage.coins_per_solith, coinage.coins_per_argen, mint.bullion_years_permille | 30, 100, 80, 1500 | [Draft] annual path growth, pars per fine unit and years of bullion in thousandths |
| mining.right_fee_permille, mining.right_years | 100, 5 | [Draft] fee of a right, as a part of the pre-emption value of the mine's share of a year's quota (first right) or of what it dug in the last whole year (renewal), and term |
| mining.quota_step_permille, mining.quota_low_permille, mining.quota_min_permille | 100, 800, 300 | [Draft] quota step, low price relative to par and minimum share of capacity |
| mint.preempt_permille, mint.wallet_floor_permille, mint.market_bid_permille | 800, 500, 950 | [Draft] first refusal relative to par, wallet floor relative to target and market bid relative to par |
| treasure.melt_permille, treasure.noble_permille, treasure.crown_permille, treasure.noble_keep_weeks | 900, 100, 50, 8 | [Draft] recovery, noble and crown spending shares and weeks of cash a noble keeps |
| policy.step_permille, policy.max_steps | 100, 5 | one policy step and the limit either way ([Draft]) |
| policy.move_threshold_permille, policy.resistance_permille | 100, 1000 | share of influence a policy needs to move, and the status-quo bias per step already taken ([Draft]) |
| policy.asset_weight_permille, policy.lobby_weight_permille, policy.influence_per_job | 1000, 3000, 50 | influence per coin of assets, per coin lobbied, per job ([Draft]) |
| policy.jobs_per_facility_level, policy.jobs_per_merchant_group | 20, 10 | jobs counted for influence ([Draft]) |
| policy.npc_lobby_share_permille, policy.loss_tilt_permille | 50, 2000 | NPC groups' yearly lobbying share of cash; lean toward protection per share of worth lost ([Draft]) |
| guidance.decay_permille | 10 | weekly guidance decay |
| guidance.weight.buy_facility_permille, guidance.weight.found_company_permille | 1000, 5000 | guidance signal weights |
| lod.focus_level | Region | default LOD policy: detailed subtree around the player |
| player.start_node, player.start_cash | random village from the seed, 500 | player start; start_node is a test/debug override |
| cargo.cart.max_weight, cargo.cart.max_size | 400, 300 | player cart capacity ([Draft] placeholders) |
| cargo.warehouse.max_weight, cargo.warehouse.max_size | 2000, 1500 | warehouse at each player facility ([Draft]) |
| era.changes_per_place, era.change_rest_years, era.customary_share_permille, era.thrifty_payback_years | 2, 3, 250, 2 | [Draft] workshops of a place that take up a new method in 52 weeks, years between two changes of one, share of a trade a customary owner waits for, years in which a change must repay a thrifty one |
| era.figure_step_permille, era.figure_floor_permille, era.basket_years | 300, 100, 2 | [Draft] yearly step of the usual price toward the cost of making, its floor, and years until a new price basket |
| era.left_loss_years, era.left_use_permille, era.closures_per_place, era.row_rest_years | 3, 300, 1, 2 | [Draft] when a workshop is left behind, how many of those close at a place in 52 weeks, and years before a closed row is used again |
| research.points_a_week, research.pay_a_week, research.extra_<n>y_permille | 100, 20000; 0, 50, 150, 300 for 1, 2, 4, 8 years | [Draft] points and pay of a house a week and level, and extra points by length of the project |
| research.break_off_weeks, research.idle_years, research.houses_an_owner | 13, 2, 2 | [Draft] unpaid weeks that end a project, years after which an idle house closes, houses an owner |
| research.adoption_years, research.least_return_permille | 15, 2000 | [Draft] years a trade needs to take up a method, and the least return an owner asks for |
| research.right_years, research.royalty_permille, research.free_share_permille, research.gift_permille, research.entry_fee_permille | 5, 50, 100, 100, 100 | [Draft] years of a right, royalty, giver's share that is free of it, yearly gift to nations behind, fee for a use abroad |
| research.quality_points, research.quality_step_permille, research.state_share_permille, research.state_houses | 25000, 100, 100, 3 | [Draft] points and grade-up of a step of quality, yearly part of its reserve a state gives, and the most houses it pays for |

`<level>` = continent, nation, region, city, village. `<tier>` = primary, secondary, tertiary.
`<grade>` = low, mid, high, best.

Removed with Plan 4a (DEC-145), and now load errors as unknown keys: `bank.deposit_interest_permille`,
`finance.bank_run_drain_permille`, `finance.bank_run_withdraw_permille`, `finance.run_cover_permille`,
`facility.max_listed_shares`.

## Saved state, events, commands and views of Plan 4a (DEC-145)

A save from before Plan 4a does not load: the data hash differs, and no migration is written.

New saved sections, all at version 1 unless noted:

| section | holds |
|---|---|
| `agents.private_banks` (version 4) | each nation's postal and trade bank, each bank's start capital, shares outstanding, weeks under the floor, book capital after the last quarter's payouts and policy, the player's main bank per nation, each bank's last dividend (total coins paid to all holders and the turn of payment), latest share count change and the player's last dividend. Version 3 used the same field for both per-share and total dividends. The loader accepts only version 4 and rejects all other versions without conversion. |
| `agents.bank_shares` | who holds each bank's shares |
| `agents.custody` | national custody and the demand vaults: balance by holder |
| `agents.term_buckets`, `agents.term_deposits`, `agents.term_funding` | time deposits: each bank's buckets by maturity week, each depositor's principal, and which bucket funded which loan |
| `agents.funds`, `agents.fund_units`, `agents.fund_venture_shares` | each fund's coins, units outstanding and a unit's value now and a year ago, the units by holder, and the venture shares a fund holds |
| `agents.money_orders` | postal money orders on their way |
| `agents.share_capital` | shares outstanding and reference price of each facility and venture, and the player's rights of first refusal |

Changed sections: `agents.finance` version 3 (each nation's rate and records per lender; the quarterly record
gains the nation's time deposits, fund value and bank capital, and the national bank's and the private banks'
loans); `agents.banks` version 3 (custody apart from the reserve, no deposit interest, no run);
`agents.loans` and `agents.npc_loans` version 2 (a loan names its lender); `agents.bill_room` version 3;
`agents.merchants` version 9.

Events (`event_record.rs`; samples in `web/tests/fixtures/events.json`):

| event | fields | published when |
|---|---|---|
| `ShareCountChanged` | issuer_kind (0 bank, 1 facility, 2 venture), issuer, change (1 paid issue, 2 bonus issue, 3 consolidation, 4 buy-back, 5 write-off), count, player_coins, turn | a share count changes |
| `BankRecapitalised` | bank, nation, anew, shares, coins, turn | a bank under its floor is recapitalised; `anew` when every old share was cancelled |
| `LoanWrittenOff` | bearer (0 the national bank, 1 a private bank's capital, 2 its time depositors), nation, bank (-1 for the national bank), amount, turn | once a week for each bearer and bank that bore a write-off |
| `FundRedemptionShort` | bank, households, units_asked, units_paid, turn | a fund paid a redemption in part: one for the player's, one a fund and week for the households' |
| `SharesSold` | facility, requested, to_group, to_households, price, coins, continent, turn | the player sold facility shares (`SellShare`): how many of those offered each side took, at one price, and what the player got (DEC-129); a queued command's preview lists the same in `share_sales` |

Player commands: `PrivateBankTransfer`, `SetMainBank`, `SendMoneyOrder`, `OpenTermDeposit`, `BuyFundUnits`,
`RedeemFundUnits`, `BuyBankShare`, `SellBankShare`, `SetBankPolicy`, `TakeUpRight`; `TakeLoan` and `RepayLoan`
name the lender. `SetBankPolicy` and `TakeUpRight` ask no branch.

Views: `privateBanks` (`views/private_banks.rs`; schema in `web/src/sim/types.ts`) gives what the player's node
offers (branches, post office, custody, policy loan, money orders) and, for each bank of the nation, its capital,
book capital, share price, shares outstanding and holders, latest share change, last dividend, loan rate,
lendable money, loans out, time-deposit terms with advertised rates, and its fund. Figures published about a
nation's banks are totals over its banks, not per bank. `loan_room` counts the time deposits that outlast the
loan asked for, so it may be above `lendable`; it is never above the borrower's credit limit. Where `TakeLoan`
would refuse whatever the amount (no branch where the player stands, travelling included; that bank's loan still
open; a credit crunch) the room is 0 and `loan_refused` (`policy_refused` for the policy loan) gives the
command's reason. `last_dividend` is the coins the bank's last dividend paid, as saved when paid. The finance
statement gains, per nation, the loans by lender, the time deposits, the fund value and the bank capital, as
published each year. The player's shares view gives, for each holding, the shares outstanding, the latest change
of the year and a right of first refusal with its price.

## Credibility, hoards and recoinage (DEC-148, Plan 4c)

A save from before these packages does not load, and no converter is written.

| section | holds |
|---|---|
| `economy.credibility` (version 4) | per nation the three credibility figures, fineness, deficit, sound and clean years, the state of a recoinage (0 none, 1 running, 2 paused), the emergency, the year-end snapshot, the emergency bills by source, sales of pieces, gains of reminting and metal of recoinage, the count of custody, and each running total as the year began with the last year's part; per continent the standard coin, quality, trust, risk mark-up and the counters of the coin supply |
| `economy.fiscal` (version 1) | per nation the debt fund, the crown's purse, expected and received tax, arrears, what paid the debt, the crown's receipts and grants, and the figures fixed at the year's close |
| `economy.household_hoards` (version 1) | coins kept by the households of a node, by issuer and fineness, the balance of each account and the weeks left of a release |
| `economy.player_hoards` (version 1) | the player's hoard by continent, issuer and fineness, and what each nation's trade bank sold this week |

`economy.coinage` counts the hoarded coins of each row and is version 4 once there are any. `stats.history` is version 29: articles and pending
news name a nation.

Accounts: `HouseholdHoard` (tag 21, by node) and `PlayerHoard` (tag 22, by continent). Their coins are conserved and
are no money: M0, M1 and M2 leave them out.

Articles, all in the Gazette with the nation in `nation`: `Debasement` (9), `RecoinageStarted` (10),
`RecoinageCompleted` (11), `StandardCoinChanged` (12, the nation is the issuer, none for the issuer -1),
`EmergencyStarted` (13), `EmergencyEnded` (14). They count in the market mood of their continent as other articles do.

Events: `Debased`, `RecoinageStarted`, `RecoinageCompleted`, `StandardCoinChanged`, `EmergencyStarted`, `EmergencyEnded`.

Commands, at a branch of a trade bank: `BuyHoard { bank, coins }` buys the continent's standard coin;
`SellHoard { bank, issuer, fineness, coins }` sells coins of a row the player keeps. The counter rounds in the bank's favour:
a price paid by the player and every fee up, a price paid to the player down.

View `credibility` (`views/credibility.rs`): per nation the figures above with last year's bill by source (the five
parts sum to the bills due), the sales and the parts of reminting and recoinage; per continent the standard coin,
quality, trust, the rows with circulating and hoarded coins and their premium, and the supply over the path; the
player's hoard with what a sale pays before the fee. A year's part covers the whole year from its first week.

All values are [Draft].

| key | default | meaning |
|---|---|---|
| credibility.rise_permille, credibility.fall_permille | 20, 200 | largest yearly rise and fall of fiscal credit; the rise of the coin base too |
| credibility.bonus_step_permille | 5 | clean-record bonus a year, up to 100 |
| credibility.bond_spread_permille | 100 | points of yearly rate on state bonds at fiscal credit 0 |
| credibility.debase_fall_permille, credibility.coin_floor_permille | 200, 400 | fall of the coin base at a debasement, and its floor |
| coinage.standard_min_share_permille, coinage.standard_margin_permille | 50, 50 | share of circulation a standard coin needs, and the lead in value that replaces it |
| custody.full_yield_permille, custody.flight_permille, custody.spread_relief_permille | 80, 250, 500 | net private yield at which groups entrust nothing; custody a week that leaves a nation behind on its debt; spread taken off at full national credibility |
| emergency.chance_permille, emergency.years, emergency.cost_permille | 50, 3, 300 | yearly chance, length, and a year's bills over the wallet target |
| emergency.bullion_sale_permille | 100 | part of each metal's reserve a week's offer may take |
| coinage.debase_deficit_years, coinage.debase_step_permille, coinage.min_fineness_permille | 2, 100, 400 | deficit years before a debasement, its step, and the lowest fineness |
| coinage.debase_emergency_debt_permille, coinage.deep_deficit_permille | 500, 500 | debt ratio needed in an emergency; part of the target a wallet ends a deep deficit year under |
| coinage.remint_first_permille, coinage.remint_share_permille | 500, 200 | part of an older row called in, in the year of a debasement and later |
| fiscal.expect_keep_permille, fiscal.pledge_permille | 500, 250 | part of last year's expectation kept in the new one; part of the expected tax pledged to the service of the debt |
| hoard.household_permille, hoard.release_years | 500, 2 | part of idle money put by, times what quality lacks; years to empty a hoard |
| hoard.fee_permille, hoard.bank_share_permille | 10, 100 | the bank's fee; part of its free capital it sells a week |
| hoard.risk_permille, hoard.risk_debt_permille | 100, 800 | mark-up when a debasement is near, and the debt ratio that makes it near |
| recoin.sound_years, recoin.min_cover_permille, recoin.restored_permille | 2, 250, 700 | sound years and part of the metal a recoinage needs; the coin base it restores |

## Stock market per continent (DEC-152)

A save from before this package does not load: the three sections below changed and no converter is written.

| section | holds |
|---|---|
| `agents.asset_markets` (version 5) | the markets, one stock market per continent then one property market per node; the books, nations then nodes; each nation's continent; per stock market the week's short flow, what the crown took out of its funds at the week's close, and the published short interest. |
| `agents.shorts` (version 3) | each short: its seller (the player, or a bank's fund), share or venture, asset, count, proceeds, and the private bank whose vault holds the margin (the share's nation's bank). |
| `agents.short_licences` (version 2) | per continent: the turn of its first trade and whether the player holds its licence; per bank slot the turn of a margin call. |
| `agents.share_income` (version 1, new) | the cost of each of the player's holdings (for a short, what its sales brought) and, per nation, the year's share income: gains on closing and dividends, less dividends paid on shorts. Taxed at the year's income tax and cleared. |

Commands: `BuyShortLicence { continent, bank }` (fee to that bank, a deposit at it required); `SellShort { venture, asset, count, bank }` (the bank of the share's nation that holds the margin); `SetMainBank` also accepts the national bank (-2) for a company and a bank's fund.

Views: `exchange` and `exchange_of(continent)` give each listing's continent and nation, empty where the player cannot trade that continent's shares; `stock_markets` one row a continent (premium, leverage, credit growth, short interest, phase, licence, where it trades); `unified_exchanges` the node of each nation's unified exchange; `share_income` per nation the year's income and its tax so far; a bank's view gains `margin_terms` (K2); each holding gains its continent.

## Dispositions and regional guilds (DEC-158, DEC-159)

A save from before this stage does not load, and no converter is written.

| section | holds |
|---|---|
| `agents.dispositions` (version 1, new) | the types: per place the households' and the house's way of investing and the house's way of ruling; per group its type, 255 where it has none |
| `agents.local_rule` (version 2, new) | what rulers read and decided. Per place: the house's income and the tax in it, this year and last; what it placed with the state and gave; relief steps; the supply of last year; the sum set aside for a work and the farm it is for. Per region: toll step, last direction, tolls of the year and the last one. Per nation: weeks at the target, what was short after the king, income at the gates, the extractors' last vote. Then the loans of king and nobles |
| `agents.trade_books` (version 1, new) | per group: a wholesaler's halvings, purchases of two quarters and unserved buyers; a merchant guild's step under the standard premium, premiums and claims; a carrier's loads and faults |
| `agents.regional_guilds` (version 2, new) | per guild: orders made, ended and run out, units ordered, filled and left open, the year's spending, a first right given up. Per facility: sales of the year, dues paid and to whom. The orders of the last closed year by region; every name; better grades made; sealed goods aboard ventures |
| `agents.discontent` (version 1, new) | per place: the figure, the necessities met and wanted when the quarter began, whether all are free, how much better the best town pays. Per nation and good: the mean weekly change of price |
| `agents.requests` (version 9) | each request also keeps who tops up its reward, the guild that received it, the part paid by the noble house and the week until which it is for members; then the lots bought where the good is on order, and the tally of the week. Since version 8 a building site can post one; since version 9 a request keeps the part paid by the chest for the poor |
| `economy.markets` (16), `agents.cargo` (6 while a seal is aboard), `agents.receipts` (4), `agents.input_store` (3) | a lot can carry a seal (name and maker); the input store also knows which inputs are from the region |
| `agents.policy` (version 3) | after the lobbying: each nation's whole influence and each group's own at the last review |

Views: `dispositions`, `guilds`, the board of requests, `discontent`, `names`.

| Key | Value ([Draft]) | Meaning |
|---|---|---|
| invest.household_trend/value/safe_permille | 300, 200, 500 | shares of the types among households |
| invest.house_trend/value/safe_permille | 300, 400, 300 | the same among houses and kings |
| invest.value_buy_permille, value_sell_permille | 1000, 1200 | premium of the share market up to which value buys, and from which it sells |
| invest.sell_permille | 250 | part of its units a seller gives back at once |
| invest.flow_weight_permille | 250 | how strongly the week's flow moves the premium of the market |
| house.goods_permille | 600 | part of a house's week that is spent on goods; the rest is wages |
| house.lend_permille | 250 | part above its keep that a noble places with the state in a quarter |
| house.keep_weeks, house.invest_permille | 39, 500 | what a house keeps, and the part above it that it places |
| rule.improver/extractor/matcher_permille | 400, 300, 300 | shares of the ruling types |
| lord.toll_step_permille, toll_max_steps, toll_share_permille | 100, 2, 300 | a step of the toll, the most steps either way, the noble's part |
| lord.relief_step_permille, relief_max_permille, relief_need_permille | 250, 500, 900 | a step of relief, the most, the supply under which an improver gives it |
| lord.work_improver/extractor/matcher_permille | 800, 400, 500 | part above the keep set aside for a work |
| lord.road_tiles, payback_years, farm_share_permille | 3, 8, 400 | tiles paved at once, an extractor's limit, the house's shares of its farm |
| king.weight_permille, project_tilt_permille | 500, 200 | the king's weight against all others, the tilt of the share for state works |
| crown.stable_weeks, repay_permille | 13, 500 | weeks at the target before a loan is repaid, part of the week's excess |
| wholesale.thin/stock_permille | 500, 500 | shares of the wholesaler's types |
| wholesale.margin_thin/stock_permille, weeks_thin/stock | 20, 80; 4, 12 | margin and stock target |
| wholesale.margin_max_steps, keep_weeks | 2, 13 | halvings of the margin at most, weeks of purchases kept |
| bank.expander/prudent/matcher_permille | 400, 300, 300 | shares of the trade bank's types |
| bank.*_loan_offset_permille, *_term_margin_permille, *_invest_share_permille | expander -100, 150, 40; prudent 50, 250, 10; matcher (follows the postal bank's rate), 200, 20 | policy of each type |
| bank.prudent_premium_permille | 1100 | premium of the share market from which a prudent bank's fund stops buying |
| guild.undercut/cartel_permille, premium_step_permille, premium_max_steps | 400, 600; 100; 3 | merchant guilds: types, a step under the standard premium, the most steps |
| guild.merchant_start_permille | 300 | part of a region's guild coins that the merchant guild starts with |
| guild.dues_permille | 2 | a member's dues, of last year's sales |
| guild.open/closed_permille, first_right_weeks | 500, 500; 3 | craft guilds: types, weeks an order is for members |
| name.export_permille, per_region, charter_fee | 200, 2, 0 | exports a name needs, names a region, fee to the treasury |
| name.maker_permille, want_permille, cover_weeks | 100, 100, 4 | the maker's part, the wish for a name, weeks of stock at which the premium is 0 |
| name.premium_open/closed_permille | 150, 300 | highest premium |
| discontent.want/burden/work_permille | 500, 200, 300 | weights of the causes |
| discontent.lord_step, nation_step, relief_step | 250, 100, 100 | what a step counts |
| discontent.cut_permille, answer_permille | 500, 300 | tax lost at a figure of 1000, figure an improver answers |
| migration.pace_least/most_permille | 500, 2000 | pace of freeing at a figure of 0 and of 1000 |
| board.sea_weeks | 4 | weeks until an order is seen across the sea |
| order.max_open, order.purse_permille | 4, 500 | open orders a place, part of the spare coins they may use |
| policy.free_ride_permille | 50 | influence from which a calculating owner pays for lobbying |
| partner.markup_bold/normal/cautious_permille | 0, 50, 100 | what a carrier adds to its least freight |
