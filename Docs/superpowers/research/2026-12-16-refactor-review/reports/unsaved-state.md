# Unsaved state register

Default modules, complete turns before commands, LOD 1 and 2. Mode 0 remains a possible save defect. At a quarter opening begin_turn can consume old detail before the LOD phase while load reevaluates the current position. No mode 0 verdict.

Paths relative to engine/fes-sim/src. Simulation.data_hash is in the header (simulation.rs:93-101). WorldState statistics are persisted by stats/save.rs:57-120,257-272 with exceptions below. Derived containers refer to registration layout. Child rows have individual verdicts. Register custom event handlers identically on both sides.

Compare only after each writer runs. DefenseSystem paid, value and carry reset on purchase weeks (agents/defense.rs:77-83,141-145). MerchantSystem.scratch.rows clears before collection (agents/merchants/job.rs:435-459). Test-only collected_at records its last writer. Refresh offers then restore both caches after observation.

| Value | Last writer | First reader | Verdict | Evidence |
|---|---|---|---|---|
| `Simulation.ctx` | builder construction | step | derived | simulation.rs:32-51, context.rs:61-84 |
| `Simulation.pipeline` | module registration | ordered advance | derived | pipeline.rs:31-50,69-85,186-197 |
| `TurnPipeline.systems[].id` | module registration | ordered advance | derived | pipeline.rs:31-50,69-85,186-197 |
| `TurnPipeline.systems[].phase` | module registration | ordered advance | derived | pipeline.rs:31-50,69-85,186-197 |
| `TurnPipeline.systems[].order` | module registration | ordered advance | derived | pipeline.rs:31-50,69-85,186-197 |
| `Simulation.scenario` | arrival only | step guard | empty | builder.rs:279-284, simulation.rs:44-49,135-141 |
| `SimContext.world` | context creation | begin_turn | derived | context.rs:61-85, pipeline.rs:203-231 |
| `SimContext.services` | context creation | begin_turn | derived | context.rs:61-85, pipeline.rs:203-231 |
| `SimContext.events.handlers` | module subscription | event dispatch | derived | events.rs:52-64,126-143 |
| `SimContext.events.pending` | finish_turn drain | phase dispatch | empty | pipeline.rs:270-275, events.rs:100-111 |
| `SimContext.events.turn_log` | begin_turn clear | report | rebuilt | events.rs:86-89, simulation.rs:49-56 |
| `SimContext.commands.queue` | Commands drain | Commands drain | empty | commands/mod.rs:79-89,102-105,129-143 |
| `SimContext.commands.applied` | Commands reset | applied_this_turn | rebuilt | commands/mod.rs:97-109 |
| `SimContext.schedule.cadence[].period` | config at build | is_due | derived | schedule.rs:13-30,42-54 |
| `SimContext.schedule.cadence[].offset` | config at build | is_due | derived | schedule.rs:13-30,42-54 |
| `WorldState.components` | module registration | component lookup | derived | world/mod.rs:373-400,423-450 |
| `WorldState.by_type` | module registration | component lookup | derived | world/mod.rs:373-400,423-450 |
| `WorldState.by_key` | module registration | component lookup | derived | world/mod.rs:373-400,423-450 |
| `WorldState.household_core` | map registration | account mapping | derived | world/mod.rs:352-370,560-590 |
| `WorldState.nation_start` | map registration | account mapping | derived | world/mod.rs:352-370,560-590 |
| `WorldState.continent_start` | map registration | account mapping | derived | world/mod.rs:352-370,560-590 |
| `WorldState.international_bank` | map registration | account mapping | derived | world/mod.rs:352-370,560-590 |
| `WorldState.exchange_budget.turn` | first settlement | take or available checks turn | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.exchange_budget.free` | first settlement | take or available checks turn | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.exchange_budget.held[].source` | first settlement | take or available checks turn | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.exchange_budget.held[].destination` | first settlement | take or available checks turn | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.exchange_budget.held[].amount` | first settlement | take or available checks turn | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.contract_cash[].node` | scenario contract after arrival | cash balances | empty | stats/journal.rs:674-697, stats/account.rs:221, builder.rs:282 |
| `WorldState.contract_cash[].amount` | scenario contract after arrival | cash balances | empty | stats/journal.rs:674-697, stats/account.rs:221, builder.rs:282 |
| `WorldState.opening_reserve` | before warm-up | balances and purchase | carry | builder.rs:264-269, scenario/rules.rs:91-151,170-185 |
| `WorldState.opening_reserve.Hold.buyer` | before warm-up | balances and purchase | carry | builder.rs:264-269, scenario/rules.rs:91-151,170-185 |
| `WorldState.opening_reserve.Hold.currency` | before warm-up | balances and purchase | carry | builder.rs:264-269, scenario/rules.rs:91-151,170-185 |
| `WorldState.opening_reserve.Hold.coins` | before warm-up | balances and purchase | carry | builder.rs:264-269, scenario/rules.rs:91-151,170-185 |
| `WorldState.opening_reserve.Bid.buyer` | protected purchase after arrival | opening bid | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.sponsor` | protected purchase after arrival | opening bid | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.continent` | protected purchase after arrival | opening bid | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.base_price` | protected purchase after arrival | opening bid | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.floor` | protected purchase after arrival | opening bid | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.quantity` | protected purchase after arrival | opening bid | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.journal.external_inventory_costs[].basis.tax.group` | sale posting | financial reporting uses book only | unread | stats/save/intermediation.rs:166-179, stats/inventory.rs:20-43 |
| `WorldState.journal.external_inventory_costs[].basis.tax.raw` | sale posting | financial reporting uses book only | unread | stats/save/intermediation.rs:166-179, stats/inventory.rs:20-43 |
| `WorldState.journal.player_consignments[].market` | finish_turn drain | event delivery | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].good` | finish_turn drain | event delivery | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].filled` | finish_turn drain | event delivery | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].proceeds` | finish_turn drain | event delivery | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].operator_fee` | finish_turn drain | event delivery | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].continent` | finish_turn drain | event delivery | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].turn` | finish_turn drain | event delivery | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `Simulation.preview_scratch.sold_owned` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.deposited_owned` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.stock` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.supply` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.demand` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.cash` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.saved_year` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.cells` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.custody` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.pending_intake.units` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.pending_intake.sequences` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.foreign_sales` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.next_sequence` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.pledges` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.pledges_by_cell` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.reservations` | preview take | preview restore only | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |

## Services

Paths start at `engine/fes-sim/src`. Reuse the same definitions and builder overrides. Readers identify the first applicable entry point on that path. `begin_turn` precedes every phase (pipeline.rs:195-224). Immutable definitions, account identifiers and amounts are atomic inputs. Registration covers world/mod.rs:592-599, economy/mod.rs:98-100, agents/mod.rs:165-219, builder.rs:184,198,257 and the lazy markers below.

- LOD 1 and 2 are constant. Mode 0 is excluded as a possible save defect. An opening quote can see the previous position's detail before Lod, while load evaluates the current position.
- The Environment fold follows event changes (economy/world_events.rs:37-67). Later script changes start at arrival (scenario/script.rs:507). Saved policy steps and base rates restore both toll lists.
- With prehistory, load omits scenario rules. Carry the entire option including the opening state and scripted raids. Free has no rules.
- Explicitly refresh both offer books. Trailing group zeros are spare allocation (agents/bond_desk.rs:34-37). After taking opening requests only the local plan changes. Missing and empty request services are equivalent for decisions. Exclude outcome counters.

| Value | Last writer and phase | First applicable reader | Verdict | Evidence |
|---|---|---|---|---|
| `Services.database` | Build or load | begin_turn facility quotes | derived | builder.rs:178, agents/facilities/remote_sale/opening.rs:525 |
| `Services.map` | Build or load | No weekly read, used at road restoration | derived | builder.rs:178, agents/start/history.rs:105-129 |
| `Services.extras` | Module registration and lazy insertion | begin_turn contract switch | derived | context.rs:17-45, pipeline.rs:202 |
| `ContractsRemoved` | Builder override | begin_turn contract switch | derived | builder.rs:196-198, pipeline.rs:202 |
| `OpeningAssigned` | New game before prehistory | No turn reader, only assignment guard | unread | builder.rs:164, agents/seeding/opening.rs:27-101 |
| `CurrencyModelService.0` | Build or load | Finance currency | derived | economy/mod.rs:100, economy/currency_system.rs:71 |
| `LodPolicyService.0` | Build or load | Lod evaluation | derived | agents/mod.rs:219, agents/lod_system.rs:71-77 |
| `LodState.detail` | Lod and load | Quarter opening freight quote | rebuilt | agents/lod_system.rs:33-40,96-103, agents/intermediation/carriage/quote.rs:61 |
| `MarketFlows.category_count` | Build or load | Environment fold or earlier quote | derived | economy/mod.rs:93, economy/modifier_fold.rs:41, agents/facilities/remote_sale/opening.rs:527 |
| `MarketFlows.multipliers` | Environment/LATE and load | begin_turn facility quotes | rebuilt | economy/modifier_fold.rs:40-71, agents/facilities/remote_sale/opening.rs:527 |
| `NodeTable.level` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.parent` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.continent` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.core` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.core_strength` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.child_start` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.child_count` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.children` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.tag_mask` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.level_start` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.level_count` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.absorbed` | Build or load | begin_turn node lookups, as needed | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.keys` | Build or load | Key or name lookup on demand | derived | world/nodes.rs:75-110,319 |
| `NodeTable.names` | Build or load | Key or name lookup on demand | derived | world/nodes.rs:75-110,319 |
| `NodeTable.index_by_key` | Build or load | Key or name lookup on demand | derived | world/nodes.rs:75-110,319 |
| `RouteTable.from` | Map and saved road history | Opening routes and freight quotes | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.to` | Map and saved road history | Opening routes and freight quotes | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.travel_turns` | Map and saved road history | Opening routes and freight quotes | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.cost_per_unit` | Map and saved road history | Opening routes and freight quotes | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.base_fee` | Map and saved road history | Opening routes and freight quotes | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.terrain` | Map and saved road history | Opening routes and freight quotes | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.out_start` | Map and saved road history | Opening routes and freight quotes | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.out_count` | Map and saved road history | Opening routes and freight quotes | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.route_index` | Map and saved road history | Opening routes and freight quotes | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RoadDistances.start` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.entries` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.entries[].0` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.entries[].1` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.by_node` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.by_node[].0` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.by_node[].1` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.by_node[].2` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.costs` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.max_turns` | Map and saved road history | Opening reachability queries | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `NodeSpecialties.start` | Build or load | Opening route tolls | derived | world/extras.rs:40-67, agents/intermediation/carriage/quote.rs:622 |
| `NodeSpecialties.count` | Build or load | Opening route tolls | derived | world/extras.rs:40-67, agents/intermediation/carriage/quote.rs:622 |
| `NodeSpecialties.base_good` | Build or load | Opening route tolls | derived | world/extras.rs:40-67, agents/intermediation/carriage/quote.rs:622 |
| `NodeTolls.tariff` | Finance policy change and load | Opening route tolls | rebuilt | agents/policy_system.rs:75-84,106-107,492-494, agents/intermediation/carriage/quote.rs:621 |
| `NodeTolls.specialty_surcharge` | Finance policy change and load | Opening route tolls | rebuilt | agents/policy_system.rs:75-84,106-107,492-494, agents/intermediation/carriage/quote.rs:621 |
| `NodeTolls.base_tariff` | Build or load | Finance rescaling or load | derived | world/extras.rs:86-145 |
| `NodeTolls.base_surcharge` | Build or load | Finance rescaling or load | derived | world/extras.rs:86-145 |
| `NodeBanks.international_bank` | Build or load | Bank lookup on demand | derived | world/extras.rs:159-185,225-230, world/mod.rs:583 |
| `RouteHazards.base_danger` | Build or load | Opening freight risk | derived | world/extras.rs:243, agents/intermediation/carriage/quote.rs:700, commands/travel.rs:121 |
| `NodePorts.is_port` | Build or load | Port command or Finance projects | derived | world/extras.rs:283-307, commands/support.rs:145, agents/state_projects.rs:79 |
| `MoneyTotals.nation_cash` | Finance quarter close | record immediately after recompute | rebuilt | agents/finance_system.rs:152-161 |
| `MoneyTotals.nation_reserve` | Finance quarter close | record immediately after recompute | rebuilt | agents/finance_system.rs:152-161 |
| `MoneyTotals.nation_deposits` | Finance quarter close | record immediately after recompute | rebuilt | agents/finance_system.rs:152-161 |
| `MoneyTotals.continent_total` | Finance quarter close | record immediately after recompute | rebuilt | agents/finance_system.rs:152-161 |
| `MoneyTotals.continent_loose` | Finance quarter close | record immediately after recompute | rebuilt | agents/finance_system.rs:152-161 |
| `BondOffers.turn` | Finance invalidation or first request | offers_of checks turn; a command preview restores the whole cache afterwards (simulation.rs `preview`, preview.rs `preview_queued`) | rebuilt | agents/credit_system.rs:97,122, agents/bond_desk.rs:19-28 |
| `BondOffers.houses` | First request, then allocations | Bond allocation after offers_of | rebuilt | agents/bond_desk.rs:28-75,140-166,258-274,312-360 |
| `BondOffers.groups` | First request, then allocations | Bond allocation after offers_of | rebuilt | agents/bond_desk.rs:28-75,140-166,258-274,312-360 |
| `BondOffers.nations` | First request, then allocations | Bond allocation after offers_of | rebuilt | agents/bond_desk.rs:28-75,140-166,258-274,312-360 |
| `CreditStats.bills_sold` | Build or load | Counter or preview copy only | unread | agents/mod.rs:173, preview.rs:133 |
| `CreditStats.bills_sold_face` | Build or load | Counter or preview copy only | unread | agents/mod.rs:173, preview.rs:133 |
| `CreditStats.shares_listed` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit_system.rs:386, preview.rs:133 |
| `CreditStats.bills_issued` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit/secured.rs:272, preview.rs:133 |
| `CreditStats.bills_discounted` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit/secured.rs:273, preview.rs:133 |
| `CreditStats.bills_paid` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit/secured.rs:308, preview.rs:133 |
| `CreditStats.bills_lost` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit/secured.rs:532, preview.rs:133 |
| `CreditStats.state_raised` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit_system.rs:436, preview.rs:133 |
| `CreditStats.company_raised` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit_system.rs:357, agents/investment.rs:171, preview.rs:133 |
| `CreditStats.groups_topped_up` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit_system.rs:329, preview.rs:133 |
| `CreditStats.bonds_paid` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit_system.rs:197, preview.rs:133 |
| `CreditStats.bonds_lost` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit_system.rs:227, preview.rs:133 |
| `CreditStats.defaults` | Credit accounting or Finance | Counter or preview copy only | unread | agents/credit_system.rs:238, preview.rs:133 |
| `MerchantTripStats.trips` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.guarded` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.insured` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.encounters` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.loss_sales` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.loss_amount` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.carried_on` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.forced_sales` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.sold` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_goods` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_fees` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_tolls` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_guards` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_cover` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_upkeep` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_stolen` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.cover_refunds` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_discount` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_hedge` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.hedge_paid` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.forced_trips` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.lost_with_groups` | Agents accounting | Opening rollback copy or counter only | unread | agents/merchants/bankrupt.rs:98, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_wages` | Finance accounting | Opening rollback copy or counter only | unread | agents/labor_market.rs:59,136, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_tax` | Finance accounting | Opening rollback copy or counter only | unread | agents/income_tax.rs:167,225, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_fees_to_associations` | Finance accounting | Opening rollback copy or counter only | unread | agents/merchant_membership.rs:82, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_loans` | Finance accounting | Opening rollback copy or counter only | unread | agents/bank_system.rs:137, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_vehicles` | Finance accounting | Opening rollback copy or counter only | unread | agents/order_system.rs:98, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `ScenarioRules` | Scenario setup after prehistory | Opening freight risk or scenario checks | carry | builder.rs:181-184,255-257, agents/intermediation/carriage/quote.rs:705, scenario/rules.rs:273 |
| `ScenarioRules.active` | Scenario setup after prehistory | Opening freight risk or scenario checks | carry | builder.rs:181-184,255-257, agents/intermediation/carriage/quote.rs:705, scenario/rules.rs:273 |
| `ScenarioRules.encounters_off` | Scenario setup after prehistory | Opening freight risk or scenario checks | carry | builder.rs:181-184,255-257, agents/intermediation/carriage/quote.rs:705, scenario/rules.rs:273 |
| `ScenarioRules.random_events_off` | Scenario setup after prehistory | Environment events | carry | scenario/rules.rs:53-61, economy/world_events.rs:42 |
| `ScenarioRules.licences_anywhere` | Scenario setup after prehistory | Licence command | carry | scenario/rules.rs:53-61, commands/licenses.rs:121 |
| `ScenarioRules.pending_raids` | Setup or scripted raid | Travel command | carry | scenario/rules.rs:58, scenario/script.rs:482-483, commands/travel.rs:556-557 |
| `ScenarioRules.pending_raids[].0` | Setup or scripted raid | Travel command | carry | scenario/rules.rs:58, scenario/script.rs:482-483, commands/travel.rs:556-557 |
| `ScenarioRules.pending_raids[].1` | Setup or scripted raid | Travel command | carry | scenario/rules.rs:58, scenario/script.rs:482-483, commands/travel.rs:556-557 |
| `ScenarioRules.opening` | Arrival or opening transaction | Opening bid or purchase | carry | builder.rs:281, scenario/rules.rs:156,235-258 |
| `ScenarioRules.opening.Bought.good` | Arrival or opening transaction | Opening bid or purchase | carry | builder.rs:281, scenario/rules.rs:156,235-258 |
| `ScenarioRules.opening.Bought.price` | Arrival or opening transaction | Opening bid or purchase | carry | builder.rs:281, scenario/rules.rs:156,235-258 |
| `ScenarioRules.opening.Bought.quantity` | Arrival or opening transaction | Opening bid or purchase | carry | builder.rs:281, scenario/rules.rs:156,235-258 |
| `ScenarioRules.stored_delivery` | Setup or opening delivery | Receipt guard or preview copy | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `ScenarioRules.stored_delivery.market` | Setup or opening delivery | Receipt guard or preview copy | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `ScenarioRules.stored_delivery.buyer` | Setup or opening delivery | Receipt guard or preview copy | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `ScenarioRules.stored_delivery.good` | Setup or opening delivery | Receipt guard or preview copy | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `ScenarioRules.stored_delivery.units` | Setup or opening delivery | Receipt guard or preview copy | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `OpeningRequests.hires` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].employer` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].row` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].departure` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].available_again` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].trip_cost` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.shipper` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.source_holder` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.origin` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.destination` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.intake` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.intake.FacilityInput` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.intake.FacilityWarehouse` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.good` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.units` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.unit_value` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.latest_deadline` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.shipper` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.source_holder` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.origin` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.destination` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.intake` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.intake.FacilityInput` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.intake.FacilityWarehouse` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.good` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.units` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.unit_value` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.latest_deadline` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.mode` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.issued` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.currency` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.deadline` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.shipper` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.carrier` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.row` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.source_holder` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.destination` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.intake` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.intake.FacilityInput` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.intake.FacilityWarehouse` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.good` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.units` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.unit_price` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.freight` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.allowance_permille` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.replacement_weeks` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.weekly_penalty_permille` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.agency_penalty_permille` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.deadline_margin` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.agency_weeks` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.releases` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:155, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].turn` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].row` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].formation` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].formation.SelfBuyout.working_cash` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.trips` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.trips[].row` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.trips[].travel_weeks` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.trips[].route_cost` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.rate_permille` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.loss_risk` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.revenue` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.purchase_cost` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.operating_costs` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.purchase_borrowing` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.incremental_interest` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.rate_permille` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.loss_risk` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.revenue` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.purchase_cost` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.operating_costs` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.purchase_borrowing` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.incremental_interest` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.company_exits` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:85, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.company_exits[].turn` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:85, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.company_exits[].row` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:85, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.company_exits[].receiver` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/succession.rs:85, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.used_loads` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.used_loads[].0` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.used_loads[].1` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.shipper_cash` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.purchases` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.sales` | Queue before opening or local plan | open_quarter takes or defaults | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.outcome` | Quarter opening | opening_employment diagnostics only | unread | agents/intermediation/hiring/lifecycle.rs:160-163,263-267 |
| `OpeningRequests.outcome.forced_releases` | Quarter opening | opening_employment diagnostics only | unread | agents/intermediation/hiring/lifecycle.rs:160-163,263-267 |
| `OpeningRequests.outcome.insolvent_pending` | Quarter opening | opening_employment diagnostics only | unread | agents/intermediation/hiring/lifecycle.rs:160-163,263-267 |
| `OpeningRequests` | Lazy before or during opening | requests or open_quarter defaults | derived | agents/intermediation/hiring/lifecycle.rs:117-120,207-210,260-263 |

## System fields

Paths start at fes-sim/src. At pipeline.rs:134-141,203 begin_turn receives only the context. The two source columns give writer and first reader evidence for the next eligible execution.

Fieldless implementations are listed below. BankSystem (agents/bank_system.rs:100), CommandSystem (commands/mod.rs:120), CurrencySystem (economy/currency_system.rs:51), FacilityRemoteSale (agents/facilities/remote_sale.rs:31), FinanceSystem (agents/finance_system.rs:132), GroupSystem (agents/groups.rs:325), GuidanceSystem (agents/guidance.rs:69), HomeSurplusSystem (agents/purses_systems.rs:258), HouseholdGrowthSystem (agents/household_growth.rs:24), HouseholdSpendingSystem (agents/purses_systems.rs:29), IncomeTaxSystem (agents/income_tax.rs:128), LicenseSystem (agents/licenses.rs:60), LodSystem (agents/lod_system.rs:83), ModifierFoldSystem (economy/modifier_fold.rs:52), NobleSystem (agents/nobles.rs:269), OrderSystem (agents/order_system.rs:48), PolicySystem (agents/policy_system.rs:88), ProductionSystem (agents/production/mod.rs:279), RoadSystem (agents/roads.rs:39), ShortSystem (agents/shorts.rs:184), StateSpendingSystem (agents/state_spending.rs:17), TravelSystem (agents/travel.rs:19), VentureSystem (agents/ventures.rs:53), WorldEventSystem (economy/world_events.rs:24)

In Finance, contracts, investment, generation, membership, vehicles, migration, state projects and subsidies refresh at year opening. Forecast runs at quarter opening, idle and people at quarter close. CompanyRooms zeroes spare slots at agents/bond_desk.rs:407-432. Old fed_cells only clears is_fed. Defense purchases and wage entries drain before return.

Merchant statics depend on endpoints and definitions (agents/merchants/statics.rs:106-138). Only carriers and trading companies relocate, leaving guild and wholesaler nodes stable (agents/intermediation/relocation.rs:114, agents/groups.rs:226). A stocked_count is valid only after stocked_start is set. Each active origin overwrites its route_budget. The command reading room uses its own schedule (commands/trade/resale.rs:141).

| Value | Phase | Writer evidence | First reader evidence | Verdict |
|---|---|---|---|---|
| AssetMarketSystem.value | Finance | agents/asset_markets.rs:312-350 | agents/asset_markets.rs:255 | rebuilt |
| AssetMarketSystem.lender | Finance | agents/asset_markets.rs:312-350 | agents/asset_markets.rs:255 | rebuilt |
| AssetMarketSystem.idle | Finance | agents/asset_markets.rs:640-656 | agents/asset_markets.rs:580 | rebuilt |
| ContractSystem.refused | Finance | agents/contract_system.rs:165,372,491 | agents/contract_system.rs:513 | rebuilt |
| CreditSystem.state_behind | Finance | agents/credit_system.rs:164-165,221 | agents/credit_system.rs:416 | rebuilt |
| CreditSystem.rooms | Finance | agents/credit_system.rs:312,371 | agents/credit_system.rs:361 | rebuilt |
| CreditSystem.rooms.value | Finance | agents/credit_system.rs:312,371 | agents/credit_system.rs:361 | rebuilt |
| CreditSystem.rooms.debt | Finance | agents/credit_system.rs:312,371 | agents/credit_system.rs:361 | rebuilt |
| DefenseSystem.spend | Finance | agents/defense.rs:75 | agents/defense.rs:52,148 | rebuilt |
| DefenseSystem.paid | Finance | agents/defense.rs:143,180 | agents/defense.rs:217,83 | rebuilt |
| DefenseSystem.value | Finance | agents/defense.rs:142,152 | agents/defense.rs:164 | rebuilt |
| DefenseSystem.carry | Finance | agents/defense.rs:144,211-213 | agents/defense.rs:212 | rebuilt |
| DefenseSystem.nation_routes | Finance | agents/defense.rs:123-135 | agents/defense.rs:67 | derived |
| DefenseSystem.purchases | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].0 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.seller | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.buyer | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.good | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.qty | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.value | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.turn | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.sequence | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.owner | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.units | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.intake_price | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.book | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.group | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.group.0 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.group.1 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.tax | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.tax.group | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.tax.raw | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis_currency | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.agency | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.agency.contract | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.agency.custodian | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DemandForecastSystem.makers | Finance | agents/demand_forecast.rs:301,352 | agents/demand_forecast.rs:314,139 | rebuilt |
| DemandForecastSystem.makers[].cell | Finance | agents/demand_forecast.rs:301,352 | agents/demand_forecast.rs:314,139 | rebuilt |
| DemandForecastSystem.makers[].recipe | Finance | agents/demand_forecast.rs:352-358 | agents/demand_forecast.rs:314-316 | rebuilt |
| DemandForecastSystem.makers[].first_line | Finance | agents/demand_forecast.rs:352-358 | agents/demand_forecast.rs:314-316 | rebuilt |
| DemandForecastSystem.makers[].runs | Finance | agents/demand_forecast.rs:352-363 | agents/demand_forecast.rs:318 | rebuilt |
| DemandForecastSystem.makers[].plan | Finance | agents/demand_forecast.rs:415 | agents/demand_forecast.rs:139 | rebuilt |
| DemandForecastSystem.lines | Finance | agents/demand_forecast.rs:302,368,379 | agents/demand_forecast.rs:383,316 | rebuilt |
| DemandForecastSystem.fed_cells | Finance | agents/demand_forecast.rs:306,388 | agents/demand_forecast.rs:303,394 | rebuilt |
| DemandForecastSystem.cell_purse | Finance | agents/demand_forecast.rs:226-231 | agents/demand_forecast.rs:223,472 | derived |
| DemandForecastSystem.makers_at | Finance | agents/demand_forecast.rs:307,351 | agents/demand_forecast.rs:348 | rebuilt |
| DemandForecastSystem.is_fed | Finance | agents/demand_forecast.rs:235,304,387 | agents/demand_forecast.rs:384 | rebuilt |
| DemandForecastSystem.households | Finance | agents/demand_forecast.rs:270 | agents/demand_forecast.rs:461 | rebuilt |
| DemandForecastSystem.ordered | Finance | agents/demand_forecast.rs:256,288 | agents/demand_forecast.rs:468 | rebuilt |
| DemandForecastSystem.industry | Finance | agents/demand_forecast.rs:120,420 | agents/demand_forecast.rs:439 | rebuilt |
| DemandForecastSystem.next_industry | Finance | agents/demand_forecast.rs:437,395,497 | agents/demand_forecast.rs:448 | rebuilt |
| DemandForecastSystem.capacity | Finance | agents/demand_forecast.rs:308,318 | agents/demand_forecast.rs:477 | rebuilt |
| DemandForecastSystem.need | Finance | agents/demand_forecast.rs:275,475 | agents/demand_forecast.rs:279,484 | rebuilt |
| DemandForecastSystem.unmet | Finance | agents/demand_forecast.rs:434,477 | agents/demand_forecast.rs:223,486 | rebuilt |
| DemandForecastSystem.spare | Finance | agents/demand_forecast.rs:435,478 | agents/demand_forecast.rs:487 | rebuilt |
| DemandForecastSystem.surplus | Finance | agents/demand_forecast.rs:436,476 | agents/demand_forecast.rs:486 | rebuilt |
| InvestmentSystem.facilities_at | Finance | agents/investment.rs:216-222,523 | agents/investment.rs:339 | rebuilt |
| InvestmentSystem.groups_at | Finance | agents/investment.rs:217-219,232 | agents/investment.rs:530 | rebuilt |
| InvestmentSystem.groups_listed | Finance | agents/investment.rs:224,233 | agents/investment.rs:230 | rebuilt |
| InvestmentSystem.rooms | Finance | agents/investment.rs:226,305,330 | agents/investment.rs:276 | rebuilt |
| InvestmentSystem.rooms.value | Finance | agents/investment.rs:226,305,330 | agents/investment.rs:276 | rebuilt |
| InvestmentSystem.rooms.debt | Finance | agents/investment.rs:226,305,330 | agents/investment.rs:276 | rebuilt |
| LaborMarketSystem.wages | Finance | agents/labor_market.rs:129,194,206 | agents/labor_market.rs:140-145 | empty |
| LaborMarketSystem.wages[][].0 | Finance | agents/labor_market.rs:129,194,206 | agents/labor_market.rs:140-145 | empty |
| LaborMarketSystem.wages[][].1 | Finance | agents/labor_market.rs:129,194,206 | agents/labor_market.rs:140-145 | empty |
| LaborMarketSystem.people | Finance | agents/labor_market.rs:152-156 | agents/labor_market.rs:164 | rebuilt |
| MerchantGenerationSystem.capital | Finance | agents/merchant_generation.rs:102,118 | agents/merchant_generation.rs:161 | rebuilt |
| MerchantGenerationSystem.count | Finance | agents/merchant_generation.rs:103,119 | agents/merchant_generation.rs:159 | rebuilt |
| MerchantMembershipSystem.open_at | Finance | agents/merchant_membership.rs:124-131 | agents/merchant_membership.rs:113 | rebuilt |
| MerchantVehicleSystem.ordering | Finance | agents/merchant_vehicles.rs:67-71 | agents/merchant_vehicles.rs:129 | rebuilt |
| MigrationSystem.jobs | Finance | agents/migration_system.rs:69-74 | agents/migration_system.rs:85,190 | rebuilt |
| StateProjectSystem.count | Finance | agents/state_projects.rs:219-224 | agents/state_projects.rs:355 | rebuilt |
| StrategicSubsidySystem.levels | Finance | agents/strategic_subsidy.rs:95-107 | agents/strategic_subsidy.rs:82 | rebuilt |
| SubsidySystem.count | Finance | agents/subsidies.rs:286-291,282 | agents/subsidies.rs:328 | rebuilt |
| PricingSystem.curve | Markets | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| PricingSystem.curve.params | Markets | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| PricingSystem.curve.ratio | Markets | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| PricingSystem.curve.valid | Markets | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| PricingSystem.curve.factor | Markets | economy/pricing/demand.rs:104,114 | economy/pricing/demand.rs:116 | derived |
| RequestSystem.curve | Production | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| RequestSystem.curve.params | Production | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| RequestSystem.curve.ratio | Production | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| RequestSystem.curve.valid | Production | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| RequestSystem.curve.factor | Production | economy/pricing/demand.rs:104,114 | economy/pricing/demand.rs:116 | derived |
| MerchantSystem.curve | Agents | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| MerchantSystem.curve.params | Agents | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| MerchantSystem.curve.ratio | Agents | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| MerchantSystem.curve.valid | Agents | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| MerchantSystem.curve.factor | Agents | economy/pricing/demand.rs:104,114 | economy/pricing/demand.rs:116 | derived |
| MerchantSystem.idle | Agents | agents/module.rs:87 | agents/merchants/system.rs:86 | derived |
| MerchantSystem.statics | Agents | agents/merchants/system.rs:367 | agents/merchants/system.rs:366,406 | derived |
| MerchantSystem.statics.category_count | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.category_specialty | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.node_port | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.route_toward | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.license_row | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.levels | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.levels[].max_weight | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.levels[].max_size | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.levels[].upkeep | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_capacity | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_cost | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_unit | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_danger | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_premium | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.caches | Agents | agents/merchants/system.rs:375-376,393 | agents/merchants/system.rs:407 | rebuilt |
| MerchantSystem.caches.route_cost | Agents | agents/merchants/system.rs:449-457 | agents/merchants/system.rs:587-589 | rebuilt |
| MerchantSystem.caches.route_danger | Agents | agents/merchants/system.rs:449-457 | agents/merchants/system.rs:587-589 | rebuilt |
| MerchantSystem.caches.route_expected_loss | Agents | agents/merchants/system.rs:449-457 | agents/merchants/system.rs:587-589 | rebuilt |
| MerchantSystem.caches.coin_rate | Agents | agents/merchants/system.rs:467-475 | agents/merchants/system.rs:576,580 | rebuilt |
| MerchantSystem.caches.continent_index | Agents | agents/merchants/system.rs:467-475 | agents/merchants/system.rs:576,580 | rebuilt |
| MerchantSystem.caches.node_insurer | Agents | agents/merchants/system.rs:544-546 | agents/merchants/system.rs:579 | derived |
| MerchantSystem.caches.dealer | Agents | agents/merchants/system.rs:547-550 | agents/merchants/system.rs:490 | derived |
| MerchantSystem.caches.insurers_for_groups | Agents | agents/merchants/system.rs:553 | agents/merchants/system.rs:540 | derived |
| MerchantSystem.pool | Agents | agents/merchants/system.rs:95 | agents/merchants/system.rs:102 | rebuilt |
| MerchantSystem.pool.capacity | Agents | agents/merchants/aggregate.rs:52-60,114 | agents/merchants/aggregate.rs:120 | rebuilt |
| MerchantSystem.pool.carriers | Agents | agents/merchants/aggregate.rs:69-70,115 | agents/merchants/aggregate.rs:227 | rebuilt |
| MerchantSystem.pool.carriers[][].0 | Agents | agents/merchants/aggregate.rs:69-70,115 | agents/merchants/aggregate.rs:227 | rebuilt |
| MerchantSystem.pool.carriers[][].1 | Agents | agents/merchants/aggregate.rs:69-70,115 | agents/merchants/aggregate.rs:227 | rebuilt |
| MerchantSystem.pool.spend | Agents | agents/merchants/aggregate.rs:52-60,116-117,125-129 | agents/merchants/aggregate.rs:124-129 | rebuilt |
| MerchantSystem.pool.min_margin | Agents | agents/merchants/aggregate.rs:52-60,116-117,125-129 | agents/merchants/aggregate.rs:124-129 | rebuilt |
| MerchantSystem.pool.vehicles | Agents | agents/merchants/aggregate.rs:52-60,104,113 | agents/merchants/aggregate.rs:105,125 | rebuilt |
| MerchantSystem.pool.groups | Agents | agents/merchants/aggregate.rs:52-60,104,113 | agents/merchants/aggregate.rs:105,125 | rebuilt |
| MerchantSystem.pool.vehicle_cost | Agents | agents/merchants/aggregate.rs:62-68,106-112,126-128 | agents/merchants/aggregate.rs:126-128 | rebuilt |
| MerchantSystem.pool.vehicle_unit | Agents | agents/merchants/aggregate.rs:62-68,106-112,126-128 | agents/merchants/aggregate.rs:126-128 | rebuilt |
| MerchantSystem.pool.vehicle_danger | Agents | agents/merchants/aggregate.rs:62-68,106-112,126-128 | agents/merchants/aggregate.rs:126-128 | rebuilt |
| MerchantSystem.pool.route_budget | Agents | agents/merchants/flow_job.rs:353,378 | agents/merchants/flow_job.rs:369 | rebuilt |
| MerchantSystem.scratch | Agents | agents/merchants/system.rs:377-394 | agents/merchants/system.rs:418 | rebuilt |
| MerchantSystem.scratch.first_row | Agents | agents/merchants/job.rs:308,318 | agents/merchants/job.rs:316 | rebuilt |
| MerchantSystem.scratch.next_row | Agents | agents/merchants/job.rs:309-316 | agents/merchants/job.rs:446 | rebuilt |
| MerchantSystem.scratch.rows | Agents | agents/merchants/job.rs:436-459 | agents/merchants/job.rs:453-455 | rebuilt |
| MerchantSystem.scratch.board | Agents | agents/merchants/job.rs:322,431 | agents/merchants/job.rs:423 | rebuilt |
| MerchantSystem.scratch.board[].slots | Agents | agents/merchants/job.rs:322,431 | agents/merchants/job.rs:423 | rebuilt |
| MerchantSystem.scratch.board[].next | Agents | agents/merchants/job.rs:322,431 | agents/merchants/job.rs:423 | rebuilt |
| MerchantSystem.scratch.stocked_start | Agents | agents/merchants/job.rs:302 | agents/merchants/job_search.rs:184 | rebuilt |
| MerchantSystem.scratch.stocked_count | Agents | agents/merchants/job_search.rs:194 | agents/merchants/job_search.rs:85 | rebuilt |
| MerchantSystem.scratch.stocked_cells | Agents | agents/merchants/job.rs:304 | agents/merchants/job_search.rs:187,86 | rebuilt |
| MerchantSystem.scratch.bid_best | Agents | agents/merchants/job_bids.rs:106,116 | agents/merchants/job_bids.rs:116 | rebuilt |
| MerchantSystem.scratch.bid_linked | Agents | agents/merchants/job_bids.rs:107,136-143 | agents/merchants/job_bids.rs:148 | rebuilt |
| MerchantSystem.scratch.bid_bound | Agents | agents/merchants/job_bids.rs:165,176 | agents/merchants/job_bids.rs:176,61 | rebuilt |
| MerchantSystem.scratch.bid_top_price | Agents | agents/merchants/job_bids.rs:108,117 | agents/merchants/job_bids.rs:117,93 | rebuilt |
| MerchantSystem.scratch.cell_bits | Agents | agents/merchants/job.rs:785,792 | agents/merchants/job.rs:797,772 | rebuilt |
| MerchantSystem.scratch.cells_before | Agents | agents/merchants/job.rs:796 | agents/merchants/job.rs:778 | rebuilt |
| MerchantSystem.scratch.household_need | Agents | agents/merchants/system.rs:392 | agents/merchants/job_bids.rs:114 | rebuilt |
| MerchantSystem.scratch.resale_room | Agents | agents/merchants/system.rs:483 | agents/merchants/job_sales.rs:240,287 | rebuilt |
| MerchantSystem.scratch.wholesale_bids | Agents | agents/merchants/system.rs:484-499 | agents/merchants/job_coins.rs:28-30 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].dealer | Agents | agents/merchants/system.rs:484-499 | agents/merchants/job_coins.rs:28-30 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].room | Agents | economy/markets.rs:273 | economy/markets.rs:207-208 | unread |
| MerchantSystem.scratch.wholesale_bids[].bands | Agents | economy/markets.rs:253-281 | economy/markets.rs:236-248 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].bands[].end | Agents | economy/markets.rs:253-281 | economy/markets.rs:236-248 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].bands[].price | Agents | economy/markets.rs:253-281 | economy/markets.rs:236-248 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].filled | Agents | economy/markets.rs:253-281 | economy/markets.rs:236-248 | rebuilt |
| MerchantSystem.scratch.hedge_room | Agents | agents/merchants/system.rs:525-532 | agents/merchants/job_sales.rs:107 | rebuilt |
| MerchantSystem.scratch.trip_stats | Agents | agents/merchants/system.rs:605 | agents/merchants/job.rs:390 | rebuilt |
| MerchantSystem.scratch.bankrupt | Agents | agents/merchants/system.rs:521,425 | agents/merchants/job.rs:697 | rebuilt |
| MerchantSystem.scratch.insolvent | Agents | agents/merchants/system.rs:383-390 | agents/merchants/job.rs:286 | rebuilt |
| MerchantSystem.scratch.relocating_rows | Agents | agents/merchants/system.rs:378-382 | agents/merchants/job.rs:364 | rebuilt |
| MerchantSystem.live_route_origins | Agents (testing) | agents/merchants/system.rs:104-106 | agents/merchants/system.rs:104,223 | derived |

| MerchantSystem.scratch.collected_at | Agents | agents/merchants/job.rs:435-441 | agents/merchants/system.rs:253-257 | rebuilt |

## Component fields

Checked 34 explicit implementations and 13 native_table! declarations in engine/fes-sim/src. The macro writes all columns (agents/columns.rs:136–139). Paths below are relative to src. For conditional reads the first applicable lookup depends on the turn and transaction. Build includes construction before loading. Cargo titles and replacement flags travel in the contract section. Order and pledge fills recover owner and price from the saved sequence, exclude agency custody and keep basis on the physical lot. Capitalization compares only marks valid for the completed turn. The unused tail of subsidy_left stays zero (agents/production/mod.rs:88–89).

| Value | Last writer / phase | First reader | Verdict | Evidence |
|---|---|---|---|---|
| `AssetMarkets.nation_count` | new (build) | main / read_range | derived | agents/securities.rs:176,207,288 |
| `AssetMarkets.node_count` | new (build) | main / read_range | derived | agents/securities.rs:176,207,288 |
| `AssetMarkets.burst_nation` | Finance LATE +9 (quarter close) | Finance LATE +10 (quarter close) | rebuilt | agents/asset_markets.rs:33,238,453,711; agents/finance_system.rs:26,152,247 |
| `DevelopmentState.subsidy_rate` | Production refresh_subsidy_rates / open_subsidies | Production run_production | rebuilt | agents/production/mod.rs:88,295,304; agents/production/job/output.rs:277,281 |
| `DevelopmentState.subsidy_left` | Production refresh_subsidy_rates / open_subsidies | Production run_production | rebuilt | agents/production/mod.rs:88,295,304; agents/production/job/output.rs:277,281 |
| `FinanceState.nation_count` | new (build) | FinanceRecord::new (load / Finance) | derived | agents/finance.rs:134,167; agents/finance_system.rs:189 |
| `FinanceState.continent_count` | new (build) | FinanceRecord::new (load / Finance) | derived | agents/finance.rs:134,167; agents/finance_system.rs:189 |
| `NobleState.city_holder` | new (build) | fief_purse / tax | derived | agents/nobles.rs:111,126,384,65 |
| `NobleState.lord` | new (build) | fief_purse / protection | derived | agents/nobles.rs:128,137,393,337 |
| `PlayerState.node_count` | new (build) | read (load only) | derived | agents/player.rs:25,96 |
| `PolicyState.nation_count` | new (build) | license lookup / carriage quote | derived | agents/policy.rs:40; agents/contract_system.rs:416,421; agents/intermediation/carriage/quote.rs:440 |
| `PolicyState.base_good_count` | new (build) | license lookup / carriage quote | derived | agents/policy.rs:40; agents/contract_system.rs:416,421; agents/intermediation/carriage/quote.rs:440 |
| `PolicyState.continent_count` | new (build) | PolicySystem | derived | agents/policy.rs:40; agents/policy_system.rs:345 |
| `PurseState.nation_count` | new (build) | count / bond desk | derived | agents/purses.rs:21,56; agents/bond_desk.rs:62 |
| `PurseState.continent_count` | new (build) | count / bond desk | derived | agents/purses.rs:21,56; agents/bond_desk.rs:62 |
| `PurseState.node_float` | new (build) | bond desk | derived | agents/purses.rs:31,41; agents/bond_desk.rs:66,72 |
| `PurseState.nation_nodes` | new (build) | bond desk | derived | agents/purses.rs:31,41; agents/bond_desk.rs:66,72 |
| `PurseState.continent_of_float` | new (build) | continent_of | derived | agents/purses.rs:24,61 |
| `PurseState.float` | new (build) / v3 zero | version / v2 if nonzero | derived | agents/purses.rs:47,70,78,87 |
| `RequestBoard.index.open` | update / push (load) | open lookup | derived | agents/requests/mod.rs:178,479; agents/requests/lookup.rs:44,99 |
| `RequestBoard.index.live` | update / push (load) | find | derived | agents/requests/mod.rs:178,479; agents/requests/lookup.rs:26,50 |
| `RequestBoard.index.posters` | update / push (load) | rows_of | derived | agents/requests/mod.rs:178,479; agents/requests/lookup.rs:30,38 |
| `HouseholdState.demand_scale` | new / absorb_classes (build) | necessity_weight / luxury_weight | derived | economy/households.rs:30,81,118,126 |
| `HouseholdCash.reach_in` | Markets LATE +1 reset | none (accumulator only) | unread | economy/pricing/reprice.rs:169; agents/purses_systems.rs:45 |
| `HouseholdCash.reach_out` | Markets LATE +1 reset | Markets reserve_for_consumption / settle_spending | rebuilt | agents/purses_systems.rs:46,67; economy/household_cash.rs:99 |
| `HouseholdCash.before_harvest` | Markets pricing | Markets HomeSurplusSystem | rebuilt | economy/pricing/mod.rs:76; agents/purses_systems.rs:298 |
| `MarketStore.market_cell_start` | layout (build) | begin_turn / market_for_cell / try_find_cell | derived | economy/layout.rs:54,55,163; economy/markets.rs:459,471; pipeline.rs:213 |
| `MarketStore.market_cell_count` | layout (build) | begin_turn / market_for_cell / try_find_cell | derived | economy/layout.rs:54,55,163; economy/markets.rs:459,471; pipeline.rs:213 |
| `MarketStore.cell_good` | layout (build) | begin_turn / market_for_cell / try_find_cell | derived | economy/layout.rs:54,55,163; economy/markets.rs:459,471; pipeline.rs:213 |
| `MarketStore.cell_specialty` | layout (build) | Markets consumption | derived | economy/layout.rs:164; economy/pricing/consumption.rs:97 |
| `MarketStore.good_base_price` | layout (build) | Production / Markets demand | derived | economy/layout.rs:141,143,148; agents/production/mod.rs:294; economy/pricing/consumption.rs:87,165,166 |
| `MarketStore.good_base_demand` | layout (build) | Production / Markets demand | derived | economy/layout.rs:141,143,148; agents/production/mod.rs:294; economy/pricing/consumption.rs:87,165,166 |
| `MarketStore.good_category` | layout (build) | Production / Markets demand | derived | economy/layout.rs:141,143,148; agents/production/mod.rs:294; economy/pricing/consumption.rs:87,165,166 |
| `MarketStore.good_weight` | layout (build) | cargo load_of | derived | economy/layout.rs:149,150; agents/contract_system/carriage_plan.rs:284 |
| `MarketStore.good_size` | layout (build) | cargo load_of | derived | economy/layout.rs:149,150; agents/contract_system/carriage_plan.rs:284 |
| `MarketStore.good_raw` | layout (build) | wholesale quote / Markets decay | derived | economy/layout.rs:151; economy/markets.rs:187; economy/pricing/reprice.rs:351 |
| `MarketStore.commission_permille` | layout (build) | commission check | derived | economy/layout.rs:49; economy/markets/commissions.rs:13,53 |
| `MarketStore.storage_permille_per_week` | layout (build) | storage_enabled | derived | economy/layout.rs:50; economy/markets/storage.rs:94 |
| `MarketStore.cleared_demand` | Markets reprice / finish_turn reset | Markets accumulation / price statistics | rebuilt | economy/pricing/reprice.rs:232,327; stats/prices.rs:139; stats/aggregate.rs:933 |
| `MarketStore.lots.cells[].units` | CellLots::read (load) | consign_room / physical_units | derived | economy/markets/lots.rs:649,784; economy/markets/lots/intake.rs:27 |
| `MarketStore.lots.foreign_sales` | refresh_sale_currencies (load / begin_turn) | units / seller filter | derived | simulation.rs:201; pipeline.rs:213,225; economy/markets/lots.rs:200,772,781 |
| `MarketStore.lots.pledges_by_cell` | insert_pledge (load) | cell_pledges | derived | economy/markets/lots/pledges.rs:142,150,204 |
| `MarketStore.lots.pending_intake.units` | Agents accept_supply_arrivals / release_intake_room | consign_room / consign_sequence_room | empty | agents/merchants/system.rs:183; agents/contract_system/accept.rs:117; economy/markets/lots/intake.rs:26,31,49,51 |
| `MarketStore.lots.pending_intake.sequences` | Agents accept_supply_arrivals / release_intake_room | consign_room / consign_sequence_room | empty | agents/merchants/system.rs:183; agents/contract_system/accept.rs:117; economy/markets/lots/intake.rs:26,31,49,51 |
| `ContractTable.company_tax.capitalized.turn` | mark_capitalized / accrue_week (finish_turn) | extend_at / cash_postings (current turn only) | rebuilt | agents/intermediation/tax/save.rs:34; agents/intermediation/tax_books/postings.rs:43,60,97,194 |
| `ContractTable.company_tax.capitalized.indices` | mark_capitalized / accrue_week (finish_turn) | extend_at / cash_postings (current turn only) | rebuilt | agents/intermediation/tax/save.rs:34; agents/intermediation/tax_books/postings.rs:43,60,97,194 |
| `CargoTable.basis[].title.0` | restore_titles (load) | title lookup | derived | world/mod.rs:86,111; agents/cargo.rs:113,506,526; agents/contracts.rs:138 |
| `CargoTable.basis[].title.1` | restore_titles (load) | title lookup | derived | world/mod.rs:86,111; agents/cargo.rs:113,506,526; agents/contracts.rs:138 |
| `CargoTable.basis[].replacement` | restore_titles (load) | title lookup | derived | world/mod.rs:86,111; agents/cargo.rs:113,506,526; agents/contracts.rs:138 |
| `ContractTable.loaded_titles[].holder` | restore_titles + clear (load) | none after load | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].good` | restore_titles + clear (load) | none after load | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].ordinal` | restore_titles + clear (load) | none after load | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].units` | restore_titles + clear (load) | none after load | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].owner` | restore_titles + clear (load) | none after load | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].contract_id` | restore_titles + clear (load) | none after load | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].replacement` | restore_titles + clear (load) | none after load | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `HouseholdCash.consumption_sales` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].buyer` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].seller` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].market` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].good` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].quantity` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].value` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].exchange.0` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].exchange.1` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.book` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.group.0` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.group.1` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.tax.group` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.tax.raw` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis_currency` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].agency` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].agency.contract` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].agency.custodian` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.spoilage` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].market` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].cell` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].remaining_consigned` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].sequence` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].owner` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].units` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].intake_price` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.book` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.group.0` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.group.1` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.tax.group` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.tax.raw` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis_currency` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].agency` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].agency.contract` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].agency.custodian` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `MarketStore.lots.pledges[].fills` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].owner` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].intake_price` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.book` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.group.0` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.group.1` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.tax.group` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.tax.raw` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis_currency` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].agency` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].agency.contract` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].agency.custodian` | read_pledged_units (load) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.reservations[].fills` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].owner` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].intake_price` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.book` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.group.0` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.group.1` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.tax.group` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.tax.raw` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis_currency` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].agency` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].agency.contract` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].agency.custodian` | read_order_fills (load) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
