//! Data loading: CSV tables and data sources.
#![deny(clippy::float_arithmetic)]

pub mod buildings;
pub mod config;
pub mod csv;
pub mod database;
pub mod defs;
mod enum_names;
mod era_scales;
mod era_span;
pub mod error;
pub mod food_groups;
mod goods_tags;
pub mod harvest;
pub mod history_events;
pub mod map;
pub mod money;
#[cfg(feature = "parity")]
mod parity_defs;
pub mod research;
pub mod source;
mod tables;
pub mod tiles;

pub use config::{LateDebt, SimulationConfig, TierCadence, WorldLevel};
pub use csv::{try_parse_enum_name, CsvEnum, CsvTable};
pub use era_span::EraSpan;
pub use error::DataError;
pub use map::MapDef;
pub use source::{DataSource, FileDataSource, InMemoryDataSource, OverlaySource};
pub use tiles::{LandTiles, RoadGrade, TileMap, TileTerrain};
