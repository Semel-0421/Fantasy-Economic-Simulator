use super::*;
use crate::agents::groups::KIND_COMPANY_ESTATE;
use crate::agents::intermediation::Dismissal;

fn coin_balances(ctx: &SimContext) -> Vec<i128> {
    let nodes = ctx.services.get::<NodeTable>();
    let mut by_currency = vec![0; nodes.continent_count() as usize];
    for (account, cash) in Account::balances(&ctx.world) {
        let currency = node_currency(nodes, account.node(&ctx.world));
        by_currency[currency as usize] += i128::from(cash);
    }
    by_currency
}

pub(super) fn trigger_exit(ctx: &mut SimContext, company: i32, forced: bool) {
    let turn = ctx.turn();
    if forced {
        ctx.world.get_mut::<ContractTable>().dismissals.insert(
            0,
            Dismissal {
                employer: company,
                weeks: 14,
                last_week: turn - 1,
                reserve_only_weeks: 0,
                trigger: Some(turn - 2),
                pending: false,
                cause: crate::agents::intermediation::DismissalCause::Wage,
            },
        );
    } else {
        queue_quarter_company_exit(
            ctx,
            QuarterlyCompanyExit {
                turn,
                row: 0,
                receiver: None,
            },
        )
        .unwrap();
    }
}

fn wage_due(ctx: &mut SimContext, estate: i32, home: i32) {
    let accrued = ctx.turn() - 1;
    let currency = currency(ctx, estate);
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(Debt {
            debtor: Account::Group(estate),
            creditor: Account::Households(home),
            currency,
            kind: DebtKind::Wage,
            accrual_turn: accrued,
            row: Some(0),
            outstanding: 4,
        });
}

fn assert_waiting(ctx: &SimContext, estate: i32, forced: bool, group_cash: i64) {
    let state = &ctx.world.get::<ContractTable>().intermediation;
    assert_eq!(state.spin_off_claims[&estate].outstanding_principal, 6);
    assert!(state
        .debts
        .iter()
        .any(|debt| debt.debtor == Account::Group(estate)
            && debt.kind == DebtKind::Wage
            && debt.outstanding == 4));
    assert!(state.liquidation_write_offs.is_empty());
    let groups = ctx.world.get::<GroupTable>();
    assert_eq!(groups.cash[estate as usize], group_cash);
    assert_eq!(ctx.world.get::<AgentTable>().cash[0], 0);
    assert_eq!(ctx.world.get::<AgentTable>().group[0] != estate, forced);
    assert_eq!(state.company_estates.contains_key(&estate), forced);
    assert_eq!(state.pending_company_exits.contains_key(&0), !forced);
    assert_eq!(
        groups.kind[estate as usize],
        if forced {
            KIND_COMPANY_ESTATE
        } else {
            KIND_TRADING_COMPANY
        }
    );
}

fn assert_closed(ctx: &mut SimContext, estate: i32, creditor: i32, row_cash: i64) {
    let groups = ctx.world.get::<GroupTable>();
    assert_eq!(groups.kind[estate as usize], KIND_CLOSED_COMPANY);
    assert_eq!(groups.cash[estate as usize], 0);
    assert_eq!(groups.cash[creditor as usize], 6);
    assert_eq!(ctx.world.get::<AgentTable>().cash[0], row_cash);
    let state = &ctx.world.get::<ContractTable>().intermediation;
    let claim = &state.spin_off_claims[&estate];
    assert_eq!(
        claim.original_principal - groups.cash[creditor as usize],
        claim.outstanding_principal
    );
    assert!(claim.closed);
    assert!(!state.company_estates.contains_key(&estate));
    assert!(!state.pending_company_exits.contains_key(&0));
    let before = ctx.world.journal.records().len();
    crate::pipeline::begin_turn(ctx).unwrap();
    assert_eq!(ctx.world.journal.records().len(), before);
}

fn check_fx_exit(mode: i32, forced: bool, capacity: i64) {
    let mut sim = fixture(mode);
    let ctx = sim.context_mut();
    at(ctx, 26);
    let (estate, home) = company(ctx, 40);
    let creditor = group(ctx, home, 0);
    seed_claim(ctx, estate, creditor, 6);
    wage_due(ctx, estate, home);
    let nodes = ctx.services.get::<NodeTable>();
    let source = node_currency(nodes, home);
    let foreign = (0..nodes.count() as i32)
        .find(|&node| node_currency(nodes, node) != source)
        .unwrap();
    let target = node_currency(nodes, foreign);
    ctx.world.get_mut::<AgentTable>().home[0] = foreign;
    ctx.world
        .get_mut::<CurrencyState>()
        .exchange_rate
        .fill(Fx::ONE);
    ctx.world.get_mut::<BankState>().international_reserve[target as usize] = capacity;

    let opening = coin_balances(ctx);
    trigger_exit(ctx, estate, forced);
    crate::pipeline::begin_turn(ctx).unwrap();
    assert_waiting(ctx, estate, forced, 40);
    assert!(ctx.world.journal.records().is_empty());
    assert_eq!(coin_balances(ctx), opening);

    let mut sim = reload(&sim);
    let ctx = sim.context_mut();
    assert_waiting(ctx, estate, forced, 40);
    at(ctx, 39);
    ctx.world.get_mut::<BankState>().international_reserve[target as usize] = 60;
    let opening = coin_balances(ctx);
    crate::pipeline::begin_turn(ctx).unwrap();
    let fee = ctx.services.database.config.exchange_fee.mul_int(30);
    assert_closed(ctx, estate, creditor, 30 - fee);
    assert_eq!(coin_balances(ctx), opening);
}

#[test]
fn blocked_and_partial_sweeps_roll_back_ordinary_exits_and_preserve_mandatory_estates() {
    for mode in [1, 2] {
        for forced in [false, true] {
            for capacity in [0, 10] {
                check_fx_exit(mode, forced, capacity);
            }
        }
    }
}

fn prepare_unpaid_refund(ctx: &mut SimContext, estate: i32, home: i32) -> usize {
    let period = quarter_period(ctx, estate, home, 13);
    earn(ctx, period, 100);
    crate::pipeline::finish_turn(ctx).unwrap();
    let week = ctx.turn();
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    let record = ledger.periods()[&period];
    assert!(ledger.accrue(TaxAccrual {
        actor: period.taxpayer,
        week,
        period,
        currency: record.currency,
        to_jurisdiction_raw: Fx::ONE_RAW,
        amount: TaxAmount::from_coins(100),
        kind: TaxEntryKind::CostOfGoodsSold,
        links: Vec::new(),
    }));
    crate::pipeline::finish_turn(ctx).unwrap();
    let nation = record.nation as usize;
    ctx.world.get_mut::<BankState>().reserve[nation] = 0;
    nation
}

#[test]
fn an_unpaid_treasury_refund_keeps_the_estate_open_until_the_actual_receipt() {
    for mode in [1, 2] {
        for forced in [false, true] {
            let mut sim = fixture(mode);
            let ctx = sim.context_mut();
            at(ctx, 24);
            let (estate, home) = company(ctx, 30);
            let creditor = group(ctx, home, 0);
            seed_claim(ctx, estate, creditor, 6);
            let treasury = prepare_unpaid_refund(ctx, estate, home);
            wage_due(ctx, estate, home);

            let opening = coin_balances(ctx);
            trigger_exit(ctx, estate, forced);
            crate::pipeline::begin_turn(ctx).unwrap();
            assert_waiting(ctx, estate, forced, 10);
            let table = ctx.world.get::<ContractTable>();
            assert!(table.intermediation.debts.iter().any(|debt| {
                debt.creditor == Account::Group(estate)
                    && debt.kind == DebtKind::TaxRefund
                    && debt.outstanding == 20
            }));
            assert_eq!(coin_balances(ctx), opening);

            let mut sim = reload(&sim);
            let ctx = sim.context_mut();
            at(ctx, 39);
            ctx.world.get_mut::<BankState>().reserve[treasury] = 20;
            let opening = coin_balances(ctx);
            crate::pipeline::begin_turn(ctx).unwrap();
            assert_closed(ctx, estate, creditor, 20);
            assert_eq!(coin_balances(ctx), opening);
            assert_eq!(
                ctx.world
                    .journal
                    .records()
                    .iter()
                    .filter(|entry| entry.kind == TransferKind::CompanyTaxRefund)
                    .count(),
                1
            );
        }
    }
}
