//! Plan 4a baseline report (spec 4a section 8): one table per seed and continent (each continent
//! has its own currency, so money columns are never summed across continents), one row per calendar
//! year of the world, read from the existing state only. The unreported weeks before the player
//! arrives (`world.prehistory_weeks`) count toward year 0. Stocks are read from the private banks
//! view at the end of the year; flows (recapitalisations, write-offs by bearer, redemptions a fund
//! could not pay in full, share count changes) are summed from the year's events. A second table
//! per seed counts the share count changes by kind of issuer, for the whole world.
//!
//! ```text
//! cargo run --release --example finance_report -- --data ../data/free --seeds 1,2,3 --years 30
//! ```
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::asset_prices::venture_price;
use fes_sim::agents::private_banks::fund::{FundTable, FundVentureShares};
use fes_sim::agents::private_banks::lender::{BEARER_BANK, BEARER_DEPOSITORS, BEARER_NATIONAL};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{
    AgentTable, AssetMarkets, BankState, FacilityTable, LoanTable, NpcLoanTable, PurseState,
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
    /// What the time depositors are owed.
    time_deposits: i64,
    /// The value of the funds, and the part of it held in venture shares.
    fund_balances: i64,
    fund_in_ventures: i64,
    /// The national bank's own coins.
    national_capital: i64,
    /// The private banks' capital accounts (the published figure) and their book capital.
    private_bank_capital: i64,
    private_book_capital: i64,
    /// Recapitalisations: how many, how many of them founded the bank anew, coins raised.
    recapitalisations: i64,
    recapitalised_anew: i64,
    recapitalisation_coins: i64,
    facility_bankruptcies: i64,
    merchant_bankruptcies: i64,
    /// Necessity demand met over wanted, permille, all nodes of the continent.
    consumption_met_permille: i64,
    /// Count of `NpcLoanDefaulted` events (not an amount).
    npc_defaults_events: i64,
    /// Principal written off during the year, by bearer: the national bank, the private banks'
    /// capital (their shareholders), the time depositors.
    writeoffs_national: i64,
    writeoffs_shareholders: i64,
    writeoffs_depositors: i64,
    /// Of the write-offs: margin debt a call could not take back.
    writeoffs_margin: i64,
    /// Fund redemptions not paid in full: events, units asked, units paid.
    redemptions_short: i64,
    redemption_units_asked: i64,
    redemption_units_paid: i64,
}

/// `ShareCountChanged` events of a year: [issuer kind 0 bank, 1 facility, 2 venture][change 1..=5].
type ShareChanges = [[i64; 6]; 3];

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
        // Cumulative in the engine: report the year's change.
        let total = markets.written_off[nation];
        row.writeoffs_margin += total - prev_margin_written_off[nation];
        prev_margin_written_off[nation] = total;
    }
    let config = &services.database.config;
    let (funds, held) = (world.get::<FundTable>(), world.get::<FundVentureShares>());
    for private in fes_sim::views::private_banks(sim.context()).banks {
        let row = &mut rows[continent(private.nation)];
        row.private_bank_capital += private.capital;
        row.private_book_capital += private.book_capital;
        row.time_deposits += private.buckets.iter().map(|b| b.1 + b.2).sum::<i64>();
        row.fund_balances += private.fund_value;
        let Some(fund) = funds.of_bank(private.bank) else {
            continue;
        };
        row.fund_in_ventures += (0..held.fund.len())
            .filter(|&v| held.fund[v] == fund as i32)
            .map(|v| {
                i64::from(held.shares[v]) * venture_price(world, config, held.venture[v] as usize)
            })
            .sum::<i64>();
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
    let purses = world.get::<PurseState>();
    let of_nation = |nation: i32| purses.continent_of(nation as usize) as usize;
    let of_bank = |bank: i32| of_nation(world.get::<PrivateBanks>().nation_of(bank));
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
        SimEventRecord::BankRecapitalised(e) => {
            let row = &mut rows[of_nation(e.nation)];
            row.recapitalisations += 1;
            row.recapitalised_anew += i64::from(e.anew);
            row.recapitalisation_coins += e.coins;
        }
        SimEventRecord::LoanWrittenOff(e) => {
            let row = &mut rows[of_nation(e.nation)];
            match e.bearer {
                BEARER_NATIONAL => row.writeoffs_national += e.amount,
                BEARER_BANK => row.writeoffs_shareholders += e.amount,
                BEARER_DEPOSITORS => row.writeoffs_depositors += e.amount,
                _ => {}
            }
        }
        SimEventRecord::FundRedemptionShort(e) => {
            let row = &mut rows[of_bank(e.bank)];
            row.redemptions_short += 1;
            row.redemption_units_asked += e.units_asked;
            row.redemption_units_paid += e.units_paid;
        }
        _ => {}
    }
}

/// Per continent: the rows of each year; and the share count changes of each year.
struct Tables {
    continents: Vec<Vec<YearRow>>,
    share_changes: Vec<(i32, ShareChanges)>,
}

/// The finished years and the running one.
#[derive(Default)]
struct Recorder {
    tables: Vec<Vec<YearRow>>,
    share_changes: Vec<(i32, ShareChanges)>,
    changes: ShareChanges,
    rows: Vec<YearRow>,
    prev_margin_written_off: Vec<i64>,
}

impl Recorder {
    fn count_share_change(&mut self, event: &SimEventRecord) {
        let SimEventRecord::ShareCountChanged(e) = event else {
            return;
        };
        let kind = self.changes.get_mut(e.issuer_kind as usize);
        if let Some(count) = kind.and_then(|k| k.get_mut(e.change as usize)) {
            *count += 1;
        }
    }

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
            self.count_share_change(event);
        }
        // The yearly necessity tallies reset at the turn that opens a year, so read them after the
        // year's last week.
        if report.turn % WEEKS_PER_YEAR == WEEKS_PER_YEAR - 1 {
            snapshot(sim, &mut self.rows, &mut self.prev_margin_written_off);
            let year = report.turn / WEEKS_PER_YEAR;
            for (c, row) in self.rows.iter_mut().enumerate() {
                row.year = year;
                self.tables[c].push(std::mem::take(row));
            }
            self.share_changes
                .push((year, std::mem::take(&mut self.changes)));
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
    Ok(Tables {
        continents: recorder.tables,
        share_changes: recorder.share_changes,
    })
}

const COLUMNS: [&str; 25] = [
    "year",
    "loans national player",
    "loans national npc",
    "margin debt",
    "loans private",
    "time deposits",
    "funds",
    "funds in venture shares",
    "capital national",
    "capital private",
    "book capital private",
    "recaps",
    "recaps anew",
    "recap coins",
    "facility bankr.",
    "merchant bankr.",
    "necessity met ‰",
    "npc defaults (events)",
    "write-offs national",
    "write-offs shareholders",
    "write-offs depositors",
    "of which margin",
    "redemptions short",
    "units asked",
    "units paid",
];

impl YearRow {
    fn cells(&self) -> [i64; 25] {
        [
            i64::from(self.year),
            self.national_player_loans,
            self.national_npc_loans,
            self.national_margin_debt,
            self.private_bank_loans,
            self.time_deposits,
            self.fund_balances,
            self.fund_in_ventures,
            self.national_capital,
            self.private_bank_capital,
            self.private_book_capital,
            self.recapitalisations,
            self.recapitalised_anew,
            self.recapitalisation_coins,
            self.facility_bankruptcies,
            self.merchant_bankruptcies,
            self.consumption_met_permille,
            self.npc_defaults_events,
            self.writeoffs_national,
            self.writeoffs_shareholders,
            self.writeoffs_depositors,
            self.writeoffs_margin,
            self.redemptions_short,
            self.redemption_units_asked,
            self.redemption_units_paid,
        ]
    }
}

fn print_row(cells: impl Iterator<Item = String>) {
    println!("| {} |", cells.collect::<Vec<_>>().join(" | "));
}

fn print_tables(seed: u64, tables: &Tables) {
    for (continent, rows) in tables.continents.iter().enumerate() {
        println!("## seed {seed}, continent {continent} (amounts in its own coin)");
        print_row(COLUMNS.iter().map(|c| c.to_string()));
        println!("|{}", "---|".repeat(COLUMNS.len()));
        for r in rows {
            print_row(r.cells().iter().map(|c| c.to_string()));
        }
        println!();
    }
    println!("## seed {seed}, share count changes (events, whole world)");
    let kinds = ["bank", "facility", "venture"];
    let changes = [
        "paid issue",
        "bonus issue",
        "consolidation",
        "buy-back",
        "write-off",
    ];
    let header = kinds
        .iter()
        .flat_map(|k| changes.iter().map(move |c| format!("{k} {c}")));
    print_row(std::iter::once("year".to_string()).chain(header));
    println!("|{}", "---|".repeat(1 + kinds.len() * changes.len()));
    for (year, counts) in &tables.share_changes {
        let cells = counts
            .iter()
            .flat_map(|k| k[1..].iter().map(|c| c.to_string()));
        print_row(std::iter::once(year.to_string()).chain(cells));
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
            Ok(tables) => print_tables(seed, &tables),
            Err(e) => {
                eprintln!("finance_report: seed {seed}: {e}");
                std::process::exit(1);
            }
        }
    }
}
