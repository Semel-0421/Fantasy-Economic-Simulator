//! The households and the issuer's funds sell to the player. Only households bid for a resale.
use super::{nation, share_price, CompanyShareTable};
use crate::agents::asset_prices::{households_holder, Refs, PLAYER_HOLDER};
use crate::agents::bond_desk::{buyer_sentiment, offers_of, HouseholdBid};
use crate::agents::credit::BondOffers;
use crate::agents::private_banks::fund::fund_holder;
use crate::agents::private_banks::PrivateBanks;
use crate::agents::share_capital::pay_share_holder;
use crate::agents::share_income::{close, Holding};
use crate::stats::{Account, TransferKind};
use crate::WorldState;
use std::cmp::Reverse;

/// Households first, then funds by size of holding and bank row.
pub(crate) fn sellers(world: &WorldState, group: i32, mut wanted: i64) -> Option<Vec<(i32, i64)>> {
    let country = nation(world, group);
    let table = world.get::<CompanyShareTable>();
    let mut banks = world.get::<PrivateBanks>().of_nation(country);
    banks.sort_by_key(|&bank| (Reverse(table.held(group, fund_holder(bank))), bank));
    let homes = households_holder(country);
    let mut result = Vec::new();
    for holder in std::iter::once(homes).chain(banks.map(fund_holder)) {
        let n = wanted.min(table.held(group, holder));
        if n > 0 {
            result.push((holder, n));
            wanted -= n;
        }
        if wanted == 0 {
            return Some(result);
        }
    }
    None
}

pub(crate) fn buy(
    world: &mut WorldState,
    group: i32,
    purse: Account,
    price: i64,
    parts: Vec<(i32, i64)>,
) {
    let country = nation(world, group);
    for (holder, n) in parts {
        let cost = n * price;
        let paid = pay_share_holder(
            world,
            country,
            (purse, holder),
            cost,
            TransferKind::Transfer,
        );
        assert_eq!(paid, cost, "the player has the full payment");
        world
            .get_mut::<CompanyShareTable>()
            .move_to(group, holder, PLAYER_HOLDER, n);
    }
}

fn bid(
    world: &WorldState,
    offers: &mut BondOffers,
    (r, turn): (Refs, i32),
    group: i32,
    payee: Account,
    count: i64,
) -> Option<(HouseholdBid, i64)> {
    let price = share_price(world, r, group)?;
    let country = nation(world, group);
    let config = &r.db.config;
    offers_of(offers, world, config, turn);
    let sentiment = buyer_sentiment(world, config, country, Some(group));
    let terms = (payee, count.saturating_mul(price), price);
    Some((
        HouseholdBid::of(world, offers, country, terms, sentiment),
        price,
    ))
}

pub(crate) fn has_buyer(ctx: &crate::SimContext, group: i32, payee: Account) -> bool {
    let mut offers = ctx.services.get::<BondOffers>().clone();
    let at = ((&ctx.services).into(), ctx.turn());
    bid(&ctx.world, &mut offers, at, group, payee, 1).is_some_and(|(bid, _)| bid.total > 0)
}

/// The same bid and settlement path for orders, forced sales and a merchant's estate.
pub(crate) fn sell(
    world: &mut WorldState,
    offers: &mut BondOffers,
    at: (Refs, i32),
    group: i32,
    (holder, payee): (i32, Account),
    count: i64,
    minimum: i64,
) -> i64 {
    let held = world.get::<CompanyShareTable>().held(group, holder);
    if held <= 0 || count <= 0 {
        return 0;
    }
    let Some((bid, price)) = bid(world, offers, at, group, payee, count.min(held)) else {
        return 0;
    };
    if bid.total < minimum || bid.total == 0 {
        return 0;
    }
    let coins = bid.collect(world, offers, payee, TransferKind::Transfer);
    let sold = coins / price;
    let country = nation(world, group);
    world
        .get_mut::<CompanyShareTable>()
        .move_to(group, holder, households_holder(country), sold);
    if holder == PLAYER_HOLDER {
        close(world, Holding::Company(group), (sold, held), coins, country);
    }
    coins
}
