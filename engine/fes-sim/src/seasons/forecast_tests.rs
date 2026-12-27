use super::calendar::{Calendar, Season};
use super::forecast::{forecast, ForecastRow, YieldBand};
use fes_data::SimulationConfig;

const GRAIN: i32 = 0;
const PRODUCE: i32 = 1;

/// Northern warm: produce starts at week 14 for 30 weeks, grain at 32 for 8.
fn warm(seed: Option<u64>) -> Calendar {
    let season = |start_week, length| Season {
        start_week,
        base: start_week,
        length,
    };
    Calendar::for_test(
        seed,
        10,
        &[GRAIN, PRODUCE],
        &[season(32, 8), season(14, 30)],
    )
}

fn goods_on(calendar: &Calendar, turn: i32) -> Vec<i32> {
    let rows = forecast(calendar, &SimulationConfig::default(), 0, turn);
    rows.iter().map(|row| row.good).collect()
}

#[test]
fn the_forecast_opens_eight_weeks_before_the_earliest_season() {
    let calendar = warm(None);
    for year in [0, 52, 104] {
        for (week, goods) in [
            (5, &[][..]),
            (6, &[GRAIN, PRODUCE]),
            (39, &[GRAIN, PRODUCE]),
            (40, &[PRODUCE]),
            (43, &[PRODUCE]),
            (44, &[]),
        ] {
            assert_eq!(goods_on(&calendar, year + week), goods, "{year} {week}");
        }
    }
}

#[test]
fn a_cohort_reads_the_harvest_of_its_own_year() {
    let calendar = warm(Some(7));
    let config = SimulationConfig::default();
    let mut shifts = std::collections::BTreeSet::new();
    for index in 0..30 {
        let harvest = |good| calendar.harvest_at(0, good, index).unwrap();
        let opens = harvest(PRODUCE).start_turn - config.seasons_forecast_lead_weeks;
        let before = forecast(&calendar, &config, 0, opens - 1);
        assert!(before.is_empty(), "{index}");
        let rows = forecast(&calendar, &config, 0, opens);
        let expected = [GRAIN, PRODUCE].map(|good| {
            let harvest = harvest(good);
            ForecastRow::new(good, harvest.shift, harvest.yield_permille, &config)
        });
        assert_eq!(rows, expected, "{index}");
        shifts.extend(rows.iter().map(|row| row.shift));
    }
    assert!(shifts.len() > 1);
}

#[test]
fn band_and_flags_at_their_edges() {
    let row = |yield_permille| {
        let row = ForecastRow::new(GRAIN, 0, yield_permille, &SimulationConfig::default());
        (row.band, row.drought, row.bumper)
    };
    for (yield_permille, expected) in [
        (879, (YieldBand::Poor, true, false)),
        (880, (YieldBand::Poor, false, false)),
        (949, (YieldBand::Poor, false, false)),
        (950, (YieldBand::Fair, false, false)),
        (1050, (YieldBand::Fair, false, false)),
        (1051, (YieldBand::Good, false, false)),
        (1130, (YieldBand::Good, false, false)),
        (1131, (YieldBand::Good, false, true)),
    ] {
        assert_eq!(row(yield_permille), expected, "{yield_permille}");
    }
}
