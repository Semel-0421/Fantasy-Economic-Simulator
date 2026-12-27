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
