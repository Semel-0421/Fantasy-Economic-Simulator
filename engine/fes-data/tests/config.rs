use fes_core::testing::fixture_json;
use fes_core::testing::free_data_dir;
use fes_core::testing::fullscale_data_dir;
use fes_data::{CsvTable, DataError, SimulationConfig};
use serde_json::Value;
use std::collections::BTreeMap;

fn shipped_table() -> CsvTable {
    let path = free_data_dir().join("config.csv");
    let text = std::fs::read_to_string(path).expect("shipped config.csv");
    CsvTable::parse("config.csv", &text).expect("config.csv parses")
}

fn shipped_config() -> SimulationConfig {
    SimulationConfig::load(Some(&shipped_table())).expect("shipped config loads")
}

fn string_map(json: &Value) -> BTreeMap<String, String> {
    json.as_object()
        .expect("object")
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().expect("string value").to_string()))
        .collect()
}

fn assert_same_effective(actual: &SimulationConfig, expected: &Value) {
    let expected = string_map(expected);
    let actual = actual.effective_values();
    for (key, want) in &expected {
        assert_eq!(actual.get(key), Some(want), "effective value of '{key}'");
    }
    assert_eq!(actual, &expected, "key sets differ");
}

#[test]
fn effective_values_match_csharp() {
    let expected = fixture_json("data/config_effective.json");
    assert_same_effective(&shipped_config(), &expected);
}

#[cfg(feature = "parity")]
#[test]
fn fields_match_csharp() {
    let expected = fixture_json("data/config_fields.json");
    let actual = shipped_config().to_parity_json();
    let (actual, expected) = (actual.as_object().unwrap(), expected.as_object().unwrap());
    for (name, want) in expected {
        assert_eq!(actual.get(name), Some(want), "field {name}");
    }
    assert_eq!(actual.len(), expected.len(), "field sets differ");
}

#[test]
fn hash_matches_csharp() {
    let hashes = fixture_json("data/hashes.json");
    let want: u64 = hashes["config_hash"].as_str().unwrap().parse().unwrap();
    assert_eq!(shipped_config().compute_hash(), want);
}

#[test]
fn missing_key_takes_default() {
    let expected = fixture_json("data/config_defaults_effective.json");
    let config = SimulationConfig::load(None).unwrap();
    assert_same_effective(&config, &expected);
    assert_same_effective(&SimulationConfig::defaults(), &expected);
}

#[test]
fn unknown_key_is_an_error() {
    let table = CsvTable::parse("config.csv", "key,value\nno.such.key,1\n").unwrap();
    let err = SimulationConfig::load(Some(&table)).unwrap_err();
    assert_eq!(
        err,
        DataError::Format("config.csv: unknown key 'no.such.key'.".to_string())
    );
}

fn load_rows(rows: &str) -> Result<SimulationConfig, DataError> {
    let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
    SimulationConfig::load(Some(&table))
}

#[test]
fn coin_settings_the_ledger_cannot_hold_are_refused() {
    for (key, least, most) in [
        (
            "currency.standard_fineness_permille",
            1,
            i64::from(i32::MAX),
        ),
        ("currency.coin_supply", 0, 1 << 50),
        ("coinage.coins_per_solith", 1, (1 << 22) - 1),
        ("coinage.coins_per_argen", 1, (1 << 22) - 1),
    ] {
        for value in [least, most] {
            assert!(
                load_rows(&format!("{key},{value}\n")).is_ok(),
                "{key} {value}"
            );
        }
        for value in [least - 1, most + 1] {
            assert!(
                load_rows(&format!("{key},{value}\n")).is_err(),
                "{key} {value}"
            );
        }
    }
}

#[test]
fn relocation_settings_read_fixture_values() {
    let rows = concat!(
        "groups.relocation.fixed_cost,7\n",
        "groups.relocation.minimum_weeks,2\n",
        "groups.relocation.band_1_max_rows,2\n",
        "groups.relocation.band_2_max_rows,6\n",
        "groups.relocation.band_1_weekly_cap,100\n",
        "groups.relocation.band_2_weekly_cap,200\n",
        "groups.relocation.band_3_weekly_cap,400\n",
    );
    let config = load_rows(rows).unwrap();
    for row in rows.lines() {
        let (key, value) = row.split_once(',').unwrap();
        assert_eq!(config.effective_values()[key], value);
    }
    assert_eq!(config.relocation_fixed_cost, 7);
    assert_eq!(config.relocation_minimum_weeks, 2);
    assert_eq!(
        [0, 1, 2, 3, 6, 7].map(|rows| config.relocation_weekly_cap(rows)),
        [0, 100, 100, 200, 200, 400]
    );
    let disabled = load_rows("groups.relocation.band_1_weekly_cap,0\n").unwrap();
    assert_eq!(disabled.relocation_weekly_cap(1), 0);
    for row in [
        "groups.relocation.fixed_cost,-1\n",
        "groups.relocation.minimum_weeks,-1\n",
        "groups.relocation.band_1_max_rows,0\n",
        "groups.relocation.band_2_max_rows,1\n",
        "groups.relocation.band_3_weekly_cap,-1\n",
    ] {
        assert!(load_rows(row).is_err(), "{row}");
    }
}

#[test]
fn relocation_settings_match_r82_in_code_and_shipped_data() {
    let defaults = SimulationConfig::defaults();
    assert_eq!(defaults.relocation_fixed_cost, 5_000);
    assert_eq!(defaults.relocation_minimum_weeks, 4);
    assert_eq!(defaults.relocation_band_max_rows, [1, 4]);
    assert_eq!(
        [0, 1, 2, 4, 5].map(|rows| defaults.relocation_weekly_cap(rows)),
        [0, 150_000, 300_000, 300_000, 600_000]
    );
    assert_eq!(defaults.tax_state_allotment_permille, None);

    for dir in [free_data_dir(), fullscale_data_dir()] {
        let text = std::fs::read_to_string(dir.join("config.csv")).unwrap();
        let table = CsvTable::parse("config.csv", &text).unwrap();
        let config = SimulationConfig::load(Some(&table)).unwrap();
        let settings = defaults
            .effective_values()
            .iter()
            .filter(|(key, _)| key.starts_with("groups.relocation."));
        for (key, value) in settings {
            let row = format!("{key},{value}");
            assert!(text.lines().any(|line| line == row));
            assert_eq!(&config.effective_values()[key], value);
        }
        assert_eq!(config.tax_state_allotment_permille, None);
    }
}

#[test]
fn restated_default_hashes_like_the_default() {
    let defaults = SimulationConfig::load(None).unwrap();
    let restated = load_rows(concat!(
        "demand.max_cheap_permille,2000\nprice.min,100\n",
        "market.commission_permille,0\nmarket.storage_permille_per_week,0\n"
    ))
    .unwrap();
    assert_eq!(restated.compute_hash(), defaults.compute_hash());
}

#[test]
fn company_tax_policy_step_uses_whole_permille_and_defaults_to_zero() {
    let defaults = SimulationConfig::defaults();
    let zero = load_rows("policy.company_tax_step_permille,0\n").unwrap();
    let candidate = load_rows("policy.company_tax_step_permille,5\n").unwrap();
    assert_eq!(defaults.policy_company_tax_step_permille, 0);
    assert_eq!(shipped_config().policy_company_tax_step_permille, 0);
    assert_eq!(candidate.policy_company_tax_step_permille, 5);
    assert_eq!(zero.compute_hash(), defaults.compute_hash());
    assert_eq!(
        candidate.effective_values()["policy.company_tax_step_permille"],
        "5"
    );
    assert_ne!(candidate.compute_hash(), defaults.compute_hash());
    assert!(load_rows("policy.company_tax_step_permille,-1\n").is_err());
}

#[test]
fn state_tax_allotment_loads_only_when_supplied() {
    let key = "tax.state_allotment_permille";
    let absent = load_rows("").unwrap();
    assert_eq!(
        SimulationConfig::defaults().tax_state_allotment_permille,
        None
    );
    assert_eq!(absent.tax_state_allotment_permille, None);
    assert!(!absent.effective_values().contains_key(key));
    assert!(!shipped_config().effective_values().contains_key(key));
    for amount in [0, 200, 1000] {
        let config = load_rows(&format!("{key},{amount}\n")).unwrap();
        assert_eq!(config.tax_state_allotment_permille, Some(amount));
        assert_eq!(config.effective_values()[key], amount.to_string());
        assert_ne!(config.compute_hash(), absent.compute_hash());
    }
    for invalid in ["-1", "1001", "1.5"] {
        assert!(load_rows(&format!("{key},{invalid}\n")).is_err());
    }
}

#[test]
fn mint_and_mining_values_outside_their_range_are_refused() {
    for key in [
        "mint.preempt_permille",
        "mint.market_bid_permille",
        "mining.right_fee_permille",
        "mining.quota_step_permille",
        "mining.quota_low_permille",
        "mining.quota_min_permille",
    ] {
        for (value, ok) in [(-1, false), (0, true), (1000, true), (1001, false)] {
            let loaded = load_rows(&format!("{key},{value}\n"));
            assert_eq!(loaded.is_ok(), ok, "{key} = {value}");
        }
    }
    // A floor above the target keeps a mint from buying at all.
    for (row, ok) in [
        ("mint.wallet_floor_permille,-1", false),
        ("mint.wallet_floor_permille,0", true),
        ("mint.wallet_floor_permille,1000000000", true),
        ("mining.right_years,0", false),
        ("mining.right_years,1", true),
        ("mining.right_years,1000", true),
        ("mining.right_years,1001", false),
    ] {
        assert_eq!(load_rows(&format!("{row}\n")).is_ok(), ok, "{row}");
    }
}

#[test]
fn market_fees_load_whole_permille_in_range() {
    assert_eq!(SimulationConfig::defaults().market_commission_permille, 0);
    assert_eq!(
        SimulationConfig::defaults().market_storage_permille_per_week,
        0
    );
    let experimental =
        load_rows("market.commission_permille,40\nmarket.storage_permille_per_week,1\n").unwrap();
    assert_eq!(experimental.market_commission_permille, 40);
    assert_eq!(experimental.market_storage_permille_per_week, 1);
    assert_ne!(
        experimental.compute_hash(),
        SimulationConfig::defaults().compute_hash()
    );
    assert!(load_rows("market.commission_permille,-1\n").is_err());
    assert!(load_rows("market.commission_permille,1001\n").is_err());
    assert!(load_rows("market.storage_permille_per_week,-1\n").is_err());
    assert!(load_rows("market.storage_permille_per_week,1001\n").is_err());
}

#[test]
fn statistics_lag_keeps_default_saves_compatible() {
    let default = SimulationConfig::defaults();
    assert_eq!(default.statistics_publish_lag_weeks, 2);
    assert_eq!(
        load_rows("statistics.publish_lag_weeks,2\n")
            .unwrap()
            .compute_hash(),
        default.compute_hash()
    );
    let immediate = load_rows("statistics.publish_lag_weeks,0\n").unwrap();
    assert_eq!(immediate.statistics_publish_lag_weeks, 0);
    assert_ne!(immediate.compute_hash(), default.compute_hash());
    assert!(load_rows("statistics.publish_lag_weeks,-1\n").is_err());
}

/// One override per C# `FormatException`, with the exact message text from `SimulationConfigReader.cs`.
const FAILURES: &[(&str, &str)] = &[
    ("households.village.population,0", "households.village.population and income must be positive."),
    ("merchants.bankrupt_weeks,0", "merchants.bankrupt_weeks must be >= 1."),
    ("merchants.reserve_upkeep_weeks,-1", "merchants.reserve_upkeep_weeks must be >= 0."),
    ("merchants.class1.vehicle,3", "merchants.class1.vehicle must be 0, 1 or 2."),
    ("merchants.class2.vehicle,-1", "merchants.class2.vehicle must be 0, 1 or 2."),
    ("facility.shares,0", "facility.shares must be positive and facility.max_outside_permille in 0..1000."),
    ("facility.max_outside_permille,1000", "facility.shares must be positive and facility.max_outside_permille in 0..1000."),
    ("bank.private_start_capital_permille,1001", "bank.private_start_capital_permille must be in 0..=1000."),
    ("bank.term_weeks,0", "bank.term_weeks must be positive and rising."),
    ("bills.guarantee_fee_min_permille,60", "bills.guarantee_fee_min_permille must not be above bills.guarantee_fee_max_permille."),
    ("terrain.sea.extra_turns,-1", "terrain.sea.extra_turns must not be negative."),
    ("danger.value_scale,0", "danger.value_scale must be >= 1."),
    ("road.build_weeks,0", "road.build_weeks must be >= 1."),
    ("bank.loan_term_weeks,0", "bank.loan_term_weeks must be >= 1."),
    ("bank.margin_call_permille,100", "bank.margin_call_permille must be >= bank.loan_to_value_permille, and bank.margin_call_weeks >= 0."),
    ("bank.margin_call_weeks,-1", "bank.margin_call_permille must be >= bank.loan_to_value_permille, and bank.margin_call_weeks >= 0."),
    ("bank.auction_weeks,0", "bank.auction_weeks must be >= 1."),
    ("policy.max_steps,20", "policy.step_permille x policy.max_steps must stay below 1000."),
    ("policy.max_steps,-1", "policy.step_permille x policy.max_steps must stay below 1000."),
    ("demand.necessity_choke_permille,1000", "demand.necessity_choke_permille must be above 1000."),
    ("demand.max_cheap_permille,999", "demand.max_cheap_permille must be >= 1000."),
    ("households.q1.income_share_permille,0", "household income shares must be positive."),
    ("households.q1.income_share_permille,500", "households.q1..q5.income_share_permille must sum to 1000."),
    ("households.need_memory_weeks,-1", "households.need_memory_weeks must be >= 0."),
    ("households.budget_weeks,0", "households.budget_weeks must be >= 1."),
    ("households.luxury_wealth_cap_permille,999", "households.luxury_wealth_cap_permille must be at least 1000."),
    ("traders.loan_weeks,0", "traders.loan_weeks must be >= 1."),
    ("state.max_per_node,-1", "state.max_per_node must be >= 0."),
    ("state.defense_interval_weeks,0", "state.defense_interval_weeks must be >= 1."),
    ("bank.max_rate_multiplier_permille,999", "bank.max_rate_multiplier_permille must be >= 1000."),
    ("bank.npc_loan_term_weeks,0", "bank.npc_loan_term_weeks must be >= 1."),
    ("finance.history_quarters,3", "finance.history_quarters must be >= 4."),
    ("land.rent_ppm,-1", "land rent must not be negative, and groups list above where they buy back."),
    ("land.rent_years,-1", "land rent must not be negative, and groups list above where they buy back."),
    ("share.group_list_premium_permille,700", "land rent must not be negative, and groups list above where they buy back."),
    ("short.licence_fee,-1", "short selling needs open >= call >= 1000 permille, and no negative values."),
    ("short.call_permille,999", "short selling needs open >= call >= 1000 permille, and no negative values."),
    ("short.open_permille,1200", "short selling needs open >= call >= 1000 permille, and no negative values."),
    ("short.max_lent_shares,-1", "short selling needs open >= call >= 1000 permille, and no negative values."),
    ("venture.shares,0", "venture values out of range."),
    ("venture.loss_permille,1001", "venture values out of range."),
    ("market.premium_floor_permille,0", "market lines must keep floor <= 1 <= heated <= burst <= cap, and a drop below 1."),
    ("market.heated_permille,3000", "market lines must keep floor <= 1 <= heated <= burst <= cap, and a drop below 1."),
    ("market.burst_drop_permille,1000", "market lines must keep floor <= 1 <= heated <= burst <= cap, and a drop below 1."),
    ("specialty.grade_up_permille,1001", "specialty.grade_up_permille must be within 0..1000."),
    ("facility.aided_grade_up_permille,1001", "facility.aided_grade_up_permille must be within 0..1000."),
    ("aid.habit_frugal_permille,199", "aid.habit_*_permille must sum to 1000."),
    ("aid.subsidy_share_permille,1001", "aid.subsidy_share_permille must be within 0..1000."),
    ("aid.policy_years,0", "aid.policy_years must be >= 1."),
    ("aid.mandate_price_permille,0", "aid.mandate_price_permille must be >= 1."),
    ("merchants.judge_hops,0", "merchants.judge_hops needs 1 to 8."),
    ("merchants.judge_hops,9", "merchants.judge_hops needs 1 to 8."),
    ("credit.bill_weeks,0", "credit weeks must be >= 1."),
    ("credit.state_bond_weeks,0", "credit weeks must be >= 1."),
    ("credit.company_bond_weeks,0", "credit weeks must be >= 1."),
    ("merchants.cautious.range_level,Galaxy", "merchants.cautious.range_level 'Galaxy' is not a WorldLevel."),
    ("merchants.peddler.distance_power,3", "merchants.peddler.distance_power must be 0, 1 or 2."),
    ("facility.dividend_buffer_weeks,-1", "facility.dividend_buffer_weeks must be >= 0."),
    ("facility.bankrupt_weeks,0", "facility.bankrupt_weeks must be >= 1."),
    ("cargo.lost_warehouse_weeks,-1", "cargo.lost_warehouse_weeks must be >= 0."),
    ("lod.focus_level,Galaxy", "lod.focus_level 'Galaxy' is not a WorldLevel."),
    ("price.min,3000000000", "'price.min' = 3000000000 is out of int range."),
    ("merchants.profit_share_trading_permille,1001", "merchants.profit_share_trading_permille must be 0..=1000."),
    ("merchants.profit_share_carrier_permille,-1", "merchants.profit_share_carrier_permille must be 0..=1000."),
    ("merchants.trade_weeks_trading,0", "merchants.trade_weeks_trading must be >= 1."),
    ("merchants.trade_weeks_carrier,0", "merchants.trade_weeks_carrier must be >= 1."),
    ("merchants.capital_ceiling,0", "merchants.capital_ceiling must be >= 1."),
    ("merchants.loss_limit,0", "merchants.loss_limit must be >= 1."),
    ("merchants.partner_reserve_weeks,-1", "merchants.partner_reserve_weeks must be >= 0."),
    ("merchants.stall_weeks,0", "merchants.stall_weeks must be >= 1."),
    ("merchants.idle_weeks,0", "merchants.idle_weeks must be >= 1."),
    ("merchants.loan_default_weeks,4", "merchants.loan_default_weeks must be above bank.grace_weeks."),
    ("merchants.bill_default_weeks,0", "merchants.bill_default_weeks must be >= 1."),
    ("merchants.exit_wait_weeks,0", "merchants.exit_wait_weeks must be >= 1."),
    ("merchants.restart_wait_weeks,-1", "merchants.restart_wait_weeks must be >= 0."),
    ("merchants.loan_wait_weeks,-1", "merchants.loan_wait_weeks must be >= 0."),
    ("price.min,abc", "'price.min' = 'abc' is not an integer."),
];

#[test]
fn every_validation_error_uses_the_csharp_text() {
    for (row, message) in FAILURES {
        let err = load_rows(&format!(
            "{row}
"
        ))
        .err()
        .unwrap_or_else(|| panic!("{row}: no error"));
        assert_eq!(err.to_string(), format!("config.csv: {message}"), "{row}");
    }
}

#[test]
fn repeated_key_takes_the_last_value_and_reports_the_first_unknown() {
    let config = load_rows(
        "price.min,5
price.min,9
",
    )
    .unwrap();
    assert_eq!(config.min_price, 9);
    let err = load_rows(
        "no.a,1
price.min,2
no.b,2
no.a,3
",
    )
    .err()
    .unwrap();
    assert_eq!(err.to_string(), "config.csv: unknown key 'no.a'.");
}

#[test]
fn file_values_are_normalized_like_csharp() {
    let config =
        load_rows("grade.low.price_permille, +500 \nlod.focus_level,city\nmerchants.bids,2\n")
            .unwrap();
    let effective = config.effective_values();
    assert_eq!(effective["grade.low.price_permille"], "fx:32768");
    assert_eq!(effective["lod.focus_level"], "City");
    assert!(config.merchant_bids);
    assert!(config.merchant_bids_while_loaded);
}

#[test]
fn file_data_source_drops_a_leading_byte_order_mark() {
    use fes_data::{DataSource, FileDataSource};
    let dir = std::env::temp_dir().join(format!("fes_bom_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.csv"), "\u{feff}key,value\nprice.min,7\n").unwrap();
    let source = FileDataSource::new(dir.clone());
    let text = source.read_text("config.csv").unwrap();
    assert!(text.starts_with("key,value"));
    let table = CsvTable::parse("config.csv", &text).unwrap();
    let config = SimulationConfig::load(Some(&table)).unwrap();
    assert_eq!(config.min_price, 7);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn statement_asset_life_requires_positive_years() {
    assert_eq!(load_rows("").unwrap().statistics_facility_life_years, 20);
    assert_eq!(
        load_rows("statistics.facility_life_years,7\n")
            .unwrap()
            .statistics_facility_life_years,
        7
    );
    assert!(load_rows("statistics.facility_life_years,0\n").is_err());
}

#[test]
fn disclosure_audits_are_opt_in_and_require_valid_probabilities() {
    let config = load_rows("").unwrap();
    assert!(!config.statistics_fraud_enabled);
    let explicit = load_rows("statistics.fraud_enabled,0\nstatistics.audit_base_permille,10\nstatistics.audit_per_gap_permille,100\nstatistics.mismatch_permille,0\n").unwrap();
    assert_eq!(config.effective_values(), explicit.effective_values());
    assert!(
        load_rows("statistics.fraud_enabled,1\n")
            .unwrap()
            .statistics_fraud_enabled
    );
    assert!(load_rows("statistics.mismatch_permille,1\n").is_err());
    assert!(load_rows("statistics.audit_base_permille,1001\n").is_err());
    assert!(load_rows("statistics.audit_per_gap_permille,-1\n").is_err());
}

#[test]
fn aided_grade_up_defaults_to_a_fifth() {
    let defaults = SimulationConfig::defaults();
    assert_eq!(
        defaults.facility_aided_grade_up,
        fes_core::Fx::from_permille(200)
    );
    assert_eq!(
        shipped_config().facility_aided_grade_up,
        fes_core::Fx::from_permille(200)
    );
}

#[test]
fn fund_short_permille_out_of_range_is_refused() {
    for invalid in ["1001", "-1"] {
        assert!(
            load_rows(&format!("fund.short_permille,{invalid}\n")).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn aid_habit_shares_default_to_half_three_tenths_and_a_fifth() {
    let p = fes_core::Fx::from_permille;
    for c in [SimulationConfig::defaults(), shipped_config()] {
        let shares = (
            c.aid_habit_calculating,
            c.aid_habit_customary,
            c.aid_habit_frugal,
        );
        assert_eq!(shares, (p(500), p(300), p(200)));
        assert_eq!((c.aid_subsidy_share, c.aid_policy_years), (p(500), 3));
        assert_eq!(c.aid_mandate_price_permille, 1200);
    }
}

#[test]
fn venture_idle_weight_key_is_unknown() {
    assert!(load_rows("market.venture_idle_weight_permille,30\n").is_err());
}

#[test]
fn default_aid_values_leave_the_hash_as_before_owner_habits() {
    let absent = load_rows("").unwrap();
    let restated = load_rows(concat!(
        "aid.habit_calculating_permille,500\naid.habit_customary_permille,300\n",
        "aid.habit_frugal_permille,200\naid.subsidy_share_permille,500\n",
        "aid.policy_years,3\naid.mandate_price_permille,1200\n"
    ))
    .unwrap();
    assert_eq!(restated.compute_hash(), absent.compute_hash());
    assert!(!shipped_config()
        .effective_values()
        .keys()
        .any(|k| k.starts_with("aid.")));
    for row in [
        "aid.subsidy_share_permille,400\n",
        "aid.policy_years,4\n",
        "aid.mandate_price_permille,1300\n",
        "aid.habit_calculating_permille,400\naid.habit_frugal_permille,300\n",
    ] {
        assert_ne!(
            load_rows(row).unwrap().compute_hash(),
            absent.compute_hash()
        );
    }
}

#[test]
fn fiscal_config_out_of_range_is_refused() {
    for key in ["fiscal.expect_keep_permille", "fiscal.pledge_permille"] {
        for invalid in ["-1", "1001"] {
            assert!(
                load_rows(&format!("{key},{invalid}\n")).is_err(),
                "{key} {invalid}"
            );
        }
        for valid in ["0", "1000"] {
            assert!(
                load_rows(&format!("{key},{valid}\n")).is_ok(),
                "{key} {valid}"
            );
        }
    }
}

#[test]
fn fiscal_keys_default_when_absent() {
    let config = load_rows("").unwrap();
    assert_eq!(config.fiscal.expect_keep_permille, 500);
    assert_eq!(config.fiscal.pledge_permille, 250);
}

/// More than everyone or fewer than no one at work is no state of the engine.
#[test]
fn employment_settings_are_shares_of_the_people() {
    for (name, value) in [
        ("base_employment", 1100),
        ("min_employment", -1),
        ("max_employment", 1001),
        ("response", 1001),
        ("response", -1),
    ] {
        let row = format!("labor.{name}_permille,{value}\n");
        assert!(load_rows(&row).is_err(), "{row}");
    }
    let crossed = "labor.min_employment_permille,900\nlabor.max_employment_permille,800\n";
    assert!(load_rows(crossed).is_err());
    for value in [0, 1000] {
        let rows = ["base", "min", "max"]
            .map(|name| format!("labor.{name}_employment_permille,{value}\n"));
        assert!(load_rows(&rows.concat()).is_ok(), "{value}");
    }
}

#[test]
fn merchant_exit_defaults() {
    let config = load_rows("").unwrap();
    let c = &config.merchant_exits;
    assert_eq!(
        (
            c.profit_share_trading,
            c.trade_weeks_trading,
            c.capital_ceiling,
            c.loss_limit,
            c.loan_default_weeks
        ),
        (500, 8, 5, 3, 26)
    );
    assert!(!config
        .effective_values()
        .contains_key("merchants.loss_limit"));
    let changed = load_rows("merchants.loss_limit,4\n").unwrap();
    assert_eq!(changed.merchant_exits.loss_limit, 4);
    assert_ne!(changed.compute_hash(), config.compute_hash());
}
