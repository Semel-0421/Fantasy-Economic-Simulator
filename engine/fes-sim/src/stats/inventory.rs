use crate::agents::cargo::{guild_hall_of, merchant_holder, warehouse_holder};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::requests::Poster;
use crate::agents::{AgentTable, CargoTable, FacilityTable, InputStore, RequestBoard};
use crate::economy::{markets::InventoryBasis, MarketStore};
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use std::collections::BTreeMap;

/// Market inventory in the settlement currency.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarketInventory {
    pub known_units: i64,
    pub unknown_units: i64,
    pub legal_cost: i128,
    pub group_cost: i128,
}

impl MarketInventory {
    pub(crate) fn add(&mut self, group: i32, units: i64, basis: Option<InventoryBasis>) {
        if let Some(basis) = basis {
            self.known_units += units;
            self.legal_cost += i128::from(basis.book);
            self.group_cost += i128::from(
                basis
                    .group
                    .filter(|&(owner, _)| owner == group)
                    .map_or(basis.book, |(_, cost)| cost),
            );
        } else {
            self.unknown_units += units;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExternalInventoryCost {
    pub goods_index: usize,
    pub group: i32,
    pub continent: i32,
    pub basis: Option<InventoryBasis>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InventoryNote {
    pub continent: i32,
    pub inventory: MarketInventory,
    pub evidenced_sale_units: i64,
    pub evidenced_cost_of_sales: i128,
}

/// Compact filing notes. Transaction detail stays in the separately decoded quarter archive.
pub type InventoryNotes = BTreeMap<i32, BTreeMap<i32, Vec<InventoryNote>>>;

pub(crate) fn close_notes(
    notes: &mut InventoryNotes,
    turn: i32,
    inventory: &[(i32, i32, MarketInventory)],
    journal: &crate::stats::Journal,
) {
    let mut by_group = BTreeMap::<i32, BTreeMap<i32, InventoryNote>>::new();
    for &(group, continent, inventory) in inventory {
        by_group.entry(group).or_default().insert(
            continent,
            InventoryNote {
                continent,
                inventory,
                ..Default::default()
            },
        );
    }
    for line in journal.external_inventory_costs() {
        let Some(basis) = line.basis else { continue };
        let note = by_group
            .entry(line.group)
            .or_default()
            .entry(line.continent)
            .or_insert_with(|| InventoryNote {
                continent: line.continent,
                ..Default::default()
            });
        note.evidenced_sale_units += journal.goods()[line.goods_index].qty;
        note.evidenced_cost_of_sales +=
            i128::from(basis.group.map_or(basis.book, |(_, cost)| cost));
    }
    notes.insert(
        turn,
        by_group
            .into_iter()
            .map(|(group, rows)| (group, rows.into_values().collect()))
            .collect(),
    );
    while notes.len() > 5 {
        notes.pop_first();
    }
}

pub(crate) fn owner_group(world: &WorldState, account: Account) -> Option<i32> {
    match account {
        Account::Group(id) => Some(id),
        Account::Facility(id) => world
            .try_get::<FacilityTable>()?
            .group
            .get(id as usize)
            .copied(),
        Account::Merchant(id) => world
            .try_get::<AgentTable>()?
            .group
            .get(id as usize)
            .copied(),
        _ => None,
    }
    .filter(|&group| group >= 0)
}

/// Group and currency are separate keys to retain the original form of each cost.
pub fn market_inventory(
    world: &WorldState,
    nodes: &NodeTable,
) -> BTreeMap<(i32, i32), MarketInventory> {
    let Some(markets) = world.try_get::<MarketStore>() else {
        return BTreeMap::new();
    };
    let mut totals = BTreeMap::<_, MarketInventory>::new();
    for (cell, lot) in markets.titled_lots() {
        let Some(group) = owner_group(world, lot.owner) else {
            continue;
        };
        let continent = lot
            .basis_currency
            .unwrap_or(nodes.continent[markets.market_for_cell(cell) as usize]);
        totals
            .entry((group, continent))
            .or_default()
            .add(group, i64::from(lot.units), lot.basis);
    }
    totals
}

pub(crate) fn group_inventory(
    world: &WorldState,
    nodes: &NodeTable,
) -> BTreeMap<(i32, i32), MarketInventory> {
    let mut totals = market_inventory(world, nodes);
    let facilities = world.try_get::<FacilityTable>();
    if let Some(cargo) = world.try_get::<CargoTable>() {
        let merchants = world.try_get::<AgentTable>();
        for (holder, _, lot) in cargo.basis_lots() {
            if guild_hall_of(holder).is_some() {
                continue;
            }
            if let Some((group, node)) =
                cargo_party(holder, merchants, facilities).filter(|&(group, _)| group >= 0)
            {
                totals
                    .entry((
                        group,
                        lot.basis_currency.unwrap_or(nodes.continent[node as usize]),
                    ))
                    .or_default()
                    .add(group, i64::from(lot.units), lot.basis);
            }
        }
    }
    if let (Some(facilities), Some(inputs)) = (facilities, world.try_get::<InputStore>()) {
        for (facility, (&group, &node)) in facilities.group.iter().zip(&facilities.node).enumerate()
        {
            if group < 0 {
                continue;
            }
            for lot in inputs
                .slots(facility)
                .iter()
                .flat_map(|slot| inputs.lots(facility, slot.good))
            {
                totals
                    .entry((group, nodes.continent[node as usize]))
                    .or_default()
                    .add(group, lot.units, lot.basis);
            }
        }
    }
    if let Some(board) = world.try_get::<RequestBoard>() {
        for flight in board.flights() {
            let Poster::Facility(facility) = flight.poster else {
                continue;
            };
            if let Some(group) = owner_group(world, Account::Facility(facility)) {
                totals
                    .entry((group, nodes.continent[flight.node as usize]))
                    .or_default()
                    .add(group, flight.qty, flight.basis);
            }
        }
    }
    totals
}

fn cargo_party(
    holder: i32,
    merchants: Option<&AgentTable>,
    facilities: Option<&FacilityTable>,
) -> Option<(i32, i32)> {
    if holder >= merchant_holder(0) {
        let a = (holder - merchant_holder(0)) as usize;
        merchants
            .and_then(|table| table.group.get(a).zip(table.home.get(a)))
            .map(|(&g, &n)| (g, n))
    } else if holder >= warehouse_holder(0) {
        let f = (holder - warehouse_holder(0)) as usize;
        facilities
            .and_then(|table| {
                table.group.get(f).zip(table.node.get(f)).filter(|_| {
                    table.owner[f] != OWNER_PLAYER && table.warehouse_claim_until[f] < 0
                })
            })
            .map(|(&g, &n)| (g, n))
    } else {
        None
    }
}
