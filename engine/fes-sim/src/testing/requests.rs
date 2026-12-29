//! Entries of the request board for tests.
use crate::agents::requests::{least::enter, NewRequest};
use crate::context::Services;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use std::sync::Arc;

/// An entry of `payer`, who is handed the coins first; its index. No guild receives it.
pub fn post_funded(world: &mut WorldState, new: NewRequest, payer: Account) -> usize {
    let coins = new.reward * new.quantity;
    let kind = TransferKind::Seeding;
    assert_eq!(transfer(world, Account::Genesis, payer, coins, kind), coins);
    enter(world, new, -1, &[(payer, coins)]).expect("a paid entry")
}

/// Households buy `good` as a semi-luxury from now on, so their order of it pays the luxury tax.
/// For scenes with a good of no class, which they never order themselves.
pub fn make_semi(services: &mut Services, good: i32) {
    let database = Arc::make_mut(&mut services.database);
    database.goods[good as usize].traits.is_semi = true;
}
