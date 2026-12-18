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
| `BondOffers.turn` | Finance invalidation or first request | offers_of checks turn | rebuilt | agents/credit_system.rs:97,122, agents/bond_desk.rs:19-28 |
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
