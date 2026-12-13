//! Plan 4a baseline report (spec 4a section 8): one table per seed, one row per year, read from
//! the existing state only. Columns that Plan 4a has not built yet (private banks, time
//! deposits, funds, recapitalisations) print 0 until their tasks fill them in.
//!
//! ```text
//! cargo run --release --example finance_report -- --data ../data/free --seeds 1,2,3 --years 30
//! ```
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::{AssetMarkets, BankState, LoanTable, NpcLoanTable};
use fes_sim::economy::HouseholdState;
use fes_sim::{SimEventRecord, Simulation, SimulationBuilder};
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

/// One year's figures. Coin amounts are summed over every nation (each in its own currency, as
/// the engine keeps them); the report observes paths, it does not convert.
#[derive(Default)]
struct YearRow {
    year: i32,
    /// Loans by lender. Today the only lender is the national bank.
    national_player_loans: i64,
    national_npc_loans: i64,
    national_margin_debt: i64,
    private_bank_loans: i64,
    time_deposits: i64,
    fund_balances: i64,
    /// The national bank's own coins: reserve less the player's deposit.
    national_capital: i64,
    private_bank_capital: i64,
    recapitalisations: i64,
    facility_bankruptcies: i64,
    merchant_bankruptcies: i64,
    /// Necessity demand met over wanted, permille, all nodes.
    consumption_met_permille: i64,
    /// Write-offs by bearer, as counts of defaulted NPC loans (the national bank bears them).
    writeoffs_national: i64,
    writeoffs_depositors: i64,
    writeoffs_shareholders: i64,
}

fn snapshot(sim: &Simulation, row: &mut YearRow) {
    let world = sim.world();
    let player = world.get::<LoanTable>();
    row.national_player_loans = (0..player.count()).map(|i| player.balance[i]).sum();
    let npc = world.get::<NpcLoanTable>();
    row.national_npc_loans = (0..npc.count()).map(|i| npc.balance[i]).sum();
    row.national_margin_debt = world.get::<AssetMarkets>().debt.iter().sum();
    let bank = world.get::<BankState>();
    row.national_capital = bank
        .reserve
        .iter()
        .zip(&bank.player_deposit)
        .map(|(reserve, deposit)| reserve - deposit)
        .sum();
    let households = world.get::<HouseholdState>();
    let wanted: i64 = households.necessity_wanted.iter().sum();
    let met: i64 = households.necessity_met.iter().sum();
    row.consumption_met_permille = if wanted > 0 { met * 1000 / wanted } else { 0 };
}

fn run_seed(source: &FileDataSource, seed: u64, years: i32) -> Result<Vec<YearRow>, String> {
    let db = GameDatabase::load(source).map_err(|e| format!("{e:?}"))?;
    let map = MapDef::load(source).map_err(|e| format!("{e:?}"))?;
    let mut sim = SimulationBuilder::new(db, map, seed)
        .with_default_modules()
        .map_err(|e| format!("{e:?}"))?
        .build()
        .map_err(|e| format!("{e:?}"))?;
    let mut rows = Vec::new();
    let mut row = YearRow::default();
    while sim.turn() < years * WEEKS_PER_YEAR {
        let report = sim.step().map_err(|e| format!("{e:?}"))?;
        for event in &report.events {
            match event {
                SimEventRecord::FacilityBankrupt(_) => row.facility_bankruptcies += 1,
                SimEventRecord::MerchantBankrupt(_) => row.merchant_bankruptcies += 1,
                SimEventRecord::NpcLoanDefaulted(_) => row.writeoffs_national += 1,
                _ => {}
            }
        }
        // The yearly necessity tallies reset at the turn that opens a year, so read them after the
        // year's last week.
        if report.turn % WEEKS_PER_YEAR == WEEKS_PER_YEAR - 1 {
            row.year = report.turn / WEEKS_PER_YEAR;
            snapshot(&sim, &mut row);
            rows.push(std::mem::take(&mut row));
        }
    }
    Ok(rows)
}

fn print_table(seed: u64, rows: &[YearRow]) {
    println!("## seed {seed}");
    println!(
        "| year | loans national player | loans national npc | margin debt national | loans private | time deposits | funds | capital national | capital private | recaps | facility bankr. | merchant bankr. | necessity met ‰ | write-offs national | write-offs depositors | write-offs shareholders |"
    );
    println!("|{}", "---|".repeat(16));
    for r in rows {
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            r.year,
            r.national_player_loans,
            r.national_npc_loans,
            r.national_margin_debt,
            r.private_bank_loans,
            r.time_deposits,
            r.fund_balances,
            r.national_capital,
            r.private_bank_capital,
            r.recapitalisations,
            r.facility_bankruptcies,
            r.merchant_bankruptcies,
            r.consumption_met_permille,
            r.writeoffs_national,
            r.writeoffs_depositors,
            r.writeoffs_shareholders,
        );
    }
    println!();
}

fn main() {
    let args = match parse_args() {
        Ok(args) => args,
        Err(e) => {
            eprintln!("finance_report: {e}");
            std::process::exit(2);
        }
    };
    let source = FileDataSource::new(args.data.clone());
    for &seed in &args.seeds {
        match run_seed(&source, seed, args.years) {
            Ok(rows) => print_table(seed, &rows),
            Err(e) => {
                eprintln!("finance_report: seed {seed}: {e}");
                std::process::exit(1);
            }
        }
    }
}
