//! `lot_owner_currency` of every titled account, read once per pricing pass. The pass reads it for
//! each lot it surveys or walks; the tables it reads (household cores, merchant homes, facility
//! and group nodes, continents) do not change while the pass runs.
use crate::agents::{AgentTable, FacilityTable, GroupTable};
use crate::stats::Account;
use crate::world::NodeTable;
use crate::WorldState;

/// Per account kind and id: the currency `lot_owner_currency` gives (`None` where it gives none).
pub(super) struct OwnerCurrencies {
    continents: i32,
    household: Vec<Option<i32>>,
    merchant: Vec<Option<i32>>,
    facility: Vec<Option<i32>>,
    group: Vec<Option<i32>>,
}

impl OwnerCurrencies {
    pub(super) fn new(world: &WorldState, nodes: &NodeTable) -> Self {
        let continent = |home: i32| nodes.continent.get(home as usize).copied();
        let homes = |homes: Option<&Vec<i32>>| -> Vec<Option<i32>> {
            homes.map_or_else(Vec::new, |homes| {
                homes.iter().map(|&home| continent(home)).collect()
            })
        };
        let household = (0..nodes.count() as i32)
            .map(|id| {
                if world.household_account_node(id) == id {
                    continent(id)
                } else {
                    None
                }
            })
            .collect();
        Self {
            continents: nodes.continent_count(),
            household,
            merchant: homes(world.try_get::<AgentTable>().map(|t| &t.home)),
            facility: homes(world.try_get::<FacilityTable>().map(|t| &t.node)),
            group: homes(world.try_get::<GroupTable>().map(|t| &t.node)),
        }
    }

    /// `lot_owner_currency(world, nodes, owner)` as it was when the pass began.
    #[inline]
    pub(super) fn of(&self, owner: Account) -> Option<i32> {
        let read = |table: &[Option<i32>], id: i32| table.get(id as usize).copied().flatten();
        match owner {
            Account::Player(currency) => {
                (0..self.continents).contains(&currency).then_some(currency)
            }
            Account::Households(id) => read(&self.household, id),
            Account::Merchant(id) => read(&self.merchant, id),
            Account::Facility(id) => read(&self.facility, id),
            Account::Group(id) => read(&self.group, id),
            _ => None,
        }
    }
}
