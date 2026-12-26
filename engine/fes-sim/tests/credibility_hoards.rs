//! Plan 4c Task 4: hoards of the households and of the player (spec H1 to H6).
use crate::common;

use common::bank_kit::*;
use common::banks::{found_player_company, player_at_branch};
use common::credibility::assert_hoard_identity;
use common::pressed::{build_pressed, press_nation};
use common::{assert_conserved, assert_saved_and_loaded, build_sample, sample_config};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::private_banks::invest::liquidity_floor;
use fes_sim::agents::private_banks::system::PrivateBankSystem;
use fes_sim::agents::{BillRoom, FinanceState, MoneyTotals};
use fes_sim::commands::hoard::{BuyHoard, SellHoard};
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::hoards::{
    hoard_in, hoard_out, household_hoarding, idle_money, HouseholdHoards, PlayerHoards,
};
use fes_sim::economy::standard_coin::refresh_standard;
use fes_sim::economy::{HouseholdCash, HouseholdState};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::views::{buy_hoard_quote, credibility, sell_hoard_quote, HoardCounter};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, CommandResult, Simulation, SimulationBuilder};

const YEAR: i32 = 52;
const N: i32 = NATION as i32;
const FULL: (i32, i32) = (N, 1000);
const BAD: (i32, i32) = (N, 900);

fn cred_mut(sim: &mut Simulation) -> &mut Credibility {
    sim.context_mut().world.get_mut::<Credibility>()
}

fn set_quality(sim: &mut Simulation, quality: i64) {
    let c = continent(sim);
    cred_mut(sim).quality[c] = quality;
}

/// A home of the nation whose households have `idle` coins over their keep level of 260; no other
/// household wants less than it holds.
fn home_with(sim: &mut Simulation, idle: i64) -> i32 {
    let r = refs(sim);
    let home = r.banks.nation_node(r.nodes, N);
    let home = r.nodes.core[home as usize];
    let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
    cash.desired = cash.cash.clone();
    cash.desired[home as usize] = 10;
    let had = cash.cash[home as usize];
    cash.cash[home as usize] = 260 + idle;
    issue(sim, 260 + idle - had);
    assert_conserved(sim, "the scene");
    home
}

/// Leaves `good` coins of the nation's row at 1000 and books the others at 900.
fn split_rows(sim: &mut Simulation, good: i64) {
    let c = continent(sim) as i32;
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    let rows: Vec<_> = coinage.rows(c).collect();
    assert_eq!(rows.len(), 1);
    let (issuer, fineness, coins) = rows[0];
    assert_eq!((issuer, fineness), FULL);
    coinage.book(c, issuer, fineness, good - coins);
    coinage.book(c, issuer, 900, coins - good);
}

fn hoard_week(sim: &mut Simulation) {
    with(sim, household_hoarding);
    assert_conserved(sim, "hoarding");
    assert_hoard_identity(sim, "hoarding");
}

fn hoarded(sim: &Simulation, node: i32) -> i64 {
    cash(sim, Account::HouseholdHoard(node))
}

fn kept(sim: &Simulation, node: i32, row: (i32, i32)) -> i64 {
    let hoards = sim.world().get::<HouseholdHoards>();
    hoards.hoards.held(node, row)
}

fn player_keeps(sim: &Simulation, row: (i32, i32)) -> i64 {
    let hoards = sim.world().get::<PlayerHoards>();
    hoards.hoards.held(continent(sim) as i32, row)
}

fn ledger_hoarded(sim: &Simulation, row: (i32, i32)) -> i64 {
    let c = sim.world().get::<Coinage>();
    let at = (0..c.ledger_coins.len()).find(|&i| {
        c.ledger_continent[i] == continent(sim) as i32
            && (c.ledger_issuer[i], c.ledger_fineness[i]) == row
    });
    at.map_or(0, |i| c.ledger_hoarded[i])
}

#[test]
fn households_hoard_when_quality_is_low() {
    let mut sim = build_sample(&[]);
    let home = home_with(&mut sim, 1000);
    set_quality(&mut sim, 900);
    assert_eq!(with(&mut sim, |w, c| idle_money(w, c, home)), 1000);
    let income = |sim: &Simulation| {
        let cash = sim.world().get::<HouseholdCash>();
        cash.year_income(home as usize)
    };
    let earned = income(&sim);
    hoard_week(&mut sim);
    assert_eq!(hoarded(&sim, home), 50);
    assert_eq!(cash(&sim, Account::Households(home)), 1210);
    assert_eq!(ledger_hoarded(&sim, FULL), 50);
    assert_eq!(income(&sim), earned, "a hoard is no loss of income");
}

#[test]
fn no_hoarding_at_full_quality() {
    let mut sim = build_sample(&[]);
    let home = home_with(&mut sim, 1000);
    hoard_week(&mut sim);
    assert_eq!(hoarded(&sim, home), 0);
}

#[test]
fn hoarding_runs_before_deposits_and_funds() {
    let mut sim = build_sample(&["bank.min_capital_permille,0"]);
    let home = home_with(&mut sim, 10_000_000);
    set_quality(&mut sim, 900);
    let start = sim.world().journal.records().len();
    run_alone(&mut PrivateBankSystem, sim.context_mut()).expect("the banks' week");
    let paid: Vec<_> = sim.world().journal.records()[start..]
        .iter()
        .filter(|r| r.payer == Account::Households(home))
        .map(|r| (r.payee, r.amount))
        .collect();
    // A deposit takes its part of what the hoard left, the fund of what the deposit and the week's
    // postage left.
    let part = sim.context().services.database.config.bond_buy_share;
    let term = part.mul_int(9_500_000);
    assert_eq!(paid[0], (Account::HouseholdHoard(home), 500_000));
    assert!(
        matches!(paid[1], (Account::BankTerm(_), t) if t == term),
        "{paid:?}"
    );
    let post = Account::Group(banks(&sim)[0]);
    let postage: i64 = paid.iter().filter(|p| p.0 == post).map(|p| p.1).sum();
    let people = sim.world().get::<HouseholdState>().population[home as usize];
    let per_1000 = i64::from(
        sim.context()
            .services
            .database
            .config
            .post_postage_per_1000_people,
    );
    assert!((postage - people * per_1000 / 1000).abs() <= 1, "{postage}");
    let to_fund = |p: &&(Account, i64)| matches!(p.0, Account::BankFund(_));
    assert_eq!(
        paid.iter().find(to_fund).map(|p| p.1),
        Some(part.mul_int(9_500_000 - term - postage))
    );
    assert_hoard_identity(&sim, "the week");
}

#[test]
fn hoarding_lowers_new_lending_money() {
    let deposited = |quality: i64| {
        let mut sim = build_sample(&["emergency.chance_permille,0"]);
        cred_mut(&mut sim).quality.fill(quality);
        let mut total = 0;
        while sim.turn() < YEAR {
            let now = sim.turn();
            sim.step().expect("step");
            let records = sim.world().journal.records().iter();
            total += records
                .filter(|r| r.turn == now)
                .filter(|r| {
                    let to_term = matches!(r.payee, Account::BankTerm(_));
                    to_term && matches!(r.payer, Account::Households(_))
                })
                .map(|r| r.amount)
                .sum::<i64>();
        }
        total
    };
    let (low, full) = (deposited(800), deposited(1000));
    assert!(low < full, "{low} against {full}");
}

#[test]
fn best_rows_are_hoarded_first() {
    let mut sim = build_sample(&[]);
    let home = home_with(&mut sim, 1000);
    split_rows(&mut sim, 30);
    set_quality(&mut sim, 900);
    hoard_week(&mut sim);
    assert_eq!((kept(&sim, home, FULL), kept(&sim, home, BAD)), (30, 20));
}

#[test]
fn hoard_never_exceeds_a_rows_circulating_coins() {
    let mut sim = build_sample(&[]);
    let home = home_with(&mut sim, 1000);
    split_rows(&mut sim, 30);
    let c = continent(&sim) as i32;
    let (purse, hoard) = (Account::Households(home), Account::HouseholdHoard(home));
    let put =
        |sim: &mut Simulation, coins| with(sim, |w, _| hoard_in(w, purse, hoard, c, FULL, coins));
    assert_eq!(put(&mut sim, 20), 20);
    assert_eq!(put(&mut sim, 20), 10);
    assert_eq!(put(&mut sim, 20), 0);
    let taken = with(&mut sim, |w, _| hoard_out(w, hoard, purse, c, FULL, 50));
    assert_eq!(taken, 30);
    assert_eq!(hoarded(&sim, home), 0);
    assert_hoard_identity(&sim, "in and out");
}

#[test]
fn short_households_take_coins_back() {
    let mut sim = build_sample(&[]);
    let home = home_with(&mut sim, 1000);
    split_rows(&mut sim, 30);
    set_quality(&mut sim, 900);
    hoard_week(&mut sim);
    let money = sim.context_mut().world.get_mut::<HouseholdCash>();
    let left = money.cash[home as usize];
    money.cash[home as usize] = 230;
    issue(&mut sim, 230 - left);
    let before = kept(&sim, home, BAD);
    assert_eq!(before, 20);
    hoard_week(&mut sim);
    assert_eq!(cash(&sim, Account::Households(home)), 260);
    assert_eq!((kept(&sim, home, FULL), kept(&sim, home, BAD)), (20, 0));
}

#[test]
fn hoards_empty_within_two_years_of_recovery() {
    let mut sim = build_sample(&[]);
    let home = home_with(&mut sim, 20_800);
    set_quality(&mut sim, 900);
    hoard_week(&mut sim);
    assert_eq!(hoarded(&sim, home), 1040);
    set_quality(&mut sim, 1000);
    for week in 1..=2 * i64::from(YEAR) {
        with(&mut sim, household_hoarding);
        assert_eq!(hoarded(&sim, home), 1040 - 10 * week, "week {week}");
    }
    let hoards = sim.world().get::<HouseholdHoards>();
    assert!(hoards.release_weeks.iter().all(|&weeks| weeks == 0));
    assert_hoard_identity(&sim, "empty");
}

#[test]
fn a_new_fall_of_quality_starts_the_release_over() {
    let mut sim = build_sample(&[]);
    let home = home_with(&mut sim, 20_800);
    set_quality(&mut sim, 900);
    hoard_week(&mut sim);
    set_quality(&mut sim, 1000);
    for _ in 0..52 {
        with(&mut sim, household_hoarding);
    }
    assert_eq!(hoarded(&sim, home), 520);
    // Nothing idle is left to hoard in the bad year.
    let money = sim.context_mut().world.get_mut::<HouseholdCash>();
    let left = money.cash[home as usize];
    money.cash[home as usize] = 260;
    issue(&mut sim, 260 - left);
    set_quality(&mut sim, 900);
    hoard_week(&mut sim);
    assert_eq!(hoarded(&sim, home), 520);
    set_quality(&mut sim, 1000);
    hoard_week(&mut sim);
    assert_eq!(hoarded(&sim, home), 515);
}

fn published_money(sim: &Simulation) -> i64 {
    let services = &sim.context().services;
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let nations = banks.nation_count(nodes) as usize;
    let mut totals = MoneyTotals::new(nations, nodes.continent_count() as usize);
    totals.recompute(sim.world(), nodes, banks);
    totals.continent_total[continent(sim)]
}

#[test]
fn hoards_are_conserved_but_not_published() {
    let mut sim = build_sample(&[]);
    home_with(&mut sim, 1000);
    set_quality(&mut sim, 900);
    let before = published_money(&sim);
    hoard_week(&mut sim);
    assert_eq!(published_money(&sim), before - 50);
    assert_saved_and_loaded(&sim);
}

#[test]
fn hoard_identity_holds_every_turn() {
    let mut sim = build_pressed(&[]);
    let mut most = 0;
    for year in 0..3 {
        if year < 2 {
            press_nation(&mut sim, NATION);
        }
        for _ in 0..YEAR {
            sim.step().expect("step");
            let what = format!("turn {}", sim.turn());
            assert_conserved(&sim, &what);
            assert_hoard_identity(&sim, &what);
            let hoards = &sim.world().get::<HouseholdHoards>().hoards;
            most = most.max(hoards.balance.iter().sum::<i64>());
        }
    }
    assert!(most > 0, "a pressed nation's households hoard");
    let published = &sim.world().get::<FinanceState>().published_continent_total;
    assert!(published.iter().all(|&coins| coins > 0));
    assert_saved_and_loaded(&sim);
}

/// The player at a branch of the nation with 10,000 coins, and its trade bank with 20,000 of free
/// capital; the standard coin at a premium of 1.111.
fn counter() -> (Simulation, i32) {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    let [_, trade] = banks(&sim);
    let floor = with(&mut sim, |w, c| liquidity_floor(w, c, trade));
    set_capital(&mut sim, trade, floor + 20_000);
    give_coins(&mut sim, 10_000);
    set_quality(&mut sim, 900);
    (sim, trade)
}

fn run(sim: &mut Simulation, command: &dyn Command) -> bool {
    let ok = command.validate(sim.context()) == CommandResult::Ok;
    if ok {
        command.apply(sim.context_mut());
    }
    assert_conserved(sim, "the counter");
    assert_hoard_identity(sim, "the counter");
    ok
}

fn buy(sim: &mut Simulation, bank: i32, coins: i64) -> bool {
    run(sim, &BuyHoard { bank, coins })
}

fn sell(sim: &mut Simulation, bank: i32, (issuer, fineness): (i32, i32), coins: i64) -> bool {
    let command = SellHoard {
        bank,
        issuer,
        fineness,
        coins,
    };
    run(sim, &command)
}

fn purse(sim: &Simulation) -> i64 {
    cash(sim, Account::Player(continent(sim) as i32))
}

#[test]
fn player_buys_standard_coin_at_the_premium() {
    let (mut sim, trade) = counter();
    let capital = cash(&sim, Account::Group(trade));
    let start = sim.world().journal.records().len();
    assert!(buy(&mut sim, trade, 900));
    let (player, bank) = (
        Account::Player(continent(&sim) as i32),
        Account::Group(trade),
    );
    let hoard = Account::PlayerHoard(continent(&sim) as i32);
    assert_eq!(
        common::credibility::records_since(&sim, start),
        [
            (player, bank, 1_000, TransferKind::Transfer),
            (player, bank, 10, TransferKind::Fee),
            (bank, hoard, 900, TransferKind::Transfer),
        ]
    );
    assert_eq!(purse(&sim), 10_000 - 1_010);
    assert_eq!(cash(&sim, bank), capital + 110);
    assert_eq!((cash(&sim, hoard), player_keeps(&sim, FULL)), (900, 900));
    assert_eq!(ledger_hoarded(&sim, FULL), 900);
    assert_saved_and_loaded(&sim);
}

#[test]
fn player_without_a_company_may_hoard() {
    let (mut sim, trade) = counter();
    assert!(!fes_sim::commands::support::player_has_company(sim.world()));
    assert!(buy(&mut sim, trade, 100));
    found_player_company(&mut sim);
    assert!(buy(&mut sim, trade, 100));
    assert_eq!(player_keeps(&sim, FULL), 200);
}

/// A year's end of the nation: a deficit, a debt ratio of 800 and its fineness.
fn near_debasement(sim: &mut Simulation, fineness: i32) {
    let c = cred_mut(sim);
    c.year_end_excess[NATION] = -1;
    c.year_end_debt_ratio[NATION] = 800;
    c.fineness[NATION] = fineness;
    with(sim, |w, c| refresh_standard(w, c, 1));
}

fn markup(sim: &Simulation) -> u8 {
    sim.world().get::<Credibility>().risk_markup[continent(sim)]
}

#[test]
fn near_debasement_adds_the_risk_markup() {
    let (mut sim, trade) = counter();
    near_debasement(&mut sim, 1000);
    assert_eq!(markup(&sim), 1);
    // Quality is 1.0 again: premium 1.0, times 1.1 to buy.
    let before = purse(&sim);
    assert!(buy(&mut sim, trade, 1000));
    assert_eq!(purse(&sim), before - 1_100 - 11);
    let before = purse(&sim);
    assert!(sell(&mut sim, trade, FULL, 1000));
    assert_eq!(purse(&sim), before + 1_000 - 10);
}

#[test]
fn the_markup_needs_a_deficit_year_and_the_debt() {
    let (mut sim, _) = counter();
    near_debasement(&mut sim, 1000);
    cred_mut(&mut sim).year_end_excess[NATION] = 0;
    with(&mut sim, |w, c| refresh_standard(w, c, 2));
    assert_eq!(markup(&sim), 0);
    near_debasement(&mut sim, 1000);
    assert_eq!(markup(&sim), 1);
    cred_mut(&mut sim).year_end_debt_ratio[NATION] = 799;
    with(&mut sim, |w, c| refresh_standard(w, c, 3));
    assert_eq!(markup(&sim), 0);
}

#[test]
fn no_markup_when_nobody_can_debase() {
    let (mut sim, _) = counter();
    near_debasement(&mut sim, 400);
    assert_eq!(markup(&sim), 0);
}

#[test]
fn buy_and_sell_in_one_year_loses_two_fees() {
    let (mut sim, trade) = counter();
    assert!(buy(&mut sim, trade, 900));
    assert!(sell(&mut sim, trade, FULL, 900));
    // 1000 and 10 paid, 999 less 10 got back.
    assert_eq!(purse(&sim), 10_000 - 1_010 + 989);
    assert_eq!(cash(&sim, Account::PlayerHoard(continent(&sim) as i32)), 0);
    assert_eq!(player_keeps(&sim, FULL), 0);
}

/// Buys and sells back 900 coins in equal orders; returns what was paid and what came back.
fn round_trip_in_orders(of_buy: i64, of_sale: i64) -> (i64, i64) {
    let (mut sim, trade) = counter();
    let start = purse(&sim);
    for _ in 0..900 / of_buy {
        assert!(buy(&mut sim, trade, of_buy));
    }
    let paid = start - purse(&sim);
    for _ in 0..900 / of_sale {
        assert!(sell(&mut sim, trade, FULL, of_sale));
    }
    assert_eq!(player_keeps(&sim, FULL), 0);
    (paid, purse(&sim) + paid - start)
}

#[test]
fn many_small_orders_gain_nothing_at_the_counter() {
    let (whole_paid, whole_got) = round_trip_in_orders(900, 900);
    for (of_buy, of_sale) in [(1, 900), (900, 1), (1, 1), (9, 75), (45, 90), (300, 60)] {
        let what = format!("bought by {of_buy}, sold by {of_sale}");
        let (paid, got) = round_trip_in_orders(of_buy, of_sale);
        assert!(paid >= whole_paid, "{what}: paid {paid}");
        assert!(got <= whole_got, "{what}: got {got}");
        assert!(got < paid, "{what}: paid {paid}, got {got}");
    }
}

#[test]
fn hoard_keeps_value_through_a_debasement() {
    let (mut sim, trade) = counter();
    set_quality(&mut sim, 1000);
    assert!(buy(&mut sim, trade, 1000));
    let paid = 10_000 - purse(&sim);
    assert_eq!(paid, 1_010);
    // Every coin in circulation is debased; the hoard is not.
    split_rows_beside_the_hoard(&mut sim);
    with(&mut sim, |w, c| refresh_standard(w, c, 1));
    let before = purse(&sim);
    assert!(sell(&mut sim, trade, FULL, 1000));
    let got = purse(&sim) - before;
    assert_eq!(got, 1_111 - 12);
    assert!(got > paid);
}

fn split_rows_beside_the_hoard(sim: &mut Simulation) {
    let c = continent(sim) as i32;
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    let rows: Vec<_> = coinage.circulating(c).collect();
    for (issuer, fineness, coins) in rows {
        coinage.book(c, issuer, fineness, -coins);
        coinage.book(c, issuer, 900, coins);
    }
}

#[test]
fn refused_trade_moves_nothing() {
    let (mut sim, trade) = counter();
    assert!(buy(&mut sim, trade, 900));
    set_capital(&mut sim, trade, 0);
    let world = sim.world_hash();
    let [postal, _] = banks(&sim);
    assert!(!sell(&mut sim, trade, FULL, 900), "the bank cannot pay");
    assert!(!buy(&mut sim, trade, 1), "the bank has no capital");
    assert!(!buy(&mut sim, postal, 1), "the post office changes nothing");
    assert!(!buy(&mut sim, trade, 0));
    assert!(!buy(&mut sim, -1, 1));
    assert_eq!(sim.world_hash(), world);
    set_capital(&mut sim, trade, 10_000_000);
    assert!(!sell(&mut sim, trade, FULL, 901), "more than is held");
    assert!(!sell(&mut sim, trade, BAD, 1), "a row that is not held");
    assert!(!sell(&mut sim, trade, FULL, -1));
    assert!(!buy(&mut sim, trade, 100_000), "more than the purse");
    split_rows_beside_the_hoard(&mut sim);
    assert!(!buy(&mut sim, trade, 1), "no coin of the row circulates");
    assert_eq!(player_keeps(&sim, FULL), 900);
}

#[test]
fn bank_sells_at_most_its_weekly_share() {
    let (mut sim, trade) = counter();
    assert!(!buy(&mut sim, trade, 2_001));
    assert!(buy(&mut sim, trade, 1_500));
    // The bank took 1,666 and 16 and gave 1,500: a tenth of 20,182 is 2,018.
    assert!(!buy(&mut sim, trade, 519));
    assert!(buy(&mut sim, trade, 518));
    sim.context_mut().world.get_mut::<PlayerHoards>().sold_turn -= 1;
    assert!(buy(&mut sim, trade, 1_500), "a new week");
}

#[test]
fn hoard_trade_never_touches_the_guarantee_reserve() {
    let (mut sim, trade) = counter();
    let reserve = Account::BankGuarantee(trade);
    sim.context_mut().world.get_mut::<BillRoom>().reserve[NATION] += 50_000;
    issue(&mut sim, 50_000);
    let held = cash(&sim, reserve);
    assert!(buy(&mut sim, trade, 900));
    assert!(sell(&mut sim, trade, FULL, 400));
    assert_eq!(cash(&sim, reserve), held);
    let floor = with(&mut sim, |w, c| liquidity_floor(w, c, trade));
    set_capital(&mut sim, trade, floor);
    assert!(
        !sell(&mut sim, trade, FULL, 100),
        "the reserve is no capital"
    );
    assert!(!buy(&mut sim, trade, 1));
}

#[test]
fn hoard_config_out_of_range_is_refused() {
    for line in [
        "hoard.household_permille,1001",
        "hoard.release_years,0",
        "hoard.fee_permille,-1",
        "hoard.bank_share_permille,1001",
        "hoard.risk_permille,-1",
        "hoard.risk_debt_permille,1001",
    ] {
        let built = SimulationBuilder::from_data(&sample_config(&[line]), 42);
        assert!(built.is_err(), "{line}");
    }
}

#[test]
fn a_save_with_bad_hoards_is_refused() {
    let spoil: [fn(&mut Simulation); 8] = [
        |s| households(s).hoards.pieces[0] += 1,
        |s| households(s).hoards.balance[0] += 1,
        |s| households(s).hoards.holder[0] = -1,
        |s| households(s).hoards.issuer[0] = -1,
        |s| households(s).release_weeks[0] = -1,
        |s| player(s).sold[0] = -1,
        |s| player(s).hoards.fineness[0] = 900,
        |s| {
            let coinage = s.context_mut().world.get_mut::<Coinage>();
            let row = coinage.ledger_hoarded.iter().position(|&h| h > 0);
            coinage.ledger_hoarded[row.expect("a hoard")] -= 1;
        },
    ];
    let load = |sim: &Simulation| {
        let s = &sim.context().services;
        Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
    };
    for (i, spoil) in spoil.into_iter().enumerate() {
        let (mut sim, trade) = counter();
        home_with(&mut sim, 1000);
        hoard_week(&mut sim);
        assert!(buy(&mut sim, trade, 100));
        assert!(load(&sim).is_ok(), "the unspoiled save loads");
        spoil(&mut sim);
        assert!(load(&sim).is_err(), "spoil {i}");
    }
}

/// Where a village keeps its money at the core, a hoard that stands at the village itself is
/// refused: no step would ever read it.
#[test]
fn a_hoard_away_from_the_households_account_is_refused() {
    let mut sim = build_sample(&["core.absorb,1"]);
    let nodes = refs(&sim).nodes.clone();
    let core = home_with(&mut sim, 1000);
    let village = (0..nodes.count() as i32).find(|&n| n != core && nodes.core[n as usize] == core);
    let village = village.expect("a village of the core");
    let c = continent(&sim) as i32;
    let (from, to) = (Account::Households(core), Account::HouseholdHoard(village));
    let world = &mut sim.context_mut().world;
    assert_eq!(hoard_in(world, from, to, c, FULL, 10), 10);
    assert_eq!(kept(&sim, core, FULL), 10, "booked at the core");
    let load = |sim: &Simulation| {
        let s = &sim.context().services;
        Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
    };
    assert!(load(&sim).is_ok());
    let hoards = &mut households(&mut sim).hoards;
    hoards.holder[0] = village;
    hoards.balance.swap(core as usize, village as usize);
    let refused = load(&sim).err().expect("refused").to_string();
    assert!(refused.contains("not at a household account"), "{refused}");
}

fn households(sim: &mut Simulation) -> &mut HouseholdHoards {
    sim.context_mut().world.get_mut::<HouseholdHoards>()
}

fn player(sim: &mut Simulation) -> &mut PlayerHoards {
    sim.context_mut().world.get_mut::<PlayerHoards>()
}

fn shown(sim: &Simulation) -> Option<HoardCounter> {
    credibility(sim.context()).hoard_counter
}

#[test]
fn a_quote_is_what_the_order_pays() {
    let (mut sim, trade) = counter();
    near_debasement(&mut sim, 1000);
    set_quality(&mut sim, 900);
    for coins in [1, 7, 333] {
        let quote = buy_hoard_quote(sim.context(), trade, coins).unwrap();
        let before = purse(&sim);
        assert!(buy(&mut sim, trade, coins));
        assert_eq!(purse(&sim), before - quote.price - quote.fee);
        assert!(quote.price > coins && quote.fee > 0);
    }
    for coins in [1, 7, 333] {
        let quote = sell_hoard_quote(sim.context(), trade, FULL.0, FULL.1, coins).unwrap();
        let before = purse(&sim);
        assert!(sell(&mut sim, trade, FULL, coins));
        assert_eq!(purse(&sim), before + quote.price - quote.fee);
    }
    // An order that is refused has its reason for a quote.
    let refused = |quote: Result<_, fes_sim::RejectReason>| quote.unwrap_err().text;
    let more = sell_hoard_quote(sim.context(), trade, FULL.0, FULL.1, 1);
    assert_eq!(
        refused(more),
        "The hoard does not hold that many of the coin."
    );
    let dear = buy_hoard_quote(sim.context(), trade, i64::MAX);
    assert_eq!(
        refused(dear),
        "Not that many of the coin are in circulation."
    );
}

#[test]
fn a_row_shows_the_fee_of_selling_all_of_it() {
    let (mut sim, trade) = counter();
    assert!(credibility(sim.context()).player_hoards.is_empty());
    assert!(buy(&mut sim, trade, 777));
    let row = credibility(sim.context()).player_hoards[0].clone();
    let before = purse(&sim);
    assert!(sell(&mut sim, trade, FULL, row.coins));
    assert_eq!(purse(&sim), before + row.value - row.sale_fee);
}

#[test]
fn the_counter_shows_what_the_bank_still_sells_this_week() {
    let (mut sim, trade) = counter();
    let open = shown(&sim).unwrap();
    assert_eq!((open.bank, open.nation), (trade, N));
    assert_eq!((open.sold, open.left), (0, open.sale_limit));
    assert!(open.left > 1);
    assert!(buy(&mut sim, trade, 400));
    let later = shown(&sim).unwrap();
    assert_eq!(later.sold, 400);
    assert_eq!(later.left, later.sale_limit - 400);
    let refused = buy_hoard_quote(sim.context(), trade, later.left + 1);
    assert_eq!(
        refused.unwrap_err().text,
        "The bank sells no more of it this week."
    );
    assert!(buy(&mut sim, trade, later.left));
    // What was sold in another week is no part of this one.
    sim.step().expect("step");
    assert_eq!(shown(&sim).unwrap().sold, 0);
}

#[test]
fn there_is_no_counter_away_from_a_trade_bank() {
    let (mut sim, trade) = counter();
    let services = &sim.context().services;
    let (nodes, seats) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let bare = |&n: &i32| seats.branch_nation(nodes, n) < 0;
    let away = (0..nodes.count() as i32).find(bare).unwrap();
    let place = |sim: &mut Simulation, node, to| {
        let player = sim.context_mut().world.get_mut::<PlayerState>();
        (player.node, player.travel_destination) = (node, to);
    };
    let home = sim.world().get::<PlayerState>().node;
    for (node, to) in [(away, -1), (home, away)] {
        place(&mut sim, node, to);
        assert_eq!(shown(&sim), None);
        assert!(buy_hoard_quote(sim.context(), trade, 1).is_err());
    }
    place(&mut sim, home, -1);
    assert!(shown(&sim).is_some());
}
