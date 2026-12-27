//! Which carrying row, if any, a facility lot's group should take on for the quarter.
//!
//! A lot's comparison reads the rows other lots took only to leave those rows out. So a lot can
//! be surveyed before the earlier lots are decided: the survey keeps each row's best trip, and
//! `DirectSurvey::decide` picks among the rows still free. A strict maximum over trips in row
//! order names the same trip whether or not it is first taken row by row.
use super::super::scratch::RowLoads;
#[cfg(test)]
use super::QuoteInputs;
use super::{
    CarriageLoad, Choice, Comparison, FacilityLot, FacilityTrip, HireLoad, HiringComparison,
    Method, PassRows, QuoteScratch, QuoteView, Site,
};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::intermediation::agency::FacilityRetailQuotes;
use crate::agents::intermediation::carriage::CarriageQuoteInputs;
use crate::agents::intermediation::expected_profit::ExpectedProfit;
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::AgentTable;
use crate::probe::Counter;
use crate::type_map::IntMap;
use crate::world::RoadDistances;
use crate::SimContext;
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// Takes the direct trips of one lot that beat its other sales, in row and destination order.
trait DirectOffers {
    /// A row whose trips are compared with the market but never offered.
    fn skips(&self, row: i32) -> bool;
    fn offer(&mut self, offer: RowBest);
}

/// The best trip of one row for one lot.
#[derive(Debug, PartialEq, Eq)]
struct RowBest {
    row: i32,
    /// The lot's group already employs the row.
    employed: bool,
    gain: ExpectedProfit,
    hire: HireLoad,
}

/// The load compared for a lot that takes no row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct OtherLoad {
    weeks: Option<i32>,
    units: i32,
}

/// The first trip of the greatest gain among the rows nobody took; an employed row goes first.
struct Chosen<'a> {
    assigned: &'a BTreeSet<i32>,
    employed: Option<RowBest>,
    new: Option<RowBest>,
}

impl<'a> Chosen<'a> {
    fn new(assigned: &'a BTreeSet<i32>) -> Self {
        Self {
            assigned,
            employed: None,
            new: None,
        }
    }

    /// `otherwise` is the load of a lot that takes no row.
    fn finish(self, otherwise: OtherLoad) -> HiringComparison {
        let choice = self.employed.or(self.new);
        HiringComparison {
            units: choice
                .as_ref()
                .map_or(otherwise.units, |best| best.hire.load.units),
            travel_weeks: choice
                .as_ref()
                .map(|best| best.hire.weeks - 1)
                .or(otherwise.weeks),
            hire: choice.map(|best| (best.row, (!best.employed).then_some(best.hire))),
        }
    }
}

impl DirectOffers for Chosen<'_> {
    fn skips(&self, row: i32) -> bool {
        self.assigned.contains(&row)
    }

    fn offer(&mut self, offer: RowBest) {
        let choice = if offer.employed {
            &mut self.employed
        } else {
            &mut self.new
        };
        if choice
            .as_ref()
            .is_none_or(|current| offer.gain > current.gain)
        {
            *choice = Some(offer);
        }
    }
}

/// Every row's first trip of its greatest gain, in row order.
struct RowBests<'a> {
    taken: &'a BTreeSet<i32>,
    rows: Vec<RowBest>,
}

impl DirectOffers for RowBests<'_> {
    fn skips(&self, row: i32) -> bool {
        self.taken.contains(&row)
    }

    fn offer(&mut self, offer: RowBest) {
        match self.rows.last_mut() {
            Some(best) if best.row == offer.row => {
                if offer.gain > best.gain {
                    *best = offer;
                }
            }
            _ => self.rows.push(offer),
        }
    }
}

/// One lot's hiring comparison with the choice among its rows left open.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::agents::facilities::remote_sale) struct DirectSurvey {
    rows: Vec<RowBest>,
    otherwise: OtherLoad,
}

impl DirectSurvey {
    /// True when a row in `assigned` held one of the surveyed trips.
    pub(in crate::agents::facilities::remote_sale) fn lost_a_row(
        &self,
        assigned: &BTreeSet<i32>,
    ) -> bool {
        self.rows.iter().any(|best| assigned.contains(&best.row))
    }

    /// The comparison `plan_direct` makes when the rows in `assigned` are taken. The survey must
    /// have left out no row outside `assigned`.
    pub(in crate::agents::facilities::remote_sale) fn decide(
        self,
        assigned: &BTreeSet<i32>,
    ) -> HiringComparison {
        let mut chosen = Chosen::new(assigned);
        for best in self.rows {
            if !chosen.skips(best.row) {
                chosen.offer(best);
            }
        }
        chosen.finish(self.otherwise)
    }
}

/// What the lot's other sales set for a direct trip to beat.
struct Bar {
    hurdle: ExpectedProfit,
    ties: bool,
}

impl Bar {
    fn of(incumbent: Option<&Choice>) -> Self {
        Self {
            hurdle: incumbent.map_or(ExpectedProfit::ZERO, |choice| choice.gain),
            ties: incumbent.is_some_and(|choice| matches!(choice.method, Method::Outside(_))),
        }
    }

    fn passes(&self, gain: ExpectedProfit) -> bool {
        gain > ExpectedProfit::ZERO && (gain > self.hurdle || self.ties && gain == self.hurdle)
    }
}

/// The best market gain of any direct trip, with its travel weeks and units.
type Compared = Option<(ExpectedProfit, (i32, i32))>;

/// One load size a row can carry for the lots of a shelf, with its best trips. The lot's place in
/// the queue moves the home sale of a load, equally for every trip of that size, so which trip of
/// a size is best is the same for every lot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::agents::facilities::remote_sale) struct LoadTrips {
    units: i32,
    /// Its travel weeks and units.
    market: BestTrip<(i32, i32)>,
    /// The best trip priced for a hire; `None` for a row that takes no offer.
    direct: Option<BestTrip<HireLoad>>,
}

/// The first trip of the greatest return, at its place among the destinations.
#[derive(Clone, Debug, PartialEq, Eq)]
struct BestTrip<T> {
    receipt: ExpectedProfit,
    at: usize,
    trip: T,
}

impl<T> BestTrip<T> {
    /// Trips come by place, so an equal return keeps the earlier one.
    fn keep_better(&mut self, next: Self) {
        if next.receipt > self.receipt {
            *self = next;
        }
    }

    /// The trip of the greatest gain over the home sale of its load; the first place wins a tie.
    fn first_of<'a>(
        trips: impl Iterator<Item = (i32, &'a Self)>,
        local: impl Fn(i32) -> ExpectedProfit,
    ) -> Option<(ExpectedProfit, &'a T)>
    where
        T: 'a,
    {
        trips
            .map(|(units, best)| (best.receipt.net_of(local(units)), best))
            .max_by_key(|&(gain, best)| (gain, Reverse(best.at)))
            .map(|(gain, best)| (gain, &best.trip))
    }
}

impl Comparison<'_> {
    /// Offers the row's best trip; whether any destination had room.
    fn direct_row(
        &self,
        (row, employed): (i32, bool),
        bar: &Bar,
        compared: &mut Compared,
        offers: &mut impl DirectOffers,
    ) -> bool {
        let skips = offers.skips(row);
        let loads = self
            .quotes()
            .row_loads((row, self.lot.fill.units, skips), || {
                self.row_loads(row, employed, skips)
            });
        let local = |units| self.local(units);
        let market = loads.iter().map(|load| (load.units, &load.market));
        let market = BestTrip::first_of(market, local).map(|(gain, &trip)| (gain, trip));
        let direct = loads
            .iter()
            .filter_map(|load| Some((load.units, load.direct.as_ref()?)));
        let direct = BestTrip::first_of(direct, local);
        #[cfg(feature = "testing")]
        self.assert_best_trips((row, employed, skips), market, direct);
        if let Some((gain, trip)) = market {
            if gain > ExpectedProfit::ZERO && compared.is_none_or(|(best, _)| gain > best) {
                *compared = Some((gain, trip));
            }
        }
        if let Some((gain, hire)) = direct.filter(|&(gain, _)| bar.passes(gain)) {
            offers.offer(RowBest {
                row,
                employed,
                gain,
                hire: hire.clone(),
            });
        }
        !loads.is_empty()
    }

    /// The row's best trips by load size, over every destination it has room toward.
    fn row_loads(&self, row: i32, employed: bool, skips: bool) -> RowLoads {
        let probe = self.ctx.world.probe();
        probe.count(Counter::HireRowLoadsBuilt, 1);
        let mut loads: Vec<LoadTrips> = Vec::new();
        for (at, destination) in self.destinations().enumerate() {
            probe.count(Counter::PlanDirectDestinations, 1);
            let Some((load, trip)) = self.direct_trip(row, destination, employed) else {
                continue;
            };
            let units = load.units;
            let market = BestTrip {
                receipt: self.trip_market(row, load, trip),
                at,
                trip: (trip.delivery.weeks - 1, units),
            };
            let direct = (!skips)
                .then(|| self.priced_direct(row, load, trip))
                .flatten()
                .map(|(trip, receipt)| BestTrip { receipt, at, trip });
            match loads.iter_mut().find(|known| known.units == units) {
                Some(known) => {
                    known.market.keep_better(market);
                    match (&mut known.direct, direct) {
                        (Some(best), Some(direct)) => best.keep_better(direct),
                        (best, direct) => *best = best.take().or(direct),
                    }
                }
                None => loads.push(LoadTrips {
                    units,
                    market,
                    direct,
                }),
            }
        }
        loads.into()
    }

    fn trip_market(&self, row: i32, load: CarriageLoad, trip: FacilityTrip) -> ExpectedProfit {
        self.quotes()
            .trip_market((row, load.destination, load.units), || {
                self.retail(load.units, trip.variable_delivery())
            })
    }

    /// The best trips found by comparing each destination's gain for this lot, one after another.
    #[cfg(feature = "testing")]
    fn assert_best_trips(
        &self,
        (row, employed, skips): (i32, bool, bool),
        market: Compared,
        direct: Option<(ExpectedProfit, &HireLoad)>,
    ) {
        let (mut best_market, mut best_direct) = (None, None);
        for destination in self.destinations() {
            let Some((load, trip)) = self.direct_trip(row, destination, employed) else {
                continue;
            };
            let local = self.local(load.units);
            let gain = self.trip_market(row, load, trip).net_of(local);
            if best_market.is_none_or(|(best, _)| gain > best) {
                best_market = Some((gain, (trip.delivery.weeks - 1, load.units)));
            }
            if skips {
                continue;
            }
            let Some((hire, receipt)) = self.priced_direct(row, load, trip) else {
                continue;
            };
            let gain = receipt.net_of(local);
            if best_direct.as_ref().is_none_or(|(best, _)| gain > *best) {
                best_direct = Some((gain, hire));
            }
        }
        assert_eq!(market, best_market, "row {row} market trip");
        let best_direct = best_direct.as_ref().map(|(gain, hire)| (*gain, hire));
        assert_eq!(direct, best_direct, "row {row} direct trip");
    }

    /// Offers the trips of every row the lot's group may take on. A row that `screen` knows has
    /// no room toward any destination is passed over: each of its trips would end at the room.
    fn direct_rows(
        &self,
        bar: &Bar,
        screen: Option<&mut RowScreen>,
        offers: &mut impl DirectOffers,
    ) -> Compared {
        let probe = self.ctx.world.probe();
        let mut compared = None;
        let unscreened;
        let plan = match screen {
            Some(screen) => screen.plan(self),
            None => {
                unscreened = self.row_plan(None);
                &unscreened
            }
        };
        for &(row, employed) in &plan.tried {
            let row_mark = probe.timer();
            if self.direct_row((row, employed), bar, &mut compared, offers) {
                probe.stop(
                    "queue_facility_hires/lot_loop/plan_direct/row_with_capacity",
                    row_mark,
                );
            } else {
                probe.count(Counter::PlanDirectRowsZero, 1);
                probe.stop(
                    "queue_facility_hires/lot_loop/plan_direct/row_zero_capacity",
                    row_mark,
                );
            }
        }
        probe.count(Counter::HireRowsSkipped, plan.skipped);
        probe.count(Counter::HireRowsScreenedOut, plan.screened.len() as u64);
        #[cfg(feature = "testing")]
        for &(row, employed) in &plan.screened {
            self.assert_no_room(row, employed);
        }
        compared
    }

    /// Which of the origin's automated rows the lot's group may take on, in row order: those
    /// whose trips are tried, those `screen` passes over for want of room, and how many it may
    /// not take. Reads only the lot's origin, good and group.
    fn row_plan(&self, mut screen: Option<&mut RowScreen>) -> RowPlan {
        let ctx = self.ctx;
        let lot = self.lot;
        let agents = ctx.world.get::<AgentTable>();
        let mut plan = RowPlan::default();
        for &row in &self.rows.automated {
            let employer = payroll_employer(&ctx.world, row);
            let employed = employer == Some(lot.group);
            if agents.owner[row as usize] != OWNER_NPC
                || (ctx.turn() == 0 && agents.group[row as usize] != lot.group)
                || employer.is_some_and(|id| id != lot.group)
            {
                plan.skipped += 1;
                continue;
            }
            if screen
                .as_deref_mut()
                .is_some_and(|screen| !screen.has_room(self, row))
            {
                plan.screened.push((row, employed));
                continue;
            }
            plan.tried.push((row, employed));
        }
        plan
    }

    /// The old per-destination room of a screened row: zero everywhere, so `direct_trip` would
    /// have returned nothing for any destination.
    #[cfg(feature = "testing")]
    fn assert_no_room(&self, row: i32, employed: bool) {
        use crate::agents::intermediation::carriage::{
            direct_facility_room_with_inputs, facility_vehicle_room,
        };
        let (ctx, lot) = (self.ctx, self.lot);
        for destination in self.destinations() {
            let (origin, good) = (lot.origin, lot.good);
            let cap = if employed {
                direct_facility_room_with_inputs(
                    ctx,
                    row,
                    lot.facility,
                    origin,
                    destination,
                    good,
                    self.inputs,
                )
            } else {
                self.inputs.map_or_else(
                    || facility_vehicle_room(ctx, row, origin, destination, good),
                    |inputs| inputs.facility_vehicle_room(ctx, row, origin, destination, good),
                )
            };
            assert!(
                cap <= 0,
                "screened row {row} has room {cap} from {origin} to {destination}, good {good}"
            );
        }
    }
}

/// The rows of one lot's hiring comparison, as `Comparison::row_plan` lists them.
#[derive(Debug, Default, PartialEq, Eq)]
struct RowPlan {
    /// Rows whose trips are tried, with whether the lot's group already employs them.
    tried: Vec<(i32, bool)>,
    /// Rows passed over for want of room toward every destination.
    screened: Vec<(i32, bool)>,
    /// Rows the lot's group may not take.
    skipped: u64,
}

/// Whether a row at an origin has room for a good toward any of the origin's destinations, by
/// (row, origin, good). Each evaluator keeps its own; it holds as long as the room memo of the
/// evaluator's `QuoteScratch` does, which it is filled from.
#[derive(Default)]
pub(in crate::agents::facilities::remote_sale) struct RowScreen {
    any_room: IntMap<(i32, i32, i32), bool>,
    /// The row plan of every (origin, good, group) compared so far. A plan reads the rows'
    /// owners, groups and employers and `any_room`, none of which a hiring pass changes: its
    /// hires are only queued. Testing builds compare every reused plan with a fresh one.
    plans: IntMap<(i32, i32, i32), RowPlan>,
}

impl RowScreen {
    /// The comparison's row plan, listed once per (origin, good, group).
    fn plan(&mut self, comparison: &Comparison<'_>) -> &RowPlan {
        let lot = comparison.lot;
        let key = (lot.origin, lot.good, lot.group);
        let probe = comparison.ctx.world.probe();
        if self.plans.contains_key(&key) {
            probe.count(Counter::HireRowPlansReused, 1);
            #[cfg(feature = "testing")]
            {
                let fresh = comparison.row_plan(Some(self));
                assert_eq!(self.plans[&key], fresh, "stale row plan for {key:?}");
            }
        } else {
            probe.count(Counter::HireRowPlansBuilt, 1);
            let plan = comparison.row_plan(Some(self));
            self.plans.insert(key, plan);
        }
        &self.plans[&key]
    }

    /// False when every destination of the comparison leaves `row` without room. Always true
    /// without a scratch: then there is no room memo to fill from.
    fn has_room(&mut self, comparison: &Comparison<'_>, row: i32) -> bool {
        let Some(scratch) = comparison.scratch else {
            return true;
        };
        let lot = comparison.lot;
        *self
            .any_room
            .entry((row, lot.origin, lot.good))
            .or_insert_with(|| {
                let ctx = comparison.ctx;
                let probe = ctx.world.probe();
                probe.count(Counter::HireRowScreens, 1);
                let mark = probe.timer();
                let any = comparison.destinations().any(|destination| {
                    let room = scratch.room(
                        ctx,
                        row,
                        None,
                        lot.origin,
                        destination,
                        lot.good,
                        comparison.inputs,
                    );
                    room > 0
                });
                probe.stop(
                    "queue_facility_hires/lot_loop/plan_direct/row_screen_computed",
                    mark,
                );
                any
            })
    }
}

/// Compares the lot's direct trips with its other sales. `None` when the lot has no owner
/// currency; otherwise the load to record if the lot takes no row.
fn scan(
    ctx: &SimContext,
    lot: FacilityLot,
    retail: &FacilityRetailQuotes,
    inputs: Option<QuoteView<'_>>,
    scratch: Option<&QuoteScratch>,
    screen: Option<&mut RowScreen>,
    offers: &mut impl DirectOffers,
) -> Option<OtherLoad> {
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
    let bar = Bar::of(incumbent.as_ref());
    comparison.in_direct.set(true);
    let rows_loop = probe.timer();
    let compared = comparison.direct_rows(&bar, screen, offers);
    probe.stop(
        "queue_facility_hires/lot_loop/plan_direct/rows_loop",
        rows_loop,
    );
    probe.count(
        Counter::PlanDirectLotDestinations,
        comparison.scanned_destinations() as u64,
    );
    let trip = compared.map(|(_, trip)| trip);
    let units = incumbent.as_ref().map(|choice| choice.units);
    let units = units.or(trip.map(|(_, units)| units)).unwrap_or(0);
    let weeks = match incumbent.map(|choice| choice.method) {
        Some(Method::Outside(quote)) => ctx
            .services
            .get::<RoadDistances>()
            .turns(lot.origin, quote.order().destination),
        _ => trip.map(|(weeks, _)| weeks),
    };
    Some(OtherLoad { weeks, units })
}

/// The hiring comparison of a lot staged in the cargo table, the rows in `assigned` being taken.
fn plan(
    ctx: &SimContext,
    lot: FacilityLot,
    assigned: &BTreeSet<i32>,
    retail: &FacilityRetailQuotes,
    inputs: Option<QuoteView<'_>>,
    scratch: Option<&QuoteScratch>,
    screen: Option<&mut RowScreen>,
) -> Option<HiringComparison> {
    let mut chosen = Chosen::new(assigned);
    let otherwise = scan(ctx, lot, retail, inputs, scratch, screen, &mut chosen)?;
    Some(chosen.finish(otherwise))
}

#[cfg(test)]
pub(in crate::agents::facilities::remote_sale) fn plan_direct(
    ctx: &SimContext,
    lot: FacilityLot,
    assigned: &BTreeSet<i32>,
    retail: &FacilityRetailQuotes,
    inputs: Option<&QuoteInputs>,
    scratch: Option<&QuoteScratch>,
) -> Option<HiringComparison> {
    let inputs = inputs.map(QuoteView::from);
    plan(ctx, lot, assigned, retail, inputs, scratch, None)
}

/// What one evaluator of a hiring pass looked up; valid while the world stays unchanged.
pub(in crate::agents::facilities::remote_sale) struct HireEvaluator {
    carriage: CarriageQuoteInputs,
    retail: FacilityRetailQuotes,
    scratch: QuoteScratch,
    screen: RowScreen,
}

impl HireEvaluator {
    pub(in crate::agents::facilities::remote_sale) fn new(carriage: CarriageQuoteInputs) -> Self {
        Self {
            carriage,
            retail: FacilityRetailQuotes::default(),
            scratch: QuoteScratch::default(),
            screen: RowScreen::default(),
        }
    }

    /// Another evaluator of the same pass with nothing looked up yet.
    pub(in crate::agents::facilities::remote_sale) fn fork(&self) -> Self {
        Self::new(self.carriage.fork())
    }

    #[cfg(feature = "testing")]
    pub(in crate::agents::facilities::remote_sale) fn carriage(&self) -> &CarriageQuoteInputs {
        &self.carriage
    }

    /// `plan_direct` with this evaluator's lookups, for a lot staged in the cargo table. Every
    /// row's trips are tried; the shadow checks compare against this.
    #[cfg(feature = "testing")]
    pub(in crate::agents::facilities::remote_sale) fn plan(
        &self,
        ctx: &SimContext,
        rows: PassRows<'_>,
        lot: FacilityLot,
        assigned: &BTreeSet<i32>,
    ) -> Option<HiringComparison> {
        let view = rows.with(&self.carriage);
        plan(
            ctx,
            lot,
            assigned,
            &self.retail,
            Some(view),
            Some(&self.scratch),
            None,
        )
    }

    /// `plan`, passing over the rows this evaluator found without room for the lot's good.
    pub(in crate::agents::facilities::remote_sale) fn plan_screened(
        &mut self,
        ctx: &SimContext,
        rows: PassRows<'_>,
        lot: FacilityLot,
        assigned: &BTreeSet<i32>,
    ) -> Option<HiringComparison> {
        let view = rows.with(&self.carriage);
        plan(
            ctx,
            lot,
            assigned,
            &self.retail,
            Some(view),
            Some(&self.scratch),
            Some(&mut self.screen),
        )
    }

    /// The lot's survey without the rows in `taken`. The lot is offered to the quotes as staged
    /// cargo of its market holder; the cargo table is only read.
    pub(in crate::agents::facilities::remote_sale) fn survey(
        &mut self,
        ctx: &SimContext,
        rows: PassRows<'_>,
        lot: FacilityLot,
        taken: &BTreeSet<i32>,
    ) -> Option<DirectSurvey> {
        self.carriage.stage(Some(lot.staged_title()));
        let mut bests = RowBests {
            taken,
            rows: Vec::new(),
        };
        let otherwise = scan(
            ctx,
            lot,
            &self.retail,
            Some(rows.with(&self.carriage)),
            Some(&self.scratch),
            Some(&mut self.screen),
            &mut bests,
        );
        self.carriage.stage(None);
        Some(DirectSurvey {
            rows: bests.rows,
            otherwise: otherwise?,
        })
    }
}

#[cfg(test)]
#[path = "hiring_tests.rs"]
mod tests;
