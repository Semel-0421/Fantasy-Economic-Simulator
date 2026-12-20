//! Plan 4a baseline report (spec 4a section 8): one table per seed and continent (each continent
//! has its own currency, so money columns are never summed across continents), one row per calendar
//! year of the world, read from the existing state only. The unreported weeks before the player
//! arrives (`world.prehistory_weeks`) count toward year 0. Columns that Plan 4a has not built yet (private banks, time
//! deposits, funds, recapitalisations) print 0 until their tasks fill them in.
//! NPC loan write-off amounts are not readable from public API (the ledger is crate-private and
//! `NpcLoanDefaulted` carries no amount), so that column prints 0; the event count is separate.
//!
//! ```text
//! cargo run --release --example finance_report -- --data ../data/free --seeds 1,2,3 --years 30
//! ```
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{
    AgentTable, AssetMarkets, BankState, FacilityTable, GroupTable, LoanTable, NpcLoanTable,
    PurseState,
};
use fes_sim::economy::HouseholdState;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{SimError, SimEventRecord, Simulation, SimulationBuilder};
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

/// One year's figures for one continent, in that continent's coin.
#[derive(Default, Clone)]
struct YearRow {
    year: i32,
    /// Loans by lender: the national bank's by borrower, the private banks' together.
    national_player_loans: i64,
    national_npc_loans: i64,
    national_margin_debt: i64,
    private_bank_loans: i64,
    time_deposits: i64,
    fund_balances: i64,
    /// The national bank's own coins.
    national_capital: i64,
    private_bank_capital: i64,
    recapitalisations: i64,
    facility_bankruptcies: i64,
    merchant_bankruptcies: i64,
    /// Necessity demand met over wanted, permille, all nodes of the continent.
    consumption_met_permille: i64,
    /// Count of `NpcLoanDefaulted` events (not an amount).
    npc_defaults_events: i64,
    /// Write-offs by bearer, as amounts written off during the year.
    writeoffs_national_npc: i64,
    writeoffs_national_margin: i64,
    writeoffs_depositors: i64,
    writeoffs_shareholders: i64,
}

/// Fills the stock columns of every continent's row and the year's margin write-off.
fn snapshot(sim: &Simulation, rows: &mut [YearRow], prev_margin_written_off: &mut Vec<i64>) {
    let world = sim.world();
    let services = &sim.context().services;
    let nodes = services.get::<NodeTable>();
    let banks = services.get::<NodeBanks>();
    let purses = world.get::<PurseState>();
    let continent = |nation: i32| purses.continent_of(nation as usize) as usize;

    let player = world.get::<LoanTable>();
    for i in 0..player.count() {
        let owed = player.owed(i);
        let row = &mut rows[continent(owed.lender.nation(world))];
        match owed.lender.group() {
            Some(_) => row.private_bank_loans += owed.balance,
            None => row.national_player_loans += owed.balance,
        }
    }
    let npc = world.get::<NpcLoanTable>();
    for i in 0..npc.count() {
        let owed = npc.owed(i);
        let row = &mut rows[continent(owed.lender.nation(world))];
        match owed.lender.group() {
            Some(_) => row.private_bank_loans += owed.balance,
            None => row.national_npc_loans += owed.balance,
        }
    }
    let markets = world.get::<AssetMarkets>();
    let bank = world.get::<BankState>();
    if prev_margin_written_off.len() != markets.written_off.len() {
        prev_margin_written_off.resize(markets.written_off.len(), 0);
    }
    for nation in 0..bank.reserve.len() {
        let row = &mut rows[continent(nation as i32)];
        row.national_margin_debt += markets.nation_debt(nation as i32, nodes, banks);
        row.national_capital += bank.reserve[nation];
        for private in world.get::<PrivateBanks>().of_nation(nation as i32) {
            row.private_bank_capital += world.get::<GroupTable>().cash[private as usize];
        }
        // Cumulative in the engine: report the year's change.
        let total = markets.written_off[nation];
        row.writeoffs_national_margin += total - prev_margin_written_off[nation];
        prev_margin_written_off[nation] = total;
    }
    let households = world.get::<HouseholdState>();
    let mut wanted = vec![0i64; rows.len()];
    let mut met = vec![0i64; rows.len()];
    for node in 0..households.necessity_wanted.len() {
        let c = nodes.continent[node] as usize;
        wanted[c] += households.necessity_wanted[node];
        met[c] += households.necessity_met[node];
    }
    for (c, row) in rows.iter_mut().enumerate() {
        row.consumption_met_permille = if wanted[c] > 0 {
            met[c] * 1000 / wanted[c]
        } else {
            0
        };
    }
}

/// Adds one event of the turn to its continent's row.
fn count_event(sim: &Simulation, event: &SimEventRecord, rows: &mut [YearRow]) {
    let nodes = sim.context().services.get::<NodeTable>();
    let world = sim.world();
    let continent = |node: i32| nodes.continent[node as usize] as usize;
    match event {
        SimEventRecord::FacilityBankrupt(e) => {
            let node = world.get::<FacilityTable>().node[e.facility as usize];
            rows[continent(node)].facility_bankruptcies += 1;
        }
        SimEventRecord::MerchantBankrupt(e) => {
            let node = world.get::<AgentTable>().node[e.merchant as usize];
            rows[continent(node)].merchant_bankruptcies += 1;
        }
        SimEventRecord::NpcLoanDefaulted(e) => {
            rows[continent(e.nation_node)].npc_defaults_events += 1;
        }
        _ => {}
    }
}

/// Per continent: the rows of each year.
type Tables = Vec<Vec<YearRow>>;

/// The finished years and the running one.
#[derive(Default)]
struct Recorder {
    tables: Tables,
    rows: Vec<YearRow>,
    prev_margin_written_off: Vec<i64>,
}

impl Recorder {
    /// Runs one week and adds it to the running year; closes the year after its last week.
    fn week(&mut self, sim: &mut Simulation) -> Result<(), SimError> {
        let report = sim.step()?;
        if self.rows.is_empty() {
            let continents = sim.world().get::<PurseState>().continent_count;
            self.tables.resize(continents, Vec::new());
            self.rows.resize(continents, YearRow::default());
        }
        for event in &report.events {
            count_event(sim, event, &mut self.rows);
        }
        // The yearly necessity tallies reset at the turn that opens a year, so read them after the
        // year's last week.
        if report.turn % WEEKS_PER_YEAR == WEEKS_PER_YEAR - 1 {
            snapshot(sim, &mut self.rows, &mut self.prev_margin_written_off);
            for (c, row) in self.rows.iter_mut().enumerate() {
                row.year = report.turn / WEEKS_PER_YEAR;
                self.tables[c].push(std::mem::take(row));
            }
        }
        Ok(())
    }
}

fn run_seed(source: &FileDataSource, seed: u64, years: i32) -> Result<Tables, String> {
    let db = GameDatabase::load(source).map_err(|e| format!("{e:?}"))?;
    let map = MapDef::load(source).map_err(|e| format!("{e:?}"))?;
    let mut recorder = Recorder::default();
    // Same as `build`, but the weeks before the player arrives are recorded too.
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

fn print_tables(seed: u64, tables: &Tables) {
    for (continent, rows) in tables.iter().enumerate() {
        println!("## seed {seed}, continent {continent} (amounts in its own coin)");
        println!(
            "| year | loans national player | loans national npc | margin debt national | loans private | time deposits | funds | capital national | capital private | recaps | facility bankr. | merchant bankr. | necessity met ‰ | npc defaults (events) | write-offs national npc | write-offs national margin | write-offs depositors | write-offs shareholders |"
        );
        println!("|{}", "---|".repeat(18));
        for r in rows {
            println!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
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
                r.npc_defaults_events,
                r.writeoffs_national_npc,
                r.writeoffs_national_margin,
                r.writeoffs_depositors,
                r.writeoffs_shareholders,
            );
        }
        println!();
    }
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
            Ok(tables) => print_tables(seed, &tables),
            Err(e) => {
                eprintln!("finance_report: seed {seed}: {e}");
                std::process::exit(1);
            }
        }
    }
}
