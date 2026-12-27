use super::*;
use crate::agents::groups::KIND_COMPANY;
use crate::agents::intermediation::partnership::rig::without_members;
use crate::agents::intermediation::{CarriageIntake, DebtKind};
use crate::agents::{BankState, IncomeTaxState, NpcLoanTable};
use crate::clock::SimClock;
use crate::economy::MarketStore;
use crate::world::RouteTable;
use crate::Simulation;
use fes_core::testing::free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

pub(super) fn fixture(mode: i32) -> Simulation {
    without_members(fixture_builder(mode).build().unwrap())
}

pub(super) fn seeded_fixture(mode: i32) -> Simulation {
    without_members(fixture_builder(mode).build_seeded_fixture().unwrap())
}

fn fixture_builder(mode: i32) -> crate::SimulationBuilder {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.lod_mode = mode;
    crate::SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
}

pub(super) fn group(ctx: &mut SimContext, node: i32, cash: i64) -> i32 {
    ctx.world
        .get_mut::<GroupTable>()
        .add(KIND_COMPANY, node, -1, cash, false)
}

pub(super) fn reload(sim: &Simulation) -> Simulation {
    let services = &sim.context().services;
    Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap()
}

pub(super) fn at(ctx: &mut SimContext, turn: i32) {
    ctx.world.get_mut::<SimClock>().turn = turn;
    ctx.world.journal.clear();
}

pub(super) fn dated_load(ctx: &SimContext, employer: i32, row: i32) -> DatedHireLoad {
    let home = ctx.world.get::<AgentTable>().home[row as usize];
    let roads = ctx.services.get::<RouteTable>();
    let edge = roads.from.iter().position(|&from| from == home).unwrap();
    let destination = roads.to[edge];
    let duration = roads.travel_turns[edge];
    let good = ctx.world.get::<MarketStore>().cell_good[0];
    DatedHireLoad {
        load: CarriageLoad {
            shipper: Account::Group(employer),
            source_holder: crate::agents::cargo::merchant_holder(row),
            origin: home,
            destination,
            intake: CarriageIntake::MarketShelf,
            good,
            units: 1,
            unit_value: 20,
            latest_deadline: ctx.turn() + duration,
        },
        departure: ctx.turn(),
        available_again: ctx.turn() + duration,
        trip_cost: TaxAmount::from_coins(0),
        outside: None,
    }
}

fn hire_debt_bearing_row(ctx: &mut SimContext) -> (i32, i32, i32, CarriageLoad, i32) {
    at(ctx, 13);
    let row = 0;
    let home = ctx.world.get::<AgentTable>().home[0];
    let initial_group = ctx.world.get::<AgentTable>().group[0];
    let employer = group(ctx, home, 500_000);
    ctx.world.get_mut::<AgentTable>().cash[0] = 100;
    let count = ctx.world.get::<AgentTable>().count();
    let income = ctx.world.get_mut::<IncomeTaxState>();
    income.merchant_start.resize(count, 0);
    income.opened = true;
    ctx.world.get_mut::<NpcLoanTable>().add(
        crate::agents::bank_npc::merchant_borrower(row),
        0,
        20,
        5,
    );
    let load = dated_load(ctx, employer, row);
    let trip = load.load;
    let duration = load.available_again - load.departure;
    queue_quarter_hire(
        ctx,
        HireRequest {
            row,
            employer,
            loads: vec![load],
        },
    )
    .unwrap();
    assert_eq!(payroll_employer(&ctx.world, row), None);
    crate::pipeline::begin_turn(ctx).unwrap();

    let agents = ctx.world.get::<AgentTable>();
    assert_eq!(agents.group[0], employer);
    assert_eq!(payroll_employer(&ctx.world, row), Some(employer));
    assert_eq!(agents.association[0], -1);
    let table = ctx.world.get::<ContractTable>();
    assert_eq!(
        table.intermediation.employment[&0].pre_hire_group,
        Some(initial_group)
    );
    assert_eq!(ctx.world.get::<NpcLoanTable>().balance[0], 20);
    assert!(ctx.world.journal.records().iter().any(|r| {
        r.payer == Account::Merchant(0) && r.kind == TransferKind::Tax && r.amount > 0
    }));
    let payment = ctx
        .world
        .journal
        .records()
        .iter()
        .find(|r| {
            r.payer == Account::Group(employer)
                && r.payee == Account::Group(initial_group)
                && r.kind == TransferKind::Transfer
        })
        .unwrap();
    assert!(payment.amount > 0);
    (employer, initial_group, home, trip, duration)
}

fn assert_hired_row_delivers_foreign_stock(
    ctx: &mut SimContext,
    employer: i32,
    home: i32,
    trip: CarriageLoad,
    duration: i32,
) {
    let row = 0;
    // The caller assigns already owned stock to the hired row. Reuse the
    // dated road and make its receiving market a separate currency area.
    let good = ctx.world.get::<MarketStore>().cell_good
        [ctx.world.get::<MarketStore>().market_cell_start[trip.destination as usize] as usize];
    let owner = Account::Group(employer);
    let home_currency = node_currency(ctx.services.get::<NodeTable>(), home);
    let currencies = ctx.services.get::<NodeTable>().continent_count();
    assert!(currencies > 1);
    let foreign = (home_currency + 1) % currencies;
    ctx.services.get_mut::<NodeTable>().continent[trip.destination as usize] = foreign;
    let holder = crate::agents::cargo::merchant_holder(row);
    ctx.world
        .get_mut::<crate::agents::CargoTable>()
        .add_titled_lot(
            holder,
            good,
            owner,
            None,
            crate::agents::cargo::CargoLot::loaded(3, None, home),
        );
    let departure = 14;
    let arrival = departure + duration;
    {
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.destination[0] = trip.destination;
        agents.arrival_turn[0] = arrival;
        agents.cash[0] = 0;
    }
    ctx.world.get_mut::<GroupTable>().cash[employer as usize] = 0;
    at(ctx, departure);
    super::super::run_payroll(
        &mut ctx.world,
        ctx.services.get::<NodeTable>(),
        2,
        None,
        Some(13),
    );
    assert!(ctx
        .world
        .get::<ContractTable>()
        .intermediation
        .debts
        .iter()
        .any(|claim| {
            claim.kind == DebtKind::Wage
                && claim.row == Some(row)
                && claim.debtor == owner
                && claim.outstanding == 2
        }));
    at(ctx, arrival);
    use crate::pipeline::System;
    crate::agents::merchants::MerchantSystem::default()
        .execute(ctx)
        .unwrap();
    let shelf = ctx.world.get::<MarketStore>();
    let cell = shelf
        .try_find_cell(trip.destination as usize, good)
        .unwrap();
    assert_eq!(shelf.owned_by(cell, owner), 3);
    assert_eq!(ctx.world.get::<AgentTable>().destination[0], -1);
}

fn assert_release_pays_market_value(ctx: &mut SimContext, employer: i32, initial_group: i32) {
    let row = 0;
    at(ctx, 26);
    // Fund a positive exit value after the zero-cash payroll fixture.
    ctx.world.get_mut::<AgentTable>().cash[0] = 100;
    ctx.world.get_mut::<GroupTable>().cash[initial_group as usize] = 500_000;
    let market_nav = row_transfer_values(ctx, row, employer, currency(ctx, employer))
        .unwrap()
        .market;
    assert!(market_nav > 0);
    assert!(row_available(ctx, row));
    queue_quarter_release(ctx, row).unwrap();
    crate::pipeline::begin_turn(ctx).unwrap();
    assert_eq!(ctx.world.get::<AgentTable>().group[0], initial_group);
    assert_eq!(payroll_employer(&ctx.world, row), None);
    assert_eq!(ctx.world.get::<NpcLoanTable>().balance[0], 20);
    assert!(ctx.world.journal.records().iter().any(|r| {
        r.payer == Account::Group(initial_group)
            && r.payee == Account::Group(employer)
            && r.kind == TransferKind::Transfer
            && r.amount == market_nav
    }));
}

#[test]
fn a_dormant_row_can_be_hired() {
    use crate::agents::merchants::exits::dormancy::{enter_dormancy, is_dormant};
    let mut sim = seeded_fixture(1);
    let ctx = sim.context_mut();
    enter_dormancy(ctx, 0);
    assert!(is_dormant(&ctx.world, 0));
    let (employer, ..) = hire_debt_bearing_row(ctx);
    assert_eq!(payroll_employer(&ctx.world, 0), Some(employer));
    assert!(!is_dormant(&ctx.world, 0));
}

#[test]
fn opening_hire_values_a_debt_bearing_row_and_preserves_its_loan() {
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        let ctx = sim.context_mut();
        let (employer, initial_group, home, trip, duration) = hire_debt_bearing_row(ctx);
        assert_hired_row_delivers_foreign_stock(ctx, employer, home, trip, duration);
        assert_release_pays_market_value(ctx, employer, initial_group);
    }
}

/// The price of an entry or a takeover need not be a multiple of what a coin of the payer buys.
#[test]
fn a_consideration_is_paid_exactly_with_a_dear_coin() {
    let mut sim = fixture(1);
    let ctx = sim.context_mut();
    at(ctx, 13);
    let nodes = ctx.services.get::<NodeTable>();
    let home = ctx.world.get::<AgentTable>().home[0];
    let mut all = 0..nodes.count() as i32;
    let abroad = all.find(|&node| node_currency(nodes, node) != node_currency(nodes, home));
    let (payer, receiver) = (group(ctx, home, 1_000), group(ctx, abroad.unwrap(), 0));
    let pair = [payer, receiver].map(|group| currency(ctx, group) as usize);
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates[pair[0]] = fes_core::Fx::from_int(3);
    rates[pair[1]] = fes_core::Fx::ONE;
    let bank = ctx.world.get_mut::<BankState>();
    bank.international_reserve.fill(10_000);
    let fee = ctx.services.database.config.exchange_fee;
    let mut held = [1_000, 0];
    for amount in [99, 100, 101] {
        for post in [false, true] {
            let source = (amount + 2) / 3;
            let cost = source + fee.mul_int(source);
            if post {
                assert!(pay_consideration(ctx, payer, receiver, amount), "{amount}");
                held = [held[0] - cost, held[1] + amount];
            } else {
                let ask = |promised| consideration_cost(ctx, payer, receiver, amount, promised);
                let spare = held[0] - cost;
                assert_eq!(
                    [0, spare, spare + 1].map(ask),
                    [Some(cost), Some(cost), None]
                );
            }
            let cash = &ctx.world.get::<GroupTable>().cash;
            assert_eq!([payer, receiver].map(|group| cash[group as usize]), held);
        }
    }
    let bank = ctx.world.get_mut::<BankState>();
    bank.international_reserve[pair[1]] = 99;
    ctx.world.exchange_budget = None;
    assert_eq!(consideration_cost(ctx, payer, receiver, 100, 0), None);
    assert!(!pay_consideration(ctx, payer, receiver, 100));
    let cash = &ctx.world.get::<GroupTable>().cash;
    assert_eq!([payer, receiver].map(|group| cash[group as usize]), held);
}

#[test]
fn unfunded_ordinary_hire_is_deferred_and_negative_exit_needs_a_latch() {
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        let ctx = sim.context_mut();
        // This fixture supplies its hire and release requests explicitly.
        ctx.world.get_mut::<AgentTable>().mode.fill(0);
        at(ctx, 13);
        let home = ctx.world.get::<AgentTable>().home[0];
        let initial_group = ctx.world.get::<AgentTable>().group[0];
        let employer = group(ctx, home, 0);
        ctx.world.get_mut::<AgentTable>().cash[0] = 100;
        let load = dated_load(ctx, employer, 0);
        queue_quarter_hire(
            ctx,
            HireRequest {
                row: 0,
                employer,
                loads: vec![load],
            },
        )
        .unwrap();
        crate::pipeline::begin_turn(ctx).unwrap();
        assert_eq!(payroll_employer(&ctx.world, 0), None);
        assert!(ctx.world.journal.records().is_empty());

        ctx.world.get_mut::<AgentTable>().group[0] = employer;
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                0,
                Employment {
                    employer,
                    pre_hire_group: Some(initial_group),
                },
            );
        ctx.world.get_mut::<NpcLoanTable>().add(
            crate::agents::bank_npc::merchant_borrower(0),
            0,
            5_000_000,
            5,
        );
        ctx.world.get_mut::<GroupTable>().cash[initial_group as usize] = 0;
        queue_quarter_release(ctx, 0).unwrap();
        crate::pipeline::begin_turn(ctx).unwrap();
        assert_eq!(payroll_employer(&ctx.world, 0), Some(employer));

        at(ctx, 26);
        ctx.world.get_mut::<ContractTable>().dismissals.insert(
            0,
            super::super::Dismissal {
                employer,
                weeks: 14,
                reserve_only_weeks: 0,
                last_week: 25,
                trigger: Some(25),
                pending: false,
                cause: crate::agents::intermediation::DismissalCause::Wage,
            },
        );
        crate::pipeline::begin_turn(ctx).unwrap();
        assert_eq!(opening_employment(ctx).forced_releases, 1);
        assert_eq!(ctx.world.get::<AgentTable>().group[0], initial_group);
        assert_eq!(payroll_employer(&ctx.world, 0), None);
        assert_eq!(ctx.world.get::<NpcLoanTable>().balance[0], 5_000_000);
        assert!(ctx.world.journal.records().is_empty());
    }
}

#[test]
fn deferred_competing_hire_keeps_its_annual_cash_reference() {
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        let ctx = sim.context_mut();
        at(ctx, 13);
        let home = ctx.world.get::<AgentTable>().home[0];
        let employer = group(ctx, home, 0);
        let count = ctx.world.get::<AgentTable>().count();
        let previous = ctx.world.get::<AgentTable>().group[0];
        {
            let agents = ctx.world.get_mut::<AgentTable>();
            for row in [0, 1] {
                agents.group[row] = previous;
                agents.home[row] = home;
                agents.node[row] = home;
                agents.cash[row] = 100;
                agents.vehicle[row] = agents.vehicle[0];
                agents.destination[row] = -1;
            }
            agents.owner[1] = OWNER_NPC;
        }
        let income = ctx.world.get_mut::<IncomeTaxState>();
        income.opened = true;
        income.merchant_start.resize(count, 0);
        let market = row_transfer_values(ctx, 0, previous, currency(ctx, previous))
            .unwrap()
            .market;
        ctx.world.get_mut::<GroupTable>().cash[employer as usize] = market;
        for row in [1, 0] {
            let load = dated_load(ctx, employer, row);
            queue_quarter_hire(
                ctx,
                HireRequest {
                    employer,
                    row,
                    loads: vec![load],
                },
            )
            .unwrap();
        }
        crate::pipeline::begin_turn(ctx).unwrap();
        assert_eq!(payroll_employer(&ctx.world, 0), Some(employer));
        assert_eq!(payroll_employer(&ctx.world, 1), None);
        assert_eq!(ctx.world.get::<AgentTable>().cash[1], 100);
        assert_eq!(ctx.world.get::<IncomeTaxState>().merchant_start[1], 0);
        assert!(!ctx
            .world
            .journal
            .records()
            .iter()
            .any(|r| r.payer == Account::Merchant(1)));
    }
}

fn seed_forced_release(
    ctx: &mut SimContext,
    employer: i32,
    receiver: i32,
    local: i32,
    (merchant, household, treasury): (Account, Account, Account),
) {
    use crate::agents::intermediation::{Debt, Dismissal};
    let table = ctx.world.get_mut::<ContractTable>();
    table.intermediation.employment.insert(
        0,
        Employment {
            employer,
            pre_hire_group: Some(receiver),
        },
    );
    table.dismissals.insert(
        0,
        Dismissal {
            employer,
            weeks: 2,
            last_week: 12,
            reserve_only_weeks: 0,
            trigger: Some(12),
            pending: false,
            cause: crate::agents::intermediation::DismissalCause::Wage,
        },
    );
    for (debtor, creditor, kind, outstanding) in [
        (Account::Group(employer), household, DebtKind::Wage, 10),
        (merchant, treasury, DebtKind::Tax, 5),
    ] {
        table.intermediation.debts.push(Debt {
            debtor,
            creditor,
            kind,
            currency: local,
            accrual_turn: 12,
            row: Some(0),
            outstanding,
        });
    }
}

#[test]
fn funded_forced_opening_pays_v44_under_original_owner_then_changes_group() {
    use crate::stats::transfer;

    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        at(ctx, 13);
        let home = ctx.world.get::<AgentTable>().home[0];
        let receiver = group(ctx, home, 100_000);
        let employer = group(ctx, home, 20);
        let local = currency(ctx, employer);
        let merchant = Account::Merchant(0);
        let household = Account::Households(home);
        let treasury = crate::agents::money_ledger::state_account(
            ctx.services.get::<NodeTable>(),
            ctx.services.get::<crate::world::NodeBanks>(),
            home,
        );
        ctx.world.get_mut::<AgentTable>().group[0] = employer;
        ctx.world.get_mut::<AgentTable>().cash[0] = 50;
        seed_forced_release(
            ctx,
            employer,
            receiver,
            local,
            (merchant, household, treasury),
        );

        crate::pipeline::begin_turn(ctx).unwrap();
        assert_eq!(opening_employment(ctx).forced_releases, 1);
        assert_eq!(ctx.world.get::<AgentTable>().group[0], receiver);
        assert_eq!(
            transfer(
                &mut ctx.world,
                merchant,
                household,
                4,
                TransferKind::Purchase
            ),
            4
        );
        let check = |stats: &crate::stats::aggregate::QuarterStats| {
            assert_eq!(
                stats.by_group[employer as usize].by_node[&home].cash_paid
                    [&TransferKind::CompanyTax],
                5
            );
            assert_eq!(
                stats.by_group[receiver as usize].by_node[&home].cash_paid[&TransferKind::Purchase],
                4
            );
        };
        let current = |sim: &Simulation| {
            let ctx = sim.context();
            crate::stats::aggregate::current_quarter(&ctx.world, ctx.services.get::<NodeTable>())
        };
        check(&current(&sim));
        let mut sim = reload(&sim);
        check(&current(&sim));
        let ctx = sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = 25;
        crate::stats::finish_turn(ctx);
        let archived = ctx.world.journal_archive.read_period(25).unwrap().unwrap();
        check(&crate::stats::aggregate::fold_archived_quarter(ctx, &archived, 25).unwrap());
    }
}

#[test]
fn unfunded_positive_release_transfers_book_value_and_taxes_once() {
    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        at(ctx, 13);
        let home = ctx.world.get::<AgentTable>().home[0];
        let receiver = group(ctx, home, 0);
        let employer = ctx.world.get_mut::<GroupTable>().add(
            crate::agents::groups::KIND_TRADING_COMPANY,
            home,
            -1,
            0,
            false,
        );
        {
            let agents = ctx.world.get_mut::<AgentTable>();
            agents.group[0] = employer;
            agents.cash[0] = 100;
        }
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                0,
                Employment {
                    employer,
                    pre_hire_group: Some(receiver),
                },
            );
        let award = row_transfer_values(ctx, 0, employer, currency(ctx, employer)).unwrap();
        assert!(award.market > 0 && award.book.raw() > 0);
        queue_quarter_release(ctx, 0).unwrap();
        crate::pipeline::begin_turn(ctx).unwrap();

        assert_eq!(ctx.world.get::<AgentTable>().group[0], receiver);
        assert_eq!(payroll_employer(&ctx.world, 0), None);
        let tax_paid: i64 = ctx
            .world
            .journal
            .records()
            .iter()
            .filter(|record| {
                record.payer == Account::Merchant(0) && record.kind == TransferKind::Tax
            })
            .map(|record| record.amount)
            .sum();
        let remaining = ctx.world.get::<AgentTable>().cash[0];
        assert!(tax_paid > 0);
        assert_eq!(tax_paid + remaining, 100);
        assert_eq!(
            ctx.world.get::<IncomeTaxState>().merchant_start[0],
            remaining
        );
        assert!(!ctx
            .world
            .journal
            .records()
            .iter()
            .any(|r| r.kind == TransferKind::Transfer));
    }
}

fn payroll_with_conversion(ctx: &mut SimContext) -> i64 {
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let paid = super::super::run_payroll(
        &mut ctx.world,
        ctx.services.get::<NodeTable>(),
        2,
        Some(&mut super::super::Conversion {
            budget: &mut budget,
            fee_rate: fes_core::Fx::ZERO,
        }),
        Some(13),
    );
    budget.put_back(&mut ctx.world);
    paid
}

#[test]
fn reserve_shortfall_crosses_v53_at_fourteen_and_survives_catch_up() {
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        let ctx = sim.context_mut();
        let home = ctx.world.get::<AgentTable>().home[0];
        let nodes = ctx.services.get::<NodeTable>();
        let destination_currency = node_currency(nodes, home);
        let foreign = (0..nodes.count() as i32)
            .find(|&node| {
                nodes.ancestor_at(node, fes_core::WorldLevel::Nation) >= 0
                    && node_currency(nodes, node) != destination_currency
            })
            .unwrap();
        let employer = group(ctx, foreign, 500_000);
        ctx.world.get_mut::<AgentTable>().cash[0] = 0;
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                0,
                Employment {
                    employer,
                    pre_hire_group: None,
                },
            );
        ctx.world.get_mut::<BankState>().international_reserve[destination_currency as usize] = 0;
        for turn in 1..=14 {
            at(ctx, turn);
            payroll_with_conversion(ctx);
            let dismissal = &ctx.world.get::<ContractTable>().dismissals[&0];
            assert_eq!(
                (dismissal.weeks, dismissal.reserve_only_weeks),
                (turn, turn)
            );
            assert_eq!(dismissal.trigger, (turn == 14).then_some(turn));
        }
        let mut loaded = reload(&sim);
        let ctx = loaded.context_mut();
        assert_eq!(
            ctx.world.get::<ContractTable>().dismissals[&0].reserve_only_weeks,
            14
        );
        at(ctx, 15);
        ctx.world.get_mut::<BankState>().international_reserve[destination_currency as usize] =
            500_000;
        assert_eq!(payroll_with_conversion(ctx), 30);
        assert_eq!(
            ctx.world.get::<ContractTable>().dismissals[&0].trigger,
            Some(14)
        );
        at(ctx, 26);
        crate::pipeline::begin_turn(ctx).unwrap();
        assert_eq!(opening_employment(ctx).forced_releases, 1);
        assert_eq!(opening_employment(ctx).insolvent_pending, 0);
        assert_eq!(payroll_employer(&ctx.world, 0), None);
        assert!(!ctx
            .world
            .get::<ContractTable>()
            .intermediation
            .debts
            .iter()
            .any(|d| d.kind == DebtKind::Wage));
    }
}
