//! The economy module: markets, event modifiers, currency, households and their cash (C# `FES.Economy`).
pub mod coinage;
pub mod coinage_split;
pub mod coinage_system;
pub mod credibility;
pub mod credibility_math;
pub mod currency;
pub mod currency_system;
pub mod debasement;
pub mod emergency;
pub mod fiscal;
pub mod fiscal_math;
pub mod fiscal_year;
pub mod hoards;
pub mod house_demand;
pub mod household_cash;
pub mod households;
pub mod layout;
pub mod markets;
pub mod metal_flows;
pub mod metal_purchases;
pub mod metals_math;
pub mod mining_rights;
pub mod modifier_fold;
pub mod modifiers;
pub mod name_demand;
pub mod national_credibility;
pub mod pricing;
pub mod recoinage;
pub(crate) mod settlement;
pub mod sovereign_sales;
pub mod standard_coin;
pub mod state_loans;
pub mod treasure;
pub mod treasure_demand;
pub mod usual_prices;
pub mod world_events;
pub mod year_figures;

use crate::error::SimError;
use crate::module::{Module, SimBuilder};
use crate::world::{NodeSpecialties, NodeTable};
use crate::SimClock;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::sync::Arc;

pub use coinage::Coinage;
pub use coinage_system::{CoinageSystem, NationMinted};
pub use currency::{CurrencyState, GoldStandardCurrencyModel};
pub use currency_system::{CurrencyMinted, CurrencyModel, CurrencyModelService, CurrencySystem};
pub use household_cash::HouseholdCash;
pub use households::HouseholdState;
pub use layout::MarketLayoutBuilder;
pub use markets::{MarketFlows, MarketStore};
pub use metal_purchases::MintBidSystem;
pub use mining_rights::{MiningRights, MiningRightsSystem};
pub use modifier_fold::ModifierFoldSystem;
pub use modifiers::{MarketModifier, MarketModifierTable};
pub use pricing::{market_view, GoodQuote, MarketView, PricingSystem};
pub use settlement::{clear_market_order, quote_market_order, MarketOrder, MarketOrderQuote};
pub use world_events::{WorldEventStarted, WorldEventSystem};

/// Writes a column the way C# `NativeIO.WriteArray` does: its length, then the elements.
pub(crate) fn write_i32s(w: &mut DotNetWriter<Vec<u8>>, column: &[i32]) {
    let _ = w.write_i32(column.len() as i32);
    for v in column {
        let _ = w.write_i32(*v);
    }
}

pub(crate) fn write_i64s(w: &mut DotNetWriter<Vec<u8>>, column: &[i64]) {
    let _ = w.write_i32(column.len() as i32);
    for v in column {
        let _ = w.write_i64(*v);
    }
}

fn read_length(r: &mut DotNetReader, expected: usize) -> Result<(), IoError> {
    let length = r.read_i32()?;
    if length < 0 || length as usize != expected {
        return Err(IoError::InvalidLength);
    }
    Ok(())
}

/// Reads into a column whose length must match the saved one (C# `NativeIO.ReadArray`).
pub(crate) fn read_i32s(r: &mut DotNetReader, column: &mut [i32]) -> Result<(), IoError> {
    read_length(r, column.len())?;
    for v in column.iter_mut() {
        *v = r.read_i32()?;
    }
    Ok(())
}

pub(crate) fn read_i64s(r: &mut DotNetReader, column: &mut [i64]) -> Result<(), IoError> {
    read_length(r, column.len())?;
    for v in column.iter_mut() {
        *v = r.read_i64()?;
    }
    Ok(())
}

/// Registers markets, modifiers, flows, currency, households and household cash (C# `EconomyModule`).
/// Requires the world module. Registers the world-event, modifier-fold, pricing, currency, coinage
/// and sovereign-sales systems.
pub struct EconomyModule;

impl Module for EconomyModule {
    fn id(&self) -> &'static str {
        "economy"
    }

    fn requires(&self) -> &[&'static str] {
        &["world"]
    }

    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        let db = Arc::clone(&b.services.database);
        let map = Arc::clone(&b.services.map);
        let seed = b.world.get::<SimClock>().seed;
        let nodes = b.services.get::<NodeTable>();
        let specialties = b.services.get::<NodeSpecialties>();
        let markets = MarketLayoutBuilder::build(nodes, &db, specialties)?;
        let flows = MarketFlows::new(nodes, db.categories.len());
        let continents = nodes.continent_count() as usize;
        let mut currency = CurrencyState::new(continents);
        GoldStandardCurrencyModel::initialize(&mut currency, &db.config, seed);
        let nations = nodes.level_count(fes_core::WorldLevel::Nation) as usize;
        let households = HouseholdState::new(nodes, &map, &db.config);
        let node_count = nodes.count();
        let cash = HouseholdCash::new(node_count, markets.cell_count());
        b.services.add(flows)?;
        b.services
            .add(CurrencyModelService(Box::new(GoldStandardCurrencyModel)))?;
        b.world.add(markets)?;
        b.world.add(MarketModifierTable::default())?;
        b.world.add(currency)?;
        b.world.add(Coinage::new(nations, continents))?;
        b.world.add(credibility::Credibility::new(
            nations,
            continents,
            db.config.currency_standard_fineness_permille,
        ))?;
        b.world
            .add(hoards::HouseholdHoards::new(node_count, continents))?;
        b.world
            .add(hoards::PlayerHoards::new(continents, nations))?;
        b.world.add(MiningRights::new(nations))?;
        b.world
            .add(treasure::Treasure::new(&db, b.services.get(), nations))?;
        b.world.add(metal_flows::MetalFlows::default())?;
        b.add_system(Box::new(treasure::TreasureSystem))?;
        b.world.add(households)?;
        b.world.add(pricing::fresh::FreshGroups::default())?;
        b.world.add(cash)?;
        b.add_system(Box::new(WorldEventSystem))?;
        b.add_system(Box::new(ModifierFoldSystem))?;
        b.add_system(Box::<PricingSystem>::default())?;
        b.add_system(Box::new(CurrencySystem))?;
        b.add_system(Box::new(CoinageSystem))?;
        b.add_system(Box::new(emergency::EmergencySystem))?;
        b.add_system(Box::new(MiningRightsSystem))?;
        b.add_system(Box::new(MintBidSystem))?;
        b.add_system(Box::new(sovereign_sales::SovereignSalesSystem::markets()))?;
        b.add_system(Box::new(sovereign_sales::SovereignSalesSystem::cleanup()))
    }
}
