//! Entries of the request board for tests.
use crate::agents::requests::{least::enter, NewRequest};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;

/// An entry of `payer`, who is handed the coins first; its index. No guild receives it.
pub fn post_funded(world: &mut WorldState, new: NewRequest, payer: Account) -> usize {
    let coins = new.reward * new.quantity;
    let kind = TransferKind::Seeding;
    assert_eq!(transfer(world, Account::Genesis, payer, coins, kind), coins);
    enter(world, new, -1, &[(payer, coins)]).expect("a paid entry")
}
