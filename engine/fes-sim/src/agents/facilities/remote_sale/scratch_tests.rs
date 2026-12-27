use super::*;

const KEY: (i32, i32) = (7, 3);
const OUTLETS: OutletKey = OutletKey {
    origin: 0,
    good: 9,
    horizon: 13,
    all: false,
};
const PRICED: Option<ExpectedProfit> = Some(ExpectedProfit::ZERO);

fn priced() -> QuoteScratch {
    let scratch = QuoteScratch::default();
    scratch.shelf.open(1, 4);
    assert_eq!(scratch.shelf.outside_return(KEY, || PRICED), PRICED);
    scratch
}

#[test]
fn another_shelf_or_facility_prices_the_load_again() {
    for (facility, cell) in [(1, 5), (2, 4)] {
        let scratch = priced();
        scratch.shelf.open(facility, cell);
        assert_eq!(scratch.shelf.outside_return(KEY, || None), None);
    }
}

#[test]
fn a_sale_forgets_the_shelf_and_the_service_rooms() {
    let mut scratch = priced();
    let rooms = |list: &[(i32, i32)]| ServiceRooms::from(list);
    scratch.service_rooms(OUTLETS, || rooms(&[(7, 3)]));
    scratch.after_sale();
    scratch.shelf.open(1, 4);
    assert_eq!(scratch.shelf.outside_return(KEY, || None), None);
    assert!(scratch.service_rooms(OUTLETS, || rooms(&[])).is_empty());
}

#[cfg(feature = "testing")]
#[test]
#[should_panic(expected = "stale quote value")]
fn the_next_lot_of_a_shelf_reuses_its_quotes() {
    let scratch = priced();
    scratch.shelf.open(1, 4);
    scratch.shelf.outside_return(KEY, || None);
}
