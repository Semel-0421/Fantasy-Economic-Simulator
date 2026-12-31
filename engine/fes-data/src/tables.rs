//! The definition files, read in the order in which their texts join the content hash.
use crate::buildings::BUILDINGS_FILE;
use crate::config::CONFIG_FILE;
use crate::database::{
    hash_text, EVENTS_FILE, FACILITIES_FILE, GOODS_FILE, MARKET_PROFILES_FILE, RECIPES_FILE,
    SPECIALTIES_FILE,
};
use crate::era_scales::ERAS_FILE;
use crate::era_span::ERAS;
use crate::food_groups::FOOD_GROUPS_FILE;
use crate::harvest::HARVEST_FILE;
use crate::history_events::HISTORY_EVENTS_FILE;
use crate::research::RESEARCH_FILE;
use crate::{CsvTable, DataError, DataSource, SimulationConfig};
use fes_core::det::det_hash::combine;

pub(crate) struct Tables {
    pub config: SimulationConfig,
    pub goods: CsvTable,
    pub recipes: Option<CsvTable>,
    pub facilities: Option<CsvTable>,
    pub events: Option<CsvTable>,
    pub market_profiles: CsvTable,
    pub specialties: Option<CsvTable>,
    pub eras: Option<CsvTable>,
    pub history_events: Option<CsvTable>,
    pub harvests: Option<CsvTable>,
    pub buildings: Option<CsvTable>,
    pub food_groups: Option<CsvTable>,
    pub research: Option<CsvTable>,
    /// One per starting era, sharing a single read of the definition files.
    pub hashes: [u64; ERAS as usize],
}

impl Tables {
    /// Config first: it is hashed by its effective values, not its text.
    pub fn read(source: &dyn DataSource, start: u8) -> Result<Self, DataError> {
        let mut reader = Reader {
            source,
            hashes: [0; ERAS as usize],
        };
        let (mut config, supplies) =
            SimulationConfig::load_with_supplies(reader.text_free(CONFIG_FILE)?.as_ref())?;
        reader.hashes.fill(combine(0, config.compute_hash()));
        for (i, &coins) in supplies.iter().enumerate() {
            if coins != supplies[0] {
                config.set_start_supply(coins);
                reader.hashes[i] = combine(0, config.compute_hash());
            }
        }
        config.set_start_supply(supplies[start as usize - 1]);
        let has_history = config.world_prehistory_weeks > 0;
        Ok(Self {
            config,
            goods: reader.required(GOODS_FILE)?,
            recipes: reader.optional(RECIPES_FILE)?,
            facilities: reader.optional(FACILITIES_FILE)?,
            events: reader.optional(EVENTS_FILE)?,
            market_profiles: reader.required(MARKET_PROFILES_FILE)?,
            specialties: reader.optional(SPECIALTIES_FILE)?,
            eras: reader.optional(ERAS_FILE)?,
            history_events: if has_history {
                reader.optional(HISTORY_EVENTS_FILE)?
            } else {
                reader.text_free(HISTORY_EVENTS_FILE)?
            },
            harvests: reader.optional(HARVEST_FILE)?,
            buildings: reader.optional(BUILDINGS_FILE)?,
            food_groups: reader.optional(FOOD_GROUPS_FILE)?,
            research: reader.optional(RESEARCH_FILE)?,
            hashes: reader.hashes,
        })
    }
}

pub(crate) fn missing(file: &str) -> DataError {
    DataError::NotFound(format!("Required data file '{file}' is missing."))
}

struct Reader<'a> {
    source: &'a dyn DataSource,
    hashes: [u64; ERAS as usize],
}

impl Reader<'_> {
    fn text(&self, file: &str) -> Result<Option<String>, DataError> {
        if !self.source.exists(file) {
            return Ok(None);
        }
        self.source.read_text(file).map(Some)
    }

    fn required(&mut self, file: &str) -> Result<CsvTable, DataError> {
        self.optional(file)?.ok_or_else(|| missing(file))
    }

    fn optional(&mut self, file: &str) -> Result<Option<CsvTable>, DataError> {
        let Some(text) = self.text(file)? else {
            return Ok(None);
        };
        let part = hash_text(file, &text);
        self.hashes = self.hashes.map(|hash| combine(hash, part));
        CsvTable::parse(file, &text).map(Some)
    }

    /// A file whose text does not join the hash.
    fn text_free(&self, file: &str) -> Result<Option<CsvTable>, DataError> {
        let text = self.text(file)?;
        text.map(|text| CsvTable::parse(file, &text)).transpose()
    }
}
