//! The component trait and the typed world container (C# `WorldState`), plus the world module.
mod edit_log;
pub mod entries;
pub mod extras;
pub mod gates;
#[cfg(test)]
pub(crate) mod land_samples;
pub mod land_tables;
pub mod nodes;
pub mod road_distance;
pub mod roads;
mod rollback;
pub mod routes;
pub mod start_mark;
pub mod tile_costs;
mod tile_search;
pub mod tiles;
pub mod trails;
mod undo_list;
pub mod way_search;
pub mod works;

use crate::agents::{
    companies::companies_are_sound, dispositions::Dispositions, eras::TradeState,
    local_rule::LocalRule, regional_guilds::books::books_are_sound, splendour::Splendour,
    trade_books::TradeBooks, AgentTable, CargoTable, ContractTable, FacilityTable, GroupTable,
    PlayerState, PurseState,
};
use crate::economy::mining_rights::MiningRights;
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::error::SimError;
use crate::module::{Module, SimBuilder};
use crate::seasons::calendar::Calendar;
use crate::stats::Account;
use crate::stats::Journal;
use crate::type_map::TypeMap;
use fes_core::io::{DotNetReader, DotNetWriter, FnvSink, IoError};
use fes_core::WorldLevel;
use fes_save::RawSection;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

pub(crate) use edit_log::{EditLog, EditUndo, SettlementEdits};
pub use entries::{EntrySource, LandEntries, LandEntry, SettlementLand};
pub use extras::{NodeBanks, NodePorts, NodeSpecialties, NodeTolls, RegionDanger, RouteHazards};
pub use gates::{Gate, LastRegion, Levy};
pub use land_tables::{LandSource, LandTables};
pub use nodes::{build_nodes, NodeTable};
pub use road_distance::RoadDistances;
pub use roads::RoadState;
pub use rollback::{PartialUndo, RollbackRegion};
pub use routes::{build_routes, RouteTable, TrailPaths, Way};
pub use start_mark::StartMark;
pub use tile_costs::{TileCost, TileCosts, WayCost};
pub use tiles::{holders_by_range, TileHolders, TileRoad, TileRoads, FULL_PAVING};
pub use trails::{compute_trails, Trail};
pub(crate) use undo_list::UndoList;
pub use way_search::Criterion;
pub use works::{
    bill_of, Bill, Site, TileGround, TileWorks, Work, WorkDuty, WorkHolder, WorkKind, WorkLoss,
};

/// The coin denomination for a location, including higher-level nodes.
pub fn node_currency(nodes: &NodeTable, node: i32) -> i32 {
    nodes.continent[node as usize]
}

/// State that is saved, loaded and included in the determinism hash.
pub trait Component: Any + Send + Sync {
    /// Stable save-section key, e.g. `"economy.markets"`. Never rename once shipped.
    fn key(&self) -> &'static str;
    /// Schema version of the section.
    fn version(&self) -> i32;
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>);
    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError>;
    /// Whether a section of `version` is read; an older layout without a converter is refused.
    fn reads_version(&self, _version: i32) -> bool {
        true
    }
    /// Starts a typed undo of what `region` writes here. `None` has the section copied whole.
    fn begin_undo(&mut self, _region: RollbackRegion) -> Option<Box<dyn PartialUndo>> {
        None
    }
}

/// Every piece of simulation state, registered once by its module.
#[derive(Default)]
pub struct WorldState {
    components: Vec<Box<dyn Component>>,
    by_type: TypeMap<usize>,
    by_key: HashMap<&'static str, usize>,
    rollback: rollback::RollbackPoints,
    /// Active-quarter evidence lives in the save-only statistics section.
    pub journal: Journal,
    pub(crate) era_postings: Option<Vec<crate::agents::eras::EraPosting>>,
    pub journal_archive: crate::stats::JournalArchive,
    pub(crate) exchange_budget: Option<(i32, crate::economy::settlement::exchange::ExchangeBudget)>,
    pub(crate) inventory_notes: crate::stats::inventory::InventoryNotes,
    /// Existing cash set aside by households for accepted scenario deliveries.
    pub(crate) contract_cash: std::collections::BTreeMap<i32, i64>,
    /// Scenario-only cash held against the player's protected opening.
    pub(crate) opening_reserve: Option<crate::scenario::rules::OpeningReserve>,
    pub(crate) bond_evidence: crate::stats::bond_evidence::BondEvidence,
    pub(crate) facility_basis: crate::stats::facility_basis::FacilityBasis,
    pub(crate) fraud: crate::stats::fraud::FraudState,
    pub newspapers: crate::stats::news::Newspapers,
    pub group_statements: crate::stats::statement_history::GroupStatements,
    pub metal_years: crate::stats::office::MetalYears,
    pub stats_history: crate::stats::aggregate::StatsHistory,
    pub freight_evidence: crate::stats::freight::FreightEvidence,
    pub merchant_freight: crate::stats::freight::FreightEvidence,
    pub venture_freight: crate::stats::freight::FreightEvidence,
    pub(crate) price_evidence: crate::stats::prices::PriceEvidence,
    pub(crate) loss_evidence: crate::stats::losses::LossEvidence,
    pub(crate) regional_evidence: crate::stats::regional::RegionalEvidence,
    pub(crate) production_evidence: crate::stats::production_accounts::ProductionEvidence,
    pub(crate) stats_series: crate::stats::series::StatsSeries,
    household_core: Vec<i32>,
    nation_start: i32,
    continent_start: i32,
    international_bank: Vec<i32>,
    /// Feature `probe`: unsaved turn timers and counters (`crate::probe`).
    #[cfg(feature = "probe")]
    pub(crate) probe: crate::probe::Probe,
}

impl WorldState {
    fn write_component(&self, component: &dyn Component, writer: &mut DotNetWriter<Vec<u8>>) {
        let any: &dyn Any = component;
        if let Some(opening) = any.downcast_ref::<crate::turn_opening::TurnOpening>() {
            let budget = self
                .try_get::<crate::SimClock>()
                .and_then(|clock| opening.open_budget(clock.turn, &self.exchange_budget));
            return opening.write_with_budget(writer, budget);
        }
        match (
            any.downcast_ref::<ContractTable>(),
            self.try_get::<CargoTable>(),
        ) {
            (Some(contracts), Some(cargo)) => contracts.write_with_titles(writer, &cargo.titles()),
            _ => component.write(writer),
        }
    }

    /// For a week saved open, the saved exchange budget (or none) replaces the world's.
    /// Otherwise the save holds no budget and the world's is left as it is.
    fn restore_open_budget(&mut self) -> Result<(), SimError> {
        let Some(turn) = self.try_get::<crate::SimClock>().map(|c| c.turn) else {
            return Ok(());
        };
        let Some(opening) = self.try_get_mut::<crate::turn_opening::TurnOpening>() else {
            return Ok(());
        };
        let budget = opening.loaded_budget.take();
        let open = opening.opened_turn == turn && !opening.window_closed;
        let currencies = self
            .try_get::<crate::agents::BankState>()
            .map_or(0, |bank| bank.international_reserve.len());
        if budget
            .as_ref()
            .is_some_and(|b| !open || b.currencies() != currencies)
        {
            return Err(SimError::Invalid("invalid saved exchange budget".into()));
        }
        if open {
            self.exchange_budget = budget.map(|b| (turn, b));
        }
        Ok(())
    }

    fn restore_cargo_titles(&mut self) -> Result<(), SimError> {
        let Some(contracts) = self.try_get::<ContractTable>() else {
            return Ok(());
        };
        if self.try_get::<CargoTable>().is_none() {
            if contracts.loaded_titles.is_empty() {
                return Ok(());
            }
            return Err(SimError::MissingSection("agents.cargo".into()));
        }
        if contracts
            .loaded_titles
            .iter()
            .any(|title| !self.is_title_owner(title.owner))
        {
            return Err(SimError::Invalid("invalid titled cargo owner".into()));
        }
        let (cargo, contracts) = self.get2_mut::<CargoTable, ContractTable>();
        cargo.restore_titles(&contracts.loaded_titles)?;
        contracts.loaded_titles.clear();
        Ok(())
    }

    fn is_title_owner(&self, account: Account) -> bool {
        let valid = |id: i32, count: usize| (id as usize) < count;
        match account {
            Account::Merchant(id) => self
                .try_get::<AgentTable>()
                .is_some_and(|a| valid(id, a.count())),
            Account::Facility(id) => self
                .try_get::<FacilityTable>()
                .is_some_and(|f| valid(id, f.count())),
            Account::Group(id) => self
                .try_get::<GroupTable>()
                .is_some_and(|g| valid(id, g.count())),
            Account::Households(id) => self
                .try_get::<HouseholdCash>()
                .is_some_and(|h| valid(id, h.cash.len())),
            Account::Player(id) => self
                .try_get::<PlayerState>()
                .is_some_and(|p| valid(id, p.coins.len())),
            _ => false,
        }
    }

    fn is_contract_debt_account(&self, account: Account, currencies: usize) -> bool {
        self.is_title_owner(account)
            || match account {
                Account::BankReserve(id) => self
                    .try_get::<crate::agents::BankState>()
                    .is_some_and(|bank| (id as usize) < bank.reserve.len()),
                Account::InternationalReserve(id) => (id as usize) < currencies,
                _ => false,
            }
    }

    /// A house can be owed a founded company's tax directly. This does not
    /// make a house a borrower, a title owner or a creditor for other debts.
    fn valid_creditor(
        &self,
        debt: &crate::agents::intermediation::Debt,
        currencies: usize,
    ) -> bool {
        use crate::agents::intermediation::DebtKind;
        if debt.kind != DebtKind::AnnualTax {
            return self.is_contract_debt_account(debt.creditor, currencies);
        }
        let Account::Group(group) = debt.debtor else {
            return false;
        };
        debt.row.is_none()
            && crate::agents::companies::is_founded(self, group)
            && match debt.creditor {
                Account::Noble(house) => self
                    .try_get::<crate::agents::NobleState>()
                    .is_some_and(|nobles| (house as usize) < nobles.cash.len()),
                Account::BankReserve(_) | Account::InternationalReserve(_) => {
                    self.is_contract_debt_account(debt.creditor, currencies)
                }
                _ => false,
            }
    }

    fn validate_contract_accounts(&self) -> Result<(), SimError> {
        let Some(table) = self.try_get::<ContractTable>() else {
            return Ok(());
        };
        let state = &table.intermediation;
        let currencies = self
            .try_get::<CurrencyState>()
            .map_or(0, CurrencyState::continent_count);
        self.validate_succession_accounts(table, currencies)?;
        if !table
            .company_tax
            .deferred_rates_match_currencies(currencies)
        {
            return Err(SimError::Invalid(
                "invalid saved company-tax FX rates".into(),
            ));
        }
        if !table
            .company_tax
            .valid_allotment_accounts(self, &state.debts)
        {
            return Err(SimError::Invalid(
                "invalid saved company tax allotment".into(),
            ));
        }
        let nodes = self
            .try_get::<HouseholdCash>()
            .map_or(0, |cash| cash.cash.len());
        self.validate_liquidation_accounts(table, currencies)?;
        let goods = self
            .try_get::<MarketStore>()
            .map_or(0, |market| market.good_weight.len());
        if table.detailed_carriage.values().any(|assignment| {
            !self.is_title_owner(Account::Merchant(assignment.row))
                || assignment.destination as usize >= nodes
                || assignment.good as usize >= goods
                || assignment
                    .deadline_value
                    .as_ref()
                    .is_some_and(|value| value.currency as usize >= currencies)
        }) || table
            .aggregate_carriage
            .values()
            .any(|load| load.origin as usize >= nodes)
        {
            return Err(SimError::Invalid(
                "invalid detailed carriage assignment".into(),
            ));
        }
        self.validate_carriage_intakes(table)?;
        if state.escrows.values().any(|escrow| {
            !self.is_title_owner(escrow.principal)
                || escrow.node as usize >= nodes
                || escrow.currency as usize >= currencies
        }) || Self::contract_debts(table).any(|debt| {
            !self.is_contract_debt_account(debt.debtor, currencies)
                || !self.valid_creditor(debt, currencies)
                || debt.currency as usize >= currencies
                || debt
                    .row
                    .is_some_and(|row| !self.is_title_owner(Account::Merchant(row)))
        }) || state.employment.iter().any(|(&row, employment)| {
            !self.is_title_owner(Account::Merchant(row))
                || !self.is_title_owner(Account::Group(employment.employer))
        }) || table.dismissals.iter().any(|(&row, obligation)| {
            !self.is_title_owner(Account::Merchant(row))
                || !self.is_title_owner(Account::Group(obligation.employer))
                || (obligation.pending && !table.custody.pending_rows.contains_key(&row))
        }) || table
            .custody
            .pending_rows
            .iter()
            .any(|(&row, &turn)| turn < 0 || !self.is_title_owner(Account::Merchant(row)))
        {
            return Err(SimError::Invalid("invalid saved contract account".into()));
        }
        Ok(())
    }

    fn validate_succession_accounts(
        &self,
        table: &ContractTable,
        currencies: usize,
    ) -> Result<(), SimError> {
        if !table.partnership.valid(self) || !table.exits.valid(self) {
            return Err(SimError::Invalid(
                "invalid saved partnership or merchant exit".into(),
            ));
        }
        let week = self
            .try_get::<crate::SimClock>()
            .map_or(0, |clock| clock.turn);
        if !table.late_by(week) {
            return Err(SimError::Invalid(
                "a saved carriage is late since a week to come".into(),
            ));
        }
        let state = &table.intermediation;
        if state.spin_off_claims.values().any(|claim| {
            !self.is_title_owner(Account::Group(claim.creditor))
                || !self.is_title_owner(Account::Group(claim.debtor))
                || claim.currency as usize >= currencies
        }) || state
            .regime_boundaries
            .keys()
            .any(|&(group, _)| !self.is_title_owner(Account::Group(group)))
        {
            return Err(SimError::Invalid("invalid saved succession account".into()));
        }
        if state.pending_company_exits.is_empty() && state.company_estates.is_empty() {
            return Ok(());
        }
        let invalid = || SimError::Invalid("invalid saved company departure".into());
        let agents = self.try_get::<AgentTable>().ok_or_else(invalid)?;
        let groups = self.try_get::<GroupTable>().ok_or_else(invalid)?;
        let group_exists = |id: i32| (id as usize) < groups.count();
        let active_company = |id: i32| {
            group_exists(id)
                && groups.is_player[id as usize] == 0
                && groups.kind[id as usize] != crate::agents::groups::KIND_CLOSED_COMPANY
        };
        if state.pending_company_exits.iter().any(|(&row, exit)| {
            agents.group.get(row as usize) != Some(&exit.company)
                || !active_company(exit.company)
                || exit.receiver.is_some_and(|group| !group_exists(group))
        }) || state.company_estates.iter().any(|(&company, estate)| {
            !active_company(company)
                || (estate.row as usize) >= agents.count()
                || !group_exists(estate.receiver)
        }) || (!state.company_estates.is_empty()
            && agents
                .group
                .iter()
                .any(|group| state.company_estates.contains_key(group)))
        {
            return Err(invalid());
        }
        Ok(())
    }

    fn validate_liquidation_accounts(
        &self,
        table: &ContractTable,
        currencies: usize,
    ) -> Result<(), SimError> {
        let state = &table.intermediation;
        if state.liquidation_write_offs.iter().any(|debt| {
            !self.is_title_owner(debt.debtor)
                || !self.is_contract_debt_account(debt.creditor, currencies)
                || debt.currency as usize >= currencies
        }) || state.annual_merchant_openings.iter().any(|(&row, &turn)| {
            !self.is_title_owner(Account::Merchant(row))
                || turn < 0
                || turn % crate::clock::WEEKS_PER_QUARTER != 0
        }) {
            return Err(SimError::Invalid(
                "invalid saved liquidation account or annual opening".into(),
            ));
        }
        Ok(())
    }

    fn contract_debts(
        table: &ContractTable,
    ) -> impl Iterator<Item = &crate::agents::intermediation::Debt> {
        table
            .intermediation
            .debts
            .iter()
            .chain(
                table
                    .carriage_progress
                    .values()
                    .flat_map(|progress| progress.toll_arrears.iter().map(|arrear| &arrear.debt)),
            )
            .chain(table.custody.claims.iter().map(|claim| &claim.debt))
    }

    fn validate_carriage_intakes(&self, table: &ContractTable) -> Result<(), SimError> {
        use crate::agents::intermediation::CarriageIntake;
        let valid = table
            .carriage_progress
            .values()
            .all(|progress| match progress.intake {
                CarriageIntake::FacilityInput(facility)
                | CarriageIntake::FacilityWarehouse(facility) => {
                    self.is_title_owner(Account::Facility(facility))
                }
                CarriageIntake::MarketShelf => true,
            });
        if valid {
            Ok(())
        } else {
            Err(SimError::Invalid("invalid saved carriage intake".into()))
        }
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn inventory_write_offs(&self) -> &crate::stats::losses::CarryingLossEvidence {
        &self.loss_evidence.carrying
    }

    /// Goods made and used, by place, industry and grade (measurement reports read it).
    pub fn production_evidence(&self) -> &crate::stats::production_accounts::ProductionEvidence {
        &self.production_evidence
    }

    /// The history the statistics office keeps beside its other evidence.
    pub fn stats_series(&self) -> &crate::stats::series::StatsSeries {
        &self.stats_series
    }

    /// Quotes and household deliveries, by outlet and grade (measurement reports read it).
    pub fn price_evidence(&self) -> &crate::stats::prices::PriceEvidence {
        &self.price_evidence
    }

    /// The state enterprise still owns its share of the opening guarantee while it is reserved.
    pub(crate) fn reserved_group_cash(&self, group: usize) -> i64 {
        self.opening_reserve
            .into_iter()
            .flat_map(|reserve| reserve.balances())
            .find_map(|(account, coins)| {
                (account == crate::stats::Account::Group(group as i32)).then_some(coins)
            })
            .unwrap_or(0)
    }

    /// The households of `node` keep their coins with those of `core` from now on.
    #[cfg(test)]
    pub(crate) fn join_households(&mut self, node: i32, core: i32) {
        let nodes = self.get::<crate::economy::HouseholdCash>().cash.len() as i32;
        self.household_core = (0..nodes)
            .map(|at| if at == node { core } else { at })
            .collect();
    }

    pub(crate) fn household_account_node(&self, node: i32) -> i32 {
        if self.household_core.is_empty() {
            node
        } else {
            self.household_core[node as usize]
        }
    }

    pub(crate) fn account_nation_node(&self, nation: i32) -> i32 {
        self.nation_start + nation
    }

    pub(crate) fn account_continent_node(&self, continent: i32) -> i32 {
        self.continent_start + continent
    }

    pub(crate) fn account_international_bank(&self, continent: i32) -> i32 {
        self.international_bank[continent as usize]
    }

    /// Registers a component; a duplicate type or save key is an error.
    pub fn add<C: Component>(&mut self, component: C) -> Result<(), SimError> {
        let key = component.key();
        if self.by_key.contains_key(key) || self.by_type.contains_key(&TypeId::of::<C>()) {
            return Err(SimError::DuplicateKey(key.to_string()));
        }
        let index = self.components.len();
        self.by_key.insert(key, index);
        self.by_type.insert(TypeId::of::<C>(), index);
        self.components.push(Box::new(component));
        Ok(())
    }

    /// The registered component of this type. Panics if it was never added (a module-order bug).
    pub fn get<C: Component>(&self) -> &C {
        let index = self.index_of::<C>();
        let any: &dyn Any = self.components[index].as_ref();
        any.downcast_ref::<C>()
            .expect("type index matches component")
    }

    pub fn get_mut<C: Component>(&mut self) -> &mut C {
        let index = self.index_of::<C>();
        self.before_write(index);
        let any: &mut dyn Any = self.components[index].as_mut();
        any.downcast_mut::<C>()
            .expect("type index matches component")
    }

    /// Two distinct components at once, both mutable. Panics if `A` and `B` are the same type.
    pub fn get2_mut<A: Component, B: Component>(&mut self) -> (&mut A, &mut B) {
        let (ia, ib) = (self.index_of::<A>(), self.index_of::<B>());
        assert_ne!(ia, ib, "get2_mut needs two distinct components");
        self.before_write(ia);
        self.before_write(ib);
        let (low, high) = self.components.split_at_mut(ia.max(ib));
        let (first, second) = (low[ia.min(ib)].as_mut(), high[0].as_mut());
        let (a, b): (&mut dyn Any, &mut dyn Any) = if ia < ib {
            (first, second)
        } else {
            (second, first)
        };
        (
            a.downcast_mut::<A>().expect("type index matches component"),
            b.downcast_mut::<B>().expect("type index matches component"),
        )
    }

    pub fn try_get_mut<C: Component>(&mut self) -> Option<&mut C> {
        let index = *self.by_type.get(&TypeId::of::<C>())?;
        self.before_write(index);
        let any: &mut dyn Any = self.components[index].as_mut();
        any.downcast_mut::<C>()
    }

    pub fn try_get<C: Component>(&self) -> Option<&C> {
        let index = *self.by_type.get(&TypeId::of::<C>())?;
        let any: &dyn Any = self.components[index].as_ref();
        any.downcast_ref::<C>()
    }

    fn index_of<C: Component>(&self) -> usize {
        match self.by_type.get(&TypeId::of::<C>()) {
            Some(i) => *i,
            None => panic!(
                "Component {} is not registered. Check module order.",
                std::any::type_name::<C>()
            ),
        }
    }

    fn section(&self, index: usize) -> RawSection {
        self.section_of(self.components[index].as_ref())
    }

    fn section_of(&self, component: &dyn Component) -> RawSection {
        let mut w = DotNetWriter::new(Vec::new());
        self.write_component(component, &mut w);
        RawSection {
            key: component.key().to_string(),
            version: component.version(),
            bytes: w.into_inner(),
        }
    }

    /// Serialized sections ordered by key (UTF-16 code units, like C# `StringComparer.Ordinal`).
    pub fn sections(&self) -> Vec<RawSection> {
        let mut out: Vec<_> = (0..self.components.len())
            .map(|index| self.section(index))
            .collect();
        out.sort_by(|a, b| a.key.encode_utf16().cmp(b.key.encode_utf16()));
        out
    }

    /// The sections of every component whose key is not in `skip`, in registration order.
    pub fn sections_except(&self, skip: &[&str]) -> Vec<RawSection> {
        (0..self.components.len())
            .filter(|&index| !skip.contains(&self.components[index].key()))
            .map(|index| self.section(index))
            .collect()
    }

    /// Reads one section into its existing component. An unknown key is an error.
    pub fn load_section(&mut self, s: &RawSection) -> Result<(), SimError> {
        let index = *self
            .by_key
            .get(s.key.as_str())
            .ok_or_else(|| SimError::UnknownSection(s.key.clone()))?;
        self.before_write(index);
        let previous_titles = (s.key == "agents.cargo").then(|| self.get::<CargoTable>().titles());
        self.read_component(index, s.version, &s.bytes)?;
        if s.key == "core.turn_opening" {
            self.restore_open_budget()?;
        }
        if s.key == "agents.banks" || s.key == "agents.groups" {
            // Sections come one at a time in any order: the claim columns follow the group table
            // as it stands after each of the two.
            crate::agents::banks::sync_group_claims(self);
        }
        if s.key == "agents.contracts" {
            self.restore_cargo_titles()?;
        } else if let Some(titles) = previous_titles {
            // A snapshot with changed title coordinates also carries agents.contracts.
            let _ = self.get_mut::<CargoTable>().restore_titles(&titles);
        }
        if s.key == "agents.eras" {
            self.restore_trade();
        }
        if s.key == "economy.mining_rights" {
            self.count_older_mining_year();
        }
        // Replays load recorded sections one at a time; the full load checks this after all of them.
        self.validate_market_cells()
    }

    /// Reads every component from its section. An unknown or missing key is an error.
    pub fn load_sections<B: AsRef<[u8]>>(
        &mut self,
        sections: &[RawSection<B>],
    ) -> Result<(), SimError> {
        (0..self.components.len()).for_each(|index| self.before_write(index));
        self.read_sections(sections)
    }

    /// Reads the one component `T` before all others, which are read against what it says.
    pub(crate) fn read_ahead<T: Component, B: AsRef<[u8]>>(
        &mut self,
        sections: &[RawSection<B>],
    ) -> Result<(), SimError> {
        let key = self.get::<T>().key();
        let section = sections.iter().find(|s| s.key == key);
        let section = section.ok_or_else(|| SimError::MissingSection(key.into()))?;
        let index = self.by_key[key];
        self.read_component(index, section.version, section.bytes.as_ref())
    }

    fn read_sections<B: AsRef<[u8]>>(
        &mut self,
        sections: &[RawSection<B>],
    ) -> Result<(), SimError> {
        let mut seen = vec![false; self.components.len()];
        for s in sections {
            let index = *self
                .by_key
                .get(s.key.as_str())
                .ok_or_else(|| SimError::UnknownSection(s.key.clone()))?;
            self.read_component(index, s.version, s.bytes.as_ref())?;
            seen[index] = true;
        }
        match seen.iter().position(|ok| !ok) {
            Some(i) => Err(SimError::MissingSection(
                self.components[i].key().to_string(),
            )),
            None => {
                self.validate_contract_accounts()?;
                self.restore_cargo_titles()?;
                self.restore_open_budget()?;
                self.restore_claim_columns();
                self.restore_trade();
                self.count_older_mining_year();
                self.validate_market_cells()?;
                self.validate_dispositions()?;
                self.validate_companies()?;
                self.validate_hq_relocations()
            }
        }
    }

    /// Plan 4c 5.1b: a `banks` section saved with no group claim loads with both claim columns at
    /// the group table's length, 0 and −1 (`validate_custody` refuses any other length).
    fn restore_claim_columns(&mut self) {
        let Some(groups) = self
            .try_get::<crate::agents::GroupTable>()
            .map(|g| g.count())
        else {
            return;
        };
        if let Some(bank) = self.try_get_mut::<crate::agents::BankState>() {
            if bank.group_custody.is_empty() && bank.group_custody_nation.is_empty() {
                bank.sync_claims(groups);
            }
        }
    }

    /// The markets do not save which goods are in trade; they take it from `agents.eras`.
    fn restore_trade(&mut self) {
        let trade = self.try_get::<TradeState>().cloned();
        if let Some((trade, markets)) = trade.zip(self.try_get_mut::<MarketStore>()) {
            markets.apply_eras(&trade);
        }
    }

    fn count_older_mining_year(&mut self) {
        let clock = self.try_get::<crate::SimClock>().cloned();
        if let Some((clock, rights)) = clock.zip(self.try_get_mut::<MiningRights>()) {
            rights.count_older_year(&clock);
        }
    }

    fn validate_market_cells(&self) -> Result<(), SimError> {
        let Some(markets) = self.try_get::<MarketStore>() else {
            return Ok(());
        };
        let cells = markets.price.len();
        let (rights, trade) = (self.try_get::<MiningRights>(), self.try_get::<TradeState>());
        if rights.is_some_and(|rights| !rights.valid_cells(cells)) {
            let message = "invalid saved market cell of a coin metal";
            return Err(SimError::Invalid(message.into()));
        }
        if trade.is_some_and(|trade| !trade.valid_cells(cells)) {
            let message = "invalid saved market cell of a machine";
            return Err(SimError::Invalid(message.into()));
        }
        Ok(())
    }

    fn validate_dispositions(&self) -> Result<(), SimError> {
        let rule = self
            .try_get::<LocalRule>()
            .zip(self.try_get::<PurseState>());
        if rule.is_some_and(|(rule, purses)| !rule.lenders_are_sound(&purses.node_float)) {
            return Err(SimError::Invalid("invalid saved lender of a state".into()));
        }
        let books = self.try_get::<TradeBooks>();
        let books = books.zip(self.try_get::<GroupTable>());
        if books.is_some_and(|(books, groups)| !books.is_sound(groups.count())) {
            return Err(SimError::Invalid("invalid saved books of a trader".into()));
        }
        if !books_are_sound(self) {
            return Err(SimError::Invalid("invalid saved orders of a guild".into()));
        }
        let shows = self
            .try_get::<Splendour>()
            .zip(self.try_get::<GroupTable>());
        if shows.is_some_and(|(shows, groups)| !shows.owners_are_sound(groups)) {
            return Err(SimError::Invalid(
                "invalid saved splendour of a group".into(),
            ));
        }
        let types = self.try_get::<Dispositions>();
        match types.zip(self.try_get::<GroupTable>()) {
            Some((types, groups)) if !types.styles_are_sound(groups) => {
                Err(SimError::Invalid("invalid saved type of a group".into()))
            }
            _ => Ok(()),
        }
    }

    fn validate_companies(&self) -> Result<(), SimError> {
        let message = "invalid saved book of a founded company";
        companies_are_sound(self)
            .then_some(())
            .ok_or_else(|| SimError::Invalid(message.into()))
    }

    fn read_component(&mut self, index: usize, version: i32, bytes: &[u8]) -> Result<(), SimError> {
        let component = &mut self.components[index];
        if !component.reads_version(version) {
            return Err(SimError::Invalid(format!(
                "unsupported {} section version {version}",
                component.key()
            )));
        }
        let mut reader = DotNetReader::new(bytes);
        component.read(&mut reader, version)?;
        if reader.remaining() != 0 {
            return Err(SimError::Invalid(format!(
                "bytes left over in section {}",
                component.key()
            )));
        }
        Ok(())
    }

    fn validate_hq_relocations(&self) -> Result<(), SimError> {
        let Some(table) = self.try_get::<ContractTable>() else {
            return Ok(());
        };
        let nodes = self
            .try_get::<HouseholdCash>()
            .map_or(0, |cash| cash.cash.len());
        if !table.relocations.valid_world(self, nodes) {
            return Err(SimError::Invalid("invalid saved HQ relocation".into()));
        }
        Ok(())
    }

    /// FNV-1a over every section; equals C# `WorldState.ComputeHash`.
    pub fn hash(&self) -> u64 {
        let mut sorted: Vec<_> = self.components.iter().collect();
        sorted.sort_by(|a, b| a.key().encode_utf16().cmp(b.key().encode_utf16()));
        let mut hash = DotNetWriter::new(FnvSink::new());
        let mut bytes = Vec::new();
        for c in sorted {
            bytes.clear();
            let mut section = DotNetWriter::new(bytes);
            self.write_component(c.as_ref(), &mut section);
            bytes = section.into_inner();
            // FnvSink cannot fail. Reuse one section buffer instead of retaining the whole world.
            let _ = hash.write_string(c.key());
            let _ = hash.write_i32(c.version());
            let _ = hash.write_bytes(&bytes);
        }
        hash.into_inner().hash()
    }
}

/// Registers the world hierarchy, routes, the static tables derived from the map, `world.roads` and,
/// where the tiles hold the roads, `world.tile_roads` and `world.works`.
/// Requires the `MapDef` and `GameDatabase` services (carried by `Services`).
pub struct WorldModule;

impl Module for WorldModule {
    fn id(&self) -> &'static str {
        "world"
    }

    fn requires(&self) -> &[&'static str] {
        &[]
    }

    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        let map = Arc::clone(&b.services.map);
        let db = Arc::clone(&b.services.database);
        let config = &db.config;
        let mut nodes = build_nodes(&map, config)?;
        nodes.set_tag_masks(&map, &db);
        if config.core_absorb {
            nodes.absorb(&config.core_weight, config.core_stacking);
        }
        let regions = RegionDanger::new(&map, &nodes, config)?;
        let on_tiles = map.tiles.as_ref().and_then(|t| Some((t, t.land.as_ref()?)));
        let mut trails = TrailPaths::default();
        let (routes, start_roads) = if let Some((tiles, columns)) = on_tiles {
            config
                .check_open_ground()
                .and_then(|()| db.buildings.check())
                .map_err(|e| SimError::Invalid(e.to_string()))?;
            let holders = TileHolders::new(columns, &nodes)?;
            let land = SettlementLand::new(tiles, &nodes, config);
            let roads = TileRoads::new(columns);
            let source = LandSource {
                map: &map,
                tiles,
                nodes: &nodes,
                config,
                holders: &holders,
                land: &land,
                danger: &regions,
            };
            let tables = source.build(&roads.counted(), &[])?;
            b.services.add(holders)?;
            b.services.add(land)?;
            b.services.add(tables.costs)?;
            (tables.routes, Some(roads))
        } else {
            let built = build_routes(&map, &nodes, config)?;
            trails = built.1;
            (built.0, None)
        };
        let specialties = NodeSpecialties::new(&map, &nodes, &db)?;
        let tolls = NodeTolls::new(&map, &nodes, config)?;
        let banks = NodeBanks::new(&map, &nodes)?;
        let hazards = RouteHazards::new(&map, &nodes, &routes, config)?;
        let ports = NodePorts::new(&map, &nodes, &routes)?;
        let roads = RoadState::new(&map, &routes, &banks, &nodes)?;
        let distances = RoadDistances::build(&nodes, &routes, road_distance::DEFAULT_MAX_TURNS);
        if nodes.absorbed() {
            b.world.household_core.clone_from(&nodes.core);
        }
        b.world.nation_start = nodes.level_start(WorldLevel::Nation);
        b.world.continent_start = nodes.level_start(WorldLevel::Continent);
        b.world.international_bank = (0..nodes.continent_count())
            .map(|continent| {
                let node = banks.international_bank_of(continent);
                if node < 0 {
                    b.world.account_continent_node(continent)
                } else {
                    node
                }
            })
            .collect();
        if let Some(clock) = b.world.try_get::<crate::SimClock>() {
            let calendar = Calendar::new(clock.seed, &nodes, &db, config);
            b.services.add(calendar)?;
        }
        b.services.add(regions)?;
        b.services.add(nodes)?;
        b.services.add(routes)?;
        b.services.add(trails)?;
        b.services.add(specialties)?;
        b.services.add(tolls)?;
        b.services.add(banks)?;
        b.services.add(hazards)?;
        b.services.add(ports)?;
        b.services.add(distances)?;
        if let Some(roads) = start_roads {
            add_tile_state(b, roads)?;
        }
        b.world.add(roads)
    }
}

/// The roads on the tiles and the stretches of their paving.
fn add_tile_state(b: &mut SimBuilder, roads: TileRoads) -> Result<(), SimError> {
    if let Some(ground) = TileGround::of(&b.services) {
        b.world.add(ground.first_stretches(&roads))?;
    }
    b.world.add(roads)
}
