//! The funds sell short (DEC-152 S3): while its continent's stock market is heated, a fund sells
//! short facility shares of its own nation up to `fund.short_permille` of its value, margined in
//! its own coins (150% to open, 130% or it buys back at once), and buys every short back once the
//! market is no longer heated. A fund has nobody to answer a call, so it gets no call weeks and no
//! loan.
use super::fund::{fund_holder, raise_coins, FundTable};
use super::PrivateBanks;
use crate::agents::asset_markets::HEATED;
use crate::agents::asset_prices::{households_holder, share_price, Refs};
use crate::agents::bond_desk::take_from_households;
use crate::agents::credit::BondOffers;
use crate::agents::facilities::{FacilityTable, OWNER_NPC};
use crate::agents::money_ledger::transfer_to_nation_households;
use crate::agents::securities::{AssetMarkets, ShareTable, ShortTable};
use crate::agents::share_capital::{lent_share_limit, outstanding, ShareIssuer};
use crate::agents::shorts::{has_households, record_short};
use crate::clock::WEEKS_PER_YEAR;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use fes_core::Fx;
use fes_data::money::LEAST_SHARE_PRICE;

/// What buying back every short of fund row `fund` costs now.
pub fn open_short_cost(world: &WorldState, r: Refs, fund: usize) -> i64 {
    let seller = fund_holder(world.get::<FundTable>().bank[fund]);
    let shorts = world.get::<ShortTable>();
    (0..shorts.count())
        .filter(|&s| shorts.seller[s] == seller && shorts.venture[s] == 0)
        .map(|s| i64::from(shorts.shares[s]) * share_price(world, r, shorts.asset[s] as usize))
        .sum()
}

/// The fund's rows: (row, facility, shares).
fn rows(world: &WorldState, seller: i32) -> Vec<(usize, i32, i32)> {
    let shorts = world.get::<ShortTable>();
    (0..shorts.count())
        .filter(|&s| shorts.seller[s] == seller && shorts.venture[s] == 0)
        .map(|s| (s, shorts.asset[s], shorts.shares[s]))
        .collect()
}

fn coins(world: &WorldState, bank: i32) -> i64 {
    Account::BankFund(bank).spendable(world).unwrap_or(0).max(0)
}

/// One week of fund row `fund`'s short selling: the fee, then a buy-back when the market is not
/// heated or the margin is under the call line, else new sales up to the fund's limit.
pub(super) fn short_step(
    world: &mut WorldState,
    offers: &mut BondOffers,
    (r, turn): (Refs, i32),
    fund: usize,
) {
    let bank = world.get::<FundTable>().bank[fund];
    let nation = world.get::<PrivateBanks>().nation_of(bank);
    let markets = world.get::<AssetMarkets>();
    let continent = markets.nation_continent[nation as usize];
    let heated = markets.phase[markets.stock(continent)] == HEATED;
    let desk = FundDesk {
        r,
        turn,
        fund,
        bank,
        nation,
        continent,
    };
    desk.pay_fees(world, offers);
    let cost = open_short_cost(world, r, fund);
    let config = &r.db.config;
    if !heated || (cost > 0 && coins(world, bank) < config.short_call_share.mul_int(cost)) {
        desk.buy_back(world, offers);
    } else {
        desk.sell(world, offers, cost);
    }
}

struct FundDesk<'a> {
    r: Refs<'a>,
    turn: i32,
    fund: usize,
    bank: i32,
    nation: i32,
    continent: i32,
}

impl FundDesk<'_> {
    fn seller(&self) -> i32 {
        fund_holder(self.bank)
    }

    /// The yearly fee on borrowed shares, weekly, to the facility's group (or its households).
    fn pay_fees(&self, world: &mut WorldState, offers: &mut BondOffers) {
        let config = &self.r.db.config;
        let fees: Vec<(i32, i64)> = rows(world, self.seller())
            .into_iter()
            .map(|(_, f, shares)| {
                let worth = i64::from(shares) * share_price(world, self.r, f as usize);
                (
                    f,
                    config.short_fee.mul_int(worth) / i64::from(WEEKS_PER_YEAR),
                )
            })
            .collect();
        let due: i64 = fees.iter().map(|&(_, fee)| fee).sum();
        raise_coins(world, offers, (self.r, self.turn), self.fund, due);
        let payer = Account::BankFund(self.bank);
        for (f, fee) in fees {
            let fee = fee.min(coins(world, self.bank));
            if fee <= 0 {
                continue;
            }
            match world.get::<FacilityTable>().group[f as usize] {
                group if group >= 0 => {
                    transfer(world, payer, Account::Group(group), fee, TransferKind::Fee);
                }
                _ => {
                    transfer_to_nation_households(
                        world,
                        self.nation,
                        payer,
                        fee,
                        TransferKind::Fee,
                    );
                }
            }
        }
    }

    /// Buys back every short of the fund as far as its coins go, raising coins first.
    fn buy_back(&self, world: &mut WorldState, offers: &mut BondOffers) {
        let all = open_short_cost(world, self.r, self.fund);
        if all <= 0 || !has_households(world, self.nation) {
            return;
        }
        raise_coins(world, offers, (self.r, self.turn), self.fund, all);
        for (_, f, shares) in rows(world, self.seller()) {
            let price = share_price(world, self.r, f as usize).max(1);
            let count = i64::from(shares).min(coins(world, self.bank) / price) as i32;
            if count <= 0 {
                continue;
            }
            let payer = Account::BankFund(self.bank);
            let cost = i64::from(count) * price;
            let kind = TransferKind::Transfer;
            let paid = transfer_to_nation_households(world, self.nation, payer, cost, kind);
            let count = (paid / price) as i32; // only the shares really paid for
            let holder = households_holder(self.nation);
            let table = world.get_mut::<ShareTable>();
            let back = count.min(table.held(f, holder));
            table.add(f, holder, -back); // returned to the group
            world
                .get_mut::<ShortTable>()
                .add(self.seller(), false, f, self.bank, -count);
            record_short(world, self.continent, paid);
        }
    }

    /// Sells short facility shares of the fund's nation, in index order, until the open shorts
    /// cost `fund.short_permille` of the fund's value, while the coins hold 150% of them.
    fn sell(&self, world: &mut WorldState, offers: &mut BondOffers, cost: i64) {
        self.sell_until(world, offers, cost, |world, cost, target| {
            self.is_full(world, cost, target)
        });
    }

    /// Whether no share can be sold any more: not even one at the least price fits.
    fn is_full(&self, world: &WorldState, cost: i64, target: i64) -> bool {
        target - cost < LEAST_SHARE_PRICE || self.margin_room(world, cost, LEAST_SHARE_PRICE) <= 0
    }

    fn sell_until(
        &self,
        world: &mut WorldState,
        offers: &mut BondOffers,
        mut cost: i64,
        full: impl Fn(&WorldState, i64, i64) -> bool,
    ) {
        let config = &self.r.db.config;
        let value = super::fund::fund_value(world, self.r, self.fund);
        let target = value * i64::from(config.fund_short_permille) / 1000;
        let facilities = world.get::<FacilityTable>().count();
        for f in 0..facilities {
            if full(world, cost, target) {
                return;
            }
            if !self.lendable(world, f) {
                continue;
            }
            let price = share_price(world, self.r, f);
            if price <= 0 {
                continue;
            }
            let count = self
                .room(world, f)
                .min((target - cost) / price)
                .min(self.margin_room(world, cost, price));
            if count <= 0 {
                continue;
            }
            let payee = Account::BankFund(self.bank);
            let taken = take_from_households(
                world,
                offers,
                config,
                self.turn,
                self.nation,
                (payee, count * price, price),
                TransferKind::Transfer,
            );
            let sold = (taken / price) as i32;
            if sold <= 0 {
                continue;
            }
            let fi = f as i32;
            world
                .get_mut::<ShareTable>()
                .add(fi, households_holder(self.nation), sold);
            let shorts = world.get_mut::<ShortTable>();
            shorts.add(self.seller(), false, fi, self.bank, sold);
            shorts.add_proceeds(self.seller(), false, fi, taken);
            record_short(world, self.continent, -taken);
            cost += i64::from(sold) * price;
        }
    }

    /// A listed group facility of the fund's nation.
    fn lendable(&self, world: &WorldState, f: usize) -> bool {
        let t = world.get::<FacilityTable>();
        t.owner[f] == OWNER_NPC
            && t.group[f] >= 0
            && t.level[f] > 0
            && !self.r.db.facilities[t.def_index[f] as usize].state_owned
            && self.r.banks.nation_of(self.r.nodes, t.node[f]) == self.nation
    }

    /// The shares that may still be lent of `f`, as for the player's `SellShort`.
    fn room(&self, world: &WorldState, f: usize) -> i64 {
        let config = &self.r.db.config;
        let issuer = ShareIssuer::Facility(f as i32);
        let lent = world.get::<ShortTable>().total_held(false, f as i32);
        let free = outstanding(world, config, issuer)
            - 1
            - i64::from(world.get::<ShareTable>().outside(f as i32))
            + lent;
        (lent_share_limit(world, config, issuer) - lent).min(free - lent)
    }

    /// The most shares at `price` the fund may sell with its coins at `short.open_permille` of
    /// its open shorts after the sale: coins + n·p ≥ s·(cost + n·p).
    fn margin_room(&self, world: &WorldState, cost: i64, price: i64) -> i64 {
        let open = self.r.db.config.short_open_share;
        short_margin_room(coins(world, self.bank), cost, price, open)
    }
}

/// The most shares at `price` that `coins` margin at `open` with `cost` already short:
/// coins + n·p ≥ open·(cost + n·p), worked on the total so that no per-share rounding lets it run.
pub fn short_margin_room(coins: i64, cost: i64, price: i64, open: Fx) -> i64 {
    let spare = coins - open.mul_int(cost);
    let excess = (open - Fx::ONE).raw();
    if spare <= 0 || price <= 0 {
        0
    } else if excess <= 0 {
        i64::MAX
    } else {
        let room = i128::from(spare) * i128::from(Fx::ONE_RAW) / i128::from(excess);
        (room / i128::from(price)).min(i128::from(i64::MAX)) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::HouseholdCash;
    use crate::world::{NodeBanks, NodeTable};
    use std::cell::Cell;

    /// Every fund, given `coins`, sells short: with the early stop, or looking at every facility
    /// while anything is missing. Returns the facilities looked at.
    fn week_of_sales(sim: &mut crate::Simulation, coins: i64, early: bool) -> usize {
        let turn = sim.context().turn();
        let ctx = sim.context_mut();
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        let (world, looks) = (&mut ctx.world, Cell::new(0));
        world.get_mut::<HouseholdCash>().cash.fill(100_000_000);
        let mut offers = BondOffers::default();
        for fund in 0..world.get::<FundTable>().count() {
            let bank = world.get::<FundTable>().bank[fund];
            world.get_mut::<FundTable>().coins[bank as usize] = coins;
            let nation = world.get::<PrivateBanks>().nation_of(bank);
            let desk = FundDesk {
                r,
                turn,
                fund,
                bank,
                nation,
                continent: world.get::<AssetMarkets>().nation_continent[nation as usize],
            };
            let cost = open_short_cost(world, r, fund);
            desk.sell_until(world, &mut offers, cost, |world, cost, target| {
                looks.set(looks.get() + 1);
                cost >= target || early && desk.is_full(world, cost, target)
            });
        }
        looks.get()
    }

    #[test]
    fn a_full_fund_stops_with_the_same_sales() {
        let mut sims = [(); 2].map(|()| crate::stats::journal_tests::fixture());
        let (mut looks, mut sold) = ([0; 2], 0);
        for week in 0..12 {
            for (i, sim) in sims.iter_mut().enumerate() {
                sim.step().unwrap();
                let coins = [0, 700, 5_000, 40_000, 1_000_000][week % 5] + 37 * week as i64;
                looks[i] += week_of_sales(sim, coins, i == 1);
            }
            assert_eq!(
                sims[0].world().hash(),
                sims[1].world().hash(),
                "week {week}"
            );
            sold += sims[0].world().get::<ShortTable>().count();
        }
        assert!(sold > 0, "the funds sold short");
        assert!(looks[1] < looks[0], "{looks:?} facilities looked at");
    }
}
