//! What the bank screens and the statistics office read of the private banks (Plan 4a Task 11,
//! spec 7 and E3).
use crate::common;
use crate::walk::{traveller, Traveller};

use common::bank_kit::*;
use common::banks::{found_player_company, player_at_branch};
use common::land::{node, EAST};
use common::{build_sample, sample_config};
use fes_core::Fx;
use fes_sim::agents::asset_prices::Refs;
use fes_sim::agents::asset_prices::{households_holder, PLAYER_HOLDER};
use fes_sim::agents::finance_system;
use fes_sim::agents::private_banks::deposits::deposit;
use fes_sim::agents::private_banks::fund::{fund_value, subscribe, FundTable};
use fes_sim::agents::private_banks::lender::{lendable, lenders_of, LenderId};
use fes_sim::agents::private_banks::shares::BankShareTable;
use fes_sim::agents::private_banks::term::{open_deposit, TermBuckets};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{
    BankState, BillRoom, CustodyTable, FinanceState, GroupTable, LoanTable, NpcLoanTable,
    PlayerState, PurseState,
};
use fes_sim::commands::bank::TakeLoan;
use fes_sim::commands::journey::PlannedJourney;
use fes_sim::commands::{Command, CommandResult};
use fes_sim::context::SimContext;
use fes_sim::economy::HouseholdState;
use fes_sim::error::SimError;
use fes_sim::module::{Module, SimBuilder};
use fes_sim::pipeline::{SimPhase, System};
use fes_sim::stats::aggregate::Scope;
use fes_sim::stats::office::{office_table, Period, Table};
use fes_sim::stats::visibility::EconomicActor;
use fes_sim::stats::Account;
use fes_sim::views::{self, BankHere, BankView, PrivateBanksView};
use fes_sim::world::{Criterion, NodeBanks, NodeTable};
use fes_sim::{Simulation, SimulationBuilder};
use std::sync::{Arc, Mutex};

const LINES: [&str; 2] = ["bank.resolution_weeks,1000", "bank.term_weeks,\"1,52,104\""];

fn world() -> Simulation {
    build_sample(&LINES)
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
    busy(world())
}

fn busy(mut sim: Simulation) -> (Simulation, i32) {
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

/// Each nation's fund values summed over its lenders, taken in the turn's finance phase right
/// after the statistics record, keyed by turn.
type FundValues = Arc<Mutex<Vec<(i32, Vec<i64>)>>>;

struct FundValueProbe(FundValues);

impl System for FundValueProbe {
    fn id(&self) -> &'static str {
        "test.fund_value_probe"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }
    fn order(&self) -> i32 {
        finance_system::ORDER
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let services = &ctx.services;
        let r = Refs {
            db: &services.database,
            nodes: services.get::<NodeTable>(),
            banks: services.get::<NodeBanks>(),
        };
        let (banks, funds) = (
            ctx.world.get::<PrivateBanks>(),
            ctx.world.get::<FundTable>(),
        );
        let values = (0..banks.postal.len() as i32)
            .map(|n| {
                let of_nation = banks.of_nation(n).into_iter();
                let rows = of_nation.filter_map(|b| funds.of_bank(b));
                rows.map(|f| fund_value(&ctx.world, r, f)).sum()
            })
            .collect();
        self.0.lock().unwrap().push((ctx.turn(), values));
        Ok(())
    }
}

impl Module for FundValueProbe {
    fn id(&self) -> &'static str {
        "test.fund_value_probe"
    }
    fn requires(&self) -> &[&'static str] {
        &["world", "economy", "agents"]
    }
    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        b.add_system(Box::new(FundValueProbe(Arc::clone(&self.0))))
    }
}

fn probed_world(values: &FundValues) -> Simulation {
    SimulationBuilder::from_data(&sample_config(&LINES), 42)
        .expect("builder")
        .add_module(Box::new(FundValueProbe(Arc::clone(values))))
        .expect("probe")
        .build()
        .expect("build")
}

#[test]
fn nation_series_are_the_sum_of_its_lenders() {
    let probed = FundValues::default();
    let (mut sim, _) = busy(probed_world(&probed));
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
        // The lenders' fund values, shares and ventures included, as the record phase saw them.
        let recorded = probed.lock().unwrap();
        let at_record = recorded.iter().rev().find(|(t, _)| *t == record.turn);
        let (_, values) = at_record.expect("probed in the record's turn");
        assert_eq!(
            record.nation_fund_value[n], values[n],
            "fund value of nation {nation}"
        );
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
fn capital_changes_after_week_51_preserve_the_coin_ledger_on_load() {
    use common::coinage::assert_ledger_matches_supply;
    use fes_sim::economy::coinage::Coinage;

    let mut sim = world();
    while sim.turn() <= 51 {
        sim.step().expect("step");
    }
    let [_, trade] = banks(&sim);
    let capital = cash(&sim, Account::Group(trade));
    let c = continent(&sim) as i32;
    let issued = sim.world().get::<Coinage>().issued(c);
    set_capital(&mut sim, trade, capital + 17);
    assert_ledger_matches_supply(&sim, "capital increase");
    set_capital(&mut sim, trade, capital + 9);
    assert_ledger_matches_supply(&sim, "capital decrease");

    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("load");
    assert_ledger_matches_supply(&loaded, "after load");
    assert_eq!(loaded.world().get::<Coinage>().issued(c), issued + 9);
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

/// The player gone from the town of `traveller`: in transit on a planned trip, and on a bare tile
/// after a walk.
fn gone() -> [Traveller; 2] {
    let (mut trip, mut walk) = (traveller(&[]), traveller(&[]));
    let order = PlannedJourney {
        destination: node(&trip.sim, EAST),
        way: Criterion::Time,
        order: Criterion::ALL,
        guards: false,
        insurance: false,
    };
    assert_eq!(order.validate(trip.sim.context()), CommandResult::Ok);
    order.apply(trip.sim.context_mut());
    let next = walk.row(1, [2]);
    walk.go(&next);
    [trip, walk]
}

#[test]
fn the_town_behind_the_player_offers_no_counter() {
    let set_up = |sim: &mut Simulation| {
        let custody = &mut sim.context_mut().world.get_mut::<BankState>();
        custody.player_deposit.fill(5_000);
    };
    let mut town = traveller(&[]).sim;
    set_up(&mut town);
    let there = view(&town);
    let here = &there.here;
    assert!(here.national_branch && here.postal_branch && here.trade_branch && here.post_office);
    assert!(!here.on_the_road && here.pay_bank.is_some() && !here.order_destinations.is_empty());
    for mut away in gone() {
        set_up(&mut away.sim);
        let seen = view(&away.sim);
        let nothing = BankHere {
            node: here.node,
            on_the_road: true,
            nation: -1,
            postal: -1,
            trade: -1,
            main_bank: -1,
            ..BankHere::default()
        };
        assert_eq!(seen.here, nothing);
        // What the player has at the banks is not tied to the place.
        assert_eq!(seen.banks.len(), there.banks.len());
        for (seen, there) in seen.banks.iter().zip(&there.banks) {
            assert_eq!(seen.player, there.player);
            assert_eq!(seen.loan_room, 0);
        }
        let deposits = views::purse(away.sim.context()).deposits;
        assert_eq!(deposits, views::purse(town.context()).deposits);
    }
}
