//! Savings placed by type (dispositions design I1 to I7). Households, houses and the crown buy,
//! hold or give back fund units by what the stock market showed at the last quarter's close; a
//! house or king who plays safe lends by bonds instead.
use super::asset_prices::Refs;
use super::bond_desk::offers_of;
use super::credit::{BondOffers, BondTable};
use super::dispositions::{Dispositions, Investing};
use super::local_rule::works::{builds_first, savers_for_show};
use super::local_rule::{held_back, needs, LocalRule};
use super::money_ledger::state_target;
use super::private_banks::fund::{
    chosen_fund, coins_of, raise_coins, redeem_counted, subscribe_counted, units_for, worth_of,
    FundTable, FundUnits, Redeemed,
};
use super::private_banks::invest::{sell_bonds, Seller};
use super::private_banks::PrivateBanks;
use super::purses::PurseState;
use super::splendour::houses::coming_extra;
use super::{AssetMarkets, NobleState, ShareTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::context::SimContext;
use crate::economy::fiscal::Fiscal;
use crate::economy::state_loans::{ask_back, help_state};
use crate::economy::HouseholdCash;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use fes_data::config::DispositionRules;
use fes_data::SimulationConfig;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FundMove {
    Buy,
    Hold,
    Sell,
}

/// What an investor of this type does at the quarter's expectation and premium.
pub fn fund_move(
    kind: Investing,
    expectation: Fx,
    premium: Fx,
    rules: &DispositionRules,
) -> FundMove {
    let [cheap, dear] =
        [rules.value_buy_permille, rules.value_sell_permille].map(Fx::from_permille);
    match kind {
        Investing::Trend => match expectation.cmp(&Fx::ZERO) {
            Ordering::Greater => FundMove::Buy,
            Ordering::Equal => FundMove::Hold,
            Ordering::Less => FundMove::Sell,
        },
        Investing::Value if premium <= cheap => FundMove::Buy,
        Investing::Value if premium < dear => FundMove::Hold,
        Investing::Value | Investing::Safe => FundMove::Sell,
    }
}

/// The holder ids of houses count up from here by node and those of crowns down by nation, far
/// from those of groups, households, funds and the player.
const HOUSE_HOLDER_BASE: i32 = -(1 << 30);
const HOLDERS: i32 = 1 << 24;

/// The house seated at `node` as a holder in `BondTable` and `ShareTable`.
pub fn house_holder(node: i32) -> i32 {
    HOUSE_HOLDER_BASE + node
}

/// The crown's purse of `nation` as a holder of company bonds.
pub fn crown_holder(nation: i32) -> i32 {
    HOUSE_HOLDER_BASE - 1 - nation
}

/// The node of the house that `holder` is, if it is one.
pub fn holder_house(holder: i32) -> Option<i32> {
    let node = holder.wrapping_sub(HOUSE_HOLDER_BASE);
    (0..HOLDERS).contains(&node).then_some(node)
}

fn holder_crown(holder: i32) -> Option<i32> {
    let nation = (HOUSE_HOLDER_BASE - 1).wrapping_sub(holder);
    (0..HOLDERS).contains(&nation).then_some(nation)
}

/// A merchant's id in the company share register.
pub fn merchant_holder(row: i32) -> i32 {
    HOUSE_HOLDER_BASE + HOLDERS + row
}

/// The purse of a house, merchant or crown. Every reader of a holder id
/// asks this before it takes a negative id for a group or a nation's households.
pub fn holder_purse(holder: i32) -> Option<Account> {
    let house = holder_house(holder).map(Account::Noble);
    let row = holder.wrapping_sub(merchant_holder(0));
    house
        .or_else(|| holder_crown(holder).map(Account::CrownPurse))
        .or_else(|| {
            (0..HOLDERS)
                .contains(&row)
                .then_some(Account::Merchant(row))
        })
}

/// Whether every house, merchant and crown that holds bonds, shares or units has a purse; asked after a load.
pub(crate) fn holders_are_sound(world: &WorldState) -> bool {
    let count = |rows: Option<usize>| 0..rows.unwrap_or(0) as i32;
    let houses = count(
        world
            .try_get::<NobleState>()
            .map(|nobles| nobles.cash.len()),
    );
    let crowns = count(world.try_get::<Fiscal>().map(Fiscal::nation_count));
    let merchants = count(
        world
            .try_get::<super::AgentTable>()
            .map(super::AgentTable::count),
    );
    let known = |purse: Account| match purse {
        Account::Merchant(row) => merchants.contains(&row),
        Account::Noble(node) => houses.contains(&node),
        Account::CrownPurse(nation) => crowns.contains(&nation),
        _ => true,
    };
    let (bonds, shares) = (world.get::<BondTable>(), world.get::<ShareTable>());
    let ids = bonds.holder.iter().chain(&shares.holder);
    let purses = ids.filter_map(|&holder| holder_purse(holder));
    let units = world.get::<FundUnits>().holder.iter().copied();
    purses.chain(units).all(known)
}

pub(crate) fn permille(coins: i64, part: i64) -> i64 {
    (i128::from(coins) * i128::from(part) / 1000) as i64
}

/// Who places savings, from which purse and in which nation.
struct Investor {
    purse: Account,
    nation: i32,
    kind: Investing,
}

/// The week's dealings in fund units, and what they put into each stock market.
struct UnitDesk<'a> {
    world: &'a mut WorldState,
    offers: &'a mut BondOffers,
    r: Refs<'a>,
    turn: i32,
    /// By fund.
    redeemed: Vec<Redeemed>,
    /// By continent: the coins put in less those taken out.
    flow: Vec<i64>,
}

impl<'a> UnitDesk<'a> {
    fn new(
        world: &'a mut WorldState,
        offers: &'a mut BondOffers,
        (r, turn): (Refs<'a>, i32),
    ) -> Self {
        let redeemed = vec![Redeemed::default(); world.get::<FundTable>().count()];
        let flow = vec![0; world.get::<AssetMarkets>().continent_count];
        Self {
            world,
            offers,
            r,
            turn,
            redeemed,
            flow,
        }
    }

    fn rules(&self) -> &'a DispositionRules {
        &self.r.db.config.dispositions
    }

    /// The weeks of a quarter are dealt out by node, for crowns by nation.
    fn is_week_of(&self, seat: i32) -> bool {
        is_week_of(self.turn, seat)
    }

    fn continent(&self, investor: &Investor) -> i32 {
        let purses = self.world.get::<PurseState>();
        purses.continent_of(investor.nation as usize)
    }

    fn answer(&self, investor: &Investor) -> FundMove {
        let markets = self.world.get::<AssetMarkets>();
        let m = markets.stock(self.continent(investor));
        let [expectation, premium] =
            [markets.expectation[m], markets.quarter_premium[m]].map(Fx::from_raw);
        fund_move(investor.kind, expectation, premium, self.rules())
    }

    fn subscribe(&mut self, investor: &Investor, fund: usize, coins: i64) {
        let (_, paid) = subscribe_counted(self.world, fund, investor.purse, coins);
        let continent = self.continent(investor) as usize;
        self.flow[continent] += paid;
    }

    /// Gives back units of one fund, which sells holdings where its coins do not reach; the coins
    /// paid.
    fn redeem(&mut self, investor: &Investor, fund: usize, units: i64) -> i64 {
        if units <= 0 {
            return 0;
        }
        let worth = worth_of(units, self.world.get::<FundTable>().price[fund]);
        raise_coins(self.world, self.offers, (self.r, self.turn), fund, worth);
        let got = redeem_counted(self.world, fund, investor.purse, units);
        self.redeemed[fund].add(got);
        let continent = self.continent(investor) as usize;
        self.flow[continent] -= got.paid;
        got.paid
    }

    fn held(&self, investor: &Investor) -> Vec<i64> {
        let units = self.world.get::<FundUnits>();
        units.held_by(investor.purse, self.redeemed.len())
    }

    /// Gives back units worth up to the `short` coins, from each fund in turn.
    fn redeem_for(&mut self, investor: &Investor, short: i64) {
        let mut left = short;
        for (fund, held) in self.held(investor).into_iter().enumerate() {
            let price = self.world.get::<FundTable>().price[fund];
            let units = held.min(units_for(left, price.max(1)));
            left -= self.redeem(investor, fund, units);
        }
    }

    /// Gives back what a seller parts with in a quarter, rounded up in each fund.
    fn redeem_part(&mut self, investor: &Investor) {
        let part = i128::from(self.rules().sell_permille);
        for (fund, held) in self.held(investor).into_iter().enumerate() {
            let units = (i128::from(held) * part + 999) / 1000;
            self.redeem(investor, fund, units as i64);
        }
    }

    /// P4, P5 by type: only who buys subscribes from idle money, who sells gives back a part in
    /// the node's week, and who is short redeems whatever the type.
    fn household(&mut self, node: i32, nation: i32, fund: usize) {
        let investor = Investor {
            purse: Account::Households(node),
            nation,
            kind: self.world.get::<Dispositions>().households(node),
        };
        let answer = self.answer(&investor);
        if answer == FundMove::Sell && self.is_week_of(node) {
            self.redeem_part(&investor);
        }
        let config = &self.r.db.config;
        let homes = self.world.get::<HouseholdCash>();
        let (cash, desired) = (homes.cash[node as usize], homes.desired[node as usize]);
        let spare = cash - i64::from(config.bond_keep_weeks) * desired;
        if spare < 0 {
            self.redeem_for(&investor, -spare);
        } else if answer == FundMove::Buy {
            self.subscribe(&investor, fund, config.bond_buy_share.mul_int(spare));
        }
    }

    fn house(&self, node: i32, nation: i32) -> Investor {
        Investor {
            purse: Account::Noble(node),
            nation,
            kind: self.world.get::<Dispositions>().house(node),
        }
    }

    /// I5, P-a: a seller gives back its part, and a house short of what it needs until the next tax
    /// takes that from its savings. A noble still short without any left asks its state (G14).
    fn give_back(&mut self, node: i32, house: &Investor) {
        if self.answer(house) == FundMove::Sell {
            self.redeem_part(house);
        }
        let needs = needs_before_tax(self.world, &self.r.db.config, node);
        let short = needs - coins_of(self.world, house.purse);
        if short > 0 {
            self.redeem_for(house, short);
            self.sell_bonds((house.purse, house_holder(node)), needs);
        }
        let asks = coins_of(self.world, house.purse) < needs
            && node != self.world.account_nation_node(house.nation)
            && !self.has_savings(node, house);
        ask_back(self.world, node, asks);
    }

    fn has_savings(&self, node: i32, house: &Investor) -> bool {
        let bonds = &self.world.get::<BondTable>().holder;
        bonds.contains(&house_holder(node)) || self.held(house).iter().any(|&units| units > 0)
    }

    /// Sells the bonds `holder` has until the purse holds `needs`.
    fn sell_bonds(&mut self, (account, holder): (Account, i32), needs: i64) {
        let short = needs - coins_of(self.world, account);
        if short > 0 {
            let seller = Seller {
                account,
                bond_holder: holder,
                share_holder: holder,
            };
            let at = (&self.r.db.config, self.turn);
            sell_bonds(self.world, self.offers, at, seller, short);
        }
    }

    fn crown(&self, nation: i32) -> Investor {
        let king = self.r.banks.nation_node(self.r.nodes, nation);
        Investor {
            purse: Account::CrownPurse(nation),
            nation,
            kind: self.world.get::<Dispositions>().house(king),
        }
    }

    /// A part of what lies above the purse's `keep` goes into units, or on offer for this week's
    /// bonds.
    fn place(&mut self, investor: &Investor, keep: i64) {
        let spare = coins_of(self.world, investor.purse) - keep;
        let coins = permille(spare.max(0), self.rules().invest_permille);
        if investor.kind == Investing::Safe {
            match investor.purse {
                Account::Noble(node) => self.offers.nobles[node as usize] = coins,
                Account::CrownPurse(nation) => self.offers.crown[nation as usize] = coins,
                other => unreachable!("{other:?} lends through funds"),
            }
        } else if self.answer(investor) == FundMove::Buy {
            if let Some(fund) = chosen_fund(self.world, &self.r.db.config, investor.nation) {
                self.subscribe(investor, fund, coins);
            }
        }
    }

    /// I4: the week's coins weigh on the stock markets' next price. What was redeemed, by fund.
    fn close(self) -> Vec<Redeemed> {
        let weight = self.rules().flow_weight_permille;
        let markets = self.world.get_mut::<AssetMarkets>();
        for (total, coins) in markets.invest_flow.iter_mut().zip(self.flow) {
            *total += permille(coins, weight);
        }
        self.redeemed
    }
}

/// I4: notes what each stock market's funds are worth, before the week's buying and selling.
fn note_fund_worth(world: &mut WorldState) {
    let (funds, purses) = (world.get::<FundTable>(), world.get::<PurseState>());
    let banks = world.get::<PrivateBanks>();
    let mut worth = vec![0; world.get::<AssetMarkets>().continent_count];
    for (fund, &bank) in funds.bank.iter().enumerate() {
        let continent = purses.continent_of(banks.nation_of(bank) as usize);
        worth[continent as usize] += worth_of(funds.units[fund], funds.price[fund]);
    }
    world.get_mut::<AssetMarkets>().fund_worth = worth;
}

/// The households' week; what they redeemed, by fund.
pub(super) fn households(
    world: &mut WorldState,
    offers: &mut BondOffers,
    (r, turn): (Refs, i32),
) -> Vec<Redeemed> {
    note_fund_worth(world);
    let nations = world.get::<PurseState>().nation_nodes.clone();
    let mut desk = UnitDesk::new(world, offers, (r, turn));
    for (nation, nodes) in nations.iter().enumerate() {
        let nation = nation as i32;
        let Some(fund) = chosen_fund(desk.world, &r.db.config, nation) else {
            continue;
        };
        for &node in nodes {
            desk.household(node, nation, fund);
        }
    }
    desk.close()
}

/// What a house has to have when it invests. The yearly tax comes after that in the year's first
/// week, so nothing has to last until then.
fn needs_before_tax(world: &WorldState, config: &SimulationConfig, house: i32) -> i64 {
    let clock = world.get::<SimClock>();
    if clock.turn > 0 && clock.is_new_year() {
        return 0;
    }
    needs(world, config, house)
}

fn is_week_of(turn: i32, seat: i32) -> bool {
    turn % WEEKS_PER_QUARTER == seat % WEEKS_PER_QUARTER
}

/// Lets `deal` buy and sell with this week's bond offers.
fn at_desk(ctx: &mut SimContext, deal: impl FnOnce(&mut UnitDesk)) {
    let turn = ctx.turn();
    let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
    let db = Arc::clone(&ctx.services.database);
    let r = Refs {
        db: &db,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    offers_of(&mut offers, &ctx.world, &db.config, turn);
    let mut desk = UnitDesk::new(&mut ctx.world, &mut offers, (r, turn));
    deal(&mut desk);
    desk.close();
    *ctx.services.get_mut::<BondOffers>() = offers;
}

/// The houses whose week it is.
fn houses_of_week(ctx: &SimContext) -> impl Iterator<Item = i32> + '_ {
    let (nodes, turn) = (ctx.services.get::<NodeTable>(), ctx.turn());
    let houses = ctx.world.get::<NobleState>().houses(nodes);
    houses.filter(move |&house| is_week_of(turn, house))
}

/// Those that build before they help the state (G14).
fn builders_of(ctx: &SimContext) -> BTreeSet<i32> {
    let builds = |&house: &i32| builds_first(&ctx.world, &ctx.services, house);
    houses_of_week(ctx).filter(builds).collect()
}

/// Those that save for something that shows, where a state may ask for help.
fn showing_of(ctx: &SimContext) -> BTreeSet<i32> {
    let (nodes, banks) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
    );
    let short = &ctx.world.get::<LocalRule>().short_after_king;
    let is_asked = |&house: &i32| {
        let nation = banks.nation_of(nodes, house);
        nation >= 0 && short[nation as usize] > 0
    };
    let asked = houses_of_week(ctx).filter(is_asked);
    savers_for_show(&ctx.world, &ctx.services, asked)
}

/// What each will add to its table this week because of a rival (S-g).
fn races_of(ctx: &SimContext) -> BTreeMap<i32, i64> {
    let extra = |house| (house, coming_extra(&ctx.world, &ctx.services, house));
    houses_of_week(ctx).map(extra).collect()
}

/// The houses and crowns whose week it is; the households went before, with the funds. First the
/// nobles help a state that is short, but no improver with something to build. All place before any
/// house gives back, so the trades do not hang on the order of the nodes (C3). A crown never sells
/// to fill its own purse (P-q).
pub fn step(ctx: &mut SimContext) {
    let (builders, races) = (builders_of(ctx), races_of(ctx));
    let showing = showing_of(ctx);
    at_desk(ctx, |desk| {
        let Refs { db, nodes, banks } = desk.r;
        let seats: Vec<i32> = desk.world.get::<NobleState>().houses(nodes).collect();
        let houses: Vec<(i32, Investor)> = seats
            .into_iter()
            .filter(|&node| desk.is_week_of(node))
            .map(|node| (node, banks.nation_of(nodes, node)))
            .filter(|&(_, nation)| nation >= 0)
            .map(|(node, nation)| (node, desk.house(node, nation)))
            .collect();
        for nation in 0..banks.nation_count(nodes) {
            let own = houses.iter().filter(|(_, house)| house.nation == nation);
            let own = own.map(|&(node, _)| node);
            let own: Vec<i32> = own.filter(|node| !builders.contains(node)).collect();
            help_state(desk.world, desk.offers, desk.r, (nation, &own), &showing);
        }
        for (node, house) in &houses {
            let for_state = desk.offers.nobles_state[*node as usize];
            let kept = held_back(desk.world, &db.config, *node) + races[node];
            desk.place(house, kept + for_state);
        }
        for nation in 0..banks.nation_count(nodes) {
            if desk.is_week_of(nation) {
                let target = state_target(desk.world, nodes, banks, &db.config, nation);
                desk.place(&desk.crown(nation), target);
            }
        }
        for (node, house) in &houses {
            desk.give_back(*node, house);
        }
    });
}

/// G10, I6: the treasury needs `short` coins more than the crown's purse holds, so the crown gives
/// units back, then resells its bonds.
pub(crate) fn sell_for_treasury(ctx: &mut SimContext, nation: i32, short: i64) {
    at_desk(ctx, |desk| {
        let crown = desk.crown(nation);
        let needs = coins_of(desk.world, crown.purse) + short;
        desk.redeem_for(&crown, short);
        desk.sell_bonds((crown.purse, crown_holder(nation)), needs);
    });
}
