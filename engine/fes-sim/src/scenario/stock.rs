use super::defs::StartingStock;
use super::script::Keys;
use crate::agents::FacilityTable;
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::NodeTable;
use crate::SimContext;

/// Place existing facility stock on the player's opening shelf after warm-up.
pub(super) fn place(
    ctx: &mut SimContext,
    destination: i32,
    stock: &StartingStock,
) -> Result<(), String> {
    if stock.units <= 0 {
        return Err("Starting stock units must be positive.".into());
    }
    let keys = Keys(ctx);
    let source = keys.node(&stock.source_node)?;
    let good = keys.good(&stock.good)?;
    let facilities = ctx.world.get::<FacilityTable>();
    let facility_node = facilities
        .node
        .get(stock.facility as usize)
        .ok_or_else(|| format!("Unknown starting stock facility {}.", stock.facility))?;
    if *facility_node != source {
        return Err(format!(
            "Starting stock facility {} is absent from '{}'.",
            stock.facility, stock.source_node
        ));
    }
    let nodes = ctx.services.get::<NodeTable>();
    if source == destination
        || nodes.continent[source as usize] != nodes.continent[destination as usize]
    {
        return Err(
            "Starting stock must move between distinct markets with the same currency.".into(),
        );
    }
    let markets = ctx.world.get_mut::<MarketStore>();
    let find_cell = |node| {
        markets.try_find_cell(node as usize, good).ok_or_else(|| {
            format!(
                "No starting stock market for '{}' at '{}'.",
                stock.good,
                nodes.key_of(node)
            )
        })
    };
    let source_cell = find_cell(source)?;
    let destination_cell = find_cell(destination)?;
    place_on_shelf(
        markets,
        source_cell,
        destination_cell,
        Account::Facility(stock.facility),
        stock.units,
    )
    .map_err(|reason| {
        format!(
            "Starting stock from Facility({}) at '{}' for '{}': {reason}",
            stock.facility, stock.source_node, stock.good
        )
    })
}

fn place_on_shelf(
    markets: &mut MarketStore,
    source: usize,
    destination: usize,
    owner: Account,
    units: i32,
) -> Result<(), String> {
    let fills = markets.quote_own(source, owner, units);
    let available: i32 = fills.iter().map(|lot| lot.units).sum();
    if available != units {
        return Err(format!(
            "Only {available} saleable units are available, {units} required."
        ));
    }
    let price = markets.price[destination];
    if price < 0 || markets.consign_room(destination) < units {
        return Err(format!("The starting shelf cannot receive {units} units."));
    }

    // Move the complete quote without recording production, consumption or payment.
    if !markets.lots.consume(source, &fills) {
        return Err("The starting stock quote could not be withdrawn.".into());
    }
    for lot in fills {
        assert!(markets.lots.deposit(
            destination,
            lot.owner,
            lot.units,
            price,
            lot.basis,
            lot.basis_currency,
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::markets::{InventoryBasis, ShelfCustody};

    const SOURCE: usize = 0;
    const DESTINATION: usize = 1;
    const FACILITY: Account = Account::Facility(285);

    #[test]
    fn pledged_units_do_not_move_to_the_starting_shelf() {
        let mut markets = MarketStore::new(1, 2, 2);
        let owner = Account::Player(0);
        markets.price = vec![10; 2];
        assert!(markets.consign_owned(SOURCE, owner, 5));
        assert!(markets.pledge(SOURCE, owner, 3, 1));
        assert!(place_on_shelf(&mut markets, SOURCE, DESTINATION, owner, 3).is_err());
        assert!(place_on_shelf(&mut markets, SOURCE, DESTINATION, owner, 2).is_ok());
        assert_eq!(markets.pledged_units(1), 3);
    }

    #[test]
    fn starting_stock_moves_saleable_title_and_all_basis_without_price_signals() {
        let mut markets = MarketStore::new(2, 2, 1);
        markets.price = vec![20, 25];
        let basis = InventoryBasis {
            book: 101,
            group: Some((23, 61)),
            tax: None,
        }
        .with_tax(23, 79);
        assert!(markets.consign_owned_at(SOURCE, FACILITY, 4, Some(basis), Some(0)));
        assert!(markets.consign_owned(DESTINATION, Account::Facility(54), 9));
        let deposited = markets.deposited_owned.clone();
        let sold = markets.sold_owned.clone();

        place_on_shelf(&mut markets, SOURCE, DESTINATION, FACILITY, 3).unwrap();

        let bought = markets.quote_owned(DESTINATION, Account::Player(0), 12);
        assert_eq!(bought.iter().map(|lot| lot.units).sum::<i32>(), 12);
        assert_eq!(bought.len(), 2);
        let moved = bought[1];
        assert_eq!((moved.owner, moved.units), (FACILITY, 3));
        assert_eq!(moved.basis, Some(basis.allocate(3, 4)));
        assert_eq!(moved.basis_currency, Some(0));
        let remains = markets.quote_owned(SOURCE, Account::Player(0), 1)[0];
        let mut remaining_basis = basis;
        remaining_basis.subtract(moved.basis.unwrap());
        assert_eq!((remains.owner, remains.units), (FACILITY, 1));
        assert_eq!(remains.basis, Some(remaining_basis));
        assert_eq!(
            markets.titled_lots().map(|(_, lot)| lot.units).sum::<i32>(),
            13
        );
        assert_eq!(markets.deposited_owned, deposited);
        assert_eq!(markets.sold_owned, sold);
    }

    #[test]
    fn starting_stock_shortfall_leaves_source_and_destination_untouched() {
        let mut markets = MarketStore::new(2, 2, 1);
        markets.price = vec![20, 25];
        assert!(markets.consign_owned(SOURCE, FACILITY, 2));
        assert!(markets.consign_owned(SOURCE, Account::Facility(54), 4));
        assert!(markets
            .consign_agency(
                SOURCE,
                (FACILITY, 3, None, None),
                ShelfCustody {
                    contract: 1,
                    custodian: Account::Merchant(1),
                },
            )
            .is_some());
        let before = markets.clone();

        let error = place_on_shelf(&mut markets, SOURCE, DESTINATION, FACILITY, 3).unwrap_err();

        assert!(error.contains("2 saleable units"), "{error}");
        assert_eq!(markets, before);
    }
}
