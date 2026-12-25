//! The stretches the world starts with, from the paving of the map file.
use super::*;
use fes_core::WorldLevel;
use std::collections::VecDeque;

impl TileGround<'_> {
    /// Connected tiles of one grade between two cities are one stretch, kept by the nation that
    /// holds them.
    pub fn first_stretches(&self, roads: &TileRoads) -> TileWorks {
        let mut walk = Walk {
            ground: self,
            roads,
            cities: self.cities(),
            done: vec![false; self.tiles.terrain.len()],
        };
        let mut works = TileWorks::new(self.tiles.terrain.len());
        // Cities last: a stretch that ends at a city takes its tile along.
        let (cities, between): (Vec<usize>, Vec<usize>) = (0..self.tiles.terrain.len())
            .filter(|&tile| roads.grade(tile) >= RoadGrade::Paved)
            .partition(|&tile| walk.cities[tile] >= 0);
        for start in between.into_iter().chain(cities) {
            if !walk.done[start] {
                works.begin(walk.stretch(start));
            }
        }
        works
    }

    /// The city on each tile, or -1.
    fn cities(&self) -> Vec<i32> {
        let city = |key: &Option<String>| {
            let node = self.nodes.try_find(key.as_deref()?)?;
            (self.nodes.level_of(node.0) == WorldLevel::City).then_some(node.0)
        };
        let keys = self.tiles.node_key.iter();
        keys.map(|key| city(key).unwrap_or(-1)).collect()
    }
}

struct Walk<'a> {
    ground: &'a TileGround<'a>,
    roads: &'a TileRoads,
    cities: Vec<i32>,
    done: Vec<bool>,
}

impl Walk<'_> {
    fn stretch(&mut self, start: usize) -> Work {
        let mut open = VecDeque::from([start]);
        let (mut tiles, mut ends) = (Vec::new(), BTreeSet::new());
        self.done[start] = true;
        while let Some(tile) = open.pop_front() {
            tiles.push(tile as u32);
            ends.insert(self.cities[tile]);
            // A stretch goes up to a city, not through it.
            let joined = if self.cities[tile] < 0 {
                self.joined(tile)
            } else {
                Vec::new()
            };
            ends.extend(joined.iter().map(|&next| self.cities[next]));
            let new = |next: &usize| !std::mem::replace(&mut self.done[*next], true);
            open.extend(joined.into_iter().filter(new));
        }
        ends.remove(&-1);
        let from = ends.first().copied();
        let from = from.unwrap_or_else(|| self.nearest_city(start));
        let nation = self.ground.holders.nation(start);
        let (nodes, banks) = (self.ground.nodes, self.ground.banks);
        Work {
            kind: match self.roads.grade(start) {
                RoadGrade::Highway => WorkKind::Highway,
                _ => WorkKind::Paving,
            },
            granted_by: self.ground.grantors(&tiles),
            holder: WorkHolder::Nation(banks.nation_index(nodes, nation)),
            from,
            to: ends.last().copied().unwrap_or(from),
            finished_by: BEFORE_START,
            finished: true,
            condition: MAX_CONDITION,
            tiles,
        }
    }

    /// The neighbours of the same grade in the same nation.
    fn joined(&self, tile: usize) -> Vec<usize> {
        let of = |t: usize| (self.roads.grade(t), self.ground.holders.nation(t));
        let near = self.ground.tiles.neighbours(tile);
        near.filter(|&next| of(next) == of(tile)).collect()
    }

    fn nearest_city(&self, tile: usize) -> i32 {
        let cities = (0..self.cities.len()).filter(|&at| self.cities[at] >= 0);
        let distance = |at: usize| self.ground.tiles.distance(tile, at);
        let near = cities.min_by_key(|&at| (distance(at), self.cities[at]));
        near.map_or(-1, |at| self.cities[at])
    }
}
