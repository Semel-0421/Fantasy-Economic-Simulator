use fes_core::testing::free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource};
use fes_forecast::{
    money::{mint_path, price_level_ceiling, MintRules},
    price_rules::PriceRules,
};

#[test]
fn free_mode_mint_path() {
    let r = MintRules {
        baseline_money: 5e6,
        mintable_coins: 2e7,
        rate: 0.03,
    };
    let p = mint_path(&r, 30).unwrap();
    assert_eq!(p[0], 1.0);
    assert!((p[1] - 1.12).abs() < 1e-9);
    assert!((p[30] - 3.396).abs() < 1e-3, "year 30 index {}", p[30]);
    assert_eq!(price_level_ceiling(&r), 5.0);
}

#[test]
fn fullscale_mint_path() {
    let r = MintRules {
        baseline_money: 5e7,
        mintable_coins: 2e7,
        rate: 0.03,
    };
    let index = mint_path(&r, 30).unwrap()[30];
    assert!((index - 1.2396).abs() < 1e-3, "year 30 index {index}");
}

#[test]
fn bad_money_rules_are_errors() {
    assert!(mint_path(
        &MintRules {
            baseline_money: 0.0,
            mintable_coins: 1.0,
            rate: 0.03
        },
        5
    )
    .is_err());
    assert!(mint_path(
        &MintRules {
            baseline_money: 1.0,
            mintable_coins: 1.0,
            rate: 1.5
        },
        5
    )
    .is_err());
}

#[test]
fn rules_come_from_the_shipped_config() {
    let source = FileDataSource::new(free_data_dir());
    let db = GameDatabase::load_at_era(&source, 1).unwrap();
    let mint = MintRules::from_config(&db.config);
    for (actual, expected) in [
        (mint.baseline_money, 5e6),
        (mint.mintable_coins, 2e7),
        (mint.rate, 0.03),
    ] {
        assert!(
            (actual / expected - 1.0).abs() < 1e-3,
            "mint: expected {expected}, got {actual}"
        );
    }
    let price = PriceRules::from_config(&db.config);
    for (actual, expected) in [
        (price.adjust, 0.25),
        (price.max_step, 0.15),
        (price.anchor, 0.02),
        (price.stock_pressure, 0.25),
    ] {
        assert!(
            (actual - expected).abs() < 1e-4,
            "price: expected {expected}, got {actual}"
        );
    }
}
