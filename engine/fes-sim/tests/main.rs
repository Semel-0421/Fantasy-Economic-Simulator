//! All fes-sim integration tests in one binary: one link instead of one per file keeps the
//! build's memory low. Each former `tests/<name>.rs` is the module `<name>`, so its tests are
//! named `<name>::<test>`.
mod common;
#[cfg(feature = "scenario")]
mod scenario_play;

// Counts nothing until `preview_fullscale` switches it on.
#[cfg(feature = "scenario")]
#[global_allocator]
static ALLOCATOR: preview_fullscale::allocations::Counting =
    preview_fullscale::allocations::Counting;
#[cfg(feature = "scenario")]
mod preview_fullscale;

mod agents_society;
mod bank_commands;
mod bank_types;
mod build;
mod bulk_carriage;
mod carrier_record;
mod chronicle;
mod coin_conservation;
mod coinage_ledger;
mod coinage_mint;
mod coinage_policy;
mod coinage_split;
mod coinage_views;
mod consignment;
mod consignment_bills;
mod credibility_custody;
mod credibility_debasement;
mod credibility_emergency;
mod credibility_hoards;
mod credibility_long;
mod credibility_math;
mod credibility_news;
mod credibility_properties;
mod credibility_recoinage;
mod credibility_standard;
mod credibility_state;
mod credibility_views;
mod deferred_settlement;
mod discontent;
mod dispositions_types;
mod dispositions_world;
mod economy_health;
mod era_founding;
mod era_start;
mod era_start_vehicle;
mod eras_shut;
mod facility_closing;
mod first_right;
mod fiscal_math;
mod fiscal_service;
mod fiscal_state;
mod fiscal_views;
mod flow_capacity;
mod forecast_output_market;
mod fresh_first;
mod full_run;
mod fullscale_tags;
mod guild_dues;
mod guild_insurance;
mod guild_types;
mod history_events;
mod household_orders;
mod household_reach;
mod houses_consume;
mod immediate_trade;
mod input_grades;
mod input_reach;
mod input_store;
mod investing_types;
mod investment_cap;
mod journey;
mod js_safe_integers;
mod known_quotes;
mod lien_sales;
mod living_start;
mod lord_farm;
mod lord_relief;
mod lord_toll;
mod lord_works;
mod makers_answer;
mod map_view_tags;
mod mark_on_the_shelf;
mod market_reach;
mod merchant_exits;
mod merchant_facility_demand;
mod merchant_guild;
mod merchant_sales;
mod merchant_vaults;
mod merchant_wage_levy;
mod metals_lots;
mod metals_math;
mod metals_purchases;
mod metals_rights;
mod method_change;
mod method_review;
mod methods;
mod money_commands;
mod money_long;
mod name_demand;
mod old_save;
mod one_board;
mod opening_wholesaler;
mod order_settlement;
mod order_tax;
mod ordered_treasure;
mod output_market;
mod overdue_interest;
mod owned_lots;
mod pipeline;
mod player_commands;
mod player_commands_b;
mod player_resale;
mod policy_commands;
mod prehistory;
mod preview_equals_applied;
mod price_gap_band;
mod price_risk;
mod private_banks_events;
mod private_banks_founding;
mod private_banks_fund;
mod private_banks_guarantee;
mod private_banks_invest;
mod private_banks_lending;
mod private_banks_long;
mod private_banks_margin;
mod private_banks_ownership;
mod private_banks_postal;
mod private_banks_products;
mod private_banks_term;
mod private_banks_views;
mod private_banks_wallet;
mod probe;
mod protected_names;
mod purchase_cancel;
mod receipt_tags;
mod regional_guilds;
mod regional_world;
mod reject_reasons;
mod replay;
mod requests_aggregate;
mod requests_merchants;
mod requests_player;
mod requests_post;
mod requests_reward;
mod requests_town;
mod research_abroad;
mod research_choice;
mod research_houses;
mod research_rights;
mod research_state;
mod road_distance;
mod royal_vote;
mod rulers_answer;
mod save_continuation;
mod save_load_run;
mod scenario_contract_text;
mod scenario_core;
mod scenario_journey;
mod scenario_money;
mod scenario_restore;
mod scenario_s1;
mod scenario_s2;
mod scenario_s3;
mod scenario_script;
mod seasons_harvest;
mod seasons_offer;
mod seasons_start;
mod seasons_three_years;
mod serde_roundtrip;
mod settlement_view;
mod share_capital;
mod site_bill;
mod site_orders;
mod site_week;
mod splendour_figure;
mod splendour_hosts;
mod splendour_houses;
mod splendour_ladder;
mod spoilage;
mod start_demand;
mod start_money;
mod start_spawn;
mod state_loans;
mod stats_series;
mod stock_market;
mod supply_dispatch;
mod systems_banks;
mod systems_credit;
mod systems_environment;
mod systems_finance_a;
mod systems_finance_b;
mod systems_finance_c;
mod systems_late;
mod systems_merchants;
mod systems_pricing;
mod systems_production;
mod systems_purses;
mod systems_securities;
mod tax_books_sites;
mod tax_collection;
mod terrain;
mod tile_state;
mod tile_tolls;
mod tile_view;
mod tile_works;
mod trade_board;
mod trade_receipts;
mod trader_margin;
mod trails_back_way;
mod trails_consumers;
mod trails_routes;
mod trip_quote;
mod unpriced_inventory_finance;
mod usual_prices;
mod utilisation_wages;
mod venture_resale;
mod views_on_the_road;
mod views_web;
mod village_opinion;
mod wait_on_road;
mod walk;
mod walk_state;
mod web_fixtures;
mod wholesaler_settlement;
mod wholesaler_types;
mod world_module;
mod world_state;

/// A new `tests/*.rs` file must be listed above, or it would silently never run
/// (`autotests = false` in Cargo.toml).
#[test]
fn every_test_file_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let listed = include_str!("main.rs");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if path.extension().is_some_and(|e| e == "rs") && stem != "main" {
            assert!(
                listed.contains(&format!("\nmod {stem};")),
                "tests/{stem}.rs is not in tests/main.rs"
            );
        }
    }
}
mod metals_alchemy;
mod metals_flows;
mod metals_pieces;
mod metals_smith;
mod metals_treasure;
mod metals_veins;
mod metals_views;
