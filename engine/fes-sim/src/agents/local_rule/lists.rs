//! What a ruler builds next, by his type (building race design BC1 and BC2; plan K-t and K-u). The
//! states weigh their walls and checkpoints in the same way.
use super::works::{Builder, LocalWork, Payback};
use super::{toll, LocalRule};
use crate::agents::buildings::show;
use crate::agents::buildings::wall::kept_permille;
use crate::agents::buildings::{
    best_post, level_price, may_stand, strength, upkeep_week, BuildingState,
};
use crate::agents::discontent::{collected, Discontent};
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::investing::permille;
use crate::agents::splendour::{ladder, Host, Splendour};
use crate::agents::NobleState;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::Services;
use crate::world::{RouteTable, TileWorks, Work, WorkHolder, WorkKind, WorldState};
use crate::SimClock;
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use fes_data::SimulationConfig;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Why a house picks a work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Why {
    /// The thousandths of its food that its place got last year.
    Hunger(i64),
    /// The figure of its place.
    Discontent(i32),
    /// The years that bring the price back.
    Payback(i64),
    /// The house that built one last.
    Copies(i32),
    /// What it lacks to stand above its rival; 0 for the first.
    Rival(i64),
    /// Its place needs nothing more than a better road.
    Road,
}

/// The work a house picks, and its price.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub work: LocalWork,
    pub price: i64,
    pub why: Why,
}

impl Choice {
    fn new((work, price): (LocalWork, i64), why: Why) -> Self {
        Self { work, price, why }
    }
}

/// A work that could begin now, and what it brings its builder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub place: i32,
    pub work: LocalWork,
    pub payback: Payback,
}

impl Candidate {
    /// A wall at a city from which its builder got `tax` last year.
    pub(crate) fn wall(world: &WorldState, s: &Services, place: i32, tax: i64) -> Option<Self> {
        let config = &s.database.config;
        let tile = may_stand(world, s, place, WorkKind::Wall)?;
        let books = world.try_get::<Discontent>();
        let books = books.filter(|books| books.free[place as usize]);
        let figure = books.map_or(0, |books| books.figure[place as usize]);
        let strength = strength(world.get(), place, WorkKind::Wall);
        let gain = wall_gain(tax, figure, strength, config);
        Some(Self::building(
            &s.database,
            (place, WorkKind::Wall, tile),
            gain,
        ))
    }

    /// The best checkpoint of a territory, for a builder who gets `share` permille of its toll.
    pub(crate) fn checkpoint(
        world: &WorldState,
        s: &Services,
        place: i32,
        share: i64,
    ) -> Option<Self> {
        let (tile, tolls) = best_post(world, s, place)?;
        let at = (place, WorkKind::Checkpoint, tile);
        Some(Self::building(&s.database, at, permille(tolls, share)))
    }

    fn building(db: &GameDatabase, (place, kind, tile): (i32, WorkKind, u32), gain: i64) -> Self {
        let price = db.buildings.get(kind.key()).price;
        let week = upkeep_week(price, db.config.buildings.building_upkeep_permille);
        Self {
            place,
            work: LocalWork::Building { kind, tile },
            payback: Payback::of_building(price, week * i64::from(WEEKS_PER_YEAR), gain),
        }
    }
}

/// The one that brings its price back first, if any does in time; of those that take as many years
/// the cheaper, then the lower kind, then the lower tile.
pub fn soonest(
    candidates: impl IntoIterator<Item = Candidate>,
    config: &SimulationConfig,
) -> Option<Candidate> {
    let in_time = candidates
        .into_iter()
        .filter_map(|candidate| Some((candidate.payback.years(config)?, candidate)));
    let first = in_time.min_by_key(|(years, Candidate { work, payback, .. })| {
        (*years, payback.price(), work.kind(), work.tile())
    });
    first.map(|(_, candidate)| candidate)
}

/// What one more level of wall would have added to the `tax_last` that its builder got from the
/// place last year (BK3), its burden counted; 0 where it takes more than it keeps.
pub fn wall_gain(tax_last: i64, figure: i32, strength: i64, config: &SimulationConfig) -> i64 {
    let (rules, regional) = (&config.buildings, &config.regional);
    let part = |figure: i64, strength: i64| {
        let kept = kept_permille(strength, rules);
        let cut = regional.discontent_cut_permille;
        i128::from(collected(1_000_000_000, figure as i32, cut, kept))
    };
    let burden = permille(rules.wall_burden, regional.discontent_burden_permille);
    let figure = i64::from(figure);
    let now = part(figure, strength);
    if now == 0 {
        return 0;
    }
    let then = part((figure + burden).min(1000), strength + 1000);
    let gain = i128::from(tax_last) * then / now - i128::from(tax_last);
    gain.max(0) as i64
}

/// The work that one of these holders finished last, after week `since`; of two in one week that of
/// the lower place.
pub fn finished_last(
    works: &TileWorks,
    by: impl Fn(WorkHolder) -> bool,
    since: i32,
) -> Option<&Work> {
    let done = works.iter().filter(|work| work.finished && by(work.holder));
    done.filter(|work| work.finished_by > since)
        .max_by_key(|work| (work.finished_by, Reverse(work.from)))
}

/// Whether it is the turn of a building that shows: after each work that pays (K-t).
pub fn next_is_show(works: &TileWorks, house: i32) -> bool {
    let own = |holder| holder == WorkHolder::House(house);
    let last = finished_last(works, own, i32::MIN);
    last.is_some_and(|work| !work.kind.is_for_show())
}

/// Which of the two to build, by the splendour a level of each would add, `None` where it may not
/// stand: the villa, the cheaper one, if it lifts the house above its rival, who is `missing`
/// ahead; else the castle (BC2).
pub fn villa_or_castle(missing: i64, villa: Option<i64>, castle: Option<i64>) -> Option<WorkKind> {
    let is_enough = villa.is_some_and(|adds| adds >= missing);
    let castle = castle.filter(|_| !is_enough).map(|_| WorkKind::Castle);
    castle.or(villa.map(|_| WorkKind::Villa))
}

/// The week after which a work was finished within the year.
pub(crate) fn year_ago(world: &WorldState) -> i32 {
    world.get::<SimClock>().turn - WEEKS_PER_YEAR
}

/// By house: the house it looks at (SR1).
pub(super) fn rivals(world: &WorldState, s: &Services) -> BTreeMap<i32, i32> {
    let looks = ladder::looks(world, s).into_iter();
    let of_houses = looks.filter_map(|look| match look {
        (Host::House(house), Some(Host::House(rival))) => Some((house, rival)),
        _ => None,
    });
    of_houses.collect()
}

impl Builder<'_> {
    /// By BC1.
    pub(super) fn next(&self) -> Option<Choice> {
        match self.world.get::<Dispositions>().ruler(self.house) {
            Ruling::Improver => self.needed(),
            Ruling::Extractor => self.in_turns(),
            Ruling::Matcher => self.copied(),
        }
    }

    /// What pays, then what shows; without a candidate the other. A king only shows, as his state
    /// builds what pays.
    fn in_turns(&self) -> Option<Choice> {
        if self.is_royal() {
            return self.showing();
        }
        if next_is_show(self.world.get(), self.house) {
            self.showing().or_else(|| self.paying())
        } else {
            self.paying().or_else(|| self.showing())
        }
    }

    fn showing(&self) -> Option<Choice> {
        let [villa, castle] = [WorkKind::Villa, WorkKind::Castle].map(|kind| self.building(kind));
        let (house, rival) = (Host::House(self.house), self.rival.map(Host::House));
        let missing = self.world.get::<Splendour>().missing(house, rival);
        let adds = |next: &Option<(LocalWork, i64)>| {
            let (work, price) = next.as_ref()?;
            Some(show::of_new(self.s, work.kind(), *price))
        };
        let next = match villa_or_castle(missing, adds(&villa), adds(&castle))? {
            WorkKind::Villa => villa,
            _ => castle,
        };
        Some(Choice::new(next?, Why::Rival(missing)))
    }

    /// The first that applies: food, calm, roads.
    fn needed(&self) -> Option<Choice> {
        let farm = || Some(Choice::new(self.farm()?, self.hunger()?));
        let temple = || {
            let unrest = self.unrest()?;
            Some(Choice::new(self.building(WorkKind::Temple)?, unrest))
        };
        let road = || Some(Choice::new(self.road()?, Why::Road));
        farm().or_else(temple).or_else(road)
    }

    fn hunger(&self) -> Option<Why> {
        let supply = self.world.get::<LocalRule>().supply_last[self.place as usize];
        let is_short = supply < self.config.dispositions.relief_need_permille;
        is_short.then_some(Why::Hunger(supply))
    }

    fn unrest(&self) -> Option<Why> {
        let books = self.world.try_get::<Discontent>();
        let figure = books.map_or(0, |books| books.figure[self.place as usize]);
        let is_restless = i64::from(figure) > self.config.regional.discontent_answer_permille;
        is_restless.then_some(Why::Discontent(figure))
    }

    fn paying(&self) -> Option<Choice> {
        let works = [self.road(), self.farm()].into_iter().flatten();
        let works = works.filter_map(|(work, price)| {
            Some(Candidate {
                place: self.place,
                payback: self.payback(&work, price)?,
                work,
            })
        });
        let candidates = works.chain(self.wall()).chain(self.checkpoint());
        let first = soonest(candidates, self.config)?;
        let years = first.payback.years(self.config)?;
        let work = (first.work, first.payback.price());
        Some(Choice::new(work, Why::Payback(years)))
    }

    /// The state walls and watches the king's own land (BC5).
    fn is_royal(&self) -> bool {
        self.nodes.level_of(self.house) == WorldLevel::Nation
    }

    fn wall(&self) -> Option<Candidate> {
        let tax = &self.world.get::<BuildingState>().house_tax_last;
        let tax = tax[self.place as usize];
        let wall = || Candidate::wall(self.world, self.s, self.place, tax);
        (!self.is_royal()).then(wall)?
    }

    fn checkpoint(&self) -> Option<Candidate> {
        let nobles = self.world.get::<NobleState>();
        let land = toll::territory_of(self.nodes, nobles, self.house);
        land.filter(|_| !self.is_royal())?;
        let share = self.config.dispositions.toll_share_permille;
        Candidate::checkpoint(self.world, self.s, self.place, share)
    }

    /// A building of the kind, whatever it brings; a checkpoint only where it takes a toll.
    fn building(&self, kind: WorkKind) -> Option<(LocalWork, i64)> {
        let tile = match kind {
            WorkKind::Wall if self.is_royal() => None,
            WorkKind::Checkpoint => self.checkpoint().map(|post| post.work.tile()),
            _ => may_stand(self.world, self.s, self.place, kind),
        }?;
        let price = level_price(self.s, kind, WorkHolder::House(self.house));
        Some((LocalWork::Building { kind, tile }, price))
    }

    fn of_kind(&self, kind: WorkKind) -> Option<(LocalWork, i64)> {
        match kind {
            WorkKind::Farmland => self.farm(),
            WorkKind::Paving => self.road(),
            kind if kind.is_building() => self.building(kind),
            _ => None,
        }
    }

    fn copied(&self) -> Option<Choice> {
        let model = self.followed()?;
        let WorkHolder::House(house) = model.holder else {
            return None;
        };
        Some(Choice::new(self.of_kind(model.kind)?, Why::Copies(house)))
    }

    /// What its rival or another house at the end of one of its roads finished last, within a year.
    fn followed(&self) -> Option<&Work> {
        let (routes, nobles) = (self.s.get::<RouteTable>(), self.world.get::<NobleState>());
        let ways = routes.out_of(self.place as usize).iter();
        let ways = ways.map(|&route| route as usize);
        let ways = ways.filter(|&route| !routes.is_trail(route));
        let near = ways.map(|route| nobles.house_at(self.nodes, routes.to[route]));
        let others = near.chain(self.rival).filter(|&house| house != self.house);
        let seen: BTreeSet<i32> = others.collect();
        let by = |holder| matches!(holder, WorkHolder::House(house) if seen.contains(&house));
        finished_last(self.world.get(), by, year_ago(self.world))
    }
}
