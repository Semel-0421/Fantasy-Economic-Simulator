//! Worlds with seasonal farms.
use fes_data::database::GameDatabase;
use fes_data::MapDef;
use fes_sim::agents::FacilityTable;
use fes_sim::seasons::calendar::Calendar;
use fes_sim::seasons::crops::{SeasonNow, StandingCrops};
use fes_sim::{SimError, Simulation, SimulationBuilder};

/// A shipped data set (`free`, `fullscale`) as it stands.
pub fn database(set: &str) -> (GameDatabase, MapDef) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let source = fes_data::FileDataSource::new(root.join(set));
    let db = GameDatabase::load(&source).expect("database");
    (db, MapDef::load(&source).expect("map"))
}

pub fn build((db, map): (GameDatabase, MapDef)) -> Result<Simulation, SimError> {
    SimulationBuilder::new(db, map, 42)
        .with_default_modules()?
        .build()
}

/// The free set's seed state, without its prehistory.
pub fn seed_data() -> (GameDatabase, MapDef) {
    let (mut db, map) = database("free");
    db.config.world_prehistory_weeks = 0;
    (db, map)
}

/// The seed state with its farms of one type.
pub struct Farmland {
    pub sim: Simulation,
    pub farms: Vec<usize>,
}

impl Farmland {
    pub fn new(key: &str) -> Self {
        Self::of(build(seed_data()).expect("a start that fits"), key)
    }

    pub fn of(sim: Simulation, key: &str) -> Self {
        let table = sim.world().get::<FacilityTable>();
        let defs = &sim.context().services.database.facilities;
        let farms = (0..table.count())
            .filter(|&f| defs[table.def_index[f] as usize].key == key && table.group[f] >= 0)
            .collect();
        Self { sim, farms }
    }

    pub fn crops(&self) -> &StandingCrops {
        self.sim.world().get()
    }

    pub fn table(&mut self) -> &mut FacilityTable {
        self.sim.context_mut().world.get_mut()
    }

    /// What farm `f` has still to bring in, and what grows for its next harvest.
    pub fn left(&self, f: usize) -> i64 {
        self.crops()
            .lines(f)
            .iter()
            .map(|line| line.target - line.taken)
            .sum()
    }

    pub fn growing(&self, f: usize) -> i64 {
        self.crops().lines(f).iter().map(|line| line.growing).sum()
    }

    /// The harvest farm `f` is at in the week about to run.
    pub fn season(&self, f: usize) -> SeasonNow {
        let ctx = self.sim.context();
        let db = &ctx.services.database;
        let table = ctx.world.get::<FacilityTable>();
        let recipe = &db.recipes[db.facilities[table.def_index[f] as usize]
            .method(db.era())
            .recipe];
        let good = recipe.outputs[0].good.base_index();
        let calendar = ctx.services.get::<Calendar>();
        SeasonNow::at(calendar, table.node[f], good, ctx.turn()).expect("a seasonal farm")
    }

    pub fn step(&mut self, weeks: i32) {
        for _ in 0..weeks {
            self.sim.step().expect("step");
        }
    }

    /// Steps to a week of a season begun in this run with part of farm `f`'s harvest in.
    pub fn until_mid_season(&mut self, f: usize) {
        for _ in 0..120 {
            let lines = self.crops().lines(f).iter();
            if self.sim.turn() > 8 && lines.clone().any(|l| l.taken > 0 && l.target > l.taken) {
                return;
            }
            self.step(1);
        }
        panic!("no season");
    }
}
