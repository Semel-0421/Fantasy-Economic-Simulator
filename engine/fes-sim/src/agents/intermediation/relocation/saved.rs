use super::super::state::{saved_record, Reader, Wire, Writer};
use crate::agents::{AgentTable, GroupTable};
use crate::stats::Account;
use crate::{SimClock, WorldState};
use fes_core::io::IoError;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const HOLDER_BASE: i32 = 5 << 28;
pub(super) const HOLDER_LIMIT: i32 = 6 << 28;

saved_record!(Stock {
    owner: Account,
    good: i32,
    source_cell: Option<i32>,
    source_holder: Option<i32>,
    locked_holder: i32,
});

saved_record!(ManifestItem {
    cash_owner: Option<Account>,
    stock: Option<Stock>,
    unit_value: i64,
    total: i64,
    waiting: i64,
    arrived: i64,
    returned: i64,
});

saved_record!(Portion {
    item: i32,
    units: i64
});
saved_record!(Trip {
    row: i32,
    arrival: i32,
    upkeep: i64,
    paid_through: i32,
    upkeep_node: i32,
    returning: bool,
    portions: Vec<Portion>,
});

saved_record!(Move {
    origin: i32,
    destination: i32,
    decided: i32,
    ready_turn: i32,
    cap: i64,
    fixed_cost: i64,
    outward_weeks: i32,
    return_weeks: i32,
    wallet: i32,
    returning: bool,
    moving_home: Vec<i32>,
    parked: Vec<i32>,
    trips: Vec<Trip>,
    manifest: Vec<ManifestItem>,
    last_dispatch: Option<i32>,
});

saved_record!(Wallet {
    group: i32,
    origin: i32,
    cash: i64,
});
saved_record!(LocationChange {
    turn: i32,
    previous_node: i32
});
saved_record!(CourierReturn {
    company: i32,
    origin: i32,
    trip: Trip
});

/// Keep empty wallet identities and previous locations while archived postings can reference them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Relocations {
    pub(super) moves: BTreeMap<i32, Move>,
    pub(super) returns: BTreeMap<i32, CourierReturn>,
    wallets: Vec<Wallet>,
    history: BTreeMap<Account, Vec<LocationChange>>,
    next_stock: i32,
}

#[cfg(feature = "probe")]
impl Relocations {
    pub(crate) fn census(&self, census: &mut crate::probe::census::Census) {
        census.count("relocations.moves", self.moves.len());
        census.count("relocations.returns", self.returns.len());
        census.count("relocations.wallets", self.wallets.len());
        let changes = self.history.values().map(Vec::len);
        census.count("relocations.history", changes.sum());
    }
}

impl Relocations {
    pub(crate) fn is_empty(&self) -> bool {
        self.wallets.is_empty()
    }

    pub(crate) fn account_node(&self, id: i32) -> Option<i32> {
        self.wallets.get(id as usize).map(|wallet| wallet.origin)
    }

    pub(crate) fn account_group(&self, id: i32) -> Option<i32> {
        self.wallets.get(id as usize).map(|wallet| wallet.group)
    }

    pub(crate) fn account_cash(&self, id: i32) -> Option<i64> {
        self.wallets.get(id as usize).map(|wallet| wallet.cash)
    }

    pub(crate) fn locked_cash_for_group(&self, group: i32) -> i64 {
        self.moves
            .get(&group)
            .and_then(|movement| self.account_cash(movement.wallet))
            .unwrap_or(0)
    }

    /// The coins of `owner` in a relocation's wallet, and where the wallet was filled.
    pub(crate) fn coins_of(&self, owner: Account) -> Option<(i32, i64)> {
        self.moves.values().find_map(|movement| {
            let item = movement.manifest.iter();
            let mut item = item.filter(|item| item.cash_owner == Some(owner));
            item.next()
                .map(|item| (movement.origin, item.total - item.returned))
        })
    }

    pub(crate) fn account_cash_mut(&mut self, id: i32) -> &mut i64 {
        &mut self.wallets[id as usize].cash
    }

    pub(crate) fn balances(&self) -> impl Iterator<Item = (i32, i64)> + '_ {
        self.wallets
            .iter()
            .enumerate()
            .filter(|(_, wallet)| wallet.cash != 0)
            .map(|(id, wallet)| (id as i32, wallet.cash))
    }

    pub(super) fn wallet(&mut self, group: i32, origin: i32) -> i32 {
        let id = i32::try_from(self.wallets.len()).expect("relocation wallet ID");
        self.wallets.push(Wallet {
            group,
            origin,
            cash: 0,
        });
        id
    }

    pub(super) fn stock_holder(&mut self) -> i32 {
        let id = HOLDER_BASE + self.next_stock;
        assert!(id < HOLDER_LIMIT);
        self.next_stock += 1;
        id
    }

    pub(super) fn note_location(&mut self, account: Account, turn: i32, previous_node: i32) {
        self.history
            .entry(account)
            .or_default()
            .push(LocationChange {
                turn,
                previous_node,
            });
    }

    pub(crate) fn node_after_period(&self, account: Account, closing_turn: i32) -> Option<i32> {
        let history = self.history.get(&account)?;
        history
            .get(history.partition_point(|event| event.turn <= closing_turn))
            .map(|event| event.previous_node)
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        self.wallets.write(writer);
        self.moves.write(writer);
        self.returns.write(writer);
        self.history.write(writer);
        self.next_stock.write(writer);
    }

    pub(crate) fn read(reader: &mut Reader) -> Result<Self, IoError> {
        let record = Self {
            wallets: Vec::read(reader)?,
            moves: BTreeMap::read(reader)?,
            returns: BTreeMap::read(reader)?,
            history: BTreeMap::read(reader)?,
            next_stock: i32::read(reader)?,
        };
        if !record.valid_wire() {
            return Err(IoError::InvalidLength);
        }
        Ok(record)
    }

    fn valid_wire(&self) -> bool {
        if !(0..HOLDER_LIMIT - HOLDER_BASE).contains(&self.next_stock)
            || self
                .wallets
                .iter()
                .any(|wallet| wallet.origin < 0 || wallet.group < 0 || wallet.cash < 0)
            || self.history.iter().any(|(account, history)| {
                !matches!(account, Account::Group(id) | Account::Merchant(id) if *id >= 0)
                    || history.is_empty()
                    || history
                        .iter()
                        .any(|event| event.turn < 0 || event.previous_node < 0)
                    || !history.windows(2).all(|pair| pair[0].turn < pair[1].turn)
            })
        {
            return false;
        }
        let mut occupied_wallets = BTreeSet::new();
        let mut occupied_stock = BTreeSet::new();
        self.moves.iter().all(|(&group, movement)| {
            occupied_wallets.insert(movement.wallet)
                && self.account_group(movement.wallet) == Some(group)
                && self.account_node(movement.wallet) == Some(movement.origin)
                && movement.valid(&mut occupied_stock)
                && Some(movement.cash_remaining())
                    == self.account_cash(movement.wallet).map(i128::from)
        }) && self
            .balances()
            .all(|(id, _)| occupied_wallets.contains(&id))
            && self.returns.iter().all(|(&row, trip)| {
                row >= 0
                    && trip.company >= 0
                    && trip.origin >= 0
                    && trip.trip.row == row
                    && trip.trip.returning
                    && trip.trip.portions.is_empty()
                    && trip.trip.valid()
            })
    }

    pub(crate) fn valid_world(&self, world: &WorldState, node_count: usize) -> bool {
        let (Some(groups), Some(agents), Some(clock)) = (
            world.try_get::<GroupTable>(),
            world.try_get::<AgentTable>(),
            world.try_get::<SimClock>(),
        ) else {
            return self.is_empty();
        };
        self.wallets.iter().all(|wallet| {
            (wallet.group as usize) < groups.count() && (wallet.origin as usize) < node_count
        }) && self.moves.iter().all(|(&group, movement)| {
            groups.node[group as usize] == movement.origin
                && (movement.destination as usize) < node_count
                && movement.decided <= clock.turn
                && movement
                    .trips
                    .iter()
                    .all(|trip| (trip.upkeep_node as usize) < node_count)
                && movement
                    .rows()
                    .all(|row| agents.group.get(row as usize) == Some(&group))
        }) && self.returns.iter().all(|(&row, trip)| {
            agents.group.get(row as usize) == Some(&trip.company)
                && (trip.origin as usize) < node_count
                && (trip.trip.upkeep_node as usize) < node_count
        }) && super::assets::valid_world(world, self.moves.values())
            && self.history.iter().all(|(&account, history)| {
                let known = match account {
                    Account::Group(id) => (id as usize) < groups.count(),
                    Account::Merchant(id) => (id as usize) < agents.count(),
                    _ => false,
                };
                known
                    && history.iter().all(|event| {
                        event.turn <= clock.turn && (event.previous_node as usize) < node_count
                    })
            })
    }
}

impl Move {
    pub(super) fn rows(&self) -> impl Iterator<Item = i32> + '_ {
        self.moving_home
            .iter()
            .copied()
            .chain(self.parked.iter().copied())
            .chain(self.trips.iter().map(|trip| trip.row))
    }

    pub(super) fn cash_remaining(&self) -> i128 {
        self.manifest
            .iter()
            .filter(|item| item.cash_owner.is_some())
            .map(|item| i128::from(item.total - item.returned))
            .sum()
    }

    fn valid(&self, stock_holders: &mut BTreeSet<i32>) -> bool {
        if self.origin < 0
            || self.destination < 0
            || self.origin == self.destination
            || self.decided < 0
            || self.ready_turn < self.decided
            || self.cap <= 0
            || self.fixed_cost < 0
            || self.outward_weeks < 1
            || self.return_weeks < 1
            || self.rows().any(|row| row < 0)
            || self.last_dispatch.is_some_and(|day| day < self.decided)
        {
            return false;
        }
        let mut in_flight = vec![0i128; self.manifest.len()];
        let mut travelling: BTreeSet<_> = self.parked.iter().copied().collect();
        if travelling.len() != self.parked.len() {
            return false;
        }
        for trip in &self.trips {
            if !travelling.insert(trip.row)
                || trip.arrival <= self.decided
                || !trip.valid()
                || !trip.count_portions(&self.manifest, &mut in_flight, self.cap)
            {
                return false;
            }
        }
        self.manifest.iter().zip(in_flight).all(|(item, flying)| {
            let valid_asset = match (item.cash_owner, &item.stock) {
                (Some(Account::Group(_) | Account::Merchant(_)), None) => item.unit_value == 1,
                (None, Some(stock)) => {
                    stock.good >= 0
                        && stock
                            .source_cell
                            .xor(stock.source_holder)
                            .is_some_and(|source| source >= 0)
                        && (HOLDER_BASE..HOLDER_LIMIT).contains(&stock.locked_holder)
                        && stock_holders.insert(stock.locked_holder)
                }
                _ => false,
            };
            valid_asset
                && item.unit_value >= 0
                && item.total > 0
                && item.waiting >= 0
                && item.arrived >= 0
                && item.returned >= 0
                && i128::from(item.waiting)
                    + i128::from(item.arrived)
                    + i128::from(item.returned)
                    + flying
                    == i128::from(item.total)
        })
    }
}

impl Trip {
    fn count_portions(&self, manifest: &[ManifestItem], in_flight: &mut [i128], cap: i64) -> bool {
        let mut value = 0i128;
        for part in &self.portions {
            let Some(item) = manifest.get(part.item as usize) else {
                return false;
            };
            if part.units <= 0 || item.unit_value < 0 {
                return false;
            }
            value += i128::from(part.units) * i128::from(item.unit_value);
            if value > i128::from(cap) {
                return false;
            }
            in_flight[part.item as usize] += i128::from(part.units);
        }
        true
    }

    fn valid(&self) -> bool {
        self.row >= 0
            && self.upkeep_node >= 0
            && self.upkeep >= 0
            && self.paid_through >= 0
            && self.paid_through < self.arrival
    }
}

use crate::agents::contracts::FacilityRefs;

fn movement_refs(movement: &Move, refs: &mut FacilityRefs<'_>) {
    let Move {
        origin: _,
        destination: _,
        decided: _,
        ready_turn: _,
        cap: _,
        fixed_cost: _,
        outward_weeks: _,
        return_weeks: _,
        wallet: _,
        returning: _,
        moving_home: _,
        parked: _,
        trips: _,
        manifest,
        last_dispatch: _,
    } = movement;
    for ManifestItem {
        cash_owner,
        stock,
        unit_value: _,
        total,
        waiting: _,
        arrived: _,
        returned,
    } in manifest
    {
        // Arrived stock stays locked until the movement closes.
        if total <= returned {
            continue;
        }
        if let Some(owner) = cash_owner {
            refs.account(*owner, "relocations.moves.manifest.cash_owner");
        }
        if let Some(Stock {
            owner,
            good: _,
            source_cell: _,
            source_holder,
            locked_holder,
        }) = stock
        {
            refs.account(*owner, "relocations.moves.manifest.stock.owner");
            if let Some(holder) = source_holder {
                refs.holder(*holder, "relocations.moves.manifest.stock.source_holder");
            }
            refs.holder(
                *locked_holder,
                "relocations.moves.manifest.stock.locked_holder",
            );
        }
    }
}

impl Relocations {
    pub(crate) fn visit_facility_refs(&self, refs: &mut FacilityRefs<'_>) {
        let Self {
            moves,
            returns: _, // Merchant courier returns with empty manifests.
            wallets: _, // Company and origin IDs.
            history: _, // Cleared by account when the facility row is used again.
            next_stock: _,
        } = self;
        for movement in moves.values() {
            movement_refs(movement, refs);
        }
    }

    pub(crate) fn clear_facility_history(&mut self, row: i32) {
        self.history.remove(&Account::Facility(row));
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_history_dump(&self, row: i32) -> String {
        let history = self.history.get(&Account::Facility(row));
        format!("relocations.history[f]={history:?}")
    }
}

#[cfg(test)]
mod facility_rows_tests {
    use super::*;
    use crate::agents::cargo::warehouse_holder;
    use crate::agents::ContractTable;

    #[test]
    fn only_unreturned_manifest_stock_holds_its_owner_and_warehouse() {
        let mut table = ContractTable::default();
        table.relocations.note_location(Account::Facility(0), 1, 2);
        table.relocations.note_location(Account::Group(0), 1, 2);
        table.relocations.moves.insert(
            0,
            Move {
                origin: 0,
                destination: 1,
                decided: 1,
                ready_turn: 2,
                cap: 5,
                fixed_cost: 0,
                outward_weeks: 1,
                return_weeks: 1,
                wallet: 0,
                returning: true,
                moving_home: vec![],
                parked: vec![],
                trips: vec![],
                manifest: vec![ManifestItem {
                    cash_owner: None,
                    stock: Some(Stock {
                        owner: Account::Facility(0),
                        good: 0,
                        source_cell: None,
                        source_holder: Some(warehouse_holder(1)),
                        locked_holder: HOLDER_BASE,
                    }),
                    unit_value: 1,
                    total: 2,
                    waiting: 1,
                    arrived: 0,
                    returned: 1,
                }],
                last_dispatch: None,
            },
        );
        let mut used = [false; 2];
        table.referred_facilities(&mut used);
        assert_eq!(used, [true, true]);

        let stock = &mut table.relocations.moves.get_mut(&0).unwrap().manifest[0];
        stock.waiting = 0;
        stock.returned = stock.total;
        used.fill(false);
        table.referred_facilities(&mut used);
        assert_eq!(used, [false, false]);

        let clean = ContractTable::default().facility_dump(0);
        assert_ne!(table.facility_dump(0), clean);
        table.clear_facility(0);
        assert_eq!(table.facility_dump(0), clean);
        assert_eq!(
            table.relocations.node_after_period(Account::Group(0), 0),
            Some(2)
        );
    }
}
