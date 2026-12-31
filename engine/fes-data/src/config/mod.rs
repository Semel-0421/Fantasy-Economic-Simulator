//! `SimulationConfig`: tunable numbers loaded from `config.csv`, matching C# values and hash.
//!
//! Every key has a code default, so the file only needs the values that differ; unknown keys are load
//! errors. The `apply` order follows the C# `SimulationConfigReader` topic by topic.

mod aid;
mod asset_markets;
mod bank_rates_and_finance;
mod buildings;
mod company;
mod contracts_and_associations;
mod cores_hedges_and_forecast;
mod credibility;
mod credit;
mod danger_travel_and_roads;
mod defaults;
mod demand_and_households;
mod dispositions;
mod dividends_and_cargo;
mod eras;
mod fields;
mod fiscal;
mod grades_vehicles_and_food;
mod groups_and_banks;
mod guidance;
mod journey;
mod labor_tax_and_defense;
mod levels;
mod licenses_and_specialties;
mod living_start;
mod merchant_exits;
mod merchant_judgement;
mod merchant_traits;
mod migration_and_investment;
mod news;
#[cfg(feature = "parity")]
mod parity;
mod policy;
mod prices_and_currency;
mod private_banks;
mod reader;
mod regional;
mod request;
mod research;
mod road;
mod seasons;
mod splendour;
mod start;
mod state_projects;
mod statistics;
mod statutory;
mod tiers_and_terrain;
mod tiles;
mod traders_and_nobles;
mod trail;

use crate::{era_span::ERAS, CsvTable, DataError};
use fes_core::det::det_hash;
use reader::Reader;
use std::collections::BTreeMap;

pub use buildings::BuildingRules;
pub use company::CompanyRules;
pub use dispositions::{
    DispositionRules, INVEST_SHARE_BOUNDS, LOAN_OFFSET_BOUNDS, TERM_MARGIN_BOUNDS,
};
pub use eras::EraRules;
pub use fes_core::{TierCadence, WorldLevel};
pub use fields::SimulationConfig;
pub use merchant_exits::MerchantExits;
pub use regional::RegionalRules;
pub use research::ResearchRules;
pub use splendour::SplendourRules;
pub use statutory::{LateDebt, StatutoryShares};

/// The name of the config file in a data source.
pub const CONFIG_FILE: &str = "config.csv";
/// The most coins a continent may have: the path stops there, no remint passes it, and a save over
/// it is refused. It leaves eight times room for a permille product in i64.
pub const COIN_LIMIT: i64 = 1 << 50;
/// A fine unit of metal is worth less than this in coins: a nation's bullion × par stays in i64.
pub const PAR_LIMIT: i64 = 1 << 22;
const MARKET_COMMISSION_KEY: &str = "market.commission_permille";
const MARKET_STORAGE_KEY: &str = "market.storage_permille_per_week";

impl Default for SimulationConfig {
    /// The code defaults, same as `SimulationConfig::defaults()`.
    fn default() -> Self {
        Self::defaults()
    }
}

impl SimulationConfig {
    /// Code defaults only.
    pub fn defaults() -> SimulationConfig {
        Self::load(None).expect("code defaults are valid")
    }

    /// The most shares of a facility that others than its owner may hold (spec 4a K4).
    pub fn facility_max_outside(&self) -> i32 {
        (i64::from(self.facility_shares) * i64::from(self.facility_max_outside_permille) / 1000)
            as i32
    }

    /// Applies the table's `key,value` rows over the code defaults; an unknown key is an error.
    pub fn load(table: Option<&CsvTable>) -> Result<SimulationConfig, DataError> {
        Self::load_with_supplies(table).map(|(config, _)| config)
    }

    pub(crate) fn load_with_supplies(
        table: Option<&CsvTable>,
    ) -> Result<(Self, [i64; ERAS as usize]), DataError> {
        let mut pairs = Vec::new();
        if let Some(table) = table {
            for row in 0..table.row_count() {
                pairs.push((
                    table.get_string(row, "key")?,
                    table.get_string(row, "value")?,
                ));
            }
        }
        let mut reader = Reader::new(pairs);
        let mut config = Self::code_defaults();
        config.apply(&mut reader)?;
        let mut supplies = [config.initial_coin_supply; ERAS as usize];
        for era in 2..=ERAS {
            let key = format!("currency.coin_supply_era_{era}");
            supplies[era as usize - 1] =
                reader.whole(&key, config.initial_coin_supply, 0..=COIN_LIMIT)?;
            // Only the selected value is part of a world's effective settings.
            reader.forget_default(&key, true);
        }
        const LAG_KEY: &str = "statistics.publish_lag_weeks";
        const DEFAULT_LAG: i32 = 2;
        config.statistics_publish_lag_weeks = u32::try_from(reader.int(LAG_KEY, DEFAULT_LAG)?)
            .map_err(|_| {
                DataError::Format(format!("config.csv: {LAG_KEY} must be nonnegative."))
            })?;
        const LIFE_KEY: &str = "statistics.facility_life_years";
        const DEFAULT_LIFE: i32 = 20;
        let life = reader.int(LIFE_KEY, DEFAULT_LIFE)?;
        if life <= 0 {
            return Err(DataError::Format(format!(
                "config.csv: {LIFE_KEY} must be positive."
            )));
        }
        config.statistics_facility_life_years = life as u32;
        statistics::read(&mut config, &mut reader)?;
        news::read(&mut config, &mut reader)?;
        if let Some(key) = reader.unknown_key() {
            return Err(DataError::Format(format!(
                "config.csv: unknown key '{key}'."
            )));
        }
        config.effective = reader.into_effective();
        // A default publication delay must still load worlds saved before offices existed.
        if config.statistics_publish_lag_weeks == DEFAULT_LAG as u32 {
            config.effective.remove(LAG_KEY);
        }
        if life == DEFAULT_LIFE {
            config.effective.remove(LIFE_KEY);
        }
        if config.market_commission_permille == 0 {
            config.effective.remove(MARKET_COMMISSION_KEY);
        }
        if config.market_storage_permille_per_week == 0 {
            config.effective.remove(MARKET_STORAGE_KEY);
        }
        if config.policy_company_tax_step_permille == 0 {
            config.effective.remove(policy::COMPANY_TAX_STEP_KEY);
        }
        statistics::omit_defaults(&mut config);
        news::omit_defaults(&mut config);
        aid::omit_defaults(&mut config);
        Ok((config, supplies))
    }

    pub(crate) fn set_start_supply(&mut self, coins: i64) {
        self.initial_coin_supply = coins;
        self.effective
            .insert("currency.coin_supply".into(), coins.to_string());
    }

    fn apply(&mut self, r: &mut Reader) -> Result<(), DataError> {
        levels::apply(self, r)?;
        grades_vehicles_and_food::apply(self, r)?;
        contracts_and_associations::apply(self, r)?;
        cores_hedges_and_forecast::apply(self, r)?;
        tiers_and_terrain::apply(self, r)?;
        trail::apply(self, r)?;
        road::apply(self, r)?;
        journey::apply(self, r)?;
        tiles::apply(self, r)?;
        danger_travel_and_roads::apply(self, r)?;
        groups_and_banks::apply(self, r)?;
        policy::apply(self, r)?;
        demand_and_households::apply(self, r)?;
        traders_and_nobles::apply(self, r)?;
        migration_and_investment::apply(self, r)?;
        aid::apply(self, r)?;
        labor_tax_and_defense::apply(self, r)?;
        state_projects::apply(self, r)?;
        bank_rates_and_finance::apply(self, r)?;
        asset_markets::apply(self, r)?;
        licenses_and_specialties::apply(self, r)?;
        merchant_judgement::apply(self, r)?;
        credit::apply(self, r)?;
        merchant_traits::apply(self, r)?;
        dividends_and_cargo::apply(self, r)?;
        prices_and_currency::apply(self, r)?;
        guidance::apply(self, r)?;
        start::apply(self, r)?;
        request::apply(self, r)?;
        seasons::apply(self, r)?;
        private_banks::apply(self, r)?;
        credibility::apply(self, r)?;
        fiscal::apply(self, r)?;
        merchant_exits::apply(self, r)?;
        statutory::apply(self, r)?;
        self.eras = EraRules::read(r)?;
        self.research = ResearchRules::read(r)?;
        self.dispositions = DispositionRules::read(r)?;
        self.regional = RegionalRules::read(r)?;
        self.market_commission_permille = r.int(MARKET_COMMISSION_KEY, 0)?;
        if !(0..=1000).contains(&self.market_commission_permille) {
            return Err(DataError::Format(format!(
                "config.csv: {MARKET_COMMISSION_KEY} needs 0 to 1000 permille."
            )));
        }
        policy::check_lords(&self.dispositions)?;
        self.market_storage_permille_per_week = r.int(MARKET_STORAGE_KEY, 0)?;
        if !(0..=1000).contains(&self.market_storage_permille_per_week) {
            return Err(DataError::Format(format!(
                "config.csv: {MARKET_STORAGE_KEY} needs 0 to 1000 permille."
            )));
        }
        living_start::apply(self, r)
    }

    /// Every key with its effective value (file or default), sorted by key.
    pub fn effective_values(&self) -> &BTreeMap<String, String> {
        &self.effective
    }

    /// Hash of the effective values, so a changed code default changes the data hash just like an
    /// edited file, while comments, row order and explicitly restated defaults do not.
    pub fn compute_hash(&self) -> u64 {
        let mut hash = u64::from(det_hash::of(CONFIG_FILE));
        for (key, value) in &self.effective {
            let entry =
                det_hash::combine(u64::from(det_hash::of(key)), u64::from(det_hash::of(value)));
            hash = det_hash::combine(hash, entry);
        }
        hash
    }
}
