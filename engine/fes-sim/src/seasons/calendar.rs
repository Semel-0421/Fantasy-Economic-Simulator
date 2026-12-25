//! When each place harvests: a pure function of the seed, the map and the turn, so nothing is
//! saved.
use crate::clock::WEEKS_PER_YEAR;
use crate::world::NodeTable;
use fes_core::det::det_hash;
use fes_core::{DetRandom, Hemisphere, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::SimulationConfig;

/// Seasons shorter than this move by half the place's offset (C3).
const SHORT_SEASON: i32 = 8;

/// One season of one good at one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Harvest {
    /// Harvest year; negative when it began before turn 0.
    pub index: i32,
    pub start_turn: i32,
    pub length: i32,
    /// Weeks this year's start moved from the place's usual one.
    pub shift: i32,
    pub yield_permille: i32,
}

/// The usual season of a good at a node, before the yearly shift.
#[derive(Clone, Copy, Debug)]
pub(super) struct Season {
    /// `harvest.csv` start week of the climate.
    pub(super) start_week: i32,
    /// Start turn in harvest year 0.
    pub(super) base: i32,
    pub(super) length: i32,
}

/// The harvest calendar of every node, built once per world.
#[derive(Clone, Debug)]
pub struct Calendar {
    /// `None` in tests: no shift and a normal yield every year.
    seed: Option<u64>,
    lead: i32,
    /// Seasonal base goods, ascending.
    goods: Vec<i32>,
    place: Vec<i32>,
    continent: Vec<i32>,
    /// By node, then seasonal good.
    seasons: Vec<Season>,
}

impl Calendar {
    pub fn new(seed: u64, nodes: &NodeTable, db: &GameDatabase, config: &SimulationConfig) -> Self {
        let mut goods: Vec<i32> = db.harvests.iter().map(|h| h.base_good).collect();
        goods.sort_unstable();
        goods.dedup();
        let mut seasons = Vec::with_capacity(nodes.count() * goods.len());
        for &place in &nodes.calendar_place {
            for &good in &goods {
                seasons.push(usual_season(seed, nodes, db, place, good));
            }
        }
        Self {
            seed: Some(seed),
            lead: config.seasons_harvest_year_lead_weeks,
            goods,
            place: nodes.calendar_place.clone(),
            continent: nodes.continent.clone(),
            seasons,
        }
    }

    /// One place with the given seasons, without draws unless there is a seed.
    #[cfg(test)]
    pub(super) fn for_test(
        seed: Option<u64>,
        lead: i32,
        goods: &[i32],
        seasons: &[Season],
    ) -> Self {
        Self {
            seed,
            lead,
            goods: goods.to_vec(),
            place: vec![0],
            continent: vec![0],
            seasons: seasons.to_vec(),
        }
    }

    /// The harvest whose year holds `turn`; `None` when the good has no season.
    pub fn harvest(&self, node: i32, base_good: i32, turn: i32) -> Option<Harvest> {
        let first = self.year_start(node, base_good, 0)?;
        self.harvest_at(node, base_good, (turn - first).div_euclid(WEEKS_PER_YEAR))
    }

    /// The harvest of a given year, which may be negative.
    pub fn harvest_at(&self, node: i32, base_good: i32, index: i32) -> Option<Harvest> {
        let season = self.season(node, base_good)?;
        let shift = self.shift(node, base_good, index);
        Some(Harvest {
            index,
            start_turn: season.base + WEEKS_PER_YEAR * index + shift,
            length: season.length,
            shift,
            yield_permille: self.yield_permille(node, base_good, index),
        })
    }

    /// The turn on which harvest year `index` begins.
    pub fn year_start(&self, node: i32, base_good: i32, index: i32) -> Option<i32> {
        let season = self.season(node, base_good)?;
        Some(season.base - self.lead + WEEKS_PER_YEAR * index)
    }

    /// 0-based week of the season running on `turn`, `None` outside it.
    pub fn week_in_season(&self, node: i32, base_good: i32, turn: i32) -> Option<i32> {
        let harvest = self.harvest(node, base_good, turn)?;
        let week = turn - harvest.start_turn;
        (0..harvest.length).contains(&week).then_some(week)
    }

    /// Weeks from `turn` to the first season start after it; never 0.
    pub fn weeks_to_next_start(&self, node: i32, base_good: i32, turn: i32) -> Option<i32> {
        let mut next = self.harvest(node, base_good, turn)?;
        if next.start_turn <= turn {
            next = self.harvest_at(node, base_good, next.index + 1)?;
        }
        Some(next.start_turn - turn)
    }

    /// The last turn at or before `turn` on which a season started.
    pub fn last_start(&self, node: i32, base_good: i32, turn: i32) -> Option<i32> {
        let mut last = self.harvest(node, base_good, turn)?;
        if last.start_turn > turn {
            last = self.harvest_at(node, base_good, last.index - 1)?;
        }
        Some(last.start_turn)
    }

    /// Seasonal base goods, ascending.
    pub fn goods(&self) -> &[i32] {
        &self.goods
    }

    /// Week of the year in which the good's season usually starts at the node.
    pub fn usual_start_week(&self, node: i32, base_good: i32) -> Option<i32> {
        let season = self.season(node, base_good)?;
        Some(season.base.rem_euclid(WEEKS_PER_YEAR))
    }

    /// The seasonal good that is harvested first in the node's climate (S7).
    pub fn earliest_good(&self, node: i32) -> Option<i32> {
        let start = |good: &i32| self.season(node, *good).map(|s| s.start_week);
        self.goods.iter().copied().min_by_key(start)
    }

    fn season(&self, node: i32, base_good: i32) -> Option<Season> {
        let slot = self.goods.binary_search(&base_good).ok()?;
        Some(self.seasons[node as usize * self.goods.len() + slot])
    }

    fn shift(&self, node: i32, base_good: i32, index: i32) -> i32 {
        self.draws(node, base_good, index, "seasons.shift")
            .map_or(0, |rngs| {
                rngs.map(|mut rng| rng.next_int(3) - 1).iter().sum()
            })
    }

    fn yield_permille(&self, node: i32, base_good: i32, index: i32) -> i32 {
        let factor = |mut rng: DetRandom| 900 + (rng.next_int(201) + rng.next_int(201)) / 2;
        self.draws(node, base_good, index, "seasons.yield")
            .map_or(1000, |[whole, local]| factor(whole) * factor(local) / 1000)
    }

    /// The continent's generator and the place's, on streams of their own.
    fn draws(&self, node: i32, base_good: i32, index: i32, stream: &str) -> Option<[DetRandom; 2]> {
        let seed = self.seed?;
        let node = node as usize;
        let rng = |stream: &str, of: i32| {
            DetRandom::for_key(seed, index, det_hash::of(stream), of, base_good as u32)
        };
        Some([
            rng(stream, self.continent[node]),
            rng(&format!("{stream}.place"), self.place[node]),
        ])
    }
}

fn usual_season(
    seed: u64,
    nodes: &NodeTable,
    db: &GameDatabase,
    place: i32,
    base_good: i32,
) -> Season {
    let climate = nodes.climate[place as usize];
    let row = db
        .harvest(base_good, climate)
        .expect("a seasonal good has a row for every climate");
    let south = match nodes.hemisphere[place as usize] {
        Hemisphere::North => 0,
        Hemisphere::South => WEEKS_PER_YEAR / 2,
    };
    let offset = place_offset(seed, nodes, place, row.length_weeks);
    Season {
        start_week: row.start_week,
        base: row.start_week + south + offset,
        length: row.length_weeks,
    }
}

/// Weeks a place's seasons lie from its climate's: its nation's draw plus its region's (C3).
pub fn place_offset(seed: u64, nodes: &NodeTable, place: i32, length: i32) -> i32 {
    let draw = |level, reach: i32| {
        let node = nodes.ancestor_at(place, level);
        if node < 0 {
            return 0;
        }
        let hash = det_hash::hash(seed, 0, det_hash::of("seasons.place"), node, 0);
        (hash % (2 * reach + 1) as u64) as i32 - reach
    };
    let sum = draw(WorldLevel::Nation, 1) + draw(WorldLevel::Region, 2);
    if length < SHORT_SEASON {
        sum / 2
    } else {
        sum
    }
}

/// How much of `target` is out after `weeks_done` weeks of a season: the weekly share rises to the
/// middle and falls again (C5).
pub fn released(target: i64, length: i32, weeks_done: i32) -> i64 {
    if weeks_done >= length {
        return target;
    }
    let share = |weeks: i32| -> i64 {
        (0..weeks)
            .map(|week| i64::from((week + 1).min(length - week)))
            .sum()
    };
    target * share(weeks_done) / share(length)
}
