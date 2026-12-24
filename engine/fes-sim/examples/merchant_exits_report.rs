//! Merchant exits (design 11): what merchants went through in a running world, and each place
//! where a rule that must hold did not. A report, not a gate.
//!
//! ```text
//! cargo run --release -p fes-sim --all-features --example merchant_exits_report -- --weeks 86
//! ```
use fes_data::FileDataSource;
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::AgentTable;
use fes_sim::clock::WEEKS_PER_QUARTER;
use fes_sim::stats::merchant_exits::{
    exit_snapshot, members_without_account, ExitSnapshot, MerchantExitStats,
};
use fes_sim::testing::merchant_exits::{
    open_week, overdue_credit, standing_bankrupts, unfilled_members, unpaid_companies,
};
use fes_sim::{Simulation, SimulationBuilder};
use std::collections::BTreeMap;
use std::path::PathBuf;

const CAUSES: [&str; 3] = ["own debt", "loan", "bill"];

struct Args {
    data: PathBuf,
    seeds: Vec<u64>,
    weeks: i32,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = Self {
            data: PathBuf::from("../data/free"),
            seeds: vec![1, 2],
            weeks: 86,
        };
        let mut given = std::env::args().skip(1);
        while let Some(flag) = given.next() {
            let value = given.next().ok_or(format!("{flag} needs a value"))?;
            let bad = |_| format!("bad value {value} for {flag}");
            match flag.as_str() {
                "--data" => args.data = PathBuf::from(value),
                "--seeds" => {
                    let seeds = value.split(',').map(str::parse).collect::<Result<_, _>>();
                    args.seeds = seeds.map_err(bad)?;
                }
                "--weeks" => args.weeks = value.parse().map_err(bad)?,
                other => return Err(format!("unknown flag {other}")),
            }
        }
        Ok(args)
    }
}

/// One world, watched week by week.
struct Watch {
    sim: Simulation,
    /// Weeks in a row that a standing row was bankrupt and not settled.
    waits: BTreeMap<i32, i32>,
    tried: usize,
    longest_wait: i32,
    most: ExitSnapshot,
    violations: Vec<String>,
}

impl Watch {
    fn new(sim: Simulation) -> Self {
        Self {
            sim,
            waits: BTreeMap::new(),
            tried: 0,
            longest_wait: 0,
            most: ExitSnapshot::default(),
            violations: Vec::new(),
        }
    }

    fn week(&mut self) -> Result<(), String> {
        let turn = self.sim.turn();
        open_week(self.sim.context_mut()).map_err(|error| error.to_string())?;
        if turn % WEEKS_PER_QUARTER == 0 {
            for (company, what, coins) in unpaid_companies(self.sim.context_mut()) {
                self.violation(turn, format!("company {company} kept {coins}: {what}"));
            }
        }
        self.tried += standing_bankrupts(self.sim.context()).len();
        self.sim.advance_week().map_err(|error| error.to_string())?;
        self.check_waits(turn);
        self.check_members(turn);
        let now = exit_snapshot(self.sim.world());
        self.most.dormant = self.most.dormant.max(now.dormant);
        self.most.estates = self.most.estates.max(now.estates);
        self.most.estate_lots = self.most.estate_lots.max(now.estate_lots);
        Ok(())
    }

    fn violation(&mut self, turn: i32, what: String) {
        self.violations.push(format!("week {turn}: {what}"));
    }

    fn check_waits(&mut self, turn: i32) {
        let context = self.sim.context();
        let limit = context
            .services
            .database
            .config
            .merchant_exits
            .exit_wait_weeks;
        let (bankrupts, credit) = (standing_bankrupts(context), overdue_credit(context));
        let waited = |row: i32| (row, self.waits.get(&row).copied().unwrap_or(0) + 1);
        self.waits = bankrupts.into_iter().map(waited).collect();
        let longest = self.waits.values().copied().max().unwrap_or(0);
        self.longest_wait = self.longest_wait.max(longest);
        for (row, weeks) in self.waits.clone() {
            if weeks > limit + 1 {
                self.violation(turn, format!("row {row} bankrupt for {weeks} weeks"));
            }
        }
        for (row, late) in credit {
            // A member leaves at the next opening, then its waits begin.
            if late > WEEKS_PER_QUARTER + limit + 1 {
                self.violation(
                    turn,
                    format!("credit of row {row} {late} weeks past its limit"),
                );
            }
        }
    }

    fn check_members(&mut self, turn: i32) {
        for (row, coins) in unfilled_members(self.sim.context()) {
            self.violation(turn, format!("row {row} lacks {coins} its company has"));
        }
        for row in members_without_account(self.sim.world()) {
            self.violation(turn, format!("row {row} has no account"));
        }
    }

    fn print(&self, seed: u64) {
        let agents = self.sim.world().get::<AgentTable>();
        let stats = self.sim.world().get::<MerchantExitStats>();
        let now = exit_snapshot(self.sim.world());
        let npcs = (0..agents.count()).filter(|&row| agents.owner[row] == OWNER_NPC);
        let broke = npcs.clone().filter(|&row| agents.cash[row] == 0).count();
        println!("\n## Seed {seed}, {} weeks\n", self.sim.turn());
        println!("| Figure | Value |\n|---|---|");
        let line = |name: &str, value: String| println!("| {name} | {value} |");
        line("rows at 0 coins", format!("{broke} of {}", npcs.count()));
        line("bankruptcies tried, weeks watched", self.tried.to_string());
        for (cause, count) in CAUSES.iter().zip(stats.bankruptcies) {
            line(
                &format!("bankruptcies completed since the start, {cause}"),
                count.to_string(),
            );
        }
        line("longest wait, weeks", self.longest_wait.to_string());
        line(
            "dormant rows, now and most",
            format!("{}, {}", now.dormant, self.most.dormant),
        );
        line("dormant weeks", stats.dormant_weeks.to_string());
        line(
            "estates, now and most",
            format!("{}, {}", now.estates, self.most.estates),
        );
        line(
            "estate lots, now and most",
            format!("{}, {}", now.estate_lots, self.most.estate_lots),
        );
        for ((rank, bearer), coins) in &stats.written_off {
            line(
                &format!("written off, {rank:?}, {bearer:?}"),
                coins.to_string(),
            );
        }
        line("recovered", stats.recovered.to_string());
        line("dismissals by cause", format!("{:?}", stats.dismissals));
        line("calls", stats.calls.to_string());
        line("distributions", stats.distributions.to_string());
        line(
            "working shares, traders and carriers",
            format!("{:?}", stats.working_shares),
        );
        line("stakes", now.stakes.to_string());
        line("A, traders and carriers", format!("{:?}", now.capital));
        line("K, traders and carriers", format!("{:?}", now.own));
        println!("\nViolations: {}", self.violations.len());
        self.violations.iter().for_each(|what| println!("- {what}"));
    }
}

fn main() -> Result<(), String> {
    let args = Args::parse()?;
    for &seed in &args.seeds {
        let source = FileDataSource::new(args.data.clone());
        let builder = SimulationBuilder::from_data(&source, seed).map_err(|e| e.to_string())?;
        let mut watch = Watch::new(builder.build().map_err(|e| e.to_string())?);
        for _ in 0..args.weeks {
            watch.week()?;
        }
        watch.print(seed);
    }
    Ok(())
}
