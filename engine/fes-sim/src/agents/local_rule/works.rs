//! What a house builds from its own purse (dispositions design G4 to G7 and G14, plan P-g and P-h;
//! its coins: building race design BC3, plan K-h and K-v). What it picks: `lists`.
use super::farm::FarmLand;
use super::lists::{rivals, Choice};
use super::{above_keep, toll, LocalRule};
use crate::agents::development::DevelopmentState;
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::investing::permille;
use crate::agents::places::project_kind;
use crate::agents::sites::{can_supply, open_site, promised};
use crate::agents::splendour::houses::waits_for_treasury;
use crate::agents::splendour::{Host, Splendour};
use crate::agents::NobleState;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::{Services, SimContext};
use crate::economy::state_loans::left_to_state;
use crate::world::{
    LandSource, NodeTable, RouteTable, SettlementLand, TileCosts, TileGround, TileRoads, TileWorks,
    WorkHolder, WorkKind, WorldState,
};
use crate::SimClock;
use fes_core::WorldLevel;
use fes_data::{RoadGrade, SimulationConfig};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalWork {
    /// Paving of these tiles of a road that starts at the place of the house.
    Road { route: i32, tiles: Vec<u32> },
    /// A facility type on a tile of its land.
    Farm { tile: u32, def: i32 },
    /// A level of a building.
    Building { kind: WorkKind, tile: u32 },
}

impl LocalWork {
    pub fn kind(&self) -> WorkKind {
        match self {
            Self::Road { .. } => WorkKind::Paving,
            Self::Farm { .. } => WorkKind::Farmland,
            Self::Building { kind, .. } => *kind,
        }
    }

    /// The first tile it stands on.
    pub fn tile(&self) -> u32 {
        match self {
            Self::Road { tiles, .. } => tiles[0],
            Self::Farm { tile, .. } | Self::Building { tile, .. } => *tile,
        }
    }
}

/// What the house builds next by its type. Nothing in a set whose tiles hold no roads.
pub fn choose(world: &WorldState, s: &Services, house: i32) -> Option<Choice> {
    let looks = world.get::<Dispositions>().ruler(house) != Ruling::Improver;
    let rival = looks.then(|| rivals(world, s).get(&house).copied());
    choose_beside(world, s, (house, rival.flatten()))
}

/// `choose` for a house whose rival is known.
fn choose_beside(
    world: &WorldState,
    s: &Services,
    (house, rival): (i32, Option<i32>),
) -> Option<Choice> {
    Builder::of(world, s, house, rival)?.next()
}

/// P-h: what a work costs and what it brings its house in a year, `gain / per` coins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Payback {
    price: i128,
    gain: i128,
    per: i128,
}

impl Payback {
    /// The house takes `part` in tolls a year, and the work saves `saved` of the `charge` of the
    /// way; it has its upkeep.
    pub fn of_road(
        price: i64,
        part: i64,
        (saved, charge): (i64, i64),
        config: &SimulationConfig,
    ) -> Self {
        let upkeep = i128::from(config.road_upkeep) * i128::from(WEEKS_PER_YEAR);
        let per = i128::from(charge);
        Self {
            price: price.into(),
            gain: i128::from(part) * i128::from(saved) - upkeep * per,
            per,
        }
    }

    /// The house gets its shares' part of the `profit` of a year.
    pub fn of_farm(price: i64, profit: i64, config: &SimulationConfig) -> Self {
        let share = config.dispositions.farm_share_permille;
        Self {
            price: price.into(),
            gain: i128::from(profit) * i128::from(share),
            per: 1000,
        }
    }

    /// The builder gets `gain_year` more a year and pays the upkeep.
    pub fn of_building(price: i64, upkeep_year: i64, gain_year: i64) -> Self {
        Self {
            price: price.into(),
            gain: i128::from(gain_year) - i128::from(upkeep_year),
            per: 1,
        }
    }

    pub fn price(&self) -> i64 {
        self.price as i64
    }

    /// The years that bring the price back, begun ones whole; `None` when it takes more than
    /// `payback_years`, or for ever.
    pub fn years(&self, config: &SimulationConfig) -> Option<i64> {
        if self.gain <= 0 {
            return None;
        }
        let years = (self.price * self.per + self.gain - 1) / self.gain;
        let in_time = years <= i128::from(config.dispositions.payback_years);
        in_time.then_some(years as i64)
    }

    pub fn is_in_time(&self, config: &SimulationConfig) -> bool {
        self.years(config).is_some()
    }

    /// The part of the price that a year brings back, in thousandths.
    pub fn return_permille(&self) -> i64 {
        let whole = (self.price * self.per).max(1);
        (self.gain * 1000 / whole) as i64
    }
}

/// A house in its land.
pub(super) struct Builder<'a> {
    pub world: &'a WorldState,
    pub s: &'a Services,
    pub nodes: &'a NodeTable,
    pub config: &'a SimulationConfig,
    pub house: i32,
    pub place: i32,
    /// The house it looks at.
    pub rival: Option<i32>,
}

impl<'a> Builder<'a> {
    fn of(world: &'a WorldState, s: &'a Services, house: i32, rival: Option<i32>) -> Option<Self> {
        world.try_get::<TileWorks>()?;
        let nodes = s.get::<NodeTable>();
        let place = world.get::<NobleState>().seat_of(nodes, house)?;
        (nodes.ancestor_at(place, WorldLevel::Nation) >= 0).then_some(Self {
            world,
            s,
            nodes,
            config: &s.database.config,
            house,
            place,
            rival,
        })
    }

    pub fn farm(&self) -> Option<(LocalWork, i64)> {
        FarmLand::of(self.world, self.s, self.house)?.next()
    }

    /// Of a road or a farm; the lists weigh the buildings.
    pub fn payback(&self, work: &LocalWork, price: i64) -> Option<Payback> {
        match work {
            LocalWork::Road { route, tiles } => {
                let saved = self.saved(*route, tiles)?;
                let part = self.toll_part();
                Some(Payback::of_road(price, part, saved, self.config))
            }
            LocalWork::Farm { def, .. } => {
                FarmLand::of(self.world, self.s, self.house)?.payback_of(*def)
            }
            LocalWork::Building { .. } => None,
        }
    }

    /// P-g: the first road from its place to a town that has an unpaved tile in its land, and the
    /// first of these tiles.
    pub fn road(&self) -> Option<(LocalWork, i64)> {
        let routes = self.s.get::<RouteTable>();
        let most = usize::try_from(self.config.dispositions.road_tiles).unwrap_or(0);
        let to_town =
            |&&route: &&i32| self.nodes.level_of(routes.to[route as usize]) == WorldLevel::City;
        let mut ways = routes.out_of(self.place as usize).iter().filter(to_town);
        let (route, tiles) = ways.find_map(|&route| {
            let way = routes.entry(route as usize).filter(|way| way.road)?;
            let open = way
                .tiles
                .iter()
                .copied()
                .filter(|&tile| self.can_pave(tile));
            let tiles: Vec<u32> = open.take(most).collect();
            (!tiles.is_empty()).then_some((route, tiles))
        })?;
        let price = WorkKind::Paving.price(self.config, tiles.len());
        can_supply(self.world, self.s, self.place, WorkKind::Paving)
            .then_some((LocalWork::Road { route, tiles }, price))
    }

    /// G7: the state planned its roads before.
    fn can_pave(&self, tile: u32) -> bool {
        let projects = &self.world.get::<DevelopmentState>().projects;
        let of_state = projects.iter().any(|project| {
            let on_road = matches!(project.kind, project_kind::ROAD | project_kind::HIGHWAY);
            on_road && project.tiles.contains(&tile)
        });
        self.s.get::<SettlementLand>().of(tile as usize) == self.place
            && self.world.get::<TileRoads>().grade(tile as usize) == RoadGrade::Road
            && !of_state
            && !self.world.get::<TileWorks>().is_road_begun(&[tile])
    }

    /// What the house got of the tolls of its territory in the last whole year; a king's go to the
    /// treasury.
    fn toll_part(&self) -> i64 {
        let nobles = self.world.get::<NobleState>();
        let is_noble = self.nodes.level_of(self.house) != WorldLevel::Nation;
        let land = toll::territory_of(self.nodes, nobles, self.house);
        let Some(region) = land.filter(|_| is_noble) else {
            return 0;
        };
        let (rule, clock) = (self.world.get::<LocalRule>(), self.world.get::<SimClock>());
        // The first week of a year still belongs to the one before (`close_week`).
        let year = if clock.turn > 0 && clock.is_new_year() {
            &rule.toll_year
        } else {
            &rule.toll_last
        };
        let share = self.config.dispositions.toll_share_permille;
        permille(year[region as usize], share)
    }

    /// What paving these tiles saves of the charge of a route, and that charge. Both before they are
    /// rounded to whole silver, so that a small saving counts as what it is.
    fn saved(&self, route: i32, tiles: &[u32]) -> Option<(i64, i64)> {
        let way = self.s.get::<RouteTable>().entry(route as usize)?;
        let land = LandSource::of(self.s).ok()?;
        let costs = self.s.get::<TileCosts>();
        let now = costs.way(&way.tiles)?.doubled_charge();
        let then = land.paved_way(costs, &way.tiles, tiles)?.doubled_charge();
        Some((now - then, now))
    }
}

/// The kind of the work it has under way.
fn begun(world: &WorldState, house: i32) -> Option<WorkKind> {
    let mut works = world.try_get::<TileWorks>()?.iter();
    let own = works.find(|work| !work.finished && work.holder == WorkHolder::House(house));
    own.map(|work| work.kind)
}

/// G14: an improver lends its state nothing while it has something to build.
pub(crate) fn builds_first(world: &WorldState, s: &Services, house: i32) -> bool {
    world.get::<Dispositions>().ruler(house) == Ruling::Improver
        && (begun(world, house).is_some() || choose(world, s, house).is_some())
}

/// Those of the houses that save for something that shows: they help their state first (BC3).
pub(crate) fn savers_for_show(
    world: &WorldState,
    s: &Services,
    houses: impl Iterator<Item = i32>,
) -> BTreeSet<i32> {
    let mut houses = houses.peekable();
    if houses.peek().is_none() {
        return BTreeSet::new();
    }
    let rivals = rivals(world, s);
    let shows = |&house: &i32| Goal::of(world, s, (house, rivals.get(&house).copied())).shows();
    houses.filter(shows).collect()
}

/// By house, what each begins next, as its yearly step picks it; none for one that builds now.
pub(crate) fn next_works(world: &WorldState, s: &Services) -> BTreeMap<i32, Choice> {
    let rivals = rivals(world, s);
    let next = |house| {
        let goal = Goal::of(world, s, (house, rivals.get(&house).copied()));
        Some((house, goal.next?))
    };
    let houses = world.get::<NobleState>().houses(s.get());
    houses.filter_map(next).collect()
}

/// What a house saves for.
struct Goal {
    begun: Option<WorkKind>,
    /// What it begins next, when it has nothing under way.
    next: Option<Choice>,
}

impl Goal {
    fn of(world: &WorldState, s: &Services, (house, rival): (i32, Option<i32>)) -> Self {
        let begun = begun(world, house);
        let next = begun
            .is_none()
            .then(|| choose_beside(world, s, (house, rival)));
        Self {
            begun,
            next: next.flatten(),
        }
    }

    fn shows(&self) -> bool {
        let next = self.next.as_ref().map(|next| next.work.kind());
        self.begun.or(next).is_some_and(WorkKind::is_for_show)
    }
}

/// The part of what it has above its keep that a house sets aside in a year: for what shows the
/// more, the closer its rival (BC3).
pub fn saving_share(base_permille: i64, pace: i32, shows: bool) -> i64 {
    if shows {
        (base_permille * i64::from(pace) / 1000).min(1000)
    } else {
        base_permille
    }
}

/// Once a year, after toll and relief. A house has one work at a time: it saves for the next one,
/// or for what the open one still takes, and begins when it has the price. Without a work the sum is
/// free again. For what shows it saves from what its state leaves, and a king not at all while his
/// treasury is short (BC3).
pub(super) fn year(ctx: &mut SimContext, house: i32, rival: Option<i32>) {
    let db = Arc::clone(&ctx.services.database);
    let (world, s, rules) = (&ctx.world, &ctx.services, &db.config.dispositions);
    let goal = Goal::of(world, s, (house, rival));
    let shows = goal.shows();
    let above = above_keep(world, &db.config, house);
    if shows && waits_for_treasury(world, s, house) {
        let aside = &mut ctx.world.get_mut::<LocalRule>().set_aside[house as usize];
        *aside = (*aside).min(above);
        return;
    }
    let price = goal.next.as_ref().map(|next| next.price);
    let most = price.unwrap_or_else(|| {
        let farm = FarmLand::of(world, s, house);
        promised(world, WorkHolder::House(house)) + farm.map_or(0, |farm| farm.still_takes())
    });
    let for_state = if shows {
        left_to_state(world, s, house)
    } else {
        0
    };
    let spare = above - for_state;
    let base = rules.work_permille[world.get::<Dispositions>().ruler(house) as usize];
    let pace = world.get::<Splendour>().row(Host::House(house)).pace;
    let share = saving_share(base, pace, shows);
    let had = world.get::<LocalRule>().set_aside[house as usize].min(spare);
    let aside = (had + permille(spare, share)).min(spare).min(most);
    ctx.world.get_mut::<LocalRule>().set_aside[house as usize] = aside;
    if let Some(next) = goal.next.filter(|next| aside >= next.price) {
        begin(ctx, house, next.work);
    }
}

fn begin(ctx: &mut SimContext, house: i32, work: LocalWork) {
    let db = Arc::clone(&ctx.services.database);
    let Some(ground) = TileGround::of(&ctx.services) else {
        return;
    };
    let holder = WorkHolder::House(house);
    let turn = ctx.world.get::<SimClock>().turn;
    let due = turn + db.config.state_project_weeks;
    let work = match work {
        LocalWork::Road { route, tiles } => {
            let routes = ctx.services.get::<RouteTable>();
            let ends = (routes.from[route as usize], routes.to[route as usize]);
            ground.work(WorkKind::Paving, tiles, holder, ends, due)
        }
        LocalWork::Farm { tile, def } => {
            ctx.world.get_mut::<LocalRule>().farm[house as usize] = def;
            let place = ctx.services.get::<SettlementLand>().of(tile as usize);
            ground.work(WorkKind::Farmland, vec![tile], holder, (place, place), due)
        }
        LocalWork::Building { kind, tile } => {
            let seat = ctx.world.get::<NobleState>().seat_of(ground.nodes, house);
            let seat = seat.expect("the seat of a house that builds");
            let due = turn + db.buildings.get(kind.key()).weeks;
            ground.work(kind, vec![tile], holder, (seat, seat), due)
        }
    };
    open_site(&mut ctx.world, &ctx.services, work);
}
