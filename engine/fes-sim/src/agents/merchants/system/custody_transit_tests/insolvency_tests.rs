use super::*;
use crate::agents::intermediation::custody::{self, ClaimCause};
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::merchants::exits::estate::{estate_goods, pay_estates};
use crate::agents::merchants::exits::BankruptcyCause;
use crate::agents::{FacilityTable, NpcLoanTable};
use crate::economy::settlement::exchange::ExchangeBudget;

fn assert_retry_after_reload(rig: &mut DispatchRig, id: i32, good: i32) {
    let row = rig.row as usize;
    let owner = Account::Merchant(rig.shipper);
    let holder = merchant_holder(rig.row);
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = 2;
    rig.restore();
    let saved = rig.sim.save();
    go_bankrupt_all(rig.sim.context_mut(), [(row, BankruptcyCause::OwnDebt)]);
    let table = rig.sim.world().get::<ContractTable>();
    assert_eq!(table.custody.returns[&id].original_returned, 0);
    assert!(table.custody.claims.is_empty());
    assert_eq!(table.carriage_progress[&id].original_refunded, 100);
    assert_eq!(
        rig.sim
            .world()
            .get::<CargoTable>()
            .quantity_of(holder, good),
        10
    );
    // Only the week of the attempt changes with no viable return target.
    assert_ne!(saved, rig.sim.save());

    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = 3;
    let market = ctx.world.get_mut::<MarketStore>();
    let cell = market.try_find_cell(rig.origin as usize, good).unwrap();
    assert_eq!(
        market.withdraw_owned(cell, Account::Households(rig.origin), 10),
        10
    );
    go_bankrupt_all(ctx, [(row, BankruptcyCause::OwnDebt)]);
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, owner), 10);
    assert_eq!(ctx.world.get::<CargoTable>().quantity_of(holder, good), 0);
    let table = ctx.world.get::<ContractTable>();
    assert_eq!(table.custody.returns[&id].original_returned, 10);
    assert_eq!(table.carriage_progress[&id].original_paid, 0);
    assert_eq!(table.carriage_progress[&id].original_refunded, 100);
}

#[test]
fn aggregate_custody_retries_held_returns_after_reload() {
    let mut rig = DispatchRig::new();
    rig.sim
        .context_mut()
        .services
        .get_mut::<RouteHazards>()
        .base_danger
        .fill(0);
    let id = rig.sign(0, 10, 100);
    rig.run(0);
    rig.leave_carrier();
    let good = rig.destinations[0].1;
    let row = rig.row as usize;
    let holder = merchant_holder(rig.row);
    block_returns(&mut rig, good);
    go_bankrupt_all(rig.sim.context_mut(), [(row, BankruptcyCause::OwnDebt)]);

    let table = rig.sim.world().get::<ContractTable>();
    assert_eq!(table.custody.returns[&id].original_held, 10);
    assert_eq!(table.custody.returns[&id].original_returned, 0);
    assert_eq!(table.carriage_progress[&id].original_refunded, 100);
    assert_eq!(table.intermediation.escrows[&id].balance, 0);
    assert!(table.intermediation.shipments.is_empty());
    assert_eq!(
        rig.sim
            .world()
            .get::<CargoTable>()
            .quantity_of(holder, good),
        10
    );

    assert_retry_after_reload(&mut rig, id, good);
}

fn seed_pending_dismissal(ctx: &mut SimContext, row: i32, owner: i32, origin: i32) -> usize {
    use crate::agents::intermediation::Dismissal;
    use crate::world::node_currency;
    let agents = ctx.world.get_mut::<AgentTable>();
    let idle = agents.add(origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
    agents.group[idle] = owner;
    let currency = node_currency(ctx.services.get::<NodeTable>(), origin);
    let table = ctx.world.get_mut::<ContractTable>();
    table.dismissals.insert(
        row,
        Dismissal {
            employer: owner,
            weeks: 14,
            reserve_only_weeks: 0,
            last_week: 25,
            trigger: Some(20),
            pending: false,
            cause: crate::agents::intermediation::DismissalCause::Wage,
        },
    );
    table.intermediation.debts.push(Debt {
        debtor: Account::Group(owner),
        creditor: Account::Households(origin),
        currency,
        kind: DebtKind::Wage,
        accrual_turn: 25,
        row: Some(row),
        outstanding: 3,
    });
    idle
}

fn assert_forced_release_at(
    ctx: &mut SimContext,
    week: i32,
    (row, owner, idle): (i32, i32, usize),
) {
    use crate::agents::intermediation::{hiring::payroll_employer, opening_employment};
    ctx.world.get_mut::<SimClock>().turn = week;
    ctx.world.journal.clear();
    crate::pipeline::begin_turn(ctx).unwrap();
    assert_eq!(opening_employment(ctx).forced_releases, 1);
    assert_eq!(opening_employment(ctx).insolvent_pending, 0);
    assert_eq!(payroll_employer(&ctx.world, row), None);
    assert_eq!(payroll_employer(&ctx.world, idle as i32), Some(owner));
    assert_eq!(ctx.world.get::<AgentTable>().cash[idle], 0);
    let table = ctx.world.get::<ContractTable>();
    assert!(!table.dismissals.contains_key(&row));
    assert!(table.intermediation.debts.iter().any(|d| {
        d.kind == DebtKind::Wage && d.debtor == Account::Group(owner) && d.outstanding == 3
    }));
}

fn reload_and_return_stock(
    rig: &mut DispatchRig,
    (id, row, owner, good): (i32, i32, i32, i32),
) -> &mut SimContext {
    use crate::agents::intermediation::hiring::payroll_employer;
    rig.restore();
    let ctx = rig.sim.context_mut();
    assert!(ctx.world.get::<ContractTable>().dismissals[&row].pending);
    ctx.world.get_mut::<SimClock>().turn = 27;
    ctx.world.journal.clear();
    let market = ctx.world.get_mut::<MarketStore>();
    let cell = market.try_find_cell(rig.origin as usize, good).unwrap();
    assert_eq!(
        market.withdraw_owned(cell, Account::Households(rig.origin), 10),
        10
    );
    go_bankrupt_all(ctx, [(row as usize, BankruptcyCause::OwnDebt)]);
    let table = ctx.world.get::<ContractTable>();
    assert_eq!(table.custody.returns[&id].original_returned, 10);
    assert!(table.dismissals[&row].pending);
    assert_eq!(payroll_employer(&ctx.world, row), Some(owner));

    ctx
}

#[test]
fn mandatory_release_waits_for_customer_title_and_reloads_the_latch() {
    use crate::agents::intermediation::{hiring::payroll_employer, opening_employment};

    for mode in [SimDetail::Detailed, SimDetail::Aggregate] {
        let mut rig = DispatchRig::new();
        rig.sim
            .context_mut()
            .services
            .get_mut::<LodState>()
            .detail
            .fill(mode as u8);
        rig.sim
            .context_mut()
            .services
            .get_mut::<RouteHazards>()
            .base_danger
            .fill(0);
        let id = rig.sign(0, 10, 100);
        if mode == SimDetail::Aggregate {
            rig.run(0);
        }
        let (row, owner, good) = (rig.row, rig.carrier, rig.destinations[0].1);
        block_returns(&mut rig, good);
        let ctx = rig.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = 26;
        ctx.world.journal.clear();
        let idle = seed_pending_dismissal(ctx, row, owner, rig.origin);
        crate::pipeline::begin_turn(ctx).unwrap();
        assert_eq!(opening_employment(ctx).forced_releases, 0);
        assert_eq!(opening_employment(ctx).insolvent_pending, 1);
        assert_eq!(payroll_employer(&ctx.world, row), Some(owner));
        assert!(ctx.world.get::<ContractTable>().dismissals[&row].pending);

        let ctx = reload_and_return_stock(&mut rig, (id, row, owner, good));
        assert_forced_release_at(ctx, 39, (row, owner, idle));
    }
}

#[test]
fn company_estate_sells_existing_stock_but_cannot_make_a_new_purchase() {
    use crate::agents::groups::KIND_COMPANY_ESTATE;
    use crate::economy::settlement::{clear_market_order, quote_market_order, MarketOrder};

    let mut rig = DispatchRig::new();
    let ctx = rig.sim.context_mut();
    let origin = rig.origin;
    let estate = Account::Group(rig.carrier);
    let buyer_group =
        ctx.world
            .get_mut::<GroupTable>()
            .add(KIND_CARRIER, origin, -1, 10_000, false);
    let buyer = Account::Group(buyer_group);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets
        .try_find_cell(origin as usize, rig.destinations[0].1)
        .unwrap();
    markets.price[cell] = 10;
    let stock: Vec<_> = markets
        .titled_lots()
        .filter(|(market_cell, _)| *market_cell == cell)
        .map(|(_, lot)| (lot.owner, lot.units))
        .collect();
    for (owner, units) in stock {
        markets.withdraw_owned(cell, owner, units);
    }
    assert!(markets.consign_owned(cell, buyer, 1));
    let order = MarketOrder {
        buyer: estate,
        cell,
        units: 1,
        limit: 10,
    };
    assert!(quote_market_order(ctx, order).is_some());

    ctx.world.get_mut::<GroupTable>().kind[rig.carrier as usize] = KIND_COMPANY_ESTATE;
    let first = ctx.world.journal.records().len();
    assert!(clear_market_order(ctx, order).is_none());
    assert_eq!(ctx.world.journal.records().len(), first);
    let markets = ctx.world.get_mut::<MarketStore>();
    assert_eq!(markets.withdraw_owned(cell, buyer, 1), 1);
    assert!(markets.consign_owned(cell, estate, 1));
    let order = MarketOrder { buyer, ..order };
    let fill = clear_market_order(ctx, order).unwrap();
    assert!(fill.fills.iter().any(|fill| fill.owner == estate));
}

/// Clears the whole shelf of `good` at the origin.
fn free_room(rig: &mut DispatchRig, good: i32) -> usize {
    let origin = rig.origin;
    let market = rig.sim.context_mut().world.get_mut::<MarketStore>();
    let cell = market.try_find_cell(origin as usize, good).unwrap();
    let units = market.owned_by(cell, Account::Households(origin));
    market.withdraw_owned(cell, Account::Households(origin), units);
    cell
}

fn units_in_estates(rig: &DispatchRig) -> i32 {
    let goods = estate_goods(rig.sim.world());
    goods.map(|(_, _, _, lot)| lot.units).sum()
}

#[test]
fn client_goods_go_to_the_estate_and_back_to_their_owner() {
    let mut rig = DispatchRig::new();
    let id = rig.sign(0, 7, 100);
    rig.leave_carrier();
    let (row, good) = (rig.row as usize, rig.destinations[0].1);
    let owner = Account::Merchant(rig.shipper);
    block_returns(&mut rig, good);
    let fail = |rig: &mut DispatchRig, week| {
        let ctx = rig.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = week;
        go_bankrupt_all(ctx, [(row, BankruptcyCause::OwnDebt)]);
        let waits = &ctx.world.get::<ContractTable>().custody.pending_rows;
        waits.contains_key(&(row as i32))
    };
    for week in 1..=13 {
        assert!(fail(&mut rig, week), "week {week}");
    }
    assert_eq!(units_in_estates(&rig), 0);
    assert!(!fail(&mut rig, 14), "the wait has ended");
    assert_eq!(units_in_estates(&rig), 7);
    let returns = &rig.sim.world().get::<ContractTable>().custody.returns[&id];
    assert_eq!((returns.original_held, returns.original_returned), (7, 7));

    // The goods in the estate pass the load checks.
    rig.restore();
    assert_eq!(units_in_estates(&rig), 7);
    let cell = free_room(&mut rig, good);
    let ctx = rig.sim.context_mut();
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    pay_estates(ctx, &mut budget);
    budget.put_back(&mut ctx.world);
    assert_eq!(units_in_estates(&rig), 0);
    let markets = rig.sim.world().get::<MarketStore>();
    assert_eq!(markets.owned_by(cell, owner), 7);
}

#[test]
fn a_pending_dismissal_ends_after_the_wait_and_the_next_opening() {
    use crate::agents::intermediation::opening_employment;
    let mut rig = DispatchRig::new();
    rig.sign(0, 7, 100);
    let (row, owner, good) = (rig.row, rig.carrier, rig.destinations[0].1);
    block_returns(&mut rig, good);
    let origin = rig.origin;
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = 26;
    let idle = seed_pending_dismissal(ctx, row, owner, origin);
    crate::pipeline::begin_turn(ctx).unwrap();
    for week in 26..=52 {
        ctx.world.get_mut::<SimClock>().turn = week;
        if week == 39 {
            crate::pipeline::begin_turn(ctx).unwrap();
            assert_eq!(
                opening_employment(ctx).forced_releases,
                0,
                "a week too early"
            );
        }
        if week == 52 {
            break;
        }
        go_bankrupt_all(ctx, [(row as usize, BankruptcyCause::OwnDebt)]);
        assert!(ctx.world.get::<ContractTable>().dismissals[&row].pending);
    }
    assert_forced_release_at(ctx, 52, (row, owner, idle));
    let rows = &ctx.world.get::<ContractTable>().exits.rows;
    assert_eq!(rows[&row].waiting_since, None);
    assert_eq!(units_in_estates(&rig), 7);
}

fn block_returns(rig: &mut DispatchRig, good: i32) {
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<AgentTable>().cash[rig.row as usize] = -10_000;
    ctx.world.get_mut::<GroupTable>().cash[rig.carrier as usize] = 0;
    ctx.world.get_mut::<FacilityTable>().level.fill(0);
    let market = ctx.world.get_mut::<MarketStore>();
    for node in 0..market.market_count() {
        if let Some(cell) = market.try_find_cell(node, good) {
            let room = market.consign_room(cell);
            assert!(market.consign_owned(cell, Account::Households(node as i32), room));
        }
    }
}

#[test]
fn bankruptcy_prefers_a_reachable_shelf_then_uses_a_warehouse() {
    for shelf_has_room in [true, false] {
        let mut rig = DispatchRig::new();
        let id = rig.sign(0, 6, 50);
        rig.leave_carrier();
        let (destination, good) = rig.destinations[0];
        let owner = Account::Merchant(rig.shipper);
        block_returns(&mut rig, good);
        let ctx = rig.sim.context_mut();
        let facilities = ctx.world.get_mut::<FacilityTable>();
        let index = facilities
            .node
            .iter()
            .position(|&node| node == rig.origin)
            .unwrap();
        facilities.level[index] = 1;
        let warehouse = crate::agents::cargo::warehouse_holder(index as i32);
        ctx.world.get_mut::<CargoTable>().clear(warehouse);
        let market = ctx.world.get_mut::<MarketStore>();
        let cell = market.try_find_cell(destination as usize, good).unwrap();
        if shelf_has_room {
            assert_eq!(
                market.withdraw_owned(cell, Account::Households(destination), 6),
                6
            );
        }
        go_bankrupt_all(ctx, [(rig.row as usize, BankruptcyCause::OwnDebt)]);
        let market = ctx.world.get::<MarketStore>();
        assert_eq!(
            market.owned_by(cell, owner),
            if shelf_has_room { 6 } else { 0 }
        );
        let cargo = ctx.world.get::<CargoTable>();
        let stored = cargo.available_title(warehouse, good, owner);
        assert_eq!(stored, if shelf_has_room { 0 } else { 6 });
        assert_eq!(
            ctx.world.get::<ContractTable>().custody.returns[&id].original_returned,
            6
        );
    }
}

#[test]
fn same_turn_bank_service_does_not_seize_returned_title() {
    let mut rig = DispatchRig::new();
    let id = rig.sign(0, 7, 50);
    rig.leave_carrier();
    let (origin, good) = (rig.origin, rig.destinations[0].1);
    let owner = Account::Merchant(rig.shipper);
    let row = rig.row as usize;
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<AgentTable>().cash[row] = -10_000;
    ctx.world.get_mut::<GroupTable>().cash[rig.carrier as usize] = 0;
    go_bankrupt_all(ctx, [(row, BankruptcyCause::OwnDebt)]);
    let turn = ctx.turn();
    let loans = ctx.world.get_mut::<NpcLoanTable>();
    let loan = loans.borrower.len();
    loans.add(
        crate::agents::bank_npc::merchant_borrower(rig.row),
        0,
        100,
        100,
    );
    loans.overdue_weeks[loan] = ctx.services.database.config.loan_grace_weeks;
    crate::agents::bank_system::BankSystem.execute(ctx).unwrap();
    assert_eq!(ctx.turn(), turn);
    assert_eq!(
        ctx.world.get::<ContractTable>().custody.returns[&id].original_returned,
        7
    );
    let market = ctx.world.get::<MarketStore>();
    let cell = market.try_find_cell(origin as usize, good).unwrap();
    assert_eq!(market.owned_by(cell, owner), 7);
    assert!(ctx
        .world
        .journal
        .goods()
        .iter()
        .all(|sale| sale.seller != owner));
}

fn assert_v44_split(table: &ContractTable, id: i32) {
    let progress = &table.carriage_progress[&id];
    assert_eq!(
        (progress.original_paid, progress.original_refunded),
        (40, 10)
    );
    assert_eq!(table.intermediation.escrows[&id].balance, 0);
    let claim = &table.custody.claims[0];
    assert_eq!((claim.paid, claim.written_off), (15, 25));
    assert_eq!(
        table
            .intermediation
            .debts
            .iter()
            .map(|entry| entry.outstanding)
            .collect::<Vec<_>>(),
        [9, 8]
    );
}

#[test]
fn forced_release_payments_follow_v44_and_write_off_client_residue_once() {
    let mut rig = DispatchRig::new();
    let id = rig.sign(0, 10, 50);
    let row = rig.row;
    let group = Account::Group(rig.carrier);
    let owner = Account::Merchant(rig.shipper);
    let wages = Account::Households(rig.origin);
    let ctx = rig.sim.context_mut();
    let currency = ctx.world.get::<ContractTable>().intermediation.carriage[&id].currency;
    ctx.world.get_mut::<CargoTable>().take_carriage(
        merchant_holder(rig.shipper),
        rig.destinations[0].1,
        Some(id),
        10,
    );
    ctx.world.get_mut::<AgentTable>().cash[row as usize] = 10;
    ctx.world.get_mut::<GroupTable>().cash[rig.carrier as usize] = -10;
    let table = ctx.world.get_mut::<ContractTable>();
    let terms = table.intermediation.carriage.get_mut(&id).unwrap();
    terms.delivered_units = 8;
    terms.losses.push(Loss {
        cause: LossCause::Raid,
        units: 2,
    });
    let debt = |kind, creditor, outstanding| Debt {
        debtor: group,
        creditor,
        currency,
        kind,
        accrual_turn: 0,
        row: Some(row),
        outstanding,
    };
    table.intermediation.debts.extend([
        debt(DebtKind::Wage, wages, 25),
        debt(DebtKind::Tax, Account::InternationalReserve(currency), 9),
        debt(DebtKind::SpinOff, owner, 8),
    ]);
    table
        .custody
        .add_claim(id, ClaimCause::Damages, debt(DebtKind::Shipper, owner, 40));
    // What a forced release runs: the row is a member, so it does not go bankrupt itself.
    custody::close(ctx, row);
    assert_v44_split(ctx.world.get::<ContractTable>(), id);
    assert_eq!(Account::Merchant(row).spendable(&ctx.world), Some(0));
    assert_eq!(group.spendable(&ctx.world), Some(0));
    let tail: Vec<_> = ctx
        .world
        .journal
        .records()
        .iter()
        .map(|record| record.kind)
        .collect();
    assert!(tail.ends_with(&[
        TransferKind::CarriageFreight,
        TransferKind::Withdraw,
        TransferKind::InternalFunding,
        TransferKind::WeeklyWage,
        TransferKind::CarriageDamages
    ]));
    ctx.world.get_mut::<SimClock>().turn = 1;
    rig.restore();
    let ctx = rig.sim.context_mut();
    let before = ctx.world.journal.accruals().len();
    custody::close(ctx, row);
    assert_eq!(ctx.world.journal.accruals().len(), before);
    let claim = &ctx.world.get::<ContractTable>().custody.claims[0];
    assert_eq!((claim.paid, claim.written_off), (15, 25));
}
