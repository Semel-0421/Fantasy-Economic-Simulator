//! The stretches the world starts with, from the paving of the map file.
use super::*;
use fes_core::WorldLevel;
use std::collections::VecDeque;

impl TileGround<'_> {
    /// Connected tiles of one grade between two cities are one stretch, kept by the nation that
    /// holds them; paving that joins no two settlements is kept by nobody.
    pub fn first_stretches(&self, roads: &TileRoads) -> TileWorks {
        let mut walk = Walk {
            ground: self,
            roads,
            cities: self.cities(),
            done: vec![false; self.tiles.terrain.len()],
            joins: Vec::new(),
        };
        let mut works = TileWorks::new(self.tiles.terrain.len());
        // Cities last: a stretch that ends at a city takes its tile along.
        let (cities, between): (Vec<usize>, Vec<usize>) = (0..self.tiles.terrain.len())
            .filter(|&tile| roads.grade(tile) >= RoadGrade::Paved)
            .partition(|&tile| walk.cities[tile] >= 0);
        let starts = [between, cities].concat();
        walk.joins = walk.joining_tiles(&starts);
        for start in starts {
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
    /// The paved tiles on a way from settlement to settlement, whoever holds the rest of it.
    joins: Vec<bool>,
}

impl Walk<'_> {
    /// The tiles of the pieces that lead from a settlement to another one; cities come last in
    /// `starts`.
    fn joining_tiles(&self, starts: &[usize]) -> Vec<bool> {
        let mut joins = vec![false; self.cities.len()];
        let mut seen = joins.clone();
        let settled = |&&tile: &&usize| self.ground.tiles.node_key[tile].is_some();
        for &start in starts {
            if seen[start] {
                continue;
            }
            let piece = self.piece(start, &seen);
            let is_way = piece.iter().filter(settled).count() > 1;
            for tile in piece {
                seen[tile] |= self.cities[tile] < 0;
                joins[tile] |= is_way;
            }
        }
        joins
    }

    /// Connected paving of any grade and nation, up to the cities it ends at.
    fn piece(&self, start: usize, seen: &[bool]) -> Vec<usize> {
        let (mut piece, mut at) = (vec![start], 0);
        while let Some(&tile) = piece.get(at) {
            at += 1;
            if self.cities[tile] >= 0 && tile != start {
                continue;
            }
            let is_paved = |&t: &usize| self.roads.grade(t) >= RoadGrade::Paved;
            let near = self.ground.tiles.neighbours(tile).filter(is_paved);
            let new: Vec<usize> = near.filter(|t| !seen[*t] && !piece.contains(t)).collect();
            piece.extend(new);
        }
        piece
    }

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
            // The tile of a city on a kept way is not for a dead end beside it.
            let is_ours = |next: &usize| self.joins[start] || !self.joins[*next];
            let ours: Vec<usize> = joined.into_iter().filter(is_ours).collect();
            let new = |next: &usize| !std::mem::replace(&mut self.done[*next], true);
            open.extend(ours.into_iter().filter(new));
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
            holder: if self.joins[start] {
                WorkHolder::Nation(banks.nation_index(nodes, nation))
            } else {
                WorkHolder::Nobody
            },
            from,
            to: ends.last().copied().unwrap_or(from),
            finished_by: BEFORE_START,
            finished: true,
            condition: MAX_CONDITION,
            site: None,
            facility: -1,
            tiles,
        }
    }

    /// The neighbours of the same grade in the same nation.
    fn joined(&self, tile: usize) -> Vec<usize> {
        let of = |t: usize| (self.roads.grade(t), self.ground.holders.nation(t));
        let near = self.ground.tiles.neighbours(tile);
        near.filter(|&next| of(next) == of(tile)).collect()
    }

    /// The city whose people keep the paving: one of the nation that holds the tile, if it has any.
    fn nearest_city(&self, tile: usize) -> i32 {
        let (nodes, banks) = (self.ground.nodes, self.ground.banks);
        let home = banks.nation_index(nodes, self.ground.holders.nation(tile));
        let is_abroad = |at: usize| banks.nation_of(nodes, self.cities[at]) != home;
        let cities = (0..self.cities.len()).filter(|&at| self.cities[at] >= 0);
        let distance = |at: usize| self.ground.tiles.distance(tile, at);
        let near = cities.min_by_key(|&at| (is_abroad(at), distance(at), self.cities[at]));
        near.map_or(-1, |at| self.cities[at])
    }
}
