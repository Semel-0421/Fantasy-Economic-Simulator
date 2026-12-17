//! Which carrying row, if any, a facility lot's group should take on for the quarter.
//!
//! A lot's comparison reads the rows other lots took only to leave those rows out. So a lot can
//! be surveyed before the earlier lots are decided: the survey keeps each row's best trip, and
//! `DirectSurvey::decide` picks among the rows still free. A strict maximum over trips in row
//! order names the same trip whether or not it is first taken row by row.
#[cfg(test)]
use super::QuoteInputs;
use super::{
    Choice, Comparison, FacilityLot, HireLoad, HiringComparison, Method, PassRows, QuoteScratch,
    QuoteView, Site,
};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::intermediation::agency::FacilityRetailQuotes;
use crate::agents::intermediation::carriage::CarriageQuoteInputs;
use crate::agents::intermediation::expected_profit::ExpectedProfit;
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::AgentTable;
use crate::probe::Counter;
use crate::world::RoadDistances;
use crate::SimContext;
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

    /// `otherwise` is the travel time recorded for a lot that takes no row.
    fn finish(self, otherwise: Option<i32>) -> HiringComparison {
        let choice = self.employed.or(self.new);
        HiringComparison {
            travel_weeks: choice
                .as_ref()
                .map(|best| best.hire.weeks - 1)
                .or(otherwise),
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
    otherwise: Option<i32>,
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

/// The best market gain of any direct trip, with its travel weeks.
type Compared = Option<(ExpectedProfit, i32)>;

impl Comparison<'_> {
    /// Offers the row's trips; the destinations tried and whether any had room.
    fn direct_row(
        &self,
        (row, employed): (i32, bool),
        bar: &Bar,
        compared: &mut Compared,
        offers: &mut impl DirectOffers,
    ) -> (u64, bool) {
        let probe = self.ctx.world.probe();
        let mut destinations = 0u64;
        let mut capacity = false;
        for destination in self.destinations() {
            probe.count(Counter::PlanDirectDestinations, 1);
            destinations += 1;
            let Some((load, trip)) = self.direct_trip(row, destination, employed) else {
                continue;
            };
            capacity = true;
            let mark = probe.timer();
            let local = self.local(load.units);
            let market_gain = self
                .retail(load.units, trip.variable_delivery())
                .net_of(local);
            probe.stop(
                "queue_facility_hires/lot_loop/plan_direct/market_gain",
                mark,
            );
            if market_gain > ExpectedProfit::ZERO
                && compared.is_none_or(|(gain, _)| market_gain > gain)
            {
                *compared = Some((market_gain, trip.delivery.weeks - 1));
            }
            if offers.skips(row) {
                continue;
            }
            let mark = probe.timer();
            let compared_direct = self.compare_direct(load, trip);
            probe.stop(
                "queue_facility_hires/lot_loop/plan_direct/compare_direct",
                mark,
            );
            let Some((hire, receipt)) = compared_direct else {
                continue;
            };
            let gain = receipt.net_of(local);
            if bar.passes(gain) {
                offers.offer(RowBest {
                    row,
                    employed,
                    gain,
                    hire,
                });
            }
        }
        (destinations, capacity)
    }

    /// Offers the trips of every row the lot's group may take on.
    fn direct_rows(&self, bar: &Bar, offers: &mut impl DirectOffers) -> Compared {
        let ctx = self.ctx;
        let lot = self.lot;
        let probe = ctx.world.probe();
        let agents = ctx.world.get::<AgentTable>();
        let mut compared = None;
        for &row in &self.rows.automated {
            let row_mark = probe.timer();
            let employer = payroll_employer(&ctx.world, row);
            let employed = employer == Some(lot.group);
            if agents.owner[row as usize] != OWNER_NPC
                || (ctx.turn() == 0 && agents.group[row as usize] != lot.group)
                || employer.is_some_and(|id| id != lot.group)
            {
                probe.stop(
                    "queue_facility_hires/lot_loop/plan_direct/row_skipped",
                    row_mark,
                );
                continue;
            }
            let (destinations, capacity) =
                self.direct_row((row, employed), bar, &mut compared, offers);
            if capacity {
                probe.stop(
                    "queue_facility_hires/lot_loop/plan_direct/row_with_capacity",
                    row_mark,
                );
            } else {
                probe.count(Counter::PlanDirectRowsZero, 1);
                probe.count(Counter::PlanDirectZeroRowDestinations, destinations);
                probe.stop(
                    "queue_facility_hires/lot_loop/plan_direct/row_zero_capacity",
                    row_mark,
                );
            }
        }
        compared
    }
}

/// Compares the lot's direct trips with its other sales. `None` when the lot has no owner
/// currency; otherwise the travel time to record if the lot takes no row.
fn scan(
    ctx: &SimContext,
    lot: FacilityLot,
    retail: &FacilityRetailQuotes,
    inputs: Option<QuoteView<'_>>,
    scratch: Option<&QuoteScratch>,
    offers: &mut impl DirectOffers,
) -> Option<Option<i32>> {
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
    let compared = comparison.direct_rows(&bar, offers);
    probe.stop(
        "queue_facility_hires/lot_loop/plan_direct/rows_loop",
        rows_loop,
    );
    probe.count(
        Counter::PlanDirectLotDestinations,
        comparison.scanned_destinations() as u64,
    );
    Some(match incumbent.map(|choice| choice.method) {
        Some(Method::Outside(quote)) => ctx
            .services
            .get::<RoadDistances>()
            .turns(lot.origin, quote.order().destination),
        _ => compared.map(|(_, weeks)| weeks),
    })
}

/// The hiring comparison of a lot staged in the cargo table, the rows in `assigned` being taken.
fn plan(
    ctx: &SimContext,
    lot: FacilityLot,
    assigned: &BTreeSet<i32>,
    retail: &FacilityRetailQuotes,
    inputs: Option<QuoteView<'_>>,
    scratch: Option<&QuoteScratch>,
) -> Option<HiringComparison> {
    let mut chosen = Chosen::new(assigned);
    let otherwise = scan(ctx, lot, retail, inputs, scratch, &mut chosen)?;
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
    plan(ctx, lot, assigned, retail, inputs, scratch)
}

/// What one evaluator of a hiring pass looked up; valid while the world stays unchanged.
pub(in crate::agents::facilities::remote_sale) struct HireEvaluator {
    carriage: CarriageQuoteInputs,
    retail: FacilityRetailQuotes,
    scratch: QuoteScratch,
}

impl HireEvaluator {
    pub(in crate::agents::facilities::remote_sale) fn new(carriage: CarriageQuoteInputs) -> Self {
        Self {
            carriage,
            retail: FacilityRetailQuotes::default(),
            scratch: QuoteScratch::default(),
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

    /// `plan_direct` with this evaluator's lookups, for a lot staged in the cargo table.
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
            &mut bests,
        );
        self.carriage.stage(None);
        Some(DirectSurvey {
            rows: bests.rows,
            otherwise: otherwise?,
        })
    }
}
