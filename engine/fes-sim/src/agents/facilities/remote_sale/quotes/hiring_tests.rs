use super::super::super::{definitions, stock};
use super::*;
use crate::agents::intermediation::tax::TaxAmount;
use crate::agents::GroupTable;
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::{Simulation, SimulationBuilder};
use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::sync::Arc;

fn coins(n: i64) -> ExpectedProfit {
    let revenue = TaxAmount::from_coins(n);
    super::super::expected_profit(
        super::super::ProfitForecast {
            revenue,
            ..Default::default()
        },
        0,
        ExpectedProfit::ZERO,
    )
}

fn trip(at: usize, receipt: i64) -> BestTrip<&'static str> {
    BestTrip {
        receipt: coins(receipt),
        at,
        trip: ["first", "second", "third"][at],
    }
}

/// Net of its own home sale: 9 units bring 90, 5 units bring 40.
fn best(trips: &[(i32, BestTrip<&'static str>)]) -> Option<(ExpectedProfit, &'static str)> {
    let local = |units| coins(if units == 9 { 90 } else { 40 });
    let trips = trips.iter().map(|(units, best)| (*units, best));
    BestTrip::first_of(trips, local).map(|(gain, trip)| (gain, *trip))
}

#[test]
fn the_best_load_is_judged_net_of_its_own_home_sale() {
    let loads = [(9, trip(0, 100)), (5, trip(1, 60))];
    assert_eq!(best(&loads), Some((coins(20), "second")));
}

#[test]
fn an_equal_gain_goes_to_the_earlier_destination_whatever_the_load() {
    let loads = [(9, trip(2, 110)), (5, trip(1, 60))];
    assert_eq!(best(&loads), Some((coins(20), "second")));
    let loads = [(5, trip(2, 60)), (9, trip(0, 110))];
    assert_eq!(best(&loads), Some((coins(20), "first")));
}

#[test]
fn an_equal_receipt_of_one_load_keeps_the_earlier_destination() {
    let mut known = trip(0, 50);
    known.keep_better(trip(1, 50));
    assert_eq!(known.trip, "first");
    known.keep_better(trip(2, 51));
    assert_eq!(known.trip, "third");
}

#[test]
fn a_row_without_loads_has_no_best_trip() {
    assert_eq!(best(&[]), None);
}

fn world_at(turn: i32) -> Simulation {
    let (db, map) = definitions();
    let builder = SimulationBuilder::new(db, map, 42);
    let mut sim = builder.with_default_modules().unwrap().build().unwrap();
    while sim.turn() < turn {
        sim.step().unwrap();
    }
    sim
}

/// The shelves of a world at one moment, read by comparisons that each stage their own lot.
struct Shelves<'a> {
    ctx: &'a SimContext,
    lots: Vec<FacilityLot>,
    inputs: QuoteInputs,
    retail: FacilityRetailQuotes,
}

/// A lot asking for one row, which it may only compare when `skips` is set.
#[derive(Clone, Copy)]
struct Asked {
    lot: FacilityLot,
    row: i32,
    skips: bool,
}

/// All a lot learns of a row: whether it has room, the best market gain and the offered trip.
type Answer = (bool, Compared, Vec<RowBest>);

struct Offered {
    skips: bool,
    rows: Vec<RowBest>,
}

impl DirectOffers for Offered {
    fn skips(&self, _: i32) -> bool {
        self.skips
    }

    fn offer(&mut self, offer: RowBest) {
        self.rows.push(offer);
    }
}

impl<'a> Shelves<'a> {
    fn new(ctx: &'a SimContext) -> Self {
        let mut lots = stock(ctx);
        lots.retain(|lot| lot.group >= 0);
        Self {
            ctx,
            inputs: QuoteInputs::for_lots(ctx, &lots),
            lots,
            retail: FacilityRetailQuotes::default(),
        }
    }

    fn compare<T>(
        &mut self,
        lot: FacilityLot,
        scratch: Option<&QuoteScratch>,
        read: impl FnOnce(&mut Comparison<'_>) -> T,
    ) -> T {
        self.inputs.carriage.stage(Some(lot.staged_title()));
        let (ctx, inputs) = (self.ctx, Some(&self.inputs));
        let comparison = Comparison::new(ctx, lot, true, &self.retail, inputs, scratch);
        read(&mut comparison.expect("an owner currency"))
    }

    fn rows(&mut self, lot: FacilityLot) -> Vec<(i32, bool)> {
        self.compare(lot, None, |comparison| comparison.row_plan(None).tried)
    }

    fn ask(&mut self, asked: Asked, scratch: Option<&QuoteScratch>) -> Answer {
        let Asked { lot, row, skips } = asked;
        let employed = payroll_employer(&self.ctx.world, row) == Some(lot.group);
        self.compare(lot, scratch, |comparison| {
            let mut offers = Offered {
                skips,
                rows: Vec::new(),
            };
            let mut compared = None;
            let bar = Bar::of(None);
            let room = comparison.direct_row((row, employed), &bar, &mut compared, &mut offers);
            (room, compared, offers.rows)
        })
    }

    /// Asks both in turn on one scratch, in either order: each answer is the one it gets alone.
    /// False when room and offered trips alone are equal: then mixing up what the shelf keeps
    /// would not show, whatever the home sales of the two lots are.
    fn answers_stay_apart(&mut self, pair: [Asked; 2]) -> bool {
        let alone = pair.map(|asked| self.ask(asked, None));
        let kept = |(room, _, rows): &Answer| {
            let trips = rows.iter().map(|best| best.hire.clone());
            (*room, trips.collect::<Vec<_>>())
        };
        if kept(&alone[0]) == kept(&alone[1]) {
            return false;
        }
        for order in [[0, 1], [1, 0]] {
            let scratch = QuoteScratch::default();
            for at in order {
                let answer = self.ask(pair[at], Some(&scratch));
                assert_eq!(answer, alone[at], "lot {at} in the order {order:?}");
            }
        }
        true
    }

    /// Checks the pairs that `other` makes of each lot and row, until one can tell.
    fn some_pair_tells(&mut self, other: impl Fn(&Self, Asked) -> Option<[Asked; 2]>) -> bool {
        self.lots.clone().into_iter().any(|lot| {
            self.rows(lot).into_iter().any(|(row, _)| {
                let skips = false;
                other(self, Asked { lot, row, skips })
                    .is_some_and(|pair| self.answers_stay_apart(pair))
            })
        })
    }

    /// The same row asked by a lot of the same size on another shelf that `is_other` accepts.
    fn another_shelf_tells(&mut self, is_other: impl Fn(FacilityLot, FacilityLot) -> bool) -> bool {
        self.some_pair_tells(|shelves, asked| {
            let lot = asked.lot;
            let mut other = *shelves.lots.iter().find(|&&other| is_other(lot, other))?;
            other.fill.units = lot.fill.units;
            Some([
                asked,
                Asked {
                    lot: other,
                    ..asked
                },
            ])
        })
    }
}

#[test]
fn another_shelf_or_facility_looks_the_row_up_again() {
    let sim = world_at(WEEKS_PER_QUARTER);
    let mut shelves = Shelves::new(sim.context());
    let another_facility = |a: FacilityLot, b: FacilityLot| {
        (a.cell, a.group) == (b.cell, b.group) && a.facility != b.facility
    };
    let another_shelf =
        |a: FacilityLot, b: FacilityLot| a.facility == b.facility && a.cell != b.cell;
    assert!(shelves.another_shelf_tells(another_facility));
    assert!(shelves.another_shelf_tells(another_shelf));
}

#[test]
fn lots_of_different_size_on_one_shelf_get_their_own_trips() {
    let sim = world_at(WEEKS_PER_QUARTER);
    let mut shelves = Shelves::new(sim.context());
    assert!(shelves.some_pair_tells(|_, asked| {
        let mut smaller = asked;
        smaller.lot.fill.units /= 2;
        (smaller.lot.fill.units > 0).then_some([asked, smaller])
    }));
}

#[test]
fn a_row_taken_by_the_first_lot_is_compared_but_not_offered() {
    let sim = world_at(WEEKS_PER_QUARTER);
    let mut shelves = Shelves::new(sim.context());
    assert!(shelves.some_pair_tells(|_, asked| {
        let taken = Asked {
            skips: true,
            ..asked
        };
        Some([asked, taken])
    }));
}

type Priced = Option<(HireLoad, ExpectedProfit)>;

/// The row's trips of each load size in the order of the destinations; `None` where outside
/// carriage is cheaper.
fn trips_by_load(
    comparison: &Comparison<'_>,
    (row, employed): (i32, bool),
) -> BTreeMap<i32, Vec<Priced>> {
    let mut sizes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for destination in comparison.destinations() {
        if let Some((load, trip)) = comparison.direct_trip(row, destination, employed) {
            let priced = comparison.priced_direct(row, load, trip);
            sizes.entry(load.units).or_default().push(priced);
        }
    }
    sizes
}

/// Checks the row's kept trips with the destinations without a price first, then last. False
/// when no load size has destinations of both kinds.
fn unpriced_trips_hide_no_other(comparison: &mut Comparison<'_>, asked: (i32, bool)) -> bool {
    let (row, employed) = asked;
    let sizes = trips_by_load(comparison, asked);
    let both = |trips: &Vec<Priced>| {
        trips.iter().any(Option::is_some) && trips.iter().any(Option::is_none)
    };
    if !sizes.values().any(both) {
        return false;
    }
    let priced = |&to: &i32| comparison.direct(row, to, employed).is_some();
    let (known, unknown): (Vec<_>, Vec<_>) = comparison.destinations().partition(priced);
    for order in [[&*unknown, &*known], [&*known, &*unknown]] {
        comparison.destinations = Cow::<[i32]>::Owned(order.concat()).into();
        comparison.outlets = OnceCell::from(Arc::from(order.concat()));
        let sizes = trips_by_load(comparison, asked);
        let loads = comparison.row_loads(row, employed, false);
        assert_eq!(loads.len(), sizes.len());
        for load in loads.iter() {
            // The last of equals from behind is the first destination.
            let trips = sizes[&load.units].iter().rev().flatten();
            let best = trips.max_by_key(|(_, receipt)| *receipt);
            let kept = load.direct.as_ref().map(|best| (&best.trip, best.receipt));
            assert_eq!(kept, best.map(|(hire, receipt)| (hire, *receipt)));
        }
    }
    true
}

#[test]
fn a_destination_left_to_outside_carriage_hides_no_priced_trip_of_the_same_load() {
    let mut sim = world_at(1);
    loop {
        let mut shelves = Shelves::new(sim.context());
        let found = shelves.lots.clone().into_iter().any(|lot| {
            shelves.compare(lot, None, |comparison| {
                let rows = comparison.row_plan(None).tried;
                rows.into_iter()
                    .any(|asked| unpriced_trips_hide_no_other(comparison, asked))
            })
        });
        if found {
            break;
        }
        assert!(sim.turn() < WEEKS_PER_YEAR, "no row had both kinds of trip");
        sim.step().unwrap();
    }
}

/// The sale pass's best sale, the best sale without a hire, the best market gain of a trip and
/// every row's offer.
type Outcome = ([Option<Choice>; 2], Compared, Vec<RowBest>);

fn outcome(comparison: &Comparison<'_>, screen: Option<&mut RowScreen>) -> Outcome {
    let sale = comparison.best_sale();
    let mut best = None;
    comparison.non_direct(&mut best);
    let mut offers = Offered {
        skips: false,
        rows: Vec::new(),
    };
    let compared = comparison.direct_rows(&Bar::of(best.as_ref()), screen, &mut offers);
    ([sale, best], compared, offers.rows)
}

impl Shelves<'_> {
    /// Checks a lot against the same comparison over every destination; returns how many
    /// destinations are no outlet for it.
    fn left_out(&mut self, lot: FacilityLot) -> usize {
        let (kept, left_out) = self.compare(lot, None, |comparison| {
            let left_out = comparison.destination_list().len() - comparison.outlets().len();
            (outcome(comparison, None), left_out)
        });
        let full = self.compare(lot, None, |comparison| {
            let all: Vec<_> = comparison.destinations().collect();
            comparison.outlets = OnceCell::from(Arc::from(all));
            outcome(comparison, None)
        });
        assert_eq!(kept, full);
        left_out
    }

    /// How many destinations the sale pass skips although a row the lot's group employs could go.
    fn skipped_sale_trips(&mut self, lot: FacilityLot) -> usize {
        self.compare(lot, None, |comparison| {
            let rows = comparison.employed_rows();
            let goes = |row, to| comparison.direct(row, to, true).is_some();
            let left_out = comparison.left_out();
            left_out
                .filter(|&to| rows.iter().any(|&row| goes(row, to)))
                .count()
        })
    }
}

#[test]
fn a_market_that_sells_nothing_in_time_changes_no_comparison() {
    let mut sim = world_at(1);
    let mut outlets_and_none = [0; 2];
    let mut skipped_sale_trips = 0;
    while sim.turn() < WEEKS_PER_YEAR {
        let mut shelves = Shelves::new(sim.context());
        for lot in shelves.lots.clone() {
            let left_out = shelves.left_out(lot);
            let tried = !shelves.rows(lot).is_empty();
            outlets_and_none[usize::from(left_out > 0)] += usize::from(tried);
            skipped_sale_trips += shelves.skipped_sale_trips(lot);
        }
        sim.step().unwrap();
    }
    assert!(
        outlets_and_none.iter().all(|&lots| lots > 0),
        "{outlets_and_none:?}"
    );
    assert!(skipped_sale_trips > 0, "no employed row skipped a trip");
}

/// A world whose markets all have an operator that charges the others storage rent.
fn world_with_rent() -> Simulation {
    let (mut db, map) = definitions();
    db.config.market_storage_permille_per_week = 50;
    let builder = SimulationBuilder::new(db, map, 42);
    let mut sim = builder.with_default_modules().unwrap().build().unwrap();
    let world = &mut sim.context_mut().world;
    for market in 0..world.get::<MarketStore>().market_count() as i32 {
        world.get_mut::<GroupTable>().add_wholesaler(market);
    }
    sim
}

#[test]
fn a_lot_that_pays_rent_at_home_asks_every_destination() {
    let mut sim = world_with_rent();
    let mut paying_lots = 0;
    while paying_lots == 0 {
        assert!(sim.turn() < WEEKS_PER_YEAR, "no lot paid rent at home");
        sim.step().unwrap();
        let mut shelves = Shelves::new(sim.context());
        for lot in shelves.lots.clone() {
            let left_out = shelves.left_out(lot);
            let pays_with_dead_markets = |comparison: &mut Comparison<'_>| {
                comparison.outlet_key().all
                    && comparison.destinations().any(|to| !comparison.sells(to))
            };
            if shelves.compare(lot, None, pays_with_dead_markets) {
                assert_eq!(left_out, 0);
                paying_lots += 1;
            }
        }
    }
}

impl Shelves<'_> {
    /// Another lot on the shelf, taken as the market operator's own: it pays no rent there.
    fn operators_lot(&self, paying: FacilityLot) -> Option<FacilityLot> {
        let groups = self.ctx.world.get::<GroupTable>();
        let operator = groups.market_operator(paying.origin)?;
        let mut lots = self.lots.iter().copied();
        let mut lot =
            lots.find(|lot| lot.cell == paying.cell && lot.facility != paying.facility)?;
        lot.group = operator;
        lot.fill.owner = Account::Group(operator);
        Some(lot)
    }

    /// Whether some row that both try has room for `paying`, but toward no outlet of `free`.
    fn only_one_has_room(&mut self, paying: FacilityLot, free: FacilityLot) -> bool {
        let both = self.rows(free);
        self.rows(paying).into_iter().any(|(row, _)| {
            let skips = false;
            let mut has_room = |lot| self.ask(Asked { lot, row, skips }, None).0;
            both.iter().any(|&(other, _)| other == row) && has_room(paying) && !has_room(free)
        })
    }

    /// Compares the lots one after the other with one evaluator's scratch and screen: each comes
    /// out as it does alone.
    fn outcomes_stay_apart(&mut self, lots: [FacilityLot; 2]) {
        let (scratch, mut screen) = (QuoteScratch::default(), RowScreen::default());
        for lot in lots {
            let alone = self.compare(lot, None, |comparison| outcome(comparison, None));
            let shared = self.compare(lot, Some(&scratch), |comparison| {
                outcome(comparison, Some(&mut screen))
            });
            assert_eq!(shared, alone, "lot of group {}", lot.group);
        }
    }
}

#[test]
fn a_lot_that_pays_rent_and_one_that_does_not_share_what_an_evaluator_keeps() {
    let mut sim = world_with_rent();
    let mut telling_pairs = 0;
    while telling_pairs == 0 {
        assert!(sim.turn() < WEEKS_PER_YEAR, "no pair of lots could tell");
        sim.step().unwrap();
        let mut shelves = Shelves::new(sim.context());
        for paying in shelves.lots.clone() {
            let Some(free) = shelves.operators_lot(paying) else {
                continue;
            };
            let pair = [paying, free];
            let all = pair.map(|lot| shelves.compare(lot, None, |it| it.outlet_key().all));
            if all != [true, false] || !shelves.only_one_has_room(paying, free) {
                continue;
            }
            shelves.outcomes_stay_apart(pair);
            shelves.outcomes_stay_apart([free, paying]);
            telling_pairs += 1;
        }
    }
}

#[test]
fn a_shorter_horizon_has_its_own_outlets() {
    let sim = world_at(WEEKS_PER_QUARTER);
    let mut shelves = Shelves::new(sim.context());
    let mut outlets = |lot, horizon, scratch: Option<&QuoteScratch>| {
        shelves.compare(lot, scratch, |comparison| {
            comparison.horizon = horizon;
            comparison.outlets().to_vec()
        })
    };
    let horizons = [WEEKS_PER_QUARTER, WEEKS_PER_QUARTER / 2];
    let mut differ = false;
    for lot in stock(sim.context()) {
        let scratch = QuoteScratch::default();
        let alone = horizons.map(|horizon| outlets(lot, horizon, None));
        assert_eq!(
            horizons.map(|horizon| outlets(lot, horizon, Some(&scratch))),
            alone
        );
        differ |= alone[0] != alone[1];
    }
    assert!(differ, "both horizons gave every lot the same outlets");
}
