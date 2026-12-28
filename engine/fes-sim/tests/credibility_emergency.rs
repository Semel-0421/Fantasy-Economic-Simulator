//! Plan 4c Task 2A (spec X1 to X6, X3a) as package C1b amends it (A6, A8, SC5, SC11, 8b): the draw
//! of an emergency, its weekly bills, and the metal and pieces offered ahead of them.
use crate::common;

use common::coinage::assert_metal_identity;
use common::credibility::{claim, entrusting_group, give_claim, start_emergency};
use common::crisis::{Crisis, BILL};
use common::fiscal;
use common::metals::set_turn;
use common::{assert_conserved, build_sample};
use fes_sim::agents::finance::event_kind::CREDIT_CRUNCH;
use fes_sim::agents::private_banks::fund::FundTable;
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{BankState, BondOffers, FinanceState, GroupTable, PurseState};
use fes_sim::economy::coinage::{Coinage, SOLITH};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::emergency::{
    offer_units, pay_bill, pay_emergency_bills, split_bill, weekly_bill, EmergencyEnded,
    EmergencyStarted,
};
use fes_sim::economy::metal_purchases::{purchases_suspended, withdraw_bullion_lots};
use fes_sim::economy::sovereign_sales::settle_sovereign_sales;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::Simulation;

const YEAR: i32 = 52;

#[test]
fn bill_examples() {
    assert_eq!(weekly_bill(52_000, 300), 300);
    assert_eq!(weekly_bill(100, 300), 0);
    assert_eq!(weekly_bill(i64::MAX, 1000), i64::MAX / 52);
}

#[test]
fn split_examples() {
    assert_eq!(split_bill(300, 500, 0, 900), (300, 0, 0, 0));
    assert_eq!(split_bill(300, 100, 500, 900), (100, 200, 0, 0));
    assert_eq!(split_bill(300, 250, 500, 900), (250, 50, 0, 0));
    assert_eq!(split_bill(300, 100, 50, 900), (100, 50, 150, 0));
    assert_eq!(split_bill(300, -40, 0, 120), (0, 0, 120, 180));
    assert_eq!(split_bill(300, 0, 500, 250), (0, 300, 0, 0));
    assert_eq!(split_bill(300, 0, 0, 0), (0, 0, 0, 300));
}

#[test]
fn offers_cover_the_amount_with_at_most_a_unit_over() {
    let pars = (100, 80);
    assert_eq!(offer_units(340, (10, 10), pars), (1, 3));
    assert_eq!(offer_units(340, (30, 10), pars), (2, 2));
    assert_eq!(offer_units(340, (10, 1), pars), (3, 1));
    assert_eq!(offer_units(340, (2, 0), pars), (2, 0));
    assert_eq!(offer_units(0, (10, 10), pars), (0, 0));
    assert_eq!(offer_units(i64::MAX, (7, 9), pars), (7, 9));
}

#[test]
fn rich_nation_pays_from_excess_and_sells_no_bond() {
    let mut x = Crisis::new(&[], &[]);
    x.open_room();
    x.set_excess(100_000);
    x.set_bullion(300, 0);
    x.begin(YEAR);
    for left in [70_000, 40_000] {
        assert_eq!(x.week(), (BILL, 0, 0, 0, 0));
        assert_eq!((x.excess(), x.offered()), (left, (0, 0)));
    }
    assert_eq!(x.bonds(), 0);
}

#[test]
fn the_state_never_spends_a_groups_claim() {
    let mut x = Crisis::new(&[], &[]);
    let (n, g) = (x.n, entrusting_group(x.sim(), x.n));
    give_claim(x.sim_mut(), g, n, 50_000);
    fiscal::drain_wallet(x.sim_mut(), n);
    let custody = x.sim().world().get::<BankState>().national_custody.clone();
    x.begin(YEAR);
    assert_eq!(x.week(), (0, 0, 0, 0, BILL));
    assert_eq!(claim(x.sim(), g), (50_000, n as i32));
    let bank = x.sim().world().get::<BankState>();
    assert_eq!(bank.national_custody, custody);
}

#[test]
fn bonds_are_sold_before_the_wallet_goes_under_target() {
    let mut x = Crisis::new(&[], &[]);
    x.open_room();
    x.set_excess(10_000);
    x.begin(YEAR);
    assert_eq!(x.week(), (10_000, 0, 20_000, 0, 0));
    assert_eq!((x.excess(), x.bonds()), (0, 20_000));
    assert_eq!(x.week(), (0, 0, BILL, 0, 0));
    assert_eq!((x.excess(), x.bonds()), (0, 50_000));
}

/// A8: a bill sells no bond beyond the room, and the service stays inside the pledge.
#[test]
fn the_bill_sells_no_bond_beyond_the_room() {
    let mut x = Crisis::new(&[], &[]);
    let n = x.n;
    let small = (1..10_000).find(|&e| {
        fiscal::give_expected(x.sim_mut(), n, e * 1000);
        (5000..BILL).contains(&fiscal::desk_room(x.sim(), n))
    });
    assert!(small.is_some(), "an expectation with a small room");
    let room = fiscal::desk_room(x.sim(), n);
    x.begin(YEAR);
    let (excess, granted, bonds, wallet, dropped) = x.week();
    assert_eq!((excess, granted, dropped), (0, 0, 0));
    assert!(0 < bonds && bonds <= room, "{bonds} of {room}");
    assert_eq!(wallet, BILL - bonds);
    assert!(fiscal::service_due(x.sim(), n, &[]) <= fiscal::cap_of(x.sim(), n));
    fiscal::give_expected(x.sim_mut(), n, 0);
    assert_eq!(
        x.week(),
        (0, 0, 0, BILL, 0),
        "no room before an expectation"
    );
}

#[test]
fn nation_sells_bullion_before_it_sells_bonds() {
    let mut x = Crisis::new(&[], &[]);
    x.open_room();
    x.set_bullion(300, 0);
    x.begin(3 * YEAR);
    for week in 1..=8 {
        assert_eq!(x.offered(), (3, 0), "week {week}");
        x.buy(x.c.mid, 3);
        assert_eq!(x.excess(), BILL, "week {week}");
        assert_eq!(x.week(), (BILL, 0, 0, 0, 0), "week {week}");
        x.c.assert_offer("after the bill");
    }
    assert_eq!(x.solith(), (273, 3, 24));
    assert_eq!((x.c.sale_proceeds(), x.bonds()), (240_000, 0));
}

#[test]
fn receipts_are_plain_wallet_money() {
    let mut x = Crisis::new(&[], &[]);
    x.set_target(10_000);
    x.set_excess(0);
    x.set_bullion(10, 0);
    let mid = x.c.mid;
    x.c.markets_mut().price[mid] = 6000;
    let crown = x.c.crown();
    assert!(x.c.consign(mid, crown, 1));
    x.buy(mid, 1);
    assert_eq!((x.wallet(), x.excess()), (16_000, 6000));
    let n = x.n;
    let parts = x.bills(|x| pay_bill(x.sim_mut().context_mut(), n, 4000));
    assert_eq!(parts, (4000, 0, 0, 0, 0));
    assert_eq!((x.wallet(), x.excess()), (12_000, 2000));
    assert_eq!(x.c.sale_proceeds(), 6000);
}

#[test]
fn no_buyer_sends_the_bill_to_bonds() {
    let mut x = Crisis::new(&[], &[]);
    x.open_room();
    x.set_bullion(300, 0);
    x.begin(3 * YEAR);
    for week in 1..=4 {
        assert_eq!(x.solith(), (297, 3, 0), "week {week}");
        assert_eq!(x.week(), (0, 0, BILL, 0, 0), "week {week}");
    }
    assert_eq!(x.solith(), (297, 3, 0));
    assert_eq!(withdraw_bullion_lots(x.c.sim.context_mut(), x.n), 3);
    assert_eq!(x.solith(), (300, 0, 0));
}

#[test]
fn offer_restores_a_wallet_under_its_target() {
    for (excess, units) in [(-4000, 4), (0, 3), (30_000, 0), (90_000, 0)] {
        let mut x = Crisis::new(&[], &[]);
        x.set_bullion(1_000, 0);
        x.set_excess(excess);
        x.offer(BILL);
        assert_eq!(x.offered(), (units, 0), "excess {excess}");
    }
}

#[test]
fn spending_after_the_offer_can_leave_a_bill_short() {
    for room in [true, false] {
        let mut x = Crisis::new(&[], &[]);
        if room {
            x.open_room();
        }
        x.set_bullion(100, 0);
        x.set_excess(60_000);
        x.begin(YEAR);
        assert_eq!(x.week(), (BILL, 0, 0, 0, 0));
        assert_eq!((x.excess(), x.offered()), (BILL, (0, 0)));
        let n = x.n;
        fiscal::take_from_wallet(x.sim_mut(), n, 1500);
        let short = if room {
            (28_500, 0, 1500, 0, 0)
        } else {
            (28_500, 0, 0, 1500, 0)
        };
        assert_eq!(x.week(), short);
        assert_eq!(x.solith().2, 0);
    }
}

/// Leaves room for `units` in `cell`.
fn leave_room(x: &mut Crisis, cell: usize, units: i32) {
    let markets = x.c.markets_mut();
    let fill = markets.consign_room(cell) - units;
    assert!(markets.consign_owned(cell, Account::Group(0), fill));
}

#[test]
fn full_market_does_not_send_pieces() {
    let mut x = Crisis::new(&[], &[]);
    x.open_room();
    x.set_bullion(100, 0);
    x.give_plate(9);
    x.set_excess(-4000);
    let mid = x.c.mid;
    leave_room(&mut x, mid, 2);
    x.begin(YEAR);
    assert_eq!(x.solith(), (98, 2, 0));
    assert_eq!(x.crown_plate(), (9, 0));
    assert_eq!(x.week(), (0, 0, BILL, 0, 0));
}

#[test]
fn pieces_cover_only_what_bullion_lacks() {
    for (metal, offered, pieces) in [(100, (10, 10), 5), (9, (0, 0), 23)] {
        let mut x = Crisis::new(&[], &[]);
        x.set_bullion(metal, metal);
        x.give_plate(40);
        x.set_excess(-200_000);
        x.offer(BILL);
        assert_eq!(x.offered(), offered);
        assert_eq!(x.crown_plate(), (40 - pieces, pieces));
    }
}

/// The states' own pieces go before the crown's, and each seller's lots are its own.
#[test]
fn the_states_pieces_go_before_the_crowns() {
    use fes_sim::economy::treasure::{keep, Holder};
    let mut x = Crisis::new(&[], &[]);
    x.give_plate(9);
    let (item, state) = (x.plate_item, Holder::State(x.n as i32));
    keep(&mut x.sim_mut().context_mut().world, state, item, 1);
    x.offer(BILL);
    assert_eq!(x.c.markets().owned_by(x.plate, x.c.crown()), 1);
    assert_eq!(x.crown_plate(), (7, 2));
}

#[test]
fn bullion_offer_is_capped_at_a_tenth_a_week() {
    let mut x = Crisis::new(&[], &[]);
    x.set_bullion(1_000, 0);
    x.offer(5_000_000);
    assert_eq!(x.offered(), (100, 0));
}

#[test]
fn unsold_metal_returns_to_the_reserve() {
    let mut x = Crisis::new(&[], &[]);
    x.set_bullion(300, 200);
    x.give_plate(5);
    x.set_excess(-2_000_000);
    x.begin(1);
    assert_eq!((x.offered(), x.crown_plate()), ((30, 20), (0, 5)));
    x.week();
    // The last bill's week: everything is back and nothing new is on the market.
    assert_eq!((x.solith(), x.crown_plate()), ((300, 0, 0), (5, 0)));
    assert_eq!(x.offered(), (0, 0));
    for cell in [x.c.mid, x.argen, x.plate] {
        assert_eq!(x.c.markets().shelf_units(cell), 0);
    }
    assert_metal_identity(x.sim(), "after the last bill");
}

#[test]
fn partly_sold_offer_reaches_the_wallet_once() {
    let mut x = Crisis::new(&[], &[]);
    x.set_bullion(100, 0);
    x.set_excess(-70_000);
    x.begin(YEAR);
    assert_eq!(x.solith(), (90, 10, 0));
    let wallet = x.wallet();
    x.buy(x.c.mid, 4);
    assert_eq!((x.wallet(), x.c.sale_proceeds()), (wallet + 40_000, 40_000));
    assert_eq!(x.week(), (0, 0, 0, BILL, 0));
    let (bullion, offered, sold) = x.solith();
    assert_eq!((bullion + offered, sold), (96, 4));
    assert_eq!(x.wallet(), wallet + 40_000 - BILL);
    assert_eq!(x.c.sale_proceeds(), 40_000);
}

#[test]
fn offered_bullion_is_not_minted() {
    let mut x = Crisis::new(&["economy.coinage"], &["emergency.chance_permille,0"]);
    x.set_bullion(100, 0);
    x.set_excess(-2_000_000);
    x.begin(3 * YEAR);
    let continent = fiscal::continent_of(x.sim(), x.n);
    let world = &mut x.sim_mut().context_mut().world;
    let supply = world.get::<fes_sim::economy::CurrencyState>().coin_supply[continent];
    world.get_mut::<Coinage>().path_target[continent] = supply + 100_000_000;
    set_turn(x.sim_mut(), YEAR);
    fes_sim::System::execute(
        &mut fes_sim::economy::coinage_system::CoinageSystem,
        x.sim_mut().context_mut(),
    )
    .expect("the mint");
    let c = x.coinage();
    assert_eq!(c.struck[SOLITH][x.n], 90);
    assert_eq!(x.solith(), (0, 10, 0));
    x.c.assert_offer("at the new year");
}

#[test]
fn crown_pieces_sold_reach_the_purse_once() {
    let mut x = Crisis::new(&[], &[]);
    x.open_room();
    x.give_plate(9);
    x.begin(YEAR);
    assert_eq!(x.crown_plate(), (6, 3));
    let (wallet, n) = (x.wallet(), x.n);
    x.buy(x.plate, 3);
    assert_eq!(x.wallet(), wallet);
    assert_eq!(fiscal::crown_of(x.sim(), n), 30_000);
    // SC11: the purse gives the bill its coins before a bond is sold.
    assert_eq!(x.week(), (0, BILL, 0, 0, 0));
    assert_eq!((x.wallet(), x.bonds()), (wallet, 0));
    let c = x.cred();
    assert_eq!((c.pieces_sold[n], c.crown_sales[n]), (3, 30_000));
    let f = fiscal::fiscal(x.sim());
    assert_eq!((f.crown_received[n], f.crown_granted[n]), (30_000, 30_000));
    assert_eq!(f.receipts_year[n], 0, "no tax");
    assert_eq!(x.solith(), (0, 0, 0));
    assert_eq!(x.c.sale_proceeds(), 0);
}

#[test]
fn the_purse_gives_what_the_excess_lacks() {
    // (excess, purse, parts, purse after the bill)
    for (excess, purse, parts, left) in [
        (10_000, 50_000, (10_000, 20_000, 0, 0, 0), 30_000),
        (10_000, 5000, (10_000, 5000, 15_000, 0, 0), 0),
        (40_000, 50_000, (30_000, 0, 0, 0, 0), 50_000),
        (0, 50_000, (0, 30_000, 0, 0, 0), 20_000),
    ] {
        let mut x = Crisis::new(&[], &[]);
        x.open_room();
        x.set_excess(excess);
        let n = x.n;
        fiscal::fill_purse(x.sim_mut(), n, purse);
        x.begin(YEAR);
        assert_eq!(x.week(), parts, "excess {excess}, purse {purse}");
        assert_eq!(fiscal::crown_of(x.sim(), n), left);
        assert_eq!(
            fiscal::grants(&fiscal::turn_records(x.sim()), n).len(),
            usize::from(parts.1 > 0)
        );
    }
}

/// The mint and the court leave the crown's own lots alone.
#[test]
fn neither_the_mint_nor_the_court_buys_the_crowns_pieces() {
    let mut x = Crisis::new(&["economy.mint_bids", "economy.treasure"], &[]);
    x.give_plate(5);
    x.set_excess(2_000_000);
    let n = x.n;
    fiscal::fill_purse(x.sim_mut(), n, 5_000_000);
    let holder = fes_sim::economy::treasure::Holder::Crown(n as i32);
    let ctx = x.c.sim.context_mut();
    assert_eq!(fes_sim::economy::treasure::offer(ctx, holder, 50_000), 5);
    x.week();
    assert_eq!(x.crown_plate(), (0, 5));
    x.set_bullion(1_000_000, 1_000_000);
    x.week();
    assert_eq!(x.crown_plate(), (0, 5));
}

#[test]
fn blocked_sale_sends_the_bill_to_the_wallet() {
    let mut x = Crisis::new(&[], &[]);
    x.open_room();
    let n = x.n;
    x.sim_mut()
        .context_mut()
        .world
        .get_mut::<FinanceState>()
        .event[n] = CREDIT_CRUNCH;
    x.begin(YEAR);
    assert_eq!(x.week(), (0, 0, 0, BILL, 0));
    assert_eq!(x.excess(), -BILL);
}

/// What a bill asks for its bonds counts as unsold only where the room is there and the buyers are
/// not: not beyond the room, not in a credit crunch and not for a nation behind.
#[test]
fn only_a_lack_of_buyers_counts_as_unsold() {
    type SetUp = fn(&mut Crisis);
    let cases: [(&str, SetUp, i64); 7] = [
        ("buyers", |_| (), 0),
        ("no buyers", Crisis::drain_buyers, BILL),
        (
            "a buyer for 12,000",
            |x| {
                x.drain_buyers();
                let bank = x.sim().world().get::<FundTable>().bank[..]
                    .iter()
                    .copied()
                    .find(|&b| x.sim().world().get::<PrivateBanks>().nation_of(b) == x.n as i32);
                let fund = Account::BankFund(bank.expect("a fund"));
                let own = fiscal::own_account(x.sim(), x.n);
                let world = &mut x.sim_mut().context_mut().world;
                assert_eq!(
                    transfer(world, own, fund, 12_000, TransferKind::Transfer),
                    12_000
                );
            },
            BILL - 12_000,
        ),
        (
            "a small room",
            |x| {
                let n = x.n;
                let small = (1..10_000).find(|&e| {
                    fiscal::give_expected(x.sim_mut(), n, e * 1000);
                    (5000..BILL).contains(&fiscal::desk_room(x.sim(), n))
                });
                assert!(small.is_some());
            },
            0,
        ),
        (
            "no room and no buyers",
            |x| {
                x.drain_buyers();
                let n = x.n;
                fiscal::give_expected(x.sim_mut(), n, 0);
            },
            0,
        ),
        (
            "a credit crunch",
            |x| {
                x.drain_buyers();
                let n = x.n;
                x.sim_mut()
                    .context_mut()
                    .world
                    .get_mut::<FinanceState>()
                    .event[n] = CREDIT_CRUNCH;
            },
            0,
        ),
        (
            "behind",
            |x| {
                x.drain_buyers();
                let n = x.n;
                x.sim_mut()
                    .context_mut()
                    .world
                    .get_mut::<Credibility>()
                    .behind_now[n] = 1;
            },
            0,
        ),
    ];
    for (what, set_up, unsold) in cases {
        let mut x = Crisis::new(&[], &[]);
        x.open_room();
        set_up(&mut x);
        x.begin(YEAR);
        let parts = x.week();
        assert_eq!(x.unsold(), unsold, "{what}: {parts:?}");
        assert_eq!(fiscal::unsold_of(&reload(x.sim()), x.n), unsold, "{what}");
    }
}

/// The offers end a sale whatever the number of buyers; a gap under `LEAST_BOND_GAP` for each buyer
/// who can pay, as the desk's rounding leaves, is no lack of them.
#[test]
fn a_small_lack_of_buyers_counts_and_the_desks_rounding_does_not() {
    // (each buyer's offer, those with coins, asked over 100 a buyer, raised, unsold)
    type Case = (i64, fn(i64) -> i64, i64, fn(i64) -> i64, fn(i64) -> i64);
    let cases: [(&str, Case); 5] = [
        (
            "the offers end the sale",
            (100, |k| k, 200, |k| k * 100, |_| 200),
        ),
        ("rounding", (1000, |k| k, 2, |k| k * 100, |_| 0)),
        (
            "offers without coins",
            (1000, |_| 2, 0, |_| 200, |k| (k - 2) * 100),
        ),
        // The known limit: such a lack counts only from 100 coins for each buyer who pays.
        (
            "as many without coins",
            (1000, |k| k / 2, 0, |k| k / 2 * 100, |k| (k - k / 2) * 100),
        ),
        (
            "fewer without coins",
            (1000, |k| k / 2 + 1, 0, |k| (k / 2 + 1) * 100, |_| 0),
        ),
    ];
    for (what, (offer, rich, over, raised, unsold)) in cases {
        let mut x = Crisis::new(&[], &[]);
        x.open_room();
        x.drain_buyers();
        let n = x.n;
        let buyers = plain_buyers(x.sim(), n);
        let k = buyers.len() as i64;
        assert!(k > 4, "{k} buyers");
        let own = fiscal::own_account(x.sim(), n);
        let ctx = x.sim_mut().context_mut();
        let turn = ctx.turn();
        let mut offers = BondOffers {
            turn,
            houses: vec![0; ctx.world.get::<HouseholdCash>().cash.len()],
            groups: vec![0; ctx.world.get::<GroupTable>().count()],
            funds: vec![0; ctx.world.get::<FundTable>().count()],
            ..BondOffers::default()
        };
        for (i, &g) in buyers.iter().enumerate() {
            offers.groups[g] = offer;
            if (i as i64) < rich(k) {
                let to = Account::Group(g as i32);
                let kind = TransferKind::Transfer;
                assert_eq!(transfer(&mut ctx.world, own, to, offer, kind), offer);
            }
        }
        *ctx.services.get_mut::<BondOffers>() = offers;
        let parts = x.bills(|x| pay_bill(x.sim_mut().context_mut(), n, k * 100 + over));
        assert_eq!(parts.2, raised(k), "{what}: {parts:?}");
        assert_eq!(x.unsold(), unsold(k), "{what}: {k} buyers");
    }
}

/// The nation's groups that may buy its bonds, without the postal bank, which buys first.
fn plain_buyers(sim: &Simulation, n: usize) -> Vec<usize> {
    let world = sim.world();
    let groups = world.get::<GroupTable>();
    let float = &world.get::<PurseState>().node_float;
    let postal = world.get::<PrivateBanks>().postal[n];
    (0..groups.count())
        .filter(|&g| float[groups.node[g] as usize] == n as i32 && g as i32 != postal)
        .collect()
}

/// D1a with the user's decision of 2026-12-23: a year of bills with room for bonds and no buyer
/// debases a nation without metal; with buyers, or behind on its debt, it does not.
#[test]
fn a_year_without_buyers_debases_in_an_emergency() {
    let rows = [
        "emergency.chance_permille,0",
        "fiscal.expect_keep_permille,1000",
        "currency.k_permille,0",
    ];
    // The week the nation falls behind; after the year it is never.
    let cases = [
        (false, YEAR, 900),
        (true, YEAR, 1000),
        (false, 0, 1000),
        (false, YEAR - 1, 1000),
    ];
    for (buyers, behind_from, fineness) in cases {
        let mut x = Crisis::new(&["economy.coinage"], &rows);
        let n = x.n;
        set_turn(x.sim_mut(), YEAR);
        x.open_room();
        fiscal::drain_wallet(x.sim_mut(), n);
        if !buyers {
            x.drain_buyers();
        }
        x.begin(3 * YEAR);
        for week in 0..YEAR {
            if week == behind_from {
                let cred = x.sim_mut().context_mut().world.get_mut::<Credibility>();
                cred.behind_now[n] = 1;
            }
            x.week();
        }
        let what = format!("buyers {buyers}, behind from {behind_from}");
        // The largest lack of one sale, not the sum of the year's.
        let unsold = if buyers || behind_from == 0 { 0 } else { BILL };
        assert_eq!(x.unsold(), unsold, "{what}");
        assert!(x.cred().year_end_debt_ratio[n] < 500, "{what}");
        x.week();
        assert_eq!(x.cred().deficit_years[n], 1, "{what}");
        assert_eq!(x.cred().fineness[n], fineness, "{what}");
        // The new year counts only its own first week.
        assert!(x.unsold() <= BILL, "{what}");
    }
}

/// A6: the week a nation falls behind it spends nothing; its bill is dropped, and neither the
/// purse nor a bond pays it.
#[test]
fn a_nation_behind_drops_its_bill_the_same_week() {
    let mut x = Crisis::new(&["agents.debt_service"], &[]);
    let n = x.n;
    x.open_room();
    x.set_bullion(100, 0);
    fiscal::add_player_state_bond(x.sim_mut(), n, 10_000_000_000);
    x.begin(YEAR);
    assert_eq!(x.week(), (0, 0, 0, 0, BILL));
    assert!(x.sim().world().get::<BankState>().held(n));
    assert_eq!(x.cred().behind_now[n], 1);
    assert_eq!(x.cred().emergency_weeks_left[n], YEAR - 1);
    assert_eq!(x.offered(), (10, 0), "it still offers its metal");
}

#[test]
fn bill_reaches_the_towns_and_conserves_coins() {
    let mut x = Crisis::new(&[], &[]);
    x.open_room();
    x.set_excess(12_000);
    let continents = common::coin_gap(x.sim());
    let homes = |x: &Crisis| -> i64 { x.sim().world().get::<HouseholdCash>().cash.iter().sum() };
    x.begin(YEAR);
    let before = homes(&x);
    assert_eq!(x.week(), (12_000, 0, 18_000, 0, 0));
    let records = fiscal::turn_records(x.sim());
    let wages: i64 = records
        .iter()
        .filter(|r| r.kind == TransferKind::Wage && r.payer == x.c.crown())
        .map(|r| r.amount)
        .sum();
    assert_eq!(wages, BILL);
    let bought: i64 = records
        .iter()
        .filter(|r| matches!(r.payer, Account::Households(_)))
        .map(|r| r.amount)
        .sum();
    assert_eq!(homes(&x) - before, BILL - bought);
    assert_eq!(common::coin_gap(x.sim()), continents);
}

/// The towns get what one payout of the whole bill gives them, however it is funded.
#[test]
fn the_towns_shares_do_not_depend_on_the_bills_sources() {
    let [mut parts, mut whole] = [(); 2].map(|()| {
        let mut x = Crisis::new(&[], &[]);
        x.set_excess(101);
        x
    });
    let n = parts.n;
    let homes = |x: &Crisis| x.sim().world().get::<HouseholdCash>().cash.clone();
    let before = homes(&parts);
    assert_eq!(before, homes(&whole));
    let paid = parts.bills(|x| pay_bill(x.sim_mut().context_mut(), n, 307));
    assert_eq!(paid, (101, 0, 0, 206, 0));
    let ctx = whole.sim_mut().context_mut();
    let moved = fes_sim::agents::money_ledger::transfer_to_nation_town_wages(
        &mut ctx.world,
        ctx.services.get(),
        &ctx.services.database.config,
        n as i32,
        fiscal::wallet(n),
        307,
        TransferKind::Wage,
    );
    assert_eq!(moved, 307);
    assert_eq!(homes(&parts), homes(&whole));
    let towns = homes(&parts)
        .iter()
        .zip(&before)
        .filter(|(a, b)| a != b)
        .count();
    assert!(towns > 1, "{towns} towns paid");
}

/// The week of the last bill leaves the flag set with no week left: a save of it loads, and nothing
/// more is billed, whether the flag is cleared first or not.
#[test]
fn the_last_bills_flag_is_saved_and_bills_nothing_more() {
    let mut sim = build_sample(&["emergency.chance_permille,0"]);
    start_emergency(&mut sim, 0, 1);
    sim.step().expect("the last bill");
    let state = |sim: &Simulation| {
        let c = sim.world().get::<Credibility>();
        (
            c.in_emergency_this_week[0],
            c.emergency_weeks_left[0],
            c.emergency_kind[0],
        )
    };
    let billed = |sim: &Simulation| {
        let c = sim.world().get::<Credibility>();
        c.bill_excess[0]
            + c.bill_granted[0]
            + c.bill_bonds[0]
            + c.bill_wallet[0]
            + c.bill_dropped[0]
    };
    let bills = billed(&sim);
    assert!(bills > 0);
    assert_eq!(state(&sim), (1, 0, 0));
    let mut loaded = reload(&sim);
    loaded.step().expect("step");
    assert_eq!((state(&loaded), billed(&loaded)), ((0, 0, 0), bills));
    let mut again = reload(&sim);
    pay_emergency_bills(again.context_mut());
    assert_eq!((state(&again), billed(&again)), ((1, 0, 0), bills));
    reload(&again);
}

#[test]
fn a_nation_without_towns_to_pay_keeps_its_coins() {
    let mut x = Crisis::new(&[], &[]);
    x.set_excess(100_000);
    let world = &mut x.sim_mut().context_mut().world;
    world
        .get_mut::<fes_sim::economy::HouseholdState>()
        .population
        .fill(0);
    let n = x.n;
    let parts = x.bills(|x| pay_bill(x.sim_mut().context_mut(), n, BILL));
    assert_eq!(parts, (0, 0, 0, 0, BILL));
    assert_eq!(x.excess(), 100_000);
}

/// The emergency events of the turn just run, as (nation, kind, year, started).
fn events(sim: &Simulation) -> Vec<(i32, u8, i32, bool)> {
    let log = sim.context().events.turn_log();
    log.iter()
        .filter_map(|e| {
            let any = e.as_any();
            let started = any
                .downcast_ref::<EmergencyStarted>()
                .map(|e| (e.nation, e.kind, e.year, true));
            started.or_else(|| {
                any.downcast_ref::<EmergencyEnded>()
                    .map(|e| (e.nation, e.kind, e.year, false))
            })
        })
        .collect()
}

/// Every nation draws at every new year it may: the year's last bill falls in the first week of the
/// second new year, at which nobody draws again.
#[test]
fn an_emergency_runs_its_weeks_and_no_second_starts_while_it_lasts() {
    let rows = ["emergency.chance_permille,1000", "emergency.years,1"];
    let mut x = Crisis::new(&["economy.coinage"], &rows);
    let n = x.n;
    let mut seen = Vec::new();
    for turn in 0..=3 * YEAR {
        let bills = x.week();
        let paid = bills.0 + bills.1 + bills.2 + bills.3 + bills.4;
        let running = (YEAR + 1..=2 * YEAR).contains(&turn);
        assert_eq!(paid > 0, running, "turn {turn}");
        let flag = x.cred().in_emergency_this_week[n] != 0;
        assert_eq!(flag, running, "turn {turn}");
        let of_n = events(x.sim()).into_iter().filter(|e| e.0 == n as i32);
        seen.extend(of_n.map(|e| (turn, e.2, e.3)));
    }
    let expected = [(YEAR, 1, true), (2 * YEAR, 2, false), (3 * YEAR, 3, true)];
    assert_eq!(seen, expected);
}

/// X3a: the suspension starts the week after the draw and lasts through the week of the last bill.
#[test]
fn nation_in_an_emergency_buys_no_metal() {
    let mut sim = build_sample(&["emergency.chance_permille,0"]);
    let n = 0;
    // Some units under its target, so that it wants metal once it may buy.
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.start[SOLITH][n] -= 10;
    coinage.bullion[SOLITH][n] -= 10;
    fiscal::set_short(&mut sim, n, -2_000_000);
    start_emergency(&mut sim, n, 2);
    // The draw's own week: the flag was fixed before it.
    let suspended = |sim: &Simulation| purchases_suspended(sim.world(), n);
    assert!(!suspended(&sim));
    let mut bought = Vec::new();
    for week in 0..4 {
        sim.step().expect("step");
        assert_eq!(suspended(&sim), week < 2, "week {week}");
        let paid = fiscal::turn_records(&sim)
            .iter()
            .filter(|r| r.payer == fiscal::wallet(n) && r.kind == TransferKind::MetalPurchase)
            .count();
        bought.push(paid > 0);
    }
    assert_eq!(bought[..2], [false, false]);
    assert!(bought[2] || bought[3], "it buys again after the last bill");
}

#[test]
fn emergency_drawn_at_the_mint_suspends_purchases_from_the_next_week() {
    let mut sim = build_sample(&["emergency.chance_permille,1000", "emergency.years,1"]);
    while sim.turn() < YEAR {
        sim.step().expect("step");
    }
    let state = |sim: &Simulation| {
        let c = sim.world().get::<Credibility>();
        let nations = 0..c.nation_count();
        let suspended: Vec<bool> = nations
            .map(|n| purchases_suspended(sim.world(), n))
            .collect();
        let bills: i64 = [
            &c.bill_excess,
            &c.bill_granted,
            &c.bill_bonds,
            &c.bill_wallet,
            &c.bill_dropped,
        ]
        .iter()
        .flat_map(|column| column.iter())
        .sum();
        (suspended, c.emergency_weeks_left.clone(), bills > 0)
    };
    sim.step().expect("the new year");
    let nations = sim.world().get::<Credibility>().nation_count();
    assert_eq!(
        state(&sim),
        (vec![false; nations], vec![YEAR; nations], false)
    );
    sim.step().expect("the first bill");
    assert_eq!(
        state(&sim),
        (vec![true; nations], vec![YEAR - 1; nations], true)
    );
    assert_conserved(&sim, "after the first bills");
}

#[test]
fn draws_use_their_own_stream() {
    let worlds = [
        "emergency.chance_permille,0",
        "emergency.chance_permille,1000",
    ];
    let [mut never, mut always] = worlds.map(|row| build_sample(&[row]));
    for turn in 0..YEAR {
        never.step().expect("step");
        always.step().expect("step");
        assert_eq!(never.world_hash(), always.world_hash(), "turn {turn}");
    }
    always.step().expect("the draw");
    let kinds = &always.world().get::<Credibility>().emergency_kind;
    assert!(
        kinds.iter().all(|&kind| kind == 1 || kind == 2),
        "{kinds:?}"
    );
}

fn reload(sim: &Simulation) -> Simulation {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save()).expect("load")
}

/// Saves between turns with offers standing: after the draw, after a part was sold, after a bill,
/// over the new year and after the last bill. Each loaded run goes on as the unbroken one does.
#[test]
fn offers_and_bills_are_saved_and_loaded() {
    let mut sim = build_sample(&["emergency.chance_permille,0"]);
    while sim.turn() < YEAR - 3 {
        sim.step().expect("step");
    }
    fiscal::set_short(&mut sim, 0, 200_000);
    start_emergency(&mut sim, 0, 5);
    fes_sim::economy::emergency::offer_metal(sim.context_mut(), 0, 30_000);
    let offered = |sim: &Simulation| {
        let c = sim.world().get::<Coinage>();
        c.offered[0][0] + c.offered[1][0]
    };
    assert!(offered(&sim) > 0);
    let mut standing = 0;
    for week in 0..7 {
        settle_sovereign_sales(sim.context_mut());
        let mut loaded = reload(&sim);
        assert_eq!(loaded.world_hash(), sim.world_hash(), "week {week}");
        loaded.step().expect("step");
        sim.step().expect("step");
        assert_eq!(loaded.world_hash(), sim.world_hash(), "after week {week}");
        assert_metal_identity(&sim, "saved");
        standing += i32::from(offered(&sim) > 0);
    }
    assert!(standing >= 3, "offers stood in {standing} saves");
    let c = sim.world().get::<Credibility>();
    assert_eq!((c.emergency_kind[0], c.emergency_weeks_left[0]), (0, 0));
}

/// A crown's lot is saved, belongs to pieces only, and only to a crown that exists.
#[test]
fn a_crowns_lot_is_saved_and_checked() {
    use fes_sim::economy::markets::consign_sovereign;
    let mut c = common::sovereign_lots::capital(&["emergency.chance_permille,0"]);
    let (purse, mid, produce) = (c.privy_purse(), c.mid, c.produce);
    let ctx = c.sim.context_mut();
    assert!(!consign_sovereign(ctx, mid, purse, 3, 2500), "no raw metal");
    let nobody = Account::CrownPurse(i32::MAX);
    assert!(!consign_sovereign(ctx, produce, nobody, 3, 2500));
    assert!(consign_sovereign(ctx, produce, purse, 3, 2500));
    let loaded = reload(&c.sim);
    assert_eq!(loaded.world_hash(), c.sim.world_hash());
    let markets = loaded.world().get::<fes_sim::economy::MarketStore>();
    assert_eq!(markets.owned_by(produce, purse), 3);
}

/// Three years of bills out of a full wallet leave no deficit year behind.
#[test]
fn sound_nation_survives_an_emergency_without_debasing() {
    let mut x = Crisis::new(&["economy.coinage"], &["emergency.chance_permille,0"]);
    x.set_excess(4 * 52 * BILL);
    set_turn(x.sim_mut(), YEAR);
    start_emergency(x.sim_mut(), 0, 3 * YEAR);
    while x.cred().emergency_weeks_left[x.n] > 0 {
        x.week();
    }
    let (c, n) = (x.cred(), x.n);
    assert_eq!((c.deficit_years[n], c.fineness[n]), (0, 1000));
    assert_eq!(
        (c.bill_bonds[n], c.bill_wallet[n], c.bill_dropped[n]),
        (0, 0, 0)
    );
}

#[test]
fn poor_nation_reaches_deficit_years_and_a_rising_debt() {
    let rows = [
        "emergency.chance_permille,0",
        "fiscal.expect_keep_permille,1000",
        "currency.k_permille,0",
    ];
    let mut x = Crisis::new(&["economy.coinage", "agents.debt_service"], &rows);
    let n = x.n;
    set_turn(x.sim_mut(), YEAR);
    x.open_room();
    fiscal::give_expected(x.sim_mut(), n, 2_000_000);
    fiscal::drain_wallet(x.sim_mut(), n);
    start_emergency(x.sim_mut(), n, 3 * YEAR);
    let start = fiscal::service_due(x.sim(), n, &[]) * 1000 / fiscal::cap_of(x.sim(), n);
    let mut ratios = Vec::new();
    for year in 1..=2 {
        for _ in 0..YEAR {
            x.week();
        }
        assert!(x.cred().year_end_excess[n] < 0, "year {year}");
        ratios.push(x.cred().year_end_debt_ratio[n]);
    }
    x.week();
    assert_eq!(x.cred().deficit_years[n], 2);
    assert!(ratios[1] > start, "{ratios:?} from {start}");
}
