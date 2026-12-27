use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_data::database::GameDatabase;
use fes_data::{CsvTable, FileDataSource, SimulationConfig};

fn load(dir: std::path::PathBuf) -> GameDatabase {
    GameDatabase::load(&FileDataSource::new(dir)).expect("shipped data loads")
}

#[test]
fn era_one_row_reproduces_today() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let db = load(dir);
        let era = db.era_scale(1);
        assert_eq!(era.era, 1);
        assert_eq!(era.population_permille, 1000);
        assert_eq!(era.income_permille, 1000);
        assert_eq!(era.facility_level_cap, db.config.facility_max_level);
        assert_eq!(era.facility_level_cap, 5);
        assert_eq!(era.merchants_per_level, [2, 2, 8, 6, 2]);
        assert_eq!(era.merchants_per_level, db.config.merchants_per_node);
    }
}

#[test]
fn all_four_rows_load() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let db = load(dir);
        for era in 1..=4u8 {
            assert_eq!(db.era_scale(era).era, era);
        }
        assert_eq!(db.era_scale(4).merchants_per_level, [2, 2, 8, 6, 2]);
    }
}

#[test]
fn new_config_keys_have_defaults_and_validate() {
    let c = SimulationConfig::defaults();
    assert!(!c.world_sized_start);
    assert_eq!(c.world_prehistory_weeks, 0);
    assert_eq!(c.start_facility_cash_weeks, 8);
    assert_eq!(c.start_stock_weeks, 2);
    assert_eq!(c.start_noble_purse_weeks, 52);
    assert_eq!(c.start_balance_spread_permille, 250);
    assert_eq!(c.start_history_events_min, 2);
    assert_eq!(c.start_history_events_max, 4);
    for rows in [
        "world.prehistory_weeks,-1\n",
        "world.prehistory_weeks,105\n",
        "start.facility_cash_weeks,-1\n",
        "start.stock_weeks,-1\n",
        "start.noble_purse_weeks,-1\n",
        "start.balance_spread_permille,-1\n",
        "start.balance_spread_permille,1001\n",
        "start.history_events_min,-1\n",
        "start.history_events_min,5\n",
        "start.history_events_max,17\n",
    ] {
        let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
        assert!(SimulationConfig::load(Some(&table)).is_err(), "{rows}");
    }
}

#[test]
fn prehistory_accepts_both_bounds() {
    for weeks in [0, 104] {
        let table = CsvTable::parse(
            "config.csv",
            &format!("key,value\nworld.prehistory_weeks,{weeks}\n"),
        )
        .unwrap();
        assert_eq!(
            SimulationConfig::load(Some(&table))
                .unwrap()
                .world_prehistory_weeks,
            weeks
        );
    }
}
