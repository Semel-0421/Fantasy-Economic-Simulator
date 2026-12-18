//! Checks that compare a world with the one seen at the previous observation: the set of markets,
//! the rows of the group, facility and merchant tables, and the market lots.
use super::{fail, Check};
use fes_sim::agents::cargo::{guild_hall_of, merchant_holder, warehouse_holder, PLAYER_CART};
use fes_sim::agents::groups::{KIND_CLOSED_COMPANY, KIND_COMPANY_ESTATE, KIND_GUILD};
use fes_sim::agents::{AgentTable, CargoTable, FacilityTable, GroupTable, PurseState};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{SimEventRecord, WorldState};
use std::collections::BTreeSet;

#[derive(Clone, PartialEq, Eq)]
struct Markets {
    markets: usize,
    cell_start: Vec<i32>,
    cell_count: Vec<i32>,
    cell_good: Vec<i32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Group {
    kind: u8,
    node: i32,
    is_player: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Facility {
    node: i32,
    def_index: i32,
    owner: i32,
}

#[derive(Clone, Copy)]
struct Lot {
    sequence: u64,
    cell: usize,
    owner: Account,
    units: i32,
}

/// What the previous observation saw.
#[derive(Default)]
pub struct Identity {
    markets: Option<Markets>,
    rows: Option<(Vec<Group>, Vec<Facility>, usize)>,
    /// Sorted by sequence.
    lots: Option<Vec<Lot>>,
    /// The highest lot sequence ever seen.
    high_water: Option<u64>,
}

impl Identity {
    /// The number of markets, each market's cells and each cell's good never change.
    pub fn markets(&mut self, world: &WorldState) -> Check {
        let store = world.get::<MarketStore>();
        let now = Markets {
            markets: store.market_count(),
            cell_start: store.market_cell_start.clone(),
            cell_count: store.market_cell_count.clone(),
            cell_good: store.cell_good.clone(),
        };
        let Some(before) = self.markets.replace(now.clone()) else {
            return Ok(());
        };
        if before.markets != now.markets || before.cell_good.len() != now.cell_good.len() {
            return fail(format!(
                "{} markets with {} cells became {} markets with {} cells",
                before.markets,
                before.cell_good.len(),
                now.markets,
                now.cell_good.len()
            ));
        }
        if let Some(m) = (0..now.cell_start.len()).find(|&m| {
            before.cell_start.get(m) != now.cell_start.get(m)
                || before.cell_count.get(m) != now.cell_count.get(m)
        }) {
            return fail(format!("market {m}: its cell range changed"));
        }
        if let Some(cell) =
            (0..now.cell_good.len()).find(|&c| before.cell_good[c] != now.cell_good[c])
        {
            return fail(format!(
                "cell {cell}: good {} became {}",
                before.cell_good[cell], now.cell_good[cell]
            ));
        }
        Ok(())
    }

    /// Group, facility and merchant rows are never removed. A group keeps its node and player
    /// flag, and its kind changes only when a company closes. A facility keeps its node; its use
    /// changes only with a `FacilityRepurposed` event and its owner only with a bankruptcy,
    /// seizure or auction event naming it (or an applied player command); a `FacilityFounded`
    /// event names a row added this turn.
    pub fn rows(&mut self, world: &WorldState, events: &[SimEventRecord]) -> Check {
        let groups = world.get::<GroupTable>();
        let facilities = world.get::<FacilityTable>();
        let merchants = world.get::<AgentTable>().count();
        let now_groups: Vec<Group> = (0..groups.count())
            .map(|g| Group {
                kind: groups.kind[g],
                node: groups.node[g],
                is_player: groups.is_player[g],
            })
            .collect();
        let now_facilities: Vec<Facility> = (0..facilities.count())
            .map(|f| Facility {
                node: facilities.node[f],
                def_index: facilities.def_index[f],
                owner: facilities.owner[f],
            })
            .collect();
        let before = self
            .rows
            .replace((now_groups.clone(), now_facilities.clone(), merchants));
        let Some((old_groups, old_facilities, old_merchants)) = before else {
            return Ok(());
        };
        if now_groups.len() < old_groups.len()
            || now_facilities.len() < old_facilities.len()
            || merchants < old_merchants
        {
            return fail(format!(
                "rows removed: groups {} -> {}, facilities {} -> {}, merchants {old_merchants} -> {merchants}",
                old_groups.len(),
                now_groups.len(),
                old_facilities.len(),
                now_facilities.len()
            ));
        }
        for (g, (old, new)) in old_groups.iter().zip(&now_groups).enumerate() {
            let closed = matches!(new.kind, KIND_CLOSED_COMPANY | KIND_COMPANY_ESTATE);
            if old.node != new.node
                || old.is_player != new.is_player
                || (old.kind != new.kind && !closed)
            {
                return fail(format!(
                    "group {g}: kind {} node {} player {} became kind {} node {} player {}",
                    old.kind, old.node, old.is_player, new.kind, new.node, new.is_player
                ));
            }
        }
        let mut repurposed = BTreeSet::new();
        let mut transferred = BTreeSet::new();
        let mut founded = Vec::new();
        let mut command = false;
        for event in events {
            match event {
                SimEventRecord::FacilityRepurposed(e) => drop(repurposed.insert(e.facility)),
                SimEventRecord::FacilityFounded(e) => founded.push(e.facility),
                SimEventRecord::FacilityBankrupt(e) => drop(transferred.insert(e.facility)),
                SimEventRecord::NpcLoanDefaulted(e) => drop(transferred.insert(e.facility)),
                SimEventRecord::CollateralSeized(e) => drop(transferred.insert(e.facility)),
                SimEventRecord::AuctionClosed(e) => drop(transferred.insert(e.facility)),
                SimEventRecord::CommandApplied { .. } => command = true,
                _ => {}
            }
        }
        for (f, (old, new)) in old_facilities.iter().zip(&now_facilities).enumerate() {
            let id = f as i32;
            if old.node != new.node {
                return fail(format!(
                    "facility {f}: node {} became {}",
                    old.node, new.node
                ));
            }
            if old.def_index != new.def_index && !repurposed.contains(&id) && !command {
                return fail(format!(
                    "facility {f}: use {} became {} with no FacilityRepurposed event",
                    old.def_index, new.def_index
                ));
            }
            if old.owner != new.owner && !transferred.contains(&id) && !command {
                return fail(format!(
                    "facility {f}: owner {} became {} with no bankruptcy, seizure or auction event",
                    old.owner, new.owner
                ));
            }
        }
        let added = old_facilities.len() as i32..now_facilities.len() as i32;
        if let Some(f) = founded.iter().find(|f| !added.contains(f)) {
            return fail(format!(
                "FacilityFounded names facility {f}, not a row added this turn ({added:?})"
            ));
        }
        Ok(())
    }

    /// Market lots keep their identity: sequences are unique and rise within a cell; a lot seen
    /// before stays in its cell with its owner and never gains units; a lot not seen before has a
    /// sequence above every sequence seen so far.
    pub fn lots(&mut self, world: &WorldState) -> Check {
        let store = world.get::<MarketStore>();
        let mut now: Vec<Lot> = Vec::new();
        let mut order = Ok(());
        for (cell, lot) in store.titled_lots() {
            if let Some(last) = now.last() {
                if last.cell == cell && last.sequence >= lot.sequence && order.is_ok() {
                    order = fail(format!(
                        "market cell {cell}: lot {} follows lot {}",
                        lot.sequence, last.sequence
                    ));
                }
            }
            now.push(Lot {
                sequence: lot.sequence,
                cell,
                owner: lot.owner,
                units: lot.units,
            });
        }
        now.sort_by_key(|lot| lot.sequence);
        let top = now.last().map(|lot| lot.sequence);
        let old_high = self.high_water;
        self.high_water = self.high_water.max(top);
        let twice = now.windows(2).find(|w| w[0].sequence == w[1].sequence);
        let twice = twice.map(|w| (w[0].sequence, w[0].cell, w[1].cell));
        let before = self.lots.replace(now);
        let now = self.lots.as_deref().unwrap_or_default();
        order?;
        if let Some((sequence, a, b)) = twice {
            return fail(format!("lot {sequence} is in cell {a} and in cell {b}"));
        }
        let Some(before) = before else {
            return Ok(());
        };
        for lot in now {
            match before.binary_search_by_key(&lot.sequence, |old| old.sequence) {
                Ok(at) => {
                    let old = before[at];
                    if old.cell != lot.cell || old.owner != lot.owner || lot.units > old.units {
                        return fail(format!(
                            "lot {}: cell {} owner {:?} {} units became cell {} owner {:?} {} units",
                            lot.sequence, old.cell, old.owner, old.units, lot.cell, lot.owner, lot.units
                        ));
                    }
                }
                Err(_) if old_high.is_some_and(|high| lot.sequence <= high) => {
                    return fail(format!(
                        "lot {} in cell {} ({} units) appeared below the highest sequence seen before ({old_high:?})",
                        lot.sequence, lot.cell, lot.units
                    ));
                }
                Err(_) => {}
            }
        }
        Ok(())
    }
}

/// Goods are held by someone who exists: each market lot's owner is a row of its table, and each
/// cargo row's holder is the player's cart, a facility's warehouse, a merchant or a guild's hall.
pub fn holders(world: &WorldState, nodes: &NodeTable) -> Check {
    let facilities = world.get::<FacilityTable>().count() as i32;
    let merchants = world.get::<AgentTable>().count() as i32;
    let groups = world.get::<GroupTable>();
    let continents = world.get::<PurseState>().continent_count as i32;
    let node_count = nodes.count() as i32;
    for (cell, lot) in world.get::<MarketStore>().titled_lots() {
        let known = match lot.owner {
            Account::Households(n) => (0..node_count).contains(&n),
            Account::Merchant(a) => (0..merchants).contains(&a),
            Account::Facility(f) => (0..facilities).contains(&f),
            Account::Group(g) => (0..groups.count() as i32).contains(&g),
            Account::Player(c) => (0..continents).contains(&c),
            _ => false,
        };
        if !known {
            return fail(format!(
                "market cell {cell}: lot {} belongs to {:?}, which does not exist",
                lot.sequence, lot.owner
            ));
        }
    }
    let cargo = world.get::<CargoTable>();
    let (warehouses, carriers) = (warehouse_holder(0), merchant_holder(0));
    for row in 0..cargo.count() {
        let holder = cargo.holders()[row];
        let known = if holder == PLAYER_CART {
            true
        } else if let Some(guild) = guild_hall_of(holder) {
            groups.kind.get(guild as usize) == Some(&KIND_GUILD)
        } else if holder >= carriers {
            holder - carriers < merchants
        } else {
            holder >= warehouses && holder - warehouses < facilities
        };
        if !known {
            return fail(format!(
                "cargo row {row}: holder {holder} (good {}) is no cart, warehouse, merchant or guild hall",
                cargo.goods()[row]
            ));
        }
    }
    Ok(())
}
