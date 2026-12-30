//! The works on the tiles and the rights to them (tile territory, spec 7.7): who granted a work, who
//! has it, what must be done and what ends it. The works on roads are the stretches: condition and
//! owner belong to the tiles of one work.
mod save;
mod site;
mod start;

impl TileWorks {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        let Self { size: _, works } = self;
        for Work {
            kind: _,
            tiles: _,
            granted_by: _,
            holder: _,
            from: _,
            to: _,
            finished_by: _,
            finished: _,
            condition: _,
            site: _,
            facility,
        } in works
        {
            crate::agents::facilities::rows::mark(used, *facility);
        }
    }
}

#[cfg(test)]
mod tests;
use super::extras::NodeBanks;
use super::nodes::NodeTable;
use super::roads::MAX_CONDITION;
use super::tiles::{TileHolders, TileRoads, FULL_PAVING};
use crate::context::Services;
use fes_data::{RoadGrade, TileMap};
pub use save::{read_tiles, write_tiles};
pub use site::{bill_of, Bill, Site};
use std::collections::BTreeSet;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkKind {
    Farmland = 0,
    Mine = 1,
    Harbour = 2,
    /// A road on open ground.
    Road = 3,
    Paving = 4,
    Highway = 5,
    Temple = 6,
    Wall = 7,
    Checkpoint = 8,
    Villa = 9,
    Castle = 10,
}

impl WorkKind {
    const ALL: [Self; 11] = [
        Self::Farmland,
        Self::Mine,
        Self::Harbour,
        Self::Road,
        Self::Paving,
        Self::Highway,
        Self::Temple,
        Self::Wall,
        Self::Checkpoint,
        Self::Villa,
        Self::Castle,
    ];

    /// Farmland or a mine.
    pub fn is_on_land(self) -> bool {
        matches!(self, Self::Farmland | Self::Mine)
    }

    pub fn is_on_road(self) -> bool {
        matches!(self, Self::Road | Self::Paving | Self::Highway)
    }

    /// Paving and highway wear and need upkeep; an unpaved road does not (W7).
    pub fn is_paved(self) -> bool {
        matches!(self, Self::Paving | Self::Highway)
    }

    /// What a place builds level by level, and what is kept up from week to week.
    pub fn is_building(self) -> bool {
        matches!(
            self,
            Self::Temple | Self::Wall | Self::Checkpoint | Self::Villa | Self::Castle
        )
    }

    /// What brings its builder nothing but splendour.
    pub fn is_for_show(self) -> bool {
        matches!(self, Self::Villa | Self::Castle)
    }

    /// A free tile holds one of these; a road may cross it. The other buildings stand on the tile
    /// of their place.
    pub fn takes_a_tile(self) -> bool {
        self.is_on_land() || matches!(self, Self::Checkpoint | Self::Villa)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkHolder {
    /// By nation index.
    Nation(i32),
    /// By the node of the house.
    House(i32),
    Player,
    /// Paving of the map file that joins no two settlements; it wears.
    Nobody,
}

/// What the holder must do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum WorkDuty {
    None,
    /// `road.upkeep` each week; for a building its part of `building.upkeep_permille`.
    Upkeep,
}

/// What ends the right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum WorkLoss {
    Never,
    PavingGone,
    /// Nobody kept the building until nothing of it stood.
    BuildingGone,
}

/// `Work::finished_by` of a work the world starts with.
pub const BEFORE_START: i32 = -1;

/// One work and the right to it. The right gives nothing beyond the effect of the work yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub kind: WorkKind,
    pub tiles: Vec<u32>,
    /// The nodes that hold its tiles, in their order: regions, and the nation on crown waste.
    pub granted_by: Vec<i32>,
    pub holder: WorkHolder,
    /// The place of a work on land, or where a road starts; its wages are paid there.
    pub from: i32,
    /// Where a road leads; `from` for any other work.
    pub to: i32,
    /// The week it is due at the earliest, or was; `BEFORE_START` for a work of the map file.
    pub finished_by: i32,
    pub finished: bool,
    /// Permille; it falls on paving and buildings nobody keeps.
    pub condition: i32,
    /// `None` for a finished work and for one that was paid whole when it began (K-m).
    pub site: Option<Site>,
    /// The facility opened on this tile, or -1 for other works and older saves.
    pub facility: i32,
}

impl Work {
    /// Whether it can be finished: `finished_by` is the earliest week as long as its site is open.
    pub fn is_ready(&self, turn: i32) -> bool {
        turn >= self.finished_by && self.site.as_ref().is_none_or(Site::is_done)
    }

    /// A week of its work is done; the last one makes `finished_by` the real week.
    pub(crate) fn step(&mut self, turn: i32) {
        let site = self.site.as_mut().expect("an open site");
        site.steps += 1;
        if site.is_done() {
            self.finished_by = self.finished_by.max(turn);
        }
    }

    pub fn duty(&self) -> WorkDuty {
        if self.kind.is_paved() || self.kind.is_building() {
            WorkDuty::Upkeep
        } else {
            WorkDuty::None
        }
    }

    pub fn lost_when(&self) -> WorkLoss {
        if self.kind.is_paved() {
            WorkLoss::PavingGone
        } else if self.kind.is_building() {
            WorkLoss::BuildingGone
        } else {
            WorkLoss::Never
        }
    }

    /// The week the right ends by itself; no right of today has one.
    pub fn term(&self) -> Option<i32> {
        None
    }

    pub fn is_stretch(&self) -> bool {
        self.finished && self.kind.is_paved()
    }

    pub fn is_standing(&self) -> bool {
        self.finished && self.kind.is_building()
    }

    fn covers(&self, tile: u32) -> bool {
        self.tiles.contains(&tile)
    }

    /// The quarters of paving its condition stands for (W16).
    fn quarters(&self) -> u8 {
        let quarters = i32::from(FULL_PAVING);
        ((self.condition * quarters + MAX_CONDITION - 1) / MAX_CONDITION) as u8
    }
}

/// Every work, begun or finished. Section `world.works`, version 3; only where the tiles hold the
/// roads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileWorks {
    /// The number of tiles of the map.
    size: usize,
    works: Vec<Work>,
}

impl TileWorks {
    pub fn new(size: usize) -> Self {
        Self {
            size,
            works: Vec::new(),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Work> {
        self.works.iter()
    }

    /// The works on a tile, the oldest first.
    pub fn at(&self, tile: usize) -> impl Iterator<Item = &Work> {
        self.works
            .iter()
            .filter(move |work| work.covers(tile as u32))
    }

    pub fn get(&self, at: usize) -> &Work {
        &self.works[at]
    }

    pub fn count(&self) -> usize {
        self.works.len()
    }

    /// Records a work that begins, or that is finished without building time.
    pub fn begin(&mut self, work: Work) {
        self.works.push(work);
    }

    /// The finished works of these kinds at a place.
    pub fn level(&self, place: i32, of: impl Fn(WorkKind) -> bool) -> i32 {
        let here = |work: &&Work| work.finished && work.from == place && of(work.kind);
        self.works.iter().filter(here).count() as i32
    }

    /// The first work that has not been finished and that `wanted` picks.
    pub fn find_begun(&self, wanted: impl Fn(&Work) -> bool) -> Option<usize> {
        let begun = |work: &Work| !work.finished && wanted(work);
        self.works.iter().position(begun)
    }

    /// Someone builds a road, paving or a highway on one of these tiles.
    pub fn is_road_begun(&self, tiles: &[u32]) -> bool {
        let on_way = |work: &Work| work.kind.is_on_road() && tiles.iter().any(|&t| work.covers(t));
        self.find_begun(on_way).is_some()
    }

    pub(crate) fn get_mut(&mut self, at: usize) -> &mut Work {
        &mut self.works[at]
    }

    /// The lowest id no site has and that is not `kept`.
    pub fn free_site(&self, kept: impl Fn(i32) -> bool) -> i32 {
        let taken: BTreeSet<i32> = self.sites().map(|(_, site)| site.id).collect();
        let is_free = |&id: &i32| !taken.contains(&id) && !kept(id);
        (0..).find(is_free).expect("a free id")
    }

    pub(crate) fn site_mut(&mut self, id: i32) -> Option<&mut Site> {
        let mut sites = self.works.iter_mut().filter_map(|work| work.site.as_mut());
        sites.find(|site| site.id == id)
    }

    pub fn sites(&self) -> impl Iterator<Item = (&Work, &Site)> {
        let works = self.works.iter();
        works.filter_map(|work| Some((work, work.site.as_ref()?)))
    }

    /// A closed workshop's tile is released when its plot changes hands.
    pub(crate) fn remove_facility(&mut self, facility: i32) -> bool {
        if let Some(at) = self.works.iter().position(|w| w.facility == facility) {
            self.works.remove(at);
            return true;
        }
        false
    }

    /// A begun work is given up.
    pub fn give_up(&mut self, at: usize) {
        self.works.remove(at);
    }

    /// The work is finished. A road work changes its tiles; paving takes them from the stretches
    /// they were in.
    pub fn finish(&mut self, at: usize, roads: &mut TileRoads) {
        self.works[at].finished = true;
        self.works[at].site = None;
        let work = self.works[at].clone();
        match work.kind {
            WorkKind::Road => work.set_roads(roads, |roads, tile| {
                if roads.grade(tile) == RoadGrade::None {
                    roads.set_grade(tile, RoadGrade::Road);
                }
            }),
            WorkKind::Paving => work.set_roads(roads, |roads, tile| {
                if roads.grade(tile) == RoadGrade::Highway {
                    roads.set_paving(tile, FULL_PAVING);
                } else {
                    roads.set_grade(tile, RoadGrade::Paved);
                }
            }),
            WorkKind::Highway => {
                work.set_roads(roads, |roads, tile| {
                    roads.set_grade(tile, RoadGrade::Highway);
                });
            }
            _ => {}
        }
        if work.kind.is_paved() {
            self.leave_old_stretches(at);
        }
    }

    fn leave_old_stretches(&mut self, at: usize) {
        let taken = self.works[at].tiles.clone();
        let others = (0..).zip(&mut self.works).filter(|&(k, _)| k != at);
        for (_, old) in others.filter(|(_, old)| old.is_stretch()) {
            old.tiles.retain(|tile| !taken.contains(tile));
        }
        self.works.retain(|old| !old.tiles.is_empty());
    }

    /// A stretch nobody kept this week. With its last paving gone the right is lost: a paved road
    /// is an unpaved one again, a highway keeps its grade.
    pub fn decay(&mut self, at: usize, by: i32, roads: &mut TileRoads) -> Option<Work> {
        let work = &mut self.works[at];
        let before = work.quarters();
        work.condition = (work.condition - by).max(0);
        let quarters = work.quarters();
        if quarters == before {
            return None;
        }
        work.set_roads(roads, |roads, tile| {
            if quarters > 0 || roads.grade(tile) == RoadGrade::Highway {
                roads.set_paving(tile, quarters);
            } else {
                roads.set_grade(tile, RoadGrade::Road);
            }
        });
        (quarters == 0).then(|| self.works.remove(at))
    }

    /// A week changes the condition of a building.
    pub fn weather(&mut self, at: usize, by: i32) {
        let condition = &mut self.works[at].condition;
        *condition = (*condition + by).clamp(0, MAX_CONDITION);
    }

    /// The buildings of which nothing stands any more go, and the rights to them.
    pub fn clear_ruins(&mut self) -> Vec<Work> {
        let is_ruin = |work: &mut Work| work.is_standing() && work.condition == 0;
        self.works.extract_if(.., is_ruin).collect()
    }
}

impl Work {
    fn set_roads(&self, roads: &mut TileRoads, change: impl Fn(&mut TileRoads, usize)) {
        for &tile in &self.tiles {
            change(roads, tile as usize);
        }
    }
}

/// What the tiles of a map belong to.
#[derive(Clone, Copy)]
pub struct TileGround<'a> {
    pub tiles: &'a TileMap,
    pub nodes: &'a NodeTable,
    pub banks: &'a NodeBanks,
    pub holders: &'a TileHolders,
}

impl<'a> TileGround<'a> {
    /// `None` in a set whose tiles hold no roads.
    pub fn of(services: &'a Services) -> Option<Self> {
        Some(Self {
            holders: services.try_get()?,
            tiles: services.map.tiles.as_ref()?,
            nodes: services.get(),
            banks: services.get(),
        })
    }

    /// A work that begins on these tiles, granted by those who hold them.
    pub fn work(
        &self,
        kind: WorkKind,
        tiles: Vec<u32>,
        holder: WorkHolder,
        (from, to): (i32, i32),
        finished_by: i32,
    ) -> Work {
        Work {
            kind,
            granted_by: self.grantors(&tiles),
            tiles,
            holder,
            from,
            to,
            finished_by,
            finished: false,
            condition: MAX_CONDITION,
            site: None,
            facility: -1,
        }
    }

    /// Those who hold the tiles and so grant a work on them, each once.
    pub fn grantors(&self, tiles: &[u32]) -> Vec<i32> {
        let mut seen = BTreeSet::new();
        let holders = tiles.iter().map(|&tile| self.holders.of(tile as usize));
        holders.filter(|&holder| seen.insert(holder)).collect()
    }
}

impl TileWorks {
    /// Whether loaded works fit the loaded roads and the places of the map: a tile has one work that
    /// takes it and one stretch, and its paving is that of its stretch.
    pub fn fits(&self, ground: TileGround, roads: &TileRoads) -> bool {
        self.fits_renewing(ground, roads, &BTreeSet::new())
    }

    /// A farm being rebuilt shares its tile with the site of its replacement.
    pub(crate) fn fits_renewing(
        &self,
        ground: TileGround,
        roads: &TileRoads,
        renewing: &BTreeSet<i32>,
    ) -> bool {
        let nodes = ground.nodes.count() as i32;
        let nations = ground.banks.nation_count(ground.nodes);
        let place = |node: i32| (0..nodes).contains(&node);
        let mut taken = BTreeSet::new();
        let mut paving = vec![0; self.size];
        let mut fits = |work: &Work| {
            let held = match work.holder {
                WorkHolder::Nation(nation) => (0..nations).contains(&nation),
                WorkHolder::House(house) => place(house),
                WorkHolder::Player | WorkHolder::Nobody => true,
            };
            let mut grantors = ground.grantors(&work.tiles).into_iter();
            let granted = grantors.all(|g| g >= 0 && work.granted_by.contains(&g));
            let alone = work.tiles.iter().all(|&tile| {
                let paved = &mut paving[tile as usize];
                (!work.kind.takes_a_tile()
                    || renewing.contains(&work.facility)
                    || taken.insert(tile))
                    && (!work.is_stretch() || std::mem::replace(paved, work.quarters()) == 0)
            });
            held && place(work.from) && place(work.to) && granted && alone
        };
        self.works.iter().all(&mut fits)
            && (0..self.size).all(|tile| roads.road(tile).paving == paving[tile])
    }
}
