//! `agents.eras`: which goods are in trade (era change U1, U2). A good is unknown until a nation
//! has finished its node, known until the first unit of it is found on a shelf, and in trade from
//! the week after: only then households ask for it and its price moves. Once a year what goods
//! usually cost follows the methods in use (P1).
use super::columns::{read_col, read_list, write_col};
use super::order_system::made_goods;
use super::research::Research;
use super::{DemandForecast, FacilityTable};
use crate::context::SimContext;
use crate::economy::{usual_prices, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::defs::GoodDef;
use std::collections::BTreeMap;

mod annual;
pub(crate) use annual::base_output;
pub use annual::{by_method, EraPosting, EraYear, MethodTotal, ResearchYear};
mod change;
mod doors;
pub(crate) mod founding;
pub(crate) mod left_behind;
mod review;
mod shares;
pub use super::production::machines::Machines;
pub(crate) use change::has_inputs_for;
pub use change::{EraCtx, MethodChange, MethodChanged, NoChange, Shut};
pub(crate) use doors::open_doors;
pub use review::MethodReviewSystem;
pub(crate) use review::{gain_of_node, Habit};
pub(crate) use shares::usual_week;
pub use shares::MethodShares;

/// Section `agents.eras`, version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeState {
    /// By base good: 1 when it is in trade.
    pub in_trade: Vec<u8>,
    /// By base good: its usual price in permille of its base price.
    pub figure: Vec<i32>,
    /// By market cell: the machines owners looked for in vain since the last forecast.
    pub wishes: BTreeMap<i32, i64>,
    pub curve: Vec<EraYear>,
    pub royalties: Vec<ResearchYear>,
}

impl TradeState {
    /// The goods of the era in use and of those before it. One made to order needs a type that
    /// makes it, since it never stands on a shelf first.
    pub fn at_start(db: &GameDatabase) -> Self {
        let made = made_goods(db, db.era());
        let grades = db.goods.chunks(QualityGrade::COUNT);
        let open = |grades: &[GoodDef]| {
            let good = &grades[0];
            let is_made = || grades.iter().any(|g| made[g.id.0 as usize]);
            good.era <= db.era() && (!good.traits.made_to_order || is_made())
        };
        Self {
            in_trade: grades.map(|grades| u8::from(open(grades))).collect(),
            figure: usual_prices::at_start(db),
            wishes: BTreeMap::new(),
            curve: Vec::new(),
            royalties: Vec::new(),
        }
    }

    pub(crate) fn valid_cells(&self, cells: usize) -> bool {
        let is_cell = |&cell: &i32| usize::try_from(cell).is_ok_and(|cell| cell < cells);
        self.wishes.keys().all(is_cell)
    }
}

impl Component for TradeState {
    fn key(&self) -> &'static str {
        "agents.eras"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.in_trade);
        write_col(w, &self.figure);
        write_col(w, &self.wishes.keys().copied().collect::<Vec<_>>());
        write_col(w, &self.wishes.values().copied().collect::<Vec<_>>());
        write_col(w, &self.curve);
        write_col(w, &self.royalties);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.in_trade)?;
        read_col(r, &mut self.figure)?;
        let (mut cells, mut units) = (Vec::new(), Vec::new());
        read_list(r, &mut cells)?;
        read_list(r, &mut units)?;
        read_list(r, &mut self.curve)?;
        read_list(r, &mut self.royalties)?;
        let valid = self.in_trade.iter().all(|&open| open <= 1)
            && self.figure.iter().all(|&f| f > 0)
            && cells.len() == units.len()
            && cells.windows(2).all(|pair| pair[0] < pair[1])
            && units.iter().all(|&wished| wished > 0);
        self.wishes = cells.into_iter().zip(units).collect();
        valid.then_some(()).ok_or(IoError::InvalidLength)
    }
}

/// Refuses a save whose figures, plans or methods the definitions do not know.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let (world, db) = (&ctx.world, &*ctx.services.database);
    let trade = world.try_get::<TradeState>();
    let forecast = world.try_get::<DemandForecast>();
    let facilities = world.try_get::<FacilityTable>();
    let what = if trade.is_some_and(|t| !usual_prices::figures_are_sound(&t.figure, db)) {
        "cost figure of a good"
    } else if trade.is_some_and(|t| !t.valid_years(ctx)) {
        "annual workshop or royalty figures"
    } else if forecast.is_some_and(|f| !f.rows_are_sound(db.recipes.len())) {
        "plan of a recipe"
    } else if facilities.is_some_and(|table| !table.methods_are_sound(db, ctx.turn())) {
        "method of a workshop"
    } else {
        return Ok(());
    };
    Err(SimError::Invalid(format!("invalid saved {what}")))
}

/// Whether the world knows the good: it is in trade, or some nation can make it.
pub fn is_known(world: &WorldState, db: &GameDatabase, good: &GoodDef) -> bool {
    let found_out = || match db.tech_of_good(good.id.base_index()) {
        Some(tech) => world.get::<Research>().tree.somewhere(tech),
        None => good.era <= db.era(),
    };
    world.get::<MarketStore>().good_in_trade[good.id.0 as usize] != 0 || found_out()
}

pub struct EraSystem;

impl System for EraSystem {
    fn id(&self) -> &'static str {
        "agents.eras"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        sim_order::LATE + 13
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if ctx.clock().is_new_year() && ctx.turn() > 0 {
            annual::record(ctx);
            usual_prices::close_year(&mut ctx.world, &ctx.services.database);
        }
        let db = &ctx.services.database;
        open_doors(&mut ctx.world, db);
        if db.last_era() > 1 {
            left_behind::close_due(ctx);
        }
        Ok(())
    }
}
