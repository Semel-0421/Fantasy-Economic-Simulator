//! Sample-world helpers shared by the merchant tests (C# `TestWorlds`).
// Kept: each integration test binary includes this module and uses only some of its helpers.
#![allow(dead_code)]
use fes_core::testing::{flat_free_data_dir, written_roads_data_dir};
use fes_data::database::{GameDatabase, CONFIG_FILE};
use fes_data::{DataError, DataSource, FileDataSource, MapDef};
use fes_sim::agents::facilities::FacilityTable;
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, SimulationBuilder};
use std::path::PathBuf;

mod guilds;
#[allow(unused_imports)]
pub use guilds::open_guilds;
mod market_offer;
#[allow(unused_imports)]
pub use market_offer::{
    clear_market_cell, market_seller, overfill_with_another_grade, set_market_offer,
    set_owner_offer,
};
pub mod bank_kit;
pub mod banks;
pub mod coinage;
pub mod companies;
pub mod credibility;
pub mod crisis;
pub mod eras;
pub mod fiscal;
pub mod future;
pub mod land;
pub mod metals;
pub mod on_tiles;
pub mod opening_ledger;
pub mod place;
pub mod pressed;
pub mod price_gap;
pub mod research;
pub mod seasons;
pub mod shared_world;
pub mod sovereign_lots;
pub mod splendour;
pub mod trade_market;
pub mod trails;

/// The open facilities that are the only one of their kind in their place: the row, and the key a
/// scenario file names it by.
pub fn named_facilities(sim: &Simulation) -> Vec<(usize, String)> {
    let ctx = sim.context();
    let table = ctx.world.get::<FacilityTable>();
    let same = |a: usize, b: usize| {
        (table.node[a], table.def_index[a]) == (table.node[b], table.def_index[b])
    };
    let open = || (0..table.count()).filter(|&row| table.level[row] > 0);
    open()
        .filter(|&row| open().filter(|&other| same(row, other)).count() == 1)
        .map(|row| {
            let node = ctx.services.get::<NodeTable>().key_of(table.node[row]);
            let kind = &ctx.services.database.facilities[table.def_index[row] as usize].key;
            (row, format!(r#"(node: "{node}", kind: "{kind}")"#))
        })
        .collect()
}

/// The shipped free-mode data with the living start off: small-map tests keep the flat start.
pub fn data_dir() -> PathBuf {
    flat_free_data_dir()
}

/// The shipped data with `config.csv` replaced.
pub struct Sample {
    inner: FileDataSource,
    config: String,
}

impl DataSource for Sample {
    fn exists(&self, name: &str) -> bool {
        self.inner.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        if name == CONFIG_FILE {
            Ok(self.config.clone())
        } else {
            self.inner.read_text(name)
        }
    }
}

/// C# `TestWorlds.SampleConfig`: the shipped config with these `key,value` rows replaced.
pub fn sample_config(lines: &[&str]) -> Sample {
    flat_config(data_dir(), lines)
}

/// `sample_config` over the sample map `fixtures/written_roads`: for rules of written land routes
/// and trails, and for scenes that need the places of that map.
pub fn written_roads_config(lines: &[&str]) -> Sample {
    flat_config(written_roads_data_dir(), lines)
}

fn flat_config(dir: PathBuf, lines: &[&str]) -> Sample {
    let inner = FileDataSource::new(dir);
    let base = inner.read_text(CONFIG_FILE).expect("config.csv");
    // Small-map unit tests keep the flat start (living-start spec 7.1) unless they ask for the
    // living start with their own `world.sized_start` or `world.prehistory_weeks` row.
    let mut all: Vec<&str> = ["world.sized_start,0", "world.prehistory_weeks,0"]
        .into_iter()
        .filter(|row| {
            let key = row.split(',').next().unwrap_or("");
            !lines.iter().any(|l| l.split(',').next() == Some(key))
        })
        .collect();
    all.extend_from_slice(lines);
    with_rows(inner, &base, &all)
}

/// The shipped free data as the game starts it, with these `key,value` rows replaced.
pub fn free_config(lines: &[&str]) -> Sample {
    let inner = FileDataSource::new(fes_core::testing::free_data_dir());
    let base = inner.read_text(CONFIG_FILE).expect("config.csv");
    with_rows(inner, &base, lines)
}

fn with_rows(inner: FileDataSource, base: &str, lines: &[&str]) -> Sample {
    let mut kept: Vec<&str> = base.lines().collect();
    for line in lines {
        let prefix = format!("{},", line.split(',').next().unwrap_or(""));
        kept.retain(|l| !l.starts_with(&prefix));
    }
    let mut config = kept.join("\n").trim_end().to_string();
    for line in lines {
        config.push('\n');
        config.push_str(line);
    }
    config.push('\n');
    Sample { inner, config }
}

/// C# `TestWorlds.SampleWith(ConfigFile, text)`: the whole config replaced by `text`.
pub fn sample_with_config(text: &str) -> Sample {
    Sample {
        inner: FileDataSource::new(data_dir()),
        config: text.to_string(),
    }
}

pub fn build(source: &dyn DataSource, seed: u64) -> Simulation {
    SimulationBuilder::from_data(source, seed)
        .expect("builder")
        .build()
        .expect("build")
}

/// C# `TestWorlds.BuildSample`.
pub fn build_sample(lines: &[&str]) -> Simulation {
    build(&sample_config(lines), 42)
}

/// Whether NPC merchant row `a` trades for itself: no trading company or carrier has it.
pub fn on_own_account(world: &fes_sim::WorldState, a: usize) -> bool {
    use fes_sim::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
    use fes_sim::agents::{facilities::OWNER_NPC, AgentTable, GroupTable};
    let agents = world.get::<AgentTable>();
    let kind = world.get::<GroupTable>().kind.get(agents.group[a] as usize);
    agents.owner[a] == OWNER_NPC && !matches!(kind, Some(&(KIND_TRADING_COMPANY | KIND_CARRIER)))
}

/// `build_sample` over the map of `written_roads_config`.
pub fn build_written_roads(lines: &[&str]) -> Simulation {
    build(&written_roads_config(lines), 42)
}

/// `build_sample` with goods that never spoil.
pub fn build_unspoiled(lines: &[&str]) -> Simulation {
    let source = sample_config(lines);
    let mut db = GameDatabase::load(&source).expect("database");
    fes_sim::testing::stop_spoilage(&mut db);
    let map = MapDef::load(&source).expect("map");
    SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .expect("modules")
        .build()
        .expect("build")
}

/// C# `MoneyLedger.ContinentMoney(sim.World, continent)`.
pub fn continent_money(sim: &Simulation, continent: usize) -> i64 {
    fes_sim::agents::seeding::continent_money(
        sim.world(),
        sim.context().services.get::<fes_sim::world::NodeTable>(),
        continent,
    )
}

/// The continent count of the built world.
pub fn continent_count(sim: &Simulation) -> usize {
    sim.world()
        .get::<fes_sim::economy::CurrencyState>()
        .continent_count()
}

/// Every continent's money equals its coin supply (the C# keep-the-coins asserts).
pub fn assert_conserved(sim: &Simulation, what: &str) {
    let supply = sim
        .world()
        .get::<fes_sim::economy::CurrencyState>()
        .coin_supply
        .clone();
    for (c, expected) in supply.iter().enumerate() {
        assert_eq!(*expected, continent_money(sim, c), "{what}, continent {c}");
    }
}

/// Saves and loads the simulation; the loaded one has the same world hash.
pub fn assert_saved_and_loaded(sim: &Simulation) {
    assert_eq!(sim.world_hash(), saved_and_loaded(sim).world_hash());
}

pub fn saved_and_loaded(sim: &Simulation) -> Simulation {
    let services = &sim.context().services;
    let (database, map) = (&services.database, &services.map);
    Simulation::load((**database).clone(), (**map).clone(), &sim.save()).expect("load")
}

/// Every merchant group is out of the automated trade (tests of the board alone).
pub fn quiet_merchants(sim: &mut Simulation) {
    let agents = sim
        .context_mut()
        .world
        .get_mut::<fes_sim::agents::AgentTable>();
    agents
        .mode
        .fill(fes_sim::agents::facilities::MODE_AUTOMATED + 1);
}

/// Per continent, money less coin supply: the coins the staging handed out, which play must keep.
pub fn coin_gap(sim: &Simulation) -> Vec<i64> {
    let supply = &sim
        .world()
        .get::<fes_sim::economy::CurrencyState>()
        .coin_supply;
    let gap = |(c, coins): (usize, &i64)| continent_money(sim, c) - coins;
    supply.iter().enumerate().map(gap).collect()
}

/// A debt of a merchant row for its own upkeep, `age` weeks old.
#[allow(dead_code)]
pub fn owe_upkeep(sim: &mut Simulation, row: usize, age: i32, outstanding: i64) {
    use fes_sim::agents::intermediation::{Debt, DebtKind};
    use fes_sim::agents::{AgentTable, ContractTable};
    use fes_sim::stats::Account;
    let home = sim.world().get::<AgentTable>().home[row];
    let nodes = sim.context().services.get::<fes_sim::world::NodeTable>();
    let debt = Debt {
        debtor: Account::Merchant(row as i32),
        creditor: Account::Households(Account::Households(home).node(sim.world())),
        currency: fes_sim::world::node_currency(nodes, home),
        kind: DebtKind::OwnUpkeep,
        accrual_turn: sim.context().turn() - age,
        row: Some(row as i32),
        outstanding,
    };
    let table = sim.context_mut().world.get_mut::<ContractTable>();
    table.intermediation.debts.push(debt);
}
