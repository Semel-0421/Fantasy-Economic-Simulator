use crate::agents::cargo::{guild_hall_city, merchant_holder, warehouse_holder};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::merchants::exits::estate::estate_goods;
use crate::agents::requests::Poster;
use crate::agents::{AgentTable, CargoTable, FacilityTable, InputStore, RequestBoard};
use crate::economy::{markets::InventoryBasis, MarketStore};
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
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
        if let Some((basis, book)) =
            basis.and_then(|basis| basis.book_cost().map(|book| (basis, book)))
        {
            self.known_units += units;
            self.legal_cost += i128::from(book);
            self.group_cost += i128::from(
                basis
                    .group
                    .filter(|&(owner, _)| owner == group)
                    .map_or(book, |(_, cost)| cost),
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
        let Some((basis, book)) = line
            .basis
            .and_then(|basis| basis.book_cost().map(|book| (basis, book)))
        else {
            continue;
        };
        let note = by_group
            .entry(line.group)
            .or_default()
            .entry(line.continent)
            .or_insert_with(|| InventoryNote {
                continent: line.continent,
                ..Default::default()
            });
        note.evidenced_sale_units += journal.goods()[line.goods_index].qty;
        note.evidenced_cost_of_sales += i128::from(basis.group.map_or(book, |(_, cost)| cost));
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
    for (owner, node, _, lot) in estate_goods(world) {
        if let Some(group) = owner_group(world, owner) {
            let currency = lot
                .basis_currency
                .unwrap_or_else(|| node_currency(nodes, node));
            totals.entry((group, currency)).or_default().add(
                group,
                i64::from(lot.units),
                lot.basis,
            );
        }
    }
    totals
}

pub(crate) fn group_inventory(
    world: &WorldState,
    nodes: &NodeTable,
) -> BTreeMap<(i32, i32), MarketInventory> {
    let mut totals = market_inventory(world, nodes);
    let facilities = world.try_get::<FacilityTable>();
    for (holder, _, lot) in world
        .try_get::<CargoTable>()
        .into_iter()
        .flat_map(CargoTable::basis_lots)
    {
        let Some((group, node)) =
            cargo_inventory_owner(world, holder, lot.title.map(|(owner, _)| owner))
        else {
            continue;
        };
        let currency = lot
            .basis_currency
            .unwrap_or_else(|| node_currency(nodes, node));
        totals
            .entry((group, currency))
            .or_default()
            .add(group, i64::from(lot.units), lot.basis);
    }
    if let (Some(facilities), Some(inputs)) = (facilities, world.try_get::<InputStore>()) {
        add_input_inventory(nodes, facilities, inputs, &mut totals);
    }
    if let Some(board) = world.try_get::<RequestBoard>() {
        add_flight_inventory(world, nodes, board, &mut totals);
    }
    totals
}

fn add_input_inventory(
    nodes: &NodeTable,
    facilities: &FacilityTable,
    inputs: &InputStore,
    totals: &mut BTreeMap<(i32, i32), MarketInventory>,
) {
    for (facility, (&group, &node)) in facilities.group.iter().zip(&facilities.node).enumerate() {
        if group < 0 {
            continue;
        }
        for slot in inputs.slots(facility) {
            for lot in inputs.lots(facility, slot.good) {
                totals
                    .entry((group, nodes.continent[node as usize]))
                    .or_default()
                    .add(group, lot.units, lot.basis);
            }
        }
    }
}

fn add_flight_inventory(
    world: &WorldState,
    nodes: &NodeTable,
    board: &RequestBoard,
    totals: &mut BTreeMap<(i32, i32), MarketInventory>,
) {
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

fn cargo_inventory_owner(
    world: &WorldState,
    holder: i32,
    title: Option<Account>,
) -> Option<(i32, i32)> {
    if let Some(owner) = title {
        return owner_group(world, owner).map(|group| (group, owner.node(world)));
    }
    if guild_hall_city(holder).is_some() {
        return None;
    }
    if holder >= merchant_holder(0) {
        let row = (holder - merchant_holder(0)) as usize;
        let table = world.try_get::<AgentTable>()?;
        let group = *table.group.get(row)?;
        return (group >= 0).then_some((group, *table.home.get(row)?));
    }
    if holder < warehouse_holder(0) {
        return None;
    }
    let row = (holder - warehouse_holder(0)) as usize;
    let table = world.try_get::<FacilityTable>()?;
    let group = *table.group.get(row)?;
    (group >= 0 && table.owner[row] != OWNER_PLAYER && table.warehouse_claim_until[row] < 0)
        .then_some((group, *table.node.get(row)?))
}
