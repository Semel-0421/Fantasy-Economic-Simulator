//! One stock market per continent (DEC-152, the unified stock market plan): its premium, its
//! books, its trade places, the licence and the brake, private asset credit, the dealing account,
//! the funds' short sales and the tax on share income.
use crate::common;

use common::bank_kit::refs;
use common::shared_world::fullscale_opening;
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
    let mut sim = fullscale_opening();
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
    let mut sim = fullscale_opening();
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
    assert_section_version_refused(&sim, "agents.asset_markets", 4);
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
    assert_eq!(
        debt,
        markets.debt.iter().sum::<i64>(),
        "every book is in one market"
    );
}

// ---- Task 3: trade places ----

use common::banks::player_deposits;
use fes_sim::agents::trade_place::{cost_across, unified_exchange};
use fes_sim::agents::{BankState, GroupTable, PlayerState};
use fes_sim::commands::securities::{BuyShare, BuyVentureShare, SellShare};
use fes_sim::commands::{Command, RejectCode};

use fes_sim::world::{NodeBanks, NodeTable};

fn node_tables(sim: &Simulation) -> (NodeTable, NodeBanks) {
    let s = &sim.context().services;
    (s.get::<NodeTable>().clone(), s.get::<NodeBanks>().clone())
}

/// New coins in the player's purse on `continent`.
fn give_player(sim: &mut Simulation, continent: usize, coins: i64) {
    let world = &mut sim.context_mut().world;
    world.get_mut::<PlayerState>().coins[continent] += coins;
    common::credibility::add_supply(world, continent, coins);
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
    let mut sim = fullscale_opening();
    let p = places(&sim);
    let (f, g) = (listed_in(&sim, p.a), listed_in(&sim, p.far_nation));
    give_player(&mut sim, p.continent, 1_000_000_000);
    stand_at(&mut sim, p.branch);
    let cmd = buy(f, 3);
    assert_eq!(code_of(&cmd, &sim), None);
    let purse = sim.world().get::<PlayerState>().coins[p.continent];
    cmd.apply(sim.context_mut());
    assert!(sim.world().get::<PlayerState>().coins[p.continent] < purse);
    assert_conserved(&sim, "after a purchase at another nation's branch");
    assert_eq!(
        code_of(&buy(g, 1), &sim),
        Some(RejectCode::UnifiedExchangeOnly)
    );
    stand_at(&mut sim, p.village);
    assert_eq!(
        code_of(&buy(f, 1), &sim),
        Some(RejectCode::TradeOnContinent)
    );
}

#[test]
fn far_share_is_bought_and_sold_at_a_unified_exchange() {
    let mut sim = fullscale_opening();
    let p = places(&sim);
    let (nodes, banks) = node_tables(&sim);
    let g = listed_in(&sim, p.far_nation);
    let (home, far) = (
        p.continent,
        sim.world().get::<AssetMarkets>().nation_continent[p.far_nation as usize] as usize,
    );
    give_player(&mut sim, home, 1_000_000_000);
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
    assert_eq!(
        coins2[far], coins[far],
        "no far coin is left with the player"
    );
    assert_eq!(reserve2[home], reserve[home] + cost);
    assert_eq!(reserve2[far], reserve[far] - price);
    assert_eq!(cash2, cash + price);
    assert_conserved(&sim, "after a far purchase");
    let deposits = player_deposits(&sim, p.far_nation);
    let sell = SellShare {
        facility: g,
        count: 1,
    };
    assert_eq!(code_of(&sell, &sim), None);
    sell.apply(sim.context_mut());
    assert_eq!(sim.world().get::<PlayerState>().coins[far], coins[far]);
    assert!(
        player_deposits(&sim, p.far_nation) + sim.world().get::<PlayerState>().coins[far]
            > deposits
    );
    assert_conserved(&sim, "after a far sale");
}

/// Review Focus 2: too few far coins at the international banks refuse the purchase whole.
#[test]
fn far_purchase_is_refused_when_the_far_reserve_is_short() {
    let mut sim = fullscale_opening();
    let p = places(&sim);
    let (nodes, banks) = node_tables(&sim);
    let g = listed_in(&sim, p.far_nation);
    let far = sim.world().get::<AssetMarkets>().nation_continent[p.far_nation as usize] as usize;
    give_player(&mut sim, p.continent, 1_000_000_000);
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
    assert_eq!(
        sim.world().get::<BankState>().international_reserve,
        reserve
    );
    assert_eq!(sim.world().get::<PlayerState>().coins, coins);
}

/// Review Focus 1: a nation whose capital has no bank branch has no unified exchange.
#[test]
fn nation_without_a_capital_branch_has_no_unified_exchange() {
    let mut sim = fullscale_opening();
    let p = places(&sim);
    let (nodes, banks) = node_tables(&sim);
    let capital = unified_exchange(&nodes, &banks, p.b);
    assert!(capital >= 0);
    let g = listed_in(&sim, p.far_nation);
    give_player(&mut sim, p.continent, 1_000_000_000);
    stand_at(&mut sim, capital);
    let nation_node = banks.nation_node(&nodes, p.b) as usize;
    sim.context_mut().services.get_mut::<NodeTable>().core[nation_node] = p.village;
    let (nodes, banks) = node_tables(&sim);
    assert_eq!(unified_exchange(&nodes, &banks, p.b), -1);
    assert_eq!(
        code_of(&buy(g, 1), &sim),
        Some(RejectCode::UnifiedExchangeOnly)
    );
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
    give_player(&mut sim, continent as usize, vault + 1_000_000);
    let world = &mut sim.context_mut().world;
    deposit(world, Account::Player(continent), bank, vault);
    world.get_mut::<ShortLicences>().licensed[continent as usize] = 1;
    let towns = world
        .get::<fes_sim::agents::purses::PurseState>()
        .nation_nodes[0]
        .clone();
    for node in towns {
        // New coins for the towns, booked as issued so the money still adds up.
        world.get_mut::<HouseholdCash>().cash[node as usize] += 1_000_000;
        common::credibility::add_supply(world, continent as usize, 1_000_000);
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
    let shorted = sim.world().get::<ShortTable>().total_held(false, f);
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
    assert!(
        premium(&sim) < premium(&quiet),
        "the sale lowers the premium"
    );
    assert_eq!(sim.world().get::<AssetMarkets>().short_flow[continent], 0);
}

#[test]
fn licence_is_per_continent() {
    let (mut sim, f, _, continent, bank) = short_world(1_000_000);
    assert_eq!(code_of(&sell_short(f, bank), &sim), None);
    sim.context_mut().world.get_mut::<ShortLicences>().licensed[continent] = 0;
    assert!(code_of(&sell_short(f, bank), &sim).is_some());
    let other = sim.world().get::<PrivateBanks>().of_nation(0)[1];
    sim.context_mut().world.get_mut::<ShortLicences>().licensed[continent] = 1;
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
    // Sold at the plain worth: at four times that the proceeds and the margin do not pay it back.
    markets(&mut sim).premium[continent] = Fx::ONE_RAW;
    let price = share_price(sim.world(), refs(&sim), f as usize);
    let open = sim.context().services.database.config.short_open_share;
    let world = &mut sim.context_mut().world;
    deposit(
        world,
        Account::Player(continent as i32),
        bank,
        open.mul_int(10 * price),
    );
    sell_short(f, bank).apply(sim.context_mut());
    assert!(sim.world().get::<ShortTable>().total_held(false, f) > 0);
    // The purse is emptied, its coins booked as withdrawn from the supply.
    let world = &mut sim.context_mut().world;
    let purse = std::mem::take(&mut world.get_mut::<PlayerState>().coins[continent]);
    common::credibility::add_supply(world, continent, -purse);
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
    assert!(
        (0..loans.count()).all(|l| loans.lender[l] < 0),
        "no national loan"
    );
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
        (0..funds.count())
            .find(|&f| funds.bank[f] == bank)
            .expect("the bank's fund")
    };
    let purse =
        Account::Player(sim.world().get::<AssetMarkets>().nation_continent[nation as usize]);
    let world = &mut sim.context_mut().world;
    world.get_mut::<PrivateBanks>().player_main_bank[nation as usize] = fund_holder(bank);
    world.get_mut::<VentureTable>().player_shares[v] = 20;
    world.get_mut::<ShareCapital>().venture_shares[v] = 200;
    // New coins in the venture, booked as issued.
    world.get_mut::<VentureTable>().cash[v] += 200_000;
    let Account::Player(home) = purse else {
        unreachable!()
    };
    common::credibility::add_supply(world, home as usize, 200_000);
    let units = units_held(sim.world(), fund, purse);
    let ctx = sim.context_mut();
    let r = fes_sim::agents::asset_prices::Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let offers = &mut fes_sim::agents::credit::BondOffers::default();
    pay_out_venture(&mut ctx.world, (offers, r, 0), nation, v, 200_000);
    assert!(
        units_held(sim.world(), fund, purse) > units,
        "the dividend bought units"
    );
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

// ---- Task 6: the funds sell short ----

use fes_sim::agents::asset_markets::HEATED;
use fes_sim::agents::asset_prices::short_required;
use fes_sim::agents::private_banks::fund::fund_value;
use fes_sim::agents::private_banks::fund_shorts::open_short_cost;
use fes_sim::stats::TransferKind;

/// The fund rows of the funds of `nation`, with their open short cost and value.
fn fund_shorts_of(sim: &Simulation, nation: i32) -> Vec<(usize, i64, i64)> {
    let banks = sim.world().get::<PrivateBanks>().of_nation(nation);
    let funds = sim.world().get::<FundTable>();
    (0..funds.count())
        .filter(|&f| banks.contains(&funds.bank[f]))
        .map(|f| {
            let r = refs(sim);
            (
                f,
                open_short_cost(sim.world(), r, f),
                fund_value(sim.world(), r, f),
            )
        })
        .collect()
}

/// S3 and Review Focus 4: in a heated market the funds sell short to their limit with no loan;
/// when it cools they buy every short back; the coins hold throughout.
#[test]
fn funds_sell_short_while_heated_and_cover_after() {
    let (mut sim, _, nation, continent, _) = short_world(0);
    // Coins of its own, booked as issued: the margin of a sale is at most what the fund has.
    let world = &mut sim.context_mut().world;
    let bank = world.get::<PrivateBanks>().of_nation(nation)[1];
    world.get_mut::<FundTable>().coins[bank as usize] += 1_000_000;
    common::credibility::add_supply(world, continent, 1_000_000);
    let fund_rows = |sim: &Simulation| {
        let shorts = sim.world().get::<ShortTable>();
        (0..shorts.count())
            .filter(|&s| shorts.seller[s] != PLAYER_HOLDER)
            .count()
    };
    markets(&mut sim).phase[continent] = HEATED;
    sim.step().expect("step");
    assert!(fund_rows(&sim) > 0, "the funds sold short");
    let permille = sim.context().services.database.config.fund_short_permille;
    for (_, cost, value) in fund_shorts_of(&sim, nation) {
        // The limit is read before the sale; the week's prices move it a little.
        assert!(
            cost <= value * i64::from(permille) / 1000 * 2,
            "cost {cost} value {value}"
        );
    }
    assert_conserved(&sim, "after the funds' sales");
    markets(&mut sim).phase[continent] = 0;
    sim.step().expect("step");
    assert_eq!(fund_rows(&sim), 0, "every fund short is bought back");
    assert_conserved(&sim, "after the buy-back");
    let no_fund_loan = sim
        .world()
        .journal
        .records()
        .iter()
        .all(|t| t.kind != TransferKind::Loan || !matches!(t.payee, Account::BankFund(_)));
    assert!(no_fund_loan, "no loan is made to a fund");
}

/// Review Focus 4: a fund's short at the player's bank never raises the player's margin.
#[test]
fn a_fund_short_never_raises_the_players_margin() {
    let mut sim = build_sample(&[]);
    let f = listed_in(&sim, 0);
    let bank = sim.world().get::<PrivateBanks>().of_nation(0)[0];
    let share = sim.context().services.database.config.short_open_share;
    let before = short_required(sim.world(), refs(&sim), bank, share);
    sim.context_mut()
        .world
        .get_mut::<ShortTable>()
        .add(fund_holder(bank), false, f, bank, 50);
    assert_eq!(short_required(sim.world(), refs(&sim), bank, share), before);
}

// ---- Task 6a: the tax on share income; Task 7: views ----

use fes_sim::agents::share_income::ShareIncome;
use fes_sim::views;

/// A gain on a sale and a dividend land in the year's share income; the year's tax takes its
/// share to the state, nothing reaches it at the trade, and the coins hold.
#[test]
fn share_income_is_taxed_at_the_year_end() {
    let (mut sim, f, nation, continent, _) = short_world(0);
    sim.context_mut().world.get_mut::<ShortLicences>().licensed[continent] = 0;
    let reserve = |sim: &Simulation| Account::BankReserve(nation).spendable(sim.world());
    let before = reserve(&sim);
    let buy = BuyShare {
        facility: f,
        count: 10,
    };
    assert_eq!(code_of(&buy, &sim), None);
    buy.apply(sim.context_mut());
    markets(&mut sim).premium[continent] = Fx::from_int(2).raw();
    let sell = SellShare {
        facility: f,
        count: 4,
    };
    assert_eq!(code_of(&sell, &sim), None);
    sell.apply(sim.context_mut());
    assert_eq!(
        reserve(&sim),
        before,
        "nothing reaches the state at the trade"
    );
    let income = sim.world().get::<ShareIncome>().year_income[nation as usize];
    assert!(income > 0, "a gain on the sale");
    let row = views::share_income(sim.context())
        .into_iter()
        .find(|r| r.nation == nation)
        .expect("the nation's row");
    assert_eq!(row.year_income, income);
    assert_conserved(&sim, "after the trades");
    let loaded = reload(&sim);
    assert_eq!(
        loaded.world().get::<ShareIncome>(),
        sim.world().get::<ShareIncome>()
    );
    while !sim.context().clock().is_new_year() {
        sim.step().expect("step");
    }
    sim.step().expect("the year's tax");
    let player = [
        Account::Player(continent as i32),
        Account::BankVault(sim.world().get::<PrivateBanks>().of_nation(nation)[0]),
    ];
    let records = sim.world().journal.records().iter();
    let landed: i64 = records
        .filter(|t| t.kind == TransferKind::Tax && t.payee == Account::BankReserve(nation))
        .filter(|t| player.contains(&t.payer))
        .map(|t| t.amount)
        .sum();
    assert!(landed > 0, "the tax reached the treasury");
    assert_eq!(
        sim.world().get::<ShareIncome>().year_income[nation as usize],
        0
    );
    assert_conserved(&sim, "after the year's tax");
}

#[test]
fn stock_market_views_cover_every_continent_and_nation() {
    let mut sim = fullscale_opening();
    let p = places(&sim);
    let markets = sim.world().get::<AssetMarkets>();
    assert_eq!(
        views::stock_markets(sim.context()).len(),
        markets.continent_count
    );
    let exchanges = views::unified_exchanges(sim.context());
    assert_eq!(exchanges.len(), markets.nation_count);
    let far = markets.nation_continent[p.far_nation as usize];
    stand_at(&mut sim, p.branch);
    let here = views::exchange_of(sim.context(), p.continent as i32);
    assert!(here
        .iter()
        .all(|l| l.continent == p.continent as i32 && l.nation >= 0));
    assert!(
        here.iter().any(|l| l.nation == p.a),
        "another nation's shares are listed"
    );
    assert!(
        views::exchange_of(sim.context(), far).is_empty(),
        "far shares away from an exchange"
    );
}

#[test]
fn listed_ventures_are_what_their_orders_trade() {
    let mut sim = fullscale_opening();
    let p = places(&sim);
    let (nodes, banks) = node_tables(&sim);
    let far = sim.world().get::<AssetMarkets>().nation_continent[p.far_nation as usize];
    let near = p.continent as i32;
    give_player(&mut sim, p.continent, 1_000_000_000);
    let buy = |venture, count| BuyVentureShare { venture, count };
    let listed = |sim: &Simulation, continent| views::venture_exchange_of(sim.context(), continent);

    stand_at(&mut sim, p.branch);
    let rows = listed(&sim, near);
    assert!(!rows.is_empty() && listed(&sim, far).is_empty());
    assert_eq!(views::venture_exchange(sim.context()), rows);
    for row in &rows {
        let ends = [row.port, row.destination].map(|n| nodes.continent[n as usize]);
        assert!(ends[0] == near && row.port != row.destination, "{row:?}");
        assert_eq!((row.continent, row.held), (near, 0));
        assert!(code_of(&buy(row.venture, row.on_offer), &sim).is_none());
        assert!(code_of(&buy(row.venture, row.on_offer + 1), &sim).is_some());
    }
    let first = rows[0];
    let purse = sim.world().get::<PlayerState>().coins[p.continent];
    buy(first.venture, 3).apply(sim.context_mut());
    let paid = purse - sim.world().get::<PlayerState>().coins[p.continent];
    assert_eq!(paid, 3 * first.price);
    let now = listed(&sim, near)[0];
    assert_eq!((now.held, now.on_offer), (3, first.on_offer - 3));

    // Where the exchange refuses the order there is no row either.
    stand_at(&mut sim, p.village);
    assert!(code_of(&buy(first.venture, 1), &sim).is_some());
    assert!(listed(&sim, near).is_empty() && listed(&sim, far).is_empty());
    stand_at(&mut sim, unified_exchange(&nodes, &banks, p.b));
    assert!(listed(&sim, far).iter().all(|row| row.continent == far));
    // A continent without a venture has an empty list.
    let ventures = sim.world().get::<VentureTable>();
    let none = (0..=nodes.continent_count()).find(|c| !ventures.continent.contains(c));
    assert!(listed(&sim, none.unwrap()).is_empty());
}

// ---- Task 8: asset credit is private ----

use crate::common::banks::assert_asset_credit_is_private;

/// Task 8 Step 1: the K1 check trips on a loan paid from a bank's vault.
#[test]
#[should_panic(expected = "a loan paid from a customer account")]
fn asset_credit_check_trips_on_a_vault_loan() {
    let (mut sim, _, _, continent, bank) = short_world(10_000);
    fes_sim::stats::transfer(
        &mut sim.context_mut().world,
        Account::BankVault(bank),
        Account::Player(continent as i32),
        1_000,
        TransferKind::Loan,
    );
    assert_asset_credit_is_private(&sim, "a vault loan");
}

/// Task 8 Step 2: a trade bank's only asset is margin debt; the burst calls it and the loss wipes
/// the bank. It is founded anew after `bank.resolution_weeks`, the treasury pays it nothing (K3),
/// no coin is lost and the player's demand deposit there is whole.
#[test]
fn burst_wipes_a_bank_and_no_coin_is_lost() {
    use common::bank_kit::{banks, set_capital, NATION};
    use fes_sim::agents::asset_prices::households_holder;
    use fes_sim::agents::private_banks::resolution::BankRecapitalised;
    use fes_sim::commands::private_bank::PrivateBankTransfer;

    // Households keep all their money, so a call brings the bank no coin, and nothing of the debt
    // may stay out after it.
    let mut sim = build_sample(&[
        "credit.bond_keep_weeks,1000",
        "bank.loan_to_value_permille,0",
        "bank.fund_fee_permille,0",
    ]);
    let [_, trade] = banks(&sim);
    let resolution = sim.context().services.database.config.bank_resolution_weeks;
    common::banks::player_at_branch(&mut sim, NATION);
    let c = common::bank_kit::continent(&sim);
    common::bank_kit::give_coins(&mut sim, 50_000);
    deposit(
        &mut sim.context_mut().world,
        Account::Player(c as i32),
        trade,
        5_000,
    );
    set_capital(&mut sim, trade, 0);
    // Margin debt the premium of three carries and the fallen premium does not.
    let value: i64 = {
        let r = refs(&sim);
        let shares = sim.world().get::<ShareTable>();
        (0..shares.count())
            .filter(|&s| shares.holder[s] == households_holder(NATION as i32))
            .map(|s| {
                let f = shares.facility[s] as usize;
                i64::from(shares.count[s]) * share_fundamental(sim.world(), r, f)
            })
            .sum()
    };
    let start = sim.world().get::<PrivateBanks>().start_capital[trade as usize];
    let owed = (2 * value).max(2 * start);
    let m = sim.world().get::<AssetMarkets>().stock(c as i32);
    let table = markets(&mut sim);
    table.debt_by_bank[NATION][1] += owed;
    table.debt[NATION] += owed;

    let bursts = sim.world().get::<AssetMarkets>().bursts[m];
    let (mut burst, mut wiped, mut anew) = (false, false, false);
    for week in 0..=(14 + 2 * resolution) {
        if !burst {
            markets(&mut sim).premium[m] = Fx::from_int(3).raw();
        }
        sim.step().expect("step");
        let what = format!("week {week}");
        assert_conserved(&sim, &what);
        assert_full_reserve(&sim, &what);
        assert_asset_credit_is_private(&sim, &what);
        burst |= sim.world().get::<AssetMarkets>().bursts[m] != bursts;
        wiped |= bank_shares::book_capital(sim.world(), refs(&sim), trade) <= 0;
        let rescued = sim.world().journal.records().iter().any(|t| {
            matches!(t.payer, Account::BankReserve(_)) && t.payee == Account::Group(trade)
        });
        assert!(!rescued, "{what}: the treasury paid the bank");
        anew |= sim
            .context()
            .events
            .turn_log()
            .iter()
            .filter_map(|e| (**e).as_any().downcast_ref::<BankRecapitalised>())
            .any(|e| e.bank == trade && e.anew);
        if anew {
            break;
        }
    }
    assert!(burst, "the market burst");
    assert!(wiped, "the loss took all the book capital");
    assert!(anew, "the bank was founded anew");
    let left = player_deposit_in(sim.world(), Account::BankVault(trade));
    assert_eq!(left, 5_000, "the deposit is whole");
    common::banks::player_at_branch(&mut sim, NATION);
    let withdraw = PrivateBankTransfer {
        bank: trade,
        amount: -left,
    };
    assert_eq!(code_of(&withdraw, &sim), None);
    withdraw.apply(sim.context_mut());
    assert_eq!(player_deposit_in(sim.world(), Account::BankVault(trade)), 0);
}

// ---- Rework 1 ----

use common::bank_kit::{banks as kit_banks, fill_funds, NATION};
use fes_sim::agents::asset_prices::households_holder;
use fes_sim::agents::private_banks::deposits::{paying_account, spendable_in};
use fes_sim::agents::private_banks::fund_shorts::short_margin_room;
use fes_sim::agents::private_banks::system::PrivateBankSystem;
use fes_sim::agents::share_income::Holding;
use fes_sim::agents::trade_place::bring_across;
use fes_sim::economy::HouseholdState;
use fes_sim::System;

/// C1: a goods purchase never spends the margin the deposit holds for short sales.
#[test]
fn goods_purchase_leaves_the_short_margin() {
    let mut sim = build_sample(&[]);
    let f = listed_in(&sim, 0);
    let bank = sim.world().get::<PrivateBanks>().of_nation(0)[0];
    let continent = sim.world().get::<AssetMarkets>().nation_continent[0];
    sim.context_mut()
        .world
        .get_mut::<ShortTable>()
        .add(PLAYER_HOLDER, false, f, bank, 10);
    let share = sim.context().services.database.config.short_open_share;
    let margin = short_required(sim.world(), refs(&sim), bank, share);
    assert!(margin > 0);
    give_player(&mut sim, continent as usize, margin + 30);
    let world = &mut sim.context_mut().world;
    deposit(world, Account::Player(continent), bank, margin + 30);
    let vault = Account::BankVault(bank);
    assert_eq!(spendable_in(sim.world(), refs(&sim), vault), 30);
    let world = &mut sim.context_mut().world;
    fes_sim::agents::private_banks::deposits::withdraw(world, Account::Player(continent), bank, 30);
    assert_eq!(spendable_in(sim.world(), refs(&sim), vault), 0);
    let (nodes, banks) = node_tables(&sim);
    let branch = (0..nodes.count() as i32)
        .find(|&x| banks.branch_nation(&nodes, x) == 0)
        .expect("a branch");
    assert_ne!(paying_account(sim.world(), refs(&sim), branch), Some(vault));
}

/// C2: a far sale with a fund as the dealing account buys units with the proceeds, once.
#[test]
fn far_sale_into_a_fund_buys_units() {
    let mut sim = fullscale_opening();
    let p = places(&sim);
    let (nodes, banks) = node_tables(&sim);
    let g = listed_in(&sim, p.far_nation);
    let far = sim.world().get::<AssetMarkets>().nation_continent[p.far_nation as usize];
    give_player(&mut sim, p.continent, 1_000_000_000);
    stand_at(&mut sim, unified_exchange(&nodes, &banks, p.b));
    buy(g, 20).apply(sim.context_mut());
    let bank = sim.world().get::<PrivateBanks>().of_nation(p.far_nation)[0];
    let fund = sim
        .world()
        .get::<FundTable>()
        .of_bank(bank)
        .expect("a fund");
    sim.context_mut()
        .world
        .get_mut::<PrivateBanks>()
        .player_main_bank[p.far_nation as usize] = fund_holder(bank);
    let purse = Account::Player(far);
    let units = units_held(sim.world(), fund, purse);
    let sell = SellShare {
        facility: g,
        count: 20,
    };
    assert_eq!(code_of(&sell, &sim), None);
    sell.apply(sim.context_mut());
    assert!(units_held(sim.world(), fund, purse) > units, "units bought");
    assert_conserved(&sim, "after a far sale into a fund");
}

/// C4: a fund whose nation has no households to buy from keeps its short and its coins.
#[test]
fn a_fund_covers_nothing_where_no_one_sells() {
    let mut sim = build_sample(&[]);
    fill_funds(&mut sim, 1_000_000);
    let nation = NATION as i32;
    let f = listed_in(&sim, nation);
    let bank = kit_banks(&sim)[0];
    let world = &mut sim.context_mut().world;
    world
        .get_mut::<ShareTable>()
        .add(f, households_holder(nation), 10);
    world
        .get_mut::<ShortTable>()
        .add(fund_holder(bank), false, f, bank, 10);
    let towns = world
        .get::<fes_sim::agents::purses::PurseState>()
        .nation_nodes[NATION]
        .clone();
    for node in towns {
        world.get_mut::<HouseholdState>().population[node as usize] = 0;
    }
    PrivateBankSystem
        .execute(sim.context_mut())
        .expect("the banks' week");
    let shorts = sim.world().get::<ShortTable>();
    assert_eq!(shorts.held(fund_holder(bank), false, f), 10);
}

/// A8: the fund's margin room is worked on the total, not on a per-share sum rounded to 0.
#[test]
fn margin_room_is_worked_on_the_total() {
    assert_eq!(short_margin_room(10, 0, 1, Fx::from_permille(1400)), 25);
    assert_eq!(short_margin_room(10, 0, 3, Fx::from_permille(1500)), 6);
    assert_eq!(short_margin_room(10, 10, 3, Fx::from_permille(1500)), 0);
}

/// C7: nothing to pay across continents is no exchange and succeeds.
#[test]
fn nothing_to_bring_across_succeeds() {
    let mut sim = build_sample(&[]);
    let config = sim.context().services.database.config.clone();
    let records = sim.world().journal.records().len();
    assert!(bring_across(
        &mut sim.context_mut().world,
        &config,
        (0, 1),
        0
    ));
    assert_eq!(sim.world().journal.records().len(), records);
}

/// C10: a large basis and large short proceeds are split in a wide sum.
#[test]
fn large_bases_split_without_overflow() {
    let mut income = ShareIncome::new(1);
    let held = Holding::Bank(0);
    income.opened(held, 100_000_000_000);
    let gain = income.closed(held, 100_000_000, 100_000_000, 100_000_000_000, 0);
    assert_eq!(gain, 0);
    let mut shorts = ShortTable::default();
    shorts.add(PLAYER_HOLDER, false, 0, 0, 100_000_000);
    shorts.add_proceeds(PLAYER_HOLDER, false, 0, 100_000_000_000);
    shorts.add(PLAYER_HOLDER, false, 0, 0, -50_000_000);
    assert_eq!(shorts.proceeds[0], 50_000_000_000);
}
