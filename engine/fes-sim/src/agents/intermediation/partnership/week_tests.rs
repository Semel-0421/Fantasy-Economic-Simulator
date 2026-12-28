use super::super::figures::RowFigures;
use super::super::rig::{Firm, OPENING};
use super::*;
use crate::agents::groups::KIND_WHOLESALER;
use crate::agents::intermediation::{DebtKind, Dismissal, DismissalCause};
use crate::agents::merchant_vehicles::{vehicle_good, CART, PACK};
use crate::agents::merchants::exits::liquidation::step_down_vehicle;
use crate::agents::order_system::OrderSystem;
use crate::agents::orders::OrderTable;
use crate::agents::LodState;
use crate::economy::markets::dealer_offer;
use crate::economy::{HouseholdCash, MarketStore};
use crate::pipeline::System;
use crate::stats::Account;
use crate::SimClock;
use fes_core::SimDetail;

/// A firm whose markets are all detailed, so its rows are stepped.
fn detailed(mut firm: Firm) -> Firm {
    set_detail(&mut firm, SimDetail::Detailed);
    firm
}

fn set_detail(firm: &mut Firm, detail: SimDetail) {
    let lod = firm.ctx_mut().services.get_mut::<LodState>();
    lod.detail.fill(detail as u8);
}

/// Closes the week. Returns the coins row 0 got.
fn given(firm: &mut Firm) -> i64 {
    let (coins, total) = (firm.cash(0), firm.total_coins());
    close_merchant_week(firm.ctx_mut()).unwrap();
    assert_eq!(firm.total_coins(), total);
    firm.cash(0) - coins
}

fn row_figures(firm: &Firm) -> (i64, i64, i64) {
    let (account, assets) = (firm.account(0), &firm.assets(0));
    let figures = RowFigures { account, assets };
    (assets.set_aside, figures.own_left(), figures.profit())
}

#[test]
fn a_member_is_filled_to_its_working_cash() {
    let mut firm = detailed(Firm::trading().hire(30, 30, 0).company_coins(500));
    assert_eq!(given(&mut firm), 70);
    let end = (firm.cash(0), firm.account(0).capital, firm.company_cash());
    assert_eq!(end, (100, 100, 430));
    assert_eq!(given(&mut firm), 0, "a full row gets nothing");
}

#[test]
fn rows_are_filled_in_order_until_the_coins_end() {
    let firm = Firm::trading().hire(30, 30, 0).hire(30, 30, 0);
    let mut firm = detailed(firm.company_coins(100));
    assert_eq!(given(&mut firm), 70);
    assert_eq!((firm.cash(1), firm.company_cash()), (60, 0));
}

#[test]
fn the_next_payroll_and_open_debts_are_kept() {
    let firm = Firm::trading().hire(0, 0, 0).company_coins(100);
    let mut firm = detailed(firm.owes(DebtKind::Toll, Account::Households(0), 25));
    let config = &mut std::sync::Arc::make_mut(&mut firm.ctx_mut().services.database).config;
    config.labor_weekly_wage = 60;
    assert_eq!(given(&mut firm), 15);
}

#[test]
fn the_ceiling_stops_capital() {
    let mut firm = detailed(
        Firm::trading()
            .hire(0, 480, 0)
            .lots(0, 480)
            .company_coins(500),
    );
    assert_eq!(firm.config().merchant_exits.capital_ceiling, 5);
    assert_eq!(given(&mut firm), 20);
    assert_eq!(given(&mut firm), 0);
}

#[test]
fn a_deposit_may_fund_a_top_up() {
    let mut firm = detailed(Firm::trading().hire(30, 30, 0).company_coins(70));
    firm.deposit(70);
    let company = firm.company;
    let coins = company_coins(firm.world(), &firm.ctx().services, company);
    assert_eq!((coins.free, coins.payable), (70, 0));
    assert_eq!(given(&mut firm), 70);
}

fn home(firm: &Firm) -> i32 {
    firm.world().get::<AgentTable>().home[firm.rows[0] as usize]
}

#[test]
fn no_top_up_on_the_road_when_marked_or_unstepped() {
    let firm = || detailed(Firm::trading().hire(30, 30, 0).company_coins(500));
    let mut travelling = firm();
    let row = travelling.rows[0];
    let agents = travelling.world_mut().get_mut::<AgentTable>();
    agents.destination[row as usize] = 1;
    agents.arrival_turn[row as usize] = OPENING + 3;
    let mut marked = firm();
    let dismissal = Dismissal {
        employer: marked.company,
        weeks: 2,
        last_week: OPENING,
        reserve_only_weeks: 0,
        trigger: Some(OPENING),
        pending: false,
        cause: DismissalCause::Wage,
    };
    marked.table_mut().dismissals.insert(row, dismissal);
    let mut unstepped = firm();
    set_detail(&mut unstepped, SimDetail::Aggregate);
    for firm in [&mut travelling, &mut marked, &mut unstepped] {
        assert_eq!(given(firm), 0);
    }
    set_detail(&mut unstepped, SimDetail::Detailed);
    assert_eq!(given(&mut unstepped), 70, "stepped again");
}

/// The market that serves the firm's home with carts, at `price`, and its good.
fn cart_market(firm: &mut Firm, price: i32) -> (usize, i32) {
    let cart = vehicle_good(&firm.ctx().services.database, CART).unwrap();
    let node = home(firm) as usize;
    let markets = firm.world_mut().get_mut::<MarketStore>();
    let cell = markets.try_find_cell(node, cart).expect("a cart market");
    markets.price[cell] = price;
    (cell, cart)
}

#[test]
fn example_12_the_company_owes_what_the_own_coins_paid() {
    let mut firm = Firm::trading().hire(160, 60, 100);
    let (row, node) = (firm.rows[0], home(&firm));
    let (cell, _) = cart_market(&mut firm, 100);
    let seller = Account::Households(node);
    let world = firm.world_mut();
    let markets = world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(cell, seller, 1));
    let orders = world.get_mut::<OrderTable>();
    orders.add(row, node, cell as i32, 1, OPENING, CART);
    world.get_mut::<SimClock>().turn = OPENING + 1;
    OrderSystem.execute(firm.ctx_mut()).unwrap();
    assert_eq!((firm.cash(0), row_figures(&firm)), (60, (100, 100, -100)));

    let lead = firm.config().order_lead_weeks;
    firm.world_mut().get_mut::<SimClock>().turn += lead;
    OrderSystem.execute(firm.ctx_mut()).unwrap();
    let account = firm.account(0);
    assert_eq!((account.capital, account.held), (0, 40));
    assert_eq!((firm.cash(0), row_figures(&firm)), (60, (0, 100, 0)));
    let vehicle = &firm.world().get::<AgentTable>().vehicle;
    assert_eq!(vehicle[row as usize], CART);
}

#[test]
fn a_vehicle_sold_returns_as_capital() {
    let mut firm = Firm::trading().hire(0, 20, 0);
    let (row, node) = (firm.rows[0], home(&firm));
    let price = (1..).find(|&price| dealer_offer(price, 0) == 35);
    let (cell, _) = cart_market(&mut firm, price.unwrap());
    let world = firm.world_mut();
    world.get_mut::<HouseholdCash>().pending_units[cell] = 1000;
    world.get_mut::<AgentTable>().vehicle[row as usize] = CART;
    let groups = world.get_mut::<GroupTable>();
    let dealer = (0..groups.count())
        .find(|&group| groups.kind[group] == KIND_WHOLESALER && groups.node[group] == node)
        .expect("a dealer");
    groups.cash[dealer] = 100;
    assert!(step_down_vehicle(firm.ctx_mut(), row));
    assert_eq!((firm.cash(0), firm.account(0).capital), (35, 55));
    let vehicle = &firm.world().get::<AgentTable>().vehicle;
    assert_eq!(vehicle[row as usize], PACK);
}
