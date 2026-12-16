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
/// unchanged. A pass that changes any of them calls `clear`.
#[derive(Default)]
pub(super) struct QuoteScratch {
    rooms: RefCell<FacilityRoomMemo>,
    unit_values: RefCell<UnitValues>,
}

impl QuoteScratch {
    pub(super) fn clear(&mut self) {
        self.rooms.get_mut().clear();
        self.unit_values.get_mut().0.clear();
    }

    pub(super) fn unit_value(
        &self,
        key: (i32, i32, i32),
        fresh: impl Fn() -> Option<i64>,
    ) -> Option<i64> {
        self.unit_values.borrow_mut().get(key, fresh)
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
