//! The temple, wall or checkpoint that a state would build this year, by the type of its king
//! (building race design BC5). It stands beside the older kinds in the year's plan.
use super::*;
use crate::agents::buildings::may_stand;
use crate::agents::discontent::Discontent;
use crate::agents::local_rule::lists::{finished_last, soonest, year_ago, Candidate};
use crate::agents::local_rule::roads_between;
use crate::agents::local_rule::toll::territory_of;
use crate::agents::road_works::project_of;
use crate::agents::NobleState;
use crate::world::WorkHolder;
use std::cmp::Reverse;

impl Planner<'_> {
    /// The project and its score, in thousandths like those of the older kinds: how discontent its
    /// city is, how much of its price a year brings back, or that of a road for what a king copies.
    pub(super) fn building(&self, nation: i32, king: Ruling) -> Option<(StateProject, i64)> {
        self.ground?;
        match king {
            Ruling::Improver => {
                let least = self.db.config.regional.discontent_answer_permille;
                let (place, tile, figure) = self.angriest(nation, WorkKind::Temple, least)?;
                Some((level(WorkKind::Temple, place, tile), figure))
            }
            Ruling::Extractor => {
                let first = soonest(self.paying(nation), &self.db.config)?;
                let project = level(first.work.kind(), first.place, first.work.tile());
                Some((project, first.payback.return_permille()))
            }
            Ruling::Matcher => {
                let project = self.copied(nation)?;
                Some((project, self.db.config.state_road_score.into()))
            }
        }
    }

    /// The city where people are most discontent, above `least`, of those that may have one more
    /// level; of two alike the lower node. With its tile and its figure.
    fn angriest(&self, nation: i32, kind: WorkKind, least: i64) -> Option<(i32, u32, i64)> {
        let figures = &self.world.try_get::<Discontent>()?.figure;
        let cities = self.cities(nation);
        let cities = cities.map(|city| (i64::from(figures[city as usize]), Reverse(city)));
        let mut angry: Vec<_> = cities.filter(|&(figure, _)| figure > least).collect();
        angry.sort_unstable();
        angry.into_iter().rev().find_map(|(figure, Reverse(city))| {
            let tile = may_stand(self.world, self.services, city, kind)?;
            Some((city, tile, figure))
        })
    }

    fn cities(&self, nation: i32) -> impl Iterator<Item = i32> + '_ {
        let nodes = self.nation_nodes(nation).iter().copied();
        nodes.filter(|&node| self.nodes.level_of(node) == WorldLevel::City)
    }

    /// A wall in each city, for the treasury's part of its tax, and a checkpoint in the king's own
    /// territory, whose toll is all the treasury's (G2).
    fn paying(&self, nation: i32) -> impl Iterator<Item = Candidate> + '_ {
        let taxes = &self.world.get::<BuildingState>().state_tax_last;
        let walls = self.cities(nation).filter_map(|city| {
            Candidate::wall(self.world, self.services, city, taxes[city as usize])
        });
        walls.chain(self.royal_post(nation))
    }

    fn royal_post(&self, nation: i32) -> Option<Candidate> {
        let nobles = self.world.get::<NobleState>();
        let king = self.banks.nation_node(self.nodes, nation);
        territory_of(self.nodes, nobles, king)?;
        let seat = nobles.seat_of(self.nodes, king)?;
        Candidate::checkpoint(self.world, self.services, seat, 1000)
    }

    /// What a neighbour nation finished last within the year, where people are most discontent.
    fn copied(&self, nation: i32) -> Option<StateProject> {
        let nation_of = |node| self.banks.nation_of(self.nodes, node);
        let mut roads = roads_between(self.routes, nation_of);
        let near = roads.remove(&nation)?;
        let by = |holder| matches!(holder, WorkHolder::Nation(other) if other != nation && near.contains(&other));
        let last = finished_last(self.world.get(), by, year_ago(self.world))?.kind;
        let (place, tile) = match last {
            WorkKind::Temple | WorkKind::Wall => {
                let (place, tile, _) = self.angriest(nation, last, -1)?;
                (place, tile)
            }
            WorkKind::Checkpoint => {
                let post = self.royal_post(nation)?;
                (post.place, post.work.tile())
            }
            _ => return None,
        };
        Some(level(last, place, tile))
    }
}

/// A project of one level that is not begun; the plan names its nation.
fn level(kind: WorkKind, node: i32, tile: u32) -> StateProject {
    StateProject {
        kind: project_of(kind).expect("a building that states plan"),
        nation: 0,
        node,
        to: -1,
        tiles: vec![tile],
        paves: false,
        def_index: -1,
        done_turn: -1,
    }
}
