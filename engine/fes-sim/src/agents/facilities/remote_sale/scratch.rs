//! Values one worker fills while it compares lots; never shared or saved.
use crate::agents::intermediation::carriage::{CarriageQuoteInputs, FacilityRoomMemo};
use crate::type_map::IntMap;
use crate::SimContext;
use std::cell::RefCell;

/// Destination unit value in the owner's currency, by (destination, good, currency).
#[derive(Default)]
struct UnitValues(IntMap<(i32, i32, i32), Option<i64>>);

impl UnitValues {
    fn get(&mut self, key: (i32, i32, i32), fresh: impl Fn() -> Option<i64>) -> Option<i64> {
        if let Some(&known) = self.0.get(&key) {
            #[cfg(feature = "testing")]
            assert_eq!(known, fresh(), "stale unit value for {key:?}");
            return known;
        }
        let value = fresh();
        self.0.insert(key, value);
        value
    }
}

/// Valid while prices, exchange rates, contracts, cargo and carrying rows stay
/// unchanged. A pass that changes any of them calls `clear` (or `after_sale`).
#[derive(Default)]
pub(super) struct QuoteScratch {
    rooms: RefCell<FacilityRoomMemo>,
    unit_values: RefCell<UnitValues>,
    /// `facility_carriage_room` of an outside carrier's row toward a destination for a good, by
    /// (row, destination, good). The room reads only the row's own holder, its commitments and
    /// its assigned destination, never the lot (its owner, units, value or staged title).
    carriage_rooms: RefCell<IntMap<(i32, i32, i32), i32>>,
    /// The origin's automated rows a group employs, in row order, by (origin, group).
    employed_rows: RefCell<IntMap<(i32, i32), Vec<i32>>>,
}

impl QuoteScratch {
    #[cfg(any(test, feature = "testing"))]
    pub(super) fn clear(&mut self) {
        self.after_sale();
        self.unit_values.get_mut().0.clear();
    }

    /// Forgets what a sale can change (contracts, cargo, employment) and keeps the unit values:
    /// they read only market prices, observed demand, the cell layout and exchange rates, which
    /// no sale writes (prices and demand change in pricing, exchange rates in the currency and
    /// policy systems). Testing builds compare every kept unit value with a fresh one.
    pub(super) fn after_sale(&mut self) {
        self.rooms.get_mut().clear();
        self.carriage_rooms.get_mut().clear();
        self.employed_rows.get_mut().clear();
    }

    pub(super) fn unit_value(
        &self,
        key: (i32, i32, i32),
        fresh: impl Fn() -> Option<i64>,
    ) -> Option<i64> {
        self.unit_values.borrow_mut().get(key, fresh)
    }

    /// The outside carrier room by (row, destination, good); true when it was computed now.
    pub(super) fn carriage_room(
        &self,
        key: (i32, i32, i32),
        fresh: impl Fn() -> i32,
    ) -> (i32, bool) {
        let known = self.carriage_rooms.borrow().get(&key).copied();
        if let Some(known) = known {
            #[cfg(feature = "testing")]
            assert_eq!(known, fresh(), "stale carriage room for {key:?}");
            return (known, false);
        }
        let room = fresh();
        self.carriage_rooms.borrow_mut().insert(key, room);
        (room, true)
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
