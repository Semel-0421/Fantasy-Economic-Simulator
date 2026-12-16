use super::*;
use crate::agents::intermediation::agency::offer::agency_candidate_quotes;
use crate::SimulationBuilder;
use fes_core::testing::flat_free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

#[path = "quotes_tests/selection.rs"]
mod selection;
use selection::*;

fn world_at(mode: i32, first: i32) -> crate::Simulation {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = mode;
    let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    while sim.turn() < first {
        sim.step().unwrap();
    }
    sim
}
fn lots(ctx: &SimContext) -> Vec<FacilityLot> {
    super::super::stock(ctx)
        .into_iter()
        .filter(|l| l.group >= 0)
        .collect()
}
#[test]
fn cached_facility_quotes_match_in_rotation_through_a_quarter() {
    run(None)
}
fn run(group: Option<u64>) {
    for mode in [1, 2] {
        run_mode(mode, group)
    }
}
fn run_mode(mode: i32, group: Option<u64>) {
    let mut sim = world_at(mode, 39);
    let mut seen = BTreeMap::new();
    let mut checked = BTreeSet::new();
    let mut rotated = BTreeSet::new();
    let mut pairs = BTreeSet::new();
    let mut covered = BTreeSet::new();
    let (mut total, mut loads, mut services) = (0, 0, 0);
    for index in 0..WEEKS_PER_QUARTER {
        let ctx = sim.context_mut();
        assert_eq!(ctx.turn(), 39 + index);
        let inputs = QuoteInputs::new(ctx);
        compare_rows(ctx, None, Some(&inputs)).unwrap();
        let left = Side::new(None);
        let right = Side::new(Some(&inputs));
        let stock = lots(ctx);
        let boundary = if group.is_none() {
            boundary_lots(ctx, &stock, &inputs, &right.retail)
        } else {
            BTreeSet::new()
        };
        for lot in stock {
            let seq = lot.fill.sequence;
            total += 1;
            seen.entry(seq).or_insert_with(BTreeSet::new).insert(index);
            let pair = (lot.facility, lot.good);
            pairs.insert(pair);
            let selected = group_of(seq) == week_group(mode, index);
            if group.is_none() && selected {
                rotated.insert(seq);
            }
            if group.map_or(
                selected || boundary.contains(&seq) || (mode == 1 && index == 0),
                |g| group_of(seq) == g,
            ) {
                services += compare_lot(ctx, lot, &left, &right)
                    .unwrap_or_else(|e| panic!("mode {mode} week {index} lot {seq}: {e}"));
                loads += 1;
                checked.insert(seq);
                covered.insert(pair);
            }
        }
        sim.step().unwrap();
    }
    assert!(
        loads > 0 && services > 0,
        "mode {mode} must exercise titled loads and outside service"
    );
    if group.is_none() {
        for (seq, weeks) in &seen {
            if weeks.len() == 13 {
                assert!(rotated.contains(seq));
            }
        }
        println!("mode {mode}: {loads}/{total} lot-weeks compared, {} lots seen, {} never compared, uncovered pairs {:?}",seen.len(),seen.len()-checked.len(),pairs.difference(&covered).collect::<Vec<_>>());
    }
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_00() {
    run(Some(0))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_01() {
    run(Some(1))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_02() {
    run(Some(2))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_03() {
    run(Some(3))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_04() {
    run(Some(4))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_05() {
    run(Some(5))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_06() {
    run(Some(6))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_07() {
    run(Some(7))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_08() {
    run(Some(8))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_09() {
    run(Some(9))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_10() {
    run(Some(10))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_11() {
    run(Some(11))
}
#[test]
#[ignore = "long gate: all lots of one group in all 13 weeks"]
fn every_facility_quote_matches_in_group_12() {
    run(Some(12))
}
struct Side<'a> {
    inputs: Option<&'a QuoteInputs>,
    retail: FacilityRetailQuotes,
}
impl<'a> Side<'a> {
    fn new(inputs: Option<&'a QuoteInputs>) -> Self {
        Self {
            inputs,
            retail: FacilityRetailQuotes::default(),
        }
    }
}
fn compare_rows(
    ctx: &SimContext,
    left: Option<&QuoteInputs>,
    right: Option<&QuoteInputs>,
) -> Result<(), String> {
    let count = ctx.world.get::<MarketStore>().market_count();
    for side in [left, right].into_iter().flatten() {
        if side.markets.len() != count {
            return Err("market count".into());
        }
    }
    for market in 0..count {
        let rows = |s: Option<&QuoteInputs>| {
            s.map_or_else(
                || MarketRows::at(ctx, market as i32),
                |s| s.markets[market].clone(),
            )
        };
        if rows(left) != rows(right) {
            return Err(format!("market {market} candidates"));
        }
    }
    Ok(())
}
macro_rules! same {
    ($a:expr,$b:expr $(,)?) => {
        if $a != $b {
            return Err(format!("difference at line {}", line!()));
        }
    };
}
fn compare_lot(
    ctx: &mut SimContext,
    lot: FacilityLot,
    left: &Side<'_>,
    right: &Side<'_>,
) -> Result<usize, String> {
    lot.with_staged(ctx, lot.fill, |ctx| {
        let scratch = QuoteScratch::default();
        let reuse = |side: &Side<'_>| side.inputs.map(|_| &scratch);
        let a = Comparison::new(ctx, lot, false, &left.retail, left.inputs, None);
        let b = Comparison::new(ctx, lot, false, &right.retail, right.inputs, None);
        same!(a.is_some(), b.is_some());
        let Some(reference) = a else { return Ok(0) };
        let cached = b.unwrap();
        compare_market_candidates(&reference, &cached)?;
        compare_agencies(&reference, &cached)?;
        same!(
            best_sale(ctx, lot, &right.retail, right.inputs, reuse(right)),
            best_sale(ctx, lot, &left.retail, left.inputs, reuse(left))
        );
        let assigned = BTreeSet::new();
        same!(
            plan_direct(
                ctx,
                lot,
                &assigned,
                &right.retail,
                right.inputs,
                reuse(right)
            ),
            plan_direct(ctx, lot, &assigned, &left.retail, left.inputs, reuse(left))
        );
        Ok(reference.rows.service.len())
    })
}

fn compare_market_candidates(
    reference: &Comparison<'_>,
    cached: &Comparison<'_>,
) -> Result<(), String> {
    let ctx = reference.ctx;
    let lot = reference.lot;
    let expected: Vec<_> = reference.scan_destinations().collect();
    assert!(cached.destinations().eq(expected.iter().copied()));
    assert!(cached.destinations().eq(expected.iter().copied()));
    for destination in expected {
        let mut load = reference.load(destination, lot.fill.units).unwrap();
        let mut sizes = BTreeSet::from([load.units]);
        for &(row, _) in &reference.rows.service {
            let room = facility_carriage_room(ctx, load, row, reference.inputs);
            same!(facility_carriage_room(ctx, load, row, cached.inputs), room);
            if room > 0 {
                sizes.insert(room.min(load.units));
            }
        }
        for &row in &reference.rows.automated {
            let employed = payroll_employer(&ctx.world, row) == Some(lot.group);
            let baseline = reference.direct_trip(row, destination, employed);
            let quoted = cached.direct_trip(row, destination, employed);
            same!(trip_values(quoted.as_ref()), trip_values(baseline.as_ref()));
            same!(
                quoted.and_then(|(load, trip)| cached.compare_direct(load, trip)),
                baseline.and_then(|(load, trip)| reference.compare_direct(load, trip))
            );
        }
        for units in sizes {
            load.units = units;
            compare_outside_rows(reference, cached, load)?;
        }
    }
    Ok(())
}

fn compare_outside_rows(
    reference: &Comparison<'_>,
    cached: &Comparison<'_>,
    load: CarriageLoad,
) -> Result<(), String> {
    let ctx = reference.ctx;
    let fault = CarriageFaultForecast::default();
    for &(row, _) in &reference.rows.service {
        let baseline = quote_carriage_with_inputs(ctx, load, row, fault, reference.inputs);
        let quoted = quote_carriage_with_inputs(ctx, load, row, fault, cached.inputs);
        same!(quoted, baseline);
        let delivery = |quote: Option<CarriageQuote>, inputs| {
            quote
                .and_then(|quote| quote.facility_delivery(ctx, inputs))
                .map(delivery_values)
        };
        same!(
            delivery(quoted, cached.inputs),
            delivery(baseline, reference.inputs)
        );
    }
    same!(cached.outside(load), reference.outside(load));
    Ok(())
}

fn compare_agencies(reference: &Comparison<'_>, cached: &Comparison<'_>) -> Result<(), String> {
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
        same!(
            agency_candidate_quotes(reference.ctx, load, row, cached.inputs, Some(cached.retail)),
            agency_candidate_quotes(
                reference.ctx,
                load,
                row,
                reference.inputs,
                reference.inputs.map(|_| reference.retail)
            ),
        );
    }
    Ok(())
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

#[path = "quotes_tests/faults.rs"]
mod faults;
