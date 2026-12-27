//! Annual coinage and real goods output. Use first-year mean weekly market quotes
//! by continent and graded good, falling back to catalogue prices for unquoted goods.
//! Real output is in thousandths of a local coin. Growth is absent without a positive base.
//! The weeks before the player arrives count toward year 0.
//!
//! ```text
//! cargo run --release --example coinage_report -- --data ../data/free --seeds 1,2,3 --years 30
//! ```
use fes_core::Fx;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::credit_system::state_service_due;
use fes_sim::agents::{money_ledger::state_excess, BankState, FinanceState};
use fes_sim::economy::fiscal::Fiscal;
use fes_sim::economy::fiscal_math::{debt_ratio, pledge_cap};
use fes_sim::economy::CurrencyState;
use fes_sim::economy::{coinage::CoinageRules, MarketStore};
use fes_sim::stats::production_accounts::ProductionClass;
use fes_sim::views::{self, ContinentMoney, CredibilityView};
use fes_sim::world::{NodeBanks, NodeTable};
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
    nations: String,
    standard: String,
    quality_permille: i64,
    output: i128,
    output_growth: Option<i128>,
    k: i64,
}

#[derive(Default)]
struct Recorder {
    tables: Vec<Vec<YearRow>>,
    last_supply: Vec<i64>,
    quotes: Vec<Vec<(i128, i128)>>,
    /// Per nation: year-ends in a row whose wallet excess was below 0 (spec V0, read before the mint).
    deficit_years: Vec<i32>,
}

/// A nation's wallet, excess, service due, pledge cap, debt ratio and deficit years of a year row; counts the deficit years
/// in a row from the year-end excess.
fn fiscal_columns(sim: &Simulation, nation: i32, deficits: &mut i32) -> String {
    let world = sim.world();
    let services = &sim.context().services;
    let (nodes, banks, db) = (
        services.get::<NodeTable>(),
        services.get::<NodeBanks>(),
        &services.database,
    );
    let excess = state_excess(world, nodes, banks, &db.config, nation);
    *deficits = if excess < 0 { *deficits + 1 } else { 0 };
    // Package C1b (A7): yearly service over the pledged part of expected tax.
    let due = state_service_due(world, &db.config, nation, &[]);
    let expected = world.get::<Fiscal>().expected[nation as usize];
    let pledge = db.config.fiscal.pledge_permille;
    format!(
        "{}/{}/{}/{}/{}/{}",
        world.get::<BankState>().reserve[nation as usize],
        excess,
        due,
        pledge_cap(expected, pledge),
        debt_ratio(due, expected, pledge),
        deficits
    )
}

fn standard_coin(money: &ContinentMoney) -> String {
    format!("{}@{}", money.standard_issuer, money.standard_fineness)
}

fn permille(ratio: Fx) -> i64 {
    ratio.mul_int(1000)
}

/// A nation's coin credibility and fiscal credit in permille, its fineness, the extra pieces it has
/// made since world start and the hoarded coins of its own rows.
fn credit_columns(money: &CredibilityView, nation: i32) -> String {
    let n = &money.nations[nation as usize];
    let rows = money.continents.iter().flat_map(|c| &c.rows);
    let hoarded: i64 = rows
        .filter(|row| row.issuer == nation)
        .map(|row| row.hoarded)
        .sum();
    format!(
        "{}/{}/{}/{}/{}",
        permille(n.coin),
        permille(n.fiscal),
        n.fineness,
        n.remint_gain,
        hoarded
    )
}

#[test]
fn credit_columns_read_the_view() {
    let mut money = CredibilityView {
        nations: vec![Default::default(); 2],
        ..Default::default()
    };
    let n = &mut money.nations[1];
    (n.coin, n.fiscal) = (Fx::from_permille(1005), Fx::from_permille(299));
    (n.fineness, n.remint_gain) = (900, 70);
    let row = |issuer, hoarded| views::MoneyRow {
        issuer,
        hoarded,
        ..Default::default()
    };
    money.continents = vec![ContinentMoney {
        rows: vec![row(0, 5), row(1, 7), row(1, 1)],
        ..Default::default()
    }];
    assert_eq!(credit_columns(&money, 1), "1005/299/900/70/8");
}

#[test]
fn debt_ratio_is_zero_without_debt() {
    assert_eq!(debt_ratio(0, 4000, 250), 0);
    assert_eq!(debt_ratio(450, 2000, 250), 900);
}

fn growth_rate(current: i128, previous: i128) -> Option<i128> {
    (previous > 0).then(|| (current - previous) * 1000 / previous)
}

#[test]
fn growth_requires_a_base() {
    assert_eq!(growth_rate(99, 100), Some(-10));
    assert_eq!(growth_rate(100, 0), None);
}

impl Recorder {
    fn read_prices(&mut self, markets: &MarketStore, nodes: &NodeTable) {
        for market in 0..markets.market_count() {
            let prices = &mut self.quotes[nodes.continent[market] as usize];
            let start = markets.market_cell_start[market] as usize;
            for cell in start..start + markets.market_cell_count[market] as usize {
                let quote = &mut prices[markets.cell_good[cell] as usize];
                quote.0 += i128::from(markets.price[cell]);
                quote.1 += 1;
            }
        }
    }

    fn real_output(&self, sim: &Simulation, turn: i32) -> Vec<i128> {
        let world = sim.world();
        let nodes = sim.context().services.get::<NodeTable>();
        let db = &sim.context().services.database;
        let mut output = vec![0i128; self.tables.len()];
        let period = world
            .production_evidence()
            .yearly
            .back()
            .expect("closed production year");
        assert_eq!(period.year, turn / WEEKS_PER_YEAR + 1);
        for (&(node, _, good, class), row) in &period.totals {
            if class != ProductionClass::FacilityListOutput as u8
                && class != ProductionClass::HomeOutput as u8
            {
                continue;
            }
            let c = nodes.continent[node as usize] as usize;
            let (sum, count) = self.quotes[c][good as usize];
            let price = if count > 0 {
                sum * 1000 / count
            } else {
                i128::from(db.goods[good as usize].base_price) * 1000
            };
            output[c] += price * i128::from(row.quantity);
        }
        output
    }

    fn week(&mut self, sim: &mut Simulation) -> Result<(), SimError> {
        let report = sim.step()?;
        let world = sim.world();
        let currency = world.get::<CurrencyState>();
        let services = &sim.context().services;
        let nodes = services.get::<NodeTable>();
        let db = &services.database;
        if self.tables.is_empty() {
            self.tables = vec![Vec::new(); currency.continent_count()];
            self.last_supply = currency.baseline_coin_supply.clone();
            self.quotes = vec![vec![(0, 0); db.good_count()]; self.tables.len()];
        }
        if report.turn < WEEKS_PER_YEAR {
            self.read_prices(world.get::<MarketStore>(), nodes);
        }
        if report.turn % WEEKS_PER_YEAR != WEEKS_PER_YEAR - 1 {
            return Ok(());
        }
        let view = views::coinage(sim.context());
        let money = views::credibility(sim.context());
        let k = CoinageRules::of(&db.config).k_permille;
        let output = self.real_output(sim, report.turn);
        let bank = world.get::<BankState>();
        let finance = world.get::<FinanceState>();
        if self.deficit_years.is_empty() {
            self.deficit_years = vec![0; bank.reserve.len()];
        }
        for (c, table) in self.tables.iter_mut().enumerate() {
            let row = &view.continents[c];
            let supply = row.coin_supply;
            let growth = supply - self.last_supply[c];
            let nations = view
                .nations
                .iter()
                .filter(|r| r.continent == c as i32)
                .collect::<Vec<_>>();
            let output_growth = table
                .last()
                .and_then(|last| growth_rate(output[c], last.output));
            table.push(YearRow {
                year: report.turn / WEEKS_PER_YEAR,
                coin_supply: supply,
                growth,
                growth_permille: growth * 1000 / self.last_supply[c].max(1),
                inflation_permille: finance.published_inflation[c] * 1000 / 65536,
                path_target: row.path_target,
                gap: row.gap,
                bullion_solith: nations.iter().map(|n| n.bullion_solith).sum(),
                bullion_argen: nations.iter().map(|n| n.bullion_argen).sum(),
                issued: row
                    .issued
                    .iter()
                    .map(|i| format!("{}@{}: {}", i.issuer, i.fineness, i.coins))
                    .collect::<Vec<_>>()
                    .join(", "),
                nations: nations
                    .iter()
                    .map(|n| {
                        let deficits = &mut self.deficit_years[n.nation as usize];
                        format!(
                            "{}: {}/{}/{}/{} {}",
                            n.nation,
                            n.bullion_solith,
                            n.bullion_argen,
                            n.bullion_target,
                            fiscal_columns(sim, n.nation, deficits),
                            credit_columns(&money, n.nation)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                standard: standard_coin(&money.continents[c]),
                quality_permille: permille(money.continents[c].quality),
                output: output[c],
                output_growth,
                k,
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
        let first = rows
            .iter()
            .find(|r| r.gap > 0)
            .map_or_else(|| "none".into(), |r| r.year.to_string());
        println!("First year under path: {first}\n");
        println!(
            "| year | coin supply | growth | growth ‰ | inflation ‰ | path target | gap | bullion solith | bullion argen | issuer@fineness: coins | nation: solith/argen/target/wallet/excess/service due/pledge cap/debt ‰/deficit years credibility/fiscal/fineness/extra/hoards | standard coin issuer@fineness | quality ‰ | real output × 1000 | output growth ‰ | k ‰ |"
        );
        println!("|{}", "---|".repeat(16));
        for r in rows {
            println!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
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
                r.nations,
                r.standard,
                r.quality_permille,
                r.output,
                r.output_growth
                    .map_or_else(|| "none".into(), |v| v.to_string()),
                r.k,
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
