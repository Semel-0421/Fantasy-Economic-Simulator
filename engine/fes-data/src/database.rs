//! All static definitions, immutable after load, matching C# `GameDatabase`.
use crate::defs::{
    AidKind, EraScaleDef, FacilityDef, GoodCategoryDef, GoodDef, GoodStage, GoodTags, GoodTraits,
    MarketProfileRule, ModifierTarget, RecipeDef, RecipeLine, SpecialtyKind, SpecialtyRule,
    WorldEventDef,
};
use crate::era_scales;
use crate::food_groups::{self, FoodGroupDef, FOOD_GROUPS_FILE};
use crate::goods_tags;
use crate::harvest::{self, HarvestDef, HARVEST_FILE};
use crate::map::MapDef;
use crate::{try_parse_enum_name, CsvTable, DataError, DataSource, SimulationConfig};
use fes_core::det::det_hash::{combine, of};
use fes_core::{Climate, Fx, GoodId, IndustryTier, QualityGrade, WorldLevel};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const GOODS_FILE: &str = "goods.csv";
pub const RECIPES_FILE: &str = "recipes.csv";
pub const FACILITIES_FILE: &str = "facilities.csv";
pub const EVENTS_FILE: &str = "events.csv";
pub const MARKET_PROFILES_FILE: &str = "market_profiles.csv";
pub const CONFIG_FILE: &str = "config.csv";
pub const SPECIALTIES_FILE: &str = "specialties.csv";
pub use crate::era_scales::ERAS_FILE;

const FOOD_CATEGORY: &str = "food";
const DRINK_CATEGORY: &str = "drink";

fn bad(message: String) -> DataError {
    DataError::Format(message)
}

/// Hash of one file: line endings and leading byte order marks are normalized first, so the same
/// data checked out with CRLF or LF yields the same hash.
pub fn hash_text(file: &str, text: &str) -> u64 {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let normalized = normalized.trim_start_matches('\u{feff}');
    combine(u64::from(of(file)), u64::from(of(normalized)))
}

/// The hash a save header carries: the definitions plus the map.
pub fn data_hash(db: &GameDatabase, map: &MapDef) -> u64 {
    combine(db.content_hash(), map.compute_hash())
}

#[derive(Clone, Debug)]
pub struct GameDatabase {
    pub config: SimulationConfig,
    pub categories: Vec<GoodCategoryDef>,
    /// Indexed by `GoodId.0`.
    pub goods: Vec<GoodDef>,
    pub recipes: Vec<RecipeDef>,
    pub facilities: Vec<FacilityDef>,
    pub events: Vec<WorldEventDef>,
    pub history_events: Vec<crate::history_events::HistoryEffectDef>,
    pub market_profiles: Vec<MarketProfileRule>,
    pub harvests: Vec<HarvestDef>,
    pub food_groups: Vec<FoodGroupDef>,
    specialties: BTreeMap<String, SpecialtyRule>,
    era_scales: Vec<EraScaleDef>,
    era: u8,
    tag_names: Vec<String>,
    exclusive_tag_mask: u64,
    /// Keys of goods whose era is after the loaded one.
    later_goods: HashSet<String>,
    category_by_key: HashMap<String, i32>,
    base_good_by_key: HashMap<String, i32>,
    content_hash: u64,
}

/// Reads data files in order and folds their text into the content hash.
struct Reader<'a> {
    source: &'a dyn DataSource,
    hash: u64,
}

impl Reader<'_> {
    fn read(
        &mut self,
        file: &str,
        required: bool,
        hash_the_text: bool,
    ) -> Result<Option<CsvTable>, DataError> {
        if !self.source.exists(file) {
            if required {
                return Err(DataError::NotFound(format!(
                    "Required data file '{file}' is missing."
                )));
            }
            return Ok(None);
        }
        let text = self.source.read_text(file)?;
        if hash_the_text {
            self.hash = combine(self.hash, hash_text(file, &text));
        }
        CsvTable::parse(file, &text).map(Some)
    }
}

impl GameDatabase {
    /// Loads every definition file, config first (hashed by its effective values, not its text).
    pub fn load(source: &dyn DataSource) -> Result<GameDatabase, DataError> {
        Self::load_at_era(source, 1)
    }

    /// Loads the definitions of one era: goods of later eras are skipped, and each facility gets
    /// the recipe of the latest era not after it.
    pub fn load_at_era(source: &dyn DataSource, era: u8) -> Result<GameDatabase, DataError> {
        if !(1..=4).contains(&era) {
            return Err(bad(format!("era must be 1 to 4, not {era}.")));
        }
        let mut reader = Reader { source, hash: 0 };
        let config_table = reader.read(CONFIG_FILE, false, false)?;
        let config = SimulationConfig::load(config_table.as_ref())?;
        reader.hash = combine(reader.hash, config.compute_hash());
        let mut db = GameDatabase {
            config,
            categories: Vec::new(),
            goods: Vec::new(),
            recipes: Vec::new(),
            facilities: Vec::new(),
            events: Vec::new(),
            history_events: Vec::new(),
            market_profiles: Vec::new(),
            harvests: Vec::new(),
            food_groups: Vec::new(),
            specialties: BTreeMap::new(),
            era_scales: Vec::new(),
            era,
            tag_names: Vec::new(),
            exclusive_tag_mask: 0,
            later_goods: HashSet::new(),
            category_by_key: HashMap::new(),
            base_good_by_key: HashMap::new(),
            content_hash: 0,
        };
        let goods = reader.read(GOODS_FILE, true, true)?;
        db.load_goods(&goods.expect("required file is present"))?;
        let recipes = reader.read(RECIPES_FILE, false, true)?;
        let facilities = reader.read(FACILITIES_FILE, false, true)?;
        let events = reader.read(EVENTS_FILE, false, true)?;
        let profiles = reader.read(MARKET_PROFILES_FILE, true, true)?;
        let specialties = reader.read(SPECIALTIES_FILE, false, true)?;
        let eras = reader.read(ERAS_FILE, false, true)?;
        db.era_scales = era_scales::load(eras.as_ref(), &db.config)?;
        db.load_tag_vocabulary(specialties.as_ref())?;
        db.load_recipes_and_facilities(recipes.as_ref(), facilities.as_ref())?;
        db.load_events(events.as_ref())?;
        let history = reader.read(
            crate::history_events::HISTORY_EVENTS_FILE,
            false,
            db.config.world_prehistory_weeks > 0,
        )?;
        db.history_events = crate::history_events::load(history.as_ref())?;
        db.load_market_profiles(&profiles.expect("required file is present"))?;
        db.load_specialties(specialties.as_ref())?;
        db.check_exclusive_goods()?;
        let harvests = reader.read(HARVEST_FILE, false, true)?;
        db.harvests = harvest::load(harvests.as_ref(), &db)?;
        let groups = reader.read(FOOD_GROUPS_FILE, false, true)?;
        db.food_groups = food_groups::load(groups.as_ref(), &db)?;
        // Era 1 hashes as before, so saves and fixtures of the first era stay valid.
        db.content_hash = if era == 1 {
            reader.hash
        } else {
            combine(reader.hash, u64::from(era))
        };
        Ok(db)
    }

    /// The era the definitions were loaded for.
    pub fn era(&self) -> u8 {
        self.era
    }

    /// The scale the world starts at in `era` (1 to 4).
    pub fn era_scale(&self, era: u8) -> &EraScaleDef {
        &self.era_scales[usize::from(era) - 1]
    }

    /// The terrain tag vocabulary: the distinct tags of `specialties.csv`, sorted.
    pub fn tags(&self) -> &[String] {
        &self.tag_names
    }

    /// The bit a terrain tag has in `FacilityDef::terrain_mask` and the node tag masks.
    pub fn tag_bit(&self, tag: &str) -> Option<u64> {
        self.tag_names
            .binary_search_by(|t| t.as_str().cmp(tag))
            .ok()
            .map(|i| 1u64 << i)
    }

    /// The bits of the tags that make some good exclusive.
    pub fn exclusive_tag_mask(&self) -> u64 {
        self.exclusive_tag_mask
    }

    fn load_tag_vocabulary(&mut self, t: Option<&CsvTable>) -> Result<(), DataError> {
        let Some(t) = t else { return Ok(()) };
        let mut tags = BTreeSet::new();
        for r in 0..t.row_count() {
            let tag = t.get_string(r, "tag")?;
            if !tag.is_empty() {
                tags.insert(tag);
            }
        }
        if tags.len() > 64 {
            return Err(bad(format!(
                "{}: {} terrain tags; at most 64 are allowed.",
                t.name(),
                tags.len()
            )));
        }
        self.tag_names = tags.into_iter().collect();
        Ok(())
    }

    /// Hash of every definition file's text plus the effective config values (defaults included).
    /// Saves refuse to load against different data.
    pub fn content_hash(&self) -> u64 {
        self.content_hash
    }

    pub fn good_count(&self) -> usize {
        self.goods.len()
    }

    pub fn base_good_count(&self) -> usize {
        self.base_good_by_key.len()
    }

    /// The specialties a terrain tag gives; `None` for a tag specialties.csv does not list.
    pub fn specialty(&self, tag: &str) -> Option<&SpecialtyRule> {
        self.specialties.get(tag)
    }

    /// Every specialty rule, ordered by tag.
    pub fn specialties(&self) -> impl Iterator<Item = &SpecialtyRule> {
        self.specialties.values()
    }

    pub fn good(&self, id: GoodId) -> &GoodDef {
        &self.goods[id.0 as usize]
    }

    pub fn try_get_good(&self, base_key: &str, grade: QualityGrade) -> Option<GoodId> {
        self.base_good_by_key
            .get(base_key)
            .map(|base| GoodId::from(*base, grade))
    }

    /// A good a data file names: `None` for one of a later era, an error for an unknown one.
    pub(crate) fn good_or_later(&self, file: &str, key: &str) -> Result<Option<GoodId>, DataError> {
        let good = self.try_get_good(key, QualityGrade::Low);
        if good.is_none() && !self.later_goods.contains(key) {
            return Err(bad(format!("{file}: unknown good '{key}'.")));
        }
        Ok(good)
    }

    /// When `base_good` is harvested in `climate`; `None` for a good without a season.
    pub fn harvest(&self, base_good: i32, climate: Climate) -> Option<&HarvestDef> {
        self.harvests
            .iter()
            .find(|h| h.base_good == base_good && h.climate == climate)
    }

    pub fn is_seasonal(&self, base_good: i32) -> bool {
        self.harvests.iter().any(|h| h.base_good == base_good)
    }

    fn load_goods(&mut self, t: &CsvTable) -> Result<(), DataError> {
        for r in 0..t.row_count() {
            let key = t.get_string(r, "key")?;
            let category = t.get_string(r, "category")?;
            if self.base_good_by_key.contains_key(&key) || self.later_goods.contains(&key) {
                return Err(bad(format!("goods.csv: duplicate key '{key}'.")));
            }
            let base_price = t.get_long(r, "base_price")?;
            let base_demand = t.get_int_or(r, "base_demand", 0)?;
            let (traits, stage, era, tags) = read_traits(t, r, base_demand)?;
            if era > self.era {
                self.later_goods.insert(key);
                continue;
            }
            let category_index = self.category_index_of(&category);
            let base_index = self.base_good_by_key.len() as i32;
            self.base_good_by_key.insert(key.clone(), base_index);
            let food = (category == FOOD_CATEGORY || category == DRINK_CATEGORY)
                && self.config.food_grade_demand[QualityGrade::Mid as usize].raw() > 0;
            for grade in QualityGrade::ALL {
                let g = *grade as usize;
                let price = self.grade_price(base_price, g, food);
                self.goods.push(GoodDef {
                    id: GoodId::from(base_index, *grade),
                    base_key: key.clone(),
                    category_index,
                    base_price: price.min(i64::from(i32::MAX)) as i32,
                    base_demand: self.grade_demand(base_demand, g, food),
                    traits,
                    stage,
                    era,
                    tags,
                });
            }
        }
        Ok(())
    }

    fn category_index_of(&mut self, category: &str) -> i32 {
        if let Some(index) = self.category_by_key.get(category) {
            return *index;
        }
        let index = self.categories.len() as i32;
        self.category_by_key.insert(category.to_string(), index);
        self.categories.push(GoodCategoryDef {
            index,
            key: category.to_string(),
        });
        index
    }

    fn grade_price(&self, base_price: i64, grade: usize, food: bool) -> i64 {
        let multiplier = if food {
            self.config.food_grade_price[grade]
        } else {
            self.config.grade_price_multiplier[grade]
        };
        multiplier
            .mul_int(base_price)
            .max(crate::money::LEAST_GOOD_PRICE)
    }

    fn grade_demand(&self, base_demand: i32, grade: usize, food: bool) -> i32 {
        let mid = QualityGrade::Mid as usize;
        if !food {
            return base_demand;
        }
        let shares = &self.config.food_grade_demand;
        if grade != mid {
            return rounded_share(base_demand, shares[grade]);
        }
        let mut other = 0i32;
        for (g, share) in shares.iter().enumerate() {
            if g != mid {
                other = other.wrapping_add(rounded_share(base_demand, *share));
            }
        }
        base_demand.wrapping_sub(other).max(0)
    }

    fn load_recipes_and_facilities(
        &mut self,
        recipes: Option<&CsvTable>,
        facilities: Option<&CsvTable>,
    ) -> Result<(), DataError> {
        let (recipe_by_key, later_recipes) = self.load_recipes(recipes)?;
        if let Some(facilities) = facilities {
            self.load_facilities(facilities, &recipe_by_key, &later_recipes)?;
        }
        Ok(())
    }

    /// The recipes whose goods all loaded, by key, and the keys of those with a later-era good.
    fn load_recipes(
        &mut self,
        recipes: Option<&CsvTable>,
    ) -> Result<(HashMap<String, usize>, HashSet<String>), DataError> {
        let mut by_key: HashMap<String, RecipeRows> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        if let Some(recipes) = recipes {
            for r in 0..recipes.row_count() {
                self.read_recipe_row(recipes, r, &mut by_key, &mut order)?;
            }
        }
        let mut recipe_by_key = HashMap::new();
        let mut later = HashSet::new();
        for key in order {
            let rows = by_key.remove(&key).expect("ordered key has rows");
            if rows.later {
                later.insert(key);
                continue;
            }
            recipe_by_key.insert(key.clone(), self.recipes.len());
            let aid_kind = match (rows.aids.first(), rows.outputs.first()) {
                (None, _) => AidKind::None,
                (Some(_), Some(out)) if self.good(out.good).traits.is_necessity => AidKind::Quality,
                (Some(_), _) => AidKind::Quantity,
            };
            self.recipes.push(RecipeDef {
                index: self.recipes.len() as i32,
                key,
                inputs: rows.inputs,
                outputs: rows.outputs,
                aids: rows.aids,
                aid_kind,
            });
        }
        Ok((recipe_by_key, later))
    }

    fn read_recipe_row(
        &self,
        recipes: &CsvTable,
        r: usize,
        by_key: &mut HashMap<String, RecipeRows>,
        order: &mut Vec<String>,
    ) -> Result<(), DataError> {
        let key = recipes.get_string(r, "recipe")?;
        if !by_key.contains_key(&key) {
            by_key.insert(key.clone(), RecipeRows::default());
            order.push(key.clone());
        }
        let lines = by_key.get_mut(&key).expect("just inserted");
        let good_key = recipes.get_string(r, "good")?;
        let grade: QualityGrade = recipes.get_enum(r, "grade")?;
        if self.later_goods.contains(&good_key) {
            lines.later = true;
            return Ok(());
        }
        let good = self.try_get_good(&good_key, grade).ok_or_else(|| {
            bad(format!(
                "recipes.csv row {}: unknown good '{good_key}'.",
                r + 1
            ))
        })?;
        let line = RecipeLine {
            good,
            quantity: recipes.get_int(r, "qty")?,
        };
        if line.quantity < 0 {
            return Err(bad(format!(
                "recipes.csv row {}: qty must not be negative.",
                r + 1
            )));
        }
        let role = recipes.get_string(r, "role")?;
        let role_lines = match role.as_str() {
            "in" => &mut lines.inputs,
            "out" => &mut lines.outputs,
            "aid" => &mut lines.aids,
            _ => {
                return Err(bad(format!(
                    "recipes.csv row {}: role must be 'in', 'aid' or 'out'.",
                    r + 1
                )))
            }
        };
        if role_lines.iter().any(|l| l.good == good) {
            return Err(bad(format!(
                "recipes.csv row {}: '{good_key}' is listed twice as '{role}' in recipe '{key}'.",
                r + 1
            )));
        }
        if role == "aid" && !role_lines.is_empty() {
            return Err(bad(format!(
                "recipes.csv: recipe '{key}' has more than one aid."
            )));
        }
        role_lines.push(line);
        Ok(())
    }

    fn load_facilities(
        &mut self,
        t: &CsvTable,
        recipe_by_key: &HashMap<String, usize>,
        later_recipes: &HashSet<String>,
    ) -> Result<(), DataError> {
        let columns = recipe_columns(t)?;
        let mut keys = HashSet::new();
        for r in 0..t.row_count() {
            let key = t.get_string(r, "key")?;
            let row = r + 1;
            if !keys.insert(key.clone()) {
                return Err(bad(format!("facilities.csv: duplicate key '{key}'.")));
            }
            let by_era = recipes_by_era(t, r, &columns)?;
            let Some((first_era, _)) = by_era.first() else {
                return Err(bad(format!("facilities.csv row {row}: no recipe.")));
            };
            let first_era = *first_era;
            let terrain_mask = self.terrain_mask_of(t, r)?;
            if first_era > self.era {
                continue;
            }
            let recipe_key = by_era
                .iter()
                .rev()
                .find(|(era, _)| *era <= self.era)
                .map(|(_, k)| k.clone())
                .expect("the first era is not after the loaded one");
            let recipe = match recipe_by_key.get(&recipe_key) {
                Some(recipe) => *recipe,
                None if later_recipes.contains(&recipe_key) => {
                    return Err(bad(format!(
                        "facilities.csv row {row}: facility '{key}' uses recipe '{recipe_key}', which needs goods of a later era than {}.",
                        self.era
                    )))
                }
                None => {
                    return Err(bad(format!(
                        "facilities.csv row {row}: unknown recipe '{recipe_key}'."
                    )))
                }
            };
            let tier: IndustryTier = t.get_enum(r, "tier")?;
            let state_owned = t.get_int_or(r, "state_owned", 0)? != 0;
            let strategic = t.get_int_or(r, "strategic", 0)? != 0;
            let core_only = t.get_int_or(r, "core_only", 0)? != 0;
            self.facilities.push(FacilityDef {
                index: self.facilities.len() as i32,
                key,
                tier,
                strategic,
                core_only,
                recipe,
                state_owned,
                era: first_era,
                terrain_mask,
            });
        }
        Ok(())
    }

    /// The `terrain` column: tags separated by `|`, each in the vocabulary. 0 = anywhere.
    fn terrain_mask_of(&self, t: &CsvTable, r: usize) -> Result<u64, DataError> {
        let mut mask = 0u64;
        for tag in t.get_string_or(r, "terrain", "")?.split('|') {
            let tag = tag.trim();
            if tag.is_empty() {
                continue;
            }
            mask |= self.tag_bit(tag).ok_or_else(|| {
                bad(format!(
                    "facilities.csv row {}: unknown terrain tag '{tag}'.",
                    r + 1
                ))
            })?;
        }
        Ok(mask)
    }

    fn load_events(&mut self, t: Option<&CsvTable>) -> Result<(), DataError> {
        let Some(t) = t else { return Ok(()) };
        for r in 0..t.row_count() {
            let def = WorldEventDef {
                index: self.events.len() as i32,
                key: t.get_string(r, "key")?,
                scope_level: t.get_enum(r, "level")?,
                category_index: self.category_or_all(t, r)?,
                target: t.get_enum::<ModifierTarget>(r, "target")?,
                multiplier: Fx::from_permille(t.get_long(r, "mul_permille")?),
                duration_turns: t.get_int(r, "duration")?,
                chance_permille: t.get_int(r, "chance_permille")?,
            };
            if def.duration_turns < 1 {
                return Err(bad(format!(
                    "events.csv row {}: duration must be >= 1.",
                    r + 1
                )));
            }
            // Value modifiers are read only when a market reprices, so they must outlast the
            // slowest tier they cover.
            let slowest = self.config.tier_cadences[def.scope_level as usize..]
                .iter()
                .fold(1, |slowest, c| slowest.max(c.period));
            if def.target == ModifierTarget::Value && def.duration_turns < slowest {
                return Err(bad(format!(
                    "events.csv row {}: Value event '{}' lasts {} turns but its markets reprice every {slowest}.",
                    r + 1,
                    def.key,
                    def.duration_turns
                )));
            }
            self.events.push(def);
        }
        Ok(())
    }

    fn load_market_profiles(&mut self, t: &CsvTable) -> Result<(), DataError> {
        for r in 0..t.row_count() {
            let mask = grade_mask(t, r)?;
            let level: WorldLevel = t.get_enum(r, "level")?;
            let category_index = self.category_or_all(t, r)?;
            let tag = profile_tag(t, r)?;
            self.market_profiles.push(MarketProfileRule {
                level,
                category_index,
                grade_mask: mask,
                tag,
            });
        }
        Ok(())
    }

    /// The rows `tag,good,kind`; rows of one tag add up.
    fn load_specialties(&mut self, t: Option<&CsvTable>) -> Result<(), DataError> {
        let Some(t) = t else { return Ok(()) };
        let mut by_tag: BTreeMap<String, TagRows> = BTreeMap::new();
        for r in 0..t.row_count() {
            let tag = t.get_string(r, "tag")?;
            self.read_kind_row(t, r, by_tag.entry(tag).or_default())?;
        }
        for (tag, rows) in by_tag {
            let kind = if rows.exclusive.is_empty() {
                SpecialtyKind::Affinity
            } else {
                SpecialtyKind::Exclusive
            };
            if kind == SpecialtyKind::Exclusive {
                self.exclusive_tag_mask |= self.tag_bit(&tag).unwrap_or(0);
            }
            self.specialties.insert(
                tag.clone(),
                SpecialtyRule {
                    tag,
                    kind,
                    base_goods: rows.goods.into_iter().collect(),
                    exclusive_goods: rows.exclusive.into_iter().collect(),
                },
            );
        }
        Ok(())
    }

    fn read_kind_row(&self, t: &CsvTable, r: usize, rows: &mut TagRows) -> Result<(), DataError> {
        let good_key = t.get_string(r, "good")?;
        let kind = t.get_string(r, "kind")?;
        if kind != "exclusive" && kind != "affinity" {
            return Err(bad(format!(
                "{} row {}: kind must be 'exclusive' or 'affinity', not '{kind}'.",
                t.name(),
                r + 1
            )));
        }
        if self.later_goods.contains(&good_key) {
            return Ok(());
        }
        let base_index = *self.base_good_by_key.get(&good_key).ok_or_else(|| {
            bad(format!(
                "{} row {}: unknown good '{good_key}'.",
                t.name(),
                r + 1
            ))
        })?;
        rows.goods.insert(base_index);
        if kind == "exclusive" {
            rows.exclusive.insert(base_index);
        }
        Ok(())
    }

    /// A Primary facility may put out an exclusive good only on exactly its tag; a works of a
    /// later tier needs no vein.
    fn check_exclusive_goods(&self) -> Result<(), DataError> {
        for rule in self.specialties.values() {
            let bit = self.tag_bit(&rule.tag).unwrap_or(0);
            for &good in &rule.exclusive_goods {
                self.check_exclusive_good(good, &rule.tag, bit)?;
            }
        }
        Ok(())
    }

    fn check_exclusive_good(&self, good: i32, tag: &str, bit: u64) -> Result<(), DataError> {
        let wrong = self.facilities.iter().find(|def| {
            def.tier == IndustryTier::Primary
                && def.terrain_mask != bit
                && self.recipes[def.recipe]
                    .outputs
                    .iter()
                    .any(|l| l.good.base_index() == good)
        });
        let Some(def) = wrong else { return Ok(()) };
        Err(bad(format!(
            "{SPECIALTIES_FILE}: good '{}' is exclusive to '{tag}', but facility '{}' makes it and its terrain is not exactly '{tag}'.",
            self.goods[good as usize * QualityGrade::COUNT].base_key,
            def.key
        )))
    }

    fn category_or_all(&self, t: &CsvTable, row: usize) -> Result<i32, DataError> {
        let category = t.get_string(row, "category")?;
        if category == "*" {
            return Ok(-1);
        }
        self.category_by_key.get(&category).copied().ok_or_else(|| {
            bad(format!(
                "{} row {}: unknown category '{category}'.",
                t.name(),
                row + 1
            ))
        })
    }
}

#[derive(Default)]
struct TagRows {
    goods: BTreeSet<i32>,
    exclusive: BTreeSet<i32>,
}

/// The non-empty recipe cells of row `r`, as (era, recipe key) in era order.
fn recipes_by_era(
    t: &CsvTable,
    r: usize,
    columns: &[(u8, &str)],
) -> Result<Vec<(u8, String)>, DataError> {
    let mut by_era = Vec::new();
    for (era, column) in columns {
        let recipe_key = t.get_string(r, column)?;
        if !recipe_key.is_empty() {
            by_era.push((*era, recipe_key));
        }
    }
    Ok(by_era)
}

/// The recipe columns of facilities.csv with their eras: `recipe_e1` to `recipe_e4`.
fn recipe_columns(t: &CsvTable) -> Result<Vec<(u8, &'static str)>, DataError> {
    const ERA_COLUMNS: [(u8, &str); 4] = [
        (1, "recipe_e1"),
        (2, "recipe_e2"),
        (3, "recipe_e3"),
        (4, "recipe_e4"),
    ];
    let columns: Vec<(u8, &'static str)> = ERA_COLUMNS
        .iter()
        .copied()
        .filter(|(_, c)| t.has_column(c))
        .collect();
    if columns.is_empty() {
        return Err(bad(
            "facilities.csv: missing column 'recipe_e1'.".to_string()
        ));
    }
    Ok(columns)
}

#[derive(Default)]
struct RecipeRows {
    /// A line names a good of a later era, so the recipe does not load.
    later: bool,
    inputs: Vec<RecipeLine>,
    outputs: Vec<RecipeLine>,
    aids: Vec<RecipeLine>,
}

/// The `tag` column of a market profile row: empty = any good.
fn profile_tag(t: &CsvTable, r: usize) -> Result<Option<GoodTags>, DataError> {
    let name = t.get_string_or(r, "tag", "")?;
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    goods_tags::tag_by_name(name)
        .map(Some)
        .ok_or_else(|| bad(format!("{} row {}: unknown tag '{name}'.", t.name(), r + 1)))
}

/// The grades a market profile row carries: `*` or names separated by `|`.
fn grade_mask(t: &CsvTable, r: usize) -> Result<i32, DataError> {
    let grades = t.get_string(r, "grades")?;
    if grades == "*" {
        return Ok((1 << QualityGrade::COUNT) - 1);
    }
    let mut mask = 0i32;
    for g in grades.split('|') {
        let grade = try_parse_enum_name::<QualityGrade>(g.trim())
            .ok_or_else(|| bad(format!("{} row {}: unknown grade '{g}'.", t.name(), r + 1)))?;
        mask |= 1 << grade as i32;
    }
    Ok(mask)
}

fn rounded_share(amount: i32, share: Fx) -> i32 {
    let product = i64::from(amount).wrapping_mul(share.raw());
    (product.wrapping_add(Fx::ONE_RAW / 2) / Fx::ONE_RAW) as i32
}

fn read_traits(
    t: &CsvTable,
    r: usize,
    base_demand: i32,
) -> Result<(GoodTraits, GoodStage, u8, GoodTags), DataError> {
    let weight = t.get_int_or(r, "weight", 1)?;
    let size = t.get_int_or(r, "size", 1)?;
    let row = r + 1;
    let (stage, era, tags) = goods_tags::read(t, r, base_demand)?;
    if weight < 0 || size < 0 {
        return Err(bad(format!(
            "goods.csv row {row}: weight and size must not be negative."
        )));
    }
    let mut good_class = t.get_string_or(r, "class", "necessity")?;
    // An empty class reads as necessity for households, but only a written one is a necessity.
    let is_necessity = !t.has_column("class") || t.get_string_or(r, "class", "")? == "necessity";
    if good_class.is_empty() {
        good_class = "necessity".to_string();
    }
    if !matches!(good_class.as_str(), "necessity" | "luxury" | "semi") {
        return Err(bad(format!(
            "goods.csv row {row}: class must be necessity, semi or luxury, not '{good_class}'."
        )));
    }
    let home_output = t.get_int_or(r, "home_output", 0)?;
    if home_output < 0 {
        return Err(bad(format!(
            "goods.csv row {row}: home_output must not be negative."
        )));
    }
    let spoil_permille = t.get_int_or(r, "spoil_permille", 0)?;
    if !(0..=1000).contains(&spoil_permille) {
        return Err(bad(format!(
            "goods.csv row {row}: spoil_permille must be 0 to 1000."
        )));
    }
    let traits = GoodTraits {
        weight,
        size,
        requires_license: tags.has(GoodTags::LICENSED),
        is_luxury: good_class == "luxury",
        is_semi: good_class == "semi",
        is_necessity,
        made_to_order: tags.has(GoodTags::MADE_TO_ORDER),
        home_output,
        is_preserved: tags.has(GoodTags::PRESERVED),
        spoil_permille,
    };
    Ok((traits, stage, era, tags))
}
