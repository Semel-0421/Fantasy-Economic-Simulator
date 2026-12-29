//! What a house builds from its own purse (dispositions design G4 to G7 and G14, plan P-g and P-h;
//! its coins: building race plan K-h).
use super::farm::FarmLand;
use super::{above_keep, toll, LocalRule};
use crate::agents::development::DevelopmentState;
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::investing::permille;
use crate::agents::places::project_kind;
use crate::agents::sites::{can_supply, open_site, promised};
use crate::agents::NobleState;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::{Services, SimContext};
use crate::world::{
    LandSource, NodeTable, RouteTable, SettlementLand, TileCosts, TileGround, TileRoads, TileWorks,
    WorkHolder, WorkKind, WorldState,
};
use crate::SimClock;
use fes_core::WorldLevel;
use fes_data::{RoadGrade, SimulationConfig};
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalWork {
    /// Paving of these tiles of a road that starts at the place of the house.
    Road { route: i32, tiles: Vec<u32> },
    /// A facility type on a tile of its land.
    Farm { tile: u32, def: i32 },
}

/// What the house builds next by its type, and the price. Nothing in a set whose tiles hold no
/// roads.
pub fn choose(world: &WorldState, s: &Services, house: i32) -> Option<(LocalWork, i64)> {
    Builder::of(world, s, house)?.next()
}

/// P-h: what a work costs and what it brings its house in a year, `gain / per` coins.
#[derive(Clone, Copy, Debug)]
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

    /// Whether the years of `payback_years` bring the price back.
    pub fn is_in_time(&self, config: &SimulationConfig) -> bool {
        let years = i128::from(config.dispositions.payback_years);
        self.gain > 0 && self.price * self.per <= years * self.gain
    }

    /// Both bring something.
    fn is_sooner_than(&self, other: &Self) -> bool {
        let years = |own: &Self, other: &Self| {
            let cost = own.price.saturating_mul(own.per);
            cost.saturating_mul(other.gain)
        };
        years(self, other) < years(other, self)
    }
}

/// A house in its land.
struct Builder<'a> {
    world: &'a WorldState,
    s: &'a Services,
    nodes: &'a NodeTable,
    config: &'a SimulationConfig,
    house: i32,
    place: i32,
}

impl<'a> Builder<'a> {
    fn of(world: &'a WorldState, s: &'a Services, house: i32) -> Option<Self> {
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
        })
    }

    fn next(&self) -> Option<(LocalWork, i64)> {
        match self.world.get::<Dispositions>().ruler(self.house) {
            Ruling::Improver if self.lacks_food() => self.farm().or_else(|| self.road()),
            Ruling::Improver => self.road(),
            Ruling::Extractor => self.soonest(),
            Ruling::Matcher => match self.followed()? {
                WorkKind::Farmland => self.farm(),
                WorkKind::Paving => self.road(),
                _ => None,
            },
        }
    }

    fn lacks_food(&self) -> bool {
        let supply = self.world.get::<LocalRule>().supply_last[self.place as usize];
        supply < self.config.dispositions.relief_need_permille
    }

    fn farm(&self) -> Option<(LocalWork, i64)> {
        FarmLand::of(self.world, self.s, self.house)?.next()
    }

    /// Of a road and a farm that pay for themselves in time the one that does so sooner; the road
    /// where both take as long.
    fn soonest(&self) -> Option<(LocalWork, i64)> {
        let paying = |choice: Option<(LocalWork, i64)>| {
            let choice = choice?;
            let payback = self.payback(&choice)?;
            payback.is_in_time(self.config).then_some((payback, choice))
        };
        let both = [paying(self.road()), paying(self.farm())];
        let sooner = both.into_iter().flatten().reduce(|road, farm| {
            if farm.0.is_sooner_than(&road.0) {
                farm
            } else {
                road
            }
        });
        sooner.map(|(_, choice)| choice)
    }

    fn payback(&self, (work, price): &(LocalWork, i64)) -> Option<Payback> {
        match work {
            LocalWork::Road { route, tiles } => {
                let saved = self.saved(*route, tiles)?;
                Some(Payback::of_road(
                    *price,
                    self.toll_part(),
                    saved,
                    self.config,
                ))
            }
            LocalWork::Farm { def, .. } => {
                let profit = FarmLand::of(self.world, self.s, self.house)?.profit(*def)?;
                Some(Payback::of_farm(*price, profit, self.config))
            }
        }
    }

    /// P-g: the first road from its place to a town that has an unpaved tile in its land, and the
    /// first of these tiles.
    fn road(&self) -> Option<(LocalWork, i64)> {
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
        let region = self.nodes.ancestor_at(self.place, WorldLevel::Region);
        let nobles = self.world.get::<NobleState>();
        let is_noble = self.nodes.level_of(self.house) != WorldLevel::Nation;
        let holds = is_noble
            && region >= 0
            && toll::holder_of(self.nodes, nobles, region) == Some(self.house);
        if !holds {
            return 0;
        }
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

    /// What a house at the other end of one of its roads finished last, within a year; of two in
    /// one week the lower node's.
    fn followed(&self) -> Option<WorkKind> {
        let routes = self.s.get::<RouteTable>();
        let ways = routes.out_of(self.place as usize).iter();
        let ways = ways.map(|&route| route as usize);
        let ways = ways.filter(|&route| !routes.is_trail(route));
        let ends: BTreeSet<i32> = ways.map(|route| routes.to[route]).collect();
        let year_ago = self.world.get::<SimClock>().turn - WEEKS_PER_YEAR;
        let works = self.world.get::<TileWorks>().iter().filter(|work| {
            matches!(work.holder, WorkHolder::House(_))
                && work.finished
                && work.finished_by > year_ago
                && ends.contains(&work.from)
        });
        let last = works.max_by_key(|work| (work.finished_by, Reverse(work.from)));
        last.map(|work| work.kind)
    }
}

fn is_building(world: &WorldState, house: i32) -> bool {
    let own = |works: &TileWorks| works.find_begun(|work| work.holder == WorkHolder::House(house));
    world.try_get::<TileWorks>().and_then(own).is_some()
}

/// G14: an improver lends its state nothing while it has something to build.
pub(crate) fn builds_first(world: &WorldState, s: &Services, house: i32) -> bool {
    world.get::<Dispositions>().ruler(house) == Ruling::Improver
        && (is_building(world, house) || choose(world, s, house).is_some())
}

/// Once a year, after toll and relief. A house has one work at a time: it saves for the next one,
/// or for what the open one still takes, and begins when it has the price. Without a work the sum is
/// free again.
pub(crate) fn year(ctx: &mut SimContext, house: i32) {
    let db = Arc::clone(&ctx.services.database);
    let (world, rules) = (&ctx.world, &db.config.dispositions);
    let next = if is_building(world, house) {
        None
    } else {
        choose(world, &ctx.services, house)
    };
    let price = next.as_ref().map(|(_, price)| *price);
    let most = price.unwrap_or_else(|| {
        let farm = FarmLand::of(world, &ctx.services, house);
        promised(world, WorkHolder::House(house)) + farm.map_or(0, |farm| farm.still_takes())
    });
    let spare = above_keep(world, &db.config, house);
    let share = rules.work_permille[world.get::<Dispositions>().ruler(house) as usize];
    let had = world.get::<LocalRule>().set_aside[house as usize].min(spare);
    let aside = (had + permille(spare, share)).min(spare).min(most);
    ctx.world.get_mut::<LocalRule>().set_aside[house as usize] = aside;
    if let Some((work, _)) = next.filter(|(_, price)| aside >= *price) {
        begin(ctx, house, work);
    }
}

fn begin(ctx: &mut SimContext, house: i32, work: LocalWork) {
    let db = Arc::clone(&ctx.services.database);
    let Some(ground) = TileGround::of(&ctx.services) else {
        return;
    };
    let holder = WorkHolder::House(house);
    let due = ctx.world.get::<SimClock>().turn + db.config.state_project_weeks;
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
    };
    open_site(&mut ctx.world, &db, work);
}
