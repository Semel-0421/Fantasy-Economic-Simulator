//! Put named market lots into the custody of a signed carriage leg.

use crate::agents::cargo::CargoLot;
use crate::agents::CargoTable;
use crate::economy::markets::LotFill;

/// Aggregate lots remain reserved on the carrying holder at origin until departure.
/// A detailed load records the origin as soon as the vehicle takes custody.
pub(super) fn stage_market_lots(
    cargo: &mut CargoTable,
    holder: i32,
    good: i32,
    contract: i32,
    loading_node: Option<i32>,
    lots: impl IntoIterator<Item = LotFill>,
) {
    for fill in lots {
        let titled = CargoLot::in_currency(fill.units, fill.basis, fill.basis_currency)
            .with_carriage_title(fill.owner, contract, false);
        cargo.add_lot(
            holder,
            good,
            loading_node.map_or(titled, |node| titled.with_loading_node(node)),
        );
    }
}
