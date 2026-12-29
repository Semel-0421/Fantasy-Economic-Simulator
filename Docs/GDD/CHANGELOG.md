# Changelog

## 2026-12-30
- DEC-158: dispositions of the participants. Households, houses, kings, wholesalers, trade banks, merchant guilds and carriers each follow a type drawn once. Houses buy goods, invest, set tolls and relief and build; the king fills the treasury by his type. Changes DEC-057, DEC-058, DEC-143.
- DEC-159: craft and merchant guilds of a region, one request board on which every entry pays more than the prices around, protected names, discontent that cuts taxes, and merchants who use their bank. Changes DEC-016, DEC-055, DEC-057, DEC-079, DEC-099, DEC-138, DEC-143. All values of both are placeholders.

## 2026-12-28
- DEC-152 amended by the user (decided 2026-12-23, left out of the design documents until now): one pan-continental stock market that lists every share, beside stock markets that each cover only their own continent. Target design; the engine is not changed. Its premium and NPC access are open.

## 2026-12-27
- DEC-039 amended by the user: an auction nobody wins goes to wider buyers (node, nation, continent) at a reserve that falls while nobody buys; the player's winning bid settles the facility's cash below zero; a bankrupt NPC facility whose group cannot fill its cash is auctioned. New config keys `bank.auction_cut_weeks`, `bank.auction_cut_permille`, `bank.auction_floor_permille`. Values are placeholders.
- DEC-080 amended by the user: every family expands its facilities or changes their use, each year after the town's own investor, in its own town and in others; only the town's investor founds new ones. No new config key. DEC-125 follows.
- DEC-052 amended by the user: the unsold goods of a facility the player loses go from its own town's shelf back into its warehouse, where the player can still take them out during the claim period.
- DEC-147 amended: the renewal of a mining right is paid by what the mine dug in the last whole year, no longer by its share of the quota.
- An owner's deliveries to a shelf join by quarter of arrival and sell in the place of the first one (user; SYS_MARKETS, wholesaler design section 2). `economy.markets` version 15.

## 2026-12-25
- Tile territory and tile movement approved by the user (design `Docs/superpowers/specs/2026-12-25-tile-territory-and-movement-design.md`): tolls per territory, free and planned travel, roads on tiles. DEC-014, DEC-016, DEC-017, DEC-025, DEC-026, DEC-027, DEC-054, DEC-072, DEC-075 and DEC-151 amended, with the matching system documents, roadmap P18, the hex trails design and the catalogue. It holds from the tile map on; the engine is not changed yet.

## 2026-12-24
- DEC-148: a state in trouble lowers its coin (Plan 4c). Coin credibility, fiscal credit and national credibility; emergencies; debasement and reminting; a standard coin, quality and trust per continent; hoards of households and of the player; recoinage; six kinds of article and the `credibility` view. DEC-146 amended: only standard minting keeps to the path. Values are placeholders; not measured yet.
- DEC-120 amended: the cash of a facility that closes is split by shares, so holders outside its group get their part; its shares and short sales end. A farm due to close stops sowing and closes after its standing crop is harvested.

## 2026-12-23
- DEC-120 amended: the goods and the cash of a facility that closes go to its owner, no longer to the households.
- DEC-153 to DEC-156: seasons, stage 1. Farms harvest by a calendar with a forecast; every good spoils at its own rate; households buy fresh food first; kept grain is offered until the next harvest. `market.decay` is gone. Values are placeholders.

## 2026-12-22
- DEC-157 confirms the [public title, introduction and review criteria](09_Title_and_Pitch.md) · [한국어판](09_Title_and_Pitch.ko.md). FES remains the internal name. (Recorded as DEC-152 on `rust-port`; renumbered at the M3 merge of 2026-12-25, because DEC-152 was given to the stock market on the plan branch the same day.)
- DEC-150: owner habits and state aid policy. Groups are calculating, customary or frugal toward aids; a nation may mandate a dear necessity's aid or subsidise its least-aided necessity's aid. Values are placeholders.

## 2026-12-21
- DEC-146 moves minting to national wallets under a continental ceiling and removes minting from policy.
- DEC-147 adds mining rights, bullion purchases, lasting treasure and transmutation. Tuning and recipe quantities remain [Draft].

## 2026-12-20
- DEC-145: banking under full reserve (Plan 4a).
  - The national bank keeps custody for collective actors and lends policy loans; deposit interest and the bank run are gone.
  - Two private banks a nation, a postal bank and a trade bank: demand and time deposits, loans, their own investing, public funds, price cover, the post and bill guarantees.
  - Time deposits fund only loans that end before they mature; depositors bear losses in proportion.
  - Share counts change by paid issue, bonus issue, consolidation and cancellation, for banks, facilities and ventures; the player has the first refusal in a paid issue.
  - DEC-129, DEC-131 and DEC-133 amended: a bankrupt facility's residual is paid and its shares cancelled, a share's price takes the facility's loans off, margin credit comes from the private banks, a short closes at the residual.
  - Measured on three seeds over 30 years; no value tuned. New config keys, saved sections, events, commands and the `privateBanks` view are in 02_Data_Formats.

## 2026-12-19
- DEC-149: one aid per recipe. A necessity's aid raises quality, every other aid raises volume; farms keep their own seed; NPCs buy an aid only when it pays.
- DEC-151: a trip is a commitment. The toll is a travel pass paid at departure; only a plain move with an empty cart may wait on the road.

## 2026-12-08
- DEC-141: intermediaries for group-to-group trade.
  - A: companies run the trade in-house or outsource it, by cost; when the costs are equal they hire directly.
  - B: trading and carrying companies become a new kind of interest group.
  - Rules added to SYS_INTEREST_GROUPS and SYS_MERCHANTS. Details wait for the spec; no engine change yet.
- DEC-142: national statistics office.
  - It observes every movement of goods and money, modelled on real national statistics.
  - Published to the player from year one, yearly and quarterly, wherever the player is in contact with a village or larger.
  - Only macroeconomic tables, by nation and region; no detailed statistics.
  - The one-second web turn budget is abolished; animation covers loading.
- DEC-143: economic actors refined (proposal `reviews/ECONOMIC_ACTORS_2026-12-08`).
  - The market float goes. Cash stays with the parties that actually trade: sellers consign, buyers pay sellers directly.
  - Wholesalers only run the market (matching, storage, a fee).
  - Trading companies and carriers are separate kinds.
  - Guilds split into craft and merchant guilds.
  - Statistics are published at world (with foreign trade), continent, nation and region scope.
- DEC-144: money and finance, base of project 4.
  - Credit suppressed (full reserve, Chicago Plan spirit); only groups may use the national bank, which shares a wallet with the treasury.
  - Two layers: a continental unit of account under a k% rule, and national coins valued at metal content × issuer credibility.
  - Mining and minting stay; debasement, Gresham's law, recoinage reform and an emergent standard coin follow the Roman and Byzantine record.
- Statistics office plan: D4 (deposit interest) withdrawn; it is a valid accrual.

## 2026-12-05
- DEC-139: bulk trade. A merchant's per-unit carriage is the route charge x vehicle cost / capacity (wagon 0.6, cart 1.0, pack 1.2 of a cart), the per-trip fee stays x cost; the investment cap counts processors, not primaries. Year-3 price convergence 92/95/90 of 140 (was 97/99/93), still OPEN against 80%; later-year bankruptcies worst 2.0/0.6/0.3%, carts by year 5 363/166/103, arrival gaps 45.0/43.6/36.4%. Wagon-share lever tried (5 runs), not adopted. Scenario 1 warm-up 6 to 11 weeks. New golden hashes and fixtures.

## 2026-11-21
- DEC-139: the demand forecast plans makers at the market they sell to; price gaps count the trip's upkeep. Later-year bankruptcies 0.6/1.2/0.9% (were 11.8/14.6/14.2), carts by year 5 577/597/350. Year-3 price convergence 97/99/93 of 140, still OPEN against 80%; kind B (exclusive raws with no supply) goes to step 3b. No config change.

## 2026-11-17
- DEC-139: the living start is on. The world is sized to demand, runs a short prehistory (free mode 26 weeks, full scale 20) with history events, and the player arrives at its end with a chronicle. `start.facility_cash_weeks` 14, full scale without noble purses. New golden hashes and fixtures. Open: later-year bankruptcies, carts, price gaps.

## 2026-11-04
- Household demand takes the price ratio's logarithm once for all five quintiles, skips goods nobody buys, and takes 2^x from a table for the top eight bits: identical results, every golden hash unchanged. Web turn at full scale 670 ms on average from 1,039, worst 1,037 ms from 1,557.
- Roadmap: remaining work listed by priority; P14 and P15 marked not built; PROPOSAL_STEP5 header marked decided. Unused template assets removed (Assets/Welcome, the 2D scene template); dead methods removed (MarketFlows.AddSupply/AddDemand, NodeTable.IsCoreOf, NobleState.IsRoyalDomain, MerchantCapital.ClassCount).
- DEC-135: the state's subsidised producers and land projects open under a cap a node, planned land projects hold their places, subsidised workshops spread over the core towns. New golden hashes.

## 2026-11-03
- DEC-134: land rent and a plot's value from it, crunches that lift loan rates, groups listing and buying back their shares as prices move. New golden hashes.
- DEC-133: short selling under an exchange's licence, with a margin in the deposit and calls; the asset markets, shares, land, ventures and shorts in `SimulationView` and `PlayerActions`. New golden hashes.
- DEC-132: trading ventures at ports, voyages across the sea paid out by share, the continental exchange; asset markets section version 2. Credit tests turn ventures off. New golden hashes.
- DEC-131: stock exchanges and property markets with a premium over the fundamental, households' margin credit, published indicators and bursts; financial events follow bursts and bank cover, none drawn at random in the shipped data. Bank, road and policy tests turn the markets off. New golden hashes.
- DEC-130: the player's shares and land are pledged at their price; margin calls sell them when the debt rises above 75% of the collateral. The NPC economy is unchanged; new golden hashes for the new config keys and the new `agents.margin` section.
- DEC-129: facility shares, listed by groups for working cash, dividends by share, the player trades them at the nation's bank. Credit tests turn listing off. New golden hashes.
- DEC-128: land, plots per node needed to build, a price by scarcity, the player buys and sells plots. New golden hashes.
- DEC-127: alms from the top quintile, luxury demand that grows with wealth, a tax on luxury purchases. New golden hashes.
- DEC-126: necessities follow a constant-elasticity curve, nothing from five times the anchor. New golden hashes.
- A facility the bank seizes for its loan (DEC-037) now counts as bankrupt: the event is published and its losing years reset. New golden hashes.
- DEC-125: a facility taken over after a bankruptcy may change its use once; facility table version 5. New golden hashes.
- DEC-124: merchants sell necessities to households first. New golden hashes.
- DEC-123: traders owe on bills no more than the coins they hold. New golden hashes.
- DEC-122: groups in the red sell their bills on a bill market; loads leave two weeks of upkeep. New golden hashes.
- DEC-121: each capital class starts with its vehicle. New golden hashes.
- DEC-119: merchants start in four classes of capital. DEC-120: facility closure built and off. New golden hashes.
- C34: superseded rules corrected in the documents; the user confirmed DEC-104 over DEC-032 and DEC-069: bank branches and smithies only at core towns.
- C29: detailed merchants' sales outside their home nation count as the buyers' imports, so the state's import score works in detailed nodes. [Draft] Cargo does not remember where it was bought, so a group bringing foreign goods home is not counted. New golden hashes.
- Merchants' premiums and refunds pass through the origin city's guild (C27, DEC-061). New golden hashes.
- DEC-118: home production in villages only; new preserved food category with two goods and two facilities. New golden hashes.
- DEC-117: households grow beans, vegetables and cheese, eat them first and send the surplus to market. New golden hashes.
- DEC-115: household cash by income quintile (C33). DEC-116: continental goods renamed (C35), licenses for trade across borders. Growth softened to keep the 80% income share. New golden hashes.
- Region-scale and larger merchant groups belong to companies again (C26). DEC-106 states its exception: a group too poor for any trip stays idle (C32).
- Supply contracts deliver every week of their term (C39), and a merchant without licenses signs for no licensed good (C38). New golden hashes.
- `RecurringDefectTests` refuses unchecked command enums, citations of unrecorded decisions and leftover temporary tests. `Tools/pre-commit.sh` refuses a commit unless all tests passed on exactly that code and data (`Tools/verify.sh`), and refuses temporary tests, recovery files, assets without a `.meta`, new golden hashes without a changelog entry, and a review changed in one language.
- [03_Decisions.md] DEC-114 (a facility's price follows its earnings)
- [03_Decisions.md, systems/SYS_ROUTE_HAZARDS.md, reviews/META_2026-11-02.md, reviews/META_2026-11-02.ko.md] DEC-113 (player rule gates: presence, state facilities, bank run, insurance, ship load)
- [03_Decisions.md, 04_Roadmap.md, 02_Data_Formats.md, systems/SYS_MARKETS.md, systems/SYS_INTEREST_GROUPS.md, reviews/PROPOSAL_STEP5_2026-11-03.md, reviews/PROPOSAL_STEP5_2026-11-03.ko.md] DEC-112 (direction A: margin in decisions and recipes, payout 50%, documented income, elasticity 0.6, gentler population rule)
- [03_Decisions.md, 04_Roadmap.md, reviews/META_2026-11-02.md, reviews/META_2026-11-02.ko.md, reviews/PROPOSAL_STEP5_2026-11-03.md, reviews/PROPOSAL_STEP5_2026-11-03.ko.md] DEC-111 (guarded loading, warehouse claims, defense from thin stock), proposal for step 5

## 2026-11-02
- [03_Decisions.md, 00_Architecture.md, 01_Overview.md, INDEX.md, 01_Extension_Guide.md, 05_Refactoring_Standards.md, 04_Roadmap.md, reviews/META_2026-11-02.md, reviews/META_2026-11-02.ko.md] DEC-110 (one second a turn on a web build, everything computed; met on the development desktop)
- [03_Decisions.md, 04_Roadmap.md, systems/SYS_BANKING.md, systems/SYS_STATE_ECONOMY.md, reviews/META_2026-11-02.md, reviews/META_2026-11-02.ko.md] DEC-109 (fixes C01, C02, C03 from the meta-analysis)
- [reviews/META_2026-11-02.md, reviews/META_2026-11-02.ko.md, reviews/meta_2026-11-02/] Multi-AI review meta-analysis (59 issues, measurements of the shipped config at full scale)
- [05_Refactoring_Standards.md, 03_Decisions.md, 04_Roadmap.md, 01_Extension_Guide.md, INDEX.md] DEC-108 (refactoring standards, enforced by tests)
- [03_Decisions.md, 04_Roadmap.md, 02_Data_Formats.md, 00_Architecture.md, systems/SYS_STATE_ECONOMY.md, systems/SYS_BANKING.md, systems/SYS_MERCHANTS.md] DEC-107 (fixes from the code review: what counts as income, and who pays) and measurement
- [03_Decisions.md, 04_Roadmap.md, 02_Data_Formats.md, systems/SYS_MERCHANTS.md] DEC-105 (nothing built on a class), DEC-106 (every merchant acts each turn)
- [03_Decisions.md, 04_Roadmap.md, 02_Data_Formats.md, 00_Architecture.md] DEC-104 (classes absorbed by core towns, five core roles)
- [03_Decisions.md, 02_Data_Formats.md, 00_Architecture.md, 04_Roadmap.md, systems/SYS_MERCHANTS.md, systems/SYS_BANKING.md, systems/SYS_MARKETS.md] DEC-099 to DEC-103 (merchant spending and price cover, every node detailed, class nodes with a core, player bonds only, special goods no necessity)

## 2026-11-01
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md, systems/SYS_MERCHANTS.md, systems/SYS_PRODUCTION.md, systems/SYS_INVENTORY.md, systems/SYS_BANKING.md] DEC-098 (traders' margin, excess float paid out, far flows paying wages), where the money goes, and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md, 00_Architecture.md, systems/SYS_MERCHANTS.md, systems/SYS_BANKING.md] DEC-095 (market package), DEC-096 (continental goods and sea trade, P17 done), DEC-097 (bills, government and corporate bonds) and measurement
- [04_Roadmap.md] Where supply sticks, and trials of remedies drawn from real economies
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md, systems/SYS_BANKING.md] DEC-094 (loans and a 90% start float switched on) and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md, systems/SYS_MERCHANTS.md] DEC-093 (merchants weigh a sale against carrying the load on) and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-092 (loans to the traders' float, on trial) and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md, systems/SYS_MARKETS.md] DEC-091 (household-led plans, raw goods, semi-necessities, population at full supply) and traders' money analysis
- [04_Roadmap.md] Demand satisfaction by participant and cause experiments
- [04_Roadmap.md] City income test
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-090 (food grades) and measurement
- [03_Decisions.md, 04_Roadmap.md] DEC-089 (more foods) and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-088 (contract terms, deposit), population check
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-087 contracts sized to demand and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-087 (strategic grants, supply contracts) and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-086 (fewer merchants, associations) and measurement
- [04_Roadmap.md] Measurement by detail mode; `lod.mode` for measuring
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-085 (orders, factory plans, vehicle costs and risks) and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-084 (merchant vehicles) and measurement
- [03_Decisions.md, 04_Roadmap.md] DEC-083 (necessities first) and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-082 (output wages, public town wages) and measurement
- [03_Decisions.md, systems/SYS_STATE_ECONOMY.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-080 (expansion, NPC investment), DEC-081 (tools and seed), emancipation timing, measurement
- [03_Decisions.md, systems/SYS_STATE_ECONOMY.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-079 (free people, migration, emancipation) and measurement
- [03_Decisions.md, 04_Roadmap.md] DEC-078 (input bids) and measurement
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-077 (absentee wages, supply ladder) and measurement; DEC-076 failure count corrected (3, not 51)
- [03_Decisions.md, systems/SYS_STATE_ECONOMY.md, 04_Roadmap.md] DEC-076 (population, city industry, town wages, nobles) and its measurement
- [systems/SYS_STATE_ECONOMY.md] New: labor, tax, defense, land development and subsidy rules gathered from DEC-070 to DEC-074
- [systems/SYS_MARKETS.md] Population numbers corrected to DEC-074 (were DEC-072's); labor and tax moved out
- [00_Architecture.md] Pipeline, cost and known gaps brought up to date; system order table
- [04_Roadmap.md] Remaining work listed; latest measurement; old measurement notes condensed
- [03_Decisions.md] DEC-073 marked unused
- [02_Data_Formats.md] Price and currency keys written in full; frontmatter on 00, 01, 02 and the reference

## 2026-10-31
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md] DEC-074 (subsidies, army safety, reserved construction, Victorian growth), DEC-075 (hex map before front-end work); P18, P19
- [03_Decisions.md, 02_Data_Formats.md, 04_Roadmap.md, systems/SYS_MARKETS.md, SYS_INFRASTRUCTURE.md] DEC-072 (state defense, land development, state facility levy, population by necessity supply)
- [03_Decisions.md] DEC-070 (labor market and employment rate), DEC-071 (income tax)
- [systems/SYS_MERCHANTS.md, 02_Data_Formats.md, 04_Roadmap.md] Producers' share of the float, repeated sale tries and selling trips, labor and tax keys, measurement
- [systems/SYS_PRODUCTION.md] NPC output always reaches the market; only its payment is capped by the float
- [04_Roadmap.md] Bank cost cause and fix, float fix result
- [systems/SYS_MERCHANTS.md, 02_Data_Formats.md] Trade range by personality; groups based in the detailed area stay stepped
- [systems/SYS_MERCHANTS.md, 02_Data_Formats.md] Merchant traits, generations and optional rumors from the reference ([Draft]); detailed merchants in a Burst job
- [04_Roadmap.md] Settled full-scale turn cost and the float shortage on the player's continent recorded
- [references/EconomySystemSpecification.md] Added as an outside reference (not a decision); listed in INDEX.md
- [03_Decisions.md] DEC-067 (needs count usually traded goods), DEC-068 (continent and nation markets supplied), DEC-069 (spawning, four smithies, tool demand 4 -> 12)
- [systems/SYS_MARKETS.md, SYS_MERCHANTS.md, SYS_PRODUCTION.md, SYS_BANKING.md, 02_Data_Formats.md, 04_Roadmap.md] P13d drafts replaced by those decisions; new measurement and what is left
- [data] map_routes.csv: routes up to nation and continent nodes; goods.csv: iron_tools base_demand 12

## 2026-10-28
- [04_Roadmap.md] P13d done
- [systems/SYS_BANKING.md] Price index from published totals built; retuning diagnosis, changes, result and what is left; operator funding over the nation
- [systems/SYS_MARKETS.md] Population need counts offered goods only; income per head defaults in permille (4/4/3/3/2 -> 0.3/0.3/0.3/0.5/2.0); Q-036 resolved
- [systems/SYS_PRODUCTION.md] Input-aware facility spawning; one smithy per city (was 4)
- [02_Data_Formats.md] households.<level>.income_permille replaces households.<level>.income; producers.city.secondary 1
- [04_Roadmap.md] P13c done; P13d and P16 ready
- [systems/SYS_PRODUCTION.md, SYS_INTEREST_GROUPS.md] Dividend and group payout drafts (P13c)
- [systems/SYS_BANKING.md] State spending draft; ten-year measurement and retuning list
- [systems/SYS_MARKETS.md] Income per head derived from measured income (replaces the money-growth rule; cap 50 -> 500)
- [02_Data_Formats.md] Dividend, payout and state spending keys; income keys' new meaning
- [04_Roadmap.md] P13b done; P13c, P15 and P17 ready
- [systems/SYS_MARKETS.md] Drafts for the household budget, payment for delivered units, payout caps, flows between floats and wages to households (P13b); implementation notes and cost
- [systems/SYS_BANKING.md] Drafts updated for floats and household cash; eight-year measurement
- [systems/SYS_PRODUCTION.md, SYS_MERCHANTS.md] Capped sales, flows paid between floats
- [02_Data_Formats.md] households.budget_weeks, markets.trader_float_permille
- [04_Roadmap.md] P13a done; P13b and P14 ready
- [systems/SYS_BANKING.md] Drafts and notes for purses, seeding, exchange through international banks, operator changes, insurance and robbery; measured drain
- [systems/SYS_PRODUCTION.md, SYS_TRAVEL_COSTS.md, SYS_MARKETS.md] Wages, fees and tolls routed (P13a)
- [02_Data_Formats.md] bank.international_reserve_permille

## 2026-10-27
- [03_Decisions.md] Q-039 to Q-042 (Claude added) resolved by DEC-063 (sandbox, seven ranks, ruin ends the game), DEC-064 (managers and hired groups, cash per asset), DEC-065 (group investment, closures), DEC-066 (large groups trade across continents, 65%)
- [01_Overview.md] New: goal, core loop, ranks at a glance
- [systems/SYS_PROGRESSION.md, systems/SYS_AUTOMATION.md] New
- [systems/SYS_MERCHANTS.md, SYS_INTEREST_GROUPS.md, SYS_PRODUCTION.md, SYS_INFRASTRUCTURE.md] Rules from DEC-064 to DEC-066
- [04_Roadmap.md] P14 to P17 added
- [INDEX.md] Stage, document map
- [03_Decisions.md] Q-038 (Claude added) resolved by DEC-061 (closed money loop); Q-036 resolved by DEC-062 (index from published totals after P13b); DEC-042 changed by both
- [systems/SYS_MARKETS.md, SYS_BANKING.md, SYS_PRODUCTION.md, SYS_TRAVEL_COSTS.md, SYS_INTEREST_GROUPS.md] Money loop rules
- [04_Roadmap.md] P13a to P13d added
- [reviews/REVIEW_2026-10-27.md] Design review (fix first, then continue)
- [reviews/PROPOSALS_2026-10-27.md] Options, recommendations and expected effects for the five decisions; money loop measured over six sample years
- [03_Decisions.md] Q-037 (Claude added) resolved by DEC-060: status-quo bias +100% per step; inflation turns groups other than state enterprises against minting (changes DEC-059)
- [systems/SYS_INTEREST_GROUPS.md] Minting stances, status-quo bias rule, sample results
- [02_Data_Formats.md] policy.inflation_opposition_permille
- [04_Roadmap.md] P12b done
- [systems/SYS_INTEREST_GROUPS.md] Drafts for policy steps, influence, stances, the move rule with status-quo bias and player lobbying; implementation notes
- [systems/SYS_LICENSES.md, systems/SYS_TRAVEL_COSTS.md] Licensed goods, license prices and tolls follow nation policy
- [02_Data_Formats.md] policy config keys
- [04_Roadmap.md] P10 done; P12b next
- [systems/SYS_MARKETS.md] Drafts for goods classes, the demand curve, elasticities, quintiles, population, income and yearly change; implementation notes
- [02_Data_Formats.md] goods.csv class, map_nodes.csv population, demand and household config keys
- [00_Architecture.md] Consumption moved into pricing
- [03_Decisions.md] Q-036 updated: the runaway is fixed, unlimited market payments remain
- [04_Roadmap.md] P9b done; P12b ready; P10 must stop the price runaway
- [systems/SYS_BANKING.md] Drafts for money totals, reserve ratio, loan rates, NPC loans, records, statistics and financial events; implementation notes
- [systems/SYS_MERCHANTS.md, systems/SYS_PRODUCTION.md] NPC loans built
- [02_Data_Formats.md] bank and finance config keys
- [03_Decisions.md] Q-036 (Claude added): when measured money totals drive the price index
- [systems/SYS_MARKETS.md] Price runaway noted under open questions
- [04_Roadmap.md] P12a done
- [systems/SYS_INTEREST_GROUPS.md] Drafts for starting groups, owners, ownership changes, guild fees, discounts and halls; implementation notes
- [02_Data_Formats.md] facilities.csv state_owned, group and guild config keys
- [03_Decisions.md] Q-035 resolved by DEC-059 (stances from own trade, state enterprises protect and mint, stances shift with business)
- [systems/SYS_INTEREST_GROUPS.md] Stance rules and table; draft for measuring "own trade"
- [04_Roadmap.md] P12b no longer waits on Q-035
- [03_Decisions.md] Q-033 resolved by DEC-056 and DEC-057, Q-034 by DEC-058; Q-035 (Claude added) registered
- [systems/SYS_INTEREST_GROUPS.md] Player relations, guild benefits, influence and yearly policy review
- [04_Roadmap.md] P12 split into P12a (groups, company, guilds), P12b (influence, policy), P12c (shares, privatization)
- [04_Roadmap.md] P11 done
- [systems/SYS_INFRASTRUCTURE.md] Implementation notes and placeholder numbers
- [02_Data_Formats.md] port and paved columns, ship resale and road config keys
- [03_Decisions.md] DEC-053 (ports), DEC-054 (paved roads), DEC-055 (interest groups) from the user's memo and the form's recommendations; Q-033 and Q-034 (Claude added) registered
- [systems/SYS_INFRASTRUCTURE.md] New: ports and paved roads
- [systems/SYS_INTEREST_GROUPS.md] New: companies, guilds, state and private enterprises
- [systems/SYS_ROUTE_HAZARDS.md] P8 ship draft replaced by DEC-053
- [04_Roadmap.md] P11 ports and paved roads, P12 interest groups
- [04_Roadmap.md] P8 done
- [systems/SYS_ROUTE_HAZARDS.md] Placeholders and Claude's proposals for terrain, encounters, guards, insurance, passage and ships; implementation notes
- [systems/SYS_MERCHANTS.md] Aggregate flows lose the expected encounter share
- [02_Data_Formats.md] terrain and danger columns, hazard, passage and ship config keys
- [04_Roadmap.md] P5 done
- [systems/SYS_MERCHANTS.md] Drafts for trip choice, home continent, upkeep and bankruptcy, aggregate flows, capacities; implementation notes
- [02_Data_Formats.md] Merchant capacity, upkeep, bankruptcy and flow keys
- [00_Architecture.md], [01_Extension_Guide.md] Merchant behavior no longer a placeholder
- [04_Roadmap.md] P9 done (player banking); P9b added for NPC loans, money totals, statistics and events
- [systems/SYS_BANKING.md] Placeholders and Claude's proposals for reserves, deposits, exchange, loans, seizure and auctions; implementation notes
- [02_Data_Formats.md] international_bank column, bank config keys, facility values
- [04_Roadmap.md] P7 done
- [systems/SYS_LICENSES.md] Implementation notes; drafts for base-good scope, purchase and renewal, facility sales, NPC holders
- [02_Data_Formats.md] requires_license column, license and guidance config keys
- [04_Roadmap.md] P3 done
- [systems/SYS_TRAVEL_COSTS.md] Implementation notes; drafts for which coin pays fees and tolls, where the money goes, sample rates
- [02_Data_Formats.md] base_fee, node toll columns, toll config keys
- [04_Roadmap.md] P6 done
- [systems/SYS_PRODUCTION.md] Specialty implementation notes: tags, always carried, lower anchor, output bonus, grade-up
- [02_Data_Formats.md] map_nodes.csv tags, specialties.csv, specialty config keys
- [systems/SYS_TRAVEL_COSTS.md] Surcharge categories come from node specialties
- [03_Decisions.md] Q-032 resolved by DEC-051 (upkeep, bankrupt after 5 weeks below zero) and DEC-052 (lost warehouse claimable for a period)
- [systems/SYS_PRODUCTION.md] Upkeep, negative-cash bankruptcy, warehouse claim; drafts replaced
- [systems/SYS_INVENTORY.md] Lost warehouse claim (DEC-052)
- [02_Data_Formats.md] Upkeep, bankruptcy weeks and claim period keys
- [04_Roadmap.md] P4 done
- [systems/SYS_PRODUCTION.md] Implementation notes for facility cash, inputs, income, bankruptcy, warehouse output; drafts for the bankruptcy trigger, lost warehouse and starting cash
- [03_Decisions.md] Q-032 registered (Claude added): bankruptcy trigger and the lost warehouse's goods
- [02_Data_Formats.md] facility and warehouse config keys
- [04_Roadmap.md] P1 and P2 done
- [systems/SYS_INVENTORY.md] Implementation notes: weight/size columns, per-continent coins, cart, trade commands; executed trades not scaled by modifiers ([Draft])
- [systems/SYS_PLAYER_START.md] Random village start implemented; start_node removed from shipped config
- [02_Data_Formats.md] goods.csv weight/size, cart capacity keys, random start
- [03_Decisions.md] Q-031 resolved by DEC-050 (five quintiles, population, income-proportional luxuries, yearly change)
- [systems/SYS_MARKETS.md] Households and population
- [04_Roadmap.md] P10 ready
- [03_Decisions.md] Q-026, Q-028, Q-029 resolved by DEC-046 to DEC-048; memo as DEC-049; Q-030 (deferred) and Q-031 (Claude added) registered
- [systems/SYS_MARKETS.md] Elasticity, demand weights, Pareto income
- [04_Roadmap.md] P10 market demand added
- [03_Decisions.md] Q-027 resolved by DEC-044; elasticity memo as DEC-045; Q-028, Q-029 registered (Claude added); Q-026 still open
- [systems/SYS_MARKETS.md] New (DEC-045)
- [systems/SYS_BANKING.md] Financial events (DEC-044)
- [03_Decisions.md] Q-025 resolved by DEC-042; memo as DEC-043 (quarterly records, yearly statistics); Q-026 (unselected) and Q-027 (Claude added) registered
- [systems/SYS_BANKING.md] Money totals, minting flow, effects, statistics
- [03_Decisions.md] Q-023 and Q-024 resolved by DEC-038 and DEC-039; memo recorded as DEC-040 (random village start) and DEC-041 (state-owned banks, money totals); Q-025 registered (Claude added)
- [systems/SYS_PLAYER_START.md] New (DEC-040)
- [systems/SYS_BANKING.md] Any-asset collateral, auction with leftover to the bank, state ownership, money totals
- [systems/SYS_MERCHANTS.md] Merchant collateral (DEC-038)
- [systems/SYS_PRODUCTION.md] Seized facilities auctioned (DEC-039)
- [systems/SYS_INVENTORY.md] Cargo and ships as collateral
- [04_Roadmap.md] Random start in P2; P5 and P9 unblocked except money totals
- [03_Decisions.md] Q-019 to Q-022 resolved by DEC-034 to DEC-037; Q-023 and Q-024 registered (Claude added)
- [systems/SYS_ROUTE_HAZARDS.md] Passage, owned ships, NPC merchants need no ship (DEC-034)
- [systems/SYS_PRODUCTION.md] Player facilities go bankrupt too (DEC-035); facility loans and seizure
- [systems/SYS_BANKING.md] Deposits with interest and payment, international bank cities, exchange fee, loan rules (DEC-036, DEC-037)
- [systems/SYS_MERCHANTS.md] No ships needed, merchant loans
- [systems/SYS_INVENTORY.md] Passage uses cart capacity, owned ships carry more
- [04_Roadmap.md] Readiness updated: P1 to P4 and P6 to P9 ready
- [03_Decisions.md] Q-012 to Q-018 resolved by DEC-024 to DEC-030; banking memo recorded as DEC-031 to DEC-033; DEC-019 superseded and DEC-008 changed by DEC-031; Q-019 to Q-022 registered (Claude added)
- [systems/SYS_BANKING.md] New: national banks, international exchange, loans and seizure
- [systems/SYS_LICENSES.md] Per-good, nation-issued, yearly, sell-only licenses (DEC-024)
- [systems/SYS_ROUTE_HAZARDS.md] Terrain effects, ships on water, encounter rules (DEC-025, DEC-026)
- [systems/SYS_TRAVEL_COSTS.md] Toll valuation at local prices (DEC-027); currency moved to SYS-BANKING (DEC-031)
- [systems/SYS_PRODUCTION.md] Facility cash flow and bankruptcy (DEC-028), overflow sold (DEC-029)
- [systems/SYS_INVENTORY.md] Overflow sale, cash in local coins
- [systems/SYS_MERCHANTS.md] Licensed groups, encounters, cross-continent exchange
- [04_Roadmap.md] P9 banks added; readiness updated
- [03_Decisions.md] Q-001 to Q-011 resolved by DEC-011 to DEC-020; DEC-021 to DEC-023 from memo (licenses, terrain, encounters); Q-012 to Q-018 registered (Claude added)
- [systems/SYS_MERCHANTS.md] Bankruptcy and replacement, same costs as the player, partial fills
- [systems/SYS_PRODUCTION.md] Facility cash, terrain-tag specialties with four effects
- [systems/SYS_INVENTORY.md] Weight and size per base good, placeholder capacities, partial fills, licenses
- [systems/SYS_TRAVEL_COSTS.md] Base fee per trip, toll on every entered node with specialty surcharge, gold-unit purse with exchange fee
- [systems/SYS_LICENSES.md] New (DEC-021)
- [systems/SYS_ROUTE_HAZARDS.md] New: hard terrain and random encounters (DEC-022, DEC-023)
- [04_Roadmap.md] P7 licenses and P8 terrain and encounters added; readiness per phase
- [INDEX.md] New entry point for the design docs
- [03_Decisions.md] DEC-001 to DEC-010 recorded; Q-001 to Q-011 registered (Q-002 to Q-011 Claude added)
- [systems/SYS_MERCHANTS.md] New: arbitrage merchants with cargo and travel time (DEC-003)
- [systems/SYS_PRODUCTION.md] New: input purchase, all-or-nothing, player output to storage, specialties (DEC-004, DEC-005, DEC-010)
- [systems/SYS_INVENTORY.md] New: item weight and size, cart and warehouses, trading at current price (DEC-005, DEC-006, DEC-009)
- [systems/SYS_TRAVEL_COSTS.md] New: base fee plus per-unit cost, protective tariffs, exchange (DEC-007, DEC-008)
- [04_Roadmap.md] New: implementation phases P1 to P6
