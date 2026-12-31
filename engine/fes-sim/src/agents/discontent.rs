//! `agents.discontent`: how discontent the people of each place are, by quarter (regional guilds
//! design 8.5). It reads what they lack, what presses on them and who has work; never a treasury
//! nor what was collected.
use super::buildings::{strength, temple, wall};
use super::columns::{read_col, write_col};
use super::intermediation::state::{Reader, Wire, Writer};
use super::investing::permille;
use super::local_rule::LocalRule;
use super::migration::MigrationState;
use super::migration_system::count_jobs;
use super::policy::PolicyState;
use super::price_swing;
use crate::context::{Services, SimContext};
use crate::economy::HouseholdState;
use crate::world::{Component, NodeBanks, NodeTable, TileWorks, WorkKind, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{Fx, WorldLevel};
use fes_data::config::RegionalRules;
use fes_data::SimulationConfig;
use std::collections::{BTreeMap, BTreeSet};

/// The most a cause or a figure can be.
const MOST: i64 = 1000;

/// What people are discontent about, each from 0 to 1,000.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Causes {
    /// What they lack of their necessities in this quarter.
    pub want: i64,
    /// The steps of the tolls above the customary ones; in a city its walls and the checkpoints
    /// of its territory.
    pub burden: i64,
    /// How many have no work; for a village with bound people, how much better the best town pays.
    pub work: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Discontent {
    /// By place, 0 to 1,000, as the last quarter left it.
    pub figure: Vec<i32>,
    /// By place: the year's necessities met and wanted when the quarter began.
    pub met_seen: Vec<i64>,
    pub wanted_seen: Vec<i64>,
    /// By place: whether all people were free when the last quarter closed. Only there does the
    /// figure cut a tax.
    pub free: Vec<bool>,
    /// By place, 0 to 1,000: how much better than the village the best town paid when the year
    /// began, as a part of its pay.
    pub pull: Vec<i32>,
    /// By nation and base good: the mean weekly change of its prices of late (raw `Fx`).
    pub swing: Vec<i64>,
}

impl Discontent {
    pub fn new(state: &MigrationState, swing: Vec<i64>) -> Self {
        let places = state.free_share.len();
        Self {
            figure: vec![0; places],
            met_seen: vec![0; places],
            wanted_seen: vec![0; places],
            free: state.all_free().collect(),
            pull: vec![0; places],
            swing,
        }
    }

    fn is_sound(&self) -> bool {
        let seen = self.met_seen.iter().chain(&self.wanted_seen);
        let mut seen = seen.chain(&self.swing);
        let mut figures = self.figure.iter().chain(&self.pull);
        seen.all(|&sum| sum >= 0) && figures.all(|&figure| (0..=MOST as i32).contains(&figure))
    }
}

/// Where the causes push the figure, less what the house of the place forgoes.
pub fn target(causes: Causes, relief_steps: i64, rules: &RegionalRules) -> i32 {
    let weighed = causes.want * rules.discontent_want_permille
        + causes.burden * rules.discontent_burden_permille
        + causes.work * rules.discontent_work_permille;
    let relief = relief_steps * rules.discontent_relief_step;
    (weighed / 1000 - relief).clamp(0, MOST) as i32
}

/// The figure a quarter later: a quarter of the way, at least 1 while they differ.
pub fn moved(figure: i32, target: i32) -> i32 {
    let way = target - figure;
    figure + if way / 4 == 0 { way.signum() } else { way / 4 }
}

/// How fast bound people become free at that figure, in thousandths of the customary pace.
pub fn pace(figure: i32, rules: &RegionalRules) -> i64 {
    let least = rules.migration_pace_least_permille;
    let range = rules.migration_pace_most_permille - least;
    least + range * i64::from(figure) / MOST
}

/// `share`, by which bound people become free in a year, at the pace of the village.
pub(crate) fn at_pace(world: &WorldState, rules: &RegionalRules, village: i32, share: Fx) -> Fx {
    let books = world.try_get::<Discontent>();
    let pace = books.map_or(MOST, |books| pace(books.figure[village as usize], rules));
    Fx::from_raw(permille(share.raw(), pace))
}

/// The part of a tax that is collected, in billionths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TaxPart(i32);

impl TaxPart {
    const WHOLE: Self = Self(1_000_000_000);

    /// Walls keep `kept_permille` of what the figure would cut off.
    fn of_figure(figure: i32, cut_permille: i64, kept_permille: i64) -> Self {
        let lost = i64::from(figure) * cut_permille * (1000 - kept_permille);
        Self((i64::from(Self::WHOLE.0) - lost) as i32)
    }

    /// Of a part written in millionths.
    pub(crate) fn in_billionths(self) -> Self {
        Self(self.0.saturating_mul(1000))
    }

    /// The part at a place: all of it in a village whose people were not all free when the quarter
    /// began.
    pub(crate) fn at(world: &WorldState, config: &SimulationConfig, node: i32) -> Self {
        let place = node as usize;
        let books = world.try_get::<Discontent>();
        let books = books.filter(|books| books.free[place]);
        books.map_or(Self::WHOLE, |books| {
            let kept = wall::kept_at(world, &config.buildings, node);
            let cut = config.regional.discontent_cut_permille;
            Self::of_figure(books.figure[place], cut, kept)
        })
    }

    pub(crate) fn of(self, due: i64) -> i64 {
        (i128::from(due) * i128::from(self.0) / i128::from(Self::WHOLE.0)) as i64
    }

    pub(crate) fn is_sound(self) -> bool {
        (0..=Self::WHOLE.0).contains(&self.0)
    }
}

impl Wire for TaxPart {
    fn write(&self, writer: &mut Writer) {
        self.0.write(writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        i32::read(reader).map(Self)
    }
}

/// What is collected of `due` at that figure, where walls keep `kept_permille` of the loss.
pub fn collected(due: i64, figure: i32, cut_permille: i64, kept_permille: i64) -> i64 {
    TaxPart::of_figure(figure, cut_permille, kept_permille).of(due)
}

/// What is collected of `due` at a place (`TaxPart::at`).
pub fn collected_at(world: &WorldState, services: &Services, node: i32, due: i64) -> i64 {
    TaxPart::at(world, &services.database.config, node).of(due)
}

/// Twice what is missing of a whole, in thousandths.
fn twice_missing(have: i64, whole: i64) -> i64 {
    if whole <= 0 {
        return 0;
    }
    let have = i128::from(have) * 1000 / i128::from(whole);
    (2 * (1000 - have)).clamp(0, i128::from(MOST)) as i64
}

/// The places at one moment.
struct Survey<'a> {
    world: &'a WorldState,
    services: &'a Services,
    jobs: Vec<i64>,
}

impl<'a> Survey<'a> {
    fn new(world: &'a WorldState, services: &'a Services) -> Self {
        let places = services.get::<NodeTable>().count();
        let jobs = count_jobs(world, &services.database.config, places);
        Self {
            world,
            services,
            jobs,
        }
    }

    fn causes(&self, node: i32) -> Causes {
        let place = node as usize;
        let people = self.world.get::<HouseholdState>();
        let population = people.population[place];
        if population <= 0 {
            return Causes::default();
        }
        let books = self.world.get::<Discontent>();
        let met = people.necessity_met[place] - books.met_seen[place];
        let wanted = people.necessity_wanted[place] - books.wanted_seen[place];
        Causes {
            want: twice_missing(met, wanted),
            burden: self.burden(node),
            work: if self.world.get::<MigrationState>().is_free(node) {
                twice_missing(self.jobs[place], population)
            } else {
                i64::from(books.pull[place])
            },
        }
    }

    fn burden(&self, node: i32) -> i64 {
        let (nodes, banks) = (self.services.get::<NodeTable>(), self.services.get());
        let config = &self.services.database.config;
        let rules = &config.regional;
        let region = nodes.ancestor_at(node, WorldLevel::Region);
        let nation = NodeBanks::nation_of(banks, nodes, node);
        let lord = step(&self.world.get::<LocalRule>().toll_step, region);
        let king = step(&self.world.get::<PolicyState>().toll_step, nation);
        let tolls = lord * rules.discontent_lord_step + king * rules.discontent_nation_step;
        (tolls + wall::burden(self.world, nodes, &config.buildings, node)).min(MOST)
    }

    /// A place without people is content at once.
    fn next_figure(&self, node: i32, figure: i32) -> i32 {
        let place = node as usize;
        if self.world.get::<HouseholdState>().population[place] <= 0 {
            return 0;
        }
        let relief = self.world.get::<LocalRule>().relief_step[place];
        let config = &self.services.database.config;
        let target = target(self.causes(node), i64::from(relief), &config.regional);
        let works = self.world.try_get::<TileWorks>();
        let temples = works.map_or(0, |works| strength(works, node, WorkKind::Temple));
        let calm = config.buildings.temple_calm_permille;
        moved(figure, temple::calmed(target, temples, calm))
    }
}

/// How far a toll stands above the customary one.
fn step<T: Copy + Into<i64>>(steps: &[T], owner: i32) -> i64 {
    let owner = usize::try_from(owner).ok();
    owner.map_or(0, |owner| steps[owner].into().max(0))
}

/// What presses on a place in the quarter so far.
pub fn causes(world: &WorldState, services: &Services, node: i32) -> Causes {
    Survey::new(world, services).causes(node)
}

/// The lands whose cities are more discontent, on their plain mean, than an improver lets pass;
/// `land_of` a city is negative where none is asked for.
pub fn restless(
    world: &WorldState,
    nodes: &NodeTable,
    rules: &RegionalRules,
    land_of: impl Fn(i32) -> i32,
) -> BTreeSet<i32> {
    let Some(books) = world.try_get::<Discontent>() else {
        return BTreeSet::new();
    };
    let mut lands = BTreeMap::<i32, (i64, i64)>::new();
    let first = nodes.level_start(WorldLevel::City);
    for city in first..first + nodes.level_count(WorldLevel::City) {
        let (sum, cities) = lands.entry(land_of(city)).or_default();
        *sum += i64::from(books.figure[city as usize]);
        *cities += 1;
    }
    let over = |(sum, cities): (i64, i64)| sum > cities * rules.discontent_answer_permille;
    let lands = lands.into_iter().filter(|&(_, mean)| over(mean));
    lands
        .map(|(land, _)| land)
        .filter(|&land| land >= 0)
        .collect()
}

/// After the week's prices and consumption.
pub(crate) fn close_week(ctx: &mut SimContext) {
    price_swing::close_week(ctx);
    close_quarter(ctx);
}

/// In the last week of a quarter, after its consumption.
fn close_quarter(ctx: &mut SimContext) {
    if !ctx.clock().is_quarter_end() || ctx.world.try_get::<Discontent>().is_none() {
        return;
    }
    let survey = Survey::new(&ctx.world, &ctx.services);
    let figures = (0..).zip(&ctx.world.get::<Discontent>().figure);
    let figure = figures.map(|(node, &figure)| survey.next_figure(node, figure));
    let figure = figure.collect();
    let people = ctx.world.get::<HouseholdState>();
    // The sums of the necessities start again in the new year.
    let (met_seen, wanted_seen) = if ctx.clock().is_year_end() {
        let places = people.node_count();
        (vec![0; places], vec![0; places])
    } else {
        (
            people.necessity_met.clone(),
            people.necessity_wanted.clone(),
        )
    };
    let free = ctx.world.get::<MigrationState>().all_free().collect();
    let books = ctx.world.get_mut::<Discontent>();
    books.figure = figure;
    (books.met_seen, books.wanted_seen) = (met_seen, wanted_seen);
    books.free = free;
}

impl Component for Discontent {
    fn key(&self) -> &'static str {
        "agents.discontent"
    }

    fn version(&self) -> i32 {
        1
    }

    fn reads_version(&self, version: i32) -> bool {
        version == self.version()
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.figure);
        write_col(w, &self.met_seen);
        write_col(w, &self.wanted_seen);
        write_col(w, &self.free);
        write_col(w, &self.pull);
        write_col(w, &self.swing);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.figure)?;
        read_col(r, &mut self.met_seen)?;
        read_col(r, &mut self.wanted_seen)?;
        read_col(r, &mut self.free)?;
        read_col(r, &mut self.pull)?;
        read_col(r, &mut self.swing)?;
        let sound = self.is_sound();
        sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}
