//! Comparable funded returns for one facility-titled lot.
use super::destinations::{self, DestinationIndex};
use super::scratch::QuoteScratch;
use super::FacilityLot;
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::intermediation::agency::offer::{
    quote_agency_with_inputs, AgencyLoad, AgencyQuote,
};
use crate::agents::intermediation::agency::FacilityRetailQuotes;
use crate::agents::intermediation::carriage::{
    direct_facility_room_with_inputs, facility_carriage_room, facility_direct_forecast_with_inputs,
    facility_vehicle_room, quote_carriage_with_inputs, CarriageFaultForecast, CarriageLoad,
    CarriageQuote, CarriageQuoteInputs, FacilityTrip,
};
use crate::agents::intermediation::expected_profit::{
    expected_profit, ExpectedProfit, ProfitForecast, RetailDelivery,
};
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::tax::TaxAmount;
use crate::agents::intermediation::CarriageIntake;
use crate::agents::{
    groups::{KIND_CARRIER, KIND_TRADING_COMPANY},
    AgentTable, GroupTable,
};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::markets::lot_owner_currency;
use crate::economy::settlement::{quote_facility_wholesale, FacilityWholesaleQuote};
use crate::economy::{CurrencyState, MarketStore};
use crate::probe::Counter;
use crate::world::RoadDistances;
use crate::SimContext;
use fes_core::Fx;
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

const ALL: i128 = Fx::ONE_RAW as i128;

/// One in this many `direct_trip` calls is timed in parts (the others only counted).
const TRIP_SAMPLE_EVERY: u64 = 32;

/// Which caller a comparison serves; picks the probe rows and counters it reports under.
#[derive(Clone, Copy)]
enum Site {
    Sale,
    Hiring,
    Opening,
}

/// Probe row labels of the sampled `direct_trip` parts for one caller.
struct TripLabels {
    total_zero: &'static str,
    total_cap: &'static str,
    room_zero: &'static str,
    room_cap: &'static str,
    load_cap: &'static str,
    forecast: &'static str,
    overhead: &'static str,
    pair_cost: &'static str,
    scan_non_direct: &'static str,
    scan_direct: &'static str,
}

macro_rules! trip_labels {
    ($p:literal) => {
        TripLabels {
            total_zero: concat!($p, "/total_zero_capacity"),
            total_cap: concat!($p, "/total_with_capacity"),
            room_zero: concat!($p, "/room_zero_capacity"),
            room_cap: concat!($p, "/room_with_capacity"),
            load_cap: concat!($p, "/load_with_capacity"),
            forecast: concat!($p, "/forecast"),
            overhead: concat!($p, "/timer_overhead"),
            pair_cost: concat!($p, "/timer_pair_cost"),
            scan_non_direct: concat!($p, "/destination_scan_in_non_direct"),
            scan_direct: concat!($p, "/destination_scan_in_direct"),
        }
    };
}

const HIRING_LABELS: TripLabels =
    trip_labels!("queue_facility_hires/lot_loop/plan_direct/direct_trip_sampled");
const SALE_LABELS: TripLabels =
    trip_labels!("facility_remote_sale/best_sale/direct/direct_trip_sampled");
const OPENING_LABELS: TripLabels = trip_labels!("opening_direct/direct_trip_sampled");

impl Site {
    fn labels(self) -> &'static TripLabels {
        match self {
            Site::Hiring => &HIRING_LABELS,
            Site::Sale => &SALE_LABELS,
            Site::Opening => &OPENING_LABELS,
        }
    }

    /// The per-caller call and zero-capacity counters of `direct_trip`.
    fn trip_counters(self) -> (Counter, Counter) {
        match self {
            Site::Hiring => (Counter::DirectTripHiring, Counter::DirectTripHiringZero),
            Site::Sale => (Counter::DirectTripSale, Counter::DirectTripSaleZero),
            Site::Opening => (Counter::DirectTripOpening, Counter::DirectTripOpeningZero),
        }
    }
}

#[cfg(test)]
#[path = "quotes_tests.rs"]
mod tests;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Method {
    Direct { row: i32, destination: i32 },
    Outside(CarriageQuote),
    Agency(AgencyQuote),
    Wholesale(FacilityWholesaleQuote),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Choice {
    pub method: Method,
    pub units: i32,
    gain: ExpectedProfit,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct HireLoad {
    pub load: CarriageLoad,
    pub weeks: i32,
    pub trip_cost: TaxAmount,
    pub outside: Option<CarriageQuote>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct HiringComparison {
    pub hire: Option<(i32, Option<HireLoad>)>,
    pub travel_weeks: Option<i32>,
}

#[derive(Clone, Default)]
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
struct MarketRows {
    automated: Vec<i32>,
    service: Vec<(i32, u8)>,
    wholesale: Vec<i32>,
}

pub(super) struct QuoteInputs {
    pub carriage: CarriageQuoteInputs,
    markets: Vec<MarketRows>,
    destinations: DestinationIndex,
}

impl QuoteInputs {
    /// Inputs for a pass over `lots` at the full quarter horizon.
    pub(super) fn for_lots(ctx: &SimContext, lots: &[FacilityLot]) -> Self {
        let keys = lots.iter().map(|lot| (lot.origin, lot.good));
        Self {
            destinations: DestinationIndex::build(ctx, keys, WEEKS_PER_QUARTER),
            ..Self::new(ctx)
        }
    }

    pub(super) fn new(ctx: &SimContext) -> Self {
        let groups = ctx.world.get::<GroupTable>();
        let rows = ctx.world.get::<AgentTable>();
        let mut markets =
            vec![MarketRows::default(); ctx.world.get::<MarketStore>().market_count()];
        for (row, &node) in rows.node.iter().enumerate() {
            if rows.mode[row] != MODE_AUTOMATED {
                continue;
            }
            let Some(market) = markets.get_mut(node as usize) else {
                continue;
            };
            market.automated.push(row as i32);
            if let Some(kind) = service_kind(ctx, groups, row as i32) {
                market.service.push((row as i32, kind));
            }
        }
        for (buyer, &kind) in groups.kind.iter().enumerate() {
            if kind != KIND_TRADING_COMPANY {
                continue;
            }
            if let Some(market) = markets.get_mut(groups.node[buyer] as usize) {
                market.wholesale.push(buyer as i32);
            }
        }
        Self {
            carriage: CarriageQuoteInputs::new(ctx),
            markets,
            destinations: DestinationIndex::default(),
        }
    }
}

fn service_kind(ctx: &SimContext, groups: &GroupTable, row: i32) -> Option<u8> {
    let group = payroll_employer(&ctx.world, row)?;
    let kind = groups.kind[group as usize];
    matches!(kind, KIND_CARRIER | KIND_TRADING_COMPANY).then_some(kind)
}

impl MarketRows {
    fn at(ctx: &SimContext, origin: i32) -> Self {
        let rows = ctx.world.get::<AgentTable>();
        let groups = ctx.world.get::<GroupTable>();
        let automated: Vec<_> = rows
            .node
            .iter()
            .enumerate()
            .filter(|&(row, &node)| node == origin && rows.mode[row] == MODE_AUTOMATED)
            .map(|(row, _)| row as i32)
            .collect();
        let service = automated
            .iter()
            .filter_map(|&row| service_kind(ctx, groups, row).map(|kind| (row, kind)))
            .collect();
        let wholesale = groups
            .kind
            .iter()
            .enumerate()
            .filter(|&(buyer, &kind)| kind == KIND_TRADING_COMPANY && groups.node[buyer] == origin)
            .map(|(buyer, _)| buyer as i32)
            .collect();
        Self {
            automated,
            service,
            wholesale,
        }
    }
}

struct Comparison<'a> {
    ctx: &'a SimContext,
    retail: &'a FacilityRetailQuotes,
    lot: FacilityLot,
    currency: i32,
    rows: Cow<'a, MarketRows>,
    inputs: Option<&'a CarriageQuoteInputs>,
    indexed: Option<&'a DestinationIndex>,
    scratch: Option<&'a QuoteScratch>,
    outside_quotes: RefCell<BTreeMap<(i32, i32), Option<CarriageQuote>>>,
    local_returns: RefCell<BTreeMap<i32, ExpectedProfit>>,
    destinations: OnceCell<Cow<'a, [i32]>>,
    before_markets: bool,
    horizon: i32,
    site: Site,
    /// Set once the direct-trip loop starts, so the lot's one destination scan is told apart.
    in_direct: std::cell::Cell<bool>,
}

impl<'a> Comparison<'a> {
    fn new(
        ctx: &'a SimContext,
        lot: FacilityLot,
        before_markets: bool,
        retail: &'a FacilityRetailQuotes,
        inputs: Option<&'a QuoteInputs>,
        scratch: Option<&'a QuoteScratch>,
    ) -> Option<Self> {
        let rows = inputs.map_or_else(
            || Cow::Owned(MarketRows::at(ctx, lot.origin)),
            |inputs| Cow::Borrowed(&inputs.markets[lot.origin as usize]),
        );
        Some(Self {
            ctx,
            retail,
            lot,
            currency: lot_owner_currency(&ctx.world, ctx.services.get(), lot.fill.owner)?,
            rows,
            inputs: inputs.map(|inputs| &inputs.carriage),
            indexed: inputs.map(|inputs| &inputs.destinations),
            scratch,
            outside_quotes: RefCell::default(),
            local_returns: RefCell::default(),
            destinations: OnceCell::new(),
            before_markets,
            horizon: WEEKS_PER_QUARTER,
            site: Site::Sale,
            in_direct: std::cell::Cell::new(false),
        })
    }

    fn unit_value(&self, destination: i32) -> Option<i64> {
        let fresh = || {
            let markets = self.ctx.world.get::<MarketStore>();
            let cell = markets.try_find_cell(destination as usize, self.lot.good)?;
            let market_currency = crate::world::node_currency(self.ctx.services.get(), destination);
            let price = match crate::agents::demand_forecast::wholesale_retail(
                self.ctx,
                destination as usize,
                cell,
            ) {
                crate::agents::demand_forecast::RetailPrice::Anchor(p)
                | crate::agents::demand_forecast::RetailPrice::Observed(p) => p,
            };
            Some(self.ctx.world.get::<CurrencyState>().convert(
                price,
                market_currency as usize,
                self.currency as usize,
            ))
        };
        match self.scratch {
            Some(scratch) => scratch.unit_value((destination, self.lot.good, self.currency), fresh),
            None => fresh(),
        }
    }

    fn load(&self, destination: i32, units: i32) -> Option<CarriageLoad> {
        let unit_value = self.unit_value(destination)?;
        Some(CarriageLoad {
            shipper: self.lot.fill.owner,
            source_holder: self.lot.holder(),
            origin: self.lot.origin,
            destination,
            intake: CarriageIntake::MarketShelf,
            good: self.lot.good,
            units,
            unit_value,
            latest_deadline: self.ctx.turn() + self.horizon - 1,
        })
    }

    // A staged lot has one origin, good and horizon. Only the load and
    // feasibility vary by vehicle. Keep market order for equal returns.
    fn destinations(&self) -> impl Iterator<Item = i32> + '_ {
        self.destinations
            .get_or_init(|| {
                let lot = self.lot;
                if let Some(list) = self
                    .indexed
                    .and_then(|index| index.get(lot.origin, lot.good, self.horizon))
                {
                    #[cfg(feature = "testing")]
                    assert!(
                        self.scan_destinations().eq(list.iter().copied()),
                        "stale destinations from {} for good {}",
                        lot.origin,
                        lot.good
                    );
                    return Cow::Borrowed(list);
                }
                let probe = self.ctx.world.probe();
                let labels = self.site.labels();
                let label = if self.in_direct.get() {
                    labels.scan_direct
                } else {
                    labels.scan_non_direct
                };
                probe.time(label, || self.scan_destinations().collect())
            })
            .iter()
            .copied()
    }

    /// How many distinct destinations the lot's comparison used (0 if it never asked).
    fn scanned_destinations(&self) -> usize {
        self.destinations.get().map_or(0, |list| list.len())
    }

    fn scan_destinations(&self) -> impl Iterator<Item = i32> + '_ {
        destinations::scan(self.ctx, self.lot.origin, self.lot.good, self.horizon)
    }

    fn retail(&self, units: i32, delivery: RetailDelivery) -> ExpectedProfit {
        let lot = self.lot;
        self.retail
            .proceeds_before(self.ctx, lot.cell, lot.fill, units, delivery, self.horizon)
    }

    fn local(&self, units: i32) -> ExpectedProfit {
        let proceeds = || {
            self.retail(
                units,
                RetailDelivery {
                    market: self.lot.origin,
                    weeks: i32::from(!self.before_markets),
                    surviving_share: ALL,
                    freight: TaxAmount::default(),
                },
            )
        };
        *self
            .local_returns
            .borrow_mut()
            .entry(units)
            .or_insert_with(proceeds)
    }

    fn outside(&self, load: CarriageLoad) -> Option<CarriageQuote> {
        let quote = || {
            self.rows
                .service
                .iter()
                .filter_map(|&(row, _)| {
                    quote_carriage_with_inputs(
                        self.ctx,
                        load,
                        row,
                        CarriageFaultForecast::default(),
                        self.inputs,
                    )
                })
                .min_by_key(|quote| {
                    (
                        quote.order().freight,
                        quote.order().carrier,
                        quote.order().row,
                    )
                })
        };
        self.outside_quotes
            .borrow_mut()
            .entry((load.destination, load.units))
            .or_insert_with(quote)
            .clone()
    }

    fn non_direct(&self, best: &mut Option<Choice>) {
        let ctx = self.ctx;
        let lot = self.lot;
        for &buyer in &self.rows.wholesale {
            if let Some(quote) = quote_facility_wholesale(
                ctx,
                lot.cell,
                lot.fill.owner,
                lot.fill.sequence,
                lot.fill.units,
                buyer,
            ) {
                let units = quote.units;
                let receipt = expected_profit(
                    ProfitForecast {
                        revenue: TaxAmount::from_coins(quote.net),
                        ..ProfitForecast::default()
                    },
                    0,
                    ExpectedProfit::ZERO,
                );
                self.consider(best, Method::Wholesale(quote), units, receipt);
            }
        }
        for &(row, _) in self
            .rows
            .service
            .iter()
            .filter(|&&(_, kind)| kind == KIND_TRADING_COMPANY)
        {
            let load = AgencyLoad {
                consignor: lot.fill.owner,
                source_holder: lot.holder(),
                origin: lot.origin,
                good: lot.good,
                units: lot.fill.units,
            };
            if let Some(quote) = quote_agency_with_inputs(
                ctx,
                load,
                row,
                self.inputs,
                self.inputs.map(|_| self.retail),
            ) {
                let units = quote.agreement().units;
                let receipt = quote.facility_return();
                self.consider(best, Method::Agency(quote), units, receipt);
            }
        }
        if !self.rows.service.is_empty() {
            for destination in self.destinations() {
                self.outside_sales(destination, best);
            }
        }
    }

    fn outside_sales(&self, destination: i32, best: &mut Option<Choice>) {
        let Some(mut load) = self.load(destination, self.lot.fill.units) else {
            return;
        };
        let sizes: BTreeSet<_> = self
            .rows
            .service
            .iter()
            .map(|&(row, _)| {
                facility_carriage_room(self.ctx, load, row, self.inputs).min(self.lot.fill.units)
            })
            .filter(|&units| units > 0)
            .collect();
        for units in sizes {
            load.units = units;
            let Some(quote) = self.outside(load) else {
                continue;
            };
            let Some(delivery) = quote.facility_delivery(self.ctx, self.inputs) else {
                continue;
            };
            let receipt = self.retail(units, delivery);
            self.consider(best, Method::Outside(quote), units, receipt);
        }
    }

    fn direct(
        &self,
        row: i32,
        destination: i32,
        employed: bool,
    ) -> Option<(HireLoad, ExpectedProfit)> {
        let (load, trip) = self.direct_trip(row, destination, employed)?;
        self.compare_direct(load, trip)
    }

    fn compare_direct(
        &self,
        load: CarriageLoad,
        trip: FacilityTrip,
    ) -> Option<(HireLoad, ExpectedProfit)> {
        let FacilityTrip {
            delivery,
            quarter_cost,
            opening_cost,
            ..
        } = trip;
        let outside = self.outside(load);
        if outside
            .as_ref()
            .is_some_and(|q| quarter_cost.raw() > TaxAmount::from_coins(q.order().freight).raw())
        {
            return None;
        }
        let receipt = self.retail(load.units, delivery);
        Some((
            HireLoad {
                load,
                weeks: delivery.weeks,
                trip_cost: opening_cost,
                outside,
            },
            receipt,
        ))
    }

    fn direct_trip(
        &self,
        row: i32,
        destination: i32,
        employed: bool,
    ) -> Option<(CarriageLoad, FacilityTrip)> {
        let ctx = self.ctx;
        let probe = ctx.world.probe();
        let sampled = probe.sample(Counter::DirectTrip, TRIP_SAMPLE_EVERY);
        let labels = self.site.labels();
        let total = if sampled {
            probe.timer()
        } else {
            Default::default()
        };
        if sampled {
            let pair = probe.timer();
            let overhead = probe.timer();
            probe.stop(labels.overhead, overhead);
            probe.stop(labels.pair_cost, pair);
        }
        let lot = self.lot;
        let room = if sampled {
            probe.timer()
        } else {
            Default::default()
        };
        let cap = if let Some(scratch) = self.scratch {
            scratch.room(
                ctx,
                row,
                employed.then_some(lot.facility),
                lot.origin,
                destination,
                lot.good,
                self.inputs,
            )
        } else if employed {
            direct_facility_room_with_inputs(
                ctx,
                row,
                lot.facility,
                lot.origin,
                destination,
                lot.good,
                self.inputs,
            )
        } else {
            self.inputs.map_or_else(
                || facility_vehicle_room(ctx, row, lot.origin, destination, lot.good),
                |inputs| inputs.facility_vehicle_room(ctx, row, lot.origin, destination, lot.good),
            )
        };
        let zero = cap <= 0;
        if sampled {
            probe.stop(
                if zero {
                    labels.room_zero
                } else {
                    labels.room_cap
                },
                room,
            );
        }
        let units = lot.fill.units.min(cap);
        let (calls, zeros) = self.site.trip_counters();
        probe.count(calls, 1);
        probe.count(zeros, u64::from(zero));
        probe.count(Counter::DirectTripZeroCapacity, u64::from(zero));
        if units <= 0 {
            if sampled {
                probe.stop(
                    if zero {
                        labels.total_zero
                    } else {
                        labels.total_cap
                    },
                    total,
                );
            }
            return None;
        }
        let mark = if sampled {
            probe.timer()
        } else {
            Default::default()
        };
        let load = self.load(destination, units);
        if sampled {
            probe.stop(labels.load_cap, mark);
        }
        let result = load.and_then(|load| {
            let mark = if sampled {
                probe.timer()
            } else {
                Default::default()
            };
            let trip = facility_direct_forecast_with_inputs(ctx, load, row, lot.group, self.inputs);
            if sampled {
                probe.stop(labels.forecast, mark);
            }
            Some((load, trip?))
        });
        if sampled {
            probe.stop(
                if zero {
                    labels.total_zero
                } else {
                    labels.total_cap
                },
                total,
            );
        }
        result
    }

    fn consider(
        &self,
        best: &mut Option<Choice>,
        method: Method,
        units: i32,
        receipt: ExpectedProfit,
    ) {
        let gain = receipt.net_of(self.local(units));
        if gain <= ExpectedProfit::ZERO {
            return;
        }
        let candidate = Choice {
            gain,
            method,
            units,
        };
        if best
            .as_ref()
            .is_none_or(|current| candidate.precedes(current))
        {
            *best = Some(candidate);
        }
    }
}

/// Reprice real output of an already hired opening row against the remaining quarter.
pub(super) fn opening_direct(
    ctx: &SimContext,
    lot: FacilityLot,
    row: i32,
    retail: &FacilityRetailQuotes,
    inputs: Option<&QuoteInputs>,
) -> Option<Choice> {
    let mut comparison = Comparison::new(ctx, lot, false, retail, inputs, None)?;
    comparison.horizon = WEEKS_PER_QUARTER - ctx.turn();
    comparison.site = Site::Opening;
    ctx.world.probe().count(Counter::OpeningDirectLots, 1);
    let mut best = None;
    for destination in comparison.scan_destinations() {
        ctx.world
            .probe()
            .count(Counter::OpeningDirectDestinations, 1);
        let Some((load, trip)) = comparison.direct_trip(row, destination, true) else {
            continue;
        };
        if comparison.outside(load).is_some_and(|quote| {
            trip.variable_cost.raw() > TaxAmount::from_coins(quote.order().freight).raw()
        }) {
            continue;
        }
        let receipt = comparison.retail(load.units, trip.variable_delivery());
        comparison.consider(
            &mut best,
            Method::Direct { row, destination },
            load.units,
            receipt,
        );
    }
    best
}

impl Choice {
    fn precedes(&self, current: &Self) -> bool {
        if self.gain != current.gain {
            return self.gain > current.gain;
        }
        match (&self.method, &current.method) {
            (Method::Direct { .. }, Method::Outside(_)) => true,
            (Method::Outside(a), Method::Outside(b)) => {
                (a.order().freight, a.order().carrier, a.order().row)
                    < (b.order().freight, b.order().carrier, b.order().row)
            }
            _ => false,
        }
    }
}

pub(super) fn best_sale(
    ctx: &SimContext,
    lot: FacilityLot,
    retail: &FacilityRetailQuotes,
    inputs: Option<&QuoteInputs>,
    scratch: Option<&QuoteScratch>,
) -> Option<Choice> {
    let comparison = Comparison::new(ctx, lot, false, retail, inputs, scratch)?;
    let mut best = None;
    let probe = ctx.world.probe();
    probe.time("facility_remote_sale/non_direct", || {
        comparison.non_direct(&mut best)
    });
    probe.count(Counter::BestSaleLots, 1);
    comparison.in_direct.set(true);
    let mark = probe.timer();
    for &row in &comparison.rows.automated {
        if lot.group < 0 || payroll_employer(&ctx.world, row) != Some(lot.group) {
            continue;
        }
        for destination in comparison.destinations() {
            probe.count(Counter::BestSaleDestinations, 1);
            if let Some((hire, receipt)) = comparison.direct(row, destination, true) {
                comparison.consider(
                    &mut best,
                    Method::Direct { row, destination },
                    hire.load.units,
                    receipt,
                );
            }
        }
    }
    probe.stop("facility_remote_sale/direct", mark);
    best
}

pub(super) fn plan_direct(
    ctx: &SimContext,
    lot: FacilityLot,
    assigned: &BTreeSet<i32>,
    retail: &FacilityRetailQuotes,
    inputs: Option<&QuoteInputs>,
    scratch: Option<&QuoteScratch>,
) -> Option<HiringComparison> {
    let probe = ctx.world.probe();
    probe.count(Counter::PlanDirectLots, 1);
    let mark = probe.timer();
    let comparison = Comparison::new(ctx, lot, true, retail, inputs, scratch);
    probe.stop(
        "queue_facility_hires/lot_loop/plan_direct/comparison_new",
        mark,
    );
    let mut comparison = comparison?;
    comparison.site = Site::Hiring;
    let comparison = comparison;
    let rows = comparison.rows.automated.len();
    probe.count(Counter::PlanDirectRows, rows as u64);
    let mut incumbent = None;
    probe.time(
        "queue_facility_hires/lot_loop/plan_direct/non_direct",
        || comparison.non_direct(&mut incumbent),
    );
    let mut employed_choice = None;
    let mut new_choice = None;
    let agents = ctx.world.get::<AgentTable>();
    let hurdle = incumbent.as_ref().map_or(ExpectedProfit::ZERO, |c| c.gain);
    let ties = incumbent
        .as_ref()
        .is_some_and(|c| matches!(c.method, Method::Outside(_)));
    let mut compared: Option<(ExpectedProfit, i32)> = None;
    comparison.in_direct.set(true);
    let rows_loop = probe.timer();
    for &row in &comparison.rows.automated {
        let row_mark = probe.timer();
        let employer = payroll_employer(&ctx.world, row);
        let employed = employer == Some(lot.group);
        if agents.owner[row as usize] != super::super::OWNER_NPC
            || (ctx.turn() == 0 && agents.group[row as usize] != lot.group)
            || employer.is_some_and(|id| id != lot.group)
        {
            probe.stop(
                "queue_facility_hires/lot_loop/plan_direct/row_skipped",
                row_mark,
            );
            continue;
        }
        let mut row_destinations = 0u64;
        let mut row_capacity = false;
        let choice = if employed {
            &mut employed_choice
        } else {
            &mut new_choice
        };
        for destination in comparison.destinations() {
            probe.count(Counter::PlanDirectDestinations, 1);
            row_destinations += 1;
            let Some((load, trip)) = comparison.direct_trip(row, destination, employed) else {
                continue;
            };
            row_capacity = true;
            let mark = probe.timer();
            let local = comparison.local(load.units);
            let market_gain = comparison
                .retail(load.units, trip.variable_delivery())
                .net_of(local);
            probe.stop(
                "queue_facility_hires/lot_loop/plan_direct/market_gain",
                mark,
            );
            if market_gain > ExpectedProfit::ZERO
                && compared.is_none_or(|(gain, _)| market_gain > gain)
            {
                compared = Some((market_gain, trip.delivery.weeks - 1));
            }
            if assigned.contains(&row) {
                continue;
            }
            let mark = probe.timer();
            let compared_direct = comparison.compare_direct(load, trip);
            probe.stop(
                "queue_facility_hires/lot_loop/plan_direct/compare_direct",
                mark,
            );
            let Some((hire, receipt)) = compared_direct else {
                continue;
            };
            let gain = receipt.net_of(local);
            if gain > ExpectedProfit::ZERO
                && (gain > hurdle || ties && gain == hurdle)
                && choice.as_ref().is_none_or(|&(value, _, _)| gain > value)
            {
                *choice = Some((gain, row, hire));
            }
        }
        if row_capacity {
            probe.stop(
                "queue_facility_hires/lot_loop/plan_direct/row_with_capacity",
                row_mark,
            );
        } else {
            probe.count(Counter::PlanDirectRowsZero, 1);
            probe.count(Counter::PlanDirectZeroRowDestinations, row_destinations);
            probe.stop(
                "queue_facility_hires/lot_loop/plan_direct/row_zero_capacity",
                row_mark,
            );
        }
    }
    probe.stop(
        "queue_facility_hires/lot_loop/plan_direct/rows_loop",
        rows_loop,
    );
    probe.count(
        Counter::PlanDirectLotDestinations,
        comparison.scanned_destinations() as u64,
    );
    let choice = employed_choice.or(new_choice);
    let travel_weeks =
        choice
            .as_ref()
            .map(|(_, _, trip)| trip.weeks - 1)
            .or_else(|| match incumbent.map(|choice| choice.method) {
                Some(Method::Outside(quote)) => ctx
                    .services
                    .get::<RoadDistances>()
                    .turns(lot.origin, quote.order().destination),
                _ => compared.map(|(_, weeks)| weeks),
            });
    Some(HiringComparison {
        hire: choice.map(|(_, row, hire)| {
            (
                row,
                (payroll_employer(&ctx.world, row) != Some(lot.group)).then_some(hire),
            )
        }),
        travel_weeks,
    })
}
