use super::*;

#[test]
fn ordinary_take_leaves_same_good_client_title_and_basis_untouched() {
    let holder = merchant_holder(0);
    let mut cargo = CargoTable::default();
    cargo.add_titled_lot(
        holder,
        1,
        crate::stats::Account::Merchant(1),
        Some(7),
        CargoLot::new(
            4,
            Some(InventoryBasis {
                book: 41,
                group: None,
                tax: None,
            }),
        ),
    );
    cargo.add_with_basis(
        holder,
        1,
        3,
        Some(InventoryBasis {
            book: 23,
            group: None,
            tax: None,
        }),
    );
    let sold = cargo.take_with_basis(holder, 1, 2);
    assert_eq!(sold[0].basis.unwrap().book, 15);
    assert_eq!(cargo.quantity_of(holder, 1), 5);
    assert_eq!(cargo.collect_owned(holder), vec![(1, 1)]);
    let client = cargo.take_for_owner(holder, 1, crate::stats::Account::Merchant(1), 2);
    assert_eq!(client[0].basis.unwrap().book, 20);
    assert_eq!(cargo.titles()[0].units, 2);
    assert_eq!(cargo.titles()[0].contract_id, Some(7));
}

#[test]
fn title_extension_restores_same_good_owners_without_changing_cargo_wire() {
    let holder = merchant_holder(0);
    let mut cargo = CargoTable::default();
    cargo.add_with_basis(holder, 1, 3, None);
    cargo.add_titled_lot(
        holder,
        1,
        crate::stats::Account::Group(2),
        Some(9),
        CargoLot::new(
            4,
            Some(InventoryBasis {
                book: 41,
                group: None,
                tax: None,
            }),
        ),
    );
    let mut save = DotNetWriter::new(Vec::new());
    cargo.write(&mut save);
    let bytes = save.into_inner();
    let mut loaded = CargoTable::default();
    loaded.read(&mut DotNetReader::new(&bytes), 4).unwrap();
    loaded.restore_titles(&cargo.titles()).unwrap();
    assert_eq!(loaded, cargo);
    let mut again = DotNetWriter::new(Vec::new());
    loaded.write(&mut again);
    assert_eq!(again.into_inner(), bytes);
    loaded.restore_titles(&cargo.titles()).unwrap();
    assert_eq!(loaded.collect_owned(holder), vec![(1, 3)]);
    let title = cargo.titles()[0];
    let mut out = DotNetWriter::new(Vec::new());
    title.write(&mut out);
    assert_eq!(
        TitledCargoLot::read(&mut DotNetReader::new(&out.into_inner())).unwrap(),
        title
    );
    loaded.clear(holder);
    assert_eq!(loaded.quantity_of(holder, 1), 4);
    assert!(loaded.collect_owned(holder).is_empty());
}

#[test]
fn duplicate_legacy_cargo_rows_are_refused() {
    let mut legacy = DotNetWriter::new(Vec::new());
    write_col(&mut legacy, &[PLAYER_CART, PLAYER_CART]);
    write_col(&mut legacy, &[1, 1]);
    write_col(&mut legacy, &[2, 3]);
    let result = CargoTable::default().read(&mut DotNetReader::new(&legacy.into_inner()), 1);
    assert!(matches!(result, Err(IoError::InvalidLength)));
}

#[test]
fn legacy_cargo_and_partial_known_lots_round_trip() {
    let holder = merchant_holder(0);
    let good = 1;
    let mut legacy = DotNetWriter::new(Vec::new());
    write_col(&mut legacy, &[holder]);
    write_col(&mut legacy, &[good]);
    write_col(&mut legacy, &[2]);
    let mut cargo = CargoTable::default();
    cargo
        .read(&mut DotNetReader::new(&legacy.into_inner()), 1)
        .unwrap();
    cargo.add_with_basis(
        holder,
        good,
        4,
        Some(InventoryBasis {
            book: 41,
            group: Some((3, 25)),
            tax: None,
        }),
    );

    let sold = cargo.take_with_basis(holder, good, 3);
    assert_eq!(
        sold,
        [
            CargoLot::new(2, None),
            CargoLot::new(
                1,
                Some(InventoryBasis {
                    book: 10,
                    group: Some((3, 6)),
                    tax: None
                })
            )
        ]
    );
    let mut save = DotNetWriter::new(Vec::new());
    cargo.write(&mut save);
    let mut loaded = CargoTable::default();
    loaded
        .read(&mut DotNetReader::new(&save.into_inner()), cargo.version())
        .unwrap();
    assert_eq!(loaded, cargo);
    assert_eq!(
        loaded.take_with_basis(holder, good, 3),
        [CargoLot::new(
            3,
            Some(InventoryBasis {
                book: 31,
                group: Some((3, 19)),
                tax: None
            })
        )]
    );
    assert_eq!(loaded.count(), 0);
    assert!(loaded.basis.0.is_empty());
}

#[test]
fn a_player_warehouse_round_trip_preserves_acquisition_currency_and_remainder() {
    let mut cargo = CargoTable::default();
    let basis = InventoryBasis {
        book: 23,
        group: None,
        tax: None,
    };
    let good = 1;
    cargo.add_lot(
        PLAYER_CART,
        good,
        CargoLot::in_currency(3, Some(basis), Some(0)),
    );
    cargo.move_player_lots(PLAYER_CART, warehouse_holder(0), good, 2);
    let mut save = DotNetWriter::new(Vec::new());
    cargo.write(&mut save);
    let mut loaded = CargoTable::default();
    loaded
        .read(&mut DotNetReader::new(&save.into_inner()), cargo.version())
        .unwrap();
    loaded.move_player_lots(warehouse_holder(0), PLAYER_CART, good, 2);
    let lots = loaded.take_with_basis(PLAYER_CART, good, 3);
    assert_eq!(
        lots,
        [
            CargoLot::in_currency(
                1,
                Some(InventoryBasis {
                    book: 8,
                    group: None,
                    tax: None
                }),
                Some(0)
            ),
            CargoLot::in_currency(
                2,
                Some(InventoryBasis {
                    book: 15,
                    group: None,
                    tax: None
                }),
                Some(0)
            ),
        ]
    );
    loaded.add_with_basis(PLAYER_CART, good, 1, Some(basis));
    loaded.move_player_lots(PLAYER_CART, warehouse_holder(0), good, 1);
    loaded.move_player_lots(warehouse_holder(0), PLAYER_CART, good, 1);
    let legacy = loaded.take_with_basis(PLAYER_CART, good, 1);
    assert_eq!(
        (legacy[0].basis, legacy[0].basis_currency),
        (Some(basis), None)
    );
}

#[test]
fn dispatched_origin_survives_save_and_partial_unload() {
    let holder = merchant_holder(0);
    let key = (holder, 1);
    let mut legacy = DotNetWriter::new(Vec::new());
    write_col(&mut legacy, &[holder]);
    write_col(&mut legacy, &[key.1]);
    write_col(&mut legacy, &[1]);
    legacy.write_i32(1).unwrap();
    legacy.write_i32(1).unwrap();
    InventoryBasis::write(
        Some(InventoryBasis {
            book: 8,
            group: None,
            tax: None,
        }),
        &mut legacy,
    );
    let mut cargo = CargoTable::default();
    cargo
        .read(&mut DotNetReader::new(&legacy.into_inner()), 2)
        .unwrap();
    cargo.change_quantity(holder, key.1, 3);
    cargo.basis.add(key, 1, CargoLot::loaded(3, None, 6));
    assert_eq!(
        cargo.first_lot(holder, key.1).unwrap().freight_source(),
        None
    );
    cargo.basis.mark_dispatched(key, 4);
    cargo.change_quantity(holder, key.1, 1);
    cargo.basis.add(key, 4, CargoLot::loaded(1, None, 7));
    let mut save = DotNetWriter::new(Vec::new());
    cargo.write(&mut save);
    let mut loaded = CargoTable::default();
    loaded
        .read(&mut DotNetReader::new(&save.into_inner()), cargo.version())
        .unwrap();

    let first = loaded.take_with_basis(holder, key.1, 2);
    assert_eq!(
        first[0].freight_source(),
        Some(crate::stats::freight::UNKNOWN_SOURCE)
    );
    assert_eq!(first[0].basis.unwrap().book, 8);
    assert_eq!(first[1].freight_source(), Some(6));
    let remaining = loaded.take_with_basis(holder, key.1, 3);
    assert_eq!(remaining[0].freight_source(), Some(6));
    assert_eq!(remaining[0].units, 2);
    assert_eq!(remaining[1].freight_source(), None);
}

#[test]
fn untagged_quantity_leaves_out_goods_of_another_owner() {
    let mut cargo = CargoTable::default();
    cargo.change(PLAYER_CART, 4, 5);
    let lot = cargo.take_with_basis(PLAYER_CART, 4, 2)[0];
    cargo.add_titled_lot(PLAYER_CART, 4, Account::Group(1), None, lot);
    assert_eq!(cargo.quantity_of(PLAYER_CART, 4), 5);
    assert_eq!(cargo.untagged_quantity(PLAYER_CART, 4), 3);
    let taken = cargo.take_untagged(PLAYER_CART, 4, 3);
    assert_eq!(taken.iter().map(|lot| lot.units).sum::<i32>(), 3);
}

#[test]
fn untagged_quantity_counts_tagged_goods_of_another_owner_once() {
    let mut cargo = CargoTable::default();
    cargo.change(PLAYER_CART, 4, 4);
    let mut lot = cargo.take_with_basis(PLAYER_CART, 4, 3)[0];
    lot.receipt = Some((ReceiptId(0), 0));
    cargo.add_titled_lot(PLAYER_CART, 4, Account::Group(1), None, lot);
    assert_eq!(cargo.untagged_quantity(PLAYER_CART, 4), 1);
    assert_eq!(cargo.take_untagged(PLAYER_CART, 4, 1)[0].units, 1);
}

/// Goods returned to a facility carry its title; in the player's cart they are the player's own,
/// so that an encounter can take its share of them.
#[test]
fn a_facilitys_returned_goods_are_the_players_in_the_cart() {
    let mut cargo = CargoTable::default();
    let (warehouse, facility) = (warehouse_holder(3), Account::Facility(3));
    cargo.add_titled_lot(warehouse, 1, facility, None, CargoLot::new(5, None));
    cargo.move_player_lots(warehouse, PLAYER_CART, 1, 5);
    assert_eq!(cargo.owned_quantity(PLAYER_CART, 1), 5);
    cargo.move_player_lots(PLAYER_CART, warehouse_holder(4), 1, 5);
    assert_eq!(cargo.owned_quantity(warehouse_holder(4), 1), 5);
}

fn quantities(cargo: &CargoTable, holder: i32) -> [i32; 2] {
    [
        cargo.on_order_quantity(holder, 1),
        cargo.filling_quantity(holder, 1),
    ]
}

/// 3 units bought where the good was on order, 5 bought elsewhere after them.
fn partly_on_order() -> CargoTable {
    let mut cargo = CargoTable::default();
    let marked = CargoLot::new(3, None).bought_on_order(true);
    cargo.add_lot(PLAYER_CART, 1, marked);
    cargo.add_lot(PLAYER_CART, 1, CargoLot::new(5, None));
    cargo
}

#[test]
fn goods_bought_on_order_stay_so_in_a_store_and_in_a_save() {
    let mut cargo = partly_on_order();
    assert_eq!(quantities(&cargo, PLAYER_CART), [3, 5]);
    for (from, to) in [
        (PLAYER_CART, warehouse_holder(0)),
        (warehouse_holder(0), PLAYER_CART),
    ] {
        cargo.move_player_lots(from, to, 1, 8);
        assert_eq!(quantities(&cargo, to), [3, 5]);
    }
    let mut bytes = DotNetWriter::new(Vec::new());
    cargo.write(&mut bytes);
    let bytes = bytes.into_inner();
    let mut loaded = CargoTable::default();
    loaded
        .read(&mut DotNetReader::new(&bytes), cargo.version())
        .unwrap();
    assert_eq!(quantities(&loaded, PLAYER_CART), [3, 5]);
    assert_eq!(loaded, cargo);
}

#[test]
fn a_request_takes_only_goods_bought_elsewhere() {
    let mut cargo = partly_on_order();
    let taken = cargo.take_filling(PLAYER_CART, 1, 4);
    assert!(taken.iter().all(|lot| !lot.on_order));
    assert_eq!(taken.iter().map(|lot| lot.units).sum::<i32>(), 4);
    assert_eq!(quantities(&cargo, PLAYER_CART), [3, 1]);
}

#[test]
fn goods_in_a_hall_and_on_show_are_the_players_and_lie_at_their_place() {
    use crate::agents::intermediation::carriage::dispatch::holder_node;
    let world = crate::world::WorldState::new();
    for holder in [guild_hall_holder(7), show_holder(7)] {
        assert_eq!(holder_node(&world, holder), Some(7));
        assert!(holder_owns(holder, crate::stats::Account::Player(0)));
        assert!(!holder_owns(holder, crate::stats::Account::Merchant(7)));
    }
}
