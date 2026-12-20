//! Plan 4b baseline report (4b Task 0): one table per seed and continent, one row per calendar year,
//! read from existing state only. Amounts are in the continent's own coin. Coin supply is the
//! counter that only minting raises; growth is its change over the year. Inflation is the
//! continent's published inflation, in permille. Wallets are each nation's `BankReserve` at the
//! year's end. The columns 4b Task 4 fills (path target, gap, bullion, coins by issuer) print 0.
//! The weeks before the player arrives count toward year 0.
//!
//! ```text
//! cargo run --release --example coinage_report -- --data ../data/free --seeds 1,2,3 --years 30
//! ```
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::{BankState, FinanceState, PurseState};
use fes_sim::economy::CurrencyState;
use fes_sim::{SimError, Simulation, SimulationBuilder};
use std::path::PathBuf;

const WEEKS_PER_YEAR: i32 = 52;

struct Args {
    data: PathBuf,
    seeds: Vec<u64>,
    years: i32,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        data: PathBuf::from("../data/free"),
        seeds: vec![1, 2, 3],
        years: 30,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--data" => args.data = PathBuf::from(value),
            "--seeds" => {
                args.seeds = value
                    .split(',')
                    .map(|s| s.trim().parse().map_err(|_| format!("bad seed {s}")))
                    .collect::<Result<_, _>>()?;
            }
            "--years" => args.years = value.parse().map_err(|_| format!("bad years {value}"))?,
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(args)
}

/// One continent at the end of one year.
#[derive(Default, Clone)]
struct YearRow {
    year: i32,
    coin_supply: i64,
    growth: i64,
    growth_permille: i64,
    inflation_permille: i64,
    path_target: i64,
    gap: i64,
    bullion_solith: i64,
    bullion_argen: i64,
    issued: String,
    /// (nation, wallet)
    wallets: Vec<(usize, i64)>,
}

#[derive(Default)]
struct Recorder {
    tables: Vec<Vec<YearRow>>,
    last_supply: Vec<i64>,
}

impl Recorder {
    fn week(&mut self, sim: &mut Simulation) -> Result<(), SimError> {
        let report = sim.step()?;
        let world = sim.world();
        let currency = world.get::<CurrencyState>();
        if self.tables.is_empty() {
            self.tables = vec![Vec::new(); currency.continent_count()];
            self.last_supply = currency.baseline_coin_supply.clone();
        }
        if report.turn % WEEKS_PER_YEAR != WEEKS_PER_YEAR - 1 {
            return Ok(());
        }
        let purses = world.get::<PurseState>();
        let bank = world.get::<BankState>();
        let finance = world.get::<FinanceState>();
        for (c, table) in self.tables.iter_mut().enumerate() {
            let supply = currency.coin_supply[c];
            let growth = supply - self.last_supply[c];
            let wallets = (0..purses.nation_count)
                .filter(|&n| purses.continent_of(n) == c as i32)
                .map(|n| (n, bank.reserve[n]))
                .collect();
            table.push(YearRow {
                year: report.turn / WEEKS_PER_YEAR,
                coin_supply: supply,
                growth,
                growth_permille: growth * 1000 / self.last_supply[c].max(1),
                inflation_permille: finance.published_inflation[c] * 1000 / 65536,
                issued: "0".into(),
                wallets,
                ..YearRow::default()
            });
            self.last_supply[c] = supply;
        }
        Ok(())
    }
}

fn run_seed(source: &FileDataSource, seed: u64, years: i32) -> Result<Vec<Vec<YearRow>>, String> {
    let db = GameDatabase::load(source).map_err(|e| format!("{e:?}"))?;
    let map = MapDef::load(source).map_err(|e| format!("{e:?}"))?;
    let mut recorder = Recorder::default();
    let mut sim = SimulationBuilder::new(db, map, seed)
        .with_default_modules()
        .and_then(SimulationBuilder::pause_before_prehistory)
        .and_then(|paused| paused.warm_up_with(&mut |sim| recorder.week(sim)))
        .and_then(|warmed| warmed.arrive())
        .map_err(|e| format!("{e:?}"))?;
    while sim.turn() < years * WEEKS_PER_YEAR {
        recorder.week(&mut sim).map_err(|e| format!("{e:?}"))?;
    }
    Ok(recorder.tables)
}

fn print_tables(seed: u64, tables: &[Vec<YearRow>]) {
    for (continent, rows) in tables.iter().enumerate() {
        println!("## seed {seed}, continent {continent} (amounts in its own coin)");
        println!(
            "| year | coin supply | growth | growth ‰ | inflation ‰ | path target | gap | bullion solith | bullion argen | coins by issuer | wallets (nation: coins) |"
        );
        println!("|{}", "---|".repeat(11));
        for r in rows {
            let wallets: Vec<String> = r.wallets.iter().map(|(n, w)| format!("{n}: {w}")).collect();
            println!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                r.year,
                r.coin_supply,
                r.growth,
                r.growth_permille,
                r.inflation_permille,
                r.path_target,
                r.gap,
                r.bullion_solith,
                r.bullion_argen,
                r.issued,
                wallets.join(", "),
            );
        }
        println!();
    }
}

fn main() {
    let args = match parse_args() {
        Ok(args) => args,
        Err(e) => {
            eprintln!("coinage_report: {e}");
            std::process::exit(2);
        }
    };
    let source = FileDataSource::new(args.data.clone());
    for &seed in &args.seeds {
        match run_seed(&source, seed, args.years) {
            Ok(tables) => print_tables(seed, &tables),
            Err(e) => {
                eprintln!("coinage_report: seed {seed}: {e}");
                std::process::exit(1);
            }
        }
    }
}
