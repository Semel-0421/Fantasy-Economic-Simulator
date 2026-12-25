//! Technical health of a long run: one tagged CSV line for each thing watched, written as the run
//! goes, so that a run that stops still shows how far it came.
//!
//! - `W`: the wall time of a week, in milliseconds.
//! - `C`: a continent at the end of a quarter, `N`: a nation, `R`: roads and works.
//! - `S`: units and value of the quarter's sales by kind of seller, `E`: its events by kind.
//! - `G`: the goods whose price is furthest from the base price, once a year.
//! - `X`: a check that failed (its first week and message), `L`: a save read back.
//!
//! `LONG_RUN` names the data set, the seed and the years.
//!
//! ```text
//! LONG_RUN=fullscale,1,30 cargo test --release -p fes-sim --features testing,scenario \
//!     --test integration long_run_report:: -- --ignored --nocapture
//! ```
use crate::common;

use fes_data::defs::GoodDef;
use fes_data::tiles::RoadGrade;
use fes_data::FileDataSource;
use fes_sim::agents::credit_system::state_debt;
use fes_sim::agents::{AgentTable, BankState, FacilityTable, PurseState};
use fes_sim::context::SimContext;
use fes_sim::economy::{CurrencyState, HouseholdState, MarketStore};
use fes_sim::error::SimError;
use fes_sim::module::{Module, SimBuilder};
use fes_sim::pipeline::{sim_order, SimPhase, System};
use fes_sim::seasons::sold_out::WeekDemand;
use fes_sim::world::{NodeTable, TileRoads, TileWorks, WorkHolder};
use fes_sim::{views, SimEventRecord, Simulation, SimulationBuilder};
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const QUARTER: i32 = 13;
const YEAR: i32 = 52;
const STAPLES: [&str; 4] = ["grain", "flour", "bread", "porridge"];

type Check = (&'static str, i32, fn(&Simulation, &str));

/// Each check, and every how many weeks it runs.
const CHECKS: [Check; 7] = [
    ("conserved", 1, common::assert_conserved),
    ("ledger", 1, common::coinage::assert_ledger_matches_supply),
    ("hoards", 1, common::credibility::assert_hoard_identity),
    ("full_reserve", 1, common::banks::assert_full_reserve),
    (
        "supply",
        QUARTER,
        common::credibility::assert_supply_accounts,
    ),
    ("metal", QUARTER, common::coinage::assert_metal_identity),
    ("physical", YEAR, common::metals::assert_physical_balance),
];

/// Units and value sold, by the kind of the seller's account.
type Sales = BTreeMap<String, (i64, i64)>;

/// The name of an enum's variant from its debug text.
fn variant(value: &impl std::fmt::Debug) -> String {
    let text = format!("{value:?}");
    let end = text.find(|c: char| !c.is_alphanumeric());
    text[..end.unwrap_or(text.len())].to_string()
}

/// Reads the week's sales before a quarter's close clears the journal.
struct WeeklySales(Arc<Mutex<Sales>>);

impl System for WeeklySales {
    fn id(&self) -> &'static str {
        "report.weekly_sales"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Cleanup
    }

    fn order(&self) -> i32 {
        sim_order::LATE
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let turn = ctx.turn();
        let goods = ctx.world.journal.goods().iter().rev();
        let mut sales = self.0.lock().unwrap();
        for sale in goods.take_while(|sale| sale.turn == turn) {
            let sum = sales.entry(variant(&sale.seller)).or_default();
            sum.0 += sale.qty;
            sum.1 += sale.value;
        }
        Ok(())
    }
}

struct ReportModule(Arc<Mutex<Sales>>);

impl Module for ReportModule {
    fn id(&self) -> &'static str {
        "report.sales"
    }

    fn requires(&self) -> &[&'static str] {
        &["world", "economy", "agents"]
    }

    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        b.add_system(Box::new(WeeklySales(Arc::clone(&self.0))))
    }
}

/// What a continent's markets look like at the end of a week.
#[derive(Default)]
struct Shelves {
    markets: usize,
    empty: usize,
    staples: usize,
    sold_out: usize,
    /// Sums of the logarithm of price over base price, and the cells in them.
    all: (f64, usize),
    staple: (f64, usize),
    /// Cells at ten times the base price or more, and at a tenth or less.
    dear: usize,
    cheap: usize,
}

struct Report {
    sales: Arc<Mutex<Sales>>,
    events: BTreeMap<String, usize>,
    /// The failures of each check.
    failed: BTreeMap<&'static str, usize>,
    /// Weekly sums over the quarter, by continent: merchants on the road, staples sold out.
    on_road: Vec<usize>,
    sold_out: Vec<usize>,
}

fn index(sum: (f64, usize)) -> f64 {
    (sum.0 / sum.1.max(1) as f64).exp()
}

fn base_of(good: i32) -> i32 {
    good / fes_core::QualityGrade::COUNT as i32
}

fn shelves(sim: &Simulation) -> Vec<Shelves> {
    let ctx = sim.context();
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let markets = sim.world().get::<MarketStore>();
    let demand = sim.world().get::<WeekDemand>();
    let staples = STAPLES.map(|key| {
        let good = db.try_get_good(key, fes_core::QualityGrade::Low);
        good.map(|good| base_of(good.0))
    });
    let mut all: Vec<Shelves> = Vec::new();
    all.resize_with(common::continent_count(sim), Shelves::default);
    for market in 0..markets.market_count() {
        let first = markets.market_cell_start[market] as usize;
        let cells = first..first + markets.market_cell_count[market] as usize;
        if cells.is_empty() {
            continue;
        }
        let shelf = &mut all[nodes.continent[market] as usize];
        shelf.markets += 1;
        shelf.empty += usize::from(cells.clone().all(|c| markets.shelf_units(c) == 0));
        for &staple in staples.iter().flatten() {
            let grades = cells
                .clone()
                .filter(|&c| base_of(markets.cell_good[c]) == staple);
            let grades: Vec<usize> = grades.collect();
            shelf.staples += usize::from(!grades.is_empty());
            shelf.sold_out += usize::from(demand.sold_out(markets, &grades));
        }
        for cell in cells {
            let good = markets.cell_good[cell];
            let ratio = price_ratio(markets, cell);
            shelf.all = (shelf.all.0 + ratio.ln(), shelf.all.1 + 1);
            if staples.contains(&Some(base_of(good))) {
                shelf.staple = (shelf.staple.0 + ratio.ln(), shelf.staple.1 + 1);
            }
            shelf.dear += usize::from(ratio >= 10.0);
            shelf.cheap += usize::from(ratio <= 0.1);
        }
    }
    all
}

fn price_ratio(markets: &MarketStore, cell: usize) -> f64 {
    let base = markets.good_base_price[markets.cell_good[cell] as usize];
    f64::from(markets.price[cell].max(1)) / f64::from(base.max(1))
}

/// Sums `value` of the rows by the continent of their node.
fn by_continent(sim: &Simulation, nodes_of: &[i32], value: impl Fn(usize) -> i64) -> Vec<i64> {
    let nodes = sim.context().services.get::<NodeTable>();
    let mut sums = vec![0; common::continent_count(sim)];
    for (row, &node) in nodes_of.iter().enumerate().filter(|(_, &node)| node >= 0) {
        sums[nodes.continent[node as usize] as usize] += value(row);
    }
    sums
}

impl Report {
    fn new(sales: Arc<Mutex<Sales>>, continents: usize) -> Self {
        Self {
            sales,
            events: BTreeMap::new(),
            failed: BTreeMap::new(),
            on_road: vec![0; continents],
            sold_out: vec![0; continents],
        }
    }

    fn check(&mut self, sim: &Simulation, week: i32) {
        for (name, every, check) in CHECKS {
            if week % every != 0 {
                continue;
            }
            let what = format!("week {week}");
            let Err(error) = catch_unwind(AssertUnwindSafe(|| check(sim, &what))) else {
                continue;
            };
            let count = self.failed.entry(name).or_default();
            *count += 1;
            if *count == 1 {
                let text = error.downcast_ref::<String>().cloned().unwrap_or_default();
                let text: String = text.replace('\n', " ").chars().take(400).collect();
                println!("X,{week},{name},{text}");
            }
        }
    }

    fn week(&mut self, sim: &Simulation, events: &[SimEventRecord]) {
        for event in events {
            *self.events.entry(variant(event)).or_default() += 1;
        }
        let agents = sim.world().get::<AgentTable>();
        let away = |row: usize| {
            let to = agents.destination[row];
            i64::from(to >= 0 && to != agents.node[row])
        };
        let away = by_continent(sim, &agents.node, away);
        for (sum, now) in self.on_road.iter_mut().zip(away) {
            *sum += now as usize;
        }
        for (sum, shelf) in self.sold_out.iter_mut().zip(shelves(sim)) {
            *sum += shelf.sold_out;
        }
    }

    fn quarter(&mut self, sim: &Simulation, week: i32) {
        self.continents(sim, week);
        nations(sim, week);
        roads(sim, week);
        for (seller, (units, value)) in std::mem::take(&mut *self.sales.lock().unwrap()) {
            println!("S,{week},{seller},{units},{value}");
        }
        for (kind, count) in std::mem::take(&mut self.events) {
            println!("E,{week},{kind},{count}");
        }
        self.on_road.fill(0);
        self.sold_out.fill(0);
    }

    fn continents(&self, sim: &Simulation, week: i32) {
        let world = sim.world();
        let homes = world.get::<HouseholdState>();
        let places: Vec<i32> = (0..homes.population.len() as i32).collect();
        let of_homes = |column: &[i64]| by_continent(sim, &places, |n| column[n]);
        let people = of_homes(&homes.population);
        let (wanted, met) = (
            of_homes(&homes.necessity_wanted),
            of_homes(&homes.necessity_met),
        );
        let agents = world.get::<AgentTable>();
        let merchants = by_continent(sim, &agents.node, |_| 1);
        let merchant_cash = by_continent(sim, &agents.node, |row| agents.cash[row]);
        let table = world.get::<FacilityTable>();
        let open = by_continent(sim, &table.node, |f| i64::from(table.level[f] > 0));
        let short = by_continent(sim, &table.node, |f| {
            i64::from(table.level[f] > 0 && table.cash[f] <= 0)
        });
        let supply = &world.get::<CurrencyState>().coin_supply;
        for (c, shelf) in shelves(sim).iter().enumerate() {
            println!(
                "C,{week},{c},{},{},{},{},{},{},{},{},{},{},{:.1},{:.1},{:.3},{:.3},{},{},{},{}",
                supply[c],
                common::continent_money(sim, c) - supply[c],
                people[c],
                wanted[c],
                met[c],
                merchants[c],
                merchant_cash[c],
                open[c],
                short[c],
                shelf.markets,
                self.on_road[c] as f64 / f64::from(QUARTER),
                self.sold_out[c] as f64 / f64::from(QUARTER),
                index(shelf.all),
                index(shelf.staple),
                shelf.staples,
                shelf.empty,
                shelf.dear,
                shelf.cheap,
            );
        }
    }
}

fn nations(sim: &Simulation, week: i32) {
    let world = sim.world();
    let bank = world.get::<BankState>();
    let purses = world.get::<PurseState>();
    let money = views::credibility(sim.context());
    for (n, credit) in money.nations.iter().enumerate() {
        println!(
            "N,{week},{n},{},{},{},{},{},{},{},{}",
            purses.continent_of(n),
            bank.reserve[n],
            bank.national_custody[n],
            state_debt(world, n as i32),
            u8::from(bank.debt_hold[n]),
            credit.coin.mul_int(1000),
            credit.fiscal.mul_int(1000),
            credit.fineness,
        );
    }
}

fn roads(sim: &Simulation, week: i32) {
    let Some(roads) = sim.world().try_get::<TileRoads>() else {
        return;
    };
    let graded = |grade| roads.now().iter().filter(|r| r.grade == grade).count();
    let grades = [RoadGrade::Road, RoadGrade::Paved, RoadGrade::Highway].map(graded);
    let mut works: BTreeMap<String, usize> = BTreeMap::new();
    for work in sim.world().get::<TileWorks>().iter() {
        let state = if work.finished { "done" } else { "building" };
        let lost = work.finished && work.condition == 0;
        let state = if lost { "gone" } else { state };
        let holder = match work.holder {
            WorkHolder::Nation(_) => "nation",
            WorkHolder::Player => "player",
            WorkHolder::Nobody => "nobody",
        };
        let name = format!("{:?}/{holder}/{state}", work.kind);
        *works.entry(name).or_default() += 1;
    }
    let works: Vec<String> = works.iter().map(|(k, n)| format!("{k}={n}")).collect();
    println!(
        "R,{week},{},{},{},{}",
        grades[0],
        grades[1],
        grades[2],
        works.join(" ")
    );
}

/// The ten goods whose mean price is furthest above the base price, and the ten furthest below.
fn furthest_goods(sim: &Simulation, week: i32) {
    let db = &sim.context().services.database;
    let markets = sim.world().get::<MarketStore>();
    let mut sums = vec![(0.0, 0usize); db.good_count()];
    for cell in 0..markets.cell_count() {
        let sum = &mut sums[markets.cell_good[cell] as usize];
        *sum = (sum.0 + price_ratio(markets, cell).ln(), sum.1 + 1);
    }
    let mut goods: Vec<(f64, usize)> = sums
        .into_iter()
        .enumerate()
        .filter(|(_, sum)| sum.1 > 0)
        .map(|(good, sum)| (index(sum), good))
        .collect();
    goods.sort_by(|a, b| a.0.total_cmp(&b.0));
    let count = goods.len();
    let ends = goods
        .iter()
        .take(10)
        .chain(&goods[count.saturating_sub(10)..]);
    for &(ratio, good) in ends {
        let def: &GoodDef = &db.goods[good];
        println!("G,{week},{},{ratio:.3}", def.key());
    }
}

fn save_and_load(sim: &Simulation, week: i32) {
    let services = &sim.context().services;
    let bytes = sim.save();
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let same = match Simulation::load(db, map, &bytes) {
        Ok(loaded) => format!("same={}", loaded.world_hash() == sim.world_hash()),
        Err(error) => format!("error={error}"),
    };
    println!("L,{week},{},{same}", bytes.len());
}

/// The most memory the process has held, as the system tells it.
fn peak_memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|line| line.starts_with("VmHWM"));
    line.map_or(String::new(), |line| line.replace(['\t', ' '], ""))
}

fn run(data: PathBuf, seed: u64, years: i32) -> Result<(), SimError> {
    let sales = Arc::default();
    let began = Instant::now();
    let mut sim = SimulationBuilder::from_data(&FileDataSource::new(data), seed)?
        .add_module(Box::new(ReportModule(Arc::clone(&sales))))?
        .build()?;
    println!(
        "# built in {:.1} s, turn {}",
        began.elapsed().as_secs_f64(),
        sim.turn()
    );
    sales.lock().unwrap().clear();
    let mut report = Report::new(sales, common::continent_count(&sim));
    report.check(&sim, 0);
    report.quarter(&sim, 0);
    for week in 1..=years * YEAR {
        let began = Instant::now();
        let turn = sim.step()?;
        println!("W,{week},{}", began.elapsed().as_millis());
        report.week(&sim, &turn.events);
        report.check(&sim, week);
        if week % QUARTER == 0 {
            report.quarter(&sim, week);
        }
        if week % YEAR == 0 {
            furthest_goods(&sim, week);
        }
        if week % (10 * YEAR) == 0 {
            save_and_load(&sim, week);
            println!("# {} at week {week}", peak_memory());
        }
    }
    println!("# failed checks: {:?}", report.failed);
    println!("# finished in {:.0} s", began.elapsed().as_secs_f64());
    Ok(())
}

#[test]
#[ignore = "manual study: runs for hours"]
fn long_run() {
    let wanted = std::env::var("LONG_RUN").unwrap_or_else(|_| "fullscale,1,10".into());
    let parts: Vec<&str> = wanted.split(',').collect();
    let [set, seed, years] = parts[..] else {
        panic!("LONG_RUN is set,seed,years");
    };
    let data = PathBuf::from("../../data").join(set);
    let (seed, years) = (seed.parse().expect("seed"), years.parse().expect("years"));
    run(data, seed, years).expect("the run stopped");
}
