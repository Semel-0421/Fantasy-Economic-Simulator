use super::*;
use crate::agents::intermediation::agency::offer::agency_candidate_quotes;
use crate::SimulationBuilder;
use fes_core::testing::flat_free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

#[test]
fn cached_facility_quotes_match_each_candidate_through_a_quarter() {
    for mode in [1, 2] {
        let source = FileDataSource::new(flat_free_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.lod_mode = mode;
        let mut simulation = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let first = 3 * WEEKS_PER_QUARTER;
        while simulation.turn() < first {
            simulation.step().unwrap();
        }
        let mut loads = 0;
        let mut services = 0;
        for week in first..first + WEEKS_PER_QUARTER {
            let ctx = simulation.context_mut();
            assert_eq!(ctx.turn(), week);
            let (compared, service_candidates) = compare_week(ctx);
            loads += compared;
            services += service_candidates;
            simulation.step().unwrap();
        }
        assert!(
            loads > 0 && services > 0,
            "mode {mode} must exercise titled loads and outside service"
        );
    }
}

fn compare_week(ctx: &mut SimContext) -> (usize, usize) {
    let inputs = QuoteInputs::new(ctx);
    let cached_retail = FacilityRetailQuotes::default();
    let reference_retail = FacilityRetailQuotes::default();
    let lots: Vec<_> = super::super::stock(ctx)
        .into_iter()
        .filter(|lot| lot.group >= 0)
        .collect();
    let mut services = 0;
    for &lot in &lots {
        services += lot.with_staged(ctx, lot.fill, |ctx| {
            let Some(reference) = Comparison::new(ctx, lot, false, &reference_retail, None) else {
                return 0;
            };
            let cached = Comparison::new(ctx, lot, false, &cached_retail, Some(&inputs)).unwrap();
            compare_market_candidates(&reference, &cached);
            compare_agencies(&reference, &cached);
            assert_eq!(
                best_sale(ctx, lot, &cached_retail, Some(&inputs)),
                best_sale(ctx, lot, &reference_retail, None)
            );
            let assigned = BTreeSet::new();
            assert_eq!(
                plan_direct(ctx, lot, &assigned, &cached_retail, Some(&inputs)),
                plan_direct(ctx, lot, &assigned, &reference_retail, None)
            );
            reference.rows.service.len()
        });
    }
    (lots.len(), services)
}

fn compare_market_candidates(reference: &Comparison<'_>, cached: &Comparison<'_>) {
    let ctx = reference.ctx;
    let lot = reference.lot;
    let expected: Vec<_> = reference.scan_destinations().collect();
    assert!(cached.destinations().eq(expected.iter().copied()));
    assert!(cached.destinations().eq(expected.iter().copied()));
    for destination in expected {
        let mut load = reference.load(destination, lot.fill.units).unwrap();
        let mut sizes = BTreeSet::from([load.units]);
        for &(row, _) in &reference.rows.service {
            let room = facility_carriage_room(ctx, load, row, None);
            assert_eq!(facility_carriage_room(ctx, load, row, cached.inputs), room);
            if room > 0 {
                sizes.insert(room.min(load.units));
            }
        }
        for &row in &reference.rows.automated {
            let employed = payroll_employer(&ctx.world, row) == Some(lot.group);
            let baseline = reference.direct_trip(row, destination, employed);
            let quoted = cached.direct_trip(row, destination, employed);
            assert_eq!(trip_values(quoted.as_ref()), trip_values(baseline.as_ref()));
            assert_eq!(
                quoted.and_then(|(load, trip)| cached.compare_direct(load, trip)),
                baseline.and_then(|(load, trip)| reference.compare_direct(load, trip))
            );
        }
        for units in sizes {
            load.units = units;
            compare_outside_rows(reference, cached, load);
        }
    }
}

fn compare_outside_rows(reference: &Comparison<'_>, cached: &Comparison<'_>, load: CarriageLoad) {
    let ctx = reference.ctx;
    let fault = CarriageFaultForecast::default();
    for &(row, _) in &reference.rows.service {
        let baseline = quote_carriage_with_inputs(ctx, load, row, fault, None);
        let quoted = quote_carriage_with_inputs(ctx, load, row, fault, cached.inputs);
        assert_eq!(quoted, baseline);
        let delivery = |quote: Option<CarriageQuote>, inputs| {
            quote
                .and_then(|quote| quote.facility_delivery(ctx, inputs))
                .map(delivery_values)
        };
        assert_eq!(delivery(quoted, cached.inputs), delivery(baseline, None));
    }
    assert_eq!(cached.outside(load), reference.outside(load));
}

fn compare_agencies(reference: &Comparison<'_>, cached: &Comparison<'_>) {
    let lot = reference.lot;
    let load = AgencyLoad {
        consignor: lot.fill.owner,
        source_holder: lot.holder(),
        origin: lot.origin,
        good: lot.good,
        units: lot.fill.units,
    };
    for &(row, _) in reference
        .rows
        .service
        .iter()
        .filter(|&&(_, kind)| kind == KIND_TRADING_COMPANY)
    {
        assert_eq!(
            agency_candidate_quotes(reference.ctx, load, row, cached.inputs, Some(cached.retail)),
            agency_candidate_quotes(reference.ctx, load, row, None, None),
        );
    }
}

type DeliveryValues = (i32, i32, i128, TaxAmount);
type TripValues = (
    CarriageLoad,
    DeliveryValues,
    TaxAmount,
    TaxAmount,
    TaxAmount,
);

fn delivery_values(values: RetailDelivery) -> DeliveryValues {
    (
        values.market,
        values.weeks,
        values.surviving_share,
        values.freight,
    )
}

fn trip_values(trip: Option<&(CarriageLoad, FacilityTrip)>) -> Option<TripValues> {
    trip.map(|(load, trip)| {
        (
            *load,
            delivery_values(trip.delivery),
            trip.quarter_cost,
            trip.opening_cost,
            trip.variable_cost,
        )
    })
}
