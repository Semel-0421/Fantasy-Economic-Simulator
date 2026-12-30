//! The purses that can found a company in their own town (NC3, NC5).
use super::Companies;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{group_start_cash, KIND_PRIVATE_ENTERPRISE};
use crate::agents::intermediation::partnership::assets::founding_debts;
use crate::agents::local_rule::held_back;
use crate::agents::merchants::capital_start;
use crate::agents::merchants::coins_at_bank::ready_coins;
use crate::agents::merchants::exits::{dormancy::is_dormant, on_own_account};
use crate::agents::money_ledger::family_at_node;
use crate::agents::{AgentTable, ContractTable, GroupTable, NobleState};
use crate::context::Services;
use crate::stats::Account;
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

/// Everyone has one home. Read the merchants and the outstanding obligations once a year.
#[derive(Default)]
pub(crate) struct Candidates {
    merchants: BTreeMap<i32, Vec<Founder>>,
    houses: BTreeSet<i32>,
    occupied: BTreeSet<Account>,
}

impl Candidates {
    pub(crate) fn of(world: &WorldState, services: &Services) -> Self {
        let config = &services.database.config;
        let nodes = services.get::<NodeTable>();
        let mut all = Self::default();
        if let Some(book) = world.try_get::<Companies>() {
            all.occupied.extend(
                book.iter()
                    .flat_map(|(_, c)| c.members.iter().map(|m| m.holder)),
            );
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
