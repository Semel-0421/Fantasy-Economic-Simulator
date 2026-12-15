//! R-64 first-quarter tax counterfactual and opening assignment measurements.
mod r80;

use std::collections::BTreeMap;

use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::WorldLevel;
use fes_data::FileDataSource;

use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::income_tax::close_annual_tax_window;
use crate::agents::intermediation::tax::quarterly_taxpayer;
use crate::agents::start::history;
use crate::agents::{
    AgentTable, ContractTable, FacilityTable, GroupTable, IncomeTaxState, RequestBoard,
};
use crate::clock::WEEKS_PER_QUARTER;
use crate::stats::{transfer, Account, Journal, TransferKind};
use crate::world::{node_currency, NodeBanks, NodeTable};
use crate::{Component, SimContext, Simulation, SimulationBuilder};

#[derive(Clone, Copy)]
struct AnnualOpening {
    balance: i64,
    currency: i32,
    group: i32,
}

#[derive(Default)]
struct OpeningCohort {
    groups: BTreeMap<i32, i32>,
    taxpayers: BTreeMap<Account, AnnualOpening>,
}

impl OpeningCohort {
    fn inspect(ctx: &SimContext) -> Self {
        let nodes = ctx.services.get::<NodeTable>();
        let contracts = ctx.world.get::<ContractTable>();
        let groups = ctx.world.get::<GroupTable>();
        let facilities = ctx.world.get::<FacilityTable>();
        let agents = ctx.world.get::<AgentTable>();
        let board = ctx.world.get::<RequestBoard>();
        let mut cohort = Self::default();
        for (row, &group) in facilities.group.iter().enumerate() {
            let facility = Account::Facility(row as i32);
            if facilities.owner[row] != OWNER_NPC
                || quarterly_taxpayer(&ctx.world, facility, ctx.turn())
                    != Some(Account::Group(group))
            {
                continue;
            }
            cohort
                .groups
                .insert(group, node_currency(nodes, groups.node[group as usize]));
            cohort.taxpayers.insert(
                facility,
                AnnualOpening {
                    balance: facilities.cash[row] + board.escrow_of(row as i32),
                    currency: node_currency(nodes, facilities.node[row]),
                    group,
                },
            );
        }
        for (&row, employment) in &contracts.intermediation.employment {
            let group = employment.employer;
            if cohort.groups.contains_key(&group) {
                let actor = Account::Merchant(row);
                assert_eq!(
                    quarterly_taxpayer(&ctx.world, actor, ctx.turn()),
                    Some(Account::Group(group))
                );
                let row = row as usize;
                cohort.taxpayers.insert(
                    actor,
                    AnnualOpening {
                        balance: agents.cash[row],
                        currency: node_currency(nodes, agents.home[row]),
                        group,
                    },
                );
            }
        }
        cohort
    }
}

#[derive(Default)]
struct CurrencyReceipts {
    annual_facility: i64,
    annual_hired: i64,
    p1_facility: i64,
    p1_hired: i64,
    treasury_payments: i64,
    treasury_refunds: i64,
    row_tax_funding: i64,
}

#[derive(Default)]
struct TaxEvidence {
    currencies: BTreeMap<i32, CurrencyReceipts>,
    dividends: BTreeMap<Account, i64>,
    row_tax_funding: BTreeMap<Account, i64>,
}

impl TaxEvidence {
    fn record_p1(
        &mut self,
        ctx: &SimContext,
        cohort: &OpeningCohort,
        journal: &Journal,
        start: usize,
        operating_weeks: bool,
    ) {
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let records = journal.records();
        for (index, record) in records.iter().enumerate().skip(start) {
            match (record.kind, record.payer, record.payee) {
                (TransferKind::Dividend, facility @ Account::Facility(_), _)
                    if operating_weeks && cohort.taxpayers.contains_key(&facility) =>
                {
                    *self.dividends.entry(facility).or_default() += record.amount;
                }
                (TransferKind::Tax, payer, Account::Noble(_)) if operating_weeks => {
                    if let Account::Group(id) = payer {
                        if let Some(&currency) = cohort.groups.get(&id) {
                            self.currencies.entry(currency).or_default().p1_facility +=
                                record.amount;
                        }
                        continue;
                    }
                    let Some(opening) = cohort.taxpayers.get(&payer) else {
                        continue;
                    };
                    let receipts = self.currencies.entry(opening.currency).or_default();
                    match payer {
                        Account::Facility(_) => receipts.p1_facility += record.amount,
                        Account::Merchant(_) => receipts.p1_hired += record.amount,
                        _ => unreachable!("annual counterfactual payer"),
                    }
                }
                (TransferKind::CompanyTax, group @ Account::Group(id), treasury) => {
                    let Some(&currency) = cohort.groups.get(&id) else {
                        continue;
                    };
                    assert_treasury_currency(nodes, banks, treasury, currency);
                    self.currencies
                        .entry(currency)
                        .or_default()
                        .treasury_payments += record.amount;
                    if !operating_weeks {
                        continue;
                    }
                    // Local company tax posts any merchant funding immediately before the payment.
                    // A wage, operating payment or formation has its own cash legs.
                    let mut drawn = 0;
                    for (_, source) in (start..index)
                        .rev()
                        .map(|source_index| (source_index, &records[source_index]))
                        .take_while(|(source_index, source)| {
                            source.turn == record.turn
                                && source.kind == TransferKind::InternalFunding
                                && source.payee == group
                                && matches!(source.payer, Account::Merchant(_))
                                && !journal.carriage_links().contains_key(source_index)
                        })
                    {
                        let opening = &cohort.taxpayers[&source.payer];
                        assert_eq!(opening.group, id);
                        assert_eq!(opening.currency, currency);
                        *self.row_tax_funding.entry(source.payer).or_default() += source.amount;
                        drawn += source.amount;
                    }
                    assert!(drawn <= record.amount);
                    self.currencies.entry(currency).or_default().row_tax_funding += drawn;
                }
                (TransferKind::CompanyTaxRefund, treasury, Account::Group(id)) => {
                    let Some(&currency) = cohort.groups.get(&id) else {
                        continue;
                    };
                    assert_treasury_currency(nodes, banks, treasury, currency);
                    self.currencies
                        .entry(currency)
                        .or_default()
                        .treasury_refunds += record.amount;
                }
                _ => (),
            }
        }
    }
}

fn assert_treasury_currency(
    nodes: &NodeTable,
    banks: &NodeBanks,
    treasury: Account,
    currency: i32,
) {
    let Account::BankReserve(nation) = treasury else {
        panic!("opening facility tax must settle with the national treasury: {treasury:?}");
    };
    assert_eq!(
        node_currency(nodes, banks.nation_node(nodes, nation)),
        currency
    );
}

fn opening_evidence(dataset: &str, ctx: &SimContext) {
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let groups = ctx.world.get::<GroupTable>();
    let agents = ctx.world.get::<AgentTable>();
    let contracts = ctx.world.get::<ContractTable>();
    assert_eq!(ctx.turn(), 0);
    assert_eq!(contracts.version(), 11, "Step 13 adds no saved fields");

    // The base seeding pass creates no specialist groups, so these rows all come from R1.
    let mut specialists = 0;
    let mut cashless = 0;
    let mut traders = 0;
    let mut carriers = 0;
    for (&kind, &cash) in groups.kind.iter().zip(&groups.cash) {
        if matches!(kind, KIND_TRADING_COMPANY | KIND_CARRIER) {
            assert!(cash >= 0);
            specialists += 1;
            cashless += usize::from(cash == 0);
            traders += usize::from(kind == KIND_TRADING_COMPANY);
            carriers += usize::from(kind == KIND_CARRIER);
        }
    }
    let ratio = ratio_text(cashless as i64, specialists as i64);
    println!(
        "OPENING_SPECIALISTS {dataset} traders={traders} carriers={carriers} cashless={cashless} total={specialists} ratio={ratio}"
    );

    let mut rows_by_nation = BTreeMap::<_, i64>::new();
    for &home in &agents.home {
        if home >= 0 {
            *rows_by_nation
                .entry(banks.nation_of(nodes, home))
                .or_default() += 1;
        }
    }
    let opening = &contracts.intermediation.opening_utilisation;
    assert_eq!(opening.len(), banks.nation_count(nodes) as usize);
    let quarter = i64::from(WEEKS_PER_QUARTER);
    for (&nation, observation) in opening {
        let key = nodes.key_of(banks.nation_node(nodes, nation));
        let home_rows = rows_by_nation.get(&nation).copied().unwrap_or_default();
        let weeks = observation.numerator;
        let available = observation.denominator;
        assert_eq!(available, home_rows * quarter);
        let clamped = weeks.clamp(available / quarter, available);
        let ratio = ratio_text(clamped, available);
        println!(
            "OPENING_V54 {dataset} nation={key} trip_weeks={weeks} home_rows={home_rows} available_weeks={available} ratio={ratio}"
        );
    }
}

fn ratio_text(numerator: i64, denominator: i64) -> String {
    if denominator == 0 {
        "undefined".to_string()
    } else {
        format!("{numerator}/{denominator}")
    }
}

fn shadow_annual_close(ctx: &mut SimContext, cohort: &OpeningCohort, tax: &mut TaxEvidence) {
    for (&actor, opening) in &cohort.taxpayers {
        match actor {
            Account::Facility(row) => {
                assert_eq!(
                    ctx.world.get::<FacilityTable>().owner[row as usize],
                    OWNER_NPC
                );
                let books = ctx.world.get_mut::<IncomeTaxState>();
                assert!(books.opened);
                books.facility_start[row as usize] = opening.balance;
                books.facility_dividends[row as usize] =
                    tax.dividends.get(&actor).copied().unwrap_or_default();
            }
            Account::Merchant(row) => {
                let agents = ctx.world.get_mut::<AgentTable>();
                assert_eq!(agents.owner[row as usize], OWNER_NPC);
                let restored = tax.row_tax_funding.get(&actor).copied().unwrap_or_default();
                transfer(
                    &mut ctx.world,
                    Account::Genesis,
                    actor,
                    restored,
                    TransferKind::Seeding,
                );
                let books = ctx.world.get_mut::<IncomeTaxState>();
                assert!(books.opened);
                books.merchant_start[row as usize] = opening.balance;
            }
            _ => unreachable!("annual counterfactual payer"),
        }
        let start = ctx.world.journal.records().len();
        let paid = close_annual_tax_window(ctx, actor);
        let entries = &ctx.world.journal.records()[start..];
        assert!(entries
            .iter()
            .all(|entry| entry.kind == TransferKind::Tax && entry.payer == actor));
        assert_eq!(entries.iter().map(|entry| entry.amount).sum::<i64>(), paid);
        let nobles = entries
            .iter()
            .filter(|entry| matches!(entry.payee, Account::Noble(_)))
            .map(|entry| entry.amount)
            .sum::<i64>();
        let receipts = tax.currencies.entry(opening.currency).or_default();
        match actor {
            Account::Facility(_) => receipts.annual_facility += nobles,
            Account::Merchant(_) => receipts.annual_hired += nobles,
            _ => unreachable!("annual counterfactual payer"),
        }
    }
}

fn report_p1(dataset: &str, currency_keys: &[String], receipts: &mut TaxEvidence) {
    for (currency, key) in currency_keys.iter().enumerate() {
        let totals = receipts
            .currencies
            .remove(&(currency as i32))
            .unwrap_or_default();
        let annual = totals.annual_facility + totals.annual_hired;
        let p1 = totals.p1_facility + totals.p1_hired;
        let difference = annual - p1;
        assert_eq!(p1, 0, "the opening quarterly tax must pay no nobles");
        println!(
            "OPENING_P1 {dataset} currency={key} annual_facility={} annual_hired={} annual_total={annual} p1_facility={} p1_hired={} p1_total={p1} noble_fall={difference} treasury_payments={} treasury_refunds={} reversed_row_tax_funding={}",
            totals.annual_facility,
            totals.annual_hired,
            totals.p1_facility,
            totals.p1_hired,
            totals.treasury_payments,
            totals.treasury_refunds,
            totals.row_tax_funding,
        );
    }
    assert!(receipts.currencies.is_empty());
}

#[test]
#[ignore = "report first-quarter R-64 measurements for both shipped data sets"]
fn opening_measurements() {
    for (dataset, path) in [
        ("free", free_data_dir()),
        ("fullscale", fullscale_data_dir()),
    ] {
        let source = FileDataSource::new(path);
        let paused = SimulationBuilder::from_data(&source, 1)
            .unwrap()
            .pause_before_prehistory()
            .unwrap();
        let ctx = paused.context();
        opening_evidence(dataset, ctx);
        let cohort = OpeningCohort::inspect(ctx);
        let nodes = ctx.services.get::<NodeTable>();
        let currency_keys: Vec<_> = (0..nodes.continent_count())
            .map(|currency| {
                nodes
                    .key_of(nodes.level_start(WorldLevel::Continent) + currency)
                    .to_owned()
            })
            .collect();
        let facilities = cohort
            .taxpayers
            .keys()
            .filter(|actor| matches!(actor, Account::Facility(_)))
            .count();
        let hired = cohort.taxpayers.len() - facilities;
        println!(
            "OPENING_P1_COHORT {dataset} seed=1 transport_mode={} groups={} facilities={facilities} hired={hired}",
            ctx.services.database.config.lod_mode,
            cohort.groups.len(),
        );
        let mut tax = TaxEvidence::default();
        if cohort.groups.is_empty() {
            println!(
                "OPENING_P1_EMPTY {dataset} no facility group switched to quarterly tax at opening"
            );
        } else {
            assert!(hired > 0);
            assert!(ctx.services.database.config.world_prehistory_weeks > WEEKS_PER_QUARTER);
            let mut sim = paused.start_prehistory().unwrap();
            for _ in 0..WEEKS_PER_QUARTER {
                history::apply_due(&mut sim.ctx).unwrap();
                sim.pipeline.advance(&mut sim.ctx).unwrap();
            }
            assert_eq!(sim.turn(), WEEKS_PER_QUARTER);

            let ctx = sim.context();
            let closed = ctx
                .world
                .journal_archive
                .read_period(WEEKS_PER_QUARTER - 1)
                .unwrap()
                .expect("first quarter archive");
            tax.record_p1(ctx, &cohort, &closed.journal, 0, true);
            drop(closed);
            tax.record_p1(ctx, &cohort, &ctx.world.journal, 0, true);
            let boundary_start = ctx.world.journal.records().len();
            let original = sim.save();
            let db = (*sim.context().services.database).clone();
            let map = (*sim.context().services.map).clone();

            history::apply_due(&mut sim.ctx).unwrap();
            sim.ctx.events.begin_turn();
            crate::pipeline::begin_turn(&mut sim.ctx).unwrap();
            let ctx = sim.context();
            tax.record_p1(ctx, &cohort, &ctx.world.journal, boundary_start, false);
            drop(sim);

            let mut shadow = Simulation::load(db, map, &original).unwrap();
            assert_eq!(shadow.turn(), WEEKS_PER_QUARTER);
            assert_eq!(shadow.world().get::<ContractTable>().version(), 11);
            shadow_annual_close(shadow.context_mut(), &cohort, &mut tax);
        }
        report_p1(dataset, &currency_keys, &mut tax);
    }
}
