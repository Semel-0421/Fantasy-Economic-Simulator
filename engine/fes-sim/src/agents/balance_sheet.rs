//! The player's collateral and debt, converted into one continent's coin (C# `PlayerBalanceSheet`,
//! DEC-037, DEC-038, DEC-130, DEC-132).
use super::asset_prices::{
    facility_value, land_price, share_price, venture_price, Refs, PLAYER_HOLDER,
};
use super::bank_npc::merchant_borrower;
use super::banks::{BankState, LoanTable};
use super::cargo::{kept_at, warehouse_holder, CargoTable, PLAYER_CART};
use super::facilities::{FacilityTable, OWNER_PLAYER};
use super::land::LandState;
use super::loans::NpcLoanTable;
use super::player::PlayerState;
use super::private_banks::deposits::spendable_in;
use super::private_banks::lender::LenderId;
use super::private_banks::PrivateBanks;
use super::production::lines::find_nearest_market;
use super::securities::{ShareTable, VentureTable};
use super::ship::PlayerShip;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
use fes_core::WorldLevel;

/// C# `NationContinent`.
pub fn nation_continent(r: Refs, nation: i32) -> i32 {
    r.nodes.continent[r.banks.nation_node(r.nodes, nation) as usize]
}

/// C# `Convert`: `amount` of `from` coins in `to` coins.
pub fn convert(world: &WorldState, amount: i64, from: i32, to: i32) -> i64 {
    world
        .get::<CurrencyState>()
        .convert(amount, from as usize, to as usize)
}

/// C# `CargoValue`: a holder's cargo at the prices of the market nearest to `node`.
pub fn cargo_value(world: &WorldState, r: Refs, holder: i32, node: i32) -> i64 {
    let markets = world.get::<MarketStore>();
    world
        .get::<CargoTable>()
        .probed(world.probe())
        .collect_owned(holder)
        .iter()
        .filter_map(|&(good, quantity)| {
            find_nearest_market(r.nodes, markets, node, good)
                .map(|(_, cell)| i64::from(quantity) * i64::from(markets.price[cell]))
        })
        .sum()
}

/// Outstanding secured row loan in the lender's currency. Moving the row between
/// groups leaves the borrower and the security intact.
pub(crate) fn merchant_loan(world: &WorldState, nodes: &NodeTable, row: i32) -> Option<(i32, i64)> {
    let loans = world.try_get::<NpcLoanTable>()?;
    world.probe().count(crate::probe::Counter::NpcLoanFind, 1);
    let loan = loans.find(merchant_borrower(row))?;
    let bank_node = loans.owed(loan).lender.nation(world) + nodes.level_start(WorldLevel::Nation);
    Some((node_currency(nodes, bank_node), loans.balance[loan]))
}

/// C# `CollateralValue`: national deposits, private ones beyond their bank's short margin, player
/// facilities and their warehouses, the cart, the ship, goods in guild halls and on show, shares,
/// land and venture shares.
pub fn collateral_value(world: &WorldState, r: Refs, continent: i32) -> i64 {
    collateral_without_assets(world, r, continent) + asset_value(world, r, continent)
}

/// `collateral_value` without shares, land and venture shares (Change A).
pub fn collateral_without_assets(world: &WorldState, r: Refs, continent: i32) -> i64 {
    let mut value = 0;
    let deposits = world.get::<BankState>().player_deposit.clone();
    for (n, deposit) in deposits.iter().enumerate() {
        let from = nation_continent(r, n as i32);
        let free =
            deposit - super::receipts::reserved_deposit(world, Account::NationalCustody(n as i32));
        value += convert(world, free.max(0), from, continent);
        let private = world.get::<PrivateBanks>().of_nation(n as i32);
        let free: i64 = private
            .map(|b| spendable_in(world, r, Account::BankVault(b)))
            .iter()
            .sum();
        value += convert(world, free, from, continent);
    }
    let facilities = world.get::<FacilityTable>();
    for f in 0..facilities.count() {
        if facilities.owner[f] != OWNER_PLAYER {
            continue;
        }
        let at = facilities.node[f];
        let from = r.nodes.continent[at as usize];
        value += convert(world, facility_value(r.db, facilities, f), from, continent);
        let stored = cargo_value(world, r, warehouse_holder(f as i32), at);
        value += convert(world, stored, from, continent);
    }
    let player = world.get::<PlayerState>();
    let local = r.nodes.continent[player.node as usize];
    let cart = cargo_value(world, r, PLAYER_CART, player.node);
    value += convert(world, cart, local, continent);
    let ship = world.get::<PlayerShip>();
    if ship.owned {
        value += convert(
            world,
            r.db.config.ship_price,
            ship.bought_continent,
            continent,
        );
    }
    let cargo = world.get::<CargoTable>().probed(world.probe());
    for holder in cargo.collect_holders() {
        let Some(place) = kept_at(holder) else {
            continue;
        };
        let goods = cargo_value(world, r, holder, place);
        value += convert(world, goods, r.nodes.continent[place as usize], continent);
    }
    value
}

fn asset_value(world: &WorldState, r: Refs, continent: i32) -> i64 {
    let mut value = 0;
    let shares = world.get::<ShareTable>();
    let facilities = world.get::<FacilityTable>();
    for s in 0..shares.count() {
        if shares.holder[s] != PLAYER_HOLDER {
            continue;
        }
        let f = shares.facility[s] as usize;
        let worth = i64::from(shares.count[s]) * share_price(world, r, f);
        let from = r.nodes.continent[facilities.node[f] as usize];
        value += convert(world, worth, from, continent);
    }
    use super::companies::shares as stock;
    for (group, n) in stock::holdings(world, PLAYER_HOLDER) {
        let worth = n * stock::book_price(world, r, group);
        let from = nation_continent(r, stock::nation(world, group));
        value += convert(world, worth, from, continent);
    }
    let land = world.get::<LandState>();
    for n in 0..land.player_plots.len() {
        if land.player_plots[n] > 0 {
            let worth =
                i64::from(land.player_plots[n]) * land_price(world, r.nodes, &r.db.config, n);
            value += convert(world, worth, r.nodes.continent[n], continent);
        }
    }
    let ventures = world.get::<VentureTable>();
    for v in 0..ventures.count() {
        if ventures.player_shares[v] > 0 {
            let worth =
                i64::from(ventures.player_shares[v]) * venture_price(world, &r.db.config, v);
            value += convert(world, worth, ventures.continent[v], continent);
        }
    }
    value
}

/// C# `Debt`: all loan balances.
pub fn debt(world: &WorldState, r: Refs, continent: i32) -> i64 {
    let loans = world.get::<LoanTable>();
    (0..loans.count())
        .map(|l| {
            let from = nation_continent(r, loans.owed(l).lender.nation(world));
            convert(world, loans.balance[l], from, continent)
        })
        .sum()
}

/// C# `MarginShortfall`: how far the debt is above the loan-to-value of the collateral.
pub fn margin_shortfall(world: &WorldState, r: Refs, continent: i32) -> i64 {
    debt(world, r, continent)
        - r.db
            .config
            .loan_to_value
            .mul_int(collateral_value(world, r, continent))
}

/// C# `CreditLimit`: how much more the player may borrow.
pub fn credit_limit(world: &WorldState, r: Refs, continent: i32) -> i64 {
    (-margin_shortfall(world, r, continent)).max(0)
}

/// How much more the player may borrow from `lender`: the full pool for a private bank; for a
/// national bank the pool without assets less the debt to national lenders, and never more than
/// `credit_limit` (the whole pool less all debt), so that no collateral is pledged twice
/// (Change A).
pub fn credit_limit_at(world: &WorldState, r: Refs, continent: i32, lender: LenderId) -> i64 {
    let limit = credit_limit(world, r, continent);
    if lender.group().is_some() {
        return limit;
    }
    let loans = world.get::<LoanTable>();
    let national: i64 = (0..loans.count())
        .filter(|&l| loans.owed(l).lender.group().is_none())
        .map(|l| {
            let from = nation_continent(r, loans.owed(l).lender.nation(world));
            convert(world, loans.balance[l], from, continent)
        })
        .sum();
    let pool =
        r.db.config
            .loan_to_value
            .mul_int(collateral_without_assets(world, r, continent));
    (pool - national).clamp(0, limit)
}
