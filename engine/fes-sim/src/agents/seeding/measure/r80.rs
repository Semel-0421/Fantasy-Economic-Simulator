//! R-80 candidate evaluation on the Step 13 opening cohort and shipped calendars.

use super::{history, OpeningCohort};
use crate::agents::NobleState;
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::stats::{Account, Journal, TransferKind};
use crate::world::{node_currency, NodeTable, StartMark};
use crate::{SimContext, SimulationBuilder};
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_data::{DataError, DataSource, FileDataSource};
use std::collections::BTreeMap;
use std::path::PathBuf;

struct CandidateData {
    data: FileDataSource,
    rate: Option<i32>,
}

impl DataSource for CandidateData {
    fn exists(&self, name: &str) -> bool {
        self.data.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let mut value = self.data.read_text(name)?;
        if name == "config.csv" {
            assert!(!value.contains("tax.state_allotment_permille"));
            if let Some(rate) = self.rate {
                value.push_str(&format!("\ntax.state_allotment_permille,{rate}\n"));
            }
        }
        Ok(value)
    }
}

#[derive(Default)]
struct Cash {
    treasury: i64,
    nobles: i64,
    bank_into_hold: i64,
    hold_into_bank: i64,
    held: i64,
}

fn purses(ctx: &SimContext) -> Vec<i64> {
    let nodes = ctx.services.get::<NodeTable>();
    let mut totals = vec![0; nodes.continent_count() as usize];
    for (node, &coins) in ctx.world.get::<NobleState>().cash.iter().enumerate() {
        totals[node_currency(nodes, node as i32) as usize] += coins;
    }
    totals
}

fn collect(ctx: &SimContext, cohort: &OpeningCohort, journal: &Journal, totals: &mut [Cash]) {
    let nodes = ctx.services.get::<NodeTable>();
    for record in journal.records() {
        let hold = if matches!(record.payee, Account::CompanyTaxHold(_)) {
            record.payee
        } else {
            record.payer
        };
        let Some((group, _)) = hold.company_tax_hold_owner(&ctx.world) else {
            continue;
        };
        if !cohort.groups.contains_key(&group) {
            continue;
        }
        let total = &mut totals[node_currency(nodes, hold.node(&ctx.world)) as usize];
        match (record.kind, record.payer, record.payee) {
            (TransferKind::Transfer, Account::BankReserve(_), Account::CompanyTaxHold(_)) => {
                total.bank_into_hold += record.amount;
            }
            (TransferKind::Transfer, Account::CompanyTaxHold(_), Account::BankReserve(_)) => {
                total.hold_into_bank += record.amount;
            }
            (TransferKind::CompanyTaxDistribution, _, Account::BankReserve(_)) => {
                total.treasury += record.amount;
            }
            (TransferKind::CompanyTaxDistribution, _, Account::Noble(_)) => {
                total.nobles += record.amount;
            }
            _ => (),
        }
    }
}

fn snapshot(
    dataset: &str,
    rate: i32,
    ctx: &SimContext,
    cohort: &OpeningCohort,
    opening_purses: &[i64],
) {
    let nodes = ctx.services.get::<NodeTable>();
    let mut totals: Vec<_> = opening_purses.iter().map(|_| Cash::default()).collect();
    for close in (WEEKS_PER_QUARTER - 1..ctx.turn()).step_by(WEEKS_PER_QUARTER as usize) {
        let period = ctx
            .world
            .journal_archive
            .read_period(close)
            .unwrap()
            .unwrap();
        collect(ctx, cohort, &period.journal, &mut totals);
    }
    collect(ctx, cohort, &ctx.world.journal, &mut totals);
    for (account, amount) in Account::balances(&ctx.world) {
        if let Some((group, _)) = account.company_tax_hold_owner(&ctx.world) {
            if cohort.groups.contains_key(&group) {
                totals[node_currency(nodes, account.node(&ctx.world)) as usize].held += amount;
            }
        }
    }
    let closing_purses = purses(ctx);
    for (currency, cash) in totals.iter().enumerate() {
        assert_eq!(
            cash.bank_into_hold - cash.hold_into_bank,
            cash.treasury + cash.nobles + cash.held
        );
        let key = nodes.key_of(currency as i32);
        println!(
            "R80,{dataset},{rate},{},{key},{},{},{},{},{},{}",
            ctx.turn(),
            cash.treasury,
            cash.nobles,
            cash.held,
            opening_purses[currency],
            closing_purses[currency],
            closing_purses[currency] - opening_purses[currency],
        );
    }
}

fn legacy_snapshot(ctx: &SimContext, opening: &[i64], opening_records: usize) {
    let nodes = ctx.services.get::<NodeTable>();
    let mut incoming = vec![0; opening.len()];
    let mut outgoing = vec![BTreeMap::new(); opening.len()];
    let mut collect = |journal: &Journal, start: usize| {
        for record in &journal.records()[start..] {
            if let Account::Noble(node) = record.payee {
                incoming[node_currency(nodes, node) as usize] += record.amount;
            }
            if let Account::Noble(node) = record.payer {
                *outgoing[node_currency(nodes, node) as usize]
                    .entry(record.kind)
                    .or_insert(0) += record.amount;
            }
        }
    };
    for close in (WEEKS_PER_QUARTER - 1..ctx.turn()).step_by(WEEKS_PER_QUARTER as usize) {
        let period = ctx
            .world
            .journal_archive
            .read_period(close)
            .unwrap()
            .unwrap();
        let start = if close == WEEKS_PER_QUARTER - 1 {
            opening_records
        } else {
            0
        };
        collect(&period.journal, start);
    }
    collect(&ctx.world.journal, 0);
    for (currency, closing) in purses(ctx).into_iter().enumerate() {
        let paid = outgoing[currency].values().sum::<i64>();
        let change = closing - opening[currency];
        assert_eq!(incoming[currency] - paid, change);
        let key = nodes.key_of(currency as i32);
        println!(
            "R81,{},{key},{},{closing},{change},{},{paid}",
            ctx.turn(),
            opening[currency],
            incoming[currency],
        );
        let mut kinds: Vec<_> = outgoing[currency].iter().collect();
        kinds.sort_by_key(|&(&kind, &amount)| (std::cmp::Reverse(amount), kind));
        for (rank, (kind, amount)) in kinds.into_iter().take(3).enumerate() {
            println!(
                "R81_OUTFLOW,{},{key},{},{kind:?},{amount}",
                ctx.turn(),
                rank + 1
            );
        }
    }
}

fn measure(dataset: &str, path: PathBuf, rate: Option<i32>) {
    let data = CandidateData {
        data: FileDataSource::new(path),
        rate,
    };
    let paused = SimulationBuilder::from_data(&data, 1)
        .unwrap()
        .pause_before_prehistory()
        .unwrap();
    let opening = paused.context();
    let cohort = OpeningCohort::inspect(opening);
    assert!(!cohort.groups.is_empty());
    assert_eq!(
        opening
            .services
            .database
            .config
            .tax_state_allotment_permille,
        rate
    );
    let prehistory = opening.services.database.config.world_prehistory_weeks;
    let player_cash = opening.services.database.config.player_start_cash;
    let opening_purses = purses(opening);
    let opening_records = opening.world.journal.records().len();
    if let Some(rate) = rate {
        println!(
            "R80_COHORT,{dataset},{rate},{},{}",
            cohort.groups.len(),
            cohort.taxpayers.len()
        );
    }
    let mut sim = paused.start_prehistory().unwrap();
    for turn in 0..=WEEKS_PER_YEAR {
        assert_eq!(sim.turn(), turn);
        if turn < prehistory {
            history::apply_due(&mut sim.ctx).unwrap();
        } else if turn == prehistory {
            let nodes = sim.ctx.services.get::<NodeTable>();
            let node = crate::agents::player::resolve_start_node(
                &sim.ctx.services.database.config,
                nodes,
                1,
            )
            .unwrap();
            crate::scenario::place_player(&mut sim.ctx, node, player_cash).unwrap();
            sim.ctx.world.get_mut::<StartMark>().turn = prehistory;
        }
        if matches!(turn, WEEKS_PER_QUARTER | WEEKS_PER_YEAR) {
            sim.pipeline
                .advance_observed(&mut sim.ctx, &mut |phase, ctx| {
                    if (turn == WEEKS_PER_QUARTER && phase == "opening")
                        || (turn == WEEKS_PER_YEAR && phase == "system:agents.income_tax")
                    {
                        match rate {
                            Some(rate) => snapshot(dataset, rate, ctx, &cohort, &opening_purses),
                            None => legacy_snapshot(ctx, &opening_purses, opening_records),
                        }
                    }
                    Ok(())
                })
                .unwrap();
        } else {
            sim.pipeline.advance(&mut sim.ctx).unwrap();
        }
    }
}

#[test]
#[ignore = "R-80 first-quarter and first-year candidate measurement on shipped dataset sizes"]
fn r80_company_tax_state_share_measurements() {
    for (dataset, path) in [
        ("free", free_data_dir()),
        ("fullscale", fullscale_data_dir()),
    ] {
        for rate in [100, 200, 300, 500] {
            measure(dataset, path.clone(), Some(rate));
        }
    }
}

#[test]
#[ignore = "R-81 one Free run for legacy noble purse changes"]
fn r81_unset_noble_purse_measurement() {
    measure("free", free_data_dir(), None);
}
