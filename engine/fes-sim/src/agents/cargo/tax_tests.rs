use super::{warehouse_holder, Account, CargoLot, CargoTable, Leg, Target};

#[test]
fn custody_return_refreshes_exit_stock_before_title_transfer() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let company = 123456;
    let owner = Account::Group(company);
    let leg = Leg {
        id: 42,
        holder: warehouse_holder(10001),
        node: 0,
        good: 0,
        replacement: false,
    };
    let destination = warehouse_holder(10002);
    let cargo = ctx.world.get_mut::<CargoTable>();
    cargo.add_titled_lot(
        leg.holder,
        leg.good,
        owner,
        Some(leg.id),
        CargoLot::in_currency(1, None, None),
    );
    // Returning the first lot also shifts the next company's position.
    let other = company + 1;
    cargo.add_titled_lot(
        leg.holder,
        leg.good,
        Account::Group(other),
        None,
        CargoLot::in_currency(1, None, None),
    );

    let indexed = CargoTable::with_exit_stock(ctx, |ctx| {
        assert!(CargoTable::company_stock_encumbered(ctx, company));
        leg.release(ctx, Target::Warehouse(destination), 1);
        let found = CargoTable::company_stock_encumbered(ctx, company);
        CargoTable::transfer_company_stock(ctx, other, 0, None);
        found
    });
    assert_eq!(indexed, CargoTable::company_stock_encumbered(ctx, company));
    assert!(!indexed);

    let cargo = ctx.world.get::<CargoTable>();
    assert_eq!(
        cargo.available_title(leg.holder, leg.good, Account::Merchant(0)),
        1
    );
    assert_eq!(cargo.available_title(destination, leg.good, owner), 1);
}
