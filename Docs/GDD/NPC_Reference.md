# FES NPC reference for character artists

2026-12-17 · rust-port 3278c87 with local changes, separate review tree d6b61a6 and UX V27 mock. Preproduction inventory only. No design approval or runtime validation.

**Choosing a subject**　Use §2 for portraits, §1 for travelling group representatives and §§3–4 for town roles. Groups have multiple functions and staff can leave to found firms. Counts overlap. All visual suggestions are original proposals.

## 1. Nine merchant group types in the engine

Personality governs load budget, minimum markup over purchase price, loss weight and home-based reach. Occupation affects distance scoring, capacity and upkeep. Values combine enabled defaults with free and fullscale data. Reserves, affordability and port or crossing exceptions affect realized spending and destinations.

| Personality | Cash cap | Min markup | Loss weight | Reach |
|---|---:|---:|---:|---|
| Cautious | 50% | 20% | ×3 | Region |
| Normal | 75% | 10% | ×2 | Nation |
| Aggressive | 100% | 0% | ×1 | Continent |

Local divides profit by travel weeks squared, Expedition applies no distance divisor and Peddler divides by weeks with half capacity and upkeep. Aggressive describes financial exposure. A cautious expedition group can still pick a longer route inside its region.

| trait_id | Personality × occupation | Suggested moment |
|---:|---|---|
| 0 | Cautious × Local | Rechecks the scale weight against the ticket at a familiar stall. |
| 1 | Cautious × Expedition | Sets a separate return purse on an unfolded map. |
| 2 | Cautious × Peddler | Sets down a small load to check each seal and knot. |
| 3 | Normal × Local | Offers a sample while marking a ledger line. |
| 4 | Normal × Expedition | Compares total returns on two route sheets. |
| 5 | Normal × Peddler | Balances a pack while checking market dates. |
| 6 | Aggressive × Local | Indicates every remaining bundle at a nearby stall. |
| 7 | Aggressive × Expedition | Hands over a manifest while pointing to the far edge of a chart. |
| 8 | Aggressive × Peddler | Opens a compact case wide, one foot already pointed onward. |

**Variants**　Top capital starts with a wagon, average and modal with a cart, player-like with pack animals. Vehicles can change. Location, home, destination, arrival, scale, owner, association, cash, deficit duration, load cost and hedge floor are separate. Rumors default off with four memory slots. Annual succession defaults to 5% with a 15% random draw. Group succession differs from staff retirement.

## 2. Named characters in the UX V27 mock

**Luna** guides the first trade, asks for personal and company names, responds to a choice and guides the wheat license handoff. Suggested pose with an open hand waiting for a reply and a folded license. Haru is the demo player and Silver Bell the firm. Scene 001 in the script is blank.

Numbers give **age / skill / potential / fit / ambition / pay per four weeks (G)** for first applicants. Names can rotate. The last column gives suggestions.

| Role and name → successor | Work and skill | Temperament and goal | Values | Suggested gesture |
|---|---|---|---|---|
| Accountant Rina → Sera | Verify books, arithmetic | Enterprising, own firm | 22/42/96/92/95/1 | Draws a blank book closer after checking the totals. |
| Appraiser Owen → Eden | Gem appraisal, perception | Meticulous, high-end appraisal office | 35/63/88/96/58/3 | Rests an elbow to rotate a sample. |
| Interpreter Mira → Viola | Translate contracts, languages | Sociable, overseas branch | 27/56/99/86/84/2 | Turns the translation toward both parties. |
| Driver Theo → Pavel | Haulage, stamina | Adventurous, transport fleet | 24/48/82/79/76/1 | Gathers reins and looks beyond the pass. |
| Keeper Ella → Lea | Inventory, management | Cautious, secure retirement | 44/67/86/97/42/3 | Checks release slip and seal before turning the key. |
| Guide Noah → Aaron | Wayfinding, exploration | Independent, own route | 30/58/94/88/90/2 | Adds a side path to a personal map by a signpost. |
| Scribe Anna → Ivy | Copying, record keeping | Calm, train a pupil | 58/72/83/94/28/4 | Turns a copy toward a pupil and indicates a line. |
| Negotiator Luca → Dante | Brokerage, rhetoric | Competitive, expand trade network | 31/60/98/91/88/2 | Slides revised terms forward while watching the response. |

Applicants start at 60 loyalty. The mock covers employee, supervisor, partner, training, rewards, tenure, offers, transfers, spin-offs, retirement and succession. Successors start at 19 with half the mentor’s skill rounded down and reuse the role profile. Nonpartner supervisors with ambition ≥75 also need tenure and loyalty conditions to found firms. Retirement is at 60. Consider changing badges and tool wear while preserving facial landmarks.

## 3. Possible town and market roles

These suggestions personify economic functions. Rows do not imply separate personality, name or dialogue records.

| Source and actor | Interests or relationships | Suggested representative |
|---|---|---|
| Engine 0 Company | Facilities, groups, hiring and outsourcing | Manager comparing branch ledgers |
| Engine 1 Guild | City and trade membership, insurance, storage and referrals | Clerk checking a seal against a pass |
| Engine 2 State enterprise | Strategic production and state interests | Overseer with sealed quotas |
| Engine 3 Private enterprise | Family or individual facilities and groups | Owner returning from counter to bench |
| Engine 4 Wholesaler | Market stock, no starting cash, buys and resells | Dealer tallying crates |
| Review 5 Trading company | Buys, moves and resells for spread | Trader comparing tickets |
| Review 6 Carrier | Freight for a fee | Carrier matching tag to receipt |
| Consignment plan | Principal owns goods, agent negotiates terms and fee | Agent sorting owner tags |
| Banks and finance | Deposits, loans, collateral, bills, auctions and FX | Changer with scales, lender with register, auction clerk with lot cards |
| Exchange and investment | Shares, bonds, voyages and dividends | Broker taking orders, investor awaiting settlement |
| Crown and administration | Taxes, tolls, licenses, minting and works | Receipts, travel documents or mint samples |
| Noble houses, lord and vassal | Fiefs, taxes, aid and protection | Representatives holding counterpart deeds |
| Households, free people and labor | Necessities, wages and migration | Shopper or worker packing to relocate |
| Manor draft, laborer and lord | Labor obligations, pay and harvest | Worker counting days and lord checking stores |
| Travel hazards | Hired guards, bandit and monster encounters | Escort at the edge of the group, encounters as separate creature or crowd concepts |
| UX mock | Relief, guild and academy patronage, four rival sectors | Server, storekeeper, navigation teacher and rival representative |

Review kinds 7 Closed Company and 8 Company Estate track closure and assets. Commoner, knight, baronet, baron, viscount, count, marquess, duke and grand duke form the mock player ladder. Beginner, short-haul, long-haul, speculative trader and general manager are player options.

### Other dispositions in design documents

- **Production aid purchases**　Calculating owners check profit, habitual owners buy when affordable and available, frugal owners skip. Proposed proportions 50/30/20%. State owners are habitual, unowned facilities calculating, mandates override. Show cost comparison, standing orders or a withheld order.
- **Harvest sales**　Disposition and funds matter by decision. Proposed calculating lords wait for gains net of storage and spoilage, habitual ones spread sales until next season and generous ones release all. Proposed mix 50/30/20%. Under eight weeks of funds all would release stock. Generosity and distress can look alike.
- **House favor and patronage**　Donations, investment and sponsorship affect relationships. Stage only disclosed events. Gender, species, face, build, color, costume, voice and standard pose remain open.

## 4. Facility index for workplace casting

The 81 facility keys shared by free and fullscale are grouped by suggested work scenes. Appearance depends on era and location. Keys are literal, actions and props are suggestions.

| Action and prop | Facility keys |
|---|---|
| Farming, hunting and fishing · basket or net | grain_farm produce_farm ranch hunting_lodge fishery fibre_farm |
| Logging, quarrying and mining · sample or bin | logging_camp quarry clay_pit mine salt_works aether_mine |
| Food processing · measure or vat | mill malthouse butchery oil_press bakery porridge_kitchen brewery dairy fish_salter pickler sausage_maker cannery |
| Textiles and leather · spool or pattern | tannery spinnery weavery tailor cobbler |
| Timber and construction · square or mold | sawmill charcoal_kiln stoneyard brickworks cement_kiln joinery cooperage cartwright |
| Metals and machinery · apron or gauge | iron_smelter copper_smelter gear_foundry steelworks wire_works cell_works ironmonger clockmaker toolsmith engine_works lathe_works heavy_works |
| Paper, printing and crafts · proof or bench | paper_mill printing_house glassworks glassblower potter chandlery lampworks |
| Alchemy and pharmacy · graduated vessel | aether_refinery reagent_works artifice_works apothecary elixir_house filament_works |
| Specialty harvest and extraction · samples | saffra_garden mirel_terrace luneth_grove varn_field elowen_bog solith_mine argen_mine keshite_dig dravine_pit mythar_mine |
| Specialty crafts · scent case or cloth | spice_house silk_mill dye_works goldsmith silversmith tea_house perfumery lapidary mythar_forge |

## 5. A shared staging exercise

**One more crate arrives.** Keep the outfit and crate constant to test role and temperament separately, following the [general design reference](../../reports/Character%20personality%20and%20occupation.md).

| Person | Hands and gaze | Visible result | Reduce ambiguity |
|---|---|---|---|
| Ella | Holds the key and looks from the receipt to a vacant slot. | Crates bear matching location numbers. | Keep the seal intact to distinguish receiving from appraisal. |
| Owen | Takes one gem out and holds it by a sample. | Equal-sized stones arranged by hue. | Show the turn of one stone to distinguish appraisal from counting. |
| Rina | Reconciles quantity and cost, then budgets the next purchase. | A total and a plan on adjacent pages. | Combine two slips into a single entry to distinguish calculation from copying. |

Do not expect viewers to infer Rina’s ambition to found a firm in one frame. Repeat choices that prepare her future business in later scenes.

## 6. Source map

- [Merchants](systems/SYS_MERCHANTS.md) · [Traits](../../engine/fes-sim/src/agents/merchants/traits.rs) · [Defaults](../../engine/fes-data/src/config/defaults.rs) · [free](../../data/free/config.csv) · [fullscale](../../data/fullscale/config.csv)
- [Owners](../../engine/fes-sim/src/agents/groups.rs) and same path at d6b61a6 · [State](systems/SYS_STATE_ECONOMY.md) · [Banking](systems/SYS_BANKING.md) · [Encounters](systems/SYS_ROUTE_HAZARDS.md) · [Facilities](../../data/free/facilities.csv)
- [Aids §5.3](../superpowers/specs/2026-12-14-aid-redesign-design.md) · [Manor M8 and R5](../superpowers/specs/2026-12-15-seasons-manor-patronage-design.md) · [Intermediation](../superpowers/plans/2026-12-11-intermediation-and-transport.md)
- `D:/FES-art-1216/` → `대화_원고.ko.md`, `first-trade/README.ko.md`, `ux-v27/{story,crew19,rank19,peer19,turn10}.js` · `roles19`, `profile20`, `crewWeek19`, `crewAction19`.
