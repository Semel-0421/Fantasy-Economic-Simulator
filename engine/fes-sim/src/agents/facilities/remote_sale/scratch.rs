//! Values one worker fills while it compares lots; never shared or saved.
use super::quotes::{hiring::LoadTrips, outside::OutsideOffers, HireLoad};
use crate::agents::intermediation::carriage::{
    CarriageLoad, CarriageQuoteInputs, FacilityRoomMemo, FacilityTrip,
};
use crate::agents::intermediation::expected_profit::ExpectedProfit;
use crate::type_map::IntMap;
use crate::SimContext;
use std::cell::{Cell, RefCell};
use std::fmt::Debug;
use std::hash::Hash;
use std::sync::Arc;

/// Each (destination, room) an outside carrier offers, by destination and ascending room.
pub(super) type ServiceRooms = Arc<[(i32, i32)]>;

/// What the outlets of a lot depend on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct OutletKey {
    pub origin: i32,
    pub good: i32,
    pub horizon: i32,
    /// Whether every destination is an outlet.
    pub all: bool,
}

/// Known values by key; `fresh` may ask other memos, never the same key again.
struct Memo<K, V>(RefCell<IntMap<K, V>>);

impl<K, V> Default for Memo<K, V> {
    fn default() -> Self {
        Self(RefCell::default())
    }
}

impl<K: Copy + Debug + Eq + Hash, V: Clone + Debug + PartialEq> Memo<K, V> {
    /// Testing builds compare every known value with a fresh one.
    fn get(&self, key: K, fresh: impl Fn() -> V) -> V {
        let known = self.0.borrow().get(&key).cloned();
        if let Some(known) = known {
            #[cfg(feature = "testing")]
            assert_eq!(known, fresh(), "stale quote value for {key:?}");
            return known;
        }
        let value = fresh();
        self.0.borrow_mut().insert(key, value.clone());
        value
    }

    fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

/// A row's best direct trips for each load size it can carry.
pub(super) type RowLoads = Arc<[LoadTrips]>;

/// The row, destination and units of a direct trip.
type TripKey = (i32, i32, i32);

/// What the lots of one facility on one shelf share: a load away from home reads the owner, the
/// good and the units, never the lot's place in the queue or its cost. Lots come by facility and
/// shelf, so only the current shelf is kept.
#[derive(Default)]
pub(super) struct ShelfQuotes {
    shelf: Cell<Option<(i32, usize)>>,
    /// The outside carriages by (destination, units), the return of the cheapest and that of the
    /// firm that comes down the furthest at its least.
    outside: Memo<(i32, i32), Option<OutsideOffers>>,
    outside_returns: Memo<(i32, i32), Option<ExpectedProfit>>,
    least_returns: Memo<(i32, i32), Option<ExpectedProfit>>,
    trips: Memo<TripKey, Option<(CarriageLoad, FacilityTrip)>>,
    /// The return of a trip before the quarter's payroll, and the priced trip.
    trip_markets: Memo<TripKey, ExpectedProfit>,
    direct: Memo<TripKey, Option<(HireLoad, ExpectedProfit)>>,
    /// The best of those trips by (row, units of the lot, whether the row takes no offer).
    row_loads: Memo<(i32, i32, bool), RowLoads>,
}

impl ShelfQuotes {
    /// Keeps the values when the lot stands on the same shelf as the one before.
    pub(super) fn open(&self, facility: i32, cell: usize) {
        if self.shelf.replace(Some((facility, cell))) != Some((facility, cell)) {
            self.clear();
        }
    }

    fn clear(&self) {
        self.outside.clear();
        self.outside_returns.clear();
        self.least_returns.clear();
        self.trips.clear();
        self.trip_markets.clear();
        self.direct.clear();
        self.row_loads.clear();
    }

    pub(super) fn outside(
        &self,
        key: (i32, i32),
        fresh: impl Fn() -> Option<OutsideOffers>,
    ) -> Option<OutsideOffers> {
        self.outside.get(key, fresh)
    }

    pub(super) fn outside_return(
        &self,
        key: (i32, i32),
        fresh: impl Fn() -> Option<ExpectedProfit>,
    ) -> Option<ExpectedProfit> {
        self.outside_returns.get(key, fresh)
    }

    pub(super) fn least_return(
        &self,
        key: (i32, i32),
        fresh: impl Fn() -> Option<ExpectedProfit>,
    ) -> Option<ExpectedProfit> {
        self.least_returns.get(key, fresh)
    }

    pub(super) fn trip(
        &self,
        key: TripKey,
        fresh: impl Fn() -> Option<(CarriageLoad, FacilityTrip)>,
    ) -> Option<(CarriageLoad, FacilityTrip)> {
        self.trips.get(key, fresh)
    }

    pub(super) fn trip_market(
        &self,
        key: TripKey,
        fresh: impl Fn() -> ExpectedProfit,
    ) -> ExpectedProfit {
        self.trip_markets.get(key, fresh)
    }

    pub(super) fn direct(
        &self,
        key: TripKey,
        fresh: impl Fn() -> Option<(HireLoad, ExpectedProfit)>,
    ) -> Option<(HireLoad, ExpectedProfit)> {
        self.direct.get(key, fresh)
    }

    pub(super) fn row_loads(
        &self,
        key: (i32, i32, bool),
        fresh: impl Fn() -> RowLoads,
    ) -> RowLoads {
        self.row_loads.get(key, fresh)
    }
}

/// Valid while prices, exchange rates, contracts, cargo and carrying rows stay
/// unchanged. A pass that changes any of them calls `clear` (or `after_sale`).
#[derive(Default)]
pub(super) struct QuoteScratch {
    rooms: RefCell<FacilityRoomMemo>,
    /// Destination unit value in the owner's currency, by (destination, good, currency).
    unit_values: Memo<(i32, i32, i32), Option<i64>>,
    pub(super) shelf: ShelfQuotes,
    outlets: Memo<OutletKey, Arc<[i32]>>,
    /// The room of an outside carrier's row reads only the row's own holder, its commitments and
    /// its assigned destination, never the lot (its owner, units, value or staged title).
    service_rooms: Memo<OutletKey, ServiceRooms>,
    /// The origin's automated rows a group employs, in row order, by (origin, group).
    employed_rows: RefCell<IntMap<(i32, i32), Vec<i32>>>,
}

impl QuoteScratch {
    #[cfg(any(test, feature = "testing"))]
    pub(super) fn clear(&mut self) {
        self.after_sale();
        self.unit_values.clear();
    }

    /// Forgets what a sale can change (contracts, cargo, employment) and keeps the unit values:
    /// they read only market prices, observed demand, the cell layout and exchange rates, which
    /// no sale writes (prices and demand change in pricing, exchange rates in the currency and
    /// policy systems). Testing builds compare every kept unit value with a fresh one.
    pub(super) fn after_sale(&mut self) {
        self.rooms.get_mut().clear();
        self.outlets.clear();
        self.service_rooms.clear();
        self.shelf.clear();
        self.employed_rows.get_mut().clear();
    }

    pub(super) fn unit_value(
        &self,
        key: (i32, i32, i32),
        fresh: impl Fn() -> Option<i64>,
    ) -> Option<i64> {
        self.unit_values.get(key, fresh)
    }

    pub(super) fn outlets(&self, key: OutletKey, fresh: impl Fn() -> Arc<[i32]>) -> Arc<[i32]> {
        self.outlets.get(key, fresh)
    }

    /// The rooms of the origin's outside carriers toward the outlets of a lot.
    pub(super) fn service_rooms(
        &self,
        key: OutletKey,
        fresh: impl Fn() -> ServiceRooms,
    ) -> ServiceRooms {
        self.service_rooms.get(key, fresh)
    }

    /// `f` of the rows the group employs at the origin, by (origin, group); `fresh` lists them.
    /// `f` must not ask this memo again.
    pub(super) fn employed_rows<R>(
        &self,
        key: (i32, i32),
        fresh: impl Fn() -> Vec<i32>,
        f: impl FnOnce(&[i32], bool) -> R,
    ) -> R {
        let built = !self.employed_rows.borrow().contains_key(&key);
        if built {
            let rows = fresh();
            self.employed_rows.borrow_mut().insert(key, rows);
        }
        let memo = self.employed_rows.borrow();
        let rows = &memo[&key];
        #[cfg(feature = "testing")]
        assert_eq!(*rows, fresh(), "stale employed rows for {key:?}");
        f(rows, built)
    }

    /// Room on `row`; `employer_facility` is set for a row the lot's group already employs.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn room(
        &self,
        ctx: &SimContext,
        row: i32,
        employer_facility: Option<i32>,
        origin: i32,
        destination: i32,
        good: i32,
        inputs: Option<&CarriageQuoteInputs>,
    ) -> i32 {
        let mut rooms = self.rooms.borrow_mut();
        match employer_facility {
            Some(facility) => {
                rooms.direct_room(ctx, row, facility, origin, destination, good, inputs)
            }
            None => rooms.vehicle_room(ctx, row, origin, destination, good, inputs),
        }
    }
}

#[cfg(test)]
#[path = "scratch_tests.rs"]
mod tests;
