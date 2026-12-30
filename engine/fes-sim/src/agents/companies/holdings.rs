//! Securities held by a stopped company (NC26). A venture has only player, fund and
//! implicit household shares. A company can hold units of that fund, never its shares.
use crate::agents::asset_prices::{bond_holder_nation, households_holder};
use crate::agents::private_banks::fund::{raise_coins, redeem, worth_of, FundTable, FundUnits};
use crate::agents::private_banks::invest::{sell_holdings, Seller};
use crate::agents::share_capital::Desk;
use crate::agents::{BondTable, GroupTable, ShareTable};
use crate::stats::Account;
use crate::WorldState;

pub(super) fn pending(world: &WorldState, group: i32) -> bool {
    let seller = Seller::group(group);
    world
        .get::<BondTable>()
        .holder
        .contains(&seller.bond_holder)
        || world.get::<ShareTable>().holder.contains(&group)
        || world.try_get::<FundUnits>().is_some_and(|units| {
            units
                .holder
                .iter()
                .zip(&units.units)
                .any(|(&owner, &count)| owner == seller.account && count > 0)
        })
}

pub(super) fn step(desk: &mut Desk<'_>, group: i32, expired: bool) {
    let world = &mut *desk.world;
    let seller = Seller::group(group);
    let node = world.get::<GroupTable>().node[group as usize];
    let at = (desk.r, desk.turn);
    if expired {
        // Keep the row intact, including overdue principal, unpaid interest and its age.
        for holder in &mut world.get_mut::<BondTable>().holder {
            if *holder == seller.bond_holder {
                *holder = node;
            }
        }
        let shares = world.get_mut::<ShareTable>();
        // A zero balance removes its row by swap-back. Capture the original row order.
        let held: Vec<_> = (0..shares.count())
            .filter(|&s| shares.holder[s] == group)
            .map(|s| (shares.facility[s], shares.count[s]))
            .collect();
        for (facility, count) in held {
            let nation = bond_holder_nation(desk.r, node).expect("a company has a home nation");
            shares.add(facility, group, -count);
            shares.add(facility, households_holder(nation), count);
        }
    } else {
        sell_holdings(world, desk.offers, at, seller, i64::MAX);
        // A resale leaves unpaid interest with the seller. Only empty rows may go.
        let bonds = world.get_mut::<BondTable>();
        for row in (0..bonds.count()).rev() {
            if bonds.holder[row] == seller.bond_holder
                && bonds.face[row] == 0
                && bonds.interest[row] == 0
            {
                bonds.remove_row_swap_back(row);
            }
        }
    }
    let Some(units) = world.try_get::<FundUnits>() else {
        return;
    };
    let held: Vec<_> = (0..units.fund.len())
        .filter(|&row| units.holder[row] == seller.account && units.units[row] > 0)
        .map(|row| (units.fund[row] as usize, units.units[row]))
        .collect();
    for (fund, count) in held {
        if expired {
            world.get_mut::<FundUnits>().pass_units(
                fund,
                seller.account,
                Account::Households(node),
            );
        } else {
            let worth = worth_of(count, world.get::<FundTable>().price[fund]);
            raise_coins(world, desk.offers, at, fund, worth);
            redeem(world, fund, seller.account, count);
        }
    }
}
