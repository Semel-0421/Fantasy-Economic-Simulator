//! The keys of founded companies (founding design, section 12).
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::Fx;
use fes_data::config::CompanyRules;
use fes_data::{CsvTable, SimulationConfig};

fn config(text: &str) -> Result<SimulationConfig, fes_data::DataError> {
    SimulationConfig::load(Some(&CsvTable::parse("config.csv", text).unwrap()))
}

#[test]
fn the_company_keys_have_the_values_of_the_design() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let text = std::fs::read_to_string(dir.join("config.csv")).unwrap();
        let config = config(&text).unwrap();
        let design = CompanyRules {
            members_max: 5,
            least_stake: 50_000,
            merchant_keep_permille: 1000,
            estate_years: 10,
            founders_part_permille: 300,
            shares: 1000,
            sale_years: 3,
            unlimited_part_permille: 250,
        };
        assert_eq!(config.company, design);
        assert_eq!(config.limited_debt_share, Fx::from_permille(250));
        let keys = text.lines().filter(|line| {
            line.starts_with("company.") || line.starts_with("credit.limited_debt_permille,")
        });
        assert_eq!(keys.count(), 9, "{dir:?}");
    }
}

#[test]
fn a_company_key_out_of_range_is_refused() {
    for (key, least, most) in [
        ("company.members_max", 2, None),
        ("company.least_stake", 1, None),
        ("company.merchant_keep_permille", 0, None),
        ("company.estate_years", 1, None),
        ("company.founders_part_permille", 1, Some(1000)),
        ("company.shares", 1, None),
        ("company.sale_years", 1, None),
        ("company.unlimited_part_permille", 0, Some(1000)),
        ("credit.limited_debt_permille", 0, Some(1000)),
    ] {
        let load = |value: i64| config(&format!("key,value\n{key},{value}\n"));
        for value in [Some(least - 1), most.map(|most| most + 1)] {
            let Some(value) = value else { continue };
            let said = load(value).expect_err(key).to_string();
            assert!(said.contains(key), "{said}");
        }
        for value in [Some(least), most].into_iter().flatten() {
            assert!(load(value).is_ok(), "{key} {value}");
        }
    }
}
