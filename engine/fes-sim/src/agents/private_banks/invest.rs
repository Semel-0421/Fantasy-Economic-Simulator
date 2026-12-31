//! The bank's own buying and selling of shares and bonds (Plan 4a Task 8): it buys through the
//! week's offers for new issues (`bond_desk`, `asset_prices::list_shares`) and sells here.
use super::PrivateBanks;
use crate::agents::asset_prices::{sell_shares_of, share_price, Refs};
use crate::agents::bond_desk::{group_holder, resale_has_room, resell};
use crate::agents::credit::{BondOffers, BondTable};
use crate::agents::purses::PurseState;
use crate::agents::{GroupTable, ShareTable};
use crate::context::SimContext;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_data::money::LEAST_BOND_PART;
use fes_data::SimulationConfig;
use std::collections::BTreeSet;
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

impl Seller {
    pub(crate) fn group(group: i32) -> Self {
        Self {
            account: Account::Group(group),
            bond_holder: group_holder(group),
            share_holder: group,
        }
    }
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
    let mut raised = sell_bonds(world, offers, (&r.db.config, turn), seller, need);
    if raised >= need {
        return raised;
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
        // Round up a positive shortfall even when a liquidation asks for i64::MAX.
        let wanted = (1 + (need - raised - 1) / price).min(i64::from(count)) as i32;
        let holder = (seller.share_holder, seller.account);
        raised += sell_shares_of(world, offers, r, turn, f as usize, holder, wanted, 1).coins();
    }
    if raised < need {
        use crate::agents::companies::shares;
        let held: Vec<_> = shares::holdings(world, seller.share_holder).collect();
        for (group, n) in held {
            if raised >= need {
                break;
            }
            let Some(price) = shares::share_price(world, r, group) else {
                continue;
            };
            let count = n.min(1 + (need - raised - 1) / price);
            let payer = (seller.share_holder, seller.account);
            raised += shares::trade::sell(world, offers, (r, turn), group, payer, count, 1);
        }
    }
    raised
}

/// The bonds `holder` has: (row, issuer, face).
fn bonds_of(world: &WorldState, holder: i32) -> Vec<(usize, i32, i64)> {
    let bonds = world.get::<BondTable>();
    (0..bonds.count())
        .filter(|&b| bonds.holder[b] == holder && bonds.face[b] > 0)
        .map(|b| (b, bonds.issuer[b], bonds.face[b]))
        .collect()
}

/// Sells `seller`'s bonds, row by row, until `need` coins came in. It asks for at least
/// `LEAST_BOND_PART`, so more than `need` can come in, and passes over smaller rows and the rows
/// of a nation's state or of its companies where no buyer has room for that much.
pub(crate) fn sell_bonds(
    world: &mut WorldState,
    offers: &mut BondOffers,
    (config, turn): (&SimulationConfig, i32),
    seller: Seller,
    need: i64,
) -> i64 {
    let mut raised = 0;
    let mut spent = BTreeSet::new();
    for (row, issuer, face) in bonds_of(world, seller.bond_holder) {
        if raised >= need {
            break;
        }
        let nation = issuer_nation(world, issuer);
        // Some buyers take no state's bonds; no group is the last company.
        let any = if issuer < 0 { -1 } else { i32::MAX };
        if face < LEAST_BOND_PART || spent.contains(&(nation, any)) {
            continue;
        }
        let amount = face.min((need - raised).max(LEAST_BOND_PART));
        let at = (turn, issuer, nation);
        let sold = resell(world, offers, config, at, (seller.account, amount), row);
        raised += sold;
        if sold < amount && !resale_has_room(world, offers, (nation, any), seller.account) {
            spent.insert((nation, any));
        }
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
        let seller = Seller::group(bank);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::bond_desk::offers_of;
    use crate::agents::groups::is_bank;
    use crate::agents::private_banks::fund::FundTable;
    use crate::agents::NobleState;
    use crate::economy::fiscal::Fiscal;
    use fes_core::DetRandom;

    /// `sell_bonds` when it asked the buyers again for every row.
    fn row_by_row(
        world: &mut WorldState,
        offers: &mut BondOffers,
        (config, turn): (&SimulationConfig, i32),
        seller: Seller,
        need: i64,
    ) -> i64 {
        let mut raised = 0;
        for (row, issuer, face) in bonds_of(world, seller.bond_holder) {
            if raised >= need {
                break;
            }
            let at = (turn, issuer, issuer_nation(world, issuer));
            let amount = face.min((need - raised).max(LEAST_BOND_PART));
            let payment = (seller.account, amount);
            raised += resell(world, offers, config, at, payment, row);
        }
        raised
    }

    fn holdings(rows: &[(i32, i64)], holder: i32) -> BondTable {
        let mut bonds = BondTable::default();
        for &(issuer, face) in rows {
            bonds.push_holding(issuer, holder, face);
        }
        bonds
    }

    #[test]
    fn a_nation_with_no_buyer_left_is_passed_over() {
        let mut sims = [(); 2].map(|()| crate::stats::journal_tests::fixture());
        let mut rng = DetRandom::new(3);
        let (mut rests, mut whole) = (0, 0);
        for round in 0..300 {
            let world = sims[0].world();
            let bank = world.get::<PrivateBanks>().of_nation(0)[0];
            let groups = world.get::<GroupTable>().count();
            let states = world.get::<PurseState>().nation_count as i32;
            let draw = |rng: &mut DetRandom, greatest: i32| {
                let scale = [100, 1_000, greatest][rng.next_int(3) as usize];
                i64::from(rng.next_int(scale))
            };
            let rows: Vec<(i32, i64)> = (0..8)
                .map(|_| {
                    let issuer = rng.next_int(groups as i32 + states) - states;
                    (issuer, draw(&mut rng, 400_000))
                })
                .collect();
            let rich = [300, 90_000][round % 2];
            let nodes = world.get::<PurseState>().node_float.len();
            // The state's and the companies' bonds run out of buyers apart.
            let safe = |rng: &mut DetRandom| i64::from(rng.next_int(8) == 0) * draw(rng, rich);
            let offered = BondOffers {
                turn: 0,
                houses: vec![0; nodes],
                groups: (0..groups).map(|_| draw(&mut rng, rich)).collect(),
                nobles: (0..nodes).map(|_| safe(&mut rng)).collect(),
                crown: (0..states).map(|_| draw(&mut rng, rich)).collect(),
                nobles_state: (0..nodes).map(|_| safe(&mut rng)).collect(),
                raising: Vec::new(),
            };
            let coins: Vec<i64> = (0..groups).map(|_| draw(&mut rng, 120_000)).collect();
            let mut in_funds = vec![0; world.get::<FundTable>().coins.len()];
            for &bank in &world.get::<FundTable>().bank {
                in_funds[bank as usize] = draw(&mut rng, rich);
            }
            let purses: Vec<i64> = (0..nodes).map(|_| draw(&mut rng, 120_000)).collect();
            let need = 1 + draw(&mut rng, 300_000);
            let raised = [0, 1].map(|i| {
                let ctx = sims[i].context_mut();
                let (world, config) = (&mut ctx.world, &ctx.services.database.config);
                *world.get_mut::<BondTable>() = holdings(&rows, group_holder(bank));
                world.get_mut::<GroupTable>().cash.clone_from(&coins);
                world.get_mut::<FundTable>().coins.clone_from(&in_funds);
                world.get_mut::<NobleState>().cash.clone_from(&purses);
                world.get_mut::<Fiscal>().crown = purses[..states as usize].to_vec();
                let seller = Seller {
                    account: Account::Group(bank),
                    bond_holder: group_holder(bank),
                    share_holder: bank,
                };
                let mut offers = offered.clone();
                let sell = [row_by_row, sell_bonds][i];
                let raised = sell(world, &mut offers, (config, 0), seller, need);
                let bonds = world.get::<BondTable>();
                let mut bought = bonds.holder.iter().zip(&bonds.face);
                assert!(bought.all(|(&h, &f)| h == seller.bond_holder || f >= LEAST_BOND_PART));
                let left = [
                    offers.groups,
                    offers.nobles,
                    offers.nobles_state,
                    offers.crown,
                ];
                (raised, left, world.hash())
            });
            assert_eq!(raised[0], raised[1], "round {round}");
            rests += usize::from(raised[0].0 > 0 && raised[0].0 < need);
            whole += usize::from(raised[0].0 >= need);
        }
        assert!(rests > 50 && whole > 10, "{rests} rests, {whole} whole");
    }

    /// The buyers offer 5, 7 and 11 gold; the bank's first row is under one gold.
    #[test]
    fn the_need_is_met_from_bonds_and_no_share_is_sold() {
        let mut sim = crate::stats::journal_tests::fixture();
        for need in (1..=230).chain([999, 2_300]) {
            let turn = sim.context().turn();
            let ctx = sim.context_mut();
            let r = Refs {
                db: &ctx.services.database,
                nodes: ctx.services.get::<NodeTable>(),
                banks: ctx.services.get::<NodeBanks>(),
            };
            let world = &mut ctx.world;
            let bank = world.get::<PrivateBanks>().of_nation(0)[0];
            *world.get_mut::<BondTable>() = holdings(&[(-1, 60), (-1, 10_000)], group_holder(bank));
            let shares = world.get_mut::<ShareTable>();
            shares.add(0, bank, 5 - shares.held(0, bank));
            let mut offers = BondOffers::default();
            offers_of(&mut offers, world, &r.db.config, turn);
            offers.groups.fill(0);
            world.get_mut::<FundTable>().coins.fill(0);
            let float = &world.get::<PurseState>().node_float;
            let groups = world.get::<GroupTable>();
            let buyers: Vec<usize> = (0..groups.count())
                .filter(|&g| !is_bank(groups.kind[g]) && float[groups.node[g] as usize] == 0)
                .filter(|&g| !groups.blocks_new_business(g as i32))
                .take(3)
                .collect();
            assert_eq!(buyers.len(), 3);
            for (&g, coins) in buyers.iter().zip([500, 700, 1_100]) {
                offers.groups[g] = coins;
                world.get_mut::<GroupTable>().cash[g] = coins;
            }
            let seller = Seller {
                account: Account::Group(bank),
                bond_holder: group_holder(bank),
                share_holder: bank,
            };
            let raised = sell_holdings(world, &mut offers, (r, turn), seller, need);
            assert_eq!(raised, need.max(LEAST_BOND_PART), "a need of {need}");
            assert_eq!(world.get::<BondTable>().face[0], 60);
            assert_eq!(world.get::<ShareTable>().held(0, bank), 5);
        }
    }
}
