//! The keys of the participants' dispositions (dispositions design 7.15).
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_data::{CsvTable, DataError, SimulationConfig};

fn load(rows: &str) -> Result<SimulationConfig, DataError> {
    let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
    SimulationConfig::load(Some(&table))
}

fn refusal(rows: &str) -> String {
    match load(rows) {
        Err(DataError::Format(text)) => text,
        other => panic!("{rows} is not refused: {:?}", other.map(|_| ())),
    }
}

#[test]
fn a_value_stands_at_the_index_of_its_type() {
    let rules = load(
        "rule.improver_permille,100\nrule.extractor_permille,300\nrule.matcher_permille,600\n\
         partner.markup_bold_permille,7\npartner.markup_cautious_permille,9\n\
         bank.prudent_loan_offset_permille,-30\nbank.matcher_term_margin_permille,210\n\
         bank.expander_invest_share_permille,60\nwholesale.weeks_stock,20\n",
    )
    .unwrap()
    .dispositions;
    assert_eq!(rules.ruling, [100, 300, 600]);
    assert_eq!((rules.markup_permille[0], rules.markup_permille[2]), (9, 7));
    assert_eq!(rules.stock_weeks[1], 20);
    let [expander, prudent, matcher] = rules.bank_policy;
    assert_eq!((prudent[0], matcher[0]), (-30, 0), "the matcher has no key");
    assert_eq!((matcher[1], expander[2]), (210, 60));
}

#[test]
fn shares_of_the_types_make_a_whole() {
    let text = refusal("rule.improver_permille,500\n");
    assert!(text.contains("rule.improver_permille"), "{text}");
    for (rows, key) in [
        (
            "invest.house_value_permille,399\n",
            "invest.house_value_permille",
        ),
        (
            "guild.undercut_permille,-100\nguild.cartel_permille,1100\n",
            "guild.undercut_permille",
        ),
    ] {
        let text = refusal(rows);
        assert!(text.contains(key), "{text}");
    }
    assert!(load("wholesale.thin_permille,0\nwholesale.stock_permille,1000\n").is_ok());
}

/// The bounds are those a player's bank keeps to.
#[test]
fn a_bank_policy_outside_its_bounds_is_refused() {
    for (key, least, most) in [
        ("bank.expander_loan_offset_permille", -200, 200),
        ("bank.prudent_term_margin_permille", 0, 500),
        ("bank.matcher_invest_share_permille", 0, 100),
    ] {
        for value in [least, most] {
            assert!(load(&format!("{key},{value}\n")).is_ok(), "{key} {value}");
        }
        for value in [least - 1, most + 1] {
            assert!(refusal(&format!("{key},{value}\n")).contains(key));
        }
    }
}

#[test]
fn both_files_state_every_number_of_the_dispositions() {
    let own = [
        "invest.",
        "house.",
        "rule.",
        "lord.",
        "king.",
        "wholesale.",
        "guild.undercut",
        "guild.cartel",
        "guild.premium",
        "guild.merchant",
        "guild.open",
        "guild.closed",
        "guild.first_right",
        "discontent.",
        "migration.pace",
        "merchants.hedge_swing",
        "merchants.hedge_chance_max",
        "partner.",
        "bank.expander",
        "bank.prudent",
        "bank.matcher",
        "crown.",
        "policy.free_ride",
    ];
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let text = std::fs::read_to_string(dir.join("config.csv")).unwrap();
        let table = CsvTable::parse("config.csv", &text).unwrap();
        let config = SimulationConfig::load(Some(&table)).unwrap();
        let keys = config.effective_values().keys();
        let keys: Vec<_> = keys
            .filter(|key| own.iter().any(|prefix| key.starts_with(prefix)))
            .collect();
        assert!(!keys.is_empty());
        for key in keys {
            assert!(text.contains(&format!("\n{key},")), "{dir:?} lacks {key}");
        }
    }
}
