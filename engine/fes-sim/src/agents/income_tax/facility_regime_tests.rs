use super::*;
use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
use crate::agents::intermediation::carriage::CarriageLoad;
use crate::agents::intermediation::partnership::rig::without_members;
use crate::agents::intermediation::tax::{settle_weekly_company_tax, TaxEntryKind, TaxQuarterKey};
use crate::agents::intermediation::{
    queue_quarter_hire, queue_quarter_release, CarriageIntake, DatedHireLoad, Employment,
    HireRequest,
};
use crate::agents::regional_guilds::guild_region;
use crate::agents::GroupTable;
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::markets::InventoryBasis;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::settlement::{acquisition_basis, note_inventory_sale_cost};
use crate::economy::MarketStore;
use crate::pipeline::begin_turn;
use crate::stats::transfer;
use crate::stats::GoodsRecord;
use crate::world::RouteTable;
use crate::{SimClock, Simulation, SimulationBuilder};
use fes_core::testing::free_data_dir;
use fes_data::{FileDataSource, MapDef};

fn fixture(mode: i32) -> Simulation {
    without_members(fixture_builder(mode).build().unwrap())
}

fn fixture_builder(mode: i32) -> SimulationBuilder {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.lod_mode = mode;
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
}

fn reload(sim: &Simulation) -> Simulation {
    let services = &sim.context().services;
    Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap()
}

fn at(ctx: &mut SimContext, turn: i32) {
    ctx.world.get_mut::<SimClock>().turn = turn;
}

/// The merchant guild of the recipient's region pays, and is given the coins for it.
fn pay_claim(ctx: &mut SimContext, recipient: Account, amount: i64) {
    let region = guild_region(ctx.services.get(), recipient.node(&ctx.world));
    let guild = ctx.world.get::<GroupTable>().merchant_guild_of(region);
    let insurer = Account::Group(guild.expect("a merchant guild of the region"));
    transfer(
        &mut ctx.world,
        Account::Genesis,
        insurer,
        amount,
        TransferKind::Seeding,
    );
    assert_eq!(
        transfer(
            &mut ctx.world,
            insurer,
            recipient,
            amount,
            TransferKind::Claim
        ),
        amount
    );
}

fn settle_company_week(ctx: &mut SimContext) {
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    settle_weekly_company_tax(
        &mut ctx.world,
        ctx.services.get::<NodeTable>(),
        &mut Conversion {
            budget: &mut budget,
            fee_rate: ctx.services.database.config.exchange_fee,
        },
        &ctx.services.database.config.regional,
        ctx.services.fork_join,
    )
    .unwrap();
    budget.put_back(&mut ctx.world);
}

struct FacilityUnit {
    facility: i32,
    group: i32,
    hired: i32,
    independent: i32,
}

impl FacilityUnit {
    fn new(ctx: &mut SimContext) -> Self {
        let facilities = ctx.world.get::<FacilityTable>();
        let row = (0..facilities.count())
            .find(|&row| facilities.owner[row] == OWNER_NPC)
            .unwrap();
        let node = facilities.node[row];
        let group =
            ctx.world
                .get_mut::<GroupTable>()
                .add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false);
        let facilities = ctx.world.get_mut::<FacilityTable>();
        facilities.group[row] = group;
        facilities.cash[row] = 500;
        let agents = ctx.world.get_mut::<AgentTable>();
        let mut npc = (0..agents.count()).filter(|&row| agents.owner[row] == OWNER_NPC);
        let hired = npc.next().unwrap();
        let independent = npc.next().unwrap();
        agents.group[hired] = group;
        agents.group[independent] = group;
        with_books(&mut ctx.world, |books, facilities, agents, board| {
            books.ensure_rows(facilities, agents);
            books.open_books(facilities, agents, board);
        });
        Self {
            facility: row as i32,
            group,
            hired: hired as i32,
            independent: independent as i32,
        }
    }

    fn employ(&self, ctx: &mut SimContext, row: i32) {
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                row,
                Employment {
                    employer: self.group,
                    pre_hire_group: None,
                },
            );
    }

    fn facility(&self) -> Account {
        Account::Facility(self.facility)
    }

    fn group(&self) -> Account {
        Account::Group(self.group)
    }

    fn queue_replacement(&self, ctx: &mut SimContext) {
        let row = self.independent;
        let node = ctx.world.get::<AgentTable>().node[row as usize];
        let routes = ctx.services.get::<RouteTable>();
        let edge = routes.from.iter().position(|&from| from == node).unwrap();
        let duration = routes.travel_turns[edge];
        let available_again = ctx.turn() + duration;
        let load = DatedHireLoad {
            load: CarriageLoad {
                shipper: self.group(),
                source_holder: crate::agents::cargo::merchant_holder(row),
                origin: node,
                destination: routes.to[edge],
                intake: CarriageIntake::MarketShelf,
                good: ctx.world.get::<MarketStore>().cell_good[0],
                units: 1,
                unit_value: 20,
                latest_deadline: available_again,
            },
            departure: ctx.turn(),
            available_again,
            trip_cost: TaxAmount::from_coins(0),
            outside: None,
        };
        queue_quarter_hire(
            ctx,
            HireRequest {
                employer: self.group,
                row,
                loads: vec![load],
            },
        )
        .unwrap();
    }
}

fn seed_q3_profits(
    ctx: &mut SimContext,
    unit: &FacilityUnit,
    hired: Account,
    independent: Account,
) {
    transfer(
        &mut ctx.world,
        Account::Genesis,
        unit.facility(),
        100,
        TransferKind::Seeding,
    );
    let dividend = transfer(
        &mut ctx.world,
        unit.facility(),
        unit.group(),
        40,
        TransferKind::Dividend,
    );
    let books = ctx.world.get_mut::<IncomeTaxState>();
    books.facility_dividends[unit.facility as usize] += dividend;
    for (actor, profit) in [(hired, 90), (independent, 70)] {
        transfer(
            &mut ctx.world,
            Account::Genesis,
            actor,
            profit,
            TransferKind::Seeding,
        );
    }
    begin_turn(ctx).unwrap();
    assert_eq!(quarterly_taxpayer(&ctx.world, hired, ctx.turn()), None);
    assert_eq!(
        quarterly_taxpayer(&ctx.world, unit.facility(), ctx.turn()),
        None
    );
}

fn assert_q3_annual_close(
    ctx: &mut SimContext,
    unit: &FacilityUnit,
    hired: Account,
    independent: Account,
    mode: i32,
) {
    at(ctx, WEEKS_PER_QUARTER * 2);
    let before = ctx.world.journal.records().len();
    begin_turn(ctx).unwrap();
    let rate = ctx.services.database.config.tax_company;
    let paid: Vec<_> = ctx.world.journal.records()[before..]
        .iter()
        .filter(|entry| entry.kind == TransferKind::Tax)
        .collect();
    for (payer, taxable) in [(unit.facility(), 100), (hired, 90), (independent, 0)] {
        assert_eq!(
            paid.iter()
                .filter(|entry| entry.payer == payer)
                .map(|entry| entry.amount)
                .sum::<i64>(),
            rate.mul_int(taxable),
            "annual close for {payer:?} in mode {mode}"
        );
    }
    assert!(paid.iter().all(|entry| matches!(
        entry.payee,
        Account::Noble(_) | Account::BankReserve(_) | Account::InternationalReserve(_)
    )));
    assert_eq!(
        paid.iter()
            .filter(|entry| matches!(entry.payee, Account::Noble(_)))
            .map(|entry| entry.amount)
            .sum::<i64>()
            + paid
                .iter()
                .filter(|entry| !matches!(entry.payee, Account::Noble(_)))
                .map(|entry| entry.amount)
                .sum::<i64>(),
        rate.mul_int(100) + rate.mul_int(90)
    );
    for actor in [unit.facility(), unit.group(), hired] {
        assert_eq!(
            quarterly_taxpayer(&ctx.world, actor, ctx.turn()),
            Some(unit.group())
        );
    }
    assert_eq!(
        quarterly_taxpayer(&ctx.world, independent, ctx.turn()),
        None
    );
    let books = ctx.world.get::<IncomeTaxState>();
    assert_eq!(books.facility_dividends[unit.facility as usize], 0);
    assert_eq!(
        books.facility_start[unit.facility as usize],
        560 - rate.mul_int(100)
    );
}

fn assert_q3_postings(
    ctx: &mut SimContext,
    unit: &FacilityUnit,
    hired: Account,
    independent: Account,
) {
    for actor in [unit.facility(), unit.group(), hired, independent] {
        pay_claim(ctx, actor, 100);
    }
    // A payment from an annual row is external even with the same owning group.
    assert_eq!(
        transfer(
            &mut ctx.world,
            independent,
            unit.facility(),
            10,
            TransferKind::CarriageDamages,
        ),
        10
    );
    transfer(
        &mut ctx.world,
        unit.facility(),
        unit.group(),
        30,
        TransferKind::Dividend,
    );
    settle_company_week(ctx);
    let ledger = &ctx.world.get::<ContractTable>().company_tax;
    let period = ledger.period_at(unit.group(), ctx.turn()).unwrap();
    let postings: Vec<_> = ledger
        .accruals()
        .iter()
        .filter(|entry| entry.period == period)
        .map(|entry| (entry.actor, entry.kind, entry.amount))
        .collect();
    assert_eq!(
        postings,
        [
            (
                unit.facility(),
                TaxEntryKind::InsuranceIncome,
                TaxAmount::from_coins(100)
            ),
            (
                unit.group(),
                TaxEntryKind::InsuranceIncome,
                TaxAmount::from_coins(100)
            ),
            (
                hired,
                TaxEntryKind::InsuranceIncome,
                TaxAmount::from_coins(100)
            ),
            (
                unit.facility(),
                TaxEntryKind::CompensationIncome,
                TaxAmount::from_coins(10)
            ),
        ]
    );
}

#[test]
fn facility_q3_entry_closes_dividends_once_and_partitions_taxpayers() {
    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        let unit = FacilityUnit::new(ctx);
        let hired = Account::Merchant(unit.hired);
        let independent = Account::Merchant(unit.independent);
        at(ctx, WEEKS_PER_QUARTER + 3);
        unit.employ(ctx, unit.hired);
        seed_q3_profits(ctx, &unit, hired, independent);
        assert_q3_annual_close(ctx, &unit, hired, independent, mode);
        assert_q3_postings(ctx, &unit, hired, independent);
    }
}

/// Employs, leaves and seeds the facility; returns the facility's annual basis and its cash
/// before the settlement.
fn stage_return_opening(ctx: &mut SimContext, unit: &FacilityUnit) -> (i64, i64) {
    let entry = 2 * WEEKS_PER_QUARTER;
    let leaving = 3 * WEEKS_PER_QUARTER;
    let returning = 4 * WEEKS_PER_QUARTER;
    at(ctx, entry - 1);
    unit.employ(ctx, unit.hired);
    at(ctx, entry);
    begin_turn(ctx).unwrap();
    at(ctx, leaving - 1);
    settle_company_week(ctx);

    at(ctx, leaving);
    queue_quarter_release(ctx, unit.hired).unwrap();
    begin_turn(ctx).unwrap();
    assert_eq!(
        quarterly_taxpayer(&ctx.world, unit.facility(), leaving),
        Some(unit.group())
    );
    assert_eq!(
        quarterly_taxpayer(&ctx.world, Account::Merchant(unit.hired), leaving),
        None
    );
    let site = unit.facility as usize;
    let annual_basis = ctx.world.get::<IncomeTaxState>().facility_start[site];
    transfer(
        &mut ctx.world,
        Account::Genesis,
        unit.facility(),
        80,
        TransferKind::Seeding,
    );
    let before_settlement = ctx.world.get::<FacilityTable>().cash[site];
    let owner = unit.group();
    let lots = ctx.world.get_mut::<MarketStore>();
    assert!(lots.consign_owned_with_basis(
        0,
        owner,
        1,
        InventoryBasis {
            book: 50,
            group: None,
            tax: None,
        }
    ));
    let independent = Account::Merchant(unit.independent);
    assert!(lots.consign_owned_with_basis(
        0,
        independent,
        1,
        InventoryBasis {
            book: 70,
            group: None,
            tax: None,
        }
    ));
    at(ctx, returning - 1);
    pay_claim(ctx, owner, 100);
    settle_company_week(ctx);
    at(ctx, returning);
    (annual_basis, before_settlement)
}

fn assert_return_opening_assessment(
    ctx: &mut SimContext,
    unit: &FacilityUnit,
    rehire: bool,
    (annual_basis, before_settlement): (i64, i64),
) {
    let owner = unit.group();
    let site = unit.facility as usize;
    let returning = 4 * WEEKS_PER_QUARTER;
    let periods = &ctx.world.get::<ContractTable>().company_tax;
    let period = periods.period_at(owner, returning - 1).unwrap();
    let key = TaxQuarterKey { quarter: 3, period };
    let taxes = &periods.quarter_payments[&key];
    let rate = periods.periods()[&period].rate_permille;
    assert_eq!(taxes.advances_paid, i64::from(rate) / 10);
    assert_eq!(taxes.assessment, None);
    if rehire {
        unit.queue_replacement(ctx);
    }
    let first_opening_record = ctx.world.journal.records().len();
    begin_turn(ctx).unwrap();
    let ledger = &ctx.world.get::<ContractTable>().company_tax;
    let taxable = if rehire { 100 } else { 50 };
    let due = taxable * i64::from(rate) / 1000;
    assert_eq!(ledger.quarter_payments[&key].assessment, Some(due));
    let (company_quarters, annual_quarters): (Vec<_>, Vec<_>) = (0..4).partition(|&quarter| {
        ledger
            .period_at(owner, quarter * WEEKS_PER_QUARTER)
            .is_some()
    });
    assert_eq!(
        (annual_quarters, company_quarters),
        (vec![0, 1], vec![2, 3])
    );
    assert_eq!(ledger.period_at(owner, returning), rehire.then_some(period));
    let records = &ctx.world.journal.records()[first_opening_record..];
    let refunds: i64 = records
        .iter()
        .filter(|entry| entry.payee == owner && entry.kind == TransferKind::CompanyTaxRefund)
        .map(|entry| entry.amount)
        .sum();
    assert_eq!(ledger.quarter_payments[&key].advances_paid - refunds, due);
    let expected_basis = if rehire {
        annual_basis
    } else {
        before_settlement
    };
    assert_eq!(
        ctx.world.get::<IncomeTaxState>().facility_start[site],
        expected_basis
    );
}

fn assert_return_opening_lots(ctx: &mut SimContext, unit: &FacilityUnit, rehire: bool) {
    let owner = unit.group();
    let independent = Account::Merchant(unit.independent);
    let site = unit.facility as usize;
    let market = ctx.world.get::<MarketStore>();
    let lot = |actor| {
        market
            .titled_lots()
            .find(|(_, lot)| lot.owner == actor)
            .unwrap()
            .1
    };
    assert_eq!(
        lot(owner).basis.unwrap().tax_cost_raw(unit.group),
        TaxAmount::from_coins(if rehire { 50 } else { 0 }).raw()
    );
    assert_eq!(
        lot(independent).basis.unwrap().tax_cost_raw(unit.group),
        TaxAmount::from_coins(if rehire { 0 } else { 70 }).raw()
    );
    let basis = ctx.world.get::<IncomeTaxState>().facility_start[site];
    transfer(
        &mut ctx.world,
        Account::Genesis,
        unit.facility(),
        100,
        TransferKind::Seeding,
    );
    let first_income_record = ctx.world.journal.records().len();
    IncomeTaxSystem.execute(ctx).unwrap();
    assert!(!ctx.world.journal.records()[first_income_record..]
        .iter()
        .any(|entry| { entry.payer == unit.facility() && entry.kind == TransferKind::Tax }));
    if !rehire {
        assert_eq!(
            ctx.world.get::<IncomeTaxState>().facility_start[site],
            basis
        );
    }
}

#[test]
fn facility_return_opening_consumes_stock_once_unless_a_qualifying_hire_continues() {
    for mode in [1, 2] {
        for rehire in [false, true] {
            let mut sim = without_members(fixture_builder(mode).build_seeded_fixture().unwrap());
            let ctx = sim.context_mut();
            let unit = FacilityUnit::new(ctx);
            let basis = stage_return_opening(ctx, &unit);
            let mut sim = reload(&sim);
            let ctx = sim.context_mut();
            assert_return_opening_assessment(ctx, &unit, rehire, basis);
            assert_return_opening_lots(ctx, &unit, rehire);
        }
    }
}

#[test]
fn facility_sale_to_an_annual_co_owned_row_keeps_legal_book_separate_from_tax() {
    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        let unit = FacilityUnit::new(ctx);
        unit.employ(ctx, unit.hired);
        at(ctx, WEEKS_PER_QUARTER);
        begin_turn(ctx).unwrap();

        let seller = unit.facility();
        let buyer = Account::Merchant(unit.independent);
        let sale = GoodsRecord {
            seller,
            buyer,
            good: ctx.world.get::<MarketStore>().cell_good[0],
            qty: 1,
            value: 80,
            turn: ctx.turn(),
        };
        let basis = InventoryBasis {
            book: 50,
            group: Some((unit.group, 45)),
            tax: None,
        }
        .with_tax(unit.group, TaxAmount::from_coins(30).raw());
        let acquired = acquisition_basis(&ctx.world, sale, Some(basis)).unwrap();
        assert_eq!(acquired.group, Some((unit.group, 45)));
        assert_eq!(acquired.tax, None);

        let purchase = GoodsRecord {
            seller: buyer,
            buyer: seller,
            ..sale
        };
        let acquired = acquisition_basis(&ctx.world, purchase, Some(basis)).unwrap();
        assert_eq!(acquired.group, Some((unit.group, 45)));
        assert_eq!(
            acquired.tax_cost_raw(unit.group),
            TaxAmount::from_coins(80).raw()
        );

        let currency = node_currency(ctx.services.get::<NodeTable>(), seller.node(&ctx.world));
        note_inventory_sale_cost(&mut ctx.world, sale, currency, Some(basis));
        ctx.world.journal.record_goods_in_currency(sale, currency);
        let [evidence] = ctx.world.journal.external_inventory_costs() else {
            panic!("expected one tax-only sale cost");
        };
        assert_eq!(evidence.basis.unwrap().book_cost(), None);
        settle_company_week(ctx);
        let postings: Vec<_> = ctx
            .world
            .get::<ContractTable>()
            .company_tax
            .accruals()
            .iter()
            .filter(|entry| entry.actor == seller)
            .map(|entry| (entry.kind, entry.amount))
            .collect();
        assert_eq!(
            postings,
            [
                (TaxEntryKind::GoodsRevenue, TaxAmount::from_coins(80)),
                (TaxEntryKind::CostOfGoodsSold, TaxAmount::from_coins(30)),
            ]
        );
    }
}

#[test]
fn same_owner_merchant_uses_the_reopened_annual_cash_at_the_year_boundary() {
    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        let unit = FacilityUnit::new(ctx);
        unit.employ(ctx, unit.hired);
        at(ctx, WEEKS_PER_QUARTER);
        begin_turn(ctx).unwrap();
        at(ctx, 4 * WEEKS_PER_QUARTER);
        queue_quarter_release(ctx, unit.hired).unwrap();
        begin_turn(ctx).unwrap();
        let actor = Account::Merchant(unit.hired);
        let baseline = ctx.world.get::<AgentTable>().cash[unit.hired as usize];
        assert_eq!(quarterly_taxpayer(&ctx.world, actor, ctx.turn()), None);
        transfer(
            &mut ctx.world,
            Account::Genesis,
            actor,
            100,
            TransferKind::Seeding,
        );
        let first = ctx.world.journal.records().len();
        IncomeTaxSystem.execute(ctx).unwrap();
        assert!(!ctx.world.journal.records()[first..]
            .iter()
            .any(|entry| { entry.payer == actor && entry.kind == TransferKind::Tax }));
        assert_eq!(
            ctx.world.get::<IncomeTaxState>().merchant_start[unit.hired as usize],
            baseline
        );
    }
}
