//! The state projects on tiles (tile territory, spec 7.7). In a set whose tiles hold no roads
//! a project has no tile and none of this does anything.
use super::*;
use crate::agents::buildings::BuildingFinished;
use crate::agents::sites::{can_supply, open_site};
use crate::world::{SettlementLand, TileRoads, WorkHolder};
use fes_data::{RoadGrade, TileTerrain};
use std::collections::{BTreeMap, BTreeSet};

/// The tiles of one nation without a settlement or a work that takes its tile, by the place whose
/// land they are. In a place the tiles of a region come before the crown waste, the nearest first.
pub(crate) struct FreeLand<'a> {
    ground: TileGround<'a>,
    db: &'a GameDatabase,
    by_place: BTreeMap<i32, Vec<u32>>,
    farms: BTreeSet<u32>,
}

impl<'a> FreeLand<'a> {
    /// In these places of the nation. `None` in a set whose tiles hold no roads.
    pub fn of(
        (world, services): (&WorldState, &'a Services),
        nation: i32,
        places: impl Fn(i32) -> bool,
    ) -> Option<Self> {
        Self::collect((world, services), nation, places, false)
    }

    fn collect(
        (world, services): (&WorldState, &'a Services),
        nation: i32,
        places: impl Fn(i32) -> bool,
        state: bool,
    ) -> Option<Self> {
        let ground = TileGround::of(services)?;
        let land = services.get::<SettlementLand>();
        let holder = ground.banks.nation_node(ground.nodes, nation);
        let works = world.get::<TileWorks>().iter();
        let works = works.filter(|w| w.kind.takes_a_tile());
        let mut farms = BTreeSet::new();
        let closed: BTreeSet<_> = if state {
            world
                .get::<LandState>()
                .closed
                .iter()
                .filter(|p| p.facility >= 0 && !p.reserved)
                .map(|p| p.facility)
                .collect()
        } else {
            BTreeSet::new()
        };
        let works = works
            .filter(|w| {
                if w.kind == WorkKind::Farmland && closed.contains(&w.facility) {
                    farms.extend(&w.tiles);
                    return false;
                }
                true
            })
            .flat_map(|w| &w.tiles);
        let on_land =
            |p: &&StateProject| matches!(p.kind, kind::FARMLAND | kind::MINE | kind::CHECKPOINT);
        let projects = &world.get::<DevelopmentState>().projects;
        let planned = projects.iter().filter(on_land);
        let taken: BTreeSet<u32> = works
            .chain(planned.flat_map(|p| &p.tiles))
            .copied()
            .collect();
        let mut by_place: BTreeMap<i32, Vec<u32>> = BTreeMap::new();
        for tile in 0..ground.tiles.terrain.len() {
            let place = land.of(tile);
            let free = place >= 0
                && places(place)
                && ground.holders.nation(tile) == holder
                && ground.tiles.node_key[tile].is_none()
                && !taken.contains(&(tile as u32));
            if free {
                by_place.entry(place).or_default().push(tile as u32);
            }
        }
        for (&place, tiles) in &mut by_place {
            let seat = land.tile_of(place).unwrap_or(0);
            tiles.sort_by_key(|&tile| {
                let waste = ground.holders.region(tile as usize) < 0;
                (waste, ground.tiles.distance(seat, tile as usize), tile)
            });
        }
        Some(Self {
            ground,
            db: &services.database,
            by_place,
            farms,
        })
    }

    pub fn tiles(&self) -> impl Iterator<Item = u32> + '_ {
        self.by_place.values().flatten().copied()
    }

    /// The tile that a facility of this type takes; `None` when none fits. Without tiles, no tile.
    pub fn tiles_for(free: Option<&Self>, place: i32, def: &FacilityDef) -> Option<Vec<u32>> {
        let Some(free) = free else {
            return Some(Vec::new());
        };
        let mut tiles = free.by_place.get(&place)?.iter();
        tiles
            .find(|&&tile| free.fits(def, place, tile))
            .map(|&t| vec![t])
    }

    /// By the terrain tag of the type, not by its name (W18).
    fn fits(&self, def: &FacilityDef, place: i32, tile: u32) -> bool {
        if self.farms.contains(&tile) && !is_farm(def) {
            return false;
        }
        let tiles = self.ground.tiles;
        let tag = |terrain: TileTerrain| self.db.tag_bit(terrain.name()).unwrap_or(0);
        let by_sea = tiles.land.as_ref().is_some_and(|l| l.shore[tile as usize]);
        let shore = if by_sea { tag(TileTerrain::Coast) } else { 0 };
        // A vein is a tag of the village. It can be worked on any of its free land tiles.
        let terrain = tiles.terrain[tile as usize];
        let vein = self.db.tag_bit("aether_vein").unwrap_or(0);
        let resource = if terrain == TileTerrain::Water {
            0
        } else {
            self.ground.nodes.tag_mask[place as usize] & vein
        };
        def.terrain_mask == 0 || def.terrain_mask & (tag(terrain) | shore | resource) != 0
    }
}

impl Planner<'_> {
    pub(super) fn free_land(&self, nation: i32) -> Option<FreeLand<'_>> {
        let mut free = FreeLand::collect((self.world, self.services), nation, |_| true, true)?;
        let land = self.new_land();
        free.by_place.retain(|&place, tiles| {
            let count = self.count[place as usize];
            if !land.has_room(place, count, false) {
                tiles.retain(|t| free.farms.contains(t));
                return !tiles.is_empty() && land.has_room(place, count, true);
            }
            true
        });
        Some(free)
    }

    /// A harbour is built on the tile of its port.
    pub(super) fn port_tile(&self, node: i32) -> Vec<u32> {
        let land = self.services.try_get::<SettlementLand>();
        let tile = land.and_then(|land| land.tile_of(node));
        tile.map(|tile| tile as u32).into_iter().collect()
    }

    pub(super) fn has_highway_tile(&self, node: i32) -> bool {
        let tile = self.services.get::<SettlementLand>().tile_of(node);
        let roads = self.world.get::<TileRoads>();
        tile.is_some_and(|tile| roads.grade(tile) == RoadGrade::Highway)
    }

    /// What a road or a highway over this route still has to build.
    pub(super) fn way_plan(&self, kind: u8, route: usize) -> Option<RoadPlan> {
        self.plan_on(kind, &self.routes.entry(route)?.tiles)
    }

    fn plan_on(&self, kind: u8, way: &[u32]) -> Option<RoadPlan> {
        let roads = self.world.get::<TileRoads>();
        match kind {
            kind::HIGHWAY => RoadPlan::highway(way, roads, &self.db.config),
            _ => RoadPlan::state_road(way, roads, &self.db.config),
        }
    }

    /// For a road or a highway on tiles.
    pub(super) fn plan_of(&self, p: &StateProject) -> Option<RoadPlan> {
        (p.to >= 0 && !p.tiles.is_empty()).then(|| self.plan_on(p.kind, &p.tiles))?
    }

    /// Others may have built on the way since it was planned. False when the project cannot begin
    /// this week; one with nothing left to build is dropped, and so is a road that others have laid:
    /// paving its tiles would leave a patch on the way.
    pub(super) fn renew_way(&mut self, at: usize) -> bool {
        let project = &self.development().projects[at];
        if self.ground.is_none() || project.to < 0 {
            return true;
        }
        let same_work = |plan: &RoadPlan| plan.paves() == project.paves;
        let plan = self.plan_of(project).filter(same_work);
        let projects = &mut self.world.get_mut::<DevelopmentState>().projects;
        let Some(plan) = plan else {
            projects.remove(at);
            return false;
        };
        projects[at].tiles.clone_from(&plan.tiles);
        !self.world.get::<TileWorks>().is_road_begun(&plan.tiles)
    }

    pub(super) fn begin_work(&mut self, p: &StateProject, finished_by: i32) {
        let Some(ground) = self.ground else {
            return;
        };
        let kind = match p.kind {
            kind::FARMLAND => WorkKind::Farmland,
            kind::MINE => WorkKind::Mine,
            kind::HARBOR => WorkKind::Harbour,
            _ => {
                let way = || self.plan_of(p).map_or(WorkKind::Paving, |plan| plan.kind);
                p.building().unwrap_or_else(way)
            }
        };
        let ends = (p.node, if p.to < 0 { p.node } else { p.to });
        let holder = WorkHolder::Nation(p.nation);
        let work = ground.work(kind, p.tiles.clone(), holder, ends, finished_by);
        open_site(self.world, self.services, work);
    }

    /// The week a begun project was built; `None` before that.
    pub(super) fn built_since(&self, p: &StateProject) -> Option<i32> {
        let mut since = p.done_turn;
        if self.ground.is_some() {
            let works = self.world.get::<TileWorks>();
            let work = works
                .find_begun(|work| p.is_of(work))
                .map(|at| works.get(at));
            if work.is_some_and(|work| !work.is_ready(self.turn)) {
                return None;
            }
            since = work.map_or(since, |work| work.finished_by);
        }
        (p.done_turn >= 0 && self.turn >= since).then_some(since)
    }

    /// K-j. Without tiles nothing is built of material.
    pub(super) fn can_supply(&self, place: i32, kind: WorkKind) -> bool {
        self.ground.is_none() || can_supply(self.world, self.services, place, kind)
    }

    pub(super) fn finish_work(&mut self, p: &StateProject, facility: Option<usize>) {
        if self.ground.is_some() {
            let (works, roads) = self.world.get2_mut::<TileWorks, TileRoads>();
            if let Some(at) = works.find_begun(|work| p.is_of(work)) {
                // Paving can remove old stretches, so the index is only valid before finish.
                works.get_mut(at).facility = facility.map_or(-1, |f| f as i32);
                works.finish(at, roads);
            }
        }
        if let Some(kind) = p.building() {
            let (kind, place, turn) = (kind as u8, p.node, self.turn);
            self.events.publish(BuildingFinished { kind, place, turn });
        }
    }

    /// A site under way is only given up by `agents.sites`, with its orders.
    pub(super) fn give_up_work(&mut self, p: &StateProject) {
        if p.kind == kind::FARMLAND {
            plots::hold_farm(self.world, p.node, &p.tiles, false);
        }
        if self.ground.is_some() {
            let turn = self.turn;
            let works = self.world.get_mut::<TileWorks>();
            if let Some(at) = works.find_begun(|work| p.is_of(work) && work.is_ready(turn)) {
                works.give_up(at);
            }
        }
    }
}
