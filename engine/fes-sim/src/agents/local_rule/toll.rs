//! The toll of a territory (dispositions design G1 and G2). The house of its core town moves it by
//! a step a year, by its type; a noble gets a part of what the territory takes.
use super::{covers_keep, keep_ruled, neighbours, roads_between, tax_years, toward_mean};
use super::{LocalRule, Roads};
use crate::agents::asset_prices::Refs;
use crate::agents::buildings::checkpoint::count_untolled;
use crate::agents::discontent;
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::investing::permille;
use crate::agents::money_ledger::raw_state_excess;
use crate::agents::policy::PolicyState;
use crate::agents::{BankState, NobleState};
use crate::context::{Services, SimContext};
use crate::economy::HouseholdState;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, NodeTolls, RouteTable, WorldState};
use fes_core::{Fx, WorldLevel};
use fes_data::config::DispositionRules;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// The house that holds the core town of `region`, if that is a town.
pub fn holder_of(nodes: &NodeTable, nobles: &NobleState, region: i32) -> Option<i32> {
    let core = nodes.core[region as usize];
    let holder = nobles.city_holder[core as usize];
    (holder >= 0).then_some(holder)
}

/// The region around the seat of a house that holds its core town.
pub(crate) fn territory_of(nodes: &NodeTable, nobles: &NobleState, house: i32) -> Option<i32> {
    let seat = nobles.seat_of(nodes, house)?;
    let region = nodes.ancestor_at(seat, WorldLevel::Region);
    let holds = region >= 0 && holder_of(nodes, nobles, region) == Some(house);
    holds.then_some(region)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TollFacts {
    /// Whether a noble has what it keeps, or a king's treasury stands at its target.
    pub covers_keep: bool,
    /// Whether the cities of the territory are discontent on the mean.
    pub restless: bool,
    /// What the territory took in tolls and its house in tax, this year and the year before.
    pub income: (i64, i64),
    pub last_dir: i8,
    pub own: i8,
    /// The sum of the steps of the neighbours, and how many they are.
    pub neighbours: (i64, i64),
}

/// The way a house moves its toll this year: -1, 0 or 1.
pub fn toll_move(kind: Ruling, facts: TollFacts) -> i8 {
    match kind {
        Ruling::Improver if facts.covers_keep => -1,
        Ruling::Improver if facts.restless => 0,
        Ruling::Improver => 1,
        Ruling::Extractor => match facts.income.0.cmp(&facts.income.1) {
            Ordering::Greater => facts.last_dir,
            Ordering::Equal => 0,
            Ordering::Less => -facts.last_dir,
        },
        Ruling::Matcher => toward_mean(facts.own, facts.neighbours),
    }
}

/// The most steps a lord's toll may be away from the nation's.
pub(super) fn most_steps(rules: &DispositionRules) -> i8 {
    i8::try_from(rules.toll_max_steps).unwrap_or(i8::MAX)
}

/// The land of a lord: a region of a nation whose core town has a holder.
struct Territory {
    region: i32,
    nation: i32,
    house: i32,
}

impl Territory {
    fn all(nodes: &NodeTable, banks: &NodeBanks, nobles: &NobleState) -> Vec<Self> {
        let first = nodes.level_start(WorldLevel::Region);
        let regions = first..first + nodes.level_count(WorldLevel::Region);
        let held = regions.filter_map(|region| {
            Some(Self {
                region,
                nation: banks.nation_of(nodes, region),
                house: holder_of(nodes, nobles, region)?,
            })
        });
        held.filter(|land| land.nation >= 0).collect()
    }

    fn is_royal(&self, nodes: &NodeTable) -> bool {
        nodes.level_of(self.house) == WorldLevel::Nation
    }
}

/// The sum of a column by place over each region in which it is not 0.
pub(super) fn by_region(nodes: &NodeTable, column: &[i64]) -> BTreeMap<i32, i64> {
    let mut sums = BTreeMap::new();
    for (place, &value) in column.iter().enumerate().filter(|(_, &value)| value != 0) {
        let region = nodes.ancestor_at(place as i32, WorldLevel::Region);
        if region >= 0 {
            *sums.entry(region).or_insert(0) += value;
        }
    }
    sums
}

/// What the lords go by in the first week of a year.
struct Review<'a> {
    world: &'a WorldState,
    r: Refs<'a>,
    /// By region with people: how many.
    people: BTreeMap<i32, i64>,
    /// By region, the territories at the other end of its roads. One whose roads lead only to land
    /// that nobody rules has an entry without neighbours: an improver and an extractor still move
    /// there, a matcher stands still.
    roads: Roads,
    /// The territories whose cities are discontent on the mean.
    restless: BTreeSet<i32>,
    /// By node: the tax of the house there, this year and the year before.
    tax: Vec<(i64, i64)>,
}

impl<'a> Review<'a> {
    fn new(world: &'a WorldState, r: Refs<'a>, routes: &RouteTable, lands: &[Territory]) -> Self {
        let region_of = |node| r.nodes.ancestor_at(node, WorldLevel::Region);
        let mut roads = roads_between(routes, region_of);
        keep_ruled(&mut roads, &lands.iter().map(|land| land.region).collect());
        Self {
            world,
            r,
            people: by_region(r.nodes, &world.get::<HouseholdState>().population),
            roads,
            restless: discontent::restless(world, r.nodes, &r.db.config.regional, region_of),
            tax: tax_years(world),
        }
    }

    /// A territory without people or roads stands still.
    fn move_of(&self, land: &Territory) -> i8 {
        let region = land.region;
        if !self.people.contains_key(&region) || !self.roads.contains_key(&region) {
            return 0;
        }
        let kind = self.world.get::<Dispositions>().ruler(land.house);
        toll_move(kind, self.facts_of(land))
    }

    fn facts_of(&self, land: &Territory) -> TollFacts {
        let rule = self.world.get::<LocalRule>();
        let region = land.region as usize;
        let (tax, tax_before) = self.tax[land.house as usize];
        TollFacts {
            covers_keep: self.covers_keep(land),
            restless: self.restless.contains(&land.region),
            income: (
                rule.toll_year[region] + tax,
                rule.toll_last[region] + tax_before,
            ),
            last_dir: rule.toll_dir[region],
            own: rule.toll_step[region],
            neighbours: neighbours(&self.roads, land.region, &rule.toll_step),
        }
    }

    fn covers_keep(&self, land: &Territory) -> bool {
        let Refs { db, nodes, banks } = self.r;
        if land.is_royal(nodes) {
            return raw_state_excess(self.world, nodes, banks, &db.config, land.nation) >= 0;
        }
        covers_keep(self.world, &db.config, land.house)
    }
}

/// G1: every lord goes by the steps as they stood before any of them moved.
pub(super) fn review(ctx: &mut SimContext) {
    let s = &ctx.services;
    let r = Refs {
        db: &s.database,
        nodes: s.get::<NodeTable>(),
        banks: s.get::<NodeBanks>(),
    };
    let most = most_steps(&r.db.config.dispositions);
    let lands = Territory::all(r.nodes, r.banks, ctx.world.get::<NobleState>());
    let review = Review::new(&ctx.world, r, s.get::<RouteTable>(), &lands);
    let moves = lands.iter().map(|land| (land.region, review.move_of(land)));
    let moves: Vec<_> = moves.filter(|&(_, dir)| dir != 0).collect();
    let rule = ctx.world.get_mut::<LocalRule>();
    for (region, dir) in moves {
        let step = &mut rule.toll_step[region as usize];
        *step = step.saturating_add(dir).clamp(-most, most);
        rule.toll_dir[region as usize] = dir;
    }
    refresh_tolls(ctx);
}

/// `agents.toll_parts`: the lords' parts leave the treasuries before anyone of Finance reads them.
/// Every toll is taken in the phases before; production and the building sites, which spend in one
/// of these, hold the parts back (`unpaid_parts`).
pub struct TollParts;

impl System for TollParts {
    fn id(&self) -> &'static str {
        "agents.toll_parts"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        sim_order::EARLY
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        pay_parts(ctx);
        Ok(())
    }
}

/// What a noble gets of the week's tolls of its territory.
struct Part {
    nation: i32,
    house: i32,
    coins: i64,
}

/// G2: the parts of the week, by territory.
fn parts_of_week(world: &WorldState, services: &Services) -> Vec<Part> {
    let Some(rule) = world.try_get::<LocalRule>() else {
        return Vec::new();
    };
    let nodes = services.get::<NodeTable>();
    let taken = by_region(nodes, &rule.toll_week);
    let share = services.database.config.dispositions.toll_share_permille;
    let lands = Territory::all(nodes, services.get(), world.get::<NobleState>());
    let nobles = lands.iter().filter(|land| !land.is_royal(nodes));
    let parts = nobles.filter_map(|land| {
        Some(Part {
            nation: land.nation,
            house: land.house,
            coins: permille(*taken.get(&land.region)?, share),
        })
    });
    parts.collect()
}

/// By nation, what of its treasury is the lords' until their parts are paid.
pub(crate) fn unpaid_parts(world: &WorldState, services: &Services) -> Vec<i64> {
    let mut unpaid = vec![0; world.get::<BankState>().reserve.len()];
    for part in parts_of_week(world, services) {
        unpaid[part.nation as usize] += part.coins;
    }
    unpaid
}

/// The state's tax of the week is less by the parts.
fn pay_parts(ctx: &mut SimContext) {
    for part in parts_of_week(&ctx.world, &ctx.services) {
        let treasury = Account::BankReserve(part.nation);
        let house = Account::Noble(part.house);
        let kind = TransferKind::TollPart;
        transfer(&mut ctx.world, treasury, house, part.coins, kind);
    }
}

/// What places took in tolls while a job held the purses of the world, and what they missed. A toll
/// paid late counts for no place.
#[derive(Default)]
pub struct TollsTaken {
    taken: Vec<(i32, i64)>,
    /// By the tile where cargo came in without a gate.
    untolled: Vec<(u32, i64)>,
}

impl TollsTaken {
    pub(crate) fn add(&mut self, place: i32, coins: i64) {
        self.taken.push((place, coins));
    }

    pub(crate) fn miss(&mut self, tile: u32, coins: i64) {
        self.untolled.push((tile, coins));
    }

    pub(crate) fn settle(self, world: &mut WorldState) {
        if let Some(rule) = world.try_get_mut::<LocalRule>() {
            super::add(&mut rule.toll_week, self.taken);
        }
        count_untolled(world, self.untolled);
    }
}

/// Counts a toll just paid to the state of `place`.
pub(crate) fn count_toll(world: &mut WorldState, place: i32, coins: i64) {
    if let Some(rule) = world.try_get_mut::<LocalRule>() {
        super::add(&mut rule.toll_week, [(place, coins)]);
    }
}

/// Sets the rates the roads charge: the map's, by the nation's step and the lord's.
pub(crate) fn set_rates(ctx: &SimContext, tolls: &mut NodeTolls) {
    let s = &ctx.services;
    let config = &s.database.config;
    let nation = &ctx.world.get::<PolicyState>().toll_step;
    let rule = ctx.world.try_get::<LocalRule>();
    let lord = rule.map_or(&[][..], |rule| &rule.toll_step);
    let step = Fx::from_permille(config.dispositions.toll_step_permille);
    let (nodes, banks) = (s.get::<NodeTable>(), s.get::<NodeBanks>());
    tolls.apply(nodes, banks, (nation, config.policy_step), (lord, step));
}

pub fn refresh_tolls(ctx: &mut SimContext) {
    let mut tolls = std::mem::take(ctx.services.get_mut::<NodeTolls>());
    set_rates(ctx, &mut tolls);
    *ctx.services.get_mut::<NodeTolls>() = tolls;
}
