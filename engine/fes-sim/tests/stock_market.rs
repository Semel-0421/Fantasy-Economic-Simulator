//! One stock market per continent (DEC-152, the unified stock market plan): its premium, its
//! books, its trade places, the licence and the brake, private asset credit, the dealing account,
//! the funds' short sales and the tax on share income.
use crate::common;

use common::bank_kit::refs;
use common::shared_world::fullscale_arrival;
use common::{assert_conserved, build_sample};
use fes_core::Fx;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_save::{read_save, write_save};
use fes_sim::agents::asset_prices::{share_fundamental, share_price, venture_price};
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::finance::event_kind::CREDIT_CRUNCH;
use fes_sim::agents::private_banks::shares as bank_shares;
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::ventures::venture_fundamental;
use fes_sim::agents::{AssetMarkets, FacilityTable, FinanceState, VentureTable};
use fes_sim::Simulation;

fn markets(sim: &mut Simulation) -> &mut AssetMarkets {
    sim.context_mut().world.get_mut::<AssetMarkets>()
}

/// A listed group facility of the continent, or of any other continent with `other`.
fn facility_on(sim: &Simulation, continent: i32, other: bool) -> usize {
    let r = refs(sim);
    let facilities = sim.world().get::<FacilityTable>();
    (0..facilities.count())
        .find(|&f| {
            let node = facilities.node[f];
            facilities.owner[f] == OWNER_NPC
                && facilities.group[f] >= 0
                && r.banks.nation_of(r.nodes, node) >= 0
                && (r.nodes.continent[node as usize] == continent) != other
        })
        .expect("a group facility")
}

/// A continent of the fullscale world with at least two nations.
fn shared_continent(sim: &Simulation) -> (usize, Vec<usize>) {
    let markets = sim.world().get::<AssetMarkets>();
    (0..markets.continent_count)
        .map(|c| (c, markets.nations_of(c).collect::<Vec<_>>()))
        .find(|(_, nations)| nations.len() >= 2)
        .expect("a continent of several nations")
}

/// Saves the world with one section's version set to `version`; the load must refuse it.
pub(crate) fn assert_section_version_refused(sim: &Simulation, key: &str, version: i32) {
    let source = FileDataSource::new(fes_core::testing::free_data_dir());
    let db = GameDatabase::load(&source).expect("database");
    let map = MapDef::load(&source).expect("map");
    let (header, mut sections) = read_save(&sim.save()).expect("a save");
    let at = sections
        .iter()
        .position(|s| s.key == key)
        .expect("the section");
    sections[at].version = version;
    assert!(
        Simulation::load(db, map, &write_save(&header, &sections)).is_err(),
        "a version-{version} {key} section loaded"
    );
}

#[test]
fn one_premium_prices_facility_venture_and_bank_shares() {
    let mut sim = build_sample(&[]);
    let config = sim.context().services.database.config.clone();
    let continent = sim.world().get::<VentureTable>().continent[0];
    let here = facility_on(&sim, continent, false);
    let there = facility_on(&sim, continent, true);
    let bank = {
        let r = refs(&sim);
        let banks = sim.world().get::<PrivateBanks>();
        (0..r.banks.nation_count(r.nodes))
            .find(|&n| sim.world().get::<AssetMarkets>().nation_continent[n as usize] == continent)
            .map(|n| banks.of_nation(n)[1])
            .expect("a bank on the continent")
    };
    let before = |sim: &Simulation| {
        let r = refs(sim);
        (
            share_fundamental(sim.world(), r, here),
            venture_fundamental(sim.world(), &config, 0),
            bank_shares::fundamental_price(sim.world(), r, bank),
            share_price(sim.world(), r, there),
        )
    };
    let (facility, venture, bank_price, far) = before(&sim);
    let m = sim.world().get::<AssetMarkets>().stock(continent);
    markets(&mut sim).premium[m] = Fx::from_int(2).raw();
    let r = refs(&sim);
    assert_eq!(share_price(sim.world(), r, here), 2 * facility);
    assert_eq!(venture_price(sim.world(), &config, 0), 2 * venture);
    assert_eq!(
        bank_shares::share_price(sim.world(), r, bank),
        bank_price * Fx::from_int(2)
    );
    assert_eq!(share_price(sim.world(), r, there), far, "another continent");
}

#[test]
fn margin_debt_of_the_market_is_the_sum_of_its_nations() {
    let mut sim = fullscale_arrival();
    let (c, nations) = shared_continent(&sim);
    let markets = markets(&mut sim);
    markets.debt.fill(0);
    markets.debt_by_bank.fill([0; 2]);
    for (&n, debt) in nations.iter().zip([100, 250]) {
        markets.debt[n] = debt;
        markets.debt_by_bank[n] = [debt, 0];
    }
    let markets = sim.world().get::<AssetMarkets>();
    assert_eq!(markets.market_debt(markets.stock(c as i32)), 350);
    for other in (0..markets.continent_count).filter(|&o| o != c) {
        assert_eq!(markets.market_debt(markets.stock(other as i32)), 0);
    }
}

/// P5: a stock burst brings the crunch to every nation of its continent and to no other.
#[test]
fn stock_burst_stops_credit_in_every_nation_of_the_continent() {
    let mut sim = fullscale_arrival();
    let (c, nations) = shared_continent(&sim);
    let m = sim.world().get::<AssetMarkets>().stock(c as i32);
    let bursts = sim.world().get::<AssetMarkets>().bursts[m];
    for _ in 0..=13 {
        markets(&mut sim).premium[m] = Fx::from_int(3).raw();
        sim.step().expect("step");
        if sim.world().get::<AssetMarkets>().bursts[m] != bursts {
            break;
        }
    }
    let markets = sim.world().get::<AssetMarkets>();
    assert_eq!(markets.bursts[m], bursts + 1, "the market burst");
    for n in 0..markets.nation_count {
        assert_eq!(markets.burst_nation[n], nations.contains(&n), "nation {n}");
    }
    let finance = sim.world().get::<FinanceState>();
    for &n in &nations {
        assert_eq!(finance.event_of(n), CREDIT_CRUNCH, "nation {n}");
    }
}

#[test]
fn older_market_section_is_refused() {
    let sim = build_sample(&[]);
    assert_section_version_refused(&sim, "agents.asset_markets", 3);
}

#[test]
fn coins_hold_through_a_margin_quarter() {
    let mut sim = build_sample(&[]);
    for week in 0..13 {
        sim.step().expect("step");
        assert_conserved(&sim, &format!("week {week}"));
    }
    let markets = sim.world().get::<AssetMarkets>();
    let debt: i64 = (0..markets.count()).map(|m| markets.market_debt(m)).sum();
    assert!(debt > 0, "households borrowed on margin");
    assert_eq!(debt, markets.debt.iter().sum::<i64>(), "every book is in one market");
}

// ---- Task 3: trade places ----

use common::banks::player_deposits;
use fes_sim::agents::trade_place::{cost_across, unified_exchange};
use fes_sim::agents::{BankState, GroupTable, PlayerState};
use fes_sim::commands::securities::{BuyShare, SellShare};
use fes_sim::commands::{Command, RejectCode};
use fes_sim::economy::coinage::{Coinage, CoinageRules};
use fes_sim::economy::CurrencyState;

use fes_sim::world::{NodeBanks, NodeTable};

fn node_tables(sim: &Simulation) -> (NodeTable, NodeBanks) {
    let s = &sim.context().services;
    (s.get::<NodeTable>().clone(), s.get::<NodeBanks>().clone())
}

/// New coins in the player's purse on `continent`, booked as issued by `nation`.
fn give_player(sim: &mut Simulation, continent: usize, nation: i32, coins: i64) {
    let fineness = CoinageRules::of(&sim.context().services.database.config).fineness;
    let world = &mut sim.context_mut().world;
    world.get_mut::<PlayerState>().coins[continent] += coins;
    world.get_mut::<CurrencyState>().coin_supply[continent] += coins;
    world
        .get_mut::<Coinage>()
        .book(continent as i32, nation, fineness, coins);
}

fn stand_at(sim: &mut Simulation, node: i32) {
    let p = sim.context_mut().world.get_mut::<PlayerState>();
    p.node = node;
    p.travel_destination = -1;
}

fn code_of(cmd: &dyn Command, sim: &Simulation) -> Option<RejectCode> {
    cmd.validate(sim.context()).reject().map(|r| r.code)
}

/// A listed group facility of nation `nation`.
fn listed_in(sim: &Simulation, nation: i32) -> i32 {
    let (nodes, banks) = node_tables(sim);
    let db = &sim.context().services.database;
    let t = sim.world().get::<FacilityTable>();
    (0..t.count())
        .find(|&f| {
            t.owner[f] == OWNER_NPC
                && t.group[f] >= 0
                && t.level[f] > 0
                && !db.facilities[t.def_index[f] as usize].state_owned
                && banks.nation_of(&nodes, t.node[f]) == nation
        })
        .expect("a listed facility") as i32
}

/// Two nations of one continent (a, b), a branch of b that is not its capital, a node of b
/// without a branch, and a nation of another continent.
struct Places {
    continent: usize,
    a: i32,
    b: i32,
    branch: i32,
    village: i32,
    far_nation: i32,
}

fn places(sim: &Simulation) -> Places {
    let (nodes, banks) = node_tables(sim);
    let (continent, nations) = shared_continent(sim);
    let (a, b) = (nations[0] as i32, nations[1] as i32);
    let capital = unified_exchange(&nodes, &banks, b);
    let in_b = |x: i32| banks.nation_of(&nodes, x) == b;
    let branch = (0..nodes.count() as i32)
        .find(|&x| in_b(x) && banks.is_branch(&nodes, x) && x != capital)
        .expect("a branch of b");
    let village = (0..nodes.count() as i32)
        .find(|&x| in_b(x) && !banks.is_branch(&nodes, x))
        .expect("a node of b without a branch");
    let markets = sim.world().get::<AssetMarkets>();
    let far_nation = (0..markets.nation_count)
        .find(|&n| markets.nation_continent[n] != continent as i32)
        .expect("a nation of another continent") as i32;
    Places {
        continent,
        a,
        b,
        branch,
        village,
        far_nation,
    }
}

fn buy(f: i32, count: i32) -> BuyShare {
    BuyShare { facility: f, count }
}

#[test]
fn shares_trade_at_any_branch_of_their_continent() {
    let mut sim = fullscale_arrival();
    let p = places(&sim);
    let (f, g) = (listed_in(&sim, p.a), listed_in(&sim, p.far_nation));
    give_player(&mut sim, p.continent, p.b, 1_000_000_000);
    stand_at(&mut sim, p.branch);
    let cmd = buy(f, 3);
    assert_eq!(code_of(&cmd, &sim), None);
    let purse = sim.world().get::<PlayerState>().coins[p.continent];
    cmd.apply(sim.context_mut());
    assert!(sim.world().get::<PlayerState>().coins[p.continent] < purse);
    assert_conserved(&sim, "after a purchase at another nation's branch");
    assert_eq!(code_of(&buy(g, 1), &sim), Some(RejectCode::UnifiedExchangeOnly));
    stand_at(&mut sim, p.village);
    assert_eq!(code_of(&buy(f, 1), &sim), Some(RejectCode::TradeOnContinent));
}

#[test]
fn far_share_is_bought_and_sold_at_a_unified_exchange() {
    let mut sim = fullscale_arrival();
    let p = places(&sim);
    let (nodes, banks) = node_tables(&sim);
    let g = listed_in(&sim, p.far_nation);
    let (home, far) = (
        p.continent,
        sim.world().get::<AssetMarkets>().nation_continent[p.far_nation as usize] as usize,
    );
    give_player(&mut sim, home, p.b, 1_000_000_000);
    stand_at(&mut sim, unified_exchange(&nodes, &banks, p.b));
    let price = share_price(sim.world(), refs(&sim), g as usize);
    let config = sim.context().services.database.config.clone();
    let cost = cost_across(sim.world(), &config, price, far as i32, home as i32);
    assert!(cost > 0 && cost_across(sim.world(), &config, 1, far as i32, home as i32) >= 1);
    let group = sim.world().get::<FacilityTable>().group[g as usize] as usize;
    let before = |sim: &Simulation| {
        let bank = sim.world().get::<BankState>();
        (
            sim.world().get::<PlayerState>().coins.clone(),
            bank.international_reserve.clone(),
            sim.world().get::<GroupTable>().cash[group],
        )
    };
    let (coins, reserve, cash) = before(&sim);
    let cmd = buy(g, 1);
    assert_eq!(code_of(&cmd, &sim), None);
    cmd.apply(sim.context_mut());
    let (coins2, reserve2, cash2) = before(&sim);
    assert_eq!(coins2[home], coins[home] - cost);
    assert_eq!(coins2[far], coins[far], "no far coin is left with the player");
    assert_eq!(reserve2[home], reserve[home] + cost);
    assert_eq!(reserve2[far], reserve[far] - price);
    assert_eq!(cash2, cash + price);
    assert_conserved(&sim, "after a far purchase");
    let deposits = player_deposits(&sim, p.far_nation);
    let sell = SellShare { facility: g, count: 1 };
    assert_eq!(code_of(&sell, &sim), None);
    sell.apply(sim.context_mut());
    assert_eq!(sim.world().get::<PlayerState>().coins[far], coins[far]);
    assert!(player_deposits(&sim, p.far_nation) + sim.world().get::<PlayerState>().coins[far] > deposits);
    assert_conserved(&sim, "after a far sale");
}

/// Review Focus 2: too few far coins at the international banks refuse the purchase whole.
#[test]
fn far_purchase_is_refused_when_the_far_reserve_is_short() {
    let mut sim = fullscale_arrival();
    let p = places(&sim);
    let (nodes, banks) = node_tables(&sim);
    let g = listed_in(&sim, p.far_nation);
    let far = sim.world().get::<AssetMarkets>().nation_continent[p.far_nation as usize] as usize;
    give_player(&mut sim, p.continent, p.b, 1_000_000_000);
    stand_at(&mut sim, unified_exchange(&nodes, &banks, p.b));
    let price = share_price(sim.world(), refs(&sim), g as usize);
    sim.context_mut()
        .world
        .get_mut::<BankState>()
        .international_reserve[far] = price - 1;
    let cmd = buy(g, 1);
    assert_eq!(code_of(&cmd, &sim), Some(RejectCode::Other));
    let reserve = sim.world().get::<BankState>().international_reserve.clone();
    let coins = sim.world().get::<PlayerState>().coins.clone();
    cmd.apply(sim.context_mut());
    assert_eq!(sim.world().get::<BankState>().international_reserve, reserve);
    assert_eq!(sim.world().get::<PlayerState>().coins, coins);
}

/// Review Focus 1: a nation whose capital has no bank branch has no unified exchange.
#[test]
fn nation_without_a_capital_branch_has_no_unified_exchange() {
    let mut sim = fullscale_arrival();
    let p = places(&sim);
    let (nodes, banks) = node_tables(&sim);
    let capital = unified_exchange(&nodes, &banks, p.b);
    assert!(capital >= 0);
    let g = listed_in(&sim, p.far_nation);
    give_player(&mut sim, p.continent, p.b, 1_000_000_000);
    stand_at(&mut sim, capital);
    let nation_node = banks.nation_node(&nodes, p.b) as usize;
    sim.context_mut().services.get_mut::<NodeTable>().core[nation_node] = p.village;
    let (nodes, banks) = node_tables(&sim);
    assert_eq!(unified_exchange(&nodes, &banks, p.b), -1);
    assert_eq!(code_of(&buy(g, 1), &sim), Some(RejectCode::UnifiedExchangeOnly));
}

// ---- Tasks 4 and 5: the licence, the brake, private short margin ----

use common::banks::assert_full_reserve;
use common::{build, sample_config};
use fes_sim::agents::private_banks::deposits::{deposit, player_deposit_in};
use fes_sim::agents::private_banks::lender::LenderId;
use fes_sim::agents::securities::{ShortLicences, ShortTable};
use fes_sim::agents::shorts::ShortsCovered;
use fes_sim::agents::LoanTable;
use fes_sim::commands::securities::SellShort;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::Account;

fn reload(sim: &Simulation) -> Simulation {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save()).expect("load")
}

/// The sample world after 30 weeks, the player at a branch of facility `f`'s nation with the
/// continent's licence, a demand deposit of `vault` at its postal bank and idle money in its
/// towns. Returns (sim, f, nation, continent, bank).
fn short_world(vault: i64) -> (Simulation, i32, i32, usize, i32) {
    let config = sample_config(&["credit.working_weeks,4", "credit.company_debt_permille,0"]);
    let mut sim = build(&config, 1);
    for _ in 0..30 {
        sim.step().expect("step");
    }
    let nation = 0;
    let f = listed_in(&sim, nation);
    let (nodes, banks) = node_tables(&sim);
    let continent = nodes.continent[sim.world().get::<FacilityTable>().node[f as usize] as usize];
    let branch = (0..nodes.count() as i32)
        .find(|&x| banks.branch_nation(&nodes, x) == nation)
        .expect("a branch");
    stand_at(&mut sim, branch);
    let bank = sim.world().get::<PrivateBanks>().of_nation(nation)[0];
    give_player(&mut sim, continent as usize, nation, vault + 1_000_000);
    let world = &mut sim.context_mut().world;
    deposit(world, Account::Player(continent), bank, vault);
    world.get_mut::<ShortLicences>().licensed[continent as usize] = 1;
    let towns = world.get::<fes_sim::agents::purses::PurseState>().nation_nodes[0].clone();
    for node in towns {
        // New coins for the towns, booked as issued so the money still adds up.
        world.get_mut::<HouseholdCash>().cash[node as usize] += 1_000_000;
        world
            .get_mut::<fes_sim::economy::CurrencyState>()
            .coin_supply[continent as usize] += 1_000_000;
    }
    (sim, f, nation, continent as usize, bank)
}

fn sell_short(f: i32, bank: i32) -> SellShort {
    SellShort {
        venture: false,
        asset: f,
        count: 10,
        bank,
    }
}

/// Review Focus 3 too: a save in the input window keeps the week's short flow.
#[test]
fn short_sale_is_held_privately_and_brakes_its_market() {
    let (mut sim, f, nation, continent, bank) = short_world(1_000_000);
    assert_conserved(&sim, "the short world");
    let mut quiet = reload(&sim);
    let national = |sim: &Simulation| {
        (
            Account::NationalCustody(nation).spendable(sim.world()),
            Account::BankReserve(nation).spendable(sim.world()),
        )
    };
    let (before, claim) = (
        national(&sim),
        player_deposit_in(sim.world(), Account::BankVault(bank)),
    );
    let cmd = sell_short(f, bank);
    assert_eq!(code_of(&cmd, &sim), None);
    cmd.apply(sim.context_mut());
    let shorted = sim.world().get::<ShortTable>().held(false, f);
    assert!(shorted > 0, "the households bought the borrowed shares");
    let flow = sim.world().get::<AssetMarkets>().short_flow[continent];
    assert!(flow < 0);
    assert_eq!(
        player_deposit_in(sim.world(), Account::BankVault(bank)),
        claim - flow,
        "the proceeds land in the bank's vault"
    );
    assert_eq!(national(&sim), before, "no state account is used");
    assert_conserved(&sim, "after the short sale");
    assert_full_reserve(&sim, "after the short sale");
    let mut saved = reload(&sim);
    for s in [&mut sim, &mut saved, &mut quiet] {
        s.step().expect("step");
    }
    let premium = |s: &Simulation| s.world().get::<AssetMarkets>().premium[continent];
    assert_eq!(premium(&sim), premium(&saved), "the flow survives a save");
    assert!(premium(&sim) < premium(&quiet), "the sale lowers the premium");
    assert_eq!(sim.world().get::<AssetMarkets>().short_flow[continent], 0);
}

#[test]
fn licence_is_per_continent() {
    let (mut sim, f, _, continent, bank) = short_world(1_000_000);
    assert_eq!(code_of(&sell_short(f, bank), &sim), None);
    sim.context_mut()
        .world
        .get_mut::<ShortLicences>()
        .licensed[continent] = 0;
    assert!(code_of(&sell_short(f, bank), &sim).is_some());
    let other = sim.world().get::<PrivateBanks>().of_nation(0)[1];
    sim.context_mut()
        .world
        .get_mut::<ShortLicences>()
        .licensed[continent] = 1;
    sell_short(f, bank).apply(sim.context_mut());
    assert!(
        code_of(&sell_short(f, other), &sim).is_some(),
        "the short of one asset sits at one bank"
    );
}

/// K1: a forced buy-back the deposit cannot pay is lent by the bank that holds the margin, from
/// its own capital.
#[test]
fn forced_buy_back_is_lent_by_the_margin_bank() {
    let (mut sim, f, _, continent, bank) = short_world(0);
    let price = share_price(sim.world(), refs(&sim), f as usize);
    let open = sim.context().services.database.config.short_open_share;
    let world = &mut sim.context_mut().world;
    deposit(world, Account::Player(continent as i32), bank, open.mul_int(10 * price));
    sell_short(f, bank).apply(sim.context_mut());
    assert!(sim.world().get::<ShortTable>().held(false, f) > 0);
    sim.context_mut().world.get_mut::<fes_sim::agents::PlayerState>().coins.fill(0);
    let weeks = sim.context().services.database.config.margin_call_weeks;
    let mut covered = Vec::new();
    for _ in 0..=weeks + 1 {
        markets(&mut sim).premium[continent] = Fx::from_int(4).raw();
        let report = sim.step().expect("step");
        covered.extend(report.events.iter().filter_map(|e| match e {
            fes_sim::SimEventRecord::ShortsCovered(c) => Some(*c),
            _ => None,
        }));
        assert_conserved(&sim, "through the call");
    }
    let lent: i64 = covered.iter().map(|c: &ShortsCovered| c.lent).sum();
    assert!(lent > 0, "the deposit fell short");
    let loans = sim.world().get::<LoanTable>();
    let row = (0..loans.count())
        .find(|&l| loans.lender[l] == LenderId::bank(bank).0)
        .expect("a loan from the margin bank");
    assert_eq!(loans.capital_part[row], loans.balance[row]);
    assert!((0..loans.count()).all(|l| loans.lender[l] < 0), "no national loan");
}

#[test]
fn older_short_sections_are_refused() {
    let sim = build_sample(&[]);
    assert_section_version_refused(&sim, "agents.shorts", 2);
    assert_section_version_refused(&sim, "agents.short_licences", 1);
}

// ---- Task 5 (Change A) and Task 5a (Change C) ----

use fes_sim::agents::asset_prices::PLAYER_HOLDER;
use fes_sim::agents::balance_sheet::credit_limit_at;
use fes_sim::agents::private_banks::deposits::MAIN_NATIONAL;
use fes_sim::agents::private_banks::fund::{fund_holder, units_held, FundTable};
use fes_sim::agents::securities::ShareTable;
use fes_sim::agents::share_capital::ShareCapital;
use fes_sim::agents::ventures::pay_out_venture;

/// Change A: the national bank lends nothing on shares; a private bank does, and both draw on
/// one limit.
#[test]
fn national_bank_lends_nothing_on_shares() {
    let mut sim = build_sample(&[]);
    let f = listed_in(&sim, 0);
    sim.context_mut()
        .world
        .get_mut::<ShareTable>()
        .add(f, PLAYER_HOLDER, 1_000);
    let continent = sim.world().get::<AssetMarkets>().nation_continent[0];
    let r = refs(&sim);
    let private = sim.world().get::<PrivateBanks>().of_nation(0)[0];
    let national = credit_limit_at(sim.world(), r, continent, LenderId::national(0));
    let at_bank = credit_limit_at(sim.world(), r, continent, LenderId::bank(private));
    assert!(at_bank > 0, "shares are collateral at a private bank");
    assert!(national < at_bank, "but not at the national bank");
}

/// Change C: a fund as the dealing account turns income into units; every dealing account
/// survives a save.
#[test]
fn income_lands_in_fund_units_and_every_dealing_account_is_saved() {
    let mut sim = build_sample(&[]);
    let v = 0;
    let port = sim.world().get::<VentureTable>().port[v];
    let (nodes, banks) = node_tables(&sim);
    let nation = banks.nation_of(&nodes, port);
    let bank = sim.world().get::<PrivateBanks>().of_nation(nation)[1];
    let fund = {
        let funds = sim.world().get::<FundTable>();
        (0..funds.count()).find(|&f| funds.bank[f] == bank).expect("the bank's fund")
    };
    let purse = Account::Player(sim.world().get::<AssetMarkets>().nation_continent[nation as usize]);
    let world = &mut sim.context_mut().world;
    world.get_mut::<PrivateBanks>().player_main_bank[nation as usize] = fund_holder(bank);
    world.get_mut::<VentureTable>().player_shares[v] = 20;
    world.get_mut::<ShareCapital>().venture_shares[v] = 200;
    world.get_mut::<VentureTable>().cash[v] += 200_000;
    let units = units_held(sim.world(), fund, purse);
    let ctx = sim.context_mut();
    let r = fes_sim::agents::asset_prices::Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    pay_out_venture(&mut ctx.world, r, nation, v, 200_000);
    assert!(units_held(sim.world(), fund, purse) > units, "the dividend bought units");
    assert_conserved(&sim, "after a dividend into a fund");
    for main in [fund_holder(bank), MAIN_NATIONAL, -1] {
        sim.context_mut()
            .world
            .get_mut::<PrivateBanks>()
            .player_main_bank[nation as usize] = main;
        let loaded = reload(&sim);
        assert_eq!(
            loaded.world().get::<PrivateBanks>().player_main_bank[nation as usize],
            main
        );
    }
}
