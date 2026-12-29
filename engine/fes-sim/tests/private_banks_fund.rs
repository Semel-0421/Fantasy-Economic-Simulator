//! Public funds (Plan 4a Task 9, rules P1–P6, P3a, P3b).
use crate::common;

use common::bank_kit::*;
use common::banks::{assert_full_reserve, player_at_branch};
use common::fiscal::{drain_buyers, without_spare_coins};
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_data::money::FIRST_FUND_UNIT_PRICE;
use fes_sim::agents::asset_prices::households_holder;
use fes_sim::agents::bond_desk::{offered, raise, resale_offered, resell};
use fes_sim::agents::credit::{BondOffers, BondTable};
use fes_sim::agents::private_banks::fund::{
    chosen_fund, fund_holder, fund_value, redeem, subscribe, units_held, FundTable,
};
use fes_sim::agents::purses::PurseState;
use fes_sim::agents::{PlayerState, ShareTable};
use fes_sim::commands::private_bank::{BuyFundUnits, RedeemFundUnits};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::{Command, CommandResult, Simulation};

fn fund_of(sim: &Simulation, bank: i32) -> usize {
    sim.world()
        .get::<FundTable>()
        .of_bank(bank)
        .expect("a fund")
}

fn fund_coins(sim: &Simulation, bank: i32) -> i64 {
    sim.world().get::<FundTable>().coins[bank as usize]
}

// Households buy no security directly after 4a: checked each turn inside
// `private_banks_founding::bank_groups_take_no_part_in_ordinary_group_rules`, which steps the same
// two years.

#[test]
fn existing_direct_holdings_stay() {
    let mut sim = build_sample(&[]);
    let f = facility(&sim, 0);
    let holder = households_holder(NATION as i32);
    sim.context_mut()
        .world
        .get_mut::<ShareTable>()
        .add(f, holder, 50);
    for _ in 0..4 {
        sim.step().expect("step");
    }
    assert_eq!(sim.world().get::<ShareTable>().held(f, holder), 50);
}

#[test]
fn units_are_bought_at_the_value_before_the_weeks_trades() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let fund = fund_of(&sim, postal);
    let savers = savers(&mut sim, 2, 1_000_000);
    let first = with(&mut sim, |w, _| subscribe(w, fund, savers[0], 100_000));
    // The fund gains during the week; the price stays until next week's pricing.
    sim.context_mut().world.get_mut::<BondTable>().add(
        !(NATION as i32),
        fund_holder(postal),
        500_000,
    );
    let second = with(&mut sim, |w, _| subscribe(w, fund, savers[1], 100_000));
    assert_eq!(first, second);
    sim.step().expect("step");
    let price = Fx::from_raw(sim.world().get::<FundTable>().price[fund]);
    assert!(price > FIRST_FUND_UNIT_PRICE, "{price:?}");
}

#[test]
fn redemption_pays_only_coins_the_fund_has() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let fund = fund_of(&sim, postal);
    let saver = savers(&mut sim, 1, 5_000)[0];
    let units = with(&mut sim, |w, _| subscribe(w, fund, saver, 5_000));
    // 4,000 of the fund's 5,000 coins are in a bond; 1,000 are left.
    let world = &mut sim.context_mut().world;
    world.get_mut::<FundTable>().coins[postal as usize] -= 4_000;
    world
        .get_mut::<BondTable>()
        .add(!(NATION as i32), fund_holder(postal), 4_000);
    issue(&mut sim, -4_000);
    let before = cash(&sim, saver);
    let paid = with(&mut sim, |w, _| redeem(w, fund, saver, units));
    assert_eq!(paid, 1_000);
    assert_eq!(cash(&sim, saver), before + 1_000);
    let left = units_held(sim.world(), fund, saver);
    let price = Fx::from_raw(sim.world().get::<FundTable>().price[fund]);
    assert_eq!(price.mul_int(left), 4_000);
    assert_eq!(fund_coins(&sim, postal), 0);
}

#[test]
fn the_bank_takes_only_the_fee() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let fund = fund_of(&sim, postal);
    let saver = savers(&mut sim, 1, 5_200_000)[0];
    with(&mut sim, |w, _| subscribe(w, fund, saver, 5_200_000));
    let value = fund_value(sim.world(), refs(&sim), fund);
    sim.step().expect("step");
    let permille = i64::from(
        sim.context()
            .services
            .database
            .config
            .bank_fund_fee_permille,
    );
    let to_bank: Vec<_> = sim
        .world()
        .journal
        .records()
        .iter()
        .filter(|r| r.payer == Account::BankFund(postal) && r.payee == Account::Group(postal))
        .copied()
        .collect();
    assert_eq!(to_bank.len(), 1, "{to_bank:?}");
    assert_eq!(to_bank[0].kind, TransferKind::Fee);
    assert_eq!(to_bank[0].amount, value * permille / (1000 * 52));
}

#[test]
fn fund_coins_are_counted_in_conservation() {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    let [postal, _] = banks(&sim);
    let c = continent(&sim) as i32;
    sim.context_mut().world.get_mut::<PlayerState>().coins[c as usize] += 500;
    issue(&mut sim, 500);
    let buy = BuyFundUnits {
        bank: postal,
        coins: 500,
    };
    assert_eq!(buy.validate(sim.context()), CommandResult::Ok);
    buy.apply(sim.context_mut());
    assert_eq!(fund_coins(&sim, postal), 500);
    assert_conserved(&sim, "after buying units");
    let fund = fund_of(&sim, postal);
    let units = units_held(sim.world(), fund, Account::Player(c));
    let back = RedeemFundUnits {
        bank: postal,
        units,
    };
    assert_eq!(back.validate(sim.context()), CommandResult::Ok);
    back.apply(sim.context_mut());
    assert_eq!(units_held(sim.world(), fund, Account::Player(c)), 0);
    assert_conserved(&sim, "after redeeming");
    sim.step().expect("step");
    assert_full_reserve(&sim, "after the week");
    assert_conserved(&sim, "after the week");
    assert_saved_and_loaded(&sim);
}

#[test]
fn households_pick_the_cheaper_then_the_faster_growing_fund() {
    let mut sim = build_sample(&[]);
    let [postal, trade] = banks(&sim);
    let (p, t) = (fund_of(&sim, postal), fund_of(&sim, trade));
    let config = sim.context().services.database.config.clone();
    // Every bank charges the configured fee in 4a: a tie, decided by growth, then the lower row.
    assert_eq!(
        chosen_fund(sim.world(), &config, NATION as i32),
        Some(p.min(t))
    );
    let funds = sim.context_mut().world.get_mut::<FundTable>();
    funds.price[t] = Fx::from_permille(110_000).raw();
    assert_eq!(chosen_fund(sim.world(), &config, NATION as i32), Some(t));
    let funds = sim.context_mut().world.get_mut::<FundTable>();
    funds.price[p] = Fx::from_permille(120_000).raw();
    assert_eq!(chosen_fund(sim.world(), &config, NATION as i32), Some(p));
}

/// R8: wherever a fund's coins go in a week, what it offers goes with them.
#[test]
fn a_fund_offers_no_coins_it_has_paid_out() {
    let mut sim = build_sample(&[]);
    drain_buyers(&mut sim, NATION);
    fill_funds(&mut sim, 50_000);
    let [postal, trade] = banks(&sim);
    let (n, week) = (NATION as i32, turn(&sim));
    let home = sim.world().get::<PurseState>().nation_nodes[NATION][0];
    let (before, after, sold) = with(&mut sim, |w, c| {
        let mut offers = BondOffers::default();
        let before = offered(&mut offers, w, c, week, n, !n);
        let (from, to) = (Account::BankFund(postal), Account::Households(home));
        transfer(w, from, to, 50_000, TransferKind::Transfer);
        let after = offered(&mut offers, w, c, week, n, !n);
        let issue = (Account::BankReserve(n), 50_000);
        let sold = raise(w, &mut offers, c, week, !n, n, issue);
        (before, after, sold)
    });
    assert_eq!((before, after), (100_000, 50_000));
    assert_eq!(sold, 50_000, "the other fund takes it whole");
    assert_eq!((fund_coins(&sim, postal), fund_coins(&sim, trade)), (0, 0));
}

#[test]
fn a_selling_fund_buys_none_of_its_own_bonds() {
    let mut sim = build_sample(&[]);
    without_spare_coins(&mut sim, NATION);
    let [postal, trade] = banks(&sim);
    let (seller, rival) = (fund_of(&sim, postal), fund_of(&sim, trade));
    let savers = savers(&mut sim, 2, 1000);
    with(&mut sim, |w, _| subscribe(w, seller, savers[0], 1000));
    with(&mut sim, |w, _| subscribe(w, rival, savers[1], 1000));
    let issuer = !(NATION as i32);
    sim.context_mut()
        .world
        .get_mut::<BondTable>()
        .add(issuer, fund_holder(postal), 5000);
    let at = (turn(&sim), issuer, NATION as i32);
    let (sold, own, offered_to_rival) = with(&mut sim, |w, c| {
        let mut offers = BondOffers::default();
        let all = resale_offered(&mut offers, w, c, at.0, at.2, issuer);
        let coins = &w.get::<FundTable>().coins;
        let (own, rival_offer) = (coins[postal as usize], coins[trade as usize]);
        let payment = (Account::BankFund(postal), all - own);
        let bonds = w.get::<BondTable>();
        let from = (0..bonds.count())
            .rposition(|r| bonds.holder[r] == fund_holder(postal) && bonds.issuer[r] == issuer)
            .expect("the postal fund's row");
        (
            resell(w, &mut offers, c, at, payment, from),
            own,
            rival_offer,
        )
    });
    assert_eq!(own, 1000);
    assert_eq!(offered_to_rival, 1000);
    assert_eq!(fund_coins(&sim, trade), 0, "the rival takes all it offered");
    assert_eq!(fund_coins(&sim, postal), 1000 + sold);
    let bonds = sim.world().get::<BondTable>();
    let own_rows = (0..bonds.count())
        .filter(|&r| bonds.holder[r] == fund_holder(postal) && bonds.issuer[r] == issuer)
        .map(|r| bonds.face[r])
        .sum::<i64>();
    assert_eq!(own_rows, 5000 - sold, "no bond bought back by the seller");
}

#[test]
fn a_fund_worth_nothing_sells_no_units() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let fund = fund_of(&sim, postal);
    let savers = savers(&mut sim, 2, 1000);
    with(&mut sim, |w, _| subscribe(w, fund, savers[0], 1000));
    sim.context_mut().world.get_mut::<FundTable>().price[fund] = 0;
    let before = cash(&sim, savers[1]);
    assert_eq!(
        with(&mut sim, |w, _| subscribe(w, fund, savers[1], 1000)),
        0
    );
    assert_eq!(cash(&sim, savers[1]), before, "no coin taken");
}

fn set_unit_price(sim: &mut Simulation, fund: usize, raw: i64) {
    sim.context_mut().world.get_mut::<FundTable>().price[fund] = raw;
}

#[test]
fn coins_that_buy_no_whole_unit_are_not_taken() {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    let [postal, _] = banks(&sim);
    let fund = fund_of(&sim, postal);
    let saver = savers(&mut sim, 1, 50)[0];
    set_unit_price(&mut sim, fund, 2 * Fx::ONE_RAW);
    let before = cash(&sim, saver);
    let units = with(&mut sim, |w, _| subscribe(w, fund, saver, 1));
    assert_eq!(units, 0);
    assert_eq!(cash(&sim, saver), before, "no unit, so no coin");
    assert_eq!(fund_coins(&sim, postal), 0);
    // Three coins at two a unit buy one; the odd coin stays in the fund.
    assert_eq!(with(&mut sim, |w, _| subscribe(w, fund, saver, 3)), 1);
    assert_eq!(cash(&sim, saver), before - 3);
    let c = continent(&sim);
    sim.context_mut().world.get_mut::<PlayerState>().coins[c] += 10;
    issue(&mut sim, 10);
    let buy = BuyFundUnits {
        bank: postal,
        coins: 1,
    };
    assert_ne!(buy.validate(sim.context()), CommandResult::Ok);
    assert_conserved(&sim, "after the purchases");
}

#[test]
fn units_worth_no_coin_are_not_retired() {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    let [postal, _] = banks(&sim);
    let fund = fund_of(&sim, postal);
    let c = continent(&sim);
    let purse = Account::Player(c as i32);
    sim.context_mut().world.get_mut::<PlayerState>().coins[c] += 1_000;
    issue(&mut sim, 1_000);
    let units = with(&mut sim, |w, _| subscribe(w, fund, purse, 1_000));
    assert!(units > 1);
    // Half a coin a unit.
    set_unit_price(&mut sim, fund, Fx::ONE_RAW / 2);
    let before = cash(&sim, purse);
    assert_eq!(with(&mut sim, |w, _| redeem(w, fund, purse, 1)), 0);
    assert_eq!(
        units_held(sim.world(), fund, purse),
        units,
        "the unit stays"
    );
    assert_eq!(cash(&sim, purse), before);
    let back = RedeemFundUnits {
        bank: postal,
        units: 1,
    };
    assert_ne!(back.validate(sim.context()), CommandResult::Ok);
}

#[test]
fn a_worthless_fund_redeems_no_units() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let fund = fund_of(&sim, postal);
    let coins = 3 * Fx::ONE_RAW;
    let saver = savers(&mut sim, 1, coins)[0];
    set_unit_price(&mut sim, fund, Fx::ONE_RAW);
    let units = with(&mut sim, |w, _| subscribe(w, fund, saver, coins));
    assert_eq!(units, coins);
    set_unit_price(&mut sim, fund, 0);
    assert_eq!(with(&mut sim, |w, _| redeem(w, fund, saver, units)), 0);
    assert_eq!(
        units_held(sim.world(), fund, saver),
        units,
        "the units stay"
    );
    assert_eq!(fund_coins(&sim, postal), coins);
}

#[test]
fn a_unit_whose_rounded_payout_fits_the_fund_cash_is_redeemed() {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    let [postal, _] = banks(&sim);
    let fund = fund_of(&sim, postal);
    let c = continent(&sim);
    let purse = Account::Player(c as i32);
    sim.context_mut().world.get_mut::<PlayerState>().coins[c] += 1;
    issue(&mut sim, 1);
    set_unit_price(&mut sim, fund, Fx::ONE_RAW);
    assert_eq!(with(&mut sim, |w, _| subscribe(w, fund, purse, 1)), 1);
    assert_eq!(fund_coins(&sim, postal), 1);
    // 1.5 coins a unit: one unit pays 1 coin after rounding, which the fund has.
    set_unit_price(&mut sim, fund, Fx::ONE_RAW * 3 / 2);
    let before = cash(&sim, purse);
    assert_eq!(with(&mut sim, |w, _| redeem(w, fund, purse, 1)), 1);
    assert_eq!(
        units_held(sim.world(), fund, purse),
        0,
        "the unit is retired"
    );
    assert_eq!(cash(&sim, purse), before + 1);
    assert_eq!(fund_coins(&sim, postal), 0);
    assert_conserved(&sim, "after the redemption");
}
