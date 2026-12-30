use super::*;
use crate::agents::groups::{KIND_GUILD, KIND_TRADING_COMPANY};
use crate::agents::intermediation::tax::{
    TaxAccrual, TaxAmount, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey,
};
use crate::agents::{AgentTable, BankState, ContractTable, GroupTable};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::stats::{transfer, Account};
use crate::world::Component;
use crate::SimClock;
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_core::{testing::flat_free_data_dir, Fx, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef, SimulationConfig};
use std::sync::Arc;

fn enable_allotment(
    world: &mut WorldState,
    nodes: &NodeTable,
    period: TaxPeriodKey,
    headquarters: i32,
) {
    if world.try_get::<crate::agents::PurseState>().is_none() {
        let source = FileDataSource::new(flat_free_data_dir());
        let mut map = MapDef::load(&source).unwrap();
        // This fixture flattens currency boundaries and has no need for branch offices.
        for node in &mut map.nodes {
            node.international_bank = false;
        }
        let banks = crate::world::NodeBanks::new(&map, nodes).unwrap();
        world
            .add(crate::agents::PurseState::new(nodes, &banks))
            .unwrap();
        world.add(crate::agents::NobleState::new(nodes)).unwrap();
    }
    world
        .get_mut::<ContractTable>()
        .company_tax
        .allotment
        .periods
        .insert(
            period,
            allotment::AllotmentPeriod {
                headquarters,
                state_permille: 200,
            },
        );
}

pub(super) fn reload_contract_table(world: &mut WorldState) {
    let mut writer = DotNetWriter::new(Vec::new());
    let before = world.get::<ContractTable>();
    before.write(&mut writer);
    let mut restored = ContractTable::default();
    restored
        .read(
            &mut DotNetReader::new(&writer.into_inner()),
            before.version(),
        )
        .unwrap();
    assert_eq!(&restored, before);
    assert!(restored
        .company_tax
        .valid_allotment_accounts(world, &restored.intermediation.debts));
    *world.get_mut::<ContractTable>() = restored;
}

#[test]
fn r80_funds_the_refund_from_held_advances_and_pays_the_original_hq_after_reload() {
    let (mut world, mut nodes) = fixture(200);
    let old_hq = nodes.level_start(WorldLevel::Nation);
    let new_hq = old_hq + 1;
    nodes.continent[new_hq as usize] = 1;
    *world.get_mut::<BankState>() = BankState::new(2, 2);
    world.add(CurrencyState::new(2)).unwrap();
    let period = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, period, old_hq);
    let hold = Account::company_tax_hold(&world, 0, 0);
    enter(&mut world, period, 0, 100);
    settle(&mut world, &nodes);
    assert_eq!(hold.spendable(&world), Some(20));
    assert_eq!(world.get::<BankState>().reserve[0], 0);
    enter(&mut world, period, 12, -40);
    settle(&mut world, &nodes);
    world.get_mut::<GroupTable>().node[0] = new_hq;
    transfer(
        &mut world,
        Account::Genesis,
        Account::InternationalReserve(1),
        3,
        TransferKind::Seeding,
    );
    world.get_mut::<SimClock>().turn = 13;
    assess_at_opening(&mut world, &nodes, Fx::ZERO);
    assert_eq!(
        world.get::<ContractTable>().intermediation.debts[0].outstanding,
        5
    );
    assert_eq!(hold.spendable(&world), Some(17));
    assert_eq!(Account::Noble(old_hq).spendable(&world), Some(0));

    reload_contract_table(&mut world);

    transfer(
        &mut world,
        Account::Genesis,
        Account::InternationalReserve(1),
        5,
        TransferKind::Seeding,
    );
    world.get_mut::<SimClock>().turn = 14;
    settle(&mut world, &nodes);
    assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
    assert_eq!(hold.spendable(&world), Some(0));
    assert_eq!(world.get::<BankState>().reserve[0], 2);
    assert_eq!(world.get::<BankState>().international_reserve, [8, 0]);
    assert_eq!(Account::Noble(old_hq).spendable(&world), Some(10));
    assert_eq!(Account::Noble(new_hq).spendable(&world), Some(0));
    assert_eq!(world.get::<GroupTable>().cash[0], 188);
}

#[test]
fn r80_nets_cash_by_treasury_but_splits_each_periods_final_collection_once() {
    let (mut world, nodes) = fixture(200);
    let home = nodes.level_start(WorldLevel::Nation);
    let village = (0..nodes.count() as i32)
        .find(|&node| {
            nodes.level_of(node) == WorldLevel::Village
                && nodes.ancestor_at(node, WorldLevel::Nation) == home
        })
        .unwrap();
    let old = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, old, home);
    enter(&mut world, old, 0, 100);
    settle(&mut world, &nodes);
    enter(&mut world, old, 1, -40);
    settle(&mut world, &nodes);
    assert!(world
        .get_mut::<ContractTable>()
        .company_tax
        .close_period(old, 2));
    let new = open(&mut world, 2, 0, 200);
    enable_allotment(&mut world, &nodes, new, village);
    enter(&mut world, new, 12, 75);
    // Freeze the quarter with a 15-coin assessment and no new advance for this period.
    world.get_mut::<ContractTable>().company_tax.pending_quarter = Some(PendingTaxQuarter {
        closing_week: 12,
        profits: [
            (
                old,
                TaxAmount::from_coins(60).raw() * i128::from(Fx::ONE_RAW),
            ),
            (
                new,
                TaxAmount::from_coins(75).raw() * i128::from(Fx::ONE_RAW),
            ),
        ]
        .into(),
    });
    world.get_mut::<SimClock>().turn = 13;
    assess_at_opening(&mut world, &nodes, Fx::ZERO);
    assert_eq!(world.get::<GroupTable>().cash[0], 173);
    assert_eq!(world.get::<BankState>().reserve[0], 5);
    assert_eq!(Account::Noble(village).spendable(&world), Some(4));
    assert_eq!(
        world
            .journal
            .records()
            .iter()
            .filter(|r| r.kind == TransferKind::CompanyTaxRefund)
            .count(),
        0
    );
    let hold = Account::company_tax_hold(&world, 0, 0);
    assert_eq!(hold.spendable(&world), Some(0));
}

#[test]
fn r80_arrears_distribute_only_on_actual_collection_including_rank_four() {
    let (mut world, nodes) = fixture(12);
    let home = nodes.level_start(WorldLevel::Nation);
    let period = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, period, home);
    enter(&mut world, period, 12, 100);
    settle(&mut world, &nodes);
    world.get_mut::<SimClock>().turn = 13;
    assess_closing(&mut world, &nodes, Fx::ZERO, true);
    let debt = world.get::<ContractTable>().intermediation.debts[0].clone();
    assert_eq!(debt.outstanding, 8);
    assert_eq!(Account::Noble(home).spendable(&world), Some(10));
    assert_eq!(Account::BankReserve(0).spendable(&world), Some(2));

    transfer(
        &mut world,
        Account::Genesis,
        Account::Group(0),
        5,
        TransferKind::Seeding,
    );
    world.get_mut::<SimClock>().turn = 14;
    settle(&mut world, &nodes);
    assert_eq!(
        world.get::<ContractTable>().intermediation.debts[0].outstanding,
        3
    );
    assert_eq!(Account::Noble(home).spendable(&world), Some(14));
    assert_eq!(Account::BankReserve(0).spendable(&world), Some(3));
    assert_eq!(
        Account::company_tax_hold(&world, 0, 0).spendable(&world),
        Some(0)
    );
    let table = world.get::<ContractTable>();
    assert!(table
        .company_tax
        .valid_allotment_accounts(&world, &table.intermediation.debts));
}

#[test]
fn no_receiver_gets_more_than_its_part_when_the_debt_is_collected_later() {
    let (mut world, nodes) = fixture(90);
    world.add(crate::agents::NobleState::new(&nodes)).unwrap();
    let house = nodes.level_start(WorldLevel::Nation);
    let creditors = [Account::Noble(house), Account::BankReserve(0)];
    for (creditor, amount) in creditors.into_iter().zip([30, 60]) {
        let mut debt = tax_debt(Account::Group(0), 0, 0, 1, amount);
        debt.kind = DebtKind::AnnualTax;
        debt.creditor = creditor;
        world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .push(debt);
    }
    for turn in [2, 3] {
        world.get_mut::<SimClock>().turn = turn;
        settle(&mut world, &nodes);
        assert_eq!(creditors.map(|c| c.spendable(&world).unwrap()), [30, 60]);
        assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
    }
}

#[test]
fn a_company_that_starts_the_quarterly_tax_keeps_both_debts_apart() {
    pay_annual_then_quarterly(53, &[53]);
}

#[test]
fn equal_tax_debts_do_not_share_an_allotment() {
    pay_annual_then_quarterly(20, &[20]);
}

#[test]
fn converging_tax_debts_do_not_share_an_allotment() {
    pay_annual_then_quarterly(50, &[30, 10, 10]);
}

fn pay_annual_then_quarterly(amount: i64, payments: &[i64]) {
    let (mut world, nodes) = fixture(0);
    let home = nodes.level_start(WorldLevel::Nation);
    let period = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, period, home);
    enter(&mut world, period, 12, 100);
    settle(&mut world, &nodes);
    world.get_mut::<SimClock>().turn = 13;
    assess_closing(&mut world, &nodes, Fx::ZERO, true);
    // The annual tax was already divided between the houses and the treasury.
    let table = world.get::<ContractTable>();
    let mut annual = table.intermediation.debts[0].clone();
    assert_eq!(annual.outstanding, 20);
    annual.kind = DebtKind::AnnualTax;
    assert!(!table
        .company_tax
        .valid_allotment_accounts(&world, std::slice::from_ref(&annual)));
    annual.outstanding = amount;
    world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .insert(0, annual);
    let mut paid = 0;
    for &payment in payments {
        world.get_mut::<SimClock>().turn += 1;
        transfer(
            &mut world,
            Account::Genesis,
            Account::Group(0),
            payment,
            TransferKind::Seeding,
        );
        settle(&mut world, &nodes);
        paid += payment;
        assert_eq!(Account::Noble(home).spendable(&world), Some(0));
        assert_eq!(Account::BankReserve(0).spendable(&world), Some(paid));
        reload_contract_table(&mut world);
    }
    world.get_mut::<SimClock>().turn += 1;
    transfer(
        &mut world,
        Account::Genesis,
        Account::Group(0),
        20,
        TransferKind::Seeding,
    );
    settle(&mut world, &nodes);
    assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
    assert_eq!(Account::Noble(home).spendable(&world), Some(16));
    assert_eq!(Account::BankReserve(0).spendable(&world), Some(amount + 4));
}

#[test]
fn a_partial_annual_payment_and_its_interest_do_not_change_quarterly_shares() {
    let (mut world, nodes) = fixture(0);
    let home = nodes.level_start(WorldLevel::Nation);
    let period = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, period, home);
    enter(&mut world, period, 12, 100_000);
    settle(&mut world, &nodes);
    world.get_mut::<SimClock>().turn = 13;
    assess_closing(&mut world, &nodes, Fx::ZERO, true);
    let debts = &mut world.get_mut::<ContractTable>().intermediation.debts;
    let mut annual = debts[0].clone();
    annual.kind = DebtKind::AnnualTax;
    annual.outstanding = 50_000;
    debts.insert(0, annual);
    world.get_mut::<SimClock>().turn = 14;
    crate::agents::intermediation::interest::grow_late_debts(
        &mut world,
        &SimulationConfig::defaults(),
    );
    reload_contract_table(&mut world);
    transfer(
        &mut world,
        Account::Genesis,
        Account::Group(0),
        10_000,
        TransferKind::Seeding,
    );
    settle(&mut world, &nodes);
    reload_contract_table(&mut world);
    assert_eq!(Account::Noble(home).spendable(&world), Some(0));
    assert_eq!(Account::BankReserve(0).spendable(&world), Some(10_000));
}

/// The interest of a late tax is shared out with the tax, and the ledger still names the debt.
#[test]
fn r80_shares_out_the_interest_of_a_late_tax() {
    let (mut world, nodes) = fixture(0);
    let home = nodes.level_start(WorldLevel::Nation);
    let period = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, period, home);
    enter(&mut world, period, 12, 100_000);
    settle(&mut world, &nodes);
    world.get_mut::<SimClock>().turn = 13;
    assess_closing(&mut world, &nodes, Fx::ZERO, true);
    let owed = |world: &WorldState| world.get::<ContractTable>().intermediation.debts.clone();
    assert_eq!(owed(&world)[0].outstanding, 20_000);

    world.get_mut::<SimClock>().turn = 14;
    crate::agents::intermediation::interest::grow_late_debts(
        &mut world,
        &SimulationConfig::defaults(),
    );
    assert_eq!(owed(&world)[0].outstanding, 20_038);
    reload_contract_table(&mut world);
    let coins = TransferKind::Seeding;
    transfer(
        &mut world,
        Account::Genesis,
        Account::Group(0),
        20_038,
        coins,
    );
    settle(&mut world, &nodes);
    assert!(owed(&world).is_empty());
    let (noble, state) = (Account::Noble(home), Account::BankReserve(0));
    assert_eq!(noble.spendable(&world), Some(16_031));
    assert_eq!(state.spendable(&world), Some(4_007));
}

#[test]
fn pending_assessment_equals_what_the_assessment_posts() {
    for (last_week, net) in [(100, 20), (-40, -8)] {
        let (mut world, nodes) = fixture(200);
        let period = open(&mut world, 0, 0, 200);
        enter(&mut world, period, 0, 100);
        settle(&mut world, &nodes);
        enter(&mut world, period, 12, last_week);
        assert!(pending_assessment(&world, 0).is_empty());
        settle(&mut world, &nodes);
        world.get_mut::<SimClock>().turn = 13;
        let before = pending_assessment(&world, 0);
        assert!(pending_assessment(&world, 1).is_empty());
        let key = TaxQuarterKey { quarter: 0, period };
        let ledger = &world.get::<ContractTable>().company_tax;
        let advanced = ledger.quarter_payments[&key].advances_paid;
        assess_at_opening(&mut world, &nodes, Fx::ZERO);
        let ledger = &world.get::<ContractTable>().company_tax;
        let assessed = ledger.quarter_payments[&key].assessment.unwrap();
        assert_eq!(before, [((0, 0), assessed - advanced)].into());
        assert_eq!(advanced + before[&(0, 0)], 20 + net);
        assert!(pending_assessment(&world, 0).is_empty());
    }
}

pub(super) fn fixture(cash: i64) -> (WorldState, NodeTable) {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut nodes = crate::world::build_nodes(
        &MapDef::load(&source).unwrap(),
        &SimulationConfig::defaults(),
    )
    .unwrap();
    nodes.continent.fill(0);
    let mut groups = GroupTable::default();
    groups.add(
        KIND_TRADING_COMPANY,
        nodes.level_start(WorldLevel::Nation),
        -1,
        cash,
        false,
    );
    let mut world = WorldState::new();
    world.add(SimClock::default()).unwrap();
    world.add(AgentTable::default()).unwrap();
    world.add(groups).unwrap();
    world.add(ContractTable::default()).unwrap();
    world.add(BankState::new(2, 1)).unwrap();
    (world, nodes)
}

pub(super) fn open(
    world: &mut WorldState,
    start_turn: i32,
    nation: i32,
    rate: i32,
) -> TaxPeriodKey {
    let key = TaxPeriodKey {
        taxpayer: Account::Group(0),
        start_turn,
    };
    let ledger = &mut world.get_mut::<ContractTable>().company_tax;
    assert!(ledger.open_period(
        key,
        TaxJurisdictionPeriod {
            nation,
            currency: 0,
            rate_permille: rate,
            end_turn: None,
        },
    ));
    key
}

pub(super) fn enter(world: &mut WorldState, period: TaxPeriodKey, week: i32, profit: i64) {
    world.get_mut::<SimClock>().turn = week;
    assert!(world
        .get_mut::<ContractTable>()
        .company_tax
        .accrue(TaxAccrual {
            actor: period.taxpayer,
            week,
            period,
            currency: 0,
            to_jurisdiction_raw: Fx::ONE_RAW,
            kind: if profit > 0 {
                TaxEntryKind::GoodsRevenue
            } else {
                TaxEntryKind::CostOfGoodsSold
            },
            amount: TaxAmount::from_coins(profit.abs()),
            links: Vec::new(),
        }));
}

fn settle_with_fee(world: &mut WorldState, nodes: &NodeTable, fee_rate: Fx) {
    let mut budget = ExchangeBudget::take(world);
    settle_weekly_company_tax(
        world,
        nodes,
        &mut Conversion {
            budget: &mut budget,
            fee_rate,
        },
        &SimulationConfig::defaults(),
        crate::parallel::ForkJoin::new(1),
    )
    .unwrap();
    budget.put_back(world);
}

pub(super) fn settle(world: &mut WorldState, nodes: &NodeTable) {
    settle_with_fee(world, nodes, Fx::ZERO);
}

pub(super) fn assess_at_opening(world: &mut WorldState, nodes: &NodeTable, fee_rate: Fx) {
    assess_closing(world, nodes, fee_rate, false);
}

/// Group 0 closes in a quarter opening's exits, as the opening does it: the assessment, then the
/// retirement pass that ends the exits.
fn assess_closing(world: &mut WorldState, nodes: &NodeTable, fee_rate: Fx, rank_tax: bool) {
    let source = FileDataSource::new(flat_free_data_dir());
    let database = GameDatabase::load(&source).unwrap();
    let services = Services::new(Arc::new(database), Arc::new(MapDef::default()));
    let mut budget = ExchangeBudget::take(world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate,
    };
    let assessed = assess_closing_company_tax(
        world,
        nodes,
        &mut conversion,
        0,
        (false, rank_tax),
        &services,
    );
    budget.put_back(world);
    // A repeat assessment finds nothing pending and defers nothing.
    let deferred = world
        .get::<ContractTable>()
        .company_tax
        .has_deferred_retirement();
    assert_eq!(deferred, !assessed.is_empty());
    retire_closings(world);
}

fn winding_up(cash: i64) -> (crate::SimContext, TaxPeriodKey, i32) {
    use crate::agents::companies::{Companies, CompanyState};
    let (mut world, nodes) = fixture(cash);
    world.add(Companies::default()).unwrap();
    crate::testing::companies::stand(&mut world, 0, (CompanyState::WindingUp, false));
    world.add(CurrencyState::new(2)).unwrap();
    let home = nodes.level_start(WorldLevel::Nation);
    let period = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, period, home);
    let source = FileDataSource::new(flat_free_data_dir());
    let database = GameDatabase::load(&source).unwrap();
    let mut services = Services::new(Arc::new(database), Arc::new(MapDef::default()));
    services.add(nodes).unwrap();
    let ctx = crate::SimContext::new(world, services, crate::TierSchedule::every_turn()).unwrap();
    (ctx, period, home)
}

#[test]
fn final_company_tax_ranks_the_current_quarter_once() {
    for last in [4, 12] {
        let (mut ctx, period, home) = winding_up(5);
        let other = ctx
            .world
            .get_mut::<GroupTable>()
            .add(KIND_TRADING_COMPANY, home, -1, 0, false);
        let other_period = TaxPeriodKey {
            taxpayer: Account::Group(other),
            start_turn: 0,
        };
        let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
        let jurisdiction = ledger.periods()[&period];
        assert!(ledger.open_period(other_period, jurisdiction));
        enter(&mut ctx.world, period, 0, 40);
        settle(&mut ctx.world, ctx.services.get());
        enter(&mut ctx.world, period, last, 10);
        enter(&mut ctx.world, other_period, last, 30);
        settle(&mut ctx.world, ctx.services.get());
        // These coins must wait for the ranked settlement even when the company is solvent.
        transfer(
            &mut ctx.world,
            Account::Genesis,
            period.taxpayer,
            6,
            TransferKind::Seeding,
        );
        assess_final_company_tax(&mut ctx, 0);
        reload_contract_table(&mut ctx.world);
        assess_final_company_tax(&mut ctx, 0);
        let table = ctx.world.get::<ContractTable>();
        let ledger = &table.company_tax;
        let key = TaxQuarterKey { quarter: 0, period };
        assert_eq!(ledger.quarter_payments[&key].assessment, Some(10));
        assert_eq!(ledger.quarter_payments[&key].advances_paid, 5);
        assert_eq!(
            table.intermediation.debts,
            [tax_debt(period.taxpayer, 0, 0, last, 5)]
        );
        assert_eq!(ctx.world.get::<GroupTable>().cash[0], 6);
        assert_eq!(Account::Noble(home).spendable(&ctx.world), Some(4));
        assert_eq!(ctx.world.get::<BankState>().reserve[0], 1);
        assert_eq!(ledger.periods()[&period].end_turn, Some(last + 1));
        assert_eq!(ledger.accruals().len(), 1);
        assert_eq!(ledger.accruals()[0].period, other_period);
        if last < 12 {
            ctx.clock_mut().turn = 12;
            settle(&mut ctx.world, ctx.services.get());
        }
        ctx.clock_mut().turn = 13;
        assert_eq!(pending_company_taxpayers(&ctx.world), [other]);
        assert_eq!(pending_assessment(&ctx.world, other), [((0, 0), 6)].into());
    }
}

#[test]
fn final_company_tax_deducts_inventory_before_refunding() {
    use crate::economy::{markets::InventoryBasis, MarketStore};
    let (mut ctx, period, _) = winding_up(20);
    enter(&mut ctx.world, period, 3, 100);
    settle(&mut ctx.world, ctx.services.get());
    let mut markets = MarketStore::new(1, 1, 1);
    let basis = InventoryBasis {
        book: 40,
        group: None,
        tax: None,
    };
    assert!(markets.consign_owned_with_basis(0, period.taxpayer, 1, basis));
    ctx.world.add(markets).unwrap();
    assess_final_company_tax(&mut ctx, 0);
    assert_eq!(ctx.world.get::<GroupTable>().cash[0], 8);
    assert!(ctx
        .world
        .get::<ContractTable>()
        .intermediation
        .debts
        .is_empty());
    assert!(
        tax_books::take_exit_inventory_in(&mut ctx.world, ctx.services.get(), 0, None).is_empty()
    );
    reload_contract_table(&mut ctx.world);
}

#[test]
fn final_company_tax_does_not_reopen_the_closed_group() {
    use crate::agents::groups::KIND_CLOSED_COMPANY;
    use crate::agents::intermediation::{GroupMetadata, TaxRegime};
    let (mut world, nodes) = fixture(0);
    world.get_mut::<SimClock>().turn = 13;
    world.get_mut::<GroupTable>().kind[0] = KIND_CLOSED_COMPANY;
    world
        .get_mut::<ContractTable>()
        .intermediation
        .groups
        .insert(
            0,
            GroupMetadata {
                headquarters: nodes.level_start(WorldLevel::Nation),
                tax_regime: TaxRegime::Quarterly,
                regime_effective_quarter: 0,
            },
        );
    assert_eq!(quarterly_taxpayer(&world, Account::Group(0), 13), None);
    // A trading company closed at the opening still belonged to the prior quarter.
    let state = &mut world.get_mut::<ContractTable>().intermediation;
    state.groups.remove(&0);
    assert!(state.record_regime_boundary(0, 13, TaxRegime::Quarterly, TaxRegime::Annual));
    assert_eq!(
        quarterly_taxpayer(&world, Account::Group(0), 12),
        Some(Account::Group(0))
    );
}

#[test]
fn r55_keeps_the_last_week_open_for_the_quarter_opening() {
    let (mut world, nodes) = fixture(200);
    let period = open(&mut world, 13, 0, 200);
    enter(&mut world, period, 25, 100);
    settle(&mut world, &nodes);

    let ledger = &world.get::<ContractTable>().company_tax;
    let payment = &ledger.quarter_payments[&TaxQuarterKey { quarter: 1, period }];
    assert_eq!(payment.advances_paid, 20);
    assert_eq!(payment.assessment, None);
    assert_eq!(ledger.accruals().len(), 1);
}

#[test]
fn quarterly_company_tax_keeps_the_old_treasurys_refund_separate() {
    let (mut world, nodes) = fixture(200);
    let opening = world.get::<BankState>().reserve.clone();
    let old = open(&mut world, 0, 0, 200);
    enter(&mut world, old, 0, 100);
    settle(&mut world, &nodes);
    assert_eq!(world.get::<BankState>().reserve[0] - opening[0], 20);
    enter(&mut world, old, 1, -200);
    settle(&mut world, &nodes);
    assert!(world
        .get_mut::<ContractTable>()
        .company_tax
        .close_period(old, 2));

    let new = open(&mut world, 2, 1, 300);
    enter(&mut world, new, 12, 300);
    settle(&mut world, &nodes);
    assert_eq!(world.get::<BankState>().reserve[0] - opening[0], 20);
    assert_eq!(world.get::<BankState>().reserve[1] - opening[1], 90);
    // The last-week advance stays paid and the old-period refund waits for opening.
    assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
    let entries = world.journal.records().len();
    let mut writer = DotNetWriter::new(Vec::new());
    world.get::<ContractTable>().write(&mut writer);
    let bytes = writer.into_inner();
    let mut loaded = ContractTable::default();
    loaded
        .read(
            &mut DotNetReader::new(&bytes),
            world.get::<ContractTable>().version(),
        )
        .unwrap();
    *world.get_mut::<ContractTable>() = loaded;
    settle(&mut world, &nodes);
    assert_eq!(world.journal.records().len(), entries);
    world.get_mut::<SimClock>().turn = 13;
    assess_at_opening(&mut world, &nodes, Fx::ZERO);
    settle(&mut world, &nodes);
    assert_eq!(world.get::<BankState>().reserve[0], opening[0]);
    assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
    assert_eq!(world.get::<GroupTable>().cash[0], 110);
}

#[test]
fn company_tax_and_tolls_share_age_and_treasury_order() {
    let (mut world, nodes) = fixture(10);
    let state = &mut world.get_mut::<ContractTable>().intermediation;
    let debtor = Account::Group(0);
    let mut toll = tax_debt(debtor, 1, 0, 2, 7);
    toll.kind = DebtKind::Toll;
    state.debts.extend([
        toll,
        tax_debt(debtor, 0, 0, 2, 6),
        tax_debt(debtor, 1, 0, 1, 4),
    ]);
    world.get_mut::<SimClock>().turn = 3;
    settle(&mut world, &nodes);
    let debts = &world.get::<ContractTable>().intermediation.debts;
    assert_eq!(debts.len(), 1);
    assert_eq!((debts[0].kind, debts[0].outstanding), (DebtKind::Toll, 7));
    let payments: Vec<_> = world
        .journal
        .records()
        .iter()
        .map(|record| (record.kind, record.payee, record.amount))
        .collect();
    assert_eq!(
        payments,
        [
            (TransferKind::CompanyTax, Account::BankReserve(1), 4),
            (TransferKind::CompanyTax, Account::BankReserve(0), 6),
        ]
    );
}

/// The taxable profit of the quarter in which an insurer pays a claim of 100, at once or a week
/// late, in the quarter's last week.
fn profit_with_a_claim(late: bool) -> Totals {
    let (mut world, nodes) = fixture(0);
    world.add(CurrencyState::new(2)).unwrap();
    let period = open(&mut world, 0, 0, 200);
    let seat = world.get::<GroupTable>().node[0];
    let guild = world
        .get_mut::<GroupTable>()
        .add(KIND_GUILD, seat, -1, 100, false);
    let insurer = Account::Group(guild);
    world.get_mut::<SimClock>().turn = 11;
    if late {
        let claim = Debt {
            creditor: period.taxpayer,
            kind: DebtKind::Claim,
            ..tax_debt(insurer, 0, 0, 11, 100)
        };
        let debts = &mut world.get_mut::<ContractTable>().intermediation.debts;
        debts.push(claim);
    } else {
        transfer(
            &mut world,
            insurer,
            period.taxpayer,
            100,
            TransferKind::Claim,
        );
    }
    settle(&mut world, &nodes);
    world.get_mut::<SimClock>().turn = 12;
    settle(&mut world, &nodes);
    let table = world.get::<ContractTable>();
    assert!(table.intermediation.debts.is_empty());
    let books = table.company_tax.accruals().iter();
    let books: Vec<_> = books.map(|entry| (entry.actor, entry.kind)).collect();
    assert_eq!(books, [(period.taxpayer, TaxEntryKind::InsuranceIncome)]);
    let closing = table.company_tax.pending_quarter.as_ref().unwrap();
    closing.profits.clone()
}

#[test]
fn a_claim_paid_late_is_the_same_income_as_one_paid_at_once() {
    assert_eq!(profit_with_a_claim(true), profit_with_a_claim(false));
}

#[test]
fn arrears_take_priority_and_an_unpaid_advance_becomes_due_only_at_close() {
    let (mut world, nodes) = fixture(10);
    let opening = world.get::<BankState>().reserve[0];
    let period = open(&mut world, 0, 0, 200);
    world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(tax_debt(period.taxpayer, 0, 0, 0, 5));
    enter(&mut world, period, 11, 40);
    settle(&mut world, &nodes);
    let key = TaxQuarterKey { quarter: 0, period };
    let table = world.get::<ContractTable>();
    assert!(table.intermediation.debts.is_empty());
    assert_eq!(table.company_tax.quarter_payments[&key].advances_paid, 5);
    assert_eq!(world.get::<BankState>().reserve[0] - opening, 10);

    world.get_mut::<SimClock>().turn = 12;
    settle(&mut world, &nodes);
    settle(&mut world, &nodes);
    assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
    world.get_mut::<SimClock>().turn = 13;
    assess_at_opening(&mut world, &nodes, Fx::ZERO);
    assess_at_opening(&mut world, &nodes, Fx::ZERO);
    let table = world.get::<ContractTable>();
    assert_eq!(table.company_tax.quarter_payments[&key].assessment, Some(8));
    assert_eq!(table.intermediation.debts.len(), 1);
    assert_eq!(table.intermediation.debts[0].outstanding, 3);
    assert_eq!(world.get::<BankState>().reserve[0] - opening, 10);
}

#[test]
fn reserve_blockage_keeps_old_currency_refund_due_and_recipient_pays_the_fee() {
    let (mut world, mut nodes) = fixture(0);
    let home = nodes.level_start(WorldLevel::Nation) + 1;
    nodes.continent[home as usize] = 1;
    world.get_mut::<GroupTable>().node[0] = home;
    *world.get_mut::<BankState>() = BankState::new(2, 2);
    world.add(CurrencyState::new(2)).unwrap();
    transfer(
        &mut world,
        Account::Genesis,
        Account::BankReserve(0),
        20,
        TransferKind::Seeding,
    );
    let opening_records = world.journal.records().len();
    world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(Debt {
            debtor: Account::BankReserve(0),
            creditor: Account::Group(0),
            currency: 0,
            kind: DebtKind::TaxRefund,
            accrual_turn: 0,
            row: None,
            outstanding: 20,
        });
    world.get_mut::<SimClock>().turn = 1;
    settle_with_fee(&mut world, &nodes, Fx::from_permille(100));
    assert_eq!(
        world.get::<ContractTable>().intermediation.debts[0].outstanding,
        20
    );
    assert_eq!(world.journal.records().len(), opening_records);
    transfer(
        &mut world,
        Account::Genesis,
        Account::InternationalReserve(1),
        20,
        TransferKind::Seeding,
    );
    world.get_mut::<SimClock>().turn = 2;
    settle_with_fee(&mut world, &nodes, Fx::from_permille(100));
    assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
    assert_eq!(world.get::<BankState>().reserve[0], 0);
    assert_eq!(world.get::<BankState>().international_reserve, [20, 2]);
    assert_eq!(world.get::<GroupTable>().cash[0], 18);
    let fee = world.journal.records().last().unwrap();
    assert_eq!(
        (fee.kind, fee.payer, fee.payee, fee.amount),
        (
            TransferKind::FxFee,
            Account::Group(0),
            Account::InternationalReserve(1),
            2
        )
    );
}

#[test]
fn r18_quarter_close_fx_fee_survives_reload_and_enters_the_next_jurisdiction_once() {
    let (mut world, mut nodes) = fixture(200);
    let home = nodes.level_start(WorldLevel::Nation) + 1;
    nodes.continent[home as usize] = 1;
    world.get_mut::<GroupTable>().node[0] = home;
    *world.get_mut::<BankState>() = BankState::new(2, 2);
    world.add(CurrencyState::new(2)).unwrap();
    let old = open(&mut world, 0, 0, 200);
    enter(&mut world, old, 11, 100);
    world.get_mut::<SimClock>().turn = 12;
    settle_with_fee(&mut world, &nodes, Fx::from_permille(100));
    assert_eq!(world.get::<BankState>().reserve[0], 0);
    world.get_mut::<SimClock>().turn = 13;
    assess_at_opening(&mut world, &nodes, Fx::from_permille(100));
    settle(&mut world, &nodes);
    assert_eq!(world.get::<BankState>().reserve[0], 0);
    transfer(
        &mut world,
        Account::Genesis,
        Account::InternationalReserve(0),
        100,
        TransferKind::Seeding,
    );
    world.get_mut::<SimClock>().turn = 14;
    settle_with_fee(&mut world, &nodes, Fx::from_permille(100));
    let old_key = TaxQuarterKey {
        quarter: 0,
        period: old,
    };
    assert_eq!(world.get::<BankState>().reserve[0], 20);
    assert_eq!(world.journal.records().last().unwrap().amount, 2);

    let mut writer = DotNetWriter::new(Vec::new());
    world.get::<ContractTable>().write(&mut writer);
    let mut restored = ContractTable::default();
    restored
        .read(
            &mut DotNetReader::new(&writer.into_inner()),
            world.get::<ContractTable>().version(),
        )
        .unwrap();
    *world.get_mut::<ContractTable>() = restored;
    assert!(world
        .get_mut::<ContractTable>()
        .company_tax
        .close_period(old, 15));
    let new = open(&mut world, 15, 1, 200);
    world.get_mut::<CurrencyState>().exchange_rate[1] = Fx::from_ratio(1, 2);
    enter(&mut world, new, 15, 100);
    settle(&mut world, &nodes);
    settle(&mut world, &nodes);

    let ledger = &world.get::<ContractTable>().company_tax;
    assert_eq!(ledger.quarter_payments[&old_key].assessment, Some(20));
    assert_eq!(world.get::<BankState>().reserve[1], 19);
    let mut expenses = ledger
        .accruals()
        .iter()
        .filter(|entry| entry.kind == TaxEntryKind::ExchangeFee);
    let expense = expenses.next().unwrap();
    assert!(expenses.next().is_none());
    assert_eq!(
        (expense.week, expense.period, expense.currency),
        (15, new, 1)
    );
    assert_eq!(expense.to_jurisdiction_raw, Fx::ONE_RAW);
    assert_eq!(expense.amount, TaxAmount::from_coins(2));
}

#[test]
fn the_fee_of_a_tax_paid_at_the_opening_is_deducted_once() {
    let (mut world, mut nodes) = fixture(200);
    let home = nodes.level_start(WorldLevel::Nation) + 1;
    nodes.continent[home as usize] = 1;
    world.get_mut::<GroupTable>().node[0] = home;
    *world.get_mut::<BankState>() = BankState::new(2, 2);
    world.add(CurrencyState::new(2)).unwrap();
    let period = open(&mut world, 0, 0, 200);
    enter(&mut world, period, 12, 100);
    let fee_rate = Fx::from_permille(100);
    settle_with_fee(&mut world, &nodes, fee_rate);
    world.get_mut::<BankState>().international_reserve[0] = 100;
    world.get_mut::<SimClock>().turn = 13;
    assess_at_opening(&mut world, &nodes, fee_rate);
    assert_eq!(world.journal.records().last().unwrap().amount, 2);
    for week in 13..16 {
        world.get_mut::<SimClock>().turn = week;
        settle_with_fee(&mut world, &nodes, fee_rate);
    }
    let books = world.get::<ContractTable>().company_tax.accruals().iter();
    let fees = books.filter(|entry| entry.kind == TaxEntryKind::ExchangeFee);
    let booked: Vec<_> = fees.map(|fee| (fee.week, fee.amount)).collect();
    assert_eq!(booked, [(13, TaxAmount::from_coins(2))]);
}

#[test]
fn a_passed_part_of_a_tax_debt_leaves_the_attribution() {
    let (mut world, nodes) = fixture(12);
    let home = nodes.level_start(WorldLevel::Nation);
    let period = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, period, home);
    enter(&mut world, period, 12, 100);
    settle(&mut world, &nodes);
    world.get_mut::<SimClock>().turn = 13;
    assess_closing(&mut world, &nodes, Fx::ZERO, true);
    for (passed, left) in [(3, 5), (5, 0)] {
        let debt = world.get::<ContractTable>().intermediation.debts[0].clone();
        super::super::pass_company_tax_allotment(&mut world, &debt, passed);
        let table = world.get_mut::<ContractTable>();
        table.intermediation.debts[0].outstanding = left;
        let debts = &mut table.intermediation.debts;
        debts.retain(|debt| debt.outstanding > 0);
        let table = world.get::<ContractTable>();
        let debts = &table.intermediation.debts;
        assert!(table.company_tax.valid_allotment_accounts(&world, debts));
    }
}

/// Plays one quarter of the first company's `period` and assesses it at the next opening.
fn play_quarter(world: &mut WorldState, nodes: &NodeTable, period: TaxPeriodKey, quarter: i32) {
    let last = quarter * WEEKS_PER_QUARTER + WEEKS_PER_QUARTER - 1;
    enter(world, period, last, 100);
    settle(world, nodes);
    world.get_mut::<SimClock>().turn = last + 1;
    assess_at_opening(world, nodes, Fx::ZERO);
}

#[test]
fn a_quarter_close_drops_the_assessed_quarters_before_it_and_their_ended_periods() {
    let (mut world, nodes) = fixture(1_000);
    let home = nodes.level_start(WorldLevel::Nation);
    let old = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, old, home);
    play_quarter(&mut world, &nodes, old, 0);
    let ledger = &mut world.get_mut::<ContractTable>().company_tax;
    assert!(ledger.close_period(old, 13));
    let new = open(&mut world, 13, 0, 300);
    for quarter in 1..6 {
        play_quarter(&mut world, &nodes, new, quarter);
        let ledger = &world.get::<ContractTable>().company_tax;
        assert_eq!(ledger.periods().keys().collect::<Vec<_>>(), [&new]);
        assert_eq!(
            ledger.quarter_payments.keys().collect::<Vec<_>>(),
            [&TaxQuarterKey {
                quarter,
                period: new
            }]
        );
        assert!(ledger.allotment.periods.is_empty());
        reload_contract_table(&mut world);
    }
}

#[test]
fn a_quarter_close_keeps_only_the_tax_kinds_that_can_still_be_asked_for() {
    use crate::agents::intermediation::TaxRegime::{Annual, Quarterly};
    let (mut world, nodes) = fixture(1_000);
    let period = open(&mut world, 0, 0, 200);
    let kinds = [Annual, Quarterly];
    for quarter in 0..6 {
        let (previous, current) = (kinds[quarter % 2], kinds[(quarter + 1) % 2]);
        let first = quarter as i32 * WEEKS_PER_QUARTER;
        let state = &mut world.get_mut::<ContractTable>().intermediation;
        assert!(state.record_regime_boundary(0, first, previous, current));
        if quarter == 1 {
            assert!(state.record_regime_boundary(7, first, previous, current));
        }
        play_quarter(&mut world, &nodes, period, quarter as i32);

        let state = &world.get::<ContractTable>().intermediation;
        assert_eq!(state.regime_at(0, first), Some(current));
        assert_eq!(state.regime_at(0, first - 1), Some(previous));
        let last = (quarter > 0).then_some(kinds[0]);
        assert_eq!(state.regime_at(7, first + WEEKS_PER_QUARTER), last);
        let kept = state.regime_boundaries.keys().filter(|key| key.0 == 0);
        assert_eq!(kept.collect::<Vec<_>>(), [&(0, first)]);
        reload_contract_table(&mut world);
    }
}

#[test]
fn an_ended_period_stays_while_an_unpaid_tax_names_it() {
    let (mut world, nodes) = fixture(0);
    let home = nodes.level_start(WorldLevel::Nation);
    let old = open(&mut world, 0, 0, 200);
    enable_allotment(&mut world, &nodes, old, home);
    play_quarter(&mut world, &nodes, old, 0);
    let ledger = &mut world.get_mut::<ContractTable>().company_tax;
    assert!(ledger.close_period(old, 13));
    let new = open(&mut world, 13, 0, 200);
    play_quarter(&mut world, &nodes, new, 1);
    let keeps_old = |world: &WorldState| {
        let ledger = &world.get::<ContractTable>().company_tax;
        ledger.periods().contains_key(&old) && ledger.allotment.periods.contains_key(&old)
    };
    assert!(keeps_old(&world), "the first quarter's tax is unpaid");
    reload_contract_table(&mut world);

    world.get_mut::<GroupTable>().cash[0] = 1_000;
    play_quarter(&mut world, &nodes, new, 2);
    assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
    assert_eq!(Account::Noble(home).spendable(&world), Some(16));
    assert!(!keeps_old(&world));
}
