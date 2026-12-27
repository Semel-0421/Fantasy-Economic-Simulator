//! Comparable funded returns for one facility-titled lot.
use super::destinations::{self, DestinationIndex};
use super::scratch::{OutletKey, QuoteScratch, ServiceRooms, ShelfQuotes};
use super::FacilityLot;
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::intermediation::agency::offer::{
    quote_agency_with_inputs, AgencyLoad, AgencyQuote, OriginLists,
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
use crate::probe::{Counter, Mark};
use crate::world::RoadDistances;
use crate::SimContext;
use fes_core::Fx;
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;
use std::sync::Arc;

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

/// Probe row labels of the sampled parts of `non_direct`: wholesale, agency, outside carriers.
type NonDirectLabels = [&'static str; 3];

macro_rules! non_direct_labels {
    ($p:literal) => {
        [
            concat!($p, "/wholesale"),
            concat!($p, "/agency"),
            concat!($p, "/outside"),
        ]
    };
}

impl Site {
    fn non_direct_labels(self) -> &'static NonDirectLabels {
        const HIRING: NonDirectLabels =
            non_direct_labels!("queue_facility_hires/lot_loop/plan_direct/non_direct_sampled");
        const SALE: NonDirectLabels = non_direct_labels!("facility_remote_sale/non_direct_sampled");
        const OPENING: NonDirectLabels = non_direct_labels!("opening_direct/non_direct_sampled");
        match self {
            Site::Hiring => &HIRING,
            Site::Sale => &SALE,
            Site::Opening => &OPENING,
        }
    }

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

pub(super) mod hiring;
mod sale;
#[cfg(test)]
#[path = "quotes_tests.rs"]
mod tests;

#[cfg(test)]
pub(super) use hiring::plan_direct;
pub(super) use hiring::{DirectSurvey, HireEvaluator};
pub(super) use sale::SaleEvaluator;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HireLoad {
    pub load: CarriageLoad,
    pub weeks: i32,
    pub trip_cost: TaxAmount,
    pub outside: Option<CarriageQuote>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HiringComparison {
    pub hire: Option<(i32, Option<HireLoad>)>,
    pub travel_weeks: Option<i32>,
    /// The units the row carries; 0 for a lot that takes no row.
    pub units: i32,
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
        Self::at_horizon(ctx, lots, WEEKS_PER_QUARTER)
    }

    pub(super) fn at_horizon<'a>(
        ctx: &SimContext,
        lots: impl IntoIterator<Item = &'a FacilityLot>,
        horizon: i32,
    ) -> Self {
        let keys = lots.into_iter().map(|lot| (lot.origin, lot.good));
        Self {
            destinations: DestinationIndex::build(ctx, keys, horizon),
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

/// The rows of a pass that never change inside it; several evaluators read them at once.
#[derive(Clone, Copy)]
pub(super) struct PassRows<'a> {
    markets: &'a [MarketRows],
    destinations: &'a DestinationIndex,
}

/// `PassRows` with the carriage inputs of one evaluator.
#[derive(Clone, Copy)]
pub(super) struct QuoteView<'a> {
    carriage: &'a CarriageQuoteInputs,
    rows: PassRows<'a>,
}

impl<'a> PassRows<'a> {
    pub(super) fn with(self, carriage: &'a CarriageQuoteInputs) -> QuoteView<'a> {
        QuoteView {
            carriage,
            rows: self,
        }
    }
}

impl QuoteInputs {
    pub(super) fn rows(&self) -> PassRows<'_> {
        PassRows {
            markets: &self.markets,
            destinations: &self.destinations,
        }
    }
}

impl<'a> From<&'a QuoteInputs> for QuoteView<'a> {
    fn from(inputs: &'a QuoteInputs) -> Self {
        inputs.rows().with(&inputs.carriage)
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
    /// Used without a scratch.
    own_quotes: ShelfQuotes,
    local_returns: RefCell<BTreeMap<i32, ExpectedProfit>>,
    destinations: OnceCell<Cow<'a, [i32]>>,
    outlets: OnceCell<Arc<[i32]>>,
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
        inputs: Option<impl Into<QuoteView<'a>>>,
        scratch: Option<&'a QuoteScratch>,
    ) -> Option<Self> {
        let inputs: Option<QuoteView<'a>> = inputs.map(Into::into);
        let rows = inputs.map_or_else(
            || Cow::Owned(MarketRows::at(ctx, lot.origin)),
            |inputs| Cow::Borrowed(&inputs.rows.markets[lot.origin as usize]),
        );
        if let Some(scratch) = scratch {
            scratch.shelf.open(lot.facility, lot.cell);
        }
        Some(Self {
            ctx,
            retail,
            lot,
            currency: lot_owner_currency(&ctx.world, ctx.services.get(), lot.fill.owner)?,
            rows,
            inputs: inputs.map(|inputs| inputs.carriage),
            indexed: inputs.map(|inputs| inputs.rows.destinations),
            scratch,
            own_quotes: ShelfQuotes::default(),
            local_returns: RefCell::default(),
            destinations: OnceCell::new(),
            outlets: OnceCell::new(),
            before_markets,
            horizon: WEEKS_PER_QUARTER,
            site: Site::Sale,
            in_direct: std::cell::Cell::new(false),
        })
    }

    fn quotes(&self) -> &ShelfQuotes {
        self.scratch
            .map_or(&self.own_quotes, |scratch| &scratch.shelf)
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
        self.destination_list().iter().copied()
    }

    fn destination_list(&self) -> &[i32] {
        self.destinations.get_or_init(|| {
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
    }

    /// The destinations where some of a load can sell before the horizon ends, in market order.
    /// Anywhere else a load returns nothing and still costs its freight, so it cannot beat a home
    /// sale that never loses. A lot whose home sale can lose keeps every destination.
    fn outlets(&self) -> &[i32] {
        self.outlets.get_or_init(|| {
            let key = self.outlet_key();
            let fresh = || {
                let destinations = self.destinations();
                destinations
                    .filter(|&to| key.all || self.sells(to))
                    .collect()
            };
            self.scratch
                .map_or_else(fresh, |scratch| scratch.outlets(key, fresh))
        })
    }

    /// What the outlets and the outside carriers' rooms toward them read of the lot.
    fn outlet_key(&self) -> OutletKey {
        let FacilityLot {
            origin, good, fill, ..
        } = self.lot;
        let all = self
            .retail
            .can_lose(self.ctx, (origin, good), fill.owner, self.currency);
        OutletKey {
            origin,
            good,
            horizon: self.horizon,
            all,
        }
    }

    fn sells(&self, destination: i32) -> bool {
        let (lot, ctx) = (self.lot, self.ctx);
        let roads = ctx.services.get::<RoadDistances>();
        roads.turns(lot.origin, destination).is_some_and(|weeks| {
            self.retail
                .sells(ctx, (destination, lot.good), weeks.max(1) + 1, self.horizon)
        })
    }

    /// The destinations the trips of the lot skip, because it can gain nothing there.
    #[cfg(any(test, feature = "testing"))]
    fn left_out(&self) -> impl Iterator<Item = i32> + '_ {
        let outlets = self.outlets();
        self.destinations().filter(|to| !outlets.contains(to))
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
        self.quotes().outside((load.destination, load.units), quote)
    }

    fn non_direct(&self, best: &mut Option<Choice>) {
        let ctx = self.ctx;
        let lot = self.lot;
        // One lot in `TRIP_SAMPLE_EVERY` is timed in parts (the others only counted).
        let probe = ctx.world.probe();
        let sampled = probe.sample(Counter::NonDirectCalls, TRIP_SAMPLE_EVERY);
        let [wholesale, agency, outside] = self.site.non_direct_labels();
        let part = || {
            if sampled {
                probe.timer()
            } else {
                Default::default()
            }
        };
        let end = |label, mark| {
            if sampled {
                probe.stop(label, mark);
            }
        };
        let mark = part();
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
                self.consider(best, || Method::Wholesale(quote), units, receipt);
            }
        }
        end(wholesale, mark);
        let mark = part();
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
                Some(self.origin_lists()),
            ) {
                let units = quote.agreement().units;
                let receipt = quote.facility_return();
                self.consider(best, || Method::Agency(quote), units, receipt);
            }
        }
        end(agency, mark);
        let mark = part();
        if !self.rows.service.is_empty() {
            self.outside_sales(best);
        }
        end(outside, mark);
    }

    fn origin_lists(&self) -> OriginLists<'_> {
        OriginLists {
            automated: &self.rows.automated,
            destinations: self.destination_list(),
            weeks: self.horizon - 1,
        }
    }

    /// Every distinct load size the outside carriers have room for, in ascending order.
    fn outside_sales(&self, best: &mut Option<Choice>) {
        let mut previous = None;
        for &(destination, room) in &*self.service_rooms() {
            let units = room.min(self.lot.fill.units);
            if previous.replace((destination, units)) == Some((destination, units)) {
                continue;
            }
            let Some(receipt) = self.outside_return(destination, units) else {
                continue;
            };
            let quote = || {
                let load = self.load(destination, units);
                Method::Outside(
                    load.and_then(|load| self.outside(load))
                        .expect("a priced quote"),
                )
            };
            self.consider(best, quote, units, receipt);
        }
        #[cfg(feature = "testing")]
        self.assert_outside_gains_nothing_elsewhere();
    }

    /// No outside load toward a destination that is no outlet gains the lot anything.
    #[cfg(feature = "testing")]
    fn assert_outside_gains_nothing_elsewhere(&self) {
        let units = self.lot.fill.units;
        for load in self.left_out().filter_map(|to| self.load(to, units)) {
            for &(row, _) in &self.rows.service {
                let room = facility_carriage_room(self.ctx, load, row, self.inputs);
                let units = room.min(load.units);
                let receipt = (units > 0).then(|| self.outside_return(load.destination, units));
                let gain = receipt.flatten().map(|it| it.net_of(self.local(units)));
                assert!(
                    gain <= Some(ExpectedProfit::ZERO),
                    "{units} to {}",
                    load.destination
                );
            }
        }
    }

    fn outside_return(&self, destination: i32, units: i32) -> Option<ExpectedProfit> {
        self.quotes().outside_return((destination, units), || {
            let quote = self.outside(self.load(destination, units)?)?;
            let delivery = quote.facility_delivery(self.ctx, self.inputs)?;
            Some(self.retail(units, delivery))
        })
    }

    /// The rooms of the origin's outside carriers toward the lot's outlets.
    fn service_rooms(&self) -> ServiceRooms {
        let fresh = || {
            let mut rooms = Vec::new();
            let units = self.lot.fill.units;
            let loads = self.outlets().iter().filter_map(|&to| self.load(to, units));
            for load in loads {
                let from = rooms.len();
                let service = self.rows.service.iter();
                rooms.extend(
                    service
                        .map(|&(row, _)| facility_carriage_room(self.ctx, load, row, self.inputs))
                        .filter(|&room| room > 0)
                        .map(|room| (load.destination, room)),
                );
                rooms[from..].sort_unstable();
            }
            rooms.dedup();
            rooms.into()
        };
        match self.scratch {
            Some(scratch) => scratch.service_rooms(self.outlet_key(), fresh),
            None => fresh(),
        }
    }

    fn direct(
        &self,
        row: i32,
        destination: i32,
        employed: bool,
    ) -> Option<(HireLoad, ExpectedProfit)> {
        let (load, trip) = self.direct_trip(row, destination, employed)?;
        self.priced_direct(row, load, trip)
    }

    /// `compare_direct`, once for equal loads of the shelf on a row.
    fn priced_direct(
        &self,
        row: i32,
        load: CarriageLoad,
        trip: FacilityTrip,
    ) -> Option<(HireLoad, ExpectedProfit)> {
        self.quotes()
            .direct((row, load.destination, load.units), || {
                self.compare_direct(load, trip)
            })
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
        let total = self.sampled_timer(sampled);
        if sampled {
            let pair = probe.timer();
            let overhead = probe.timer();
            probe.stop(labels.overhead, overhead);
            probe.stop(labels.pair_cost, pair);
        }
        let lot = self.lot;
        let room = self.sampled_timer(sampled);
        let cap = self.trip_room(row, destination, employed);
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
            self.stop_total(sampled, zero, total);
            return None;
        }
        let result = self.quotes().trip((row, destination, units), || {
            let mark = self.sampled_timer(sampled);
            let load = self.load(destination, units);
            if sampled {
                probe.stop(labels.load_cap, mark);
            }
            let load = load?;
            let mark = self.sampled_timer(sampled);
            let trip = facility_direct_forecast_with_inputs(ctx, load, row, lot.group, self.inputs);
            if sampled {
                probe.stop(labels.forecast, mark);
            }
            Some((load, trip?))
        });
        self.stop_total(sampled, zero, total);
        result
    }

    fn sampled_timer(&self, sampled: bool) -> Mark {
        if sampled {
            self.ctx.world.probe().timer()
        } else {
            Default::default()
        }
    }

    fn stop_total(&self, sampled: bool, zero: bool, total: Mark) {
        if sampled {
            let labels = self.site.labels();
            let label = if zero {
                labels.total_zero
            } else {
                labels.total_cap
            };
            self.ctx.world.probe().stop(label, total);
        }
    }

    fn trip_room(&self, row: i32, destination: i32, employed: bool) -> i32 {
        let ctx = self.ctx;
        let lot = self.lot;
        if let Some(scratch) = self.scratch {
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
        }
    }

    fn consider(
        &self,
        best: &mut Option<Choice>,
        method: impl FnOnce() -> Method,
        units: i32,
        receipt: ExpectedProfit,
    ) {
        let gain = receipt.net_of(self.local(units));
        if gain <= ExpectedProfit::ZERO || best.as_ref().is_some_and(|best| gain < best.gain) {
            return;
        }
        let candidate = Choice {
            gain,
            method: method(),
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
    for destination in comparison.destinations() {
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
            || Method::Direct { row, destination },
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

/// The sale pass's comparison of a lot staged in the cargo table; the reference its surveys
/// are checked against.
#[cfg(any(test, feature = "testing"))]
pub(super) fn best_sale(
    ctx: &SimContext,
    lot: FacilityLot,
    retail: &FacilityRetailQuotes,
    inputs: Option<&QuoteInputs>,
    scratch: Option<&QuoteScratch>,
) -> Option<Choice> {
    Comparison::new(ctx, lot, false, retail, inputs, scratch)?.best_sale()
}

impl Comparison<'_> {
    /// The lot's best sale: its other sales, then direct trips on the rows its group employs.
    fn best_sale(&self) -> Option<Choice> {
        let ctx = self.ctx;
        let lot = self.lot;
        let mut best = None;
        let probe = ctx.world.probe();
        probe.time("facility_remote_sale/non_direct", || {
            self.non_direct(&mut best)
        });
        probe.count(Counter::BestSaleLots, 1);
        self.in_direct.set(true);
        let mark = probe.timer();
        if lot.group >= 0 {
            match self.scratch {
                Some(scratch) => scratch.employed_rows(
                    (lot.origin, lot.group),
                    || self.employed_rows(),
                    |rows, built| {
                        probe.count(Counter::SaleEmployedRowListsBuilt, u64::from(built));
                        self.direct_sales(rows, &mut best);
                    },
                ),
                None => self.direct_sales(&self.employed_rows(), &mut best),
            }
        }
        probe.stop("facility_remote_sale/direct", mark);
        best
    }

    /// Direct trips on `rows`, which the lot's group employs, in row and destination order.
    fn direct_sales(&self, rows: &[i32], best: &mut Option<Choice>) {
        let probe = self.ctx.world.probe();
        let trips = rows.iter().flat_map(|&row| {
            self.outlets()
                .iter()
                .map(move |&destination| (row, destination))
        });
        for (row, destination) in trips {
            probe.count(Counter::BestSaleDestinations, 1);
            let Some((hire, receipt)) = self.direct(row, destination, true) else {
                continue;
            };
            self.consider(
                best,
                || Method::Direct { row, destination },
                hire.load.units,
                receipt,
            );
        }
        #[cfg(feature = "testing")]
        self.assert_direct_gains_nothing_elsewhere(rows);
    }

    /// No direct trip toward a destination that is no outlet gains the lot anything.
    #[cfg(feature = "testing")]
    fn assert_direct_gains_nothing_elsewhere(&self, rows: &[i32]) {
        for destination in self.left_out() {
            let trip = |&row: &i32| self.direct(row, destination, true);
            for (hire, receipt) in rows.iter().filter_map(trip) {
                let units = hire.load.units;
                let gain = receipt.net_of(self.local(units));
                assert!(gain <= ExpectedProfit::ZERO, "{units} to {destination}");
            }
        }
    }

    /// The origin's automated rows the lot's group employs, in row order.
    fn employed_rows(&self) -> Vec<i32> {
        let (ctx, group) = (self.ctx, self.lot.group);
        self.rows
            .automated
            .iter()
            .copied()
            .filter(|&row| payroll_employer(&ctx.world, row) == Some(group))
            .collect()
    }
}
