//! Share counts of facilities and ventures (Plan 4a Task 10A, spec 6.14 K1–K11, O7a, O8, L7).
use crate::common;

use common::bank_kit::*;
use common::banks::{assert_shares_identity, player_at_branch};
use common::fiscal::{add_state_bond, offers_now};
use common::{assert_conserved, build_sample};
use fes_core::Fx;
use fes_data::money::LEAST_SHARE_PRICE;
use fes_data::FileDataSource;
use fes_sim::agents::asset_prices::{
    asking_price, households_holder, list_shares, share_fundamental, share_price, Refs,
    PLAYER_HOLDER,
};
use fes_sim::agents::banks::AuctionTable;
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::credit_system::working_cash_need;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::groups::KIND_STATE_ENTERPRISE;
use fes_sim::agents::loans::NpcLoanTable;
use fes_sim::agents::private_banks::fund::{fund_holder, FundTable, FundVentureShares};
use fes_sim::agents::private_banks::lender::LenderId;
use fes_sim::agents::private_banks::shares::BankShareTable;
use fes_sim::agents::production::bankruptcy::go_bankrupt;
use fes_sim::agents::production::upkeep::pay_holders;
use fes_sim::agents::production::ProductionSystem;
use fes_sim::agents::share_capital::{
    facility_debt, lent_share_limit, outside_equity, outstanding, quarterly_share_changes,
    IssueRight, ShareCapital, ShareChange, ShareChangeRecord, ShareCountChanged, ShareIssuer,
};
use fes_sim::agents::share_income::{Holding, ShareIncome};
use fes_sim::agents::ventures::pay_out_venture;
use fes_sim::agents::{
    AssetMarkets, FacilityTable, GroupTable, IncomeTaxState, LoanTable, ShareTable, ShortTable,
    VentureTable,
};
use fes_sim::commands::securities::TakeUpRight;
use fes_sim::pipeline::System;
use fes_sim::stats::disclosure::must_disclose;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::views::shares;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, CommandResult, Simulation};
use std::sync::Arc;

fn world() -> Simulation {
    build_sample(&[])
}

fn households() -> i32 {
    households_holder(NATION as i32)
}

/// An NPC facility of the nation with a group, not owned by the state.
fn company(sim: &Simulation) -> usize {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    (0..)
        .map(|n| facility(sim, n) as usize)
        .find(|&f| {
            facilities.group[f] >= 0
                && facilities.owner[f] == OWNER_NPC
                && facilities.level[f] > 0
                && !db.facilities[facilities.def_index[f] as usize].state_owned
        })
        .expect("a company")
}

fn group_of(sim: &Simulation, f: usize) -> i32 {
    sim.world().get::<FacilityTable>().group[f]
}

fn count(sim: &Simulation, issuer: ShareIssuer) -> i64 {
    let config = &sim.context().services.database.config;
    outstanding(sim.world(), config, issuer)
}

fn fac(f: usize) -> ShareIssuer {
    ShareIssuer::Facility(f as i32)
}

fn held(sim: &Simulation, f: usize, holder: i32) -> i64 {
    i64::from(sim.world().get::<ShareTable>().held(f as i32, holder))
}

fn outside(sim: &Simulation, f: usize) -> i64 {
    i64::from(sim.world().get::<ShareTable>().outside(f as i32))
}

/// The group's own shares: those outstanding that no row holds, the shares sold short added.
fn own(sim: &Simulation, f: usize) -> i64 {
    count(sim, fac(f)) - outside(sim, f) + shorted(sim, f)
}

fn shorted(sim: &Simulation, f: usize) -> i64 {
    sim.world().get::<ShortTable>().total_held(false, f as i32)
}

/// Moves `n` of the group's own shares of `f` to `holder`.
fn hand(sim: &mut Simulation, f: usize, holder: i32, n: i32) {
    sim.context_mut()
        .world
        .get_mut::<ShareTable>()
        .add(f as i32, holder, n);
}

fn fundamental(sim: &Simulation, f: usize) -> i64 {
    share_fundamental(sim.world(), refs(sim), f)
}

fn price(sim: &Simulation, f: usize) -> i64 {
    share_price(sim.world(), refs(sim), f)
}

/// Sets the facility's cash, the change counted as issued.
fn facility_cash(sim: &mut Simulation, f: usize, coins: i64) {
    let had = sim.world().get::<FacilityTable>().cash[f];
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = coins;
    issue(sim, coins - had);
}

fn group_cash(sim: &mut Simulation, g: i32, coins: i64) {
    let had = sim.world().get::<GroupTable>().cash[g as usize];
    sim.context_mut().world.get_mut::<GroupTable>().cash[g as usize] = coins;
    issue(sim, coins - had);
}

/// The player's demand deposit at the margin bank (the nation's postal bank).
fn margin_deposit(sim: &Simulation) -> i64 {
    let vault = Account::BankVault(banks(sim)[0]);
    fes_sim::agents::private_banks::deposits::player_deposit_in(sim.world(), vault)
}

/// Sets the player's demand deposit at the margin bank, the change counted as issued.
fn give_deposit(sim: &mut Simulation, coins: i64) {
    use fes_sim::agents::private_banks::deposits::{deposit, withdraw};
    let had = margin_deposit(sim);
    let (bank, c) = (banks(sim)[0], continent(sim));
    let purse = Account::Player(c as i32);
    if coins > had {
        sim.context_mut()
            .world
            .get_mut::<fes_sim::agents::PlayerState>()
            .coins[c] += coins - had;
        issue(sim, coins - had);
        deposit(&mut sim.context_mut().world, purse, bank, coins - had);
    } else {
        withdraw(&mut sim.context_mut().world, purse, bank, had - coins);
    }
}

/// The player sold `n` shares of `f` short for `proceeds`; the households hold them.
fn short(sim: &mut Simulation, f: usize, n: i32, proceeds: i64) {
    hand(sim, f, households(), n);
    let bank = banks(sim)[0];
    let shorts = sim.context_mut().world.get_mut::<ShortTable>();
    shorts.add(PLAYER_HOLDER, false, f as i32, bank, n);
    let r = shorts.find(PLAYER_HOLDER, false, f as i32).unwrap();
    shorts.proceeds[r] = proceeds;
}

fn changes(sim: &mut Simulation) -> Vec<ShareCountChanged> {
    let ctx = sim.context_mut();
    let before = ctx.events.turn_log().len();
    ctx.dispatch_events().expect("events");
    ctx.events.turn_log()[before..]
        .iter()
        .filter_map(|e| (**e).as_any().downcast_ref::<ShareCountChanged>().copied())
        .collect()
}

fn capital(sim: &Simulation) -> &ShareCapital {
    sim.world().get::<ShareCapital>()
}

/// A venture whose port is in the nation.
fn venture(sim: &Simulation) -> usize {
    let r = refs(sim);
    let ventures = sim.world().get::<VentureTable>();
    (0..ventures.count())
        .find(|&v| r.banks.nation_of(r.nodes, ventures.port[v]) == NATION as i32)
        .expect("a venture of the nation")
}

fn ven(v: usize) -> ShareIssuer {
    ShareIssuer::Venture(v as i32)
}

fn venture_funds(sim: &Simulation, v: usize) -> i64 {
    let held = sim.world().get::<FundVentureShares>();
    (0..held.fund.len())
        .filter(|&r| held.venture[r] == v as i32)
        .map(|r| i64::from(held.shares[r]))
        .sum()
}

/// A residual of `residual` paid by a saver for facility `f`, the group taking its own part.
fn write_off(sim: &mut Simulation, f: usize, residual: i64) -> ShareChangeRecord {
    let payer = savers(sim, 1, residual)[0];
    let own = Account::Group(group_of(sim, f));
    desk(sim, |d| d.write_off_facility(f, payer, (residual, 0), own))
}

fn settled(sim: &Simulation, what: &str) {
    assert_conserved(sim, what);
    assert_shares_identity(sim, what);
}

#[test]
fn working_cash_listing_creates_new_shares() {
    let mut sim = world();
    let f = company(&sim);
    fill_funds(&mut sim, 1_000_000);
    let coins = 10 * price(&sim, f);
    let raised = desk(&mut sim, |d| {
        d.paid_issue_facility(f, (Account::Facility(f as i32), coins))
    });
    assert_eq!(raised, coins);
    assert_eq!(count(&sim, fac(f)), 110);
    assert_eq!(own(&sim, f), 100);
    settled(&sim, "after the issue");
}

#[test]
fn paid_issue_at_premium_one_keeps_the_fundamental_price() {
    let mut sim = world();
    let f = company(&sim);
    sim.context_mut().world.get_mut::<AssetMarkets>().premium[NATION] = Fx::ONE_RAW;
    fill_funds(&mut sim, 1_000_000);
    let before = fundamental(&sim, f);
    let coins = 10 * price(&sim, f);
    desk(&mut sim, |d| {
        d.paid_issue_facility(f, (Account::Facility(f as i32), coins))
    });
    assert!((fundamental(&sim, f) - before).abs() <= 1, "{before}");
}

#[test]
fn outside_holders_never_pass_the_cap() {
    let mut sim = world();
    let f = company(&sim);
    fill_funds(&mut sim, 1_000_000);
    hand(&mut sim, f, households(), 49);
    let coins = 10 * price(&sim, f);
    let raised = desk(&mut sim, |d| {
        d.paid_issue_facility(f, (Account::Facility(f as i32), coins))
    });
    assert_eq!(raised, 0);
    assert_eq!(count(&sim, fac(f)), 100);
}

#[test]
fn groups_own_listing_changes_no_count() {
    let mut sim = world();
    let f = company(&sim);
    fill_funds(&mut sim, 1_000_000);
    let g = Account::Group(group_of(&sim, f));
    let coins = 10 * price(&sim, f);
    let sold = desk(&mut sim, |d| {
        let r = d.r;
        list_shares(d.world, d.offers, r, d.turn, f, NATION as i32, (g, coins))
    });
    assert!(sold > 0);
    assert_eq!(count(&sim, fac(f)), 100);
    assert_eq!(outside(&sim, f), 10);
}

#[test]
fn venture_capital_raising_issues_shares() {
    let mut sim = world();
    let v = venture(&sim);
    fill_funds(&mut sim, 1_000_000);
    sim.context_mut()
        .world
        .get_mut::<VentureTable>()
        .player_shares[v] = 20;
    let want = sim.context().services.database.config.venture_capital;
    let raised = desk(&mut sim, |d| d.paid_issue_venture(v, want));
    assert!(raised > 0);
    assert!(count(&sim, ven(v)) > 100);
    assert_eq!(sim.world().get::<VentureTable>().player_shares[v], 20);
    assert_eq!(venture_funds(&sim, v) + 100, count(&sim, ven(v)));
    settled(&sim, "after the venture's issue");
}

#[test]
fn venture_payout_goes_by_shares_outstanding() {
    let mut sim = world();
    let v = venture(&sim);
    sim.context_mut()
        .world
        .get_mut::<VentureTable>()
        .player_shares[v] = 20;
    sim.context_mut()
        .world
        .get_mut::<ShareCapital>()
        .venture_shares[v] = 200;
    let ventures = sim.context_mut().world.get_mut::<VentureTable>();
    ventures.cash[v] += 2_000;
    issue(&mut sim, 2_000);
    let coins = player_income(&sim);
    let nation = NATION as i32;
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<fes_sim::world::NodeTable>(),
        banks: ctx.services.get::<fes_sim::world::NodeBanks>(),
    };
    let offers = &mut fes_sim::agents::credit::BondOffers::default();
    pay_out_venture(&mut ctx.world, (offers, r, 0), nation, v, 2_000);
    assert_eq!(player_income(&sim) - coins, 200);
    assert_conserved(&sim, "after the payout");
}

#[test]
fn bonus_issue_keeps_every_part_and_the_total_value() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, PLAYER_HOLDER, 10);
    hand(&mut sim, f, households(), 20);
    let before = fundamental(&sim, f);
    sim.context_mut()
        .world
        .get_mut::<ShareCapital>()
        .facility_reference[f] = before / 10;
    desk(&mut sim, |d| d.regroup_due());
    assert_eq!(count(&sim, fac(f)), 1_000);
    assert_eq!(held(&sim, f, PLAYER_HOLDER), 100);
    assert_eq!(held(&sim, f, households()), 200);
    assert!((fundamental(&sim, f) * 10 - before).abs() <= 10);
    settled(&sim, "after the bonus issue");
}

#[test]
fn consolidation_keeps_every_part_and_pays_remainders() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, PLAYER_HOLDER, 25);
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 1_000_000);
    let paid = 5 * fundamental(&sim, f);
    let coins = player_income(&sim);
    let owned = Holding::Facility(f as i32);
    let income = sim.context_mut().world.get_mut::<ShareIncome>();
    income.opened(owned, 2_500);
    assert!(desk(&mut sim, |d| d.consolidate(fac(f), 10)));
    // The five shares settled in coins are closed at their cost; the rest keeps its own.
    let income = sim.world().get::<ShareIncome>();
    assert_eq!(income.year_income[NATION], paid - 500);
    assert_eq!(income.cost, [2_000]);
    assert_eq!(held(&sim, f, PLAYER_HOLDER), 2);
    assert_eq!(player_income(&sim) - coins, paid);
    assert_eq!(count(&sim, fac(f)), 9);
    settled(&sim, "after the consolidation");
}

#[test]
fn consolidation_waits_when_a_remainder_cannot_be_paid() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, PLAYER_HOLDER, 25);
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 0);
    assert!(!desk(&mut sim, |d| d.consolidate(fac(f), 10)));
    assert_eq!(held(&sim, f, PLAYER_HOLDER), 25);
    assert_eq!(count(&sim, fac(f)), 100);
}

#[test]
fn short_positions_follow_a_bonus_issue_and_a_consolidation() {
    let mut sim = world();
    let f = company(&sim);
    short(&mut sim, f, 15, 1_500);
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 1_000_000);
    desk(&mut sim, |d| d.bonus_issue(fac(f), 10));
    assert_eq!(shorted(&sim, f), 150);
    assert_eq!(held(&sim, f, households()), 150);
    assert!(desk(&mut sim, |d| d.consolidate(fac(f), 10)));
    assert_eq!(shorted(&sim, f), 15);
    let shorts = sim.world().get::<ShortTable>();
    assert_eq!(
        shorts.proceeds[shorts.find(PLAYER_HOLDER, false, f as i32).unwrap()],
        1_500
    );
    settled(&sim, "after the regrouping");
}

/// C5: the paid remainder leaves with its part of the proceeds; a short at zero leaves no row.
#[test]
fn consolidation_closes_the_short_remainder_with_its_proceeds() {
    let mut sim = world();
    let f = company(&sim);
    give_deposit(&mut sim, 1_000_000);
    short(&mut sim, f, 15, 1_500);
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 1_000_000);
    assert!(desk(&mut sim, |d| d.consolidate(fac(f), 10)));
    let row = |sim: &Simulation| {
        let shorts = sim.world().get::<ShortTable>();
        shorts
            .find(PLAYER_HOLDER, false, f as i32)
            .map(|r| (shorts.shares[r], shorts.proceeds[r]))
    };
    assert_eq!(row(&sim), Some((1, 1_000)));
    assert!(desk(&mut sim, |d| d.consolidate(fac(f), 10)));
    assert_eq!(row(&sim), None, "no row at zero");
    settled(&sim, "after the regroupings");
}

/// DEC-152 S3 (Review Focus 5): the player and a fund are short of one share. A regrouping moves
/// each row by the same ratio, and a write-off closes both.
#[test]
fn the_players_and_a_funds_short_follow_every_change_of_the_count() {
    let mut sim = world();
    let f = company(&sim);
    let bank = banks(&sim)[1];
    let fund = fund_holder(bank);
    fill_funds(&mut sim, 1_000_000);
    give_deposit(&mut sim, 1_000_000);
    short(&mut sim, f, 10, 1_000);
    hand(&mut sim, f, households(), 20);
    let shorts = sim.context_mut().world.get_mut::<ShortTable>();
    shorts.add(fund, false, f as i32, bank, 20);
    let rows = |sim: &Simulation| {
        let shorts = sim.world().get::<ShortTable>();
        [PLAYER_HOLDER, fund].map(|seller| shorts.held(seller, false, f as i32))
    };
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 1_000_000);
    desk(&mut sim, |d| d.bonus_issue(fac(f), 10));
    assert_eq!(rows(&sim), [100, 200]);
    assert!(desk(&mut sim, |d| d.consolidate(fac(f), 10)));
    assert_eq!(rows(&sim), [10, 20]);
    settled(&sim, "after the regrouping");
    write_off(&mut sim, f, 0);
    assert_eq!(rows(&sim), [0, 0]);
    settled(&sim, "after the write-off");
}

#[test]
fn lent_share_limit_scales_with_the_count() {
    let mut sim = world();
    let f = company(&sim);
    let config = Arc::clone(&sim.context().services.database);
    let limit = |sim: &Simulation| lent_share_limit(sim.world(), &config.config, fac(f));
    assert_eq!(limit(&sim), i64::from(config.config.short_max_lent_shares));
    desk(&mut sim, |d| d.bonus_issue(fac(f), 10));
    assert_eq!(
        limit(&sim),
        10 * i64::from(config.config.short_max_lent_shares)
    );
}

#[test]
fn facility_buy_back_cancels_and_raises_the_other_parts() {
    let mut sim = world();
    let r = refs(&sim);
    let f = (0..)
        .map(|n| facility(&sim, n) as usize)
        .find(|&f| {
            let facilities = sim.world().get::<FacilityTable>();
            facilities.group[f] >= 0
                && facilities.owner[f] == OWNER_NPC
                && working_cash_need(sim.world(), r, f) > 0
        })
        .expect("a facility that asks for working cash");
    hand(&mut sim, f, households(), 30);
    hand(&mut sim, f, PLAYER_HOLDER, 10);
    let need = working_cash_need(sim.world(), refs(&sim), f);
    let coins = 10 * need + 100 * price(&sim, f);
    facility_cash(&mut sim, f, coins);
    let coins = sim.world().get::<FacilityTable>().cash[f];
    desk(&mut sim, |d| d.buy_back_facilities());
    let bought = 30 - held(&sim, f, households());
    assert!(bought > 0);
    assert_eq!(count(&sim, fac(f)), 100 - bought);
    assert_eq!(held(&sim, f, PLAYER_HOLDER), 10);
    assert!(sim.world().get::<FacilityTable>().cash[f] < coins);
    settled(&sim, "after the buy-back");
}

#[test]
fn venture_never_buys_back() {
    let mut sim = world();
    let v = venture(&sim);
    sim.context_mut().world.get_mut::<VentureTable>().cash[v] += 100_000_000;
    issue(&mut sim, 100_000_000);
    desk(&mut sim, |d| d.buy_back_facilities());
    assert_eq!(count(&sim, ven(v)), 100);
}

#[test]
fn auction_residual_goes_to_every_holder_by_share() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, households(), 30);
    hand(&mut sim, f, PLAYER_HOLDER, 10);
    let g = Account::Group(group_of(&sim, f));
    let (group, player) = (cash(&sim, g), player_income(&sim));
    let homes: i64 = nation_households(&sim);
    write_off(&mut sim, f, 1_000);
    assert_eq!(cash(&sim, g) - group, 600);
    assert_eq!(player_income(&sim) - player, 100);
    assert_eq!(nation_households(&sim) - homes, 300);
    settled(&sim, "after the residual");
}

fn nation_households(sim: &Simulation) -> i64 {
    let nodes = sim
        .world()
        .get::<fes_sim::agents::PurseState>()
        .nation_nodes[NATION]
        .clone();
    nodes
        .iter()
        .map(|&n| cash(sim, Account::Households(n)))
        .sum()
}

#[test]
fn residual_remainder_goes_to_the_largest_holder() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, households(), 30);
    hand(&mut sim, f, PLAYER_HOLDER, 10);
    let g = Account::Group(group_of(&sim, f));
    let group = cash(&sim, g);
    write_off(&mut sim, f, 1_003);
    assert_eq!(cash(&sim, g) - group, 603);
}

#[test]
fn residual_remainder_goes_to_the_lowest_holder_id_on_a_tie() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, households(), 35);
    hand(&mut sim, f, PLAYER_HOLDER, 35);
    let player = player_income(&sim);
    write_off(&mut sim, f, 1_003);
    assert_eq!(
        player_income(&sim) - player,
        353,
        "PLAYER_HOLDER is the lowest id"
    );
}

/// Gives the player an open right in `issuer` of `count` shares at `price`.
fn open_right(sim: &mut Simulation, issuer: ShareIssuer, count: i64, price: i64) {
    let (issuer_kind, id) = issuer.code();
    let turn = sim.context().clock().turn;
    sim.context_mut()
        .world
        .get_mut::<ShareCapital>()
        .rights
        .push(IssueRight {
            issuer_kind,
            issuer: id,
            count,
            price: Fx::from_int(price),
            lapses_turn: turn + 1,
        });
}

#[test]
fn consolidation_scales_an_open_right() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, PLAYER_HOLDER, 20);
    open_right(&mut sim, fac(f), 100, 7);
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 1_000_000);
    assert!(desk(&mut sim, |d| d.consolidate(fac(f), 10)));
    let right = *capital(&sim).right(fac(f)).expect("the right");
    assert_eq!((right.count, right.price), (10, Fx::from_int(70)));
}

#[test]
fn bonus_issue_that_would_pass_the_count_type_waits() {
    let mut sim = world();
    let f = company(&sim);
    let big = i32::MAX / 5;
    sim.context_mut()
        .world
        .get_mut::<ShareCapital>()
        .facility_shares[f] = big;
    desk(&mut sim, |d| d.bonus_issue(fac(f), 10));
    assert_eq!(count(&sim, fac(f)), i64::from(big));
}

#[test]
fn records_older_than_the_filings_kept_are_dropped() {
    let mut sim = world();
    let f = company(&sim);
    let old = ShareChangeRecord {
        turn: -5 * fes_sim::clock::WEEKS_PER_QUARTER,
        ..ShareChangeRecord::default()
    };
    let kept = ShareChangeRecord {
        turn: 1 - 5 * fes_sim::clock::WEEKS_PER_QUARTER,
        ..ShareChangeRecord::default()
    };
    sim.context_mut()
        .world
        .get_mut::<ShareCapital>()
        .records
        .extend([old, kept]);
    hand(&mut sim, f, PLAYER_HOLDER, 10);
    sim.context_mut()
        .world
        .get_mut::<ShareCapital>()
        .facility_reference[f] = fundamental(&sim, f) / 10;
    desk(&mut sim, |d| d.regroup_due());
    let records = &capital(&sim).records;
    assert!(
        !records.contains(&old),
        "four quarters and the open one are kept"
    );
    assert!(records.contains(&kept));
}

#[test]
fn every_share_is_cancelled_and_the_buyer_holds_the_new_ones() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, households(), 30);
    hand(&mut sim, f, PLAYER_HOLDER, 10);
    changes(&mut sim);
    let record = write_off(&mut sim, f, 1_000);
    assert_eq!(outside(&sim, f), 0);
    assert_eq!(count(&sim, fac(f)), 100);
    assert_eq!(record.change, ShareChange::WriteOff as u8);
    assert_eq!(record.shares, -100);
    assert_eq!(capital(&sim).facility_reference[f], fundamental(&sim, f));
    let events = changes(&mut sim);
    assert!(events
        .iter()
        .any(|e| e.change == ShareChange::WriteOff as u8 && e.count == -100));
}

#[test]
fn players_bankrupt_facility_is_auctioned_and_pays_its_residual() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, PLAYER_HOLDER, 10);
    sim.context_mut().world.get_mut::<FacilityTable>().owner[f] = OWNER_PLAYER;
    facility_cash(&mut sim, f, 0);
    let family_cash = 100 * asking_price(sim.world(), refs(&sim), f);
    let node = sim.world().get::<FacilityTable>().node[f];
    let family = fes_sim::agents::money_ledger::family_at_node(sim.world(), node);
    assert!(family >= 0, "a family at the node");
    group_cash(&mut sim, family, family_cash);
    go_bankrupt(sim.context_mut(), f);
    assert_eq!(sim.world().get::<FacilityTable>().owner[f], OWNER_BANK);
    let auctions = sim.world().get::<AuctionTable>();
    let a = (0..auctions.count())
        .find(|&a| auctions.facility[a] == f as i32)
        .expect("an auction");
    assert_eq!(auctions.for_player_loan[a], 0);
    let turn = turn(&sim);
    sim.context_mut()
        .world
        .get_mut::<AuctionTable>()
        .closes_turn[a] = turn;
    changes(&mut sim);
    settled(&sim, "before the auction");
    let ctx = sim.context_mut();
    ctx.clock_mut().advance();
    fes_sim::agents::bank_system::BankSystem
        .execute(ctx)
        .expect("banks");
    let off = changes(&mut sim)
        .into_iter()
        .find(|e| e.issuer_kind == 1 && e.issuer == f as i32 && e.change == 5)
        .expect("a write-off");
    assert!(off.player_coins > 0);
    assert_eq!(held(&sim, f, PLAYER_HOLDER), 0);
    settled(&sim, "after the auction");
}

#[test]
fn groups_refill_is_a_paid_issue_to_the_group() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, households(), 30);
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 100_000_000);
    let coins = 50 * fundamental(&sim, f);
    assert!(desk(&mut sim, |d| d.refill_as_paid_issue(f, g, coins)));
    assert!(count(&sim, fac(f)) > 100);
    assert_eq!(held(&sim, f, households()), 30);
    assert!(own(&sim, f) > 70);
    let last = capital(&sim).records.last().copied().expect("a record");
    assert_eq!(last.change, ShareChange::PaidIssue as u8);
    assert_eq!(last.coins, coins);
    settled(&sim, "after the refill");
}

/// A company due for a consolidation whose households get five shares paid: their coins.
fn due_for_consolidation(sim: &mut Simulation) -> (usize, i32, i64) {
    let f = company(sim);
    hand(sim, f, households(), 25);
    facility_cash(sim, f, 0);
    let price = fundamental(sim, f);
    let capital = sim.context_mut().world.get_mut::<ShareCapital>();
    capital.facility_reference[f] = price * 10;
    (f, group_of(sim, f), 5 * price)
}

#[test]
fn a_consolidation_that_takes_the_refill_leaves_none() {
    let mut sim = world();
    let (f, g, remainders) = due_for_consolidation(&mut sim);
    group_cash(&mut sim, g, remainders);
    assert!(!desk(&mut sim, |d| d.refill_as_paid_issue(f, g, remainders)));
    assert_eq!(sim.world().get::<GroupTable>().cash[g as usize], 0);
    assert_eq!(sim.world().get::<FacilityTable>().cash[f], 0);
    assert_eq!((count(&sim, fac(f)), held(&sim, f, households())), (9, 2));
    settled(&sim, "after the refused refill");
}

#[test]
fn a_bankruptcy_counts_the_group_after_the_consolidation() {
    for (short, owner) in [(0, OWNER_NPC), (1, OWNER_BANK)] {
        let mut sim = world();
        let (f, g, remainders) = due_for_consolidation(&mut sim);
        let config = &sim.context().services.database;
        let tier = config.facilities[sim.world().get::<FacilityTable>().def_index[f] as usize].tier;
        let start = config.config.facility_start_cash[tier as usize];
        group_cash(&mut sim, g, start + remainders - short);
        changes(&mut sim);
        go_bankrupt(sim.context_mut(), f);
        let facilities = sim.world().get::<FacilityTable>();
        let refill = if short == 0 { start } else { 0 };
        assert_eq!((facilities.owner[f], facilities.cash[f]), (owner, refill));
        let left = sim.world().get::<GroupTable>().cash[g as usize];
        assert_eq!(left, start - short - refill);
        let auctioned = sim.world().get::<AuctionTable>().facility == [f as i32];
        assert_eq!(auctioned, short > 0);
        let done = changes(&mut sim);
        let merged = |e: &&ShareCountChanged| e.change == ShareChange::Consolidation as u8;
        assert_eq!(done.iter().filter(merged).count(), 1, "{done:?}");
        settled(&sim, "after the bankruptcy");
    }
}

/// A residual of 12 a share on 100 shares, the price before 80, 10 shares sold short for `sold`.
fn short_write_off(sim: &mut Simulation, sold: i64) -> (usize, ShareChangeRecord) {
    let f = company(sim);
    short(sim, f, 10, sold);
    give_deposit(sim, 10_000);
    sim.context_mut()
        .world
        .get_mut::<ShareCapital>()
        .bankruptcy_price[f] = 80;
    (f, write_off(sim, f, 1_200))
}

#[test]
fn short_closes_at_the_residual_and_gains_what_its_holders_lose() {
    let mut sim = world();
    let homes = nation_households(&sim);
    let (f, record) = short_write_off(&mut sim, 800);
    assert_eq!(shorted(&sim, f), 0);
    assert_eq!(margin_deposit(&sim), 10_000 - 120);
    assert_eq!(nation_households(&sim) - homes, 120);
    assert_eq!(record.short_shares, 10);
    assert_eq!(record.short_gain, 680);
    assert_eq!(record.holders_loss, 68 * 110);
    assert_eq!(record.price_before, 80);
    assert_eq!(record.residual, 1_200);
}

#[test]
fn write_off_conserves_coins() {
    let mut sim = world();
    short_write_off(&mut sim, 800);
    settled(&sim, "after the write-off");
}

/// A dividend of 1,000 a week on `f`, 10 of its shares sold short, the deposit `deposit`.
fn short_dividend(sim: &mut Simulation, deposit: i64) -> (i32, i64) {
    let f = company(sim);
    short(sim, f, 10, 800);
    give_deposit(sim, deposit);
    pay_dividend(sim, f)
}

/// A dividend of 1,000 a week on `f`, the group's cash at 1,000,000.
fn pay_dividend(sim: &mut Simulation, f: usize) -> (i32, i64) {
    let g = group_of(sim, f);
    group_cash(sim, g, 1_000_000);
    let week = 1_000;
    let books = sim.context_mut().world.get_mut::<IncomeTaxState>();
    if books.facility_dividends.len() <= f {
        books.facility_dividends.resize(f + 1, 0);
    }
    let before = [(f, sim.world().get::<IncomeTaxState>().facility_dividends[f])];
    sim.context_mut()
        .world
        .get_mut::<IncomeTaxState>()
        .facility_dividends[f] += week;
    let group = cash(sim, Account::Group(g));
    let ctx = sim.context_mut();
    let db = Arc::clone(&ctx.services.database);
    let nodes = ctx.services.get::<NodeTable>().clone();
    let banks = ctx.services.get::<NodeBanks>().clone();
    let offers = (&mut fes_sim::agents::credit::BondOffers::default(), 0);
    pay_holders(&mut ctx.world, &nodes, &banks, &db, &before, offers);
    (g, group)
}

/// What a group pays its outside holders is not its own to pass on; what it holds itself is.
#[test]
fn a_group_passes_on_a_share_of_the_dividends_it_keeps() {
    let mut sim = build_sample(&[
        "groups.payout_permille,800",
        "state.facility_levy_permille,800",
    ]);
    let of_state = |&f: &usize| {
        let (g, world) = (group_of(&sim, f), sim.world());
        g >= 0
            && world.get::<GroupTable>().kind[g as usize] == KIND_STATE_ENTERPRISE
            && world.get::<FacilityTable>().owner[f] == OWNER_NPC
    };
    let state = (0..).map(|n| facility(&sim, n) as usize).find(of_state);
    let owned = [company(&sim), state.expect("a state enterprise")];
    let bank = banks(&sim)[1];
    for f in owned {
        let g = group_of(&sim, f);
        hand(&mut sim, f, fund_holder(bank), 49);
        hand(&mut sim, f, g, 10);
        facility_cash(&mut sim, f, 100_000_000);
    }
    sim.context_mut().world.journal.clear();
    ProductionSystem.execute(sim.context_mut()).unwrap();
    let records = sim.world().journal.records().iter();
    let dividends: Vec<_> = records
        .filter(|r| r.kind == TransferKind::Dividend)
        .collect();
    for f in owned {
        let g = Account::Group(group_of(&sim, f));
        let received: i64 = dividends
            .iter()
            .filter(|r| r.payee == g)
            .map(|r| r.amount)
            .sum();
        let mut paid = dividends.iter().filter(|r| r.payer == g);
        let (held, passed) = (paid.next().expect("holders"), paid.next().expect("a share"));
        assert!(paid.next().is_none());
        assert_eq!(held.payee, Account::BankFund(bank));
        let kept = received - held.amount;
        let passed = passed.amount;
        assert!(
            held.amount > 0 && passed <= kept,
            "{g:?} keeps {kept} of {received} and passes on {passed}"
        );
        assert_eq!(passed, Fx::from_permille(800).mul_int(kept), "{g:?}");
    }
    settled(&sim, "after the dividends");
}

fn player_loan(sim: &Simulation, bank: i32) -> i64 {
    let loans = sim.world().get::<LoanTable>();
    (0..loans.count())
        .filter(|&l| loans.lender[l] == bank)
        .map(|l| loans.balance[l])
        .sum()
}

/// C3: a fund short of coins sells its holdings before it pays the dividend on its short.
#[test]
fn a_fund_sells_holdings_to_pay_the_dividend_on_its_short() {
    let mut sim = world();
    let f = company(&sim);
    let other = (0..)
        .map(|n| facility(&sim, n) as usize)
        .find(|&x| x != f && group_of(&sim, x) >= 0 && group_of(&sim, x) != group_of(&sim, f))
        .expect("another company");
    let bank = banks(&sim)[1];
    let fund = fund_holder(bank);
    hand(&mut sim, f, households(), 10);
    let shorts = sim.context_mut().world.get_mut::<ShortTable>();
    shorts.add(fund, false, f as i32, bank, 10);
    hand(&mut sim, other, fund, 20);
    let g = group_of(&sim, other);
    group_cash(&mut sim, g, 1_000_000);
    let had = cash(&sim, Account::BankFund(bank));
    sim.context_mut().world.get_mut::<FundTable>().coins[bank as usize] = 0;
    issue(&mut sim, -had);
    let mark = sim.world().journal.records().len();
    pay_dividend(&mut sim, f);
    assert!(held(&sim, other, fund) < 20, "the fund sold shares");
    let paid: i64 = sim.world().journal.records()[mark..]
        .iter()
        .filter(|t| t.payer == Account::BankFund(bank) && matches!(t.payee, Account::Households(_)))
        .map(|t| t.amount)
        .sum();
    assert_eq!(paid, 100, "the dividend on 10 of 100 shares");
    settled(&sim, "after the fund's dividend");
}

#[test]
fn dividend_on_shares_sold_short_is_paid_by_the_short_seller() {
    let mut sim = world();
    let (g, group) = short_dividend(&mut sim, 10_000);
    assert_eq!(
        cash(&sim, Account::Group(g)),
        group,
        "the owner pays nothing on them"
    );
    assert_eq!(margin_deposit(&sim), 10_000 - 100);
    assert_conserved(&sim, "after the dividend");
}

#[test]
fn dividend_the_deposit_lacks_is_lent_to_the_player() {
    let mut sim = world();
    let bank = banks(&sim)[0];
    let lender = LenderId::bank(bank).0;
    let reserve = cash(&sim, Account::BankReserve(NATION as i32));
    let capital = cash(&sim, Account::Group(bank));
    let loan = player_loan(&sim, lender);
    let homes = nation_households(&sim);
    short_dividend(&mut sim, 0);
    let lent = player_loan(&sim, lender) - loan;
    assert_eq!(
        lent, 100,
        "the player owes the dividend on 10 of 100 shares"
    );
    // Change B: the margin bank lends it from its capital, the state nothing.
    assert_eq!(capital - cash(&sim, Account::Group(bank)), lent);
    assert_eq!(cash(&sim, Account::BankReserve(NATION as i32)), reserve);
    assert!(
        nation_households(&sim) - homes >= lent,
        "the households are paid"
    );
    assert_conserved(&sim, "after the dividend");
}

#[test]
fn share_price_takes_the_facilitys_loans_off() {
    let mut sim = world();
    let f = company(&sim);
    let asking = asking_price(sim.world(), refs(&sim), f);
    let loan = asking / 3;
    let lender = LenderId::bank(banks(&sim)[1]).0;
    let loans = sim.context_mut().world.get_mut::<NpcLoanTable>();
    loans.add(f as i32, lender, loan, 0);
    assert_eq!(facility_debt(sim.world(), f), loan);
    assert_eq!(
        fundamental(&sim, f),
        ((asking - loan) / 100).max(LEAST_SHARE_PRICE)
    );
    let last = sim.world().get::<NpcLoanTable>().count() - 1;
    sim.context_mut().world.get_mut::<NpcLoanTable>().balance[last] = asking * 2;
    assert_eq!(fundamental(&sim, f), LEAST_SHARE_PRICE);
}

#[test]
fn player_may_take_up_their_part_of_a_paid_issue() {
    let mut sim = world();
    let f = company(&sim);
    fill_funds(&mut sim, 1_000_000);
    hand(&mut sim, f, PLAYER_HOLDER, 20);
    let coins = 10 * price(&sim, f);
    desk(&mut sim, |d| {
        d.paid_issue_facility(f, (Account::Facility(f as i32), coins))
    });
    let right = *capital(&sim).right(fac(f)).expect("a right");
    assert_eq!(right.count, 2);
    assert_eq!(count(&sim, fac(f)), 108);
    give_coins(&mut sim, 1_000_000);
    player_at_branch(&mut sim, NATION);
    let take = TakeUpRight {
        issuer_kind: 1,
        issuer: f as i32,
        count: 2,
    };
    assert_eq!(take.validate(sim.context()), CommandResult::Ok);
    take.apply(sim.context_mut());
    assert_eq!(count(&sim, fac(f)), 110);
    assert_eq!(held(&sim, f, PLAYER_HOLDER), 22);
    assert!(capital(&sim).right(fac(f)).is_none());
    settled(&sim, "after taking the right up");
}

#[test]
fn right_not_taken_up_goes_to_the_funds_next_week() {
    let mut sim = world();
    let f = company(&sim);
    fill_funds(&mut sim, 1_000_000);
    hand(&mut sim, f, PLAYER_HOLDER, 20);
    let coins = 10 * price(&sim, f);
    desk(&mut sim, |d| {
        d.paid_issue_facility(f, (Account::Facility(f as i32), coins))
    });
    sim.step().expect("step");
    fill_funds(&mut sim, 1_000_000);
    sim.step().expect("step");
    assert!(capital(&sim).right(fac(f)).is_none());
    let funds: i64 = banks(&sim)
        .iter()
        .map(|&b| held(&sim, f, fund_holder(b)))
        .sum();
    assert!(funds >= 10, "{funds}");
    assert_eq!(held(&sim, f, PLAYER_HOLDER), 20);
}

#[test]
fn paid_issue_adds_nothing_to_the_households_row() {
    let mut sim = world();
    let f = company(&sim);
    let v = venture(&sim);
    let [_, trade] = banks(&sim);
    fill_funds(&mut sim, 10_000_000);
    let coins = 10 * price(&sim, f);
    desk(&mut sim, |d| {
        d.paid_issue_facility(f, (Account::Facility(f as i32), coins))
    });
    assert_eq!(held(&sim, f, households()), 0);
    let want = sim.context().services.database.config.venture_capital;
    desk(&mut sim, |d| d.paid_issue_venture(v, want));
    assert_eq!(venture_funds(&sim, v) + 100, count(&sim, ven(v)));
    let homes = sim
        .world()
        .get::<BankShareTable>()
        .held(trade, households());
    let price =
        fes_sim::agents::private_banks::shares::fundamental_price(sim.world(), refs(&sim), trade);
    desk(&mut sim, |d| d.issue_shares(trade, 100, price));
    assert_eq!(
        sim.world()
            .get::<BankShareTable>()
            .held(trade, households()),
        homes
    );
}

#[test]
fn bank_paid_issue_gives_the_player_a_right() {
    let mut sim = world();
    let [_, trade] = banks(&sim);
    fill_funds(&mut sim, 10_000_000);
    let table = sim.context_mut().world.get_mut::<BankShareTable>();
    table.add(trade, households(), -1_200);
    table.add(trade, PLAYER_HOLDER, 1_200);
    let price =
        fes_sim::agents::private_banks::shares::fundamental_price(sim.world(), refs(&sim), trade);
    desk(&mut sim, |d| d.issue_shares(trade, 2_000, price));
    let right = capital(&sim)
        .right(ShareIssuer::Bank(trade))
        .expect("a right");
    assert_eq!(right.count, 240);
    let first = *right;
    desk(&mut sim, |d| d.issue_shares(trade, 1_000, price));
    let banks = fes_sim::views::private_banks(sim.context()).banks;
    let player = &banks.iter().find(|b| b.bank == trade).unwrap().player;
    assert_eq!(
        (player.right, player.right_price),
        (first.count, first.price)
    );
    assert_eq!(player.rights.len(), 2);
    assert_eq!(
        player.rights[0],
        (first.count, first.price, first.lapses_turn)
    );
}

#[test]
fn short_record_gives_the_realised_gain() {
    let mut sim = world();
    let (_, record) = short_write_off(&mut sim, 950);
    assert_eq!(record.short_realised, 830);
}

/// The nation's margin market holds only 40 shares of a company, its households have no coins,
/// and its debt is what that collateral allowed; returns the written-off debt after a week, the
/// company's shares cancelled first when `cancel`.
fn margin_week(cancel: bool) -> (i64, bool) {
    let mut sim = world();
    let f = company(&sim);
    let table = sim.world().get::<ShareTable>();
    let held: Vec<(i32, i32)> = (0..table.count())
        .filter(|&r| table.holder[r] == households())
        .map(|r| (table.facility[r], table.count[r]))
        .collect();
    for (facility, n) in held {
        hand(&mut sim, facility as usize, households(), -n);
    }
    hand(&mut sim, f, households(), 40);
    let nodes = sim
        .world()
        .get::<fes_sim::agents::PurseState>()
        .nation_nodes[NATION]
        .clone();
    let homes = nation_households(&sim);
    for n in nodes {
        sim.context_mut()
            .world
            .get_mut::<fes_sim::economy::HouseholdCash>()
            .cash[n as usize] = 0;
    }
    issue(&mut sim, -homes);
    let config = &sim.context().services.database.config;
    let debt = config.loan_to_value.mul_int(40 * fundamental(&sim, f));
    let markets = sim.context_mut().world.get_mut::<AssetMarkets>();
    markets.debt_by_bank[NATION] = [0, debt];
    markets.debt[NATION] = debt;
    if cancel {
        write_off(&mut sim, f, 1_000);
    }
    let written = sim.world().get::<AssetMarkets>().written_off[NATION];
    sim.step().expect("step");
    let [postal, trade] = banks(&sim);
    let named = sim.world().journal.accruals().iter().any(|a| {
        a.kind == fes_sim::stats::TransferKind::WriteOff
            && (a.payer == Account::Group(trade) || a.payer == Account::Group(postal))
    });
    (
        sim.world().get::<AssetMarkets>().written_off[NATION] - written,
        named,
    )
}

/// K9b is today's margin call: the cancelled shares leave the collateral, and what the households
/// cannot pay is written off against the lender, named.
#[test]
fn uncollected_margin_debt_is_written_off_against_the_lender() {
    assert_eq!(
        margin_week(false),
        (0, false),
        "the collateral covers the debt"
    );
    let (written, named) = margin_week(true);
    assert!(written > 0, "the debt lost its collateral");
    assert!(named, "the lender is named");
}

#[test]
fn filing_lists_the_write_off_with_residual_loss_and_short_gain() {
    let mut sim = world();
    let (f, record) = short_write_off(&mut sim, 800);
    let g = group_of(&sim, f);
    let turn = turn(&sim);
    let listed = quarterly_share_changes(sim.world(), g, turn);
    assert!(listed.contains(&record));
    assert!(listed.iter().all(|r| r.group == g));
}

#[test]
fn group_publishes_for_four_quarters_after_a_write_off() {
    let mut sim = world();
    let f = company(&sim);
    let g = group_of(&sim, f);
    write_off(&mut sim, f, 1_000);
    assert_eq!(outside(&sim, f), 0);
    assert!(must_disclose(sim.world(), g as usize));
    let record = capital(&sim).records.last().copied().unwrap();
    let records = &mut sim.context_mut().world.get_mut::<ShareCapital>().records;
    records.last_mut().unwrap().turn = record.turn - 4 * 13 - 1;
    assert_eq!(
        must_disclose(sim.world(), g as usize),
        has_other_reason(&sim, g)
    );
}

/// Whether the group publishes for a reason other than a write-off: shares out or bonds.
fn has_other_reason(sim: &Simulation, g: i32) -> bool {
    let facilities = sim.world().get::<FacilityTable>();
    let shares = sim.world().get::<ShareTable>();
    let bonds = sim.world().get::<fes_sim::agents::BondTable>();
    (0..shares.count()).any(|r| facilities.group[shares.facility[r] as usize] == g)
        || (0..bonds.count()).any(|b| bonds.issuer[b] == g && bonds.face[b] > 0)
}

#[test]
fn balance_shows_the_outside_holders_part() {
    let mut sim = world();
    let f = company(&sim);
    hand(&mut sim, f, households(), 30);
    short(&mut sim, f, 10, 800);
    let g = group_of(&sim, f);
    let expected: i64 = {
        let facilities = sim.world().get::<FacilityTable>();
        (0..facilities.count())
            .filter(|&x| facilities.group[x] == g)
            .map(|x| (outside(&sim, x) - shorted(&sim, x)) * fundamental(&sim, x))
            .sum()
    };
    assert!(expected >= 30 * fundamental(&sim, f));
    assert_eq!(outside_equity(sim.world(), refs(&sim), g), expected);
}

/// Seed 1 on the shipped data, as the plan names it.
#[test]
fn shares_identity_holds_for_two_years() {
    let mut sim = common::build(&FileDataSource::new(common::data_dir()), 1);
    for _ in 0..104 {
        sim.step().expect("step");
        settled(&sim, "every turn");
    }
}

#[test]
fn holding_view_gives_outstanding_and_this_years_change() {
    let mut sim = world();
    let f = company(&sim);
    fill_funds(&mut sim, 1_000_000);
    hand(&mut sim, f, PLAYER_HOLDER, 20);
    let coins = 10 * price(&sim, f);
    desk(&mut sim, |d| {
        d.paid_issue_facility(f, (Account::Facility(f as i32), coins))
    });
    let view = shares(sim.context());
    let holding = view
        .shares
        .iter()
        .find(|h| h.asset == f as i32)
        .expect("the holding");
    assert_eq!(holding.outstanding, 108);
    assert_eq!(holding.change, ShareChange::PaidIssue as u8);
    assert_eq!(holding.right, 2);
    assert!(holding.right_price.raw() > 0);
}

#[test]
fn a_paid_issue_is_sold_to_the_funds_only() {
    let mut sim = world();
    let f = company(&sim);
    let [postal, trade] = banks(&sim);
    set_capital(&mut sim, postal, 5_000_000);
    set_capital(&mut sim, trade, 5_000_000);
    let coins = 10 * price(&sim, f);
    let raised = desk(&mut sim, |d| {
        d.paid_issue_facility(f, (Account::Facility(f as i32), coins))
    });
    assert_eq!(
        raised, 0,
        "the funds hold no coins, and the banks do not buy"
    );
    assert_eq!(held(&sim, f, postal) + held(&sim, f, trade), 0);
    settled(&sim, "after the issue");
}

#[test]
fn a_later_issue_keeps_the_earlier_right_for_its_term() {
    let mut sim = world();
    let f = company(&sim);
    fill_funds(&mut sim, 1_000_000);
    hand(&mut sim, f, PLAYER_HOLDER, 20);
    let coins = 10 * price(&sim, f);
    let issue = |sim: &mut Simulation| {
        desk(sim, |d| {
            d.paid_issue_facility(f, (Account::Facility(f as i32), coins))
        })
    };
    issue(&mut sim);
    let first = *capital(&sim).right(fac(f)).expect("a right");
    sim.step().expect("step");
    issue(&mut sim);
    let open: Vec<IssueRight> = capital(&sim).rights.clone();
    assert_eq!(open.len(), 2, "{open:?}");
    assert_eq!(open[0], first, "the earlier right is not sold early");
    let view = shares(sim.context());
    let holding = view.shares.iter().find(|h| h.asset == f as i32).unwrap();
    assert_eq!(
        (holding.right, holding.right_price),
        (first.count, first.price)
    );
    assert_eq!(
        holding.rights,
        open.iter()
            .map(|r| (r.count, r.price, r.lapses_turn))
            .collect::<Vec<_>>()
    );
    // A right is taken up in the order it lapses.
    give_coins(&mut sim, 1_000_000);
    player_at_branch(&mut sim, NATION);
    let take = TakeUpRight {
        issuer_kind: 1,
        issuer: f as i32,
        count: first.count,
    };
    assert_eq!(take.validate(sim.context()), CommandResult::Ok);
    take.apply(sim.context_mut());
    let left: Vec<IssueRight> = capital(&sim).rights.clone();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0], open[1]);
    settled(&sim, "after taking the first right up");
}

/// A fund holding `long` shares of `f` and short of `short` of them, with no coins.
fn fund_long_and_short(sim: &mut Simulation, f: usize, long: i32, short: i32) -> (i32, i32) {
    let bank = banks(sim)[1];
    let fund = fund_holder(bank);
    hand(sim, f, fund, long);
    fund_short(sim, f, bank, short);
    (bank, fund)
}

/// The fund of `bank` sold `short` shares of `f` short, which the households hold; no coins.
fn fund_short(sim: &mut Simulation, f: usize, bank: i32, short: i32) {
    let fund = fund_holder(bank);
    hand(sim, f, households(), short);
    let shorts = sim.context_mut().world.get_mut::<ShortTable>();
    shorts.add(fund, false, f as i32, bank, short);
    let had = cash(sim, Account::BankFund(bank));
    sim.context_mut().world.get_mut::<FundTable>().coins[bank as usize] = 0;
    issue(sim, -had);
}

/// What the first fund raised for its cost buys none of the bonds the second sells for its own.
#[test]
fn both_funds_raise_their_costs_in_one_consolidation() {
    let mut sim = world();
    let f = company(&sim);
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 1_000_000);
    let cost = 5 * fundamental(&sim, f);
    for bank in banks(&sim) {
        fund_short(&mut sim, f, bank, 5);
        add_state_bond(&mut sim, NATION, fund_holder(bank), 2 * cost);
    }
    // One group has a little more on offer than both must raise.
    let offer = 2 * cost + 200;
    let [Account::Group(buyer)] = savers(&mut sim, 1, offer)[..] else {
        panic!("a group")
    };
    let mut offers = offers_now(&sim);
    offers.houses.fill(0);
    offers.groups.fill(0);
    offers.groups[buyer as usize] = offer;
    *sim.context_mut().services.get_mut::<BondOffers>() = offers;
    let mark = sim.world().journal.records().len();

    assert!(desk(&mut sim, |d| d.consolidate(fac(f), 10)));

    let records = &sim.world().journal.records()[mark..];
    let paid = |payer: Account, payee: fn(&Account) -> bool| -> i64 {
        let rows = records.iter().filter(|r| r.payer == payer);
        let rows = rows.filter(|r| payee(&r.payee));
        rows.map(|r| r.amount).sum()
    };
    for bank in banks(&sim) {
        let fund = Account::BankFund(bank);
        let to_homes = paid(fund, |to| matches!(to, Account::Households(_)));
        assert_eq!(to_homes, cost, "fund of bank {bank}");
        assert_eq!(paid(fund, |to| matches!(to, Account::BankFund(_))), 0);
    }
    settled(&sim, "after both funds sold bonds");
}

/// Rework 2, item 1: a fund long and short in one facility sells for its remainder before the
/// plan is taken; no share is made or lost and the coins hold.
#[test]
fn a_fund_long_and_short_in_one_facility_consolidates_whole() {
    let mut sim = world();
    let f = company(&sim);
    let (_, fund) = fund_long_and_short(&mut sim, f, 15, 5);
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 1_000_000);
    assert!(desk(&mut sim, |d| d.consolidate(fac(f), 10)));
    assert!(held(&sim, f, fund) <= 1, "the fund sold for its remainder");
    settled(&sim, "after the consolidation");
}

/// A sale that could leave every holder below one new share is not begun.
#[test]
fn a_consolidation_that_a_funds_sale_could_undo_sells_nothing() {
    let mut sim = world();
    let f = company(&sim);
    let g = group_of(&sim, f);
    group_cash(&mut sim, g, 1_000_000);
    assert!(desk(&mut sim, |d| d.consolidate(fac(f), 4)));
    let (_, fund) = fund_long_and_short(&mut sim, f, 11, 5);
    hand(&mut sim, f, PLAYER_HOLDER, 5);
    assert_eq!((count(&sim, fac(f)), own(&sim, f)), (25, 9));
    let hash = sim.world_hash();
    assert!(!desk(&mut sim, |d| d.consolidate(fac(f), 10)));
    assert_eq!((held(&sim, f, fund), held(&sim, f, households())), (11, 5));
    assert_eq!(sim.world_hash(), hash);
}

/// Rework 2, item 3: where the nation has no populated households nothing is paid on a short:
/// the player gets no loan and the fund sells nothing.
#[test]
fn nothing_is_paid_on_a_short_where_no_households_live() {
    use fes_sim::economy::HouseholdState;
    let mut sim = world();
    let f = company(&sim);
    let other = (0..)
        .map(|n| facility(&sim, n) as usize)
        .find(|&x| x != f && group_of(&sim, x) >= 0 && group_of(&sim, x) != group_of(&sim, f))
        .expect("another company");
    let (_, fund) = fund_long_and_short(&mut sim, f, 0, 10);
    hand(&mut sim, other, fund, 20);
    short(&mut sim, f, 10, 800);
    give_deposit(&mut sim, 0);
    let towns = sim
        .world()
        .get::<fes_sim::agents::PurseState>()
        .nation_nodes[NATION]
        .clone();
    for node in towns {
        sim.context_mut()
            .world
            .get_mut::<HouseholdState>()
            .population[node as usize] = 0;
    }
    let lender = LenderId::bank(banks(&sim)[0]).0;
    let loan = player_loan(&sim, lender);
    pay_dividend(&mut sim, f);
    assert_eq!(player_loan(&sim, lender), loan, "no loan to the player");
    assert_eq!(held(&sim, other, fund), 20, "the fund sold nothing");
    settled(&sim, "after a dividend no one could take");
}

/// Rework 2, item 4: shares sold short take no listing room; shares really held outside do.
#[test]
fn shares_sold_short_take_no_listing_room() {
    use fes_sim::agents::share_capital::listing_room;
    let mut sim = world();
    let f = company(&sim);
    let config = Arc::clone(&sim.context().services.database);
    let room = |sim: &Simulation| listing_room(sim.world(), &config.config, f);
    let before = room(&sim);
    assert!(before > 10);
    fund_long_and_short(&mut sim, f, 0, 10);
    assert_eq!(room(&sim), before, "the shorted shares are not outside");
    hand(&mut sim, f, households(), 5);
    assert_eq!(room(&sim), before - 5);
}
