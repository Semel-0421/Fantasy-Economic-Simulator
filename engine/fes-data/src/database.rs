//! All static definitions, immutable after load, matching C# `GameDatabase`.
use crate::buildings::Buildings;
use crate::defs::{
    AidKind, EraScaleDef, FacilityDef, GoodCategoryDef, GoodDef, GoodStage, GoodTags, GoodTraits,
    MarketProfileRule, Method, ModifierTarget, RecipeDef, RecipeLine, SpecialtyKind, SpecialtyRule,
    WorldEventDef,
};
use crate::era_scales;
use crate::era_span::{EraSpan, ERAS};
use crate::food_groups::{self, FoodGroupDef};
use crate::goods_tags;
use crate::harvest::{self, HarvestDef};
use crate::map::MapDef;
use crate::research::{self, Tech, TechId};
use crate::tables::Tables;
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
    with_map(db.content_hash(), map.compute_hash())
}

pub(crate) fn with_map(content: u64, map: u64) -> u64 {
    combine(content, map)
}

#[derive(Clone, Debug)]
pub struct GameDatabase {
    pub config: SimulationConfig,
    pub categories: Vec<GoodCategoryDef>,
    /// Indexed by `GoodId.0`.
    pub goods: Vec<GoodDef>,
    pub recipes: Vec<RecipeDef>,
    /// Whether a recipe puts the good out in this grade, indexed like `goods`.
    made: Vec<bool>,
    pub facilities: Vec<FacilityDef>,
    pub events: Vec<WorldEventDef>,
    pub history_events: Vec<crate::history_events::HistoryEffectDef>,
    pub market_profiles: Vec<MarketProfileRule>,
    pub harvests: Vec<HarvestDef>,
    pub buildings: Buildings,
    pub food_groups: Vec<FoodGroupDef>,
    specialties: BTreeMap<String, SpecialtyRule>,
    era_scales: Vec<EraScaleDef>,
    span: EraSpan,
    techs: Vec<Tech>,
    tag_names: Vec<String>,
    exclusive_tag_mask: u64,
    /// Keys of goods whose era is after the last one held.
    later_goods: HashSet<String>,
    category_by_key: HashMap<String, i32>,
    base_good_by_key: HashMap<String, i32>,
    content_hash: u64,
}

impl GameDatabase {
    /// Loads the definitions of the first era.
    pub fn load(source: &dyn DataSource) -> Result<GameDatabase, DataError> {
        Self::load_eras(source, EraSpan::FIRST)
    }

    /// Loads the definitions for a world that starts in `era` and ends there.
    pub fn load_at_era(source: &dyn DataSource, era: u8) -> Result<GameDatabase, DataError> {
        let span = EraSpan {
            start: era,
            last: era,
        };
        Self::load_eras(source, span)
    }

    /// Loads the goods, methods and research nodes up to the last era of `span`.
    pub fn load_eras(source: &dyn DataSource, span: EraSpan) -> Result<GameDatabase, DataError> {
        let span = span.check()?;
        let tables = Tables::read(source, span.start)?;
        let mut db = GameDatabase {
            config: tables.config,
            categories: Vec::new(),
            goods: Vec::new(),
            recipes: Vec::new(),
            made: Vec::new(),
            facilities: Vec::new(),
            events: Vec::new(),
            history_events: crate::history_events::load(tables.history_events.as_ref())?,
            market_profiles: Vec::new(),
            harvests: Vec::new(),
            buildings: Buildings::default(),
            food_groups: Vec::new(),
            specialties: BTreeMap::new(),
            era_scales: Vec::new(),
            span,
            techs: Vec::new(),
            tag_names: Vec::new(),
            exclusive_tag_mask: 0,
            later_goods: HashSet::new(),
            category_by_key: HashMap::new(),
            base_good_by_key: HashMap::new(),
            content_hash: span.hash(tables.hashes),
        };
        db.load_goods(&tables.goods)?;
        db.era_scales = era_scales::load(tables.eras.as_ref(), &db)?;
        db.load_tag_vocabulary(tables.specialties.as_ref())?;
        db.load_recipes_and_facilities(tables.recipes.as_ref(), tables.facilities.as_ref())?;
        db.check_machine_makers()?;
        db.techs = research::load(tables.research.as_ref(), &db)?;
        research::check(&db)?;
        db.load_events(tables.events.as_ref())?;
        db.load_market_profiles(&tables.market_profiles)?;
        db.load_specialties(tables.specialties.as_ref())?;
        db.check_exclusive_goods()?;
        db.harvests = harvest::load(tables.harvests.as_ref(), &db)?;
        db.buildings = Buildings::load(tables.buildings.as_ref(), &db)?;
        db.food_groups = food_groups::load(tables.food_groups.as_ref(), &db)?;
        Ok(db)
    }

    /// The era in use when the world starts.
    pub fn era(&self) -> u8 {
        self.span.start
    }

    /// The types that stand when the world starts: those of the era in use and before it.
    pub fn start_types(&self) -> impl Iterator<Item = &FacilityDef> {
        self.facilities.iter().filter(|def| def.era <= self.era())
    }

    /// The recipe a type runs by the newest method of the era in use.
    pub fn starting_recipe(&self, def: i32) -> &RecipeDef {
        &self.recipes[self.facilities[def as usize].method(self.era()).recipe]
    }

    /// The last era whose goods and methods are held.
    pub fn last_era(&self) -> u8 {
        self.span.last
    }

    /// The machine a workshop builds in for a method of `era`, and how many a level.
    pub fn machine_need(&self, era: u8) -> Option<(GoodId, i64)> {
        self.era_scale(era).machine
    }

    /// The output of a recipe that is a machine of an era held, as an index into its outputs.
    pub fn machine_output(&self, recipe: usize) -> Option<usize> {
        let machines = || self.era_scales.iter().filter_map(|era| era.machine);
        let is_machine = |line: &RecipeLine| {
            machines().any(|(good, _)| good.base_index() == line.good.base_index())
        };
        self.recipes[recipe].outputs.iter().position(is_machine)
    }

    /// The machine a recipe makes, as a base good.
    pub fn machine_made(&self, recipe: usize) -> Option<i32> {
        let output = self.machine_output(recipe)?;
        Some(self.recipes[recipe].outputs[output].good.base_index())
    }

    /// The research nodes of eras 2 to the last one held, in file order.
    pub fn techs(&self) -> &[Tech] {
        &self.techs
    }

    /// The node that opens the methods of `era` for this type; `None` for the first era.
    pub fn tech(&self, def: &FacilityDef, era: u8) -> Option<TechId> {
        let trade = self.trade(def)?;
        let node = |t: &Tech| t.trade == trade && t.era == era;
        self.techs.iter().position(node).map(|id| id as TechId)
    }

    /// The method of the type that a node opens.
    pub fn method_of(&self, def: &FacilityDef, tech: TechId) -> Option<Method> {
        let node = &self.techs[usize::from(tech)];
        let mut methods = def.methods.iter().copied();
        let method = methods.find(|method| method.era == node.era)?;
        (self.trade(def) == Some(node.trade)).then_some(method)
    }

    /// The node of the first method that makes `base_good`; `None` for one made from the start.
    pub fn tech_of_good(&self, base_good: i32) -> Option<TechId> {
        let (era, maker) = self.first_maker(base_good)?;
        self.tech(maker, era)
    }

    /// The type with the oldest method that makes `base_good`, and the era of that method.
    pub(crate) fn first_maker(&self, base_good: i32) -> Option<(u8, &FacilityDef)> {
        let makes = |m: &&Method| {
            let outputs = &self.recipes[m.recipe].outputs;
            outputs.iter().any(|l| l.good.base_index() == base_good)
        };
        let makers = self
            .facilities
            .iter()
            .filter_map(|def| Some((def.methods.iter().find(makes)?.era, def)));
        makers.min_by_key(|(era, _)| *era)
    }

    /// The grade an order asks for among `grades` of one good, the lowest first: the lowest that a
    /// recipe held makes, or the lowest of all where nobody makes one of them.
    pub fn grade_to_order(
        &self,
        mut grades: impl Iterator<Item = GoodId> + Clone,
    ) -> Option<GoodId> {
        let is_made = |good: &GoodId| self.made[good.0 as usize];
        grades.clone().find(is_made).or_else(|| grades.next())
    }

    /// The category of what a type makes first, the same in every method.
    pub fn trade(&self, def: &FacilityDef) -> Option<i32> {
        let first = self.recipes[def.methods.first()?.recipe].outputs.first()?;
        Some(self.good(first.good).category_index)
    }

    /// The index of a trade by its key.
    pub fn category(&self, key: &str) -> Option<i32> {
        self.category_by_key.get(key).copied()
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
            if era > self.span.last {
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
        self.made = vec![false; self.goods.len()];
        for line in self.recipes.iter().flat_map(|recipe| &recipe.outputs) {
            self.made[line.good.0 as usize] = true;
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
            let Some(&(first_era, _)) = by_era.first() else {
                return Err(bad(format!("facilities.csv row {row}: no recipe.")));
            };
            let terrain_mask = self.terrain_mask_of(t, r)?;
            if first_era > self.span.last {
                continue;
            }
            let methods = self
                .methods_of(&by_era, recipe_by_key, later_recipes)
                .map_err(|why| bad(format!("facilities.csv row {row}: facility '{key}' {why}.")))?;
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
                methods,
                state_owned,
                era: first_era,
                terrain_mask,
            });
        }
        Ok(())
    }

    /// The methods up to the last era held, or what is wrong with them. A type makes the same good
    /// first in every method: it is what the type digs, grows or sells.
    fn methods_of(
        &self,
        by_era: &[(u8, String)],
        recipe_by_key: &HashMap<String, usize>,
        later_recipes: &HashSet<String>,
    ) -> Result<Vec<Method>, String> {
        let last = self.span.last;
        let method = |(era, key): &(u8, String)| match recipe_by_key.get(key) {
            Some(&recipe) => Ok(Method { era: *era, recipe }),
            None if later_recipes.contains(key) => Err(format!(
                "uses recipe '{key}', which needs goods of a later era than {last}"
            )),
            None => Err(format!("uses the unknown recipe '{key}'")),
        };
        let held = by_era.iter().filter(|(era, _)| *era <= last);
        let methods: Vec<Method> = held.map(method).collect::<Result<_, _>>()?;
        let first = |m: &Method| {
            let line = self.recipes[m.recipe].outputs.first();
            line.map_or("nothing", |l| &self.good(l.good).base_key)
        };
        let good = methods.first().map_or("nothing", first);
        match methods.iter().find(|m| first(m) != good) {
            None => Ok(methods),
            Some(m) => Err(format!(
                "makes '{good}' first, but '{}' in era {}",
                first(m),
                m.era
            )),
        }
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

    /// What a maker of machines makes beside them is read from its first output.
    fn check_machine_makers(&self) -> Result<(), DataError> {
        let is_wrong =
            |&r: &usize| self.recipes[r].outputs.len() > 1 && self.machine_output(r) == Some(0);
        let Some(wrong) = (0..self.recipes.len()).find(is_wrong) else {
            return Ok(());
        };
        Err(bad(format!(
            "recipes.csv: recipe '{}' makes a machine before its other goods.",
            self.recipes[wrong].key
        )))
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
                && def.methods.iter().any(|m| {
                    let outputs = &self.recipes[m.recipe].outputs;
                    outputs.iter().any(|l| l.good.base_index() == good)
                })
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
        self.category(&category).ok_or_else(|| {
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
    const ERA_COLUMNS: [(u8, &str); ERAS as usize] = [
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
    /// A line names a good after the last era held, so the recipe does not load.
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
