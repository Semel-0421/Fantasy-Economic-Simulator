use super::{
    tests::{at, fixture, group, reload, seeded_fixture},
    *,
};
#[path = "estate_tests.rs"]
mod estate_tests;
#[path = "rollback_tests.rs"]
mod rollback_tests;
use crate::agents::contract_system::{of_merchant, ContractRoute, ContractSystem, NewContract};
use crate::agents::groups::KIND_CLOSED_COMPANY;
use crate::agents::intermediation::custody;
use crate::agents::intermediation::expected_profit::{
    CarrierRoleForecast, ProfitForecast, QuarterlyRoleForecasts, RoleForecast,
};
use crate::agents::intermediation::partnership::rig::without_house_coins;
use crate::agents::intermediation::tax::{
    TaxAccrual, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey, TaxQuarterKey,
};
use crate::agents::intermediation::{
    CarriageIntake, CarriageProgress, CarriageTollArrear, Debt, DebtKind, DeliveryTerm, TaxRegime,
};
use crate::agents::merchant_vehicles::{vehicle_good, CART, PACK};
use crate::agents::merchants::exits::{rank_of, PayRank};
use crate::agents::production::lines::find_nearest_market;
use crate::agents::{BankState, IncomeTaxState, NpcLoanTable};
use crate::economy::markets::InventoryBasis;
use crate::economy::MarketStore;
use crate::pipeline::System;
use crate::world::{NodeBanks, RoadDistances};
use fes_core::Fx;

fn member(ctx: &mut SimContext, group: i32, cash: i64) {
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.group[0] = group;
    agents.cash[0] = cash;
    agents.vehicle[0] = PACK;
}

fn company(ctx: &mut SimContext, cash: i64) -> (i32, i32) {
    let home = ctx.world.get::<AgentTable>().home[0];
    let id = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_TRADING_COMPANY, home, -1, cash, false);
    member(ctx, id, 0);
    (id, home)
}

fn quarter_period(ctx: &mut SimContext, company: i32, home: i32, start: i32) -> TaxPeriodKey {
    let nodes = ctx.services.get::<NodeTable>();
    let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, home);
    assert!(nation >= 0);
    let key = TaxPeriodKey {
        taxpayer: Account::Group(company),
        start_turn: start,
    };
    assert!(ctx
        .world
        .get_mut::<ContractTable>()
        .company_tax
        .open_period(
            key,
            TaxJurisdictionPeriod {
                nation,
                currency: node_currency(nodes, home),
                rate_permille: 200,
                end_turn: None,
            }
        ));
    key
}

fn earn(ctx: &mut SimContext, period: TaxPeriodKey, amount: i64) {
    let week = ctx.turn();
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    assert!(ledger.accrue(TaxAccrual {
        actor: period.taxpayer,
        week,
        period,
        currency: ledger.periods()[&period].currency,
        to_jurisdiction_raw: Fx::ONE_RAW,
        amount: TaxAmount::from_coins(amount),
        kind: TaxEntryKind::GoodsRevenue,
        links: Vec::new(),
    }));
}

fn stock(
    ctx: &mut SimContext,
    home: i32,
    units: i32,
    price: i32,
    basis: InventoryBasis,
) -> (i32, usize) {
    let market = ctx.world.get::<MarketStore>();
    let nodes = ctx.services.get::<NodeTable>();
    let (node, cell) = market
        .cell_good
        .iter()
        .find_map(|&good| find_nearest_market(nodes, market, home, good))
        .unwrap();
    let market = ctx.world.get_mut::<MarketStore>();
    market.price[cell] = price;
    assert!(market.consign_owned_with_basis(cell, Account::Merchant(0), units, basis));
    (node as i32, cell)
}

fn seed_claim(ctx: &mut SimContext, company: i32, creditor: i32, price: i64) {
    let signed_currency = currency(ctx, creditor);
    assert!(ctx
        .world
        .get_mut::<ContractTable>()
        .intermediation
        .create_spin_off_claim(company, creditor, signed_currency, price)
        .is_some());
}

fn queue_absorption(
    ctx: &mut SimContext,
    taxpayer: Account,
    (home, buyer): (i32, i32),
    signed_currency: i32,
) {
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(Debt {
            debtor: taxpayer,
            creditor: Account::Households(home),
            currency: signed_currency,
            kind: DebtKind::Wage,
            accrual_turn: 25,
            row: Some(0),
            outstanding: 4,
        });
    queue_quarter_company_exit(
        ctx,
        QuarterlyCompanyExit {
            turn: 26,
            row: 0,
            receiver: Some(buyer),
        },
    )
    .unwrap();
}

/// Asserts the four absorption postings; returns how many journal records there are.
fn assert_absorption_records(
    ctx: &SimContext,
    taxpayer: Account,
    (home, creditor, buyer): (i32, i32, i32),
    treasury: usize,
) -> usize {
    let records: Vec<_> = ctx
        .world
        .journal
        .records()
        .iter()
        .map(|r| (r.turn, r.kind, r.payer, r.payee, r.amount))
        .collect();
    assert_eq!(
        records,
        [
            (
                26,
                TransferKind::Transfer,
                Account::Group(buyer),
                taxpayer,
                30
            ),
            (
                26,
                TransferKind::WeeklyWage,
                taxpayer,
                Account::Households(home),
                4
            ),
            (
                26,
                TransferKind::CompanyTax,
                taxpayer,
                Account::BankReserve(treasury as i32),
                5
            ),
            (
                26,
                TransferKind::Transfer,
                taxpayer,
                Account::Group(creditor),
                21
            ),
        ]
    );
    records.len()
}

fn assert_absorption_replays_once(sim: &crate::Simulation, records: usize) {
    let mut sim = reload(sim);
    let ctx = sim.context_mut();
    crate::pipeline::begin_turn(ctx).unwrap();
    assert_eq!(ctx.world.journal.records().len(), records);
    assert_eq!(
        ctx.world
            .get::<ContractTable>()
            .intermediation
            .liquidation_write_offs
            .len(),
        1
    );
}

#[test]
fn r55_absorption_assesses_the_old_quarter_then_pays_senior_claims_and_principal() {
    for mode in [1, 2] {
        let mut sim = without_house_coins(fixture(mode));
        let ctx = sim.context_mut();
        at(ctx, 24);
        let (debtor, home) = company(ctx, 5);
        let creditor = group(ctx, home, 0);
        let buyer = group(ctx, home, 30);
        seed_claim(ctx, debtor, creditor, 50);
        let (_, cell) = stock(
            ctx,
            home,
            3,
            10,
            InventoryBasis::tax_only(debtor, TaxAmount::from_coins(50).raw()),
        );
        let period = quarter_period(ctx, debtor, home, 13);
        let treasury =
            ctx.world.get::<ContractTable>().company_tax.periods()[&period].nation as usize;
        let initial_reserve = ctx.world.get::<BankState>().reserve[treasury];
        earn(ctx, period, 25);
        crate::pipeline::finish_turn(ctx).unwrap();
        earn(ctx, period, 75);
        crate::pipeline::finish_turn(ctx).unwrap();

        let key = TaxQuarterKey { quarter: 1, period };
        let mut sim = reload(&sim);
        let ctx = sim.context_mut();
        let signed_currency = currency(ctx, debtor);
        let before = &ctx
            .world
            .get::<ContractTable>()
            .company_tax
            .quarter_payments[&key];
        assert_eq!((before.advances_paid, before.assessment), (5, None));
        queue_absorption(ctx, period.taxpayer, (home, buyer), signed_currency);
        crate::pipeline::begin_turn(ctx).unwrap();

        let table = ctx.world.get::<ContractTable>();
        let assessment = &table.company_tax.quarter_payments[&key];
        assert_eq!(
            (assessment.advances_paid, assessment.assessment),
            (5, Some(10))
        );
        assert_eq!(
            table.intermediation.liquidation_write_offs[0].outstanding,
            29
        );
        assert_eq!(
            table.intermediation.liquidation_write_offs[0].currency,
            signed_currency
        );
        assert!(table.intermediation.spin_off_claims[&debtor].closed);
        assert_eq!(
            ctx.world.get::<BankState>().reserve[treasury] - initial_reserve,
            10
        );
        let records =
            assert_absorption_records(ctx, period.taxpayer, (home, creditor, buyer), treasury);
        let agents = ctx.world.get::<AgentTable>();
        assert_eq!((agents.group[0], agents.cash[0]), (buyer, 0));
        let market = ctx.world.get::<MarketStore>();
        let lot = market
            .titled_lots()
            .find(|(id, lot)| *id == cell && lot.owner == Account::Merchant(0))
            .unwrap()
            .1;
        assert_eq!(lot.basis.unwrap().tax_cost_raw(debtor), 0);
        assert!(!table
            .company_tax
            .accruals()
            .iter()
            .any(|item| item.actor == Account::Group(buyer)));
        assert_absorption_replays_once(&sim, records);
    }
}

#[test]
fn v50_return_offsets_the_original_creditor_and_sweeps_residual_cash() {
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        let ctx = sim.context_mut();
        // Only the company whose exit is requested participates in this opening.
        ctx.world.get_mut::<AgentTable>().mode[1..].fill(0);
        at(ctx, 26);
        let (debtor, home) = company(ctx, 30);
        let owner = group(ctx, home, 0);
        seed_claim(ctx, debtor, owner, 105);
        stock(ctx, home, 3, 35, InventoryBasis::tax_only(debtor, 0));
        queue_quarter_company_exit(
            ctx,
            QuarterlyCompanyExit {
                turn: 26,
                row: 0,
                receiver: None,
            },
        )
        .unwrap();
        crate::pipeline::begin_turn(ctx).unwrap();
        let groups = ctx.world.get::<GroupTable>();
        assert_eq!(groups.kind[debtor as usize], KIND_CLOSED_COMPANY);
        assert_eq!(groups.cash[debtor as usize], 0);
        let agents = ctx.world.get::<AgentTable>();
        assert_eq!((agents.group[0], agents.cash[0]), (owner, 30));
        assert_eq!(ctx.world.get::<IncomeTaxState>().merchant_start[0], 30);
        let state = &ctx.world.get::<ContractTable>().intermediation;
        let claim = &state.spin_off_claims[&debtor];
        assert_eq!(claim.original_principal - 105, claim.outstanding_principal);
        assert!(claim.closed);
        assert!(state.liquidation_write_offs.is_empty());
        let [sweep] = ctx.world.journal.records() else {
            panic!("one sweep, no transfer consideration")
        };
        assert_eq!(
            (sweep.payer, sweep.payee, sweep.amount, sweep.kind),
            (
                Account::Group(debtor),
                Account::Merchant(0),
                30,
                TransferKind::InternalFunding
            )
        );
    }
}

#[test]
fn p6_profit_cap_applies_only_to_ordinary_quarter_service() {
    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        at(ctx, 25);
        let (debtor, home) = company(ctx, 100);
        let creditor = group(ctx, home, 0);
        seed_claim(ctx, debtor, creditor, 50);
        // No profit is available for rank ⑤ during insolvency even with 100 cash.
        assert!(custody::close(ctx, 0));
        assert_eq!(ctx.world.get::<GroupTable>().cash[creditor as usize], 0);
        let period = quarter_period(ctx, debtor, home, 13);
        earn(ctx, period, 10);
        crate::pipeline::finish_turn(ctx).unwrap();
        let mut sim = reload(&sim);
        let ctx = sim.context_mut();
        crate::pipeline::begin_turn(ctx).unwrap();
        let claim = &ctx
            .world
            .get::<ContractTable>()
            .intermediation
            .spin_off_claims[&debtor];
        assert_eq!(claim.last_serviced_quarter, Some(1));
        assert_eq!(claim.original_principal - 8, claim.outstanding_principal);
        assert_eq!(ctx.world.get::<GroupTable>().cash[creditor as usize], 8);
        crate::pipeline::begin_turn(ctx).unwrap();
        assert_eq!(ctx.world.get::<GroupTable>().cash[creditor as usize], 8);
    }
}

#[test]
fn v52_groups_unpaid_wages_and_writes_off_tax_and_principal_once() {
    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        at(ctx, 26);
        let (debtor, home) = company(ctx, 10);
        let creditor = group(ctx, home, 0);
        seed_claim(ctx, debtor, creditor, 50);
        let currency = currency(ctx, debtor);
        let nation = ctx
            .services
            .get::<NodeBanks>()
            .nation_of(ctx.services.get::<NodeTable>(), home);
        let cases = [
            (24, DebtKind::Wage, Account::Households(home), 11),
            (25, DebtKind::Wage, Account::Households(home), 14),
            (25, DebtKind::Tax, Account::BankReserve(nation), 4),
        ];
        let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
        state.debts.extend(
            cases.map(|(accrual_turn, kind, creditor, outstanding)| Debt {
                debtor: Account::Group(debtor),
                creditor,
                currency,
                kind,
                accrual_turn,
                row: (kind == DebtKind::Wage).then_some(0),
                outstanding,
            }),
        );
        queue_quarter_company_exit(
            ctx,
            QuarterlyCompanyExit {
                turn: 26,
                row: 0,
                receiver: None,
            },
        )
        .unwrap();
        crate::pipeline::begin_turn(ctx).unwrap();
        let mut sim = reload(&sim);
        let ctx = sim.context_mut();
        crate::pipeline::begin_turn(ctx).unwrap();
        let state = &ctx.world.get::<ContractTable>().intermediation;
        assert!(state.debts.is_empty());
        let rows: Vec<_> = state
            .liquidation_write_offs
            .iter()
            .map(|debt| (debt.kind, debt.currency, debt.outstanding))
            .collect();
        assert_eq!(
            rows,
            [
                (DebtKind::SpinOff, currency, 50),
                (DebtKind::Wage, currency, 15),
                (DebtKind::Tax, currency, 4),
            ]
        );
        let [pay] = ctx.world.journal.records() else {
            panic!("only the funded portion of wages")
        };
        assert_eq!(
            (pay.kind, pay.amount, pay.payee),
            (TransferKind::WeeklyWage, 10, Account::Households(home))
        );
        assert_eq!(ctx.world.get::<AgentTable>().cash[0], 0);
    }
}

fn forecasts(carrier: bool) -> QuarterlyRoleForecasts {
    let base = RoleForecast {
        economics: ProfitForecast {
            revenue: TaxAmount::from_coins(100),
            ..ProfitForecast::default()
        },
        rate_permille: 200,
        loss_risk: Fx::ZERO,
    };
    QuarterlyRoleForecasts {
        trading_company: (!carrier).then_some(base),
        carrier: carrier.then(|| CarrierRoleForecast {
            base,
            trips: Vec::new(),
        }),
    }
}

fn role(ctx: &mut SimContext, carrier: bool, formation: Option<Formation>) {
    queue_quarter_role(
        ctx,
        QuarterlyRoleCandidate {
            turn: ctx.turn(),
            row: 0,
            formation,
            forecasts: forecasts(carrier),
        },
    )
    .unwrap();
}

fn sign_supply(ctx: &mut SimContext, from: i32, cell: usize) -> i32 {
    let nodes = ctx.services.get::<NodeTable>();
    let distances = ctx.services.get::<RoadDistances>();
    let markets = ctx.world.get::<MarketStore>();
    let good = markets.cell_good[cell];
    let (to, to_cell) = (0..nodes.count() as i32)
        .filter(|&node| node != from && node_currency(nodes, node) == node_currency(nodes, from))
        .filter_map(|node| {
            Some((
                distances.turns(from, node)?,
                node,
                markets.try_find_cell(node as usize, good)?,
            ))
        })
        .min()
        .map(|(_, node, destination)| (node, destination))
        .unwrap();
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.node[0] = from;
    agents.mode[0] = crate::agents::facilities::MODE_AUTOMATED;
    agents.home[1] = to;
    agents.cash[1] = 100;
    let table = ctx.world.get_mut::<ContractTable>();
    table.add(NewContract {
        seller: of_merchant(0),
        buyer: of_merchant(1),
        route: ContractRoute {
            from_cell: cell as i32,
            to_cell: to_cell as i32,
            from_node: from,
            to_node: to,
        },
        quantity: 2,
        unit_price: 10,
        end_turn: 50,
        prepaid: 0,
    });
    let id = *table.intermediation.supply_ids.last().unwrap();
    let terms = table.intermediation.supply.get_mut(&id).unwrap();
    terms.term = Some(DeliveryTerm::SupplierCarries);
    terms.shipper = Some(Account::Merchant(0));
    terms.linked_shipment = Some(0);
    id
}

fn assert_formation_closed(
    ctx: &mut SimContext,
    principal: i64,
    annual_due: i64,
    (contract, terms): (i32, &crate::agents::intermediation::SupplyTerms),
) -> i32 {
    let company = ctx.world.get::<AgentTable>().group[0];
    let state = &ctx.world.get::<ContractTable>().intermediation;
    assert_eq!(
        state.spin_off_claims[&company].original_principal,
        principal
    );
    assert_eq!(
        (state.regime_at(company, 25), state.regime_at(company, 26)),
        (Some(TaxRegime::Annual), Some(TaxRegime::Quarterly))
    );
    assert_eq!(ctx.world.get::<AgentTable>().cash[0], 40);
    let tax: i64 = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| r.payer == Account::Merchant(0) && r.kind == TransferKind::Tax)
        .map(|r| r.amount)
        .sum();
    assert_eq!(tax, annual_due);
    assert_eq!(state.supply[&contract], *terms);
    company
}

fn assert_pre_entry_booking_dispatches(
    sim: &crate::Simulation,
    contract: i32,
    terms: &crate::agents::intermediation::SupplyTerms,
) {
    let mut sim = reload(sim);
    let table = sim.world().get::<ContractTable>();
    assert_eq!(table.intermediation.supply_ids[0], contract);
    assert_eq!(table.intermediation.supply[&contract], *terms);
    assert_eq!(
        (table.seller[0], table.buyer[0], table.unit_price[0]),
        (of_merchant(0), of_merchant(1), 10)
    );
    assert_eq!(sim.world().get::<NpcLoanTable>().balance[0], 15);
    ContractSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    let table = sim.world().get::<ContractTable>();
    let [dispatch] = &table.intermediation.supply[&contract].dispatch_schedule[..] else {
        panic!("the pre-entry booking dispatches after the specialization change");
    };
    assert_eq!(
        table.intermediation.carriage[&dispatch.shipment].carrier,
        Account::Merchant(0)
    );
}

/// A merchant row of week 26 queued to form a company by `formation`: annual tax due, a cart, a
/// loan and a live supply contract. Returns the tax due, the contract and its terms.
fn queue_formation(
    ctx: &mut SimContext,
    formation: Formation,
) -> (i64, i32, crate::agents::intermediation::SupplyTerms) {
    at(ctx, 26);
    let home = ctx.world.get::<AgentTable>().home[0];
    let old = ctx.world.get::<AgentTable>().group[0];
    let annual_due = ctx.services.database.config.tax_company.mul_int(100);
    member(ctx, old, 40 + annual_due);
    {
        let count = ctx.world.get::<AgentTable>().count();
        let annual = ctx.world.get_mut::<IncomeTaxState>();
        annual.merchant_start.resize(count, 0);
        annual.opened = true;
        annual.restart_merchant(0, 40 + annual_due - 100);
    }
    ctx.world.get_mut::<AgentTable>().vehicle[0] = CART;
    let vehicle = vehicle_good(&ctx.services.database, CART).unwrap();
    let (_, vehicle_cell) = find_nearest_market(
        ctx.services.get::<NodeTable>(),
        ctx.world.get::<MarketStore>(),
        home,
        vehicle,
    )
    .unwrap();
    let (from, cell) = stock(
        ctx,
        home,
        2,
        10,
        InventoryBasis {
            book: 60,
            group: None,
            tax: None,
        },
    );
    assert_ne!(cell, vehicle_cell);
    ctx.world.get_mut::<MarketStore>().price[vehicle_cell] = 60;
    ctx.world.get_mut::<NpcLoanTable>().add(
        crate::agents::bank_npc::merchant_borrower(0),
        0,
        15,
        0,
    );
    let contract = sign_supply(ctx, from, cell);
    let terms = ctx.world.get::<ContractTable>().intermediation.supply[&contract].clone();
    role(ctx, false, Some(formation));
    (annual_due, contract, terms)
}

#[test]
fn v10_both_formations_close_annual_tax_and_preserve_debt_and_live_supply() {
    for mode in [1, 2] {
        for (formation, principal) in [
            (Formation::SelfBuyout { working_cash: 40 }, 65),
            (Formation::OwnerSpinOff, 105),
        ] {
            let mut sim = seeded_fixture(mode);
            let ctx = sim.context_mut();
            let (annual_due, contract, terms) = queue_formation(ctx, formation);
            crate::pipeline::begin_turn(ctx).unwrap();
            let company = assert_formation_closed(ctx, principal, annual_due, (contract, &terms));
            let mut sim = reload(&sim);
            let ctx = sim.context_mut();
            at(ctx, 39);
            role(ctx, true, None);
            crate::pipeline::begin_turn(ctx).unwrap();
            assert_eq!(ctx.world.get::<AgentTable>().group[0], company);
            assert_eq!(
                ctx.world.get::<GroupTable>().kind[company as usize],
                KIND_CARRIER
            );
            assert_pre_entry_booking_dispatches(&sim, contract, &terms);
        }
    }
}

#[test]
fn a_company_formed_at_the_opening_keeps_a_claim_save_loadable() {
    // Plan 4c 5.1b: `open_quarter` adds a group while a claim exists; the claim columns follow, so
    // a save made in the open input week loads.
    let mut sim = seeded_fixture(1);
    let ctx = sim.context_mut();
    queue_formation(ctx, Formation::OwnerSpinOff);
    let old = ctx.world.get::<AgentTable>().group[0];
    let home = ctx.world.get::<GroupTable>().node[old as usize];
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), home);
    assert!(nation >= 0);
    let (group, custody) = (Account::Group(old), Account::NationalCustody(nation));
    ctx.world.get_mut::<GroupTable>().cash[old as usize] += 50;
    let paid = crate::stats::transfer(&mut ctx.world, group, custody, 50, TransferKind::Deposit);
    assert_eq!(paid, 50);
    crate::agents::banks::change_group_claim(&mut ctx.world, old as usize, nation, paid);
    let before = ctx.world.get::<GroupTable>().count();
    sim.open_week().unwrap().unwrap();
    let groups = sim.world().get::<GroupTable>().count();
    assert!(groups > before, "the opening formed a company");
    let bank = sim.world().get::<BankState>();
    assert_eq!(bank.group_custody.len(), groups);
    assert_eq!(bank.group_custody[old as usize], 50);
    let loaded = reload(&sim);
    assert_eq!(loaded.world_hash(), sim.world_hash());
    assert_eq!(loaded.world().get::<BankState>(), bank);
}

#[test]
fn a_spin_off_claim_calls_nobody() {
    let mut sim = fixture(1);
    let ctx = sim.context_mut();
    at(ctx, 25);
    let (debtor, home) = company(ctx, 17);
    member(ctx, debtor, 150);
    let creditor = group(ctx, home, 0);
    seed_claim(ctx, debtor, creditor, 50);
    let period = quarter_period(ctx, debtor, home, 13);
    // 12 of the 17 coins are the company's tax.
    earn(ctx, period, 60);
    crate::pipeline::finish_turn(ctx).unwrap();
    crate::pipeline::begin_turn(ctx).unwrap();
    let state = &ctx.world.get::<ContractTable>().intermediation;
    let claim = &state.spin_off_claims[&debtor];
    let paid = claim.original_principal - claim.outstanding_principal;
    let groups = ctx.world.get::<GroupTable>();
    assert_eq!((paid, groups.cash[creditor as usize]), (5, 5));
    assert_eq!(ctx.world.get::<AgentTable>().cash[0], 150);
}

/// The row brings coins 40, goods at cost 60 and a loan of 15; its former owner keeps a claim.
#[test]
fn a_spin_off_claim_is_not_a_stake() {
    for (formation, claimed) in [
        (Formation::SelfBuyout { working_cash: 40 }, 65),
        (Formation::OwnerSpinOff, 105),
    ] {
        let mut sim = seeded_fixture(1);
        let ctx = sim.context_mut();
        queue_formation(ctx, formation);
        crate::pipeline::begin_turn(ctx).unwrap();
        let book = &ctx.world.get::<ContractTable>().partnership;
        assert_eq!(book.stakes[&0].stake, (85i64 - claimed).max(0));
        assert_eq!(book.accounts[&0].capital, 85);
        let before = book.clone();
        ctx.world.journal.clear();
        role(ctx, true, None);
        crate::pipeline::begin_turn(ctx).unwrap();
        let company = ctx.world.get::<AgentTable>().group[0] as usize;
        assert_eq!(ctx.world.get::<GroupTable>().kind[company], KIND_CARRIER);
        // A new specialty keeps the stake and the account; only spare capital returned.
        let book = &ctx.world.get::<ContractTable>().partnership;
        let mut account = book.accounts[&0].clone();
        assert!(account.capital <= before.accounts[&0].capital);
        account.capital = before.accounts[&0].capital;
        assert_eq!(account, before.accounts[&0]);
        assert_eq!(book.stakes, before.stakes);
    }
}

/// Coins 40, goods at cost 60 and a loan of 15; 30 coins go to the former owner, which keeps a
/// claim of 35.
#[test]
fn coins_paid_to_the_former_owner_are_no_stake() {
    let mut sim = seeded_fixture(1);
    let ctx = sim.context_mut();
    queue_formation(ctx, Formation::SelfBuyout { working_cash: 10 });
    crate::pipeline::begin_turn(ctx).unwrap();
    let company = ctx.world.get::<AgentTable>().group[0];
    let table = ctx.world.get::<ContractTable>();
    let claim = &table.intermediation.spin_off_claims[&company];
    assert_eq!(claim.original_principal, 35);
    assert_eq!(ctx.world.get::<AgentTable>().cash[0], 10);
    let book = &table.partnership;
    assert_eq!(
        (book.stakes[&0].stake, book.accounts[&0].capital),
        (55 - 35, 55)
    );
}

/// The cart is worth far more than the books say, so the coins paid for it exceed what the row had.
#[test]
fn a_buyout_above_the_book_leaves_no_negative_stake() {
    let mut sim = seeded_fixture(1);
    let ctx = sim.context_mut();
    queue_formation(ctx, Formation::SelfBuyout { working_cash: 10 });
    let cart = vehicle_good(&ctx.services.database, CART).unwrap();
    let markets = ctx.world.get_mut::<MarketStore>();
    for cell in 0..markets.cell_count() {
        if markets.cell_good[cell] == cart {
            markets.price[cell] = 600;
        }
    }
    let loans = ctx.world.get_mut::<NpcLoanTable>();
    let borrower = crate::agents::bank_npc::merchant_borrower(0);
    let at = loans.find(borrower).unwrap();
    loans.balance[at] = 99;
    crate::pipeline::begin_turn(ctx).unwrap();
    assert_eq!(ctx.world.get::<AgentTable>().cash[0], 10, "30 were paid");
    let book = &ctx.world.get::<ContractTable>().partnership;
    let stake = &book.stakes[&0];
    assert_eq!((stake.stake, stake.base), (0, 0));
    assert!(book.accounts[&0].capital >= 0);
}

/// The former owner's company moved to another currency after the claim was signed.
#[test]
fn a_spin_off_claim_is_paid_in_the_coins_of_a_creditor_that_moved() {
    let mut sim = fixture(1);
    let ctx = sim.context_mut();
    at(ctx, 26);
    let (debtor, home) = company(ctx, 100);
    let creditor = group(ctx, home, 0);
    seed_claim(ctx, debtor, creditor, 50);
    let signed = currency(ctx, creditor);
    let nodes = ctx.services.get::<NodeTable>();
    let mut all = 0..nodes.count() as i32;
    let abroad = all.find(|&node| node_currency(nodes, node) != signed);
    ctx.world.get_mut::<GroupTable>().node[creditor as usize] = abroad.unwrap();
    let moved = currency(ctx, creditor);
    let rates = ctx.world.get::<CurrencyState>();
    let due = rates.convert(50, signed as usize, moved as usize);
    let bank = ctx.world.get_mut::<crate::agents::BankState>();
    bank.international_reserve[moved as usize] = 1_000;
    succession::service_spin_off(ctx, debtor, &[], true);
    let groups = ctx.world.get::<GroupTable>();
    let left = groups.cash[debtor as usize];
    assert_eq!(groups.cash[creditor as usize], due);
    assert!((40..50).contains(&left), "50 and the fee: {left}");
    let state = &ctx.world.get::<ContractTable>().intermediation;
    assert!(state.spin_off_claims[&debtor].closed);
    assert!(state.liquidation_write_offs.is_empty());
}

/// The claim was signed in coins worth 4 of those both parties use now. The closing company has 3:
/// they buy no coin of the claim and are not taken for it.
#[test]
fn a_closing_pays_nothing_that_ends_no_coin_of_the_claim() {
    let mut sim = fixture(1);
    let ctx = sim.context_mut();
    at(ctx, 26);
    let (debtor, home) = company(ctx, 3);
    let creditor = group(ctx, home, 0);
    seed_claim(ctx, debtor, creditor, 50);
    let signed = currency(ctx, creditor);
    let nodes = ctx.services.get::<NodeTable>();
    let mut all = 0..nodes.count() as i32;
    let abroad = all.find(|&node| node_currency(nodes, node) != signed);
    let node = &mut ctx.world.get_mut::<GroupTable>().node;
    node[creditor as usize] = abroad.unwrap();
    node[debtor as usize] = abroad.unwrap();
    let moved = currency(ctx, creditor);
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates[signed as usize] = fes_core::Fx::from_int(4);
    rates[moved as usize] = fes_core::Fx::ONE;
    succession::service_spin_off(ctx, debtor, &[], true);
    let cash = &ctx.world.get::<GroupTable>().cash;
    assert_eq!((cash[debtor as usize], cash[creditor as usize]), (3, 0));
}

/// The next opening forgets what a closing left behind. A living company's settled claim stays:
/// it still names the former owner a leaving row returns to.
#[test]
fn the_opening_after_a_closing_forgets_its_losses_and_its_claim() {
    let mut sim = fixture(1);
    let ctx = sim.context_mut();
    at(ctx, 26);
    let (closing, home) = company(ctx, 3);
    let (living, creditor) = (group(ctx, home, 0), group(ctx, home, 0));
    seed_claim(ctx, closing, creditor, 50);
    seed_claim(ctx, living, creditor, 50);
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    state.spin_off_claims.get_mut(&living).unwrap().set_off(50);
    let exit = QuarterlyCompanyExit {
        turn: 26,
        row: 0,
        receiver: None,
    };
    queue_quarter_company_exit(ctx, exit).unwrap();
    crate::pipeline::begin_turn(ctx).unwrap();
    let kept = |ctx: &SimContext| {
        let state = &ctx.world.get::<ContractTable>().intermediation;
        assert!(state.spin_off_claims.values().all(|claim| claim.closed));
        let claims: Vec<_> = state.spin_off_claims.keys().copied().collect();
        (claims, state.liquidation_write_offs.len())
    };
    assert_eq!(kept(ctx), (vec![closing, living], 1));
    at(ctx, 39);
    crate::pipeline::begin_turn(ctx).unwrap();
    assert_eq!(kept(ctx), (vec![living], 0));
    let row = ctx.world.get::<AgentTable>().count() as i32 - 1;
    let receiver = succession::return_receiver(ctx, row, living);
    assert_eq!(receiver, Some(creditor));
}

#[test]
fn a_closed_companys_open_claims_and_commissions_are_written_off_once() {
    let mut sim = seeded_fixture(1);
    let ctx = sim.context_mut();
    ctx.world.get_mut::<AgentTable>().mode[1..].fill(0);
    at(ctx, 26);
    let (insurer, home) = company(ctx, 0);
    let [insured, agent, receiver] = [0, 0, 30].map(|cash| group(ctx, home, cash));
    let claim = |accrual_turn, outstanding| Debt {
        debtor: Account::Group(insurer),
        creditor: Account::Group(insured),
        currency: currency(ctx, insurer),
        kind: DebtKind::Claim,
        accrual_turn,
        row: None,
        outstanding,
    };
    let commission = Debt {
        creditor: Account::Group(agent),
        kind: DebtKind::Commission,
        ..claim(0, 20)
    };
    let debts = vec![claim(0, 40), commission, claim(1, 30)];
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .extend(debts);
    let claims_due = |ctx: &SimContext| {
        let period = crate::stats::aggregate::QuarterStats::default();
        let filed =
            crate::stats::disclosure::true_statement(ctx, insurer as usize, &period, None, None);
        filed.unwrap().balance.claims_due
    };
    assert_eq!(claims_due(ctx), 70);

    queue_quarter_company_exit(
        ctx,
        QuarterlyCompanyExit {
            turn: 26,
            row: 0,
            receiver: Some(receiver),
        },
    )
    .unwrap();
    crate::pipeline::begin_turn(ctx).unwrap();

    let kind = ctx.world.get::<GroupTable>().kind[insurer as usize];
    assert_eq!((kind, claims_due(ctx)), (KIND_CLOSED_COMPANY, 0));
    let accruals = ctx.world.journal.accruals().iter();
    let written: Vec<_> = accruals
        .filter(|entry| entry.kind == TransferKind::WriteOff)
        .map(|entry| (entry.payer, entry.payee, entry.amount))
        .collect();
    let lost = |creditor, coins| (Account::Group(insurer), Account::Group(creditor), coins);
    assert_eq!(written, [lost(insured, 70), lost(agent, 20)]);
}

/// A company with `cash` closes: what it pays, what it writes off, in order.
fn closes_owing(cash: i64) -> [Vec<(TransferKind, i64)>; 2] {
    let mut sim = fixture(1);
    let ctx = sim.context_mut();
    at(ctx, 26);
    let (debtor, home) = company(ctx, cash);
    let [former_owner, client] = [0, 0].map(|cash| group(ctx, home, cash));
    seed_claim(ctx, debtor, former_owner, 50);
    let currency = currency(ctx, debtor);
    let nodes = ctx.services.get::<NodeTable>();
    let treasury = Account::BankReserve(ctx.services.get::<NodeBanks>().nation_of(nodes, home));
    let (household, client) = (Account::Households(home), Account::Group(client));
    let owed = [
        (22, DebtKind::Toll, treasury, 8),
        (23, DebtKind::EmployerUpkeep, household, 7),
        (24, DebtKind::Commission, client, 9),
        (25, DebtKind::Tax, treasury, 5),
        (24, DebtKind::AdvanceRefund, client, 6),
        (25, DebtKind::Claim, client, 20),
        (25, DebtKind::Wage, household, 10),
    ];
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    let owed = owed.map(|(accrual_turn, kind, creditor, outstanding)| Debt {
        debtor: Account::Group(debtor),
        creditor,
        currency,
        kind,
        accrual_turn,
        row: None,
        outstanding,
    });
    let toll = Debt {
        accrual_turn: 21,
        outstanding: 3,
        ..owed[0].clone()
    };
    state.debts.extend(owed);
    owe_carriage_toll(ctx, toll);
    let exit = QuarterlyCompanyExit {
        turn: 26,
        row: 0,
        receiver: None,
    };
    queue_quarter_company_exit(ctx, exit).unwrap();
    crate::pipeline::begin_turn(ctx).unwrap();
    let kind = ctx.world.get::<GroupTable>().kind[debtor as usize];
    assert_eq!(kind, KIND_CLOSED_COMPANY);
    assert!(!debts_name(ctx, Account::Group(debtor)));
    let journal = &ctx.world.journal;
    let paid = journal.records().iter();
    let paid = paid.filter(|entry| entry.payer == Account::Group(debtor));
    let lost = journal.accruals().iter();
    let lost = lost.filter(|entry| entry.kind == TransferKind::WriteOff);
    [
        paid.map(|entry| (entry.kind, entry.amount)).collect(),
        lost.map(|entry| (entry.kind, entry.amount)).collect(),
    ]
}

fn owe_carriage_toll(ctx: &mut SimContext, debt: Debt) {
    let mut progress = CarriageProgress::new(CarriageIntake::MarketShelf, 3, 4);
    let arrear = CarriageTollArrear { dispatch: 3, debt };
    progress.toll_arrears.push(arrear);
    let table = ctx.world.get_mut::<ContractTable>();
    table.carriage_progress.insert(7, progress);
}

fn debts_name(ctx: &SimContext, account: Account) -> bool {
    ctx.world.get::<ContractTable>().has_open_claim(account)
}

#[test]
fn a_closing_company_pays_claims_tolls_and_commissions_at_their_rank() {
    use TransferKind as T;
    let ranked = [
        (T::WeeklyWage, 10),
        (T::Withdraw, 6),
        (T::Claim, 20),
        (T::CompanyTax, 5),
        (T::ShipperToll, 3),
        (T::ShipperToll, 8),
        (T::Upkeep, 7),
        (T::AgencyCommission, 9),
    ];
    let [paid, lost] = closes_owing(74);
    assert_eq!(paid[..8], ranked);
    assert_eq!(paid[8..].iter().map(|entry| entry.1).sum::<i64>(), 6);
    assert_eq!(lost.iter().map(|entry| entry.1).sum::<i64>(), 44);

    let [paid, lost] = closes_owing(54);
    assert_eq!(paid[..6], ranked[..6]);
    assert_eq!(paid[6..], [(T::Upkeep, 2)]);
    assert_eq!(lost.iter().map(|entry| entry.1).sum::<i64>(), 50 + 5 + 9);

    let [paid, lost] = closes_owing(12);
    assert_eq!(paid, [(T::WeeklyWage, 10), (T::Withdraw, 2)]);
    // The client's rest, 4 and 20, then its commission; the treasury's tax, then both tolls.
    let lost: Vec<_> = lost.into_iter().map(|entry| entry.1).collect();
    assert_eq!(lost.iter().sum::<i64>(), 50 + 24 + 9 + 5 + 11 + 7);
    assert!(lost.contains(&24) && lost.contains(&11));
}

#[test]
fn what_one_creditor_loses_counts_at_the_rank_of_each_debt() {
    let mut sim = seeded_fixture(1);
    let ctx = sim.context_mut();
    let (debtor, home) = company(ctx, 0);
    let creditor = Account::Group(group(ctx, home, 0));
    let lost = |kind, outstanding| Debt {
        debtor: Account::Group(debtor),
        creditor,
        currency: currency(ctx, debtor),
        kind,
        accrual_turn: 0,
        row: None,
        outstanding,
    };
    let debts = [
        lost(DebtKind::Commission, 20),
        lost(DebtKind::Claim, 40),
        lost(DebtKind::Toll, 5),
        lost(DebtKind::AdvanceRefund, 2),
    ];
    let toll = lost(DebtKind::Toll, 3);
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    state.debts.extend(debts);
    owe_carriage_toll(ctx, toll);
    succession::write_off_liquidation_debts(ctx, Account::Group(debtor));
    let state = &ctx.world.get::<ContractTable>().intermediation;
    let lost = state.liquidation_write_offs.iter();
    let lost: Vec<_> = lost
        .map(|debt| (rank_of(debt.kind), debt.outstanding))
        .collect();
    assert_eq!(lost, [(PayRank::Client, 42), (PayRank::Operating, 28)]);
    let table = ctx.world.get::<ContractTable>();
    assert!(table.carriage_progress[&7].toll_arrears.is_empty());
}
