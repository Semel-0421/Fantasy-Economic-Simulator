//! Founding after the houses reserve their works (NC3, NC5).
use crate::common::bank_kit::banks;
use crate::common::companies::{plant, Plant};
use crate::common::land::{node, LandMap, MIDDLE, WEST};
use crate::common::metals::set_turn;
use crate::lord_works::{Manor, IMPROVER};
use fes_sim::agents::bank_npc::merchant_borrower;
use fes_sim::agents::credit::SecuredBill;
use fes_sim::agents::facilities::{MODE_AUTOMATED, OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::groups::{group_start_cash, private_enterprise_at, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::intermediation::partnership::{CapitalDebt, Liability};
use fes_sim::agents::intermediation::{
    CarriageIntake, CarriageProgress, CarriageTollArrear, Debt, DebtKind, Employment,
};
use fes_sim::agents::investment::InvestmentSystem;
use fes_sim::agents::local_rule::{LocalRule, LocalRuleSystem};
use fes_sim::agents::merchants::capital_start;
use fes_sim::agents::private_banks::deposits::deposit;
use fes_sim::agents::{AgentTable, BillRoom, ContractTable, GroupTable, NobleState, NpcLoanTable};
use fes_sim::stats::Account::{BankReserve, Group, Merchant, Noble};
use fes_sim::testing::companies::{candidates, capital_debts};
use fes_sim::testing::{lay_to_rest, run_alone};
use fes_sim::world::node_currency;
use fes_sim::SimClock;

#[test]
fn an_improver_sets_its_works_aside_before_it_founds() {
    let mut manor = Manor::of(
        &LandMap::new(&["company.least_stake,100"]),
        MIDDLE,
        IMPROVER,
    );
    let house = manor.house;
    // The keep is 39 weeks out of 52, rounded down.
    manor.world_mut::<LocalRule>().income_last[house as usize] = 134;
    manor.world_mut::<NobleState>().cash[house as usize] = 600;
    set_turn(&mut manor.sim, 52);
    run_alone(&mut InvestmentSystem::default(), manor.sim.context_mut()).unwrap();
    assert_eq!(manor.aside(), 400);
    assert!(candidates(manor.sim.context(), manor.place).contains(&(Noble(house), 100)));
    run_alone(&mut LocalRuleSystem, manor.sim.context_mut()).unwrap();
    assert_eq!(manor.aside(), 400);
}

#[test]
fn the_works_run_though_the_payback_key_is_zero() {
    let mut manor = Manor::of(
        &LandMap::new(&["investment.payback_years,0"]),
        MIDDLE,
        IMPROVER,
    );
    manor.spare(500);
    let mut investment = InvestmentSystem::default();
    for (turn, aside) in [(0, 0), (51, 0), (52, 400)] {
        set_turn(&mut manor.sim, turn);
        run_alone(&mut investment, manor.sim.context_mut()).unwrap();
        assert_eq!(manor.aside(), aside, "turn {turn}");
    }
}

/// Only the purses funded below have spare coins.
fn town() -> Manor {
    let mut manor = Manor::new(IMPROVER);
    manor.world_mut::<AgentTable>().cash.fill(0);
    manor.world_mut::<GroupTable>().cash.fill(0);
    manor
}

fn merchant(m: &mut Manor, spare: i64) -> i32 {
    let home = m.place;
    let ctx = m.sim.context_mut();
    let agents = ctx.world.get_mut::<AgentTable>();
    let row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 0);
    let seed = ctx.world.get::<SimClock>().seed;
    let keep = capital_start(&ctx.services.database.config, seed, row as i32);
    ctx.world.get_mut::<AgentTable>().cash[row] = keep + spare;
    row as i32
}

fn family(m: &mut Manor, spare: i64) -> i32 {
    let ctx = m.sim.context_mut();
    let config = &ctx.services.database.config;
    let groups = ctx.world.get_mut::<GroupTable>();
    let id = private_enterprise_at(groups, m.place, config);
    groups.is_player[id as usize] = 0;
    groups.cash[id as usize] = group_start_cash(config, KIND_PRIVATE_ENTERPRISE) + spare;
    id
}

#[test]
fn a_merchant_with_coins_only_in_the_vault_is_a_candidate() {
    let mut m = town();
    let row = merchant(&mut m, 50_000);
    let [_, trade] = banks(&m.sim);
    let coins = m.world_mut::<AgentTable>().cash[row as usize];
    assert_eq!(
        deposit(&mut m.sim.context_mut().world, Merchant(row), trade, coins),
        coins
    );
    assert_eq!(m.world_mut::<AgentTable>().cash[row as usize], 0);
    assert_eq!(
        candidates(m.sim.context(), m.place),
        [(Merchant(row), 50_000)]
    );
}

#[test]
fn the_order_is_spare_then_sort_then_id() {
    let mut m = town();
    let [first, second, rich] = [50_000, 50_000, 50_001].map(|coins| merchant(&mut m, coins));
    let id = family(&mut m, 50_000);
    m.spare(50_000);
    let away = node(&m.sim, WEST);
    m.world_mut::<AgentTable>().node[first as usize] = away;
    assert_eq!(
        candidates(m.sim.context(), m.place),
        [
            (Merchant(rich), 50_001),
            (Merchant(first), 50_000),
            (Merchant(second), 50_000),
            (Noble(m.house), 50_000),
            (Group(id), 50_000),
        ]
    );
    family(&mut m, 50_002);
    assert_eq!(candidates(m.sim.context(), m.place)[0], (Group(id), 50_002));
    assert!(candidates(m.sim.context(), away).is_empty());
}

#[test]
fn who_may_not_found() {
    let mut m = town();
    let [hired, dormant, player, founder] = [50_000; 4].map(|coins| merchant(&mut m, coins));
    merchant(&mut m, 49_999);
    let id = family(&mut m, 50_000);
    m.spare(50_000);
    assert_eq!(candidates(m.sim.context(), m.place).len(), 6);
    let employment = Employment {
        employer: id,
        pre_hire_group: None,
    };
    m.world_mut::<ContractTable>()
        .intermediation
        .employment
        .insert(hired, employment);
    lay_to_rest(m.sim.context_mut(), dormant);
    m.world_mut::<AgentTable>().owner[player as usize] = OWNER_PLAYER;
    m.world_mut::<GroupTable>().is_player[id as usize] = 1;
    let members =
        [Merchant(founder), Noble(m.house)].map(|holder| (holder, 50_000, Liability::Unlimited));
    plant(
        &mut m.sim,
        m.place,
        Plant {
            members: members.into(),
            ..Plant::default()
        },
    );
    assert!(candidates(m.sim.context(), m.place).is_empty());

    let capital = node(&m.sim, WEST);
    let nobles = m.world_mut::<NobleState>();
    let king = nobles.city_holder[capital as usize];
    nobles.cash[king as usize] = 1_000_000;
    assert!(candidates(m.sim.context(), capital).is_empty());
    assert!(candidates(m.sim.context(), king).is_empty());
}

#[test]
fn only_open_amounts_count_and_one_overdue_week_rules_a_merchant_out() {
    let mut m = town();
    let row = merchant(&mut m, 51_000);
    let debtor = Merchant(row);
    let currency = node_currency(m.sim.context().services.get(), m.place);
    set_turn(&mut m.sim, 8);
    let loans = m.world_mut::<NpcLoanTable>();
    let loan = loans.balance.len();
    loans.add(merchant_borrower(row), 0, 100, 10);
    let bills = &mut m.world_mut::<BillRoom>().secured;
    let bill = bills.len();
    for (id, recourse, due) in [(1, true, 8), (2, false, 7)] {
        bills.push(SecuredBill {
            id,
            borrower: debtor,
            lender: BankReserve(0),
            cell: 0,
            face: 900,
            advance: 800,
            balance: 200,
            due,
            recourse,
            guarantor: -1,
            payable_at: -1,
        });
    }
    let check = |m: &Manor| candidates(m.sim.context(), m.place);
    assert_eq!(check(&m), [(debtor, 50_700)]);
    m.world_mut::<NpcLoanTable>().overdue_weeks[loan] = 1;
    assert!(check(&m).is_empty());
    m.world_mut::<NpcLoanTable>().overdue_weeks[loan] = 0;
    m.world_mut::<BillRoom>().secured[bill].due = 7;
    assert!(check(&m).is_empty());
    m.world_mut::<BillRoom>().secured[bill].due = 8;

    let creditor = Noble(m.house);
    let debt = |kind, outstanding| Debt {
        debtor,
        creditor,
        currency,
        kind,
        accrual_turn: 8,
        row: Some(row),
        outstanding,
    };
    let table = m.world_mut::<ContractTable>();
    table
        .intermediation
        .debts
        .push(debt(DebtKind::OwnUpkeep, 300));
    let mut progress = CarriageProgress::new(CarriageIntake::MarketShelf, 1, 2);
    progress.toll_arrears.push(CarriageTollArrear {
        dispatch: 1,
        debt: debt(DebtKind::Toll, 150),
    });
    table.carriage_progress.insert(1, progress);
    capital_debts(&mut m.sim.context_mut().world).push(CapitalDebt {
        debtor,
        creditor,
        currency,
        made: 4,
        outstanding: 250,
        taken_over: Some(8),
        before_successor: false,
    });
    assert_eq!(check(&m), [(debtor, 50_000)]);
    m.world_mut::<ContractTable>()
        .intermediation
        .debts
        .last_mut()
        .unwrap()
        .accrual_turn = 7;
    assert!(check(&m).is_empty());
}
