//! What a host shows, for the tests of splendour. No system runs in this land.
use super::fiscal::systems_of;
use super::land::{node, LandMap};
use super::metals::set_turn;
use fes_core::{GoodId, QualityGrade};
use fes_data::defs::GoodDef;
use fes_sim::agents::splendour::{count, figure, Host, Row, Splendour};
use fes_sim::economy::treasure::{keep, Holder};
use fes_sim::{Simulation, WorldState};

pub const QUARTER_END: i32 = 12;

pub struct Show {
    pub sim: Simulation,
}

impl Show {
    pub fn new() -> Self {
        Self::with(&[])
    }

    pub fn with(rows: &[&str]) -> Self {
        let sim = systems_of(&LandMap::new(rows), &[]);
        Self { sim }
    }

    pub fn at(&self, place: &str) -> i32 {
        node(&self.sim, place)
    }

    pub fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    pub fn good(&self, key: &str, grade: QualityGrade) -> &GoodDef {
        let db = &self.sim.context().services.database;
        db.good(db.try_get_good(key, grade).expect(key))
    }

    /// `host` uses up what it bought, without a seal.
    pub fn buys(&mut self, host: Host, key: &str, grade: QualityGrade, units: i64) {
        let GoodId(good) = self.good(key, grade).id;
        let ctx = self.sim.context_mut();
        let db = &ctx.services.database;
        count(&mut ctx.world, db, host, good, units, false);
    }

    /// Joins the holder's treasure; returns its worth at base prices.
    pub fn keeps(&mut self, holder: Holder, key: &str, grade: QualityGrade, units: i64) -> i64 {
        let good = self.good(key, grade);
        let (item, price) = (good.id.0, i64::from(good.base_price));
        keep(self.world(), holder, item, units);
        units * price
    }

    pub fn row(&self, host: Host) -> Row {
        self.sim.world().get::<Splendour>().row(host)
    }

    pub fn row_mut(&mut self, host: Host) -> &mut Row {
        self.world().get_mut::<Splendour>().row_mut(host)
    }

    pub fn figure(&self, host: Host) -> i64 {
        let ctx = self.sim.context();
        figure(&ctx.world, &ctx.services, host)
    }

    pub fn step(&mut self, weeks: i32) {
        for _ in 0..weeks {
            self.sim.step().unwrap();
        }
    }

    /// Plays the last week of a quarter.
    pub fn close(&mut self) {
        set_turn(&mut self.sim, QUARTER_END);
        self.step(1);
    }
}
