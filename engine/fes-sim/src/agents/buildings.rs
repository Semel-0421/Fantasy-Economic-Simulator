//! `agents.buildings`: what the sites and buildings of each place do for it (building race design),
//! and who builds where an order of the board or a payment of the quarter names a site.
use super::columns::{read_col, write_col};
use super::development::DevelopmentState;
use super::intermediation::state::Wire;
use super::requests::{Poster, RequestBoard};
use super::sites::can_supply;
use super::state_projects::on_tiles::FreeLand;
use crate::context::{Services, SimContext};
use crate::stats::Account;
use crate::world::{
    Component, NodeTable, SettlementLand, TileGround, TileWorks, Work, WorkHolder, WorkKind,
    WorldState,
};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{GoodId, WorldLevel};
use std::cmp::Reverse;
use std::collections::BTreeMap;

pub mod checkpoint;
pub mod show;
pub mod temple;
pub mod wall;

/// A level of a building was finished; `kind` is its `WorkKind` as a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BuildingFinished {
    pub kind: u8,
    pub place: i32,
    pub turn: i32,
}

/// A level nobody kept is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BuildingLost {
    pub kind: u8,
    pub place: i32,
    pub turn: i32,
}

/// The conditions of the finished levels of a kind at a place, together: 1,000 for each whole one,
/// whoever built it.
pub fn strength(works: &TileWorks, place: i32, kind: WorkKind) -> i64 {
    let here = |work: &&Work| work.finished && work.kind == kind && work.from == place;
    let levels = works.iter().filter(here);
    levels.map(|work| i64::from(work.condition)).sum()
}

/// What a level of a building costs its builder. A king's villa and castle are several times as
/// large (BK6).
pub fn level_price(services: &Services, kind: WorkKind, builder: WorkHolder) -> i64 {
    let db = &services.database;
    let nodes = services.get::<NodeTable>();
    let is_royal = |house: i32| nodes.level_of(house) == WorldLevel::Nation;
    let size = match builder {
        WorkHolder::House(house) if kind.is_for_show() && is_royal(house) => {
            db.config.buildings.building_royal_scale
        }
        _ => 1,
    };
    db.buildings.get(kind.key()).price * size
}

/// What a work costs by the data of today, whatever was paid for it.
pub fn price(services: &Services, work: &Work) -> i64 {
    if work.kind.is_building() {
        level_price(services, work.kind, work.holder)
    } else {
        let config = &services.database.config;
        work.kind.price(config, work.tiles.len())
    }
}

/// What a level costs its holder each week: a 52nd part of the year's upkeep, to the nearest coin.
pub fn upkeep_week(price: i64, permille: i64) -> i64 {
    const WEEKS: i64 = 52 * 1000;
    (price * permille + WEEKS / 2) / WEEKS
}

/// Where buildings may stand.
#[derive(Clone, Copy)]
struct Grounds<'a> {
    services: &'a Services,
    ground: TileGround<'a>,
    land: &'a SettlementLand,
}

impl<'a> Grounds<'a> {
    /// `None` in a set whose tiles hold no roads.
    fn of(services: &'a Services) -> Option<Self> {
        Some(Self {
            services,
            ground: TileGround::of(services)?,
            land: services.try_get()?,
        })
    }

    fn territory(&self, place: i32) -> i32 {
        self.ground.nodes.ancestor_at(place, WorldLevel::Region)
    }

    /// How many more levels a place may begin, those under way counted: of checkpoints as many as
    /// its territory may, of walls none outside a city. Below 0 where there are too many.
    fn room(&self, works: &TileWorks, place: i32, kind: WorkKind) -> i64 {
        let db = &self.services.database;
        let levels = match db.buildings.get(kind.key()).levels {
            0 => i64::MAX,
            levels => i64::from(levels),
        };
        let is_city = self.ground.nodes.level_of(place) == WorldLevel::City;
        let most = match kind {
            WorkKind::Checkpoint => db.config.buildings.checkpoint_max,
            WorkKind::Wall if !is_city => 0,
            _ => levels,
        };
        let is_one = |work: &&Work| work.kind == kind && self.are_one(kind, place, work.from);
        most - works.iter().filter(is_one).count() as i64
    }

    /// Whether two places share the levels and the free ground of a kind.
    fn are_one(&self, kind: WorkKind, place: i32, other: i32) -> bool {
        match kind {
            WorkKind::Checkpoint => self.territory(other) == self.territory(place),
            _ => other == place,
        }
    }

    /// Whether a place may begin one more level: what the states have planned goes first (G7).
    fn is_open(&self, world: &WorldState, place: i32, kind: WorkKind) -> bool {
        let projects = &world.get::<DevelopmentState>().projects;
        let planned = projects.iter().filter(|project| {
            let is_reserved = project.done_turn < 0 && project.building() == Some(kind);
            is_reserved && self.are_one(kind, place, project.node)
        });
        self.land.tile_of(place).is_some()
            && self.room(world.get(), place, kind) > planned.count() as i64
            && can_supply(world, self.services, place, kind)
    }

    /// Whether a tile of a territory lies beside other land.
    fn is_edge(&self, tile: u32) -> bool {
        let own = self.ground.holders.region(tile as usize);
        let mut around = self.ground.tiles.neighbours(tile as usize);
        around.any(|beside| {
            self.ground.holders.of(beside) >= 0 && self.ground.holders.region(beside) != own
        })
    }

    /// The free tiles a checkpoint or a villa of a place may take, those of one place after
    /// another, the nearest to it first; none of them is crown waste.
    fn free(&self, world: &WorldState, place: i32, kind: WorkKind) -> Vec<u32> {
        let nation = (self.ground.banks).nation_of(self.ground.nodes, place);
        let is_near = |other| self.are_one(kind, place, other);
        let land = FreeLand::of((world, self.services), nation, is_near);
        let tiles = land.iter().flat_map(FreeLand::tiles);
        tiles
            .filter(|&tile| self.suits(kind, place, tile))
            .collect()
    }

    /// Whether the ground of a tile, free or not, is right for a building of a place.
    fn suits(&self, kind: WorkKind, place: i32, tile: u32) -> bool {
        let region = self.ground.holders.region(tile as usize);
        let is_open = self.ground.tiles.node_key[tile as usize].is_none();
        let is_own = is_open && region >= 0 && region == self.territory(place);
        match kind {
            WorkKind::Checkpoint => is_own && self.is_edge(tile),
            WorkKind::Villa => is_own && self.land.of(tile as usize) == place,
            _ => self.land.tile_of(place) == Some(tile as usize),
        }
    }
}

/// The tile on which a place may begin one more level of a building. `None` where it has all the
/// levels it may have, no ground is free, or a good of the bill has no market in reach (K-j).
pub fn may_stand(
    world: &WorldState,
    services: &Services,
    place: i32,
    kind: WorkKind,
) -> Option<u32> {
    let grounds = Grounds::of(services)?;
    if !grounds.is_open(world, place, kind) {
        return None;
    }
    if kind.takes_a_tile() {
        grounds.free(world, place, kind).first().copied()
    } else {
        grounds.land.tile_of(place).map(|own| own as u32)
    }
}

/// The tile on which the next checkpoint of a place's territory would have taken most last year,
/// and how much; of two alike the lower. `None` where nothing slips by or none may stand.
pub fn best_post(world: &WorldState, services: &Services, place: i32) -> Option<(u32, i64)> {
    let kind = WorkKind::Checkpoint;
    let state = world.get::<BuildingState>();
    let grounds = Grounds::of(services).filter(|_| !state.untolled_last.is_empty())?;
    if !grounds.is_open(world, place, kind) {
        return None;
    }
    let (map, holders) = (grounds.ground.tiles, grounds.ground.holders);
    let watched = checkpoint::watched(world.get(), map, holders);
    let gain = |tile| checkpoint::gain_at(state, map, holders, &watched, tile as usize);
    let tiles = grounds.free(world, place, kind).into_iter();
    let posts = tiles.map(|tile| (tile, gain(tile)));
    let posts = posts.filter(|&(_, coins)| coins > 0);
    posts.max_by_key(|&(tile, coins)| (coins, Reverse(tile)))
}

/// Whether loaded buildings stand where their kinds may, none above its levels. States and houses
/// have them, nobody else.
pub(crate) fn fit(works: &TileWorks, services: &Services) -> bool {
    let Some(grounds) = Grounds::of(services) else {
        return true;
    };
    works.iter().filter(|w| w.kind.is_building()).all(|work| {
        matches!(work.holder, WorkHolder::Nation(_) | WorkHolder::House(_))
            && work.from == work.to
            && grounds.land.tile_of(work.from).is_some()
            && work
                .tiles
                .iter()
                .all(|&t| grounds.suits(work.kind, work.from, t))
            && grounds.room(works, work.from, work.kind) >= 0
    })
}

/// A site that has ordered material.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orderer {
    pub place: i32,
    /// Who pays for the site.
    pub builder: Account,
    /// Its bill: base goods and units.
    pub goods: Vec<(i32, i32)>,
}

impl Orderer {
    /// The line of its bill a good belongs to, in any grade.
    pub(crate) fn line_of(&self, good: i32) -> Option<usize> {
        let base = GoodId(good).base_index();
        self.goods.iter().position(|&(line, _)| line == base)
    }
}

impl Wire for Orderer {
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        self.place.write(w);
        self.builder.write(w);
        self.goods.write(w);
    }

    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        Ok(Self {
            place: Wire::read(r)?,
            builder: Wire::read(r)?,
            goods: Wire::read(r)?,
        })
    }
}

/// Section `agents.buildings`, version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingState {
    /// By node: the wages that work on its sites and the upkeep of its buildings paid this week.
    pub wages_week: Vec<i64>,
    /// By the node of a purse: the coins in its chest for the poor.
    pub chest: Vec<i64>,
    /// What came into the chest since the year began.
    pub chest_given: Vec<i64>,
    /// What it paid for bread since the year began, less what orders gave back.
    pub chest_paid: Vec<i64>,
    /// By the tile where cargo entered a territory without a gate: the tolls nobody took since the
    /// year began, and those of the year before.
    pub untolled_year: BTreeMap<u32, i64>,
    pub untolled_last: BTreeMap<u32, i64>,
    /// By place: what its taxes brought the treasury and the house there since the year began, and
    /// in the year before.
    pub state_tax_year: Vec<i64>,
    pub state_tax_last: Vec<i64>,
    pub house_tax_year: Vec<i64>,
    pub house_tax_last: Vec<i64>,
    /// By the number of the site. A row outlives its site until the books of the quarter close.
    orderers: BTreeMap<i32, Orderer>,
}

impl BuildingState {
    pub fn new(nodes: usize) -> Self {
        Self {
            wages_week: vec![0; nodes],
            chest: vec![0; nodes],
            chest_given: vec![0; nodes],
            chest_paid: vec![0; nodes],
            untolled_year: BTreeMap::new(),
            untolled_last: BTreeMap::new(),
            state_tax_year: vec![0; nodes],
            state_tax_last: vec![0; nodes],
            house_tax_year: vec![0; nodes],
            house_tax_last: vec![0; nodes],
            orderers: BTreeMap::new(),
        }
    }

    pub(crate) fn start_year(&mut self) {
        self.chest_given.fill(0);
        self.chest_paid.fill(0);
    }

    /// What states and houses go by when they plan the works of a year. They do it after the
    /// year's first taxes, which are those of the year before.
    pub(crate) fn close_year(&mut self) {
        self.untolled_last = std::mem::take(&mut self.untolled_year);
        for (year, last) in [
            (&mut self.state_tax_year, &mut self.state_tax_last),
            (&mut self.house_tax_year, &mut self.house_tax_last),
        ] {
            std::mem::swap(year, last);
            year.fill(0);
        }
    }

    pub fn orderer(&self, site: i32) -> Option<&Orderer> {
        self.orderers.get(&site)
    }

    pub(crate) fn orderers(&self) -> impl Iterator<Item = (i32, &Orderer)> {
        self.orderers.iter().map(|(&site, orderer)| (site, orderer))
    }

    /// Who pays for a site that has ordered.
    pub(crate) fn builder(&self, site: i32) -> Account {
        self.orderer(site).expect("a site that has ordered").builder
    }

    pub(crate) fn note_orderer(&mut self, site: i32, orderer: impl FnOnce() -> Orderer) {
        self.orderers.entry(site).or_insert_with(orderer);
    }
}

/// The version that held only the wages and the orders of sites.
const SITES_ALONE: i32 = 1;

/// The books of the quarter are closed: a site that is gone and of which the board holds nothing
/// leaves its number to the next.
pub(crate) fn forget_orderers(ctx: &mut SimContext) {
    let is_closed = ctx.clock().is_quarter_end();
    let world = &mut ctx.world;
    let Some(state) = world.try_get::<BuildingState>().filter(|_| is_closed) else {
        return;
    };
    let board = world.get::<RequestBoard>();
    let works = world.try_get::<TileWorks>();
    let is_open = |id: i32| works.is_some_and(|works| works.sites().any(|(_, site)| site.id == id));
    let gone = |id: &i32| !is_open(*id) && !board.knows(Poster::Site(*id));
    let gone: Vec<i32> = state.orderers.keys().copied().filter(gone).collect();
    let state = world.get_mut::<BuildingState>();
    state.orderers.retain(|id, _| !gone.contains(id));
}

impl Component for BuildingState {
    fn key(&self) -> &'static str {
        "agents.buildings"
    }

    fn version(&self) -> i32 {
        2
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for column in [
            &self.wages_week,
            &self.chest,
            &self.chest_given,
            &self.chest_paid,
            &self.state_tax_year,
            &self.state_tax_last,
            &self.house_tax_year,
            &self.house_tax_last,
        ] {
            write_col(w, column);
        }
        self.untolled_year.write(w);
        self.untolled_last.write(w);
        self.orderers.write(w);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version <= SITES_ALONE {
            *self = Self::new(self.wages_week.len());
            read_col(r, &mut self.wages_week)?;
            self.orderers = Wire::read(r)?;
            return self.checked();
        }
        for column in [
            &mut self.wages_week,
            &mut self.chest,
            &mut self.chest_given,
            &mut self.chest_paid,
            &mut self.state_tax_year,
            &mut self.state_tax_last,
            &mut self.house_tax_year,
            &mut self.house_tax_last,
        ] {
            read_col(r, column)?;
        }
        self.untolled_year = Wire::read(r)?;
        self.untolled_last = Wire::read(r)?;
        self.orderers = Wire::read(r)?;
        self.checked()
    }
}

impl BuildingState {
    fn checked(&self) -> Result<(), IoError> {
        let held = [
            &self.wages_week,
            &self.chest,
            &self.state_tax_year,
            &self.state_tax_last,
            &self.house_tax_year,
            &self.house_tax_last,
        ];
        let mut held = held.into_iter().flatten();
        let books = [&self.untolled_year, &self.untolled_last];
        let is_sound = held.all(|&coins| coins >= 0) && books.into_iter().all(checkpoint::is_sound);
        is_sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wages_and_orderers_are_read_as_written() {
        let read_books = |wages_week: Vec<i64>, chest: Vec<i64>, untolled: i64| {
            let mut written = BuildingState {
                wages_week,
                chest,
                chest_given: vec![8, 0],
                chest_paid: vec![-3, 0],
                untolled_year: BTreeMap::from([(3, untolled)]),
                untolled_last: BTreeMap::from([(1, 7), (9, 2)]),
                ..BuildingState::new(2)
            };
            let orderer = |place, builder| Orderer {
                place,
                builder,
                goods: vec![(7, 50), (3, 1)],
            };
            written.note_orderer(4, || orderer(1, Account::Noble(1)));
            written.note_orderer(0, || orderer(0, Account::BankReserve(0)));
            written.note_orderer(4, || unreachable!("a row stands"));
            let mut w = DotNetWriter::new(Vec::new());
            written.write(&mut w);
            let mut read = BuildingState::new(2);
            let bytes = w.into_inner();
            let done = read.read(&mut DotNetReader::new(&bytes), read.version());
            done.map(|()| read == written)
        };
        let read = |wages_week, chest| read_books(wages_week, chest, 4);
        assert!(read_books(vec![5, 0], vec![0, 9], -4).is_err());
        assert_eq!(read(vec![5, 0], vec![0, 9]), Ok(true));
        assert!(read(vec![5, -1], vec![0, 9]).is_err());
        assert!(read(vec![5, 0], vec![0, -9]).is_err());
        assert!(read(vec![5], vec![0, 9]).is_err());
    }

    /// The first version wrote the wages and the orders of sites alone.
    #[test]
    fn the_first_version_is_read_with_empty_books() {
        let orderer = || Orderer {
            place: 1,
            builder: Account::Noble(1),
            goods: vec![(7, 50)],
        };
        let read = |wages_week: Vec<i64>| {
            let mut kept = BuildingState {
                wages_week,
                ..BuildingState::new(2)
            };
            kept.note_orderer(4, orderer);
            let mut w = DotNetWriter::new(Vec::new());
            write_col(&mut w, &kept.wages_week);
            kept.orderers.write(&mut w);
            let bytes = w.into_inner();
            let mut read = BuildingState {
                chest: vec![3, 3],
                untolled_year: BTreeMap::from([(3, 1)]),
                ..BuildingState::new(2)
            };
            let mut r = DotNetReader::new(&bytes);
            let done = read.read(&mut r, SITES_ALONE);
            done.map(|()| (read == kept, r.remaining()))
        };
        assert_eq!(read(vec![5, 7]), Ok((true, 0)));
        assert!(read(vec![5, -7]).is_err());
        assert!(read(vec![5]).is_err());
    }
}
