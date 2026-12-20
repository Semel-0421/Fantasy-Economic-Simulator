//! What the bank screens and the statistics office read of the private banks (Plan 4a Task 11,
//! spec 7 and E3).
use crate::common;

use common::bank_kit::*;
use common::banks::{found_player_company, player_at_branch};
use common::build_sample;
use fes_core::Fx;
use fes_sim::agents::asset_prices::{households_holder, share_price, PLAYER_HOLDER};
use fes_sim::agents::private_banks::deposits::deposit;
use fes_sim::agents::private_banks::fund::{fund_holder, subscribe, FundTable};
use fes_sim::agents::private_banks::lender::{lendable, lenders_of, LenderId};
use fes_sim::agents::private_banks::shares::BankShareTable;
use fes_sim::agents::private_banks::term::{open_deposit, TermBuckets};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{
    BankState, BillRoom, CustodyTable, FinanceState, GroupTable, LoanTable, NpcLoanTable,
    PlayerState, PurseState, ShareTable,
};
use fes_sim::commands::bank::TakeLoan;
use fes_sim::commands::{Command, CommandResult};
use fes_sim::economy::HouseholdState;
use fes_sim::stats::aggregate::Scope;
use fes_sim::stats::office::{office_table, Period, Table};
use fes_sim::stats::visibility::EconomicActor;
use fes_sim::stats::Account;
use fes_sim::views::{self, BankView, PrivateBanksView};
use fes_sim::Simulation;

fn world() -> Simulation {
    build_sample(&["bank.resolution_weeks,1000", "bank.term_weeks,\"1,52,104\""])
}

fn view(sim: &Simulation) -> PrivateBanksView {
    views::private_banks(sim.context())
}

fn bank_view(sim: &Simulation, bank: i32) -> BankView {
    let all = view(sim).banks;
    all.into_iter().find(|b| b.bank == bank).expect("the bank")
}

fn purse(sim: &Simulation) -> Account {
    Account::Player(continent(sim) as i32)
}

fn stand_at(sim: &mut Simulation, node: i32) {
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.node = node;
    player.travel_destination = -1;
}

/// The player with a deposit, a time deposit, fund units and shares at the trade bank, which has
/// made a bonus issue and paid a dividend.
fn busy_world() -> (Simulation, i32) {
    let mut sim = world();
    player_at_branch(&mut sim, NATION);
    let [_, trade] = banks(&sim);
    give_coins(&mut sim, 900_000);
    let holder = purse(&sim);
    with(&mut sim, |w, c| {
        assert_eq!(deposit(w, holder, trade, 100_000), 100_000);
        assert_eq!(open_deposit(w, c, holder, trade, 52, 50_000), 50_000);
    });
    let fund = sim.world().get::<FundTable>().of_bank(trade).unwrap();
    assert!(with(&mut sim, |w, _| subscribe(w, fund, holder, 40_000)) > 0);
    let table = sim.context_mut().world.get_mut::<BankShareTable>();
    table.add(trade, households_holder(NATION as i32), -1_000);
    table.add(trade, PLAYER_HOLDER, 1_000);
    desk(&mut sim, |d| d.bonus_issue_shares(trade, 2));
    let cash = 4 * sim.world().get::<PrivateBanks>().start_capital[trade as usize];
    set_capital(&mut sim, trade, cash);
    let book = fes_sim::agents::private_banks::shares::book_capital(sim.world(), refs(&sim), trade);
    sim.context_mut()
        .world
        .get_mut::<PrivateBanks>()
        .quarter_book[trade as usize] = book - 200_000;
    desk(&mut sim, |d| d.pay_dividends());
    (sim, trade)
}

#[test]
fn view_totals_match_the_accounts() {
    let (mut sim, _) = busy_world();
    for _ in 0..3 {
        sim.step().expect("step");
    }
    let seen = view(&sim);
    let world = sim.world();
    let banks = world.get::<PrivateBanks>();
    let all: Vec<i32> = (0..banks.postal.len() as i32)
        .flat_map(|n| banks.of_nation(n))
        .collect();
    assert_eq!(
        seen.banks.iter().map(|b| b.bank).collect::<Vec<_>>(),
        all,
        "every bank, by nation, postal before trade"
    );
    let buckets = world.get::<TermBuckets>();
    let bills = world.get::<BillRoom>();
    for b in &seen.banks {
        let g = b.bank as usize;
        assert_eq!(b.capital, world.get::<GroupTable>().cash[g]);
        assert_eq!(b.demand_deposits, world.get::<CustodyTable>().vault[g]);
        let held: i64 = b.holders.iter().map(|h| h.1).sum();
        assert_eq!(held, b.shares_outstanding, "holders of bank {g}");
        let owed: i64 = (0..buckets.count())
            .filter(|&r| buckets.bank[r] == b.bank)
            .map(|r| buckets.idle[r] + buckets.lent[r])
            .sum();
        let shown: i64 = b.buckets.iter().map(|t| t.1 + t.2).sum();
        assert_eq!(shown, owed, "time deposits of bank {g}");
        let fund = world.get::<FundTable>().of_bank(b.bank).unwrap();
        assert_eq!(b.fund_units, world.get::<FundTable>().units[fund]);
        let face: i64 = bills
            .secured
            .iter()
            .filter(|bill| bill.guarantor == b.bank)
            .map(|bill| bill.face)
            .sum();
        assert_eq!(b.guaranteed_face, face);
        assert_eq!(b.guarantee_reserve, face, "rule F2 for guarantees");
        assert_eq!(b.lender, LenderId::bank(b.bank).0);
        assert_eq!(b.nation, banks.nation_of(b.bank));
    }
    assert_eq!(
        seen.here.custody,
        world.get::<BankState>().national_custody[NATION]
    );
}

#[test]
fn view_shows_what_the_player_holds() {
    let (sim, trade) = busy_world();
    let seen = view(&sim);
    let mine = seen.banks.iter().find(|b| b.bank == trade).unwrap();
    assert_eq!(mine.player.deposit, 100_000);
    assert_eq!(
        mine.player.term_deposits.iter().map(|t| t.1).sum::<i64>(),
        50_000
    );
    assert!(mine.player.units > 0 && mine.player.units_value > 0);
    assert_eq!(mine.player.shares, 2_000);
    assert!(mine.fund_value > 0);
}

/// The closing balance of `table` for the nation, in coins.
fn closing(sim: &Simulation, nation: i32, period: Period, table: Table) -> i64 {
    let r = refs(sim);
    let node = r.banks.nation_node(r.nodes, nation);
    let actor = EconomicActor::Bank(nation);
    let shown = office_table(sim.context(), actor, Scope::Nation(node), period, table);
    let rows = shown
        .unwrap_or_else(|| panic!("{table:?} is published"))
        .rows;
    (rows[6].1[0] / i128::from(Fx::ONE_RAW)) as i64
}

fn fund_shares_value(sim: &Simulation, nation: i32) -> i64 {
    let world = sim.world();
    let shares = world.get::<ShareTable>();
    let holders: Vec<i32> = world
        .get::<PrivateBanks>()
        .of_nation(nation)
        .into_iter()
        .map(fund_holder)
        .collect();
    (0..shares.count())
        .filter(|&s| holders.contains(&shares.holder[s]))
        .map(|s| {
            i64::from(shares.count[s]) * share_price(world, refs(sim), shares.facility[s] as usize)
        })
        .sum()
}

#[test]
fn nation_series_are_the_sum_of_its_lenders() {
    let (mut sim, _) = busy_world();
    found_player_company(&mut sim);
    let bank = sim.context_mut().world.get_mut::<BankState>();
    common::banks::set_deposit(bank, NATION, 30_000);
    issue(&mut sim, 30_000);
    // The series are observed when a quarter closes: play to the end of one.
    while sim.turn() % 13 != 0 || sim.turn() == 0 {
        sim.step().expect("step");
    }
    let closed = sim.turn() - 1;
    let period = Period::Quarter(closed / 52 + 1, (closed % 52 / 13 + 1) as u8);
    let seen = view(&sim);
    let world = sim.world();
    let nations = world.get::<PrivateBanks>().postal.len() as i32;
    let custody = world.get::<BankState>().national_custody.clone();
    let lenders: Vec<_> = (0..nations)
        .map(|n| lenders_of(world.get::<PrivateBanks>(), n))
        .collect();
    let (player, npc) = (world.get::<LoanTable>(), world.get::<NpcLoanTable>());
    let loans = |lender: LenderId| -> i64 {
        let player = (0..player.count()).map(|l| player.owed(l));
        let all = player.chain((0..npc.count()).map(|l| npc.owed(l)));
        all.filter(|o| o.lender == lender).map(|o| o.balance).sum()
    };
    let expected: Vec<[i64; 5]> = (0..nations)
        .map(|n| {
            let of = |f: &dyn Fn(&BankView) -> i64| -> i64 {
                seen.banks.iter().filter(|b| b.nation == n).map(f).sum()
            };
            [
                of(&|b| b.buckets.iter().map(|t| t.1 + t.2).sum()),
                of(&|b| b.fund_units),
                custody[n as usize],
                lenders[n as usize].iter().map(|&l| loans(l)).sum(),
                of(&|b| b.guaranteed_face),
            ]
        })
        .collect();
    assert!(expected[NATION][0] > 0 && expected[NATION][1] > 0 && expected[NATION][2] > 0);
    let record = world
        .get::<FinanceState>()
        .latest()
        .expect("a record")
        .clone();
    let lag = sim
        .context()
        .services
        .database
        .config
        .statistics_publish_lag_weeks;
    for _ in 0..lag {
        sim.step().expect("step");
    }
    let tables = [
        Table::TermDeposits,
        Table::FundUnits,
        Table::CustodyDeposits,
        Table::LoansByLender,
        Table::Guarantees,
    ];
    for nation in 0..nations {
        for (table, want) in tables.into_iter().zip(expected[nation as usize]) {
            let shown = closing(&sim, nation, period, table);
            assert_eq!(shown, want, "{table:?} of nation {nation}");
        }
        let n = nation as usize;
        assert_eq!(record.nation_term_deposits[n], expected[n][0]);
        let fund_value: i64 = seen
            .banks
            .iter()
            .filter(|b| b.nation == nation)
            .map(|b| b.fund_value)
            .sum();
        // Funds now take paid issues (P3b); share prices may move after the record.
        let in_shares = fund_shares_value(&sim, nation);
        assert!((record.nation_fund_value[n] - fund_value).abs() <= in_shares);
        // The record is taken inside the turn, before the week's last transfers reach the banks.
        assert_eq!(record.nation_bank_capital[n] > 0, lenders[n].len() > 1);
    }
}

#[test]
fn last_dividend_is_what_was_paid_whatever_the_shares_now() {
    let (mut sim, trade) = busy_world();
    let paid = bank_view(&sim, trade).last_dividend;
    assert!(paid > 0, "the bank paid a dividend");
    desk(&mut sim, |d| d.bonus_issue_shares(trade, 2));
    assert_eq!(bank_view(&sim, trade).last_dividend, paid);
}

#[test]
fn view_is_the_same_after_save_and_load() {
    let (sim, trade) = busy_world();
    let before = view(&sim);
    let mine = before.banks.iter().find(|b| b.bank == trade).unwrap();
    assert_eq!(mine.share_event, 2, "the bonus issue");
    assert!(mine.last_dividend > 0, "the bank paid a dividend");
    assert!(mine.player.last_dividend > 0, "the player was paid");
    assert!(mine.player.last_dividend < mine.last_dividend);
    assert!(mine.player.deposit > 0 && !mine.player.term_deposits.is_empty());
    assert!(mine.player.units > 0 && mine.player.shares > 0);
    assert!(mine.capital > 0 && mine.demand_deposits > 0 && mine.fund_units > 0);
    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("load");
    assert_eq!(view(&loaded), before);
}

#[test]
fn here_lists_the_counters_of_the_players_node() {
    let mut sim = world();
    player_at_branch(&mut sim, NATION);
    let city = view(&sim).here;
    let [postal, trade] = banks(&sim);
    assert_eq!(city.nation, NATION as i32);
    assert_eq!((city.postal, city.trade), (postal, trade));
    assert!(city.national_branch && city.postal_branch && city.trade_branch && city.post_office);
    assert_eq!(city.main_bank, postal);
    assert!(!city.order_destinations.is_empty());
    assert!(!city.order_destinations.contains(&city.node));

    let r = refs(&sim);
    let purses = sim.world().get::<PurseState>();
    let people = &sim.world().get::<HouseholdState>().population;
    let nation_of = |n: i32| purses.node_float[n as usize];
    let count = r.nodes.count() as i32;
    let village = (0..count)
        .find(|&n| {
            nation_of(n) == NATION as i32
                && people[n as usize] > 0
                && r.banks.branch_nation(r.nodes, n) < 0
        })
        .expect("a village of the nation");
    stand_at(&mut sim, village);
    let here = view(&sim).here;
    assert_eq!(here.nation, NATION as i32);
    assert!(here.post_office);
    assert!(!here.national_branch && !here.postal_branch && !here.trade_branch);
    assert!(here.order_destinations.contains(&city.node));
}

#[test]
fn a_node_of_no_nation_has_no_counter() {
    let mut sim = world();
    let purses = sim.world().get::<PurseState>();
    let nowhere = (0..refs(&sim).nodes.count() as i32)
        .find(|&n| purses.node_float[n as usize] as usize >= purses.nation_count)
        .expect("a node of no nation");
    stand_at(&mut sim, nowhere);
    let here = view(&sim).here;
    assert_eq!(here.node, nowhere);
    assert_eq!(
        (here.nation, here.postal, here.trade, here.main_bank),
        (-1, -1, -1, -1)
    );
    assert!(!here.national_branch && !here.postal_branch && !here.trade_branch);
    assert!(!here.post_office && !here.national_open);
    assert_eq!(here.pay_bank, None);
    assert!(here.order_destinations.is_empty());
    assert_eq!(
        (here.custody, here.policy_room, here.order_fee_permille),
        (0, 0, 0)
    );
}

#[test]
fn national_custody_opens_with_a_company() {
    let mut sim = world();
    player_at_branch(&mut sim, NATION);
    assert!(!view(&sim).here.national_open);
    found_player_company(&mut sim);
    assert!(view(&sim).here.national_open);
}

#[test]
fn pay_bank_names_the_deposit_that_pays_here() {
    let mut sim = world();
    player_at_branch(&mut sim, NATION);
    assert_eq!(view(&sim).here.pay_bank, None);
    let [_, trade] = banks(&sim);
    give_coins(&mut sim, 10_000);
    let holder = purse(&sim);
    with(&mut sim, |w, _| deposit(w, holder, trade, 5_000));
    assert_eq!(view(&sim).here.pay_bank, Some(LenderId::bank(trade).0));
}

#[test]
fn loan_room_is_the_lendable_room_over_the_loan_term() {
    let mut sim = world();
    player_at_branch(&mut sim, NATION);
    let [postal, trade] = banks(&sim);
    // A deposit worth far more than a bank can lend: collateral is not what limits the loan. The
    // room counts time deposits that outlast the loan (choice 5), so it is not capped by `lendable`.
    let capital = sim.world().get::<GroupTable>().cash[trade as usize];
    give_coins(&mut sim, 50 * capital);
    let holder = purse(&sim);
    with(&mut sim, |w, _| deposit(w, holder, postal, 40 * capital));
    let last = sim.turn() + sim.context().services.database.config.loan_term_weeks;
    for b in view(&sim).banks {
        let lender = LenderId(b.lender);
        let room = lendable(sim.world(), refs(&sim), lender, Some(last));
        if b.nation == NATION as i32 {
            assert!(room > 0, "bank {} lends", b.bank);
            assert_eq!(b.loan_room, room, "bank {}", b.bank);
        } else {
            assert_eq!(b.loan_room, 0, "no branch of bank {} here", b.bank);
        }
        assert_eq!(b.lendable, lendable(sim.world(), refs(&sim), lender, None));
        assert_eq!(b.lending, 0);
    }
    // With little collateral the collateral is the limit.
    let mut sim = world();
    player_at_branch(&mut sim, NATION);
    give_coins(&mut sim, 1_000);
    let limit = fes_sim::agents::balance_sheet::credit_limit(
        sim.world(),
        refs(&sim),
        continent(&sim) as i32,
    );
    let seen = bank_view(&sim, trade);
    assert_eq!(seen.loan_room, limit.min(seen.loan_room));
    assert!(seen.loan_room <= limit && limit < seen.lendable);
}

#[test]
fn no_loan_room_while_travelling_with_the_command_reason() {
    let mut sim = world();
    player_at_branch(&mut sim, NATION);
    let [postal, trade] = banks(&sim);
    give_coins(&mut sim, 10_000);
    let holder = purse(&sim);
    with(&mut sim, |w, _| deposit(w, holder, postal, 5_000));
    assert!(bank_view(&sim, trade).loan_room > 0);
    assert_eq!(bank_view(&sim, trade).loan_refused, "");
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.travel_destination = player.node;
    let seen = bank_view(&sim, trade);
    let take = TakeLoan {
        lender: seen.lender,
        amount: 1,
    };
    let CommandResult::Error(reason) = take.validate(sim.context()) else {
        panic!("the command refuses while travelling");
    };
    assert_eq!((seen.loan_room, seen.loan_refused), (0, reason));
}

#[test]
fn share_cap_is_half_at_the_postal_bank() {
    let sim = world();
    let [postal, trade] = banks(&sim);
    let (p, t) = (bank_view(&sim, postal), bank_view(&sim, trade));
    assert_eq!(p.share_cap, p.shares_outstanding / 2);
    assert_eq!(t.share_cap, t.shares_outstanding);
    assert!(p.shares_outstanding > 0);
}
