use super::series::PeriodSeries;
use crate::clock::SimClock;
use fes_data::{CsvTable, SimulationConfig};

fn add(into: &mut i64, row: i64) {
    *into += row;
}

/// `weeks` weeks from the start, one row of key 7 added each week with the week's number.
fn stepped(weeks: i32) -> PeriodSeries<i32, i64> {
    let mut series = PeriodSeries::default();
    let mut clock = SimClock::new(1);
    for week in 0..weeks {
        *series.current.rows.entry(7).or_default() += i64::from(week) + 1;
        series.finish_week(&clock, add);
        clock.advance();
    }
    series
}

#[test]
fn a_year_is_the_sum_of_its_four_quarters() {
    let series = stepped(52);
    assert_eq!(series.quarters.len(), 4);
    let year = &series.yearly[0];
    assert_eq!((year.year, year.quarter, year.weeks), (1, 0, 52));
    let quarters: i64 = series.quarters.iter().map(|q| q.rows[&7]).sum();
    assert_eq!(year.rows[&7], quarters);
    assert_eq!(quarters, (1..=52).sum::<i64>());
    assert_eq!(series.period(1, 0), Some(year));
    assert_eq!(series.period(1, 3), Some(&series.quarters[2]));
    assert!(series.valid());
}

#[test]
fn the_rings_keep_four_quarters_and_ten_years() {
    let series = stepped(11 * 52 + 5);
    assert_eq!((series.quarters.len(), series.yearly.len()), (4, 10));
    assert_eq!(series.yearly[0].year, 2);
    assert_eq!(series.yearly[9].year, 11);
    assert_eq!(series.current.weeks, 5);
    assert!(series.period(1, 0).is_none());
    assert!(series.valid());
}

#[test]
fn a_series_with_periods_out_of_order_is_not_valid() {
    let mut series = stepped(30);
    series.quarters.swap(0, 1);
    assert!(!series.valid());
    let mut series = stepped(30);
    series.current.weeks = 13;
    assert!(!series.valid());
}

const MEMORY_KEYS: [&str; 3] = [
    "statistics.memory_week_permille",
    "statistics.memory_quarter_permille",
    "statistics.memory_year_permille",
];

fn config(rows: &str) -> Result<SimulationConfig, fes_data::DataError> {
    let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
    SimulationConfig::load(Some(&table))
}

#[test]
fn a_memory_key_outside_1_to_999_is_refused() {
    for key in MEMORY_KEYS {
        for value in [0, 1000] {
            assert!(
                config(&format!("{key},{value}\n")).is_err(),
                "{key} {value}"
            );
        }
        for value in [1, 999] {
            assert!(config(&format!("{key},{value}\n")).is_ok(), "{key} {value}");
        }
    }
}

#[test]
fn a_memory_key_at_its_default_does_not_move_the_config_hash() {
    let plain = config("").unwrap().compute_hash();
    for (key, default) in MEMORY_KEYS.into_iter().zip([948, 841, 794]) {
        let at_default = config(&format!("{key},{default}\n")).unwrap();
        assert_eq!(at_default.compute_hash(), plain, "{key}");
        let changed = config(&format!("{key},500\n")).unwrap();
        assert_ne!(changed.compute_hash(), plain, "{key}");
    }
    let c = config("").unwrap();
    assert_eq!(
        [
            c.statistics_memory_week,
            c.statistics_memory_quarter,
            c.statistics_memory_year
        ],
        [948, 841, 794].map(fes_core::Fx::from_permille)
    );
}
