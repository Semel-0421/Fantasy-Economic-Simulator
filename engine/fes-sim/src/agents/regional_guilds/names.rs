//! Protected names (regional guilds design 8.4): which goods of a region may have one, and how its
//! guild earns it, pays for it and loses it.
pub mod carrying;
pub mod law;
pub(crate) mod seals;

use super::books::GuildBooks;
use super::guild_region;
use crate::agents::groups::GroupTable;
use crate::agents::money_ledger::state_account;
use crate::agents::places::allowed;
use crate::agents::research::usable;
use crate::context::{Services, SimContext};
use crate::economy::markets::LotMark;
use crate::stats::freight::FreightEvidence;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeSpecialties, NodeTable, WorldState};
use fes_core::{GoodId, QualityGrade};
use fes_data::config::RegionalRules;
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, GoodTags, RecipeDef};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// A name goes after so many years in a row with too little sold outside the region.
pub(super) const WEAK_YEARS: i32 = 2;
/// Of every group without one.
const NO_GROUP: i32 = -1;

/// A good of a region under the seal of the guild that earned it. The seals name its row, so no row
/// ever goes: a good that earns its name again gets a new one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Name {
    pub region: i32,
    /// The base good.
    pub good: i32,
    pub guild: i32,
    pub since: i32,
    pub weak_years: i32,
    /// The week it was lost, -1 while it is held.
    pub lost: i32,
}

impl Name {
    pub fn is_held(&self) -> bool {
        self.lost < 0
    }
}

/// Whether the seal on a lot is of a name in force.
pub(crate) fn is_named(world: &WorldState, mark: Option<LotMark>) -> bool {
    mark.is_some_and(|mark| {
        let books = world.try_get::<GuildBooks>();
        books.is_some_and(|books| books.names[usize::from(mark.name)].is_held())
    })
}

/// What a recipe takes in that counts for the origin of its goods: the base goods of all lines but
/// fuel, the aid and its own seed.
pub(crate) fn ingredients<'a>(
    db: &'a GameDatabase,
    recipe: &'a RecipeDef,
) -> impl Iterator<Item = i32> + 'a {
    let made = |base| {
        recipe
            .outputs
            .iter()
            .any(|out| out.good.base_index() == base)
    };
    let lines = recipe.inputs.iter().map(|line| line.good);
    lines
        .filter(|&good| !db.good(good).tags.has(GoodTags::POWER))
        .map(|good| good.base_index())
        .filter(move |&base| !made(base))
}

/// Whether any region may want this good for its name: a luxury in part or in whole, and neither
/// building material nor coin metal nor treasure.
fn is_shown_off(db: &GameDatabase, base: i32) -> bool {
    let good = db.good(GoodId(base * QualityGrade::COUNT as i32));
    let class = good.traits;
    (class.is_luxury || class.is_semi)
        && !good.tags.has(GoodTags::CAPITAL)
        && !good.tags.has(GoodTags::TREASURE)
}

/// A region as the examiners of a name see it.
struct Land<'a> {
    world: &'a WorldState,
    services: &'a Services,
    region: i32,
    places: Vec<i32>,
}

impl<'a> Land<'a> {
    fn of(world: &'a WorldState, services: &'a Services, region: i32) -> Self {
        let nodes = services.get::<NodeTable>();
        let all = 0..nodes.count() as i32;
        Self {
            world,
            services,
            region,
            places: all.filter(|&n| guild_region(nodes, n) == region).collect(),
        }
    }

    fn has_room_for(&self, def: &FacilityDef) -> bool {
        let nodes = self.services.get::<NodeTable>();
        self.places.iter().any(|&node| allowed(def, nodes, node))
    }

    /// Every recipe that can run here by a method the nation knows. What one workshop runs now does
    /// not count, so a good that once passed the test always will.
    fn recipes(&self) -> Vec<&'a RecipeDef> {
        let (db, nodes) = (&self.services.database, self.services.get::<NodeTable>());
        let nation = self.services.get::<NodeBanks>();
        let nation = nation.nation_of(nodes, self.region);
        let types = db.facilities.iter().filter(|def| self.has_room_for(def));
        let methods = types.flat_map(|def| usable(self.world, db, def, NO_GROUP, nation));
        methods
            .map(|(method, _)| &db.recipes[method.recipe])
            .collect()
    }

    /// The base goods that come from here down to the last ingredient: the specialties, and what is
    /// made of nothing else.
    fn own_goods(&self) -> BTreeSet<i32> {
        let db = &self.services.database;
        let grown = self.services.get::<NodeSpecialties>();
        let goods = 0..db.base_good_count() as i32;
        let grows = |good: &i32| self.places.iter().any(|&n| grown.is_specialty(n, *good));
        let mut own: BTreeSet<i32> = goods.filter(grows).collect();
        let recipes = self.recipes();
        loop {
            let made = recipes.iter().filter(|recipe| {
                let mut needs = ingredients(db, recipe).peekable();
                needs.peek().is_some() && needs.all(|good| own.contains(&good))
            });
            let outputs = made.flat_map(|recipe| &recipe.outputs);
            let new: Vec<i32> = outputs
                .map(|line| line.good.base_index())
                .filter(|good| !own.contains(good))
                .collect();
            if new.is_empty() {
                return own;
            }
            own.extend(new);
        }
    }
}

/// PN1, points 1 and 3: the base goods of the region that a guild there may give a name to.
pub fn nameable(world: &WorldState, services: &Services, region: i32) -> BTreeSet<i32> {
    let own = Land::of(world, services, region).own_goods();
    let db = &services.database;
    own.into_iter().filter(|&g| is_shown_off(db, g)).collect()
}

pub fn may_be_named(world: &WorldState, services: &Services, region: i32, base: i32) -> bool {
    nameable(world, services, region).contains(&base)
}

/// PN3: how many of `units` get a seal, by what is `(regional, used)` of each ingredient: the least
/// share of all, rounded down.
pub fn seals(units: i64, regional: &[(i64, i64)]) -> i64 {
    let used = regional.iter().filter(|&&(_, used)| used > 0);
    let part = |&(regional, used): &(i64, i64)| {
        (i128::from(units) * i128::from(regional) / i128::from(used)) as i64
    };
    used.map(part).min().unwrap_or(units)
}

/// What the guilds of a region made of a good in the better grades in a year, who made the most of
/// it, and what left the region.
#[derive(Clone, Copy, Debug, Default)]
struct Trade {
    made: i64,
    maker: (i64, i32),
    exported: i64,
}

impl Trade {
    /// Whether the exports reach `permille` of the output.
    fn reaches(&self, permille: i64) -> bool {
        let made = i128::from(self.made.max(1));
        i128::from(self.exported) * 1000 >= made * i128::from(permille)
    }

    /// Whether they stay under half of that.
    fn is_weak(&self, permille: i64) -> bool {
        let made = i128::from(self.made.max(1));
        i128::from(self.exported) * 2000 < made * i128::from(permille)
    }
}

/// By region and base good.
type Trades = BTreeMap<(i32, i32), Trade>;

/// The trades of the year of the closed quarters, by what the members made of it.
fn trades_of(
    world: &WorldState,
    nodes: &NodeTable,
    made: &BTreeMap<(i32, i32), i64>,
    year: i32,
) -> Trades {
    let groups = world.get::<GroupTable>();
    let mut trades = Trades::new();
    for (&(guild, good), &units) in made {
        let trade: &mut Trade = trades
            .entry((groups.node[guild as usize], good))
            .or_default();
        trade.made += units;
        if units > trade.maker.0 {
            trade.maker = (units, guild);
        }
    }
    for freight in [&world.merchant_freight, &world.venture_freight] {
        count_exports(&mut trades, freight, nodes, year);
    }
    trades
}

fn count_exports(trades: &mut Trades, freight: &FreightEvidence, nodes: &NodeTable, year: i32) {
    let quarters = (1..=4).filter_map(|quarter| freight.quarter(year, quarter));
    for (&(from, to, good), &units) in quarters.flat_map(|quarter| &quarter.delivered) {
        let good = GoodId(good);
        if from < 0 || good.grade() < QualityGrade::High {
            continue;
        }
        let region = guild_region(nodes, from);
        if guild_region(nodes, to) != region {
            let trade = trades.entry((region, good.base_index())).or_default();
            trade.exported += units;
        }
    }
}

/// PN2, PN3: once a year, with the review of the nations: a name whose goods stay at home goes, and
/// the guilds with the largest exports get the names that are free.
pub(crate) fn review_names(ctx: &mut SimContext) {
    if ctx.world.try_get::<GuildBooks>().is_none() {
        return;
    }
    let (year, turn) = (ctx.clock().year(), ctx.turn());
    let made = std::mem::take(&mut ctx.world.get_mut::<GuildBooks>().made);
    let nodes = ctx.services.get::<NodeTable>();
    let trades = trades_of(&ctx.world, nodes, &made, year);
    let rules = &ctx.services.database.config.regional;
    let mut names = std::mem::take(&mut ctx.world.get_mut::<GuildBooks>().names);
    let any_lost = judge(&mut names, &trades, rules.name_export_permille, turn);
    let mut grants = Grants {
        world: &mut ctx.world,
        services: &ctx.services,
        rules,
        turn,
        nameable: BTreeMap::new(),
    };
    grants.give(&mut names, &trades);
    if any_lost {
        seals::unseal(&mut ctx.world, |name| !names[usize::from(name)].is_held());
    }
    ctx.world.get_mut::<GuildBooks>().names = names;
}

/// Whether a name was lost.
fn judge(names: &mut [Name], trades: &Trades, permille: i64, turn: i32) -> bool {
    let mut any_lost = false;
    for name in names.iter_mut().filter(|name| name.is_held()) {
        let trade = trades.get(&(name.region, name.good)).copied();
        let weak = trade.unwrap_or_default().is_weak(permille);
        name.weak_years = if weak { name.weak_years + 1 } else { 0 };
        if name.weak_years >= WEAK_YEARS {
            name.lost = turn;
            any_lost = true;
        }
    }
    any_lost
}

struct Grants<'a> {
    world: &'a mut WorldState,
    services: &'a Services,
    rules: &'a RegionalRules,
    turn: i32,
    /// By region, worked out where a guild claims a name.
    nameable: BTreeMap<i32, BTreeSet<i32>>,
}

impl Grants<'_> {
    /// Larger exports first, then the lower good.
    fn give(&mut self, names: &mut Vec<Name>, trades: &Trades) {
        let line = self.rules.name_export_permille;
        let earned = trades.iter().filter(|(_, t)| t.made > 0 && t.reaches(line));
        let mut claims: Vec<_> = earned
            .map(|(&(region, good), t)| (region, Reverse(t.exported), good, t.maker.1))
            .collect();
        claims.sort_unstable();
        for (region, _, good, guild) in claims {
            let held = names.iter().filter(|n| n.is_held() && n.region == region);
            let taken = held.clone().any(|name| name.good == good);
            let full = held.count() as i64 >= self.rules.name_per_region;
            let numbers_left = names.len() <= usize::from(u16::MAX);
            if taken || full || !numbers_left || !self.passes(region, good) || !self.pay(guild) {
                continue;
            }
            names.push(Name {
                region,
                good,
                guild,
                since: self.turn,
                weak_years: 0,
                lost: -1,
            });
        }
    }

    fn passes(&mut self, region: i32, good: i32) -> bool {
        let (world, services) = (&*self.world, self.services);
        let goods = self.nameable.entry(region);
        let goods = goods.or_insert_with(|| nameable(world, services, region));
        goods.contains(&good)
    }

    /// The fee of the charter, for the treasury of the guild's nation; without the coins no name.
    fn pay(&mut self, guild: i32) -> bool {
        let fee = self.rules.name_charter_fee;
        let groups = self.world.get::<GroupTable>();
        let (cash, region) = (groups.cash[guild as usize], groups.node[guild as usize]);
        if cash < fee {
            return false;
        }
        let (nodes, banks) = (self.services.get(), self.services.get::<NodeBanks>());
        let treasury = state_account(nodes, banks, region);
        let paid = transfer(
            self.world,
            Account::Group(guild),
            treasury,
            fee,
            TransferKind::Fee,
        );
        assert_eq!(paid, fee);
        true
    }
}
