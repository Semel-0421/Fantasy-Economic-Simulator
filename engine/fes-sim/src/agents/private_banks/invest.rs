//! The bank's own buying and selling of shares and bonds (Plan 4a Task 8): it buys through the
//! week's offers for new issues (`bond_desk`, `asset_prices::list_shares`) and sells here.
use super::PrivateBanks;
use crate::agents::asset_prices::{sell_shares_of, share_price, Refs};
use crate::agents::bond_desk::{group_holder, resell};
use crate::agents::credit::{BondOffers, BondTable};
use crate::agents::purses::PurseState;
use crate::agents::{GroupTable, ShareTable};
use crate::context::SimContext;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_data::SimulationConfig;
use std::sync::Arc;

/// Cash `bank` keeps before it invests (rule I2).
pub fn liquidity_floor(world: &WorldState, config: &SimulationConfig, bank: i32) -> i64 {
    let start = world
        .get::<PrivateBanks>()
        .start_capital
        .get(bank as usize)
        .copied()
        .unwrap_or(0);
    start * i64::from(config.bank_liquidity_floor_permille) / 1000
}

/// What `bank` offers this week for new shares and bonds: a share of its cash above the floor.
pub fn weekly_offer(world: &WorldState, config: &SimulationConfig, bank: i32) -> i64 {
    if super::resolution::resting(world, bank) {
        return 0;
    }
    let cash = world.get::<GroupTable>().cash[bank as usize];
    let above = (cash - liquidity_floor(world, config, bank)).max(0);
    let share = super::shares::policy(world, config, bank).invest_share_permille;
    above * i64::from(share) / 1000
}

/// Who sells a holding: the account paid, and its ids in `BondTable` and `ShareTable`.
#[derive(Clone, Copy)]
pub(crate) struct Seller {
    pub account: Account,
    pub bond_holder: i32,
    pub share_holder: i32,
}

/// Sells `seller`'s bonds, by the player's path, then its shares, by the forced-sale path, until
/// `need` coins came in (rule I2a). Returns the coins raised.
pub(crate) fn sell_holdings(
    world: &mut WorldState,
    offers: &mut BondOffers,
    (r, turn): (Refs, i32),
    seller: Seller,
    need: i64,
) -> i64 {
    let mut raised = 0;
    let bonds = world.get::<BondTable>();
    let held: Vec<(i32, i64)> = (0..bonds.count())
        .filter(|&b| bonds.holder[b] == seller.bond_holder && bonds.face[b] > 0)
        .map(|b| (bonds.issuer[b], bonds.face[b]))
        .collect();
    for (issuer, face) in held {
        if raised >= need {
            return raised;
        }
        let nation = issuer_nation(world, issuer);
        let payment = (seller.account, face.min(need - raised));
        let sold = resell(world, offers, &r.db.config, (turn, issuer, nation), payment);
        let bonds = world.get_mut::<BondTable>();
        if let Some(b) = (0..bonds.count())
            .rposition(|b| bonds.issuer[b] == issuer && bonds.holder[b] == seller.bond_holder)
        {
            bonds.face[b] -= sold;
        }
        raised += sold;
    }
    let shares = world.get::<ShareTable>();
    let held: Vec<(i32, i32)> = (0..shares.count())
        .filter(|&s| shares.holder[s] == seller.share_holder && shares.count[s] > 0)
        .map(|s| (shares.facility[s], shares.count[s]))
        .collect();
    for (f, count) in held {
        if raised >= need {
            break;
        }
        let price = share_price(world, r, f as usize);
        let wanted = ((need - raised + price - 1) / price).min(i64::from(count)) as i32;
        let holder = (seller.share_holder, seller.account);
        raised += sell_shares_of(world, offers, r, turn, f as usize, holder, wanted, 1);
    }
    raised
}

fn issuer_nation(world: &WorldState, issuer: i32) -> i32 {
    if issuer < 0 {
        return !issuer;
    }
    let node = world.get::<GroupTable>().node[issuer as usize];
    world.get::<PurseState>().node_float[node as usize]
}

/// Sells for `bank` only while its cash is under the liquidity floor (rule I2a).
pub fn sell_for_liquidity(
    world: &mut WorldState,
    offers: &mut BondOffers,
    (r, turn): (Refs, i32),
    bank: i32,
) {
    let need =
        liquidity_floor(world, &r.db.config, bank) - world.get::<GroupTable>().cash[bank as usize];
    if need > 0 {
        let seller = Seller {
            account: Account::Group(bank),
            bond_holder: group_holder(bank),
            share_holder: bank,
        };
        sell_holdings(world, offers, (r, turn), seller, need);
    }
}

pub(super) fn step(ctx: &mut SimContext) {
    let turn = ctx.turn();
    let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
    let db = Arc::clone(&ctx.services.database);
    let r = Refs {
        db: &db,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let banks = ctx.world.get::<PrivateBanks>();
    let all: Vec<i32> = banks.postal.iter().chain(&banks.trade).copied().collect();
    for bank in all {
        sell_for_liquidity(&mut ctx.world, &mut offers, (r, turn), bank);
    }
    *ctx.services.get_mut::<BondOffers>() = offers;
}
