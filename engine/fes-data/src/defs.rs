//! Immutable static definitions. String keys are the stable identity in data files; dense indices
//! are assigned at load time in file order. Mirrors the C# `Definitions.cs`.
use crate::csv::CsvEnum;
use fes_core::{Fx, GoodId, IndustryTier, QualityGrade, WorldLevel};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoodCategoryDef {
    pub index: i32,
    pub key: String,
}

/// What every grade of a base good shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoodTraits {
    pub weight: i32,
    pub size: i32,
    pub requires_license: bool,
    pub is_luxury: bool,
    pub is_semi: bool,
    /// Class `necessity` written in the data (an empty class is no household good).
    pub is_necessity: bool,
    pub made_to_order: bool,
    pub home_output: i32,
    pub is_preserved: bool,
    /// Share of a stored lot lost each week, in permille.
    pub spoil_permille: i32,
}

/// Where a good sits in a production chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoodStage {
    Raw,
    Material,
    Product,
}

/// A set of good tags, one bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoodTags(pub u16);

impl GoodTags {
    pub const TREASURE: GoodTags = GoodTags(1 << 9);
    pub const CONSUMER: GoodTags = GoodTags(1 << 0);
    pub const CAPITAL: GoodTags = GoodTags(1 << 1);
    pub const POWER: GoodTags = GoodTags(1 << 2);
    pub const CROP: GoodTags = GoodTags(1 << 3);
    pub const PRECIOUS: GoodTags = GoodTags(1 << 4);
    pub const UPGRADE_PART: GoodTags = GoodTags(1 << 5);
    pub const LICENSED: GoodTags = GoodTags(1 << 6);
    pub const MADE_TO_ORDER: GoodTags = GoodTags(1 << 7);
    pub const PRESERVED: GoodTags = GoodTags(1 << 8);
    /// Its buyer has it for years.
    pub const LASTING: GoodTags = GoodTags(1 << 10);

    pub fn has(self, tag: GoodTags) -> bool {
        self.0 & tag.0 == tag.0
    }

    pub fn with(self, tag: GoodTags) -> GoodTags {
        GoodTags(self.0 | tag.0)
    }
}

/// One tradable item: a base good at one quality grade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoodDef {
    pub id: GoodId,
    pub base_key: String,
    pub category_index: i32,
    /// Reference price in the smallest coin unit, already scaled by the grade multiplier.
    pub base_price: i32,
    /// Weekly demand per village-sized market before level weighting.
    pub base_demand: i32,
    pub traits: GoodTraits,
    pub stage: GoodStage,
    /// Era 1-4 in which the good appears.
    pub era: u8,
    pub tags: GoodTags,
}

impl GoodDef {
    pub fn grade(&self) -> QualityGrade {
        self.id.grade()
    }

    /// `base_key@grade` with the grade in lower case.
    pub fn key(&self) -> String {
        format!("{}@{}", self.base_key, self.grade().name().to_lowercase())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecipeLine {
    pub good: GoodId,
    pub quantity: i32,
}

/// Weekly inputs and outputs of one facility at level 1 and full efficiency.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeDef {
    pub index: i32,
    pub key: String,
    pub inputs: Vec<RecipeLine>,
    pub outputs: Vec<RecipeLine>,
    /// At most one tool line, bought when it pays; the facility also works without it.
    pub aids: Vec<RecipeLine>,
    pub aid_kind: AidKind,
}

/// What a recipe's aid buys (aid redesign 5.2), derived at load from its first output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AidKind {
    /// No aid line.
    None,
    /// More output: without the aid each line makes `facility.unaided_output_permille`.
    Quantity,
    /// A necessity: with the aid `facility.aided_grade_up_permille` of each line is a grade higher.
    Quality,
}

/// The way a type works from `era` on, until a later one is known and taken up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Method {
    pub era: u8,
    /// Index into `GameDatabase::recipes`.
    pub recipe: usize,
}

/// A producer type: farms and mines (primary), workshops (secondary), services (tertiary).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FacilityDef {
    pub index: i32,
    pub key: String,
    pub tier: IndustryTier,
    pub strategic: bool,
    pub core_only: bool,
    /// Its recipes in era order, one for each era with an entry of its own; never empty.
    pub methods: Vec<Method>,
    pub state_owned: bool,
    /// The first era the facility has a recipe in.
    pub era: u8,
    /// Bit i set = the facility may stand on nodes tagged with `GameDatabase::tags()[i]`;
    /// 0 = anywhere.
    pub terrain_mask: u64,
}

impl FacilityDef {
    /// The newest method up to `era`; the first one for an era before the type.
    pub fn method(&self, era: u8) -> Method {
        let known = self.methods_to(era).last();
        *known.unwrap_or(&self.methods[0])
    }

    pub fn methods_to(&self, era: u8) -> &[Method] {
        &self.methods[..self.methods.partition_point(|m| m.era <= era)]
    }
}

/// What a world event scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModifierTarget {
    Supply = 0,
    Demand = 1,
    Value = 2,
}

impl ModifierTarget {
    /// The C# enum name.
    pub fn name(self) -> &'static str {
        match self {
            ModifierTarget::Supply => "Supply",
            ModifierTarget::Demand => "Demand",
            ModifierTarget::Value => "Value",
        }
    }
}

impl CsvEnum for ModifierTarget {
    const TYPE_NAME: &'static str = "ModifierTarget";

    fn from_name(name: &str) -> Option<Self> {
        [Self::Supply, Self::Demand, Self::Value]
            .into_iter()
            .find(|t| t.name().eq_ignore_ascii_case(name))
    }
}

/// A random world event that scales a market's supply, demand or value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldEventDef {
    pub index: i32,
    pub key: String,
    pub scope_level: WorldLevel,
    /// Affected category index, or -1 for all categories.
    pub category_index: i32,
    pub target: ModifierTarget,
    pub multiplier: Fx,
    pub duration_turns: i32,
    /// Chance per eligible node per turn, in permille.
    pub chance_permille: i32,
}

/// Whether a terrain tag alone can make a good (`Exclusive`: only facilities standing on exactly
/// that terrain output it) or only favours it (`Affinity`). Both give the same specialty effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialtyKind {
    Exclusive,
    Affinity,
}

/// A terrain tag makes a base good, or a whole category, a specialty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecialtyRule {
    pub tag: String,
    /// `Exclusive` when any row of the tag is exclusive.
    pub kind: SpecialtyKind,
    /// Base good indices the tag makes specialties, sorted.
    pub base_goods: Vec<i32>,
    /// The part of `base_goods` that is exclusive to the tag, sorted.
    pub exclusive_goods: Vec<i32>,
}

/// Which goods the markets of one world level carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketProfileRule {
    pub level: WorldLevel,
    /// Category index, or -1 for all categories.
    pub category_index: i32,
    /// Bit i set = grade i carried.
    pub grade_mask: i32,
    /// The rule matches only goods carrying this tag; `None` = any good.
    pub tag: Option<GoodTags>,
}

impl MarketProfileRule {
    pub fn matches(&self, good: &GoodDef) -> bool {
        (self.category_index < 0 || self.category_index == good.category_index)
            && self.tag.is_none_or(|tag| good.tags.has(tag))
            && (self.grade_mask & (1 << good.grade() as i32)) != 0
    }
}

/// How big the world starts in one era (living-start spec 5.5): the share of the usual population and
/// income, the highest facility level and the merchants a node of each level begins with
/// (continent, nation, region, city, village). `machine` is what a workshop builds in when it takes
/// up a method of the era: the good and the units a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EraScaleDef {
    pub era: u8,
    pub population_permille: i32,
    pub income_permille: i32,
    pub facility_level_cap: i32,
    pub merchants_per_level: [i32; 5],
    pub machine: Option<(GoodId, i64)>,
}
