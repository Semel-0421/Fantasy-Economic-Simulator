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

mod labour {
    use crate::stats::aggregate::Scope;
    use crate::stats::office::{office_table, Period, Table};
    use crate::stats::regional::{RegionalEvidence, RegionalPeriod, RegionalTotals};
    use crate::stats::series::labour::{wage_rate, WageRate};
    use crate::stats::visibility::{can_receive_scope, EconomicActor};
    use crate::world::NodeTable;
    use fes_core::{Fx, WorldLevel};

    fn employed(ctx: &crate::SimContext, scope: Scope, period: Period) -> Option<i128> {
        let quarters = ctx.world.regional_evidence.quarters.iter();
        let mut matching = quarters.filter(|p| Period::Quarter(p.year, p.quarter) == period);
        Some(matching.next()?.by_scope[&scope].employed_sum_q16)
    }

    #[test]
    fn the_wage_bill_is_the_employment_tables_wage_line() {
        let mut sim = crate::stats::journal_tests::fixture();
        for _ in 0..29 {
            sim.step().unwrap();
        }
        let ctx = sim.context();
        let nodes = ctx.services.get::<NodeTable>();
        let first = nodes.level_start(WorldLevel::Nation);
        let mut readers = vec![(EconomicActor::InternationalBank(0), Scope::World)];
        for nation in 0..nodes.level_count(WorldLevel::Nation) {
            readers.push((
                EconomicActor::Government(nation),
                Scope::Nation(first + nation),
            ));
        }
        let regions = nodes.level_start(WorldLevel::Region);
        for region in (regions..).take(nodes.level_count(WorldLevel::Region) as usize) {
            let scope = Scope::Region(region);
            let mut households = (0..nodes.count() as i32).map(EconomicActor::Household);
            let actor = households.find(|&a| can_receive_scope(&ctx.world, nodes, a, scope));
            readers.push((actor.expect("a household of the region"), scope));
        }
        assert!(readers.len() > 4);
        let mut paid = 0;
        for (actor, scope) in readers {
            for period in [Period::Quarter(1, 1), Period::Quarter(1, 2)] {
                let table = office_table(ctx, actor, scope, period, Table::Employment).unwrap();
                let line = table
                    .rows
                    .iter()
                    .find(|(label, _)| label == "관측 임금 지급액(주화)")
                    .map_or(0, |(_, values)| values[0]);
                let rate = wage_rate(
                    &ctx.world.stats_history,
                    &ctx.world.regional_evidence,
                    scope,
                    period,
                )
                .unwrap();
                assert_eq!(rate.wage_bill, line, "{scope:?} {period:?}");
                assert_eq!(Some(rate.employed_q16), employed(ctx, scope, period));
                assert!(rate.per_person_quarter().is_some());
                paid += line;
            }
        }
        assert!(paid > 0, "the fixture pays wages");
    }

    #[test]
    fn no_rate_without_employment() {
        let idle = WageRate {
            wage_bill: 50,
            employed_q16: 0,
        };
        assert_eq!(idle.per_person_quarter(), None);
        let rate = WageRate {
            wage_bill: 50,
            employed_q16: 4 << 16,
        };
        assert_eq!(rate.per_person_quarter(), Some(Fx::from_ratio(25, 2)));
        let huge = WageRate {
            wage_bill: i128::from(i64::MAX),
            employed_q16: 1,
        };
        assert_eq!(huge.per_person_quarter(), None);
    }

    #[test]
    fn no_rate_for_a_period_the_evidence_does_not_hold() {
        let history = crate::stats::aggregate::StatsHistory::default();
        let mut regional = RegionalEvidence::default();
        regional.quarters.push_back(RegionalPeriod {
            year: 1,
            quarter: 1,
            weeks: 13,
            by_scope: [(Scope::World, RegionalTotals::default())].into(),
        });
        // Employment alone is no wage rate: the flows of the quarter are missing.
        assert!(wage_rate(&history, &regional, Scope::World, Period::Quarter(1, 1)).is_none());
        assert!(wage_rate(&history, &regional, Scope::World, Period::Year(1)).is_none());
    }
}

mod idle {
    use crate::stats::production_accounts::ProductionClass;
    use crate::stats::series::idle::IdleTotals;
    use std::collections::BTreeMap;

    #[test]
    fn idle_shares_sum_to_1000() {
        for (idle_weeks, shares) in [
            ([1, 1, 1, 0, 0], [333, 333, 334, 0, 0]),
            ([7, 0, 0, 0, 3], [700, 0, 0, 0, 300]),
            ([0, 3, 0, 3, 1], [0, 428, 0, 428, 144]),
        ] {
            let row = IdleTotals {
                idle_weeks,
                ..Default::default()
            };
            assert_eq!(row.idle_permille(), Some(shares));
            assert_eq!(shares.iter().sum::<i64>(), 1000);
        }
        assert_eq!(IdleTotals::default().idle_permille(), None);
        assert_eq!(IdleTotals::default().utilisation_permille(), 0);
        let half = IdleTotals {
            capacity_weeks: 4,
            run_weeks: 2,
            ..Default::default()
        };
        assert_eq!(half.utilisation_permille(), 500);
    }

    /// Of every trade without a season: a seasonal farm runs on what it grows and lists what it
    /// brings in (`production::job::tests::crop::a_release_is_output_but_no_run`).
    #[test]
    fn made_units_are_the_units_the_production_record_holds() {
        let mut sim = crate::stats::journal_tests::fixture();
        for _ in 0..26 {
            sim.step().unwrap();
        }
        let (world, db) = (sim.world(), &sim.context().services.database);
        let quarters = &world.stats_series.idle.quarters;
        assert!(!quarters.is_empty());
        let mut made_any = false;
        for quarter in quarters {
            let record = world
                .production_evidence
                .quarters
                .iter()
                .find(|p| (p.year, p.quarter) == (quarter.year, quarter.quarter))
                .unwrap();
            let mut listed = BTreeMap::new();
            let outputs = record
                .totals
                .iter()
                .filter(|(key, _)| key.3 == ProductionClass::FacilityListOutput as u8);
            for (&(place, industry, _, _), row) in outputs {
                *listed.entry((place, industry)).or_insert(0) += row.quantity;
            }
            let grows = |def| {
                crate::agents::production::seasonal_output(db, db.starting_recipe(def)).is_some()
            };
            for (key, row) in quarter.rows.iter().filter(|(key, _)| !grows(key.1)) {
                assert_eq!(
                    row.made_units,
                    listed.get(key).copied().unwrap_or(0),
                    "{key:?}"
                );
                made_any |= row.made_units > 0;
            }
        }
        assert!(made_any);
    }
}

mod inputs {
    use crate::stats::aggregate::Scope;
    use crate::stats::production_accounts::{
        ProductionAmount, ProductionClass, ProductionPeriod, ProductionTotals,
    };
    use crate::stats::series::inputs::{input_matrix, InputMatrix, HOUSEHOLDS, IMPORTS};
    use crate::world::NodeTable;
    use fes_core::Fx;
    use ProductionClass::*;

    const PRICE: i64 = 7;
    const INPUTS: [ProductionClass; 4] = [PurchasedInput, StoredInput, PurchasedAid, StoredAid];

    fn worth(_: i32, units: i64) -> i128 {
        i128::from(units * PRICE) * i128::from(Fx::ONE_RAW)
    }

    /// A year of (industry, good, class, units) rows at node 0, each worth `PRICE` a unit.
    fn year(rows: &[(i32, i32, ProductionClass, i64)]) -> ProductionPeriod {
        let mut period = ProductionPeriod::default();
        for &(industry, good, class, units) in rows {
            let totals = ProductionTotals {
                quantity: units,
                local_value: i128::from(units * PRICE),
                reference_q16: worth(good, units),
                ..Default::default()
            };
            period
                .totals
                .insert((0, industry, good, class as u8), totals);
        }
        period
    }

    fn with_nodes<R>(act: impl FnOnce(&NodeTable) -> R) -> R {
        let sim = crate::stats::journal_tests::fixture();
        act(sim.context().services.get::<NodeTable>())
    }

    fn column(matrix: &InputMatrix, j: usize) -> i128 {
        let n = matrix.industries.len();
        (0..n).map(|i| matrix.use_q16[i * n + j]).sum()
    }

    #[test]
    fn the_matrix_uses_every_input_once() {
        let made_up = year(&[
            (1, 10, FacilityOutput, 1),
            (2, 10, FacilityOutput, 2),
            (3, 11, FacilityOutput, 50),
            (3, 10, PurchasedInput, 5),
            (3, 10, StoredInput, 5),
            (3, 12, PurchasedAid, 4),
            (1, 11, StoredAid, 9),
            (HOUSEHOLDS, 11, HomeOutput, 7),
        ]);
        let mut sim = crate::stats::journal_tests::fixture();
        for _ in 0..52 {
            sim.step().unwrap();
        }
        let nodes = sim.context().services.get::<NodeTable>();
        check_columns(&made_up, nodes, worth, |row| row.value_q16);
        // The played year is weighed by units, as its values are at many prices.
        let played = sim.world().production_evidence.yearly.back().unwrap();
        let units = |_: i32, units: i64| i128::from(units);
        check_columns(played, nodes, units, |row| i128::from(row.quantity));
    }

    /// Every industry's column sums to its inputs in `by_industry`.
    fn check_columns(
        period: &ProductionPeriod,
        nodes: &NodeTable,
        value: fn(i32, i64) -> i128,
        amount: fn(&ProductionAmount) -> i128,
    ) {
        let matrix = input_matrix(period, nodes, Scope::World, value);
        let sums = period.by_industry(nodes, Scope::World);
        assert!(matrix.use_q16.iter().any(|&part| part > 0));
        for (j, &industry) in matrix.industries.iter().enumerate() {
            let rows = INPUTS
                .iter()
                .filter_map(|&class| sums.get(&(industry, class)));
            let expected: i128 = rows.map(amount).sum();
            assert_eq!(column(&matrix, j), expected, "industry {industry}");
        }
    }

    #[test]
    fn a_good_is_shared_by_what_each_industry_made() {
        let period = year(&[
            (1, 10, FacilityOutput, 1),
            (2, 10, FacilityOutput, 3),
            (2, 10, PurchasedInput, 8),
            (2, 12, StoredInput, 5),
        ]);
        let matrix = with_nodes(|nodes| input_matrix(&period, nodes, Scope::World, worth));
        assert_eq!(matrix.industries, [IMPORTS, 1, 2]);
        let used = |i: usize| matrix.use_q16[i * 3 + 2];
        assert_eq!(
            [used(0), used(1), used(2)],
            [worth(0, 5), worth(0, 2), worth(0, 6)]
        );
        assert_eq!(matrix.output_q16, [0, worth(0, 1), worth(0, 3)]);
        assert_eq!(matrix.coefficient(2, 2), Some(Fx::from_int(2)));
        assert_eq!(matrix.coefficient(1, 0), None);
    }

    #[test]
    fn home_output_and_imports_have_rows_of_their_own() {
        let period = year(&[
            (HOUSEHOLDS, 10, HomeOutput, 4),
            (3, 10, PurchasedInput, 2),
            (3, 12, PurchasedInput, 5),
        ]);
        let matrix = with_nodes(|nodes| input_matrix(&period, nodes, Scope::World, worth));
        assert_eq!(matrix.industries, [IMPORTS, HOUSEHOLDS, 3]);
        let used = [matrix.use_q16[2], matrix.use_q16[5], matrix.use_q16[8]];
        assert_eq!(used, [worth(12, 5), worth(10, 2), 0]);
        assert_eq!(matrix.output_q16, [0, worth(10, 4), 0]);
    }

    #[test]
    fn consigned_output_is_no_weight() {
        let period = year(&[
            (1, 10, FacilityOutput, 4),
            (2, 10, ConsignedOutput, 4),
            (3, 10, PurchasedInput, 4),
        ]);
        let matrix = with_nodes(|nodes| input_matrix(&period, nodes, Scope::World, worth));
        assert_eq!(matrix.industries, [1, 3]);
        assert_eq!(matrix.use_q16[1], worth(10, 4));
    }
}
