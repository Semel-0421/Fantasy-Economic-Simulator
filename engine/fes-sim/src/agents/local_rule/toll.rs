//! The toll of a territory (dispositions design G1 and G2). The house of its core town moves it by
//! a step a year, by its type; a noble gets a part of what the territory takes.
use super::{keep, LocalRule};
use crate::agents::asset_prices::Refs;
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::investing::permille;
use crate::agents::money_ledger::raw_state_excess;
use crate::agents::policy::PolicyState;
use crate::agents::NobleState;
use crate::context::SimContext;
use crate::economy::HouseholdState;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TollFacts {
    /// Whether a noble has what it keeps, or a king's treasury stands at its target.
    pub covers_keep: bool,
    /// What the territory took in tolls this year and the year before.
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
        Ruling::Improver => 1,
        Ruling::Extractor => match facts.income.0.cmp(&facts.income.1) {
            Ordering::Greater => facts.last_dir,
            Ordering::Equal => 0,
            Ordering::Less => -facts.last_dir,
        },
        Ruling::Matcher => toward_mean(facts.own, facts.neighbours),
    }
}

/// The way from a step to the mean of others, given by their sum and number; 0 without any.
fn toward_mean(own: i8, (sum, count): (i64, i64)) -> i8 {
    (sum - i64::from(own) * count).signum() as i8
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
    /// By region in which a road starts: the regions such roads lead to.
    roads: BTreeMap<i32, BTreeSet<i32>>,
}

impl<'a> Review<'a> {
    fn new(world: &'a WorldState, r: Refs<'a>, routes: &RouteTable) -> Self {
        let region = |node: i32| r.nodes.ancestor_at(node, WorldLevel::Region);
        let mut roads = BTreeMap::<i32, BTreeSet<i32>>::new();
        for (&from, &to) in routes.from.iter().zip(&routes.to) {
            roads.entry(region(from)).or_default().insert(region(to));
        }
        Self {
            world,
            r,
            people: by_region(r.nodes, &world.get::<HouseholdState>().population),
            roads,
        }
    }

    /// A territory without people or roads stands still.
    fn move_of(&self, land: &Territory) -> i8 {
        match self.roads.get(&land.region) {
            Some(roads) if self.people.contains_key(&land.region) => {
                let kind = self.world.get::<Dispositions>().ruler(land.house);
                toll_move(kind, self.facts_of(land, roads))
            }
            _ => 0,
        }
    }

    fn facts_of(&self, land: &Territory, roads: &BTreeSet<i32>) -> TollFacts {
        let rule = self.world.get::<LocalRule>();
        let region = land.region as usize;
        let others = roads.iter().filter(|&&far| far >= 0 && far != land.region);
        TollFacts {
            covers_keep: self.covers_keep(land),
            income: (rule.toll_year[region], rule.toll_last[region]),
            last_dir: rule.toll_dir[region],
            own: rule.toll_step[region],
            neighbours: others.fold((0, 0), |(sum, count), &far| {
                (sum + i64::from(rule.toll_step[far as usize]), count + 1)
            }),
        }
    }

    fn covers_keep(&self, land: &Territory) -> bool {
        let Refs { db, nodes, banks } = self.r;
        if land.is_royal(nodes) {
            return raw_state_excess(self.world, nodes, banks, &db.config, land.nation) >= 0;
        }
        let purse = self.world.get::<NobleState>().cash[land.house as usize];
        purse >= keep(self.world, &db.config, land.house)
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
    let review = Review::new(&ctx.world, r, s.get::<RouteTable>());
    let lands = Territory::all(r.nodes, r.banks, ctx.world.get::<NobleState>());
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

/// G2: a noble gets a part of the week's tolls of its territory. It leaves the treasury before the
/// week's tax is counted, so it is none of it.
pub(crate) fn pay_parts(ctx: &mut SimContext) {
    let Some(rule) = ctx.world.try_get::<LocalRule>() else {
        return;
    };
    let s = &ctx.services;
    let nodes = s.get::<NodeTable>();
    let taken = by_region(nodes, &rule.toll_week);
    let share = s.database.config.dispositions.toll_share_permille;
    let lands = Territory::all(nodes, s.get::<NodeBanks>(), ctx.world.get::<NobleState>());
    for land in lands.iter().filter(|land| !land.is_royal(nodes)) {
        let coins = taken.get(&land.region).map_or(0, |&c| permille(c, share));
        let (treasury, house) = (
            Account::BankReserve(land.nation),
            Account::Noble(land.house),
        );
        transfer(
            &mut ctx.world,
            treasury,
            house,
            coins,
            TransferKind::TollPart,
        );
    }
}

/// What places took in tolls while a job held the purses of the world. A toll paid late counts for
/// no place.
#[derive(Default)]
pub struct TollsTaken(Vec<(i32, i64)>);

impl TollsTaken {
    pub(crate) fn add(&mut self, place: i32, coins: i64) {
        self.0.push((place, coins));
    }

    pub(crate) fn settle(self, world: &mut WorldState) {
        if let Some(rule) = world.try_get_mut::<LocalRule>() {
            super::add(&mut rule.toll_week, self.0);
        }
    }
}

/// Counts a toll just paid to the state of `place`.
pub(crate) fn count_toll(world: &mut WorldState, place: i32, coins: i64) {
    TollsTaken(vec![(place, coins)]).settle(world);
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
