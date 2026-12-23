//! The component trait and the typed world container (C# `WorldState`), plus the world module.
pub mod extras;
pub mod nodes;
pub mod road_distance;
pub mod roads;
pub mod routes;
pub mod start_mark;

use crate::error::SimError;
use crate::module::{Module, SimBuilder};
use crate::stats::Journal;
use crate::type_map::TypeMap;
use fes_core::io::{DotNetReader, DotNetWriter, FnvSink, IoError};
use fes_core::WorldLevel;
use fes_save::RawSection;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

pub use extras::{NodeBanks, NodePorts, NodeSpecialties, NodeTolls, RouteHazards};
pub use nodes::{build_nodes, NodeTable};
pub use road_distance::RoadDistances;
pub use roads::RoadState;
pub use routes::{build_routes, RouteTable};
pub use start_mark::StartMark;

/// State that is saved, loaded and included in the determinism hash.
pub trait Component: Any + Send {
    /// Stable save-section key, e.g. `"economy.markets"`. Never rename once shipped.
    fn key(&self) -> &'static str;
    /// Schema version of the section.
    fn version(&self) -> i32;
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>);
    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError>;
}

/// Every piece of simulation state, registered once by its module.
#[derive(Default)]
pub struct WorldState {
    components: Vec<Box<dyn Component>>,
    by_type: TypeMap<usize>,
    by_key: HashMap<&'static str, usize>,
    /// Active-quarter evidence lives in the save-only statistics section.
    pub journal: Journal,
    pub journal_archive: crate::stats::JournalArchive,
    pub(crate) inventory_notes: crate::stats::inventory::InventoryNotes,
    /// Existing cash set aside by households for accepted scenario deliveries.
    pub(crate) contract_cash: std::collections::BTreeMap<i32, i64>,
    /// Scenario-only cash held against the player's first purchase.
    pub(crate) opening_reserve: Option<crate::scenario::rules::OpeningBid>,
    pub(crate) bond_evidence: crate::stats::bond_evidence::BondEvidence,
    pub(crate) facility_basis: crate::stats::facility_basis::FacilityBasis,
    pub(crate) fraud: crate::stats::fraud::FraudState,
    pub newspapers: crate::stats::news::Newspapers,
    pub group_statements: crate::stats::statement_history::GroupStatements,
    pub stats_history: crate::stats::aggregate::StatsHistory,
    pub freight_evidence: crate::stats::freight::FreightEvidence,
    pub merchant_freight: crate::stats::freight::FreightEvidence,
    pub venture_freight: crate::stats::freight::FreightEvidence,
    pub(crate) price_evidence: crate::stats::prices::PriceEvidence,
    pub(crate) loss_evidence: crate::stats::losses::LossEvidence,
    pub(crate) regional_evidence: crate::stats::regional::RegionalEvidence,
    pub(crate) production_evidence: crate::stats::production_accounts::ProductionEvidence,
    household_core: Vec<i32>,
    nation_start: i32,
    continent_start: i32,
    international_bank: Vec<i32>,
}

impl WorldState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn inventory_write_offs(&self) -> &crate::stats::losses::CarryingLossEvidence {
        &self.loss_evidence.carrying
    }

    /// The state enterprise still owns its share of the opening guarantee while it is reserved.
    pub(crate) fn reserved_group_cash(&self, group: usize) -> i64 {
        self.opening_reserve
            .filter(|bid| bid.buyer == crate::stats::Account::Group(group as i32))
            .map_or(0, |bid| i64::from(bid.base_price) * i64::from(bid.quantity))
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
        let any: &mut dyn Any = self.components[index].as_mut();
        any.downcast_mut::<C>()
            .expect("type index matches component")
    }

    /// Two distinct components at once, both mutable. Panics if `A` and `B` are the same type.
    pub fn get2_mut<A: Component, B: Component>(&mut self) -> (&mut A, &mut B) {
        let (ia, ib) = (self.index_of::<A>(), self.index_of::<B>());
        assert_ne!(ia, ib, "get2_mut needs two distinct components");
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

    /// Serialized sections ordered by key (UTF-16 code units, like C# `StringComparer.Ordinal`).
    pub fn sections(&self) -> Vec<RawSection> {
        let mut out: Vec<RawSection> = self
            .components
            .iter()
            .map(|c| {
                let mut w = DotNetWriter::new(Vec::new());
                c.write(&mut w);
                RawSection {
                    key: c.key().to_string(),
                    version: c.version(),
                    bytes: w.into_inner(),
                }
            })
            .collect();
        out.sort_by(|a, b| a.key.encode_utf16().cmp(b.key.encode_utf16()));
        out
    }

    /// The sections of every component whose key is not in `skip`, in registration order.
    pub fn sections_except(&self, skip: &[&str]) -> Vec<RawSection> {
        self.components
            .iter()
            .filter(|c| !skip.contains(&c.key()))
            .map(|c| {
                let mut w = DotNetWriter::new(Vec::new());
                c.write(&mut w);
                RawSection {
                    key: c.key().to_string(),
                    version: c.version(),
                    bytes: w.into_inner(),
                }
            })
            .collect()
    }

    /// Reads one section into its existing component. An unknown key is an error.
    pub fn load_section(&mut self, s: &RawSection) -> Result<(), SimError> {
        let index = *self
            .by_key
            .get(s.key.as_str())
            .ok_or_else(|| SimError::UnknownSection(s.key.clone()))?;
        let mut r = DotNetReader::new(&s.bytes);
        self.components[index].read(&mut r, s.version)?;
        Ok(())
    }

    /// Reads every component from its section. An unknown or missing key is an error.
    pub fn load_sections<B: AsRef<[u8]>>(
        &mut self,
        sections: &[RawSection<B>],
    ) -> Result<(), SimError> {
        let mut seen = vec![false; self.components.len()];
        for s in sections {
            let index = *self
                .by_key
                .get(s.key.as_str())
                .ok_or_else(|| SimError::UnknownSection(s.key.clone()))?;
            let mut r = DotNetReader::new(s.bytes.as_ref());
            self.components[index].read(&mut r, s.version)?;
            seen[index] = true;
        }
        match seen.iter().position(|ok| !ok) {
            Some(i) => Err(SimError::MissingSection(
                self.components[i].key().to_string(),
            )),
            None => Ok(()),
        }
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
            c.write(&mut section);
            bytes = section.into_inner();
            // FnvSink cannot fail. Reuse one section buffer instead of retaining the whole world.
            let _ = hash.write_string(c.key());
            let _ = hash.write_i32(c.version());
            let _ = hash.write_bytes(&bytes);
        }
        hash.into_inner().hash()
    }
}

/// Registers the world hierarchy, routes, the static tables derived from the map, and `world.roads`.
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
        let routes = build_routes(&map, &nodes, config)?;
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
        b.services.add(nodes)?;
        b.services.add(routes)?;
        b.services.add(specialties)?;
        b.services.add(tolls)?;
        b.services.add(banks)?;
        b.services.add(hazards)?;
        b.services.add(ports)?;
        b.services.add(distances)?;
        b.world.add(roads)
    }
}
