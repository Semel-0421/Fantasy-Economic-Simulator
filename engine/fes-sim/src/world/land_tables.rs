//! The route tables of a set whose tiles hold the roads: costs, routes and distances, at the start,
//! after a load and when a road has changed (tile territory, spec 7.3).
use super::entries::{EntrySource, LandEntries, SettlementLand};
use super::extras::RegionDanger;
use super::gates::Levy;
use super::nodes::NodeTable;
use super::road_distance::{RoadDistances, DEFAULT_MAX_TURNS};
use super::routes::{water_routes, RouteTable};
use super::tile_costs::{Rates, TileCosts, WayCost};
use super::tiles::{TileHolders, TileRoad};
use crate::context::Services;
use crate::error::SimError;
use fes_core::WorldLevel;
use fes_data::{MapDef, RoadGrade, SimulationConfig, TileMap};

/// What the tables are built from and no road changes.
pub struct LandSource<'a> {
    pub map: &'a MapDef,
    pub tiles: &'a TileMap,
    pub nodes: &'a NodeTable,
    pub config: &'a SimulationConfig,
    pub holders: &'a TileHolders,
    pub land: &'a SettlementLand,
    pub danger: &'a RegionDanger,
}

pub struct LandTables {
    pub costs: TileCosts,
    pub routes: RouteTable,
}

impl LandTables {
    /// The slow part of a build; the caller puts it beside the routes.
    pub fn distances(&self, nodes: &NodeTable) -> RoadDistances {
        RoadDistances::build(nodes, &self.routes, DEFAULT_MAX_TURNS)
    }
}

impl<'a> LandSource<'a> {
    pub fn of(services: &'a Services) -> Result<Self, SimError> {
        let tiles = services.map.tiles.as_ref();
        Ok(Self {
            map: &services.map,
            tiles: tiles.ok_or_else(|| SimError::Invalid("The map has no tiles.".into()))?,
            nodes: services.get(),
            config: &services.database.config,
            holders: services.get(),
            land: services.get(),
            danger: services.get(),
        })
    }

    /// The water routes of the map data, then the land entries over `roads` past the tiles that
    /// checkpoints watch.
    pub fn build(&self, roads: &[TileRoad], watched: &[bool]) -> Result<LandTables, SimError> {
        let ground = (roads, watched);
        let costs = TileCosts::new(self.tiles, ground, self.holders, self.danger, self.config);
        let entries = EntrySource {
            tiles: self.tiles,
            nodes: self.nodes,
            holders: self.holders,
            land: self.land,
            costs: &costs,
            config: self.config,
        }
        .entries()?;
        let mut routes = water_routes(self.map, self.nodes, self.config)?;
        let water_danger = (0..routes.count()).map(|r| self.voyage_danger(&routes, r));
        let landings = routes.to.iter().map(|&to| Levy::of_landing(self.nodes, to));
        let ways = entries.iter().map(|way| Levy::of_way(self.nodes, way));
        let land = LandEntries {
            first_route: routes.count(),
            water_danger: water_danger.collect(),
            levies: landings.chain(ways).collect(),
            entries,
        };
        routes.push_land(land, self.nodes.count());
        Ok(LandTables { costs, routes })
    }

    /// What a way would cost with these of its tiles paved.
    pub fn paved_way(&self, costs: &TileCosts, way: &[u32], paved: &[u32]) -> Option<WayCost> {
        let road = TileRoad::new(RoadGrade::Paved);
        let rates = Rates {
            config: self.config,
        };
        costs.way_with(way, |tile| {
            let factor = self.danger.of(self.holders.region(tile));
            let is_paved = paved.contains(&(tile as u32));
            let tile = (tile, costs.watched()[tile]);
            is_paved.then(|| rates.on(self.tiles, tile, road, factor))?
        })
    }

    fn voyage_danger(&self, routes: &RouteTable, route: usize) -> i64 {
        let region = self.nodes.ancestor_at(routes.to[route], WorldLevel::Region);
        self.danger
            .on(self.config, routes.terrain[route] as usize, region)
    }
}
