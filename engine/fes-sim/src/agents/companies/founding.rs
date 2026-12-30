//! Who can found a company and what each puts in (NC3, NC5–8, NC20).
use super::shares::{merchant_holder, CompanyShareTable};
use super::{Companies, Company, CompanyKind, Member};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{
    group_start_cash, HABIT_CUSTOMARY, KIND_COMPANY, KIND_PRIVATE_ENTERPRISE,
};
use crate::agents::intermediation::partnership::assets::founding_debts;
use crate::agents::intermediation::partnership::StakeForm;
use crate::agents::intermediation::partnership::{split::split, Liability};
use crate::agents::investing::house_holder;
use crate::agents::local_rule::held_back;
use crate::agents::merchants::capital_start;
use crate::agents::merchants::coins_at_bank::{ready_coins, top_up};
use crate::agents::merchants::exits::{dormancy::is_dormant, on_own_account};
use crate::agents::merchants::traits::{personality_of, CAUTIOUS};
use crate::agents::money_ledger::family_at_node;
use crate::agents::private_banks::{fund::fund_holder, shares::subscribing_funds};
use crate::agents::regional_guilds::GuildIndex;
use crate::agents::FacilityTable;
use crate::agents::{AgentTable, ContractTable, GroupTable, IncomeTaxState, NobleState};
use crate::context::Services;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use crate::SimClock;
use fes_core::WorldLevel;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Founder {
    pub purse: Account,
    pub spare: i64,
}

/// Only workshops open at the start of the round can bring in their family (NC28).
#[derive(Default)]
struct GuildPurses {
    families: BTreeMap<i32, Vec<Founder>>,
}

impl GuildPurses {
    fn of(world: &WorldState, services: &Services) -> Self {
        let groups = world.get::<GroupTable>();
        let guilds = GuildIndex::of(groups);
        let nodes = services.get::<NodeTable>();
        let db = &services.database;
        let shops = world.get::<FacilityTable>();
        let mut all = Self::default();
        for (f, &owner) in shops.group.iter().enumerate() {
            let g = owner as usize;
            if shops.level[f] <= 0
                || shops.owner[f] != OWNER_NPC
                || groups.kind.get(g) != Some(&KIND_PRIVATE_ENTERPRISE)
                || groups.is_player[g] != 0
            {
                continue;
            }
            let Some(guild) = guilds.member_of(world, (nodes, db), f) else {
                continue;
            };
            let nation = |node| nodes.ancestor_at(node, WorldLevel::Nation);
            if nation(groups.node[g]) != nation(shops.node[f]) {
                continue;
            }
            let spare = groups.cash[g] - group_start_cash(&db.config, KIND_PRIVATE_ENTERPRISE);
            if spare >= db.config.company.least_stake {
                all.families.entry(guild).or_default().push(Founder {
                    purse: Account::Group(owner),
                    spare,
                });
            }
        }
        for list in all.families.values_mut() {
            list.sort_unstable_by_key(|f| (Reverse(f.spare), f.purse));
            list.dedup_by_key(|f| f.purse);
        }
        all
    }
}

/// Everyone has one home. Read the merchants and the outstanding obligations once a year.
#[derive(Default)]
pub(crate) struct Candidates {
    merchants: BTreeMap<i32, Vec<Founder>>,
    houses: BTreeSet<i32>,
    occupied: BTreeSet<Account>,
    guilds: GuildPurses,
}

impl Candidates {
    pub(crate) fn of(world: &WorldState, services: &Services) -> Self {
        let config = &services.database.config;
        let nodes = services.get::<NodeTable>();
        let mut all = Self {
            guilds: GuildPurses::of(world, services),
            ..Self::default()
        };
        if let Some(book) = world.try_get::<Companies>() {
            all.occupied.extend(
                book.iter()
                    .flat_map(|(_, c)| c.members.iter().map(|m| m.holder)),
            );
        }
        if let Some(table) = world.try_get::<super::shares::CompanyShareTable>() {
            all.occupied
                .extend(table.founders().map(|(_, owner)| owner));
        }
        let houses = world.get::<NobleState>().houses(nodes);
        all.houses
            .extend(houses.filter(|&house| nodes.level_of(house) != WorldLevel::Nation));
        let seed = world.get::<SimClock>().seed;
        let contracts = world.try_get::<ContractTable>().is_some();
        let agents = world.get::<AgentTable>();
        for (row, debt) in (0..).zip(founding_debts(world, nodes)) {
            let Some(debt) = debt else { continue };
            let purse = Account::Merchant(row);
            let at = row as usize;
            if agents.owner[at] != OWNER_NPC
                || all.occupied.contains(&purse)
                || contracts && (!on_own_account(world, row) || is_dormant(world, row))
            {
                continue;
            }
            let start = capital_start(config, seed, row);
            let keep = i128::from(start) * i128::from(config.company.merchant_keep_permille) / 1000;
            let spare = i128::from(ready_coins(world, at)) - keep - i128::from(debt);
            if spare >= i128::from(config.company.least_stake) {
                all.merchants
                    .entry(agents.home[at])
                    .or_default()
                    .push(Founder {
                        purse,
                        spare: spare as i64,
                    });
            }
        }
        all
    }

    pub(crate) fn joined(&mut self, founders: &[Founder]) {
        self.occupied.extend(founders.iter().map(|f| f.purse));
    }

    pub(crate) fn in_guild(
        &self,
        world: &WorldState,
        services: &Services,
        guild: i32,
    ) -> Vec<Founder> {
        let Some(pool) = self.guilds.families.get(&guild) else {
            return Vec::new();
        };
        let config = &services.database.config;
        let keep = group_start_cash(config, KIND_PRIVATE_ENTERPRISE);
        let groups = world.get::<GroupTable>();
        // An earlier place may already have spent part of a family's spare.
        let mut willing: Vec<_> = pool
            .iter()
            .copied()
            .filter_map(|mut f| {
                let Account::Group(g) = f.purse else {
                    unreachable!()
                };
                f.spare = f.spare.min(groups.cash[g as usize] - keep);
                (f.spare >= config.company.least_stake && !self.occupied.contains(&f.purse))
                    .then_some(f)
            })
            .collect();
        willing.sort_unstable_by_key(|f| (Reverse(f.spare), f.purse));
        willing.truncate(config.company.members_max as usize);
        willing
    }

    /// Keep row order for equal merchants. A house then a family breaks the remaining ties.
    pub(crate) fn at(&self, world: &WorldState, services: &Services, node: i32) -> Vec<Founder> {
        let config = &services.database.config;
        let mut list = self.merchants.get(&node).cloned().unwrap_or_default();
        let mut add = |purse, spare| {
            if spare >= config.company.least_stake && !self.occupied.contains(&purse) {
                list.push(Founder { purse, spare });
            }
        };
        if self.houses.contains(&node) {
            let cash = world.get::<NobleState>().cash[node as usize];
            add(Account::Noble(node), cash - held_back(world, config, node));
        }
        let group = family_at_node(world, node);
        let groups = world.get::<GroupTable>();
        if group >= 0 && groups.is_player[group as usize] == 0 {
            let cash = groups.cash[group as usize];
            add(
                Account::Group(group),
                cash - group_start_cash(config, KIND_PRIVATE_ENTERPRISE),
            );
        }
        list.sort_by_key(|f| Reverse(f.spare));
        list
    }
}

pub(crate) fn kind_for(
    world: &WorldState,
    founders: &[Founder],
    guild: bool,
) -> (CompanyKind, Vec<Liability>) {
    use CompanyKind::{General, JointStock, LimitedCompany, LimitedPartnership};
    let wants_limited = |f: &Founder| match f.purse {
        Account::Merchant(row) => {
            i32::from(personality_of(
                world.get::<AgentTable>().trait_id[row as usize],
            )) == CAUTIOUS
        }
        Account::Group(g) => world.get::<GroupTable>().aid_habit[g as usize] != HABIT_CUSTOMARY,
        Account::Noble(_) => true,
        _ => unreachable!("only a merchant, a family or a house can found"),
    };
    let house = |f: &Founder| matches!(f.purse, Account::Noble(_));
    let kind = if founders.is_empty() {
        JointStock
    } else if guild || founders.iter().all(wants_limited) {
        LimitedCompany
    } else if founders.iter().any(house) {
        LimitedPartnership
    } else {
        General
    };
    let liabilities = founders
        .iter()
        .map(|f| {
            if kind == LimitedCompany || house(f) {
                Liability::Limited
            } else {
                Liability::Unlimited
            }
        })
        .collect();
    (kind, liabilities)
}

/// The quoted cost is in hand. Put it into the company without spending a coin on credit.
pub(crate) fn stake_company(
    world: &mut WorldState,
    node: i32,
    cost: i64,
    founders: &[Founder],
    guild: bool,
) -> i32 {
    let (kind, liabilities) = kind_for(world, founders, guild);
    let weights: Vec<_> = founders.iter().map(|f| f.spare).collect();
    let stakes = split(cost, &weights);
    for (f, &stake) in founders.iter().zip(&stakes) {
        top_up(world, f.purse, stake);
    }
    let group = world
        .get_mut::<GroupTable>()
        .add(KIND_COMPANY, node, -1, 0, false);
    let mut members = Vec::with_capacity(founders.len());
    for ((f, stake), liability) in founders.iter().zip(stakes).zip(liabilities) {
        let holder = f.purse;
        pay_stake(world, group, holder, stake);
        members.push(Member {
            holder,
            stake,
            base: stake,
            liability,
            estate_since: -1,
        });
    }
    let largest = members.iter().min_by_key(|m| Reverse(m.stake));
    set_habit(world, group, largest.map(|m| m.holder));
    world
        .get_mut::<Companies>()
        .insert(group, Company::open(kind, members));
    world
        .group_statements
        .record_founding(group as usize, cost, TransferKind::ShareIssue, false);
    group
}

/// A complete, unfunded offer. Counts are in candidate order and then fund payment order.
#[derive(Debug, PartialEq, Eq)]
pub struct ShareOffer {
    pub price: i64,
    pub founders: Vec<i64>,
    pub funds: Vec<(i32, i64)>,
}

pub(crate) fn market_budget(
    world: &WorldState,
    services: &Services,
    founders: &[Founder],
    nation: i32,
) -> i64 {
    let config = &services.database.config;
    let spare: i128 = founders.iter().map(|f| i128::from(f.spare)).sum();
    if spare <= 0 {
        return 0;
    }
    let coins: i128 = subscribing_funds(world, config, nation)
        .into_iter()
        .map(|(_, n)| i128::from(n))
        .sum();
    let ceiling = spare * 1000 / i128::from(config.company.founders_part_permille);
    (spare + coins).min(ceiling).min(i128::from(i64::MAX)) as i64
}

pub(crate) fn plan_offer(
    world: &WorldState,
    services: &Services,
    cost: i64,
    founders: &[Founder],
    nation: i32,
) -> Option<ShareOffer> {
    if cost <= 0 {
        return None;
    }
    let config = &services.database.config;
    let rules = &config.company;
    let price = 1 + (cost - 1) / rules.shares;
    price.checked_mul(rules.shares)?;
    let mut left = rules.shares;
    let parts = founders
        .iter()
        .map(|f| {
            let n = left.min(f.spare.max(0) / price);
            left -= n;
            n
        })
        .collect();
    let subscribed = rules.shares - left;
    if i128::from(subscribed) * 1000
        < i128::from(rules.shares) * i128::from(rules.founders_part_permille)
    {
        return None;
    }
    let funds = place_with_funds(world, config, nation, left, price)?;
    Some(ShareOffer {
        price,
        founders: parts,
        funds,
    })
}

pub(crate) fn place_with_funds(
    world: &WorldState,
    config: &fes_data::SimulationConfig,
    nation: i32,
    mut left: i64,
    price: i64,
) -> Option<Vec<(i32, i64)>> {
    let mut parts = Vec::new();
    for (bank, coins) in subscribing_funds(world, config, nation) {
        let n = left.min(coins / price);
        if n > 0 {
            parts.push((bank, n));
            left -= n;
        }
        if left == 0 {
            break;
        }
    }
    (left == 0).then_some(parts)
}

pub(crate) fn collect_funds(world: &mut WorldState, group: i32, price: i64, funds: &[(i32, i64)]) {
    for &(bank, n) in funds {
        let cost = n * price;
        let paid = transfer(
            world,
            Account::BankFund(bank),
            Account::Group(group),
            cost,
            TransferKind::ShareIssue,
        );
        assert_eq!(paid, cost, "the fund subscribed only what it could pay");
        world
            .get_mut::<CompanyShareTable>()
            .add(group, fund_holder(bank), n);
    }
}

fn pay_stake(world: &mut WorldState, group: i32, holder: Account, stake: i64) {
    let paid = transfer(
        world,
        holder,
        Account::Group(group),
        stake,
        TransferKind::ShareIssue,
    );
    assert_eq!(paid, stake, "each founder can pay its stake");
    if let Account::Merchant(row) = holder {
        world
            .get_mut::<IncomeTaxState>()
            .move_merchant_capital(row as usize, -stake);
    }
}

fn set_habit(world: &mut WorldState, group: i32, largest: Option<Account>) {
    if let Some(Account::Group(family)) = largest {
        let groups = world.get_mut::<GroupTable>();
        groups.aid_habit[group as usize] = groups.aid_habit[family as usize];
    }
}

pub(crate) fn stock_company(
    world: &mut WorldState,
    node: i32,
    founders: &[Founder],
    offer: ShareOffer,
) -> i32 {
    let group = world
        .get_mut::<GroupTable>()
        .add(KIND_COMPANY, node, -1, 0, false);
    let mut company = Company::open(CompanyKind::JointStock, Vec::new());
    company.form = StakeForm::Traded;
    let largest = founders
        .iter()
        .zip(&offer.founders)
        .min_by_key(|(_, n)| Reverse(**n));
    set_habit(world, group, largest.map(|(f, _)| f.purse));
    for (f, n) in founders.iter().zip(offer.founders) {
        if n == 0 {
            continue;
        }
        let id = match f.purse {
            Account::Merchant(m) => merchant_holder(m),
            Account::Group(g) => g,
            Account::Noble(h) => house_holder(h),
            _ => unreachable!("a candidate for founding"),
        };
        top_up(world, f.purse, n * offer.price);
        pay_stake(world, group, f.purse, n * offer.price);
        world.get_mut::<CompanyShareTable>().add(group, id, n);
        company.shares += n;
    }
    collect_funds(world, group, offer.price, &offer.funds);
    company.shares += offer.funds.iter().map(|&(_, n)| n).sum::<i64>();
    let capital = company.shares * offer.price;
    world.get_mut::<Companies>().insert(group, company);
    world
        .group_statements
        .record_founding(group as usize, capital, TransferKind::ShareIssue, true);
    group
}
