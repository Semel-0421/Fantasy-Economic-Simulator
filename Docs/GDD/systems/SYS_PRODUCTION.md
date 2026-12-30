---
doc: SYS-PRODUCTION
title: Production and node specialties
status: draft
updated: 2026-10-27
related: [SYS-INVENTORY, SYS-MERCHANTS, SYS-BANKING, DEC-004, DEC-005, DEC-016, DEC-018, DEC-028, DEC-029, DEC-035, DEC-037, DEC-137]
---

# Production and node specialties

## Purpose
Facilities (farms, mines, workshops, services) turn recipe inputs into outputs every week. Shortages of
raw materials propagate to finished goods, and each node's specialties give every market a local identity.

## Rules
- [Draft] Recipe inputs and aids accept every grade of their good: stores first, then own and reachable ancestor markets; each source prefers the recipe grade, then nearest grades, higher first on a tie. Location order takes priority over grade preference: own-cell Low is used before an ancestor's recipe-grade input. Every output, including specialty upgrades, is capped by the lowest input or aid grade actually consumed (economy-flow 13.2).
- [Draft] With `world.sized_start=1`, turn-0 facilities follow regional anchor-price demand: village primaries, city workshops/services, era levels capped by `facility.max_level`, and soft node slots; hand-tools makers round up and each demanded good keeps one terrain-eligible maker per continent (living-start spec 5.1, 7.6).
- [Confirmed] A facility buys its recipe inputs from the stock of the nearest market (own node, then
  ancestors) that trades each input (DEC-004).
- [Confirmed] All or nothing: if any input is short, the facility produces nothing that week (DEC-004).
  Partial fills (DEC-020) therefore count as short.
- [Confirmed] Every facility, NPC or player-owned, holds cash and pays for its inputs (DEC-018).
- [Confirmed] Output of player-owned facilities always goes to the player's warehouse at that site (DEC-005).
- [Confirmed] Output that does not fit the warehouse is sold at the market (DEC-029).
- [Confirmed] NPC facility output keeps going to the nearest market that trades the good.
- [Confirmed] Nodes carry terrain tags (coast, mountain, forest...); specialties are assigned from them
  automatically (DEC-016).
- [Confirmed] A tag in `specialties.csv` has a kind per good (DEC-137): `affinity` favours the good
  (the four effects below), `exclusive` makes the tag the only place the good can be made: a facility
  outputting an exclusive good must stand on exactly that tag (`aether_vein`, the ten `sp_<key>` tags),
  and a facility of exclusive terrain starts with producers only at villages carrying the tag.
- [Confirmed] A facility type has an optional `terrain` (tags separated by `|`): a primary facility
  stands only on a node carrying one of them; a node without a matching tag gets no primary producer;
  repurposing a facility to a type whose terrain the node lacks is refused (DEC-137).
- [Confirmed] A facility has a recipe per era (`recipe_e1` to `recipe_e4`); a world loads one era and each
  facility uses the latest recipe not after it. Goods of later eras are not loaded (DEC-137).
- [Confirmed] A specialty gives four effects (DEC-016):
  - production bonus for facilities making it at that node
  - the node's market always carries it
  - a chance of higher-grade output
  - a lower local price
- [Confirmed] Starting cash per industry tier comes from config (DEC-028).
- [Confirmed] NPC output is sold at the market's current price, which is the facility's income (DEC-028).
- [Confirmed] Traders pay the price less their margin, 25% in the sample data (previous: the price; DEC-098).
- [Confirmed] A facility whose cash runs out goes bankrupt and gets a new operator (DEC-028).
- [Confirmed] This applies to player-owned facilities too: the player loses the facility (DEC-035).
- [Confirmed] Facilities can borrow from banks, pledging facilities as collateral (DEC-037).
- [Confirmed] Unpaid debt leads to seizure of collateral facilities after a grace period (DEC-033,
  DEC-037).
- [Confirmed] A seized facility is auctioned (the player may bid); with no winning bid it goes to a new NPC
  operator (DEC-039), a family of its node, its nation or its continent, in this order (SYS-BANKING).
- [Confirmed] Facilities pay a weekly upkeep (wages), which can push cash below zero (DEC-051).
- [Confirmed] A facility whose cash stays below zero for 5 consecutive weeks goes bankrupt (DEC-051).
- [Confirmed] When the player loses a facility, they can still empty its warehouse for a period; what is
  left afterwards is gone (DEC-052). Its unsold goods on its own town's shelf go back into the warehouse, at the
  bankruptcy or when a facility seized for the player's loan is sold to another (user, 2026-12-27); goods that are
  reserved, under an agent or on another town's shelf go with the facility.
- [Draft] Upkeep per level-1 facility: primary 50, secondary 100, tertiary 50, times the facility level
  (`facility.<tier>.upkeep`).
- [Confirmed] Upkeep is paid as wages to the households of the facility's node (DEC-061; built in P13a
  and P13b).
- [Confirmed] NPC output always reaches the market; the producer is paid only as far as the traders' float
  there can pay, and the rest goes unpaid (previously: the unpaid part of the output was lost, P13b,
  SYS-MARKETS). Player output sold as overflow is still capped in units.
- [Confirmed] Profit above 26 weeks of costs is paid out at 10% a week to the owning group (DEC-061).
- [Draft] Built in P13c: costs are the week's upkeep plus its inputs at current prices, whether bought or
  not (`facility.dividend_buffer_weeks`, `facility.dividend_permille`). Only NPC-run facilities pay;
  the player's and those a bank holds before auction do not. A facility without a group pays the
  households of its node.
- [Draft] A founded company pays its members by stake from its own receipts after outside facility shareholders are paid.
  It pays up to the group's payout share of net dividends or gains on rights, leaving cash for this week's bond interest
  and instalments. Nothing is paid while a debt is behind or tax is owed. A family passes the group's payout share of
  its receipts to its local households. An estate keeps the whole receipt for creditors. If there are no members, the
  payout goes to the households of the company's seat (DEC-160, NC9).
- [Draft] A founded company may build, expand or change the use of a facility at its seat during its yearly investment
  turn. Its projects and the town investor's projects share the town's limit (DEC-080, DEC-160).
- [Draft] After the town investor and existing companies, one or more local founders can use the shared limit to
  open at most one company and its first facility per place per year. Their stakes cover the full cost, including the
  facility's starting cash and the first fee for a mining right. The new facility joins the craft guild for its region
  and trade under the usual membership rules. Founders do not bid at auctions of facilities or rights. The company's
  kind and liability follow the founders and their funding. Its fixed aid habit comes from the largest contributor if
  that contributor is a family. Otherwise the habit is drawn from the seed and company row (DEC-080, DEC-160, NC8,
  NC16, NC20).
- [Confirmed] Interest groups build new facilities and raise levels (DEC-065); a facility that loses money
  two years in a row closes (DEC-065). [Draft] Built and switched off for now (DEC-120); its goods go to its owner, its cash to its shareholders. A farm with a crop stops sowing and closes once the crop is in. A facility taken over after a bankruptcy may change its use once (DEC-125). A facility stands on a plot of its node; founding one needs a free plot, bought at a price that rises as land gets scarce (DEC-128). A facility is split into shares; its group lists up to 49 of 100 for working cash, and holders get their part of its dividends (DEC-129).
- [Confirmed] A facility with a manager sells its output and buys its inputs on its own (DEC-064,
  SYS-AUTOMATION).
- [Draft] Claim period on a lost warehouse: 8 weeks (`cargo.lost_warehouse_weeks`); during it the player
  may only take goods out. Buying the facility back ends the claim, the goods staying the player's.
- [Draft] Starting cash per tier: primary 500, secondary 2,000, tertiary 1,000 (`facility.<tier>.start_cash`).
- [Draft] Bought inputs are not scaled by event modifiers, like the player's purchases; output still is
  (Claude's proposal).
- [Draft] Tag list, tag-to-specialty table and effect sizes start as placeholder data and config values,
  tuned in balancing (not a design question).

## Edge cases
- Several facilities competing for the same stock: they are served in facility order (deterministic).
- A facility that can afford only part of its inputs: counts as short (all or nothing).

## Unity implementation notes
Cash, inputs, income, bankruptcy and player output (P4), specialties (P6) and NPC loans (P9b, see
SYS-BANKING) are implemented.
- `ProductionJob` (single-threaded Burst) runs two passes per facility in facility order: check every
  input's stock and the total cost, then buy (stock out, through supply into demand, like
  `MarketFlows.Buy`), pay, and produce. An input with no market anywhere means the facility never produces.
- `FacilityTable` has `Cash`, `NegativeCashWeeks` and `WarehouseClaimUntil` (section version 2;
  `FacilityTableV1Migration` writes an unset cash that `ProductionSystem.OnLoaded` replaces with the tier's
  starting cash). After the production job and the warehouse overflow sale, `FacilityUpkeepJob` (Burst)
  charges upkeep and lists bankrupt facilities. Bankruptcy resets the row (NPC owner, automated, starting
  cash) when the group can pay for it, else the bank takes the facility and auctions it (SYS-BANKING); it sets the
  warehouse claim for a player facility and publishes `FacilityBankrupt`; an expired claim clears the warehouse and publishes `LostWarehouseCleared`.
  Unsold shelf lots, reserved and agency lots too, do not hold a bankruptcy: they stay in the facility's name,
  but for the free ones a player loses at home (`return_shelf`). The warehouse's room does not refuse those. A
  secured bill or a request in flight does. A storage debt is a charge on the lots and stays with them; a facility
  without a lot on a shelf has its debt written off against the market's operator.
- The job emits player-owned output into a buffer; the system then stores it in
  `CargoHolders.Warehouse(facility)` (capacity `cargo.warehouse.max_weight` / `max_size`, [Draft] 2,000 /
  1,500) and sells the overflow into the facility's cash.
- `MoveCargoCommand` moves goods between the cart and the warehouse (out of a lost warehouse during its
  claim), `MoveFacilityCashCommand` pays coins in or takes them out; both need the player at the facility's
  node. A bought facility keeps its cash.
- Until P5 carries ore to cities, smithies only pay upkeep, so they cycle through bankruptcy and new
  operators about every 25 weeks.
- Specialties: `map_nodes.csv` has a `tags` column and `specialties.csv` maps tags to categories or base
  goods (file and column names Claude-chosen, [Draft]). `NodeSpecialties` (world component, not saved)
  holds each node's specialty base goods; a node's specialties come from its own tags only.
- Always carried: `MarketLayoutBuilder` adds a node's specialties in every grade its level carries for any
  good (a village: Low and Mid).
- Lower price: `MarketStore.CellSpecialty` marks the cells; their anchor (and starting price) is
  multiplied by `specialty.price_permille`.
- Production: an output line of a node's specialty is multiplied by `specialty.output_permille`; inputs
  stay the same. Of that output, `specialty.grade_up_permille` comes out one grade higher: a detailed
  facility rolls once per line and week (all or none), an aggregate one splits by the expected share. No
  grade-up from Best, or when no market up the hierarchy trades the higher grade.
- Effect sizes ([Draft]): output x1.25, 20% one grade higher, local anchor x0.8. Facility spawning does
  not favour specialties.
- [Confirmed] A facility type with inputs is drawn only where some facility makes every input in the node's
  subtree (a bakery where grain grows, a toolsmith above iron smelters); with no such type a primary
  producer fitting the node's terrain takes the slot. Facilities on exclusive terrain are not drawn but
  started at the villages that carry their tag. [Confirmed] Capital facilities (toolsmith, cooperage,
  cartwright) and specialty processors stand only at core towns, with no count kept (DEC-104, which
  replaces DEC-069's four per city). Hand tools (`hand_tools`, the old iron tools) have a base demand of 0:
  only industry buys them as upkeep goods (DEC-137).
- [Draft] Input store (economy-flow spec 6.8, 6.9): a facility holds a store of each input and aid of its recipe, capped at 8 weeks of its need (`request.store_cap_weeks`). Each week it uses the store first and buys only the rest from its market; the all-or-nothing check counts store and market together, and only the market part is paid for. A stored good spoils at its own rate (`spoil_permille`, DEC-154), and one that spoils fast is stored for a week only. A new world starts every facility with 4 weeks of its inputs and aids (`request.start_store_weeks`), so the economy begins as if already running. The store stays with the facility when it changes owner, is seized or closes; on a change of use the store of goods the new recipe does not use is sold to the facility's market at the trader offer.
- [Draft] Harvest (DEC-153): a farm whose good is in `harvest.csv` works every week, and its output grows in the field as a standing crop. In the first week of its season the crop times the year's yield becomes the harvest, which comes in over the season, most in the middle weeks: seed store first, then the owner's warehouse or the market. What finds no room stays due. The crop is not stock. While it stands the facility cannot change its use. A seasonal farm keeps 52 weeks of costs before a dividend.
- [Draft] Facility requests (economy-flow spec 6.2, 6.3): a facility whose input store holds under `request.store_weeks` of an input's weekly need, while its market cell has less than a week of that input in stock, posts a public request for the units that top the store up to that many weeks, less what it already asked for (one open request per facility and good; a new shortfall raises its quantity). The reward starts at the market price of the good plus `request.start_premium_permille` and rises `request.weekly_rise_permille` a week while unfilled and with no lot reserved, up to the break-even input price (the price at which its outputs, sold to the traders at current prices, just cover its inputs and upkeep; never below the start reward). The reward times the quantity leaves the facility's cash into the board's escrow, only from cash above `request.facility_upkeep_floor_weeks` of its upkeep and inputs (a week of upkeep plus a week of market input cost, times the weeks; a smaller quantity if that is all it can cover, never a loan). Escrow is the facility's own money in its books (no false loss or profit when posted or refunded), and a facility with cash below zero takes its open requests back before the week counts as a loss week. The escrow of units still open returns at the deadline, `request.deadline_weeks` after posting; a facility that closes, is seized, changes owner or changes its use withdraws its requests and gets the whole escrow back. A request is seen within `request.reach_turns` road turns of its node. A player-owned facility posts only when the player turns it on for that facility (off by default). Escrow counts as money in the coin ledger. Nobody delivers yet: merchants, towns and the player come with the later steps of the economy-flow plan.
- [Draft] Output market (economy-flow spec 12.3): an output line sells at its facility's own node only when something there uses the good: households with demand for it, or an input or aid line of a facility standing there (a facility's seed for its own good does not count). Otherwise it sells in the cell of the nearest ancestor that carries the good, normally the parent city, and when no ancestor within reach carries it, at its own node. The producer pays the road's per-unit cost (`cost_per_unit`, summed over the hops) times the units it sells, out of its cash, to the households of the node it ships from (as a merchant's carriage fee goes). A player facility pays it on the overflow it sells. The layout gives every city the goods the villages under it can make for sale, so the ancestor always carries them.
- [Draft] Inputs and aids reach up the chain (economy-flow spec 12.4, DEC-004): for each input and aid line a facility takes from its own input store first, then from its own market's stock, then from each ancestor market that carries the good, nearest first (the nodes above the market of its own cell, within road reach). The check is all or nothing over the store and every one of those cells together: if the line's units are short in total, nothing is bought for that line (a required input stops production, an aid leaves the facility unaided). Units bought from an ancestor cost that cell's price plus the road's per-unit charge from the facility's node, the charge paid out of the facility's cash to the households of its node, as the haul on output is (spec 12.3). Aid lines post requests like inputs: the facility asks to top the aid's store up to `request.store_weeks` of the line's weekly need, when the market of its own cell cannot cover a week. Hand tools are a common good (no `licensed` tag) and the toolsmith is not core-only. A closed facility (level 0) is not a buyer when deciding where a village's output sells.
- [Draft] Utilisation wages (economy-flow spec 13.4, user 2026-11-18): weekly fixed wages are `base * min(handed, capacity) / capacity`, where `base = facility_upkeep[tier] * level`. Capacity sums the recipe's output units at the facility's efficiency and expanded level, then applies each output multiplier and its supply modifier, rounding half away from zero at each fixed-point multiplication as in Task 11 W2; it precedes weekly variance, the demand plan and missing-aid reductions. Handed units count actual market handovers, including unpaid NPC output; zero capacity pays zero, and the final positive integer division discards fractional coins. Output-linked wages are unchanged, and the facility debit equals the household credit (including wages sent away). Player facilities use the same wages: warehouse storage does not count as a handover; overflow actually handed to a market does.
