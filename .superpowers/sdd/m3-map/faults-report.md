# M3: three faults repaired, tests that pin records removed (2026-12-25)

Branch `claude/relaxed-rubin-2zlkts`, base `origin/claude/m3-map` at `77d2e76e`.

## A. Faults

### 1. A consolidation could leave a company with no share (`74714b72`)

- Red first: `the_desk_never_consolidates_a_company_to_no_shares` (`consolidate` returned true, false wanted) and `private_banks_ownership::a_consolidation_leaves_the_bank_a_share` (0 shares, 1 wanted).
- Change: `consolidation_plan` gives no plan when nothing would be left, so `consolidate` stops before a fund sells or a coin moves. `consolidate_shares` of the private banks had the same fault and has the same rule; `recapitalise` then issues at the price before consolidation.

### 2. Utilisation without capacity (`14661dde`)

- Red first: `a_facility_without_capacity_reads_no_utilisation` (1000, 0 wanted).
- Change: `utilisation_permille` divides by the capacity weeks and reads 0 without any. A week with a made unit and no capacity is no longer a run week; its units still count in `made_units`. The save check "made units need a run week" went with it, because that state is now legal.
- Readers: only tests read this figure of a facility. Closing, growth and the views do not read it, so nothing changes in play. The other "utilisation" in the code is that of carriage and merchant groups, a different figure, not touched.

### 3. A partner's share the exchange cannot change (`60e055ca`)

- Red first: `what_the_exchange_leaves_unpaid_stays_owed_to_its_partner` ((0, 65), (0, 37) wanted).
- Change: one field, `Stake.owed`, in the company's currency. The part of a profit share that could not be changed is added to it. `pay_out` pays capital debts, then what is owed, then new profit. A leaving partner's part includes it, and a move to another currency converts it.
- `BOOKS_VERSION` 14 to 15; contract sections of 11 to 14 are refused (pre-release rule).
- **For the lead:** the owed share is paid only out of `E - sum of stakes`, because spec 5.7 of `2026-12-23-merchant-exits-design.md` forbids a distribution that leaves E below the stakes. The spec was not edited; 5.7 needs a sentence on the owed share and its place in the order.

## B. Tests that pinned records (`2eb307fb`)

### Removed tests

| Test | Compared with |
|---|---|
| `fes-data` config: `effective_values_match_csharp`, `fields_match_csharp`, `hash_matches_csharp`, `missing_key_takes_default` | `data/config_*.json`, `data/hashes.json` |
| `fes-data` database: `definitions_match_csharp`, `hashes_match_csharp` | `data/definitions.json`, `data/hashes.json` |
| `fes-save` container: `start_save_roundtrips_byte_for_byte`, `world_hash_matches_turn_zero`, `section_hashes_match_turns_json`, `header_matches_data_hash` | recorded runs |
| `fes-golden` runner: `recorded_step_files_equal_the_committed_ones` | recorded step files |
| `build::build_matches_turn0_world_hash` | `turn0.json`, `start.save` |
| `full_run::turn0_matches_without_stepping` | `turn0.json` |
| `replay::step_files_parse`, `replay::replay_with_nothing_ported_reaches_every_recorded_hash` | recorded step files |
| `systems_finance_a::all_systems_match_on_every_sampled_turn` | recorded step files |
| `pipeline::csharp_system_list_sorts_to_fixture_order` | `build/systems.json` |
| `world_module`: `nodes_match_csharp`, `routes_match_csharp`, `roads_round_trips_start_save`, `roads_build_matches_start_save` | `build/nodes.json`, `start.save` |
| `world_state::clock_round_trips_start_save` | `start.save` |
| `start_spawn::sized_start_off_matches_today` | `turn0.json` |
| `save_load_run::save_load_mid_run_continues` (long; the other four tests of the file stay) | `turns.json`; the rule is held by `save_continuation` |
| `seasons_offer::kept_grain_stays_below_one_and_a_half_times_its_base_price` | a balancing mark |
| `start_demand::solver_places_today_scale_of_primaries` | 55 to 70 primaries per continent, the scale of the present map |

Clock and road sections are still read back and written in `build::load_then_save_is_identity`.

### Kept for their rule, record comparison taken out

- `fes-data` database `crlf_bom_data_directory_hashes_like_lf`: compares the two hashes with each other.
- `fes-save` container `rejects_damaged_input`: now also checks that a save reads back as written.
- `fes-golden` runner: `reports_all_sections_not_ported_and_succeeds`, `flags_a_wrong_section`, `builder_error_and_missing_key_fail`, `unknown_run_and_empty_fixtures_fail`, `record_then_check_round_trips` record into a temporary folder. `tests/timing.rs` only times.
- `build`: `load_then_save_is_identity`, `step_without_state_changing_systems_only_advances_the_clock`, `facilities_stand_on_the_map`; `agents_society::unsaved_state_is_allocated_and_not_a_section`: flat start, seed 1.
- `full_run::first_divergence_names_turn_and_section` and the six other `replay` tests: use a run or step made in the test.
- `prehistory::zero_weeks_matches_today`, now `zero_weeks_start_at_turn_zero`.
- `quarterly_facility_sales_registered`, now `the_quarterly_facility_sale_runs_in_finance`: the comparison with the system list is gone.
- `js_safe_integers::serialized_integers_stay_below_2_pow_53_over_thirty_years`: seed 1 and 1,560 weeks as constants.

Twelve of these had been left out of the default run and are back in it.

### Found on the way

`TURN0_KEYS` (the sections `fes-golden check` compares) lacked `agents.standing_crops`, `economy.fresh_groups` and `economy.week_demand`, and had two keys in the wrong order. Corrected; without this, the new records would not have checked those three sections.

### Removed files and entries

- `engine/fixtures/data/`, `build/`, `fullscale/`, `runs/`: nothing reads them. `runs/Default_Seed1_ThirtyYears/start.save` moved to `fes-sim/tests/data/before_aid_habits.save`, because `old_save` needs an old save. `primitives.json` and `README.md` stay (the README says the rest is to be recorded).
- `nextest.toml`: the known-red comment and all entries of these tests in `default`, `quick` and `long`. Only the ten-year coinage test, S2 `workshop_row` and `write_web_fixtures` stay out of the default run, for their length or because they write files.
- `.github/workflows/engine.yml`: the five `fes-golden check` steps.
- `Docs/superpowers/testing.md` and `.ko.md`: the section on stale fixtures now says when records return.
- `fes_sim::testing::assert_round_trip` and `assert_round_trip_with`: no user left.

**For the lead:** `AGENTS.md` line 28 and rule 13 of `Docs/superpowers/agent-rules.md` (and `.ko.md`) still order `fes-golden check` after each engine change. It cannot pass without records. These rule files were not in the order, so they were not edited.

### Kept in doubt

- `fes-core` `all_ops_match_csharp`, `hash_functions_match_csharp`, `random_draws_match_csharp`, `discriminants_match_csharp`: C# reference, but arithmetic, hashing and enum numbers, with no game data.
- `fes-data` `every_validation_error_uses_the_csharp_text`, `file_values_are_normalized_like_csharp`, `file_order_is_csharp_order`, `validation_messages_match_csharp`: rules in C# wording, no recorded file.
- `world_state::tier_schedule_matches_csharp`, `systems_production::aggregate_output_matches_the_csharp_expected_value_*`: expected values are worked out in the test.
- `living_start_*` (price gaps in 30% of the entries, year-one bankruptcies under 10%, tools at 80% of the need) and `economy_health` (ignored): marks from the designs, but they depend on balancing and on the map.
- `kept_tests::a_market_with_a_years_grain_sits_at_its_anchor` (890 to 1050 permille): a rule with a measured lower bound.
- `golden_path_*` of S1 to S3: play tests with profit targets, bound to the present map as well.
- `catalogue::*` counts (98 base goods and others) and `metals_veins::old_sites_are_unchanged`: hold the present data.

## C. Tests bound to places of the present map (not touched)

Found by searching the test code for node keys (`aur_*`, `bor_*`, `k0n0r0*`); a test counts when it or a helper in its file uses one.

- `fes-data/tests/catalogue.rs` (3 tests; "aur", "bor"): each_specialty_tag_on_its_villages, each_terrain_tag_on_both_continents, aether_vein_on_two_villages_per_continent
- `bank_commands.rs` (8 tests; aur_n1_r1_c1, aur_n1_r1_c1_v1, aur_n1_r1_c2): deposits_are_made_at_branches_into_custody, purchases_at_a_branch_can_be_paid_from_the_deposit, exchange_happens_at_the_international_bank_with_a_fee, a_loan_cannot_take_the_weeks_debt_service, loans_are_limited_by_collateral_and_the_reserve, a_facility_held_for_auction_cannot_go_bankrupt, bank_state_survives_save_and_load, preview_answers_like_the_commands_phase_without_applying
- `coinage_policy.rs` (2 tests; aur_n1_r1_c1): lobbying_for_minting_is_an_unknown_policy, other_policies_keep_their_numbers
- `common/credibility.rs` (no test; aur_n1_r1_c1, aur_n2, aur_n2_r1, aur_n2_r1_c1, aur_n2_r1_c1_v1): helper file, no test of its own
- `common/trade_market.rs` (no test; aur_n1_r1_c1): helper file, no test of its own
- `map_view_tags.rs` (1 test; aur_n1_r1_c1_v2): map_view_lists_node_tags
- `metals_veins.rs` (3 tests; "k0", "k1", "k2", "k3", "k4", aur_n1_r1_c1_v2 …): every_continent_has_two_sites_of_each_metal, free_map_has_the_approved_sites, old_sites_are_unchanged
- `money_commands.rs` (5 tests; aur_n1_r1_c1, aur_n1_r1_c1_v1, aur_n1_r1_c2): player_actions_conserve_money, player_resale_is_capped_by_the_local_wholesalers_cash, income_tax_does_not_count_the_owners_deposit, withdrawal_leaves_the_tax_on_the_years_profit, exchange_needs_coins_at_the_international_banks
- `player_commands.rs` (1 test; aur_n1_r1_c1, aur_n1_r1_c1_v1): travel_sets_the_player_off_charges_the_trip_and_arrives
- `player_commands_b.rs` (1 test; aur_n1_r1_c1, aur_n1_r1_c1_v1): player_builds_a_road_and_keeps_it_up
- `player_resale.rs` (3 tests; aur_n1_r1_c1, aur_n1_r1_c1_v1): voluntary_bids_require_funded_resale_demand_and_a_margin, village_shortfall_funds_only_units_it_can_buy_at_the_reachable_city, accepts_the_better_funded_foreign_bid_before_rounding_to_whole_coins
- `policy_commands.rs` (3 tests; aur_n1_r1_c1, bor_n1_r1_c1): lobbying_is_done_in_the_companys_name_inside_the_nation, heavy_lobbying_tips_the_review, license_prices_follow_the_nations_step
- `preview_equals_applied.rs` (9 tests; aur_n1_r1_c1, aur_n1_r1_c1_v1): trade_orders_on_the_same_stock, consign_and_withdraw_queued_goods_without_a_funded_bid, withdrawal_preview_and_apply_leave_pledged_units_in_the_market, travel_after_buying, bank_orders, bond_and_share_orders, licences_places_and_companies, a_preview_leaves_the_run_unchanged, custom_commands_restore_columns_not_written_by_player_commands
- `reject_reasons.rs` (1 test; aur_n1_r1_c1): sell_without_bidder_is_no_bidder
- `road_distance.rs` (2 tests; aur_n1_r1_c1, aur_n1_r1_c1_v1): village_is_one_week_from_its_city, within_lists_only_reachable_nodes_in_order
- `scenario_contract_text.rs` (5 tests; aur_n1_r1_c1_v1): contract_placeholders_fill_offer_view_and_delivery, unknown_malformed_and_out_of_context_placeholders_fail_validation, accepted_rewards_remain_payable_after_the_buyer_spends_its_free_cash, each_delivery_uses_its_own_contract_and_payment, early_fallback_uses_declared_contract_and_no_payment
- `scenario_money.rs` (8 tests; aur_n1_r1_c1_v1): company_news_hands_the_lost_cash_to_the_households, company_orders_take_only_what_the_households_have, the_start_coins_come_from_households_that_have_them, an_unfunded_reward_cannot_bind_the_buyer, an_unfunded_fief_cannot_promise_a_resale_or_charge_another_wallet, only_the_funded_initial_contract_fills_in_a_saturated_market, the_protected_price_covers_only_the_first_purchase, overseas_delivery_keeps_title_at_destination_and_pays_in_purchase_currency
- `scenario_play/drivers.rs` (no test; "k0", "k0n0", "k0n1", k0n0r0, k0n0r0c0, k0n0r0c1 …): helper file, no test of its own
- `scenario_s1.rs` (1 test; k0n0r0c1v2): golden_path_reaches_three_times_the_starting_coins
- `scenario_s2.rs` (3 tests; k0n0r1c3): workshop_row_is_the_toolsmith_in_its_town, golden_path_profits_from_the_orders_the_dividend_and_the_coupon, ignoring_everything_ends_with_an_honest_statement
- `scenario_s3.rs` (2 tests; "k0", aur_n1_r1_c1_v1): without_the_trade_licence_cargo_may_not_leave_the_nation, scenario_mode_refuses_immediate_trades
- `scenario_script.rs` (15 tests; aur_n1, aur_n1_r1_c1, aur_n1_r1_c1_v1, aur_n1_r1_c2): a_trigger_without_a_fallback_is_rejected, start_places_the_player_with_the_start_coins, week_and_player_at_triggers_and_their_fallbacks, holds_trigger_fires_when_bought_else_at_fallback, contract_delivery_pays_and_fires_contract_done_and_objectives, late_or_postgame_acceptance_cannot_lock_the_buyers_cash, an_accepted_contract_expires_after_its_deadline, a_scripted_raid_takes_cargo_unless_guards_ride_along, market_company_bond_and_licence_effects, the_scenario_ends_at_its_last_week, a_script_replays_the_same, the_readme_example_parses_and_builds, company_orders_and_a_coupon_move_money_without_making_any, scenario_unknown_key_names_it, a_company_is_named_by_what_it_is
- `systems_banks.rs` (6 tests; aur_n1_r1_c1, aur_n1_r1_c1_v1, bor_n1_r1_c2): reserves_keep_their_genesis_budget_share_and_take_no_coins_from_the_supply_counter, unpaid_loan_leads_to_seizure_and_auction_to_an_npc, seizure_takes_deposits_first_and_the_player_can_buy_back_at_auction, players_loan_is_not_covered_by_another_borrowers_auction, seizure_takes_a_deposit_from_custody_whatever_the_bank_lent, winning_bid_needs_the_coins_in_the_deposits
- `systems_finance_a.rs` (3 tests; aur_n1_r1_c1, aur_n1_r1_c2): defense_passes_what_it_buys_through_supply, nation_roads_are_kept_from_the_reserve_or_decay, nation_roads_are_not_kept_with_the_players_deposit
- `systems_finance_c.rs` (1 test; aur_n1_r1_c1): review_runs_yearly_and_sets_toll_rates_in_the_nation
- `systems_securities.rs` (3 tests; aur_n1_r1_c1): money_totals_count_cash_where_it_is_and_deposits_only_once, records_are_taken_each_quarter_and_statistics_published_each_year, a_bank_that_lent_most_charges_more_from_the_next_quarter
- `terrain.rs` (1 test; aur_n1_r1_c1_v1, bor_n1_r2_c2_v1): village_without_matching_terrain_gets_no_primary
- `trade_receipts.rs` (3 tests; aur_n1_r1_c1): sell_over_unequal_bids_has_one_fill_per_bid, exchange_leg_recorded, natural_older_cargo_sale_succeeds
- `web_fixtures.rs` (1 test; aur_n1_r1_c1, aur_n1_r1_c1_v1): write_web_fixtures
- `wholesaler_settlement.rs` (1 test; aur_n1_r1_c1): a_wholesaler_pays_with_its_own_cash_and_resells_at_a_positive_net_margin
- `src/agents/intermediation/carriage/quote_tests.rs` (4 tests; aur_n1_r1_c1, aur_n1_r1_c1_v1): general_merchant_does_not_quote_outside_carriage, detailed_carriage_selects_a_feasible_row_and_escrows_only_on_acceptance, aggregate_carriage_selects_a_feasible_row_and_escrows_only_on_acceptance, a_quote_counts_no_toll_for_a_trail_arrival
- `src/agents/intermediation/relocation/tests.rs` (7 tests; aur_n1_r2_c1, bor_n1_r1_c2): relocation_r83_waiting_freight_converts_with_manifest_after_reload, relocation_r83_stays_in_old_currency_on_shortfall_and_cancellation, relocation_destination_reserve_is_claimed_in_company_order, relocation_old_treasury_refund_closes_without_new_taxable_profit, relocation_r83_fee_uses_gross_capacity_and_debits_the_new_hq, a_relocating_company_keeps_its_figures, late_coins_of_a_move_that_waits_stay_on_its_list
- `src/agents/intermediation/relocation/tests/decision.rs` (6 tests; aur_n1_r2_c1_v1, bor_n1, bor_n1_r1_c2_v1, bor_n1_r2, bor_n1_r2_c1, bor_n2): starts_only_with_a_lower_rate_announced_by_the_decision, chooses_the_highest_positive_gain_then_the_lowest_destination_id, twice_the_reserve_target_is_inclusive_at_decision_and_review, each_encumbrance_keeps_its_row_home_in_the_old_currency, decision_to_completion_matches_after_an_en_route_reload
- `src/agents/seeding/opening/opportunities/tests.rs` (2 tests; aur_n1_r1_c1, aur_n1_r1_c1_v1): live_opportunity_changes_role_at_quarter_opening_after_reload, competing_surveys_reserve_one_load_in_serial_order
- `src/scenario/rules/tests.rs` (2 tests; aur_n1_r1_c1_v1): authored_buyer_hold_funds_purchase_and_returns_unused_coins, unspent_buyer_hold_returns_in_full_at_expiry
- `src/scenario/opening_tests.rs` (1 test; aur_n1_r1_c1_v1): both_parties_reserve_only_funded_units_and_recover_unused_cash
- `src/commands/trade/resale.rs` (4 tests; aur_n1_r1_c1): funded_dealer_lowers_its_bid_to_its_last_coin, rejected_wholesale_sale_leaves_title_and_postings_intact, detailed_merchant_sells_at_the_precomputed_cash_limited_bid, mode_two_forecast_and_dealer_quote_are_read_only

Reach these keys through the helpers in `tests/common` (`credibility.rs`, `trade_market.rs`): `coinage_ledger`, `credibility_*`, `deferred_settlement`, `fiscal_service`, `fiscal_state`, `metals_lots`, `metals_pieces`, `metals_purchases`, `money_long`, `private_banks_lending`, `private_banks_term`, `private_banks_wallet`, `purchase_cancel`, `receipt_tags`, `stock_market`, `systems_banks`, `systems_securities`, `trade_board`, `trade_receipts`. This is by file, not by test.

No key, but the shape of the present map: `fullscale_tags::*`, `terrain::every_facility_type_has_a_producer_per_continent`.

## D. Full default run

At `38e239be`: `Summary [1171.115s] 3077 tests run: 3076 passed (5 slow), 1 failed, 95 skipped`. No timeout.

The one failure was this branch's own: `stats::write_guard_tests::cash_fields_have_no_direct_runtime_writes` took `coins.reserve += owed_to_partners(..)` in `partnership/quarter.rs` for a write to a cash field. That line went with point 3 of the review follow-ups, and the test passes since. The suite therefore ran once more at `152a1a74` (code of `c9a5c1f5`): `Summary [3317.293s] 3087 tests run: 3081 passed (7 slow), 6 timed out, 95 skipped`. No test failed.

The six that timed out are all in `stock_market` and wait for one shared world: `stock_burst_stops_credit_in_every_nation_of_the_continent` builds it and was stopped at 600 s, so five others each began it anew and were stopped at 300 s. Builds of stage 5 ran on the same machine meanwhile. Run again alone at the same commit: `Summary [339.378s] 6 tests run: 6 passed (1 slow)`, the world in 332 s, the others in 1 to 2 s each. In the first run, also beside other builds, that test took 512 s: the limit of 600 s is close on a busy machine.

## E. Not checked

- The long profile, except `record_then_check_round_trips` (passed, 99 s). `serialized_integers_stay_below_2_pow_53_over_thirty_years` and the ignored timing study were changed and only compiled.
- The changed CI workflow has not been watched on GitHub; `cargo test --all-features` there also runs the tests nextest leaves out.
- `web/` tests were not run.
- The list in C comes from a text search; tests that pick a place by index or by counting are not in it.

## Review follow-ups

**Last repair commit: `152a1a741c80a8a4a63020705d2341c395fd459b`.** It stands directly on `38e239be`: nothing of stage 5 and no merge lies before it. fmt and clippy (`--workspace --all-targets --all-features -D warnings`) are clean; the partnership, share capital, save_load_run, replay, runner and guard tests pass (196).

1. `c60d1d79` **save_load_run.** The four tests that read no record are back; only `save_load_mid_run_continues` stays out. The table in B is corrected.
2. `11342477` **X without a payout.** One place now sets X: `Desk::payout` takes the lost capital directly before the payment and writes it only if the row's coins rose. `distribute` runs in it, so `pay_owed` and `pay_profit` are both covered; `pay_owed` also makes no call when nothing is due. The same fault stood in `pay_capital_debts` (a debt to a partner with 0 payable set X too), which the review did not name; it goes the same way now. Three tests, `*_marks_no_hole`, red before with X = 80 instead of 0.
3. `11342477` **Reserved twice.** Each row now reserves the larger of its lack to W after the payout and what it is owed (`Lack::reserve_after`). Test `an_owed_share_and_the_working_cash_it_fills_are_reserved_once`, exchange shut, three amounts of company coins; red when the two are added.
4. `c8c3be3d` **Refusal after a fund sale: confirmed.** A fund can be long and short in one company, and its sale can leave every holder below one new share. In the test the fund sold 5 of 11 shares and the consolidation was then refused. `consolidate` now refuses before any sale when the shares kept without the funds that must sell are 0. This is on the careful side: a consolidation is also refused when only such a fund would keep a share and its sale might have left it one. Not changed: a fund that cannot raise enough coins still ends in a refusal after its sale, as before this branch.
5. `f84c0874` **Unknown run.** One run is recorded first; "Nope" fails beside it, and the recorded name passes. The empty folder is its own half.
6. `152a1a74` **Structure of a recorded step.** `replay::a_recorded_step_holds_the_whole_turn`: opening first, clock last, one record for each registered system, nine dispatches, nothing else, and the clock's hash is the world hash at the next turn.
