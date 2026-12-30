use super::defs::StartingStock;
use super::script::Keys;
use crate::agents::FacilityTable;
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::NodeTable;
use crate::SimContext;

/// Fills the player's opening shelf after warm-up from the shelves of the makers.
pub(super) fn place(
    ctx: &mut SimContext,
    destination: i32,
    stock: &StartingStock,
) -> Result<(), String> {
    let keys = Keys(ctx);
    let good = keys.good(&stock.good)?;
    let kind = keys.kind(&stock.maker)?;
    let nodes = ctx.services.get::<NodeTable>();
    let table = ctx.world.get::<FacilityTable>();
    let cell_of = |node: i32| {
        let markets = ctx.world.get::<MarketStore>();
        markets.try_find_cell(node as usize, good)
    };
    let shelf = cell_of(destination).ok_or_else(|| {
        let place = nodes.key_of(destination);
        format!(
            "No starting stock market for '{}' at '{place}'.",
            stock.good
        )
    })?;
    let mut makers: Vec<_> = (0..table.count())
        .filter(|&row| table.def_index[row] == kind && table.node[row] != destination)
        .filter_map(|row| {
            let node = table.node[row];
            let steps = steps_up(nodes, destination, node)?;
            Some((steps, row, cell_of(node)?))
        })
        .collect();
    makers.sort_unstable();
    let sources: Vec<_> = makers
        .into_iter()
        .map(|(_, row, cell)| (cell, Account::Facility(row as i32)))
        .collect();
    fill_shelf(
        ctx.world.get_mut::<MarketStore>(),
        shelf,
        &sources,
        stock.units,
    )
    .map_err(|reason| {
        format!(
            "Starting stock of '{}' from the makers '{}': {reason}",
            stock.good, stock.maker
        )
    })
}

/// How far up from `from` the first place is that holds `to` too; none on another continent.
fn steps_up(nodes: &NodeTable, from: i32, to: i32) -> Option<usize> {
    let parent = |&node: &i32| Some(nodes.parent[node as usize]).filter(|&up| up >= 0);
    std::iter::successors(Some(from), parent).position(|up| nodes.is_ancestor_or_self(up, to))
}

/// Moves what the shelf lacks to `units`, or nothing when the sources have less. Records no
/// production, consumption or payment.
fn fill_shelf(
    markets: &mut MarketStore,
    shelf: usize,
    sources: &[(usize, Account)],
    units: i32,
) -> Result<(), String> {
    let offered = markets.quote_owned(shelf, Account::Player(0), units);
    let mut available: i32 = offered.iter().map(|lot| lot.units).sum();
    let lacking = units - available;
    let mut quotes = Vec::new();
    for &(cell, owner) in sources {
        let fills = markets.quote_own(cell, owner, units - available);
        available += fills.iter().map(|lot| lot.units).sum::<i32>();
        quotes.push((cell, fills));
    }
    if available < units {
        return Err(format!(
            "Only {available} saleable units are available, {units} required."
        ));
    }
    let price = markets.price[shelf];
    if price < 0 || markets.consign_room(shelf) < lacking {
        return Err(format!(
            "The starting shelf cannot receive {lacking} units."
        ));
    }

    for (cell, fills) in quotes {
        assert!(markets.lots.consume(cell, &fills), "a quote just taken");
        for lot in fills {
            assert!(markets.lots.deposit(
                shelf,
                lot.owner,
                lot.units,
                price,
                lot.basis,
                lot.basis_currency,
            ));
            markets.lots.seal_last(shelf, lot.mark);
        }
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
        assert!(fill_shelf(&mut markets, DESTINATION, &[(SOURCE, owner)], 3).is_err());
        assert!(fill_shelf(&mut markets, DESTINATION, &[(SOURCE, owner)], 2).is_ok());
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

        fill_shelf(&mut markets, DESTINATION, &[(SOURCE, FACILITY)], 12).unwrap();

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

        let error = fill_shelf(&mut markets, DESTINATION, &[(SOURCE, FACILITY)], 3).unwrap_err();

        assert!(error.contains("2 saleable units"), "{error}");
        assert_eq!(markets, before);
    }

    /// The shelf's own units count, the first source gives before the second, and a full shelf
    /// takes nothing.
    #[test]
    fn the_shelf_is_filled_up_from_the_nearest_source() {
        let mut markets = MarketStore::new(3, 3, 1);
        markets.price = vec![20; 3];
        let makers = [(0, Account::Facility(5)), (1, Account::Facility(3))];
        for (cell, owner) in makers {
            assert!(markets.consign_owned(cell, owner, 4));
        }
        assert!(markets.consign_owned(2, Account::Facility(9), 1));
        for (units, left) in [(1, [4, 4]), (7, [0, 2]), (6, [0, 2])] {
            fill_shelf(&mut markets, 2, &makers, units).unwrap();
            let stands = makers.map(|(cell, owner)| {
                let lots = markets.quote_own(cell, owner, 9);
                lots.iter().map(|lot| lot.units).sum::<i32>()
            });
            assert_eq!(stands, left);
        }
        assert!(fill_shelf(&mut markets, 2, &makers, 10).is_err());
    }
}
