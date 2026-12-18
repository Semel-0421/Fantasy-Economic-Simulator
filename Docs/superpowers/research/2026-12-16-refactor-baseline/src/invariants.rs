//! World invariants checked after the opening and after every week. The first violation fails the
//! run with its stage, check and entity.
use crate::{Observer, Stage};
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::intermediation::SettlementStatus;
use fes_sim::agents::{
    AgentTable, CargoTable, ContractTable, FacilityTable, GroupTable, InputStore, RequestBoard,
    ShareTable,
};
use fes_sim::economy::{CurrencyState, MarketStore};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{SimError, SimEventRecord, Simulation, WorldState};
use std::collections::{BTreeMap, BTreeSet};

pub mod identity;
pub mod state;

pub type Check = Result<(), String>;

pub(crate) fn fail(what: impl Into<String>) -> Check {
    Err(what.into())
}

/// The checks, in the order they run. `goods_flow` is not among them: see `GOODS_FLOW`.
pub const CHECKS: [&str; 13] = [
    "coins",
    "goods",
    "journal",
    "contracts",
    "ownership",
    "holders",
    "bank",
    "loans",
    "auctions",
    "cash",
    "markets",
    "rows",
    "lots",
];

/// Why there is no check that goods leaving one table arrive in another. The world after a turn
/// shows stocks only: the units a turn produced, consumed, spoiled, moved between a shelf and a
/// cargo hold or put into an input store are not kept per good anywhere a caller can read
/// (`MarketStore::deposited_owned` and `sold_owned` are price signals reset at each cell's own
/// clearing, and a `GoodsRecord` is a sale, not a movement, and names no place). The checks that
/// can be made from the state are `goods` (each table agrees with its own lots), `holders` (every
/// holder exists) and `lots` (a market lot keeps its cell and owner and never grows).
pub const GOODS_FLOW: &str = "not derivable from public state: needs per-turn unit flows per good \
(produced, consumed, spoiled, shelf to cargo, cargo to shelf, into and out of input stores)";

/// Journal postings already checked (the lanes restart when a quarter close clears them) and the
/// rows seen at the previous observation.
#[derive(Default)]
pub struct Invariants {
    closed: Option<i32>,
    records: usize,
    goods: usize,
    accruals: usize,
    identity: identity::Identity,
    /// Report every violation on standard error and go on, instead of failing at the first.
    keep_going: bool,
    violations: usize,
}

impl Invariants {
    /// Reports each violation on standard error and continues; `violations` counts them.
    pub fn keep_going() -> Self {
        Self {
            keep_going: true,
            ..Self::default()
        }
    }

    pub fn violations(&self) -> usize {
        self.violations
    }

    /// Runs every check on the world as it is and returns the ones that fail, by name.
    pub fn check_all(
        &mut self,
        sim: &Simulation,
        events: &[SimEventRecord],
    ) -> Vec<(&'static str, String)> {
        let world = sim.world();
        let nodes = sim.context().services.get::<NodeTable>();
        let now = sim.turn();
        let results: [Check; 13] = [
            Self::coins(world, nodes),
            Self::goods(world),
            self.journal(world, now),
            Self::contracts(world),
            Self::ownership(world),
            identity::holders(world, nodes),
            state::bank(world),
            state::loans(world, now),
            state::auctions(world),
            state::cash(world),
            self.identity.markets(world),
            self.identity.rows(world, events),
            self.identity.lots(world),
        ];
        CHECKS
            .into_iter()
            .zip(results)
            .filter_map(|(name, check)| check.err().map(|what| (name, what)))
            .collect()
    }
}

impl Observer for Invariants {
    fn observe(
        &mut self,
        stage: Stage,
        sim: &Simulation,
        events: &[SimEventRecord],
    ) -> Result<(), SimError> {
        for (name, what) in self.check_all(sim, events) {
            let message = format!(
                "invariant {name} broken after {} turn {}: {what}",
                stage.phase(),
                stage.turn()
            );
            if !self.keep_going {
                return Err(SimError::Invalid(message));
            }
            self.violations += 1;
            eprintln!("{message}");
        }
        Ok(())
    }
}

impl Invariants {
    /// Each continent's money equals its coin supply, which moves only by minting
    /// (`tests/coin_conservation.rs`).
    pub fn coins(world: &WorldState, nodes: &NodeTable) -> Check {
        let supply = &world.get::<CurrencyState>().coin_supply;
        for (continent, &coins) in supply.iter().enumerate() {
            let money = fes_sim::agents::seeding::continent_money(world, nodes, continent);
            if money != coins {
                return fail(format!(
                    "continent {continent}: money {money}, coin supply {coins}"
                ));
            }
        }
        Ok(())
    }

    /// No lot or store holds negative (or, where empty rows are removed, zero) units, and each
    /// holding's lots add up to the total its table keeps.
    pub fn goods(world: &WorldState) -> Check {
        let markets = world.get::<MarketStore>();
        let mut shelves = BTreeMap::<usize, i64>::new();
        for (cell, lot) in markets.titled_lots() {
            if lot.units <= 0 {
                return fail(format!(
                    "market cell {cell}: lot {} of {} units",
                    lot.sequence, lot.units
                ));
            }
            *shelves.entry(cell).or_default() += i64::from(lot.units);
        }
        for cell in 0..markets.cell_count() {
            let lots = shelves.get(&cell).copied().unwrap_or(0);
            let total = i64::from(markets.shelf_units(cell));
            if lots != total {
                return fail(format!(
                    "market cell {cell}: lots {lots}, shelf total {total}"
                ));
            }
        }
        let cargo = world.get::<CargoTable>();
        let mut rows = BTreeMap::new();
        for row in 0..cargo.count() {
            let key = (cargo.holders()[row], cargo.goods()[row]);
            let quantity = cargo.quantities()[row];
            if quantity <= 0 || rows.insert(key, quantity).is_some() {
                return fail(format!(
                    "cargo row {row} {key:?}: {quantity} units or repeated"
                ));
            }
        }
        let mut lots = BTreeMap::<(i32, i32), i64>::new();
        for (holder, good, lot) in cargo.basis_lots() {
            if lot.units <= 0 {
                return fail(format!(
                    "cargo ({holder}, {good}): lot of {} units",
                    lot.units
                ));
            }
            *lots.entry((holder, good)).or_default() += i64::from(lot.units);
        }
        for (key, quantity) in rows {
            let held = lots.get(&key).copied().unwrap_or(0);
            if held != i64::from(quantity) {
                return fail(format!(
                    "cargo {key:?}: lots {held}, row quantity {quantity}"
                ));
            }
        }
        if let Some(store) = world.try_get::<InputStore>() {
            for facility in 0..world.get::<FacilityTable>().count() {
                for slot in store.slots(facility) {
                    let lots = store.lots(facility, slot.good);
                    let held: i64 = lots.iter().map(|lot| lot.units).sum();
                    if slot.qty < 0 || lots.iter().any(|lot| lot.units <= 0) || held != slot.qty {
                        return fail(format!(
                            "input store facility {facility} good {}: qty {}, lots {held}",
                            slot.good, slot.qty
                        ));
                    }
                }
            }
        }
        if let Some(board) = world.try_get::<RequestBoard>() {
            if let Some(lot) = board
                .lots()
                .iter()
                .find(|lot| lot.units < 0 || lot.bond < 0)
            {
                return fail(format!("request lot of group {}: {lot:?}", lot.group));
            }
        }
        Ok(())
    }

    /// Every new posting moves a positive amount between two different accounts (a deposit or
    /// withdrawal may name one owner: its restricted and spendable slots), the genesis account
    /// only mints, seeds or writes off, and nothing is posted into a closed quarter or the future.
    pub fn journal(&mut self, world: &WorldState, now: i32) -> Check {
        let journal = &world.journal;
        let closed = world
            .journal_archive
            .closing_turns()
            .max()
            .unwrap_or(i32::MIN);
        let open = |turn: i32| turn > closed && turn <= now;
        if self.closed != Some(closed) {
            self.closed = Some(closed);
            (self.records, self.goods, self.accruals) = (0, 0, 0);
        }
        let restart = |cursor: &mut usize, len: usize| std::mem::replace(cursor, len).min(len);
        let from = restart(&mut self.records, journal.records().len());
        for (index, r) in journal.records().iter().enumerate().skip(from) {
            let genesis = (r.payer == Account::Genesis
                && !matches!(r.kind, TransferKind::Seeding | TransferKind::Mint))
                || (r.payee == Account::Genesis && r.kind != TransferKind::WriteOff);
            let slot_move = matches!(r.kind, TransferKind::Deposit | TransferKind::Withdraw);
            let same = r.payer == r.payee && !slot_move;
            if r.amount <= 0 || same || genesis || !open(r.turn) {
                return fail(format!(
                    "cash posting {index} (closed quarter {closed}): {r:?}"
                ));
            }
        }
        let from = restart(&mut self.goods, journal.goods().len());
        for (index, g) in journal.goods().iter().enumerate().skip(from) {
            if g.qty <= 0 || g.value < 0 || g.seller == g.buyer || !open(g.turn) {
                return fail(format!(
                    "goods posting {index} (closed quarter {closed}): {g:?}"
                ));
            }
        }
        let from = restart(&mut self.accruals, journal.accruals().len());
        for (index, a) in journal.accruals().iter().enumerate().skip(from) {
            if a.amount <= 0 || a.payer == a.payee || a.week > now {
                return fail(format!("accrual {index}: {a:?}"));
            }
        }
        Ok(())
    }

    /// A closed contract keeps no open leg: no shipment, no open replacement, no shelf custody;
    /// claims and escrows stay non-negative and supply quantities never go below zero.
    pub fn contracts(world: &WorldState) -> Check {
        let table = world.get::<ContractTable>();
        let state = &table.intermediation;
        for (&id, terms) in &state.carriage {
            let closed = terms.status == SettlementStatus::Closed;
            let replacement_open = terms
                .replacement
                .as_ref()
                .is_some_and(|r| r.status != SettlementStatus::Closed);
            let shipped = state.shipments.values().any(|s| s.contract == id);
            if closed && (terms.closed_turn.is_none() || replacement_open || shipped) {
                return fail(format!("carriage {id} closed with an open leg"));
            }
        }
        let closed_agencies: BTreeSet<i32> = state
            .agencies
            .iter()
            .filter_map(|(&id, terms)| terms.closed_turn.map(|_| id))
            .collect();
        let markets = world.get::<MarketStore>();
        if let Some((cell, lot)) = markets.titled_lots().find(|(_, lot)| {
            lot.agency
                .is_some_and(|a| closed_agencies.contains(&a.contract))
        }) {
            return fail(format!(
                "agency closed with shelf custody in cell {cell}: {lot:?}"
            ));
        }
        for (&id, terms) in &state.supply {
            let units = [
                terms.settled_units,
                terms.in_transit_units,
                terms.unoffered_units,
                terms.offered_unsent_units,
            ];
            if units.iter().any(|&u| u < 0) {
                return fail(format!("supply {id}: negative units {units:?}"));
            }
        }
        for row in 0..table.count() {
            if table.quantity[row] < 0 || table.undelivered[row] < 0 || table.prepaid[row] < 0 {
                return fail(format!(
                    "supply row {row}: negative quantity, undelivered or prepaid"
                ));
            }
        }
        if let Some(debt) = state.debts.iter().find(|d| d.outstanding <= 0) {
            return fail(format!("settled debt still listed: {debt:?}"));
        }
        if let Some((id, escrow)) = state
            .escrows
            .iter()
            .find(|(&id, e)| e.balance < 0 || !state.has_contract(id))
        {
            return fail(format!("escrow {id}: {escrow:?}"));
        }
        for (debtor, claim) in &state.spin_off_claims {
            let outstanding = claim.outstanding_principal;
            if !(0..=claim.original_principal).contains(&outstanding)
                || claim.closed != (outstanding == 0)
            {
                return fail(format!("spin-off claim of {debtor}: {claim:?}"));
            }
        }
        Ok(())
    }

    /// Every facility and merchant (with its vehicle) has exactly one owner, and every share row
    /// has one facility and one holder.
    pub fn ownership(world: &WorldState) -> Check {
        let groups = world.get::<GroupTable>().count() as i32;
        let facilities = world.get::<FacilityTable>();
        for f in 0..facilities.count() {
            let (owner, group) = (facilities.owner[f], facilities.group[f]);
            let owned = match owner {
                OWNER_NPC => (0..groups).contains(&group),
                OWNER_PLAYER | OWNER_BANK => true,
                _ => false,
            };
            if !owned {
                return fail(format!("facility {f}: owner {owner}, group {group}"));
            }
        }
        let merchants = world.get::<AgentTable>();
        for a in 0..merchants.count() {
            let (owner, group) = (merchants.owner[a], merchants.group[a]);
            let owned = match owner {
                OWNER_NPC => (0..groups).contains(&group),
                OWNER_PLAYER => true,
                _ => false,
            };
            if !owned || merchants.vehicle[a] >= fes_sim::agents::merchant_vehicles::COUNT {
                return fail(format!(
                    "merchant {a}: owner {owner}, group {group}, vehicle {}",
                    merchants.vehicle[a]
                ));
            }
        }
        let shares = world.get::<ShareTable>();
        let mut held = BTreeSet::new();
        for r in 0..shares.count() {
            let (facility, holder) = (shares.facility[r], shares.holder[r]);
            if shares.count[r] <= 0
                || !(0..facilities.count() as i32).contains(&facility)
                || !held.insert((facility, holder))
            {
                return fail(format!(
                    "share row {r}: facility {facility}, holder {holder}, {} shares",
                    shares.count[r]
                ));
            }
        }
        Ok(())
    }
}
