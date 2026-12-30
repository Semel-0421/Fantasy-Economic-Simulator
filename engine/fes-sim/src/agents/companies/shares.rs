//! Joint-stock companies. A share names its issuer and its owner (NC22).
pub(crate) mod trade;
use super::{ends, entry, founding, keeps_out, money, Companies, CompanyKind, CompanyState};
use crate::agents::asset_prices::{self, holder_nation, Refs, PLAYER_HOLDER};
use crate::agents::bond_desk::group_holder;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_MERCHANT_ESTATE, KIND_PRIVATE_ENTERPRISE};
use crate::agents::intermediation::partnership::split::split;
use crate::agents::investing::holder_purse;
use crate::agents::private_banks::fund::{fund_bank, worth_of, FundTable, FundUnits};
use crate::agents::private_banks::term::TermDeposits;
use crate::agents::private_banks::{fund::fund_holder, shares::subscribing_funds};
use crate::agents::share_capital::{
    facility_debt, pay_share_holder, Desk, ShareChange, ShareIssuer,
};
use crate::agents::share_income::{close, Holding};
use crate::agents::{
    AgentTable, AssetMarkets, BankState, BondTable, FacilityTable, GroupTable, NobleState,
    PrivateBanks, ShareTable,
};
use crate::economy::fiscal::Fiscal;
use crate::stats::{Account, TransferKind};
use crate::world::WorldState;
use fes_data::SimulationConfig;
use std::collections::{BTreeMap, BTreeSet};

pub use crate::agents::investing::merchant_holder;

crate::agents::columns::native_table! {
    /// Traded holdings. Only a merchant estate dates its acquisition.
    CompanyShareTable,"agents.company_shares",1,{
        company:i32,
        holder:i32,
        count:i64,
        since:i32,
        inherited:u8,
    }
}

impl CompanyShareTable {
    fn row(&self, company: i32, holder: i32) -> Option<usize> {
        (0..self.count()).find(|&r| self.company[r] == company && self.holder[r] == holder)
    }

    /// Only a founder is barred from a second company (NC3, NC14).
    pub(crate) fn founders(&self) -> impl Iterator<Item = (i32, Account)> + '_ {
        (0..self.count())
            .filter(|&r| self.inherited[r] == 0 && self.since[r] < 0)
            .filter_map(|r| Some((self.company[r], founder(self.holder[r])?)))
    }
    pub(crate) fn founded_by(&self, purse: Account) -> Option<i32> {
        self.founders().find(|&(_, p)| p == purse).map(|(g, _)| g)
    }

    pub(crate) fn holdings(&self, holder: i32) -> impl Iterator<Item = (i32, i64)> + '_ {
        (0..self.count())
            .filter(move |&r| self.holder[r] == holder)
            .map(|r| (self.company[r], self.count[r]))
    }

    pub(crate) fn move_to(&mut self, group: i32, from: i32, to: i32, n: i64) {
        self.add(group, from, -n);
        self.add(group, to, n);
    }

    pub(super) fn inherit(&mut self, group: i32, from: i32, to: i32, turn: i32) {
        let n = self.held(group, from);
        let fresh = self.held(group, to) == 0;
        self.move_to(group, from, to, n);
        if fresh {
            let row = self.row(group, to).expect("inherited shares");
            self.since[row] = turn;
            self.inherited[row] = u8::from(turn < 0 && to >= 0);
        }
    }

    pub fn held(&self, company: i32, holder: i32) -> i64 {
        self.row(company, holder).map_or(0, |r| self.count[r])
    }

    pub fn add(&mut self, company: i32, holder: i32, count: i64) {
        if let Some(r) = self.row(company, holder) {
            self.count[r] += count;
            if self.count[r] == 0 {
                self.remove_row_swap_back(r);
            }
        } else if count != 0 {
            self.company.push(company);
            self.holder.push(holder);
            self.count.push(count);
            self.since.push(-1);
            self.inherited.push(0);
        }
    }

    pub fn holders(&self, company: i32) -> impl Iterator<Item = (i32, i64)> + '_ {
        (0..self.count())
            .filter(move |&r| self.company[r] == company)
            .map(|r| (self.holder[r], self.count[r]))
    }
}

pub(crate) fn founder(holder: i32) -> Option<Account> {
    if holder >= 0 {
        Some(Account::Group(holder))
    } else {
        holder_purse(holder)
    }
}

fn valid_holder(world: &WorldState, group: i32, holder: i32, since: i32) -> bool {
    if holder >= 0 {
        let groups = world.get::<GroupTable>();
        let g = holder as usize;
        return match groups.kind.get(g).copied() {
            Some(KIND_MERCHANT_ESTATE) => since >= 0,
            Some(KIND_PRIVATE_ENTERPRISE) => groups.is_player[g] == 0 && since == -1,
            _ => false,
        };
    }
    if since != -1 {
        return false;
    }
    if let Some(bank) = fund_bank(holder) {
        let home = nation(world, group);
        return home >= 0
            && world
                .try_get::<PrivateBanks>()
                .is_some_and(|banks| banks.nation_of(bank) == home)
            && world
                .try_get::<FundTable>()
                .is_some_and(|funds| funds.of_bank(bank).is_some());
    }
    if let Some(nation) = holder_nation(holder) {
        return world
            .try_get::<Fiscal>()
            .is_some_and(|f| (nation as usize) < f.nation_count());
    }
    match holder_purse(holder) {
        Some(Account::Noble(n)) => (n as usize) < world.get::<NobleState>().cash.len(),
        Some(Account::Merchant(m)) => (m as usize) < world.get::<AgentTable>().count(),
        _ => holder == PLAYER_HOLDER,
    }
}

pub(super) fn valid(world: &WorldState, book: &Companies) -> bool {
    let mut totals: BTreeMap<i32, i64> = book
        .iter()
        .filter(|(_, c)| c.kind == CompanyKind::JointStock)
        .map(|(g, _)| (g, 0))
        .collect();
    let Some(table) = world.try_get::<CompanyShareTable>() else {
        return totals.is_empty();
    };
    let mut seen = BTreeSet::new();
    let mut owners: BTreeSet<_> = book
        .iter()
        .flat_map(|(_, c)| c.members.iter().map(|m| m.holder))
        .collect();
    for r in 0..table.count() {
        let (group, holder, n) = (table.company[r], table.holder[r], table.count[r]);
        let Some(sum) = totals.get_mut(&group) else {
            return false;
        };
        if n < 1
            || !seen.insert((group, holder))
            || !valid_holder(world, group, holder, table.since[r])
        {
            return false;
        }
        if table.inherited[r] != 0 && (table.inherited[r] != 1 || holder < 0 || table.since[r] >= 0)
        {
            return false;
        }
        let Some(next) = sum.checked_add(n) else {
            return false;
        };
        *sum = next;
    }
    table.founders().all(|(_, owner)| owners.insert(owner))
        && totals
            .into_iter()
            .all(|(group, n)| book.get(group).is_some_and(|c| n == c.shares))
}

pub(crate) fn joint(world: &WorldState, group: i32) -> bool {
    entry(world, group).is_some_and(|c| c.kind == CompanyKind::JointStock)
}

pub(crate) fn net_worth<'a>(world: &WorldState, services: impl Into<Refs<'a>>, group: i32) -> i64 {
    let g = group as usize;
    let refs = services.into();
    let mut worth = world.get::<GroupTable>().cash[g];
    let works = world.get::<FacilityTable>();
    for f in 0..works.count() {
        if works.group[f] == group && works.owner[f] == OWNER_NPC && works.level[f] > 0 {
            worth += asset_prices::asking_price(world, refs, f) - facility_debt(world, f);
        }
    }
    let bonds = world.get::<BondTable>();
    for b in 0..bonds.count() {
        if bonds.holder[b] == group_holder(group) {
            worth += bonds.face[b];
        }
    }
    let shares = world.get::<ShareTable>();
    for s in 0..shares.count() {
        if shares.holder[s] == group {
            worth += i64::from(shares.count[s])
                * asset_prices::share_price(world, refs, shares.facility[s] as usize);
        }
    }
    if let Some(banks) = world.try_get::<BankState>() {
        worth += banks.group_custody.get(g).copied().unwrap_or(0);
    }
    if let Some(terms) = world.try_get::<TermDeposits>() {
        for (i, &holder) in terms.holder.iter().enumerate() {
            if holder == Account::Group(group) {
                worth += terms.principal[i];
            }
        }
    }
    if let Some(units) = world.try_get::<FundUnits>() {
        for (i, &holder) in units.holder.iter().enumerate() {
            if holder == Account::Group(group) {
                // Use the last unit price. The fund may itself own shares of this company.
                let price = world.get::<FundTable>().price[units.fund[i] as usize];
                worth += worth_of(units.units[i], price);
            }
        }
    }
    worth - ends::owed(world, refs, group)
}

pub(crate) fn share_value<'a>(
    world: &WorldState,
    services: impl Into<Refs<'a>>,
    group: i32,
) -> i64 {
    let Some(company) = entry(world, group).filter(|c| c.shares > 0) else {
        return 0;
    };
    net_worth(world, services, group).max(0) / company.shares
}

pub(crate) fn share_price<'a>(
    world: &WorldState,
    services: impl Into<Refs<'a>>,
    group: i32,
) -> Option<i64> {
    let company = entry(world, group)?;
    if company.kind != CompanyKind::JointStock || company.state != CompanyState::Open {
        return None;
    }
    let nation = nation(world, group);
    let premium = world.get::<AssetMarkets>().nation_premium(nation);
    Some(quote(premium, share_value(world, services, group)))
}

fn quote(premium: fes_core::Fx, value: i64) -> i64 {
    premium
        .mul_int(value)
        .max(fes_data::money::LEAST_SHARE_PRICE)
}

pub(crate) fn holdings(world: &WorldState, holder: i32) -> impl Iterator<Item = (i32, i64)> + '_ {
    world
        .try_get::<CompanyShareTable>()
        .into_iter()
        .flat_map(move |table| table.holdings(holder))
}

pub(crate) fn nation(world: &WorldState, group: i32) -> i32 {
    let node = world.get::<GroupTable>().node[group as usize];
    crate::agents::private_banks::postal::nation_at(world, node)
}

/// What the national funds can subscribe after paying for this project's bonds (NC22).
pub(crate) struct Subscription {
    price: i64,
    funds: Vec<(i32, i64)>,
    pub room: i64,
}

impl Subscription {
    pub(crate) fn quote(
        world: &WorldState,
        r: Refs,
        group: i32,
        bonds: &[(i32, i64)],
    ) -> Option<Self> {
        let nation = nation(world, group);
        let premium = world.get::<AssetMarkets>().nation_premium(nation);
        if keeps_out(world, group) || premium < fes_core::Fx::ONE {
            return None;
        }
        let shares = entry(world, group)?.shares;
        let worth = net_worth(world, r, group);
        if worth <= 0 || shares <= 0 {
            return None;
        }
        let value = worth / shares;
        let price = quote(premium, value);
        if price < value {
            return None;
        }
        let mut funds = subscribing_funds(world, &r.db.config, nation);
        if !bonds.is_empty() {
            for (bank, coins) in &mut funds {
                *coins -= bonds
                    .iter()
                    .find(|b| b.0 == fund_holder(*bank))
                    .map_or(0, |b| b.1);
            }
            funds.sort_by_key(|&(bank, coins)| (std::cmp::Reverse(coins), bank));
        }
        let available = funds
            .iter()
            .fold(0i64, |sum, (_, coins)| sum.saturating_add(coins / price));
        let count = available.min(i64::MAX - shares).min((i64::MAX / 4) / price);
        Some(Self {
            price,
            funds,
            room: count * price,
        })
    }

    pub(crate) fn issue_for(self, desk: &mut Desk, group: i32, gap: i64) {
        let count = 1 + (gap - 1) / self.price;
        let parts = founding::place_with_funds(self.funds, count, self.price)
            .expect("the project fits the funds' remaining coins");
        founding::collect_funds(desk.world, group, self.price, &parts);
        desk.world
            .get_mut::<Companies>()
            .get_mut(group)
            .unwrap()
            .shares += count;
        desk.change_count(
            ShareIssuer::Company(group),
            ShareChange::PaidIssue,
            count,
            (count * self.price, 0),
        );
    }
}

pub(crate) fn book_price(world: &WorldState, r: Refs, group: i32) -> i64 {
    share_price(world, r, group).unwrap_or_else(|| share_value(world, r, group))
}

pub(super) fn distribute(
    world: &mut WorldState,
    config: &SimulationConfig,
    group: i32,
    coins: i64,
    kind: TransferKind,
) {
    let (holders, counts): (Vec<_>, Vec<_>) =
        world.get::<CompanyShareTable>().holders(group).unzip();
    let nation = nation(world, group);
    let parts = if kind == TransferKind::Dividend {
        let total = entry(world, group).expect("issuer").shares;
        counts
            .iter()
            .map(|&n| (i128::from(n) * i128::from(coins) / i128::from(total)) as i64)
            .collect()
    } else {
        let table = world.get_mut::<CompanyShareTable>();
        for row in (0..table.count()).rev() {
            if table.company[row] == group {
                table.remove_row_swap_back(row);
            }
        }
        split(coins, &counts)
    };
    for ((holder, count), part) in holders.into_iter().zip(counts).zip(parts) {
        if let Some(purse) = founder(holder) {
            money::pay_owner(world, config, group, purse, part, kind);
        } else {
            let paid = pay_share_holder(world, nation, (Account::Group(group), holder), part, kind);
            if holder == PLAYER_HOLDER && kind != TransferKind::Dividend {
                close(world, Holding::Company(group), (count, count), paid, nation);
            }
        }
    }
}
