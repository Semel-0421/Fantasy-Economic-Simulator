//! Plan 4c Task 1: coin credibility, fiscal credit, the value function, the bond spread and the
//! targets on the path (spec V0–V6, V2a, T1).
use crate::common;

use common::credibility::served_interest;
use common::{build_sample, fiscal, sample_config};
use fes_data::{LateDebt, SimulationConfig};
use fes_sim::agents::credit_system::{state_debt, BondRate, BOND_PLAYER_HOLDER};
use fes_sim::agents::finance_system::base_rate;
use fes_sim::agents::intermediation::{Debt, DebtKind};
use fes_sim::agents::money_ledger::state_excess;
use fes_sim::agents::{BankState, BondTable, ContractTable, GroupTable};
use fes_sim::economy::coinage::{coin_value, Coinage};
use fes_sim::economy::credibility::{update_credibility, Credibility};
use fes_sim::economy::credibility_math::{bond_spread, step_coin_base, weekly_spread};
use fes_sim::economy::fiscal::Fiscal;
use fes_sim::economy::CurrencyState;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::Simulation;
use fes_sim::SimulationBuilder;

fn cred(sim: &Simulation) -> &Credibility {
    sim.world().get::<Credibility>()
}

fn cred_mut(sim: &mut Simulation) -> &mut Credibility {
    sim.context_mut().world.get_mut::<Credibility>()
}

fn config(sim: &Simulation) -> &SimulationConfig {
    &sim.context().services.database.config
}

fn excess(sim: &Simulation, nation: i32) -> i64 {
    let s = &sim.context().services;
    state_excess(
        sim.world(),
        s.get::<NodeTable>(),
        s.get::<NodeBanks>(),
        &s.database.config,
        nation,
    )
}

fn room(sim: &Simulation, nation: i32) -> i64 {
    crate::common::fiscal::player_room(sim, nation as usize)
}

/// Steps until the next turn to run is `turn`.
fn run_to(sim: &mut Simulation, turn: i32) {
    while sim.turn() < turn {
        sim.step().expect("step");
    }
}

/// The yearly step alone, as the mint calls it at a new year.
fn new_year(sim: &mut Simulation) {
    let db = std::sync::Arc::clone(&sim.context().services.database);
    update_credibility(&mut sim.context_mut().world, &db.config);
}

/// A sound snapshot for every nation: no deficit, no debt, not behind.
fn sound_snapshot(sim: &mut Simulation) {
    let c = cred_mut(sim);
    c.year_end_excess.fill(0);
    c.year_end_debt_ratio.fill(0);
    c.behind_at_year_end.fill(0);
}

/// Moves `coins` of the nation's wallet to the households of its capital, by a journal transfer.
fn take_from_wallet(sim: &mut Simulation, nation: i32, coins: i64) {
    let node = {
        let s = &sim.context().services;
        s.get::<NodeBanks>()
            .nation_node(s.get::<NodeTable>(), nation)
    };
    let moved = transfer(
        &mut sim.context_mut().world,
        Account::BankReserve(nation),
        Account::Households(node),
        coins,
        TransferKind::Wage,
    );
    assert_eq!(moved, coins);
}

/// A state bond of `nation` (issuer `!nation`) or a company bond of group `g` (issuer `g`).
fn add_bond(sim: &mut Simulation, issuer: i32, face: i64) -> usize {
    let bonds = sim.context_mut().world.get_mut::<BondTable>();
    bonds.issuer.push(issuer);
    bonds.holder.push(BOND_PLAYER_HOLDER);
    bonds.face.push(face);
    bonds.interest.push(0);
    bonds.behind_weeks.push(0);
    bonds.overdue.push(0);
    bonds.count() - 1
}

/// One week's interest of a new player-held bond, as the credit system serves and pays it.
fn one_week_of_interest(sim: &mut Simulation, issuer: i32, face: i64) -> i64 {
    served_interest(sim, issuer, face)
}

/// The nation's capital node and its continent.
fn capital(sim: &Simulation, nation: i32) -> (i32, i32) {
    let s = &sim.context().services;
    let nodes = s.get::<NodeTable>();
    let node = s.get::<NodeBanks>().nation_node(nodes, nation);
    (node, nodes.continent[node as usize])
}

/// New coins for `account` (the wallet or a node's households), with the continent's supply.
fn new_coins(sim: &mut Simulation, account: Account, coins: i64) {
    let (_, continent) = capital(sim, 0);
    let world = &mut sim.context_mut().world;
    match account {
        Account::BankReserve(n) => world.get_mut::<BankState>().reserve[n as usize] += coins,
        Account::Households(node) => world.get_mut::<HouseholdCash>().cash[node as usize] += coins,
        _ => unreachable!("new coins for a wallet or households"),
    }
    common::credibility::add_supply(world, continent as usize, coins);
}

/// Runs to week 51 with `prepare` (same in every run), then queues `debt` for nation 0, to be
/// settled in `finish_turn` after every system of the week, and steps week 51.
fn year_end_with(
    prepare: impl Fn(&mut Simulation),
    debt: Option<(Account, Account, DebtKind, i64)>,
) -> Simulation {
    let mut sim = build_sample(&[]);
    run_to(&mut sim, 51);
    prepare(&mut sim);
    if let Some((debtor, creditor, kind, outstanding)) = debt {
        let (_, currency) = capital(&sim, 0);
        let table = sim.context_mut().world.get_mut::<ContractTable>();
        table.intermediation.debts.push(Debt {
            debtor,
            creditor,
            currency,
            kind,
            accrual_turn: 50,
            row: None,
            outstanding,
        });
    }
    sim.step().expect("week 51");
    sim
}

/// What a debt of the week before is settled for: it opens the week with one week's interest.
fn a_week_late(sim: &Simulation, kind: LateDebt, owed: i64) -> i64 {
    let config = config(sim);
    let rate = base_rate(config) * config.statutory_shares[kind];
    let interest = BondRate::agreed(rate).weekly(owed);
    assert!(interest > 0, "a late debt bears interest");
    owed + interest
}

/// Nation 0's wallet. (The journal of a quarter's last week is archived as the turn ends.)
fn wallet_of(sim: &Simulation) -> i64 {
    sim.world().get::<BankState>().reserve[0]
}

#[test]
fn every_nation_starts_fully_credible() {
    let sim = build_sample(&[]);
    let c = cred(&sim);
    assert!(c.nation_count() > 0);
    for n in 0..c.nation_count() {
        assert_eq!((c.base[n], c.bonus[n], c.fiscal[n]), (1000, 0, 1000));
        assert_eq!(c.fineness[n], 1000);
        assert_eq!(c.coin(n), 1000);
    }
}

#[test]
fn snapshot_is_taken_before_the_new_years_mint() {
    let mut sim = build_sample(&[]);
    run_to(&mut sim, 51);
    // 4,000,000 under the target: more than the week's receipts and the grant of the crown's purse at
    // the close of the week give, so the year ends short, and less than the new year's mint gives.
    let over = excess(&sim, 0);
    assert!(over >= 0);
    take_from_wallet(&mut sim, 0, over + 4_000_000);
    sim.step().expect("week 51");
    let snapshot = cred(&sim).year_end_excess[0];
    assert!(snapshot < 0, "the snapshot reads a deficit: {snapshot}");
    assert_eq!(
        cred(&sim).year_end_target[0],
        sim.world().get::<BankState>().reserve[0] - excess(&sim, 0)
    );
    sim.step().expect("new year");
    assert_eq!(cred(&sim).deficit_years[0], 1);
    // The new year's mint refills the wallet: a read after it would have seen no deficit.
    let after = excess(&sim, 0);
    assert!(
        after >= 0,
        "the mint lifted the wallet over its target: {after}"
    );
}

#[test]
fn a_week_51_refund_that_empties_the_wallet_is_a_deficit_year() {
    // Finding 2: the snapshot is taken after `finish_turn` pays the week's tax refunds.
    let wallet = Account::BankReserve(0);
    let rich = |sim: &mut Simulation| {
        let target = sim.world().get::<BankState>().reserve[0] - excess(sim, 0);
        new_coins(sim, wallet, target.max(0) * 2 + 100_000_000);
    };
    let plain = year_end_with(rich, None);
    let over = excess(&plain, 0);
    assert!(over >= 0, "the wallet ends the year over its target");
    assert_eq!(cred(&plain).year_end_excess[0], over);
    let g = (0..plain.world().get::<GroupTable>().count())
        .find(|&g| plain.world().get::<GroupTable>().is_player[g] == 0)
        .expect("a group") as i32;
    // 10,000,000 over the excess: a shortfall the crown's purse can fill would be no deficit.
    let refund = over + 10_000_000;
    let company = Account::Group(g);
    let sim = year_end_with(rich, Some((wallet, company, DebtKind::TaxRefund, refund)));
    // `finish_turn` alone pays the debt, so the runs differ by the refund with its interest and by
    // what the crown's purse grants the shorter wallet.
    let granted = |sim: &Simulation| sim.world().get::<Fiscal>().published[0].crown_granted;
    assert_eq!(
        wallet_of(&plain) - wallet_of(&sim),
        a_week_late(&plain, LateDebt::CompanyTaxRefund, refund) - (granted(&sim) - granted(&plain)),
        "the refund is paid in week 51"
    );
    let end = excess(&sim, 0);
    assert!(
        end < 0,
        "the refund leaves the wallet under its target: {end}"
    );
    assert_eq!(cred(&sim).year_end_excess[0], end);
    let mut sim = sim;
    sim.step().expect("new year");
    assert_eq!(cred(&sim).deficit_years[0], 1);
}

/// Empties nation 0's wallet into its capital's households and makes those rich.
fn make_poor(sim: &mut Simulation) {
    let (node, _) = capital(sim, 0);
    let coins = sim.world().get::<BankState>().reserve[0].max(0);
    let moved = transfer(
        &mut sim.context_mut().world,
        Account::BankReserve(0),
        Account::Households(node),
        coins,
        TransferKind::Wage,
    );
    assert_eq!(moved, coins);
    let target = coins - excess(sim, 0);
    new_coins(
        sim,
        Account::Households(node),
        target.max(0) * 2 + 100_000_000,
    );
}

#[test]
fn week_51_arrears_that_refill_the_wallet_make_a_sound_year() {
    // Finding 2: tax arrears collected in `finish_turn` count for the year they are paid in.
    let wallet = Account::BankReserve(0);
    let poor = |sim: &mut Simulation| {
        assert_eq!(state_debt(sim.world(), 0), 0, "no pledge takes a part");
        make_poor(sim);
    };
    let plain = year_end_with(poor, None);
    let under = excess(&plain, 0);
    assert!(under < 0, "the wallet ends the year under its target");
    assert_eq!(cred(&plain).year_end_excess[0], under);
    let (node, _) = capital(&plain, 0);
    let payer = Account::Households(node);
    let sim = year_end_with(poor, Some((payer, wallet, DebtKind::Toll, -under)));
    assert_eq!(
        wallet_of(&sim) - wallet_of(&plain),
        -under,
        "the arrears are paid in week 51"
    );
    let end = excess(&sim, 0);
    assert!(end >= 0, "the arrears lift the wallet to its target: {end}");
    assert_eq!(cred(&sim).year_end_excess[0], end);
    let mut sim = sim;
    sim.step().expect("new year");
    assert_eq!(cred(&sim).deficit_years[0], 0);
}

/// Package C1b, A4: with a bond, a part of the same arrears goes on into the debt fund at the close.
#[test]
fn week_51_arrears_of_an_indebted_nation_are_split_with_its_fund() {
    let wallet = Account::BankReserve(0);
    let poor = |sim: &mut Simulation| {
        fiscal::push_player_state_bond(sim, 0, 10_400_000);
        make_poor(sim);
    };
    let plain = year_end_with(poor, None);
    let (node, _) = capital(&plain, 0);
    let payer = Account::Households(node);
    let toll = 1_000_000;
    let sim = year_end_with(poor, Some((payer, wallet, DebtKind::Toll, toll)));
    let to_wallet = wallet_of(&sim) - wallet_of(&plain);
    let to_fund = fiscal::fund_of(&sim, 0) - fiscal::fund_of(&plain, 0);
    let paid = a_week_late(&plain, LateDebt::Toll, toll);
    assert_eq!(to_wallet + to_fund, paid);
    let carried = |sim: &Simulation| fiscal::fiscal(sim).remainder[0];
    let pledged = to_fund * 1000 + carried(&sim) - carried(&plain);
    let pledge = config(&sim).fiscal.pledge_permille;
    assert!(pledge > 0);
    assert_eq!(pledged, paid * pledge, "the odd permille is carried");
}

#[test]
fn deficit_run_resets_on_a_sound_year() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).year_end_excess[0] = -1;
    new_year(&mut sim);
    new_year(&mut sim);
    assert_eq!(cred(&sim).deficit_years[0], 2);
    assert_eq!(cred(&sim).sound_years[0], 0);
    cred_mut(&mut sim).year_end_excess[0] = 0;
    new_year(&mut sim);
    assert_eq!(cred(&sim).deficit_years[0], 0);
    assert_eq!(cred(&sim).sound_years[0], 1);
}

#[test]
fn clean_years_earn_the_bonus_up_to_a_tenth() {
    let mut sim = build_sample(&[]);
    sound_snapshot(&mut sim);
    let step = config(&sim).credibility.bonus_step_permille;
    assert!(step > 0);
    for year in 1..=30 {
        new_year(&mut sim);
        assert_eq!(cred(&sim).bonus[0], (year * step).min(100), "year {year}");
    }
    assert_eq!(cred(&sim).clean_years[0], 30);
}

#[test]
fn coin_value_is_its_metal_with_the_clean_bonus() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).bonus[0] = 50;
    assert_eq!(coin_value(cred(&sim), 0, 900, 1000), 945);
    cred_mut(&mut sim).base[0] = 500;
    assert_eq!(coin_value(cred(&sim), 0, 900, 1000), 945);
    assert_eq!(coin_value(cred(&sim), -1, 900, 1000), 900);
}

#[test]
fn bond_interest_carries_the_spread() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).fiscal[0] = 500;
    let rate = config(&sim).state_bond_interest;
    let plain = rate.mul_int(5200) / 52;
    let accrued = one_week_of_interest(&mut sim, !0, 5200);
    let spread = bond_spread(500, config(&sim).credibility.bond_spread_permille);
    assert_eq!(accrued, plain + weekly_spread(5200, spread));
    assert!(accrued > plain, "half the fiscal score costs a spread");
}

#[test]
fn company_bonds_carry_no_spread() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).fiscal.fill(0);
    let groups = sim.world().get::<GroupTable>();
    let g = (0..groups.count())
        .filter(|&g| groups.is_player[g] == 0)
        .max_by_key(|&g| groups.cash[g])
        .expect("a group") as i32;
    let rate = config(&sim).company_bond_interest;
    let accrued = one_week_of_interest(&mut sim, g, 5200);
    assert_eq!(accrued, rate.mul_int(5200) / 52);
}

#[test]
fn targets_follow_the_path_not_the_supply() {
    let mut sim = build_sample(&[]);
    let nations = cred(&sim).nation_count() as i32;
    for n in 0..nations as usize {
        crate::common::fiscal::give_expected(&mut sim, n, 4_000_000);
    }
    let before: Vec<(i64, i64)> = (0..nations)
        .map(|n| (excess(&sim, n), room(&sim, n)))
        .collect();
    assert!(before.iter().all(|b| b.1 > 0), "a room to compare");
    let path = sim.world().get::<Coinage>().path_target.clone();
    for supply in &mut sim
        .context_mut()
        .world
        .get_mut::<CurrencyState>()
        .coin_supply
    {
        *supply += *supply / 10;
    }
    assert_eq!(sim.world().get::<Coinage>().path_target, path);
    let after: Vec<(i64, i64)> = (0..nations)
        .map(|n| (excess(&sim, n), room(&sim, n)))
        .collect();
    // The room is unchanged when the supply grows, and it rises when `E` is doubled (A3).
    assert_eq!(before, after);
    for n in 0..nations as usize {
        crate::common::fiscal::give_expected(&mut sim, n, 8_000_000);
    }
    for (n, wide) in before.iter().enumerate() {
        assert!(room(&sim, n as i32) > wide.1, "nation {n}");
    }
}

#[test]
fn missed_payment_zeroes_the_fiscal_score() {
    let mut sim = build_sample(&[]);
    sound_snapshot(&mut sim);
    cred_mut(&mut sim).bonus[0] = 50;
    cred_mut(&mut sim).behind_at_year_end[0] = 1;
    new_year(&mut sim);
    let (c, k) = (cred(&sim), &config(&sim).credibility);
    assert!(k.fall_permille > 0 && k.bonus_step_permille > 0);
    assert_eq!(c.fiscal[0], 1000 - k.fall_permille);
    assert_eq!(c.base[0], 1000);
    assert_eq!(c.bonus[0], (50 + k.bonus_step_permille).min(100));
}

#[test]
fn behind_now_is_copied_at_the_year_end() {
    let mut sim = build_sample(&[]);
    // A bond whose weekly principal no wallet of the sample can pay.
    add_bond(&mut sim, !0, 100_000_000_000_000);
    run_to(&mut sim, 52);
    let c = cred(&sim);
    assert_eq!(c.behind_now[0], 1, "an empty wallet misses the payment");
    assert_eq!(c.behind_at_year_end[0], 1);
}

#[test]
fn coin_base_does_not_rise_in_a_year_that_began_with_a_debasement() {
    let mut sim = build_sample(&[]);
    sound_snapshot(&mut sim);
    cred_mut(&mut sim).base[0] = 800;
    cred_mut(&mut sim).debased_this_year[0] = 1;
    new_year(&mut sim);
    assert_eq!(cred(&sim).base[0], 800);
    assert_eq!(cred(&sim).debased_this_year[0], 0);
    new_year(&mut sim);
    let rise = config(&sim).credibility.rise_permille;
    assert!(rise > 0);
    assert_eq!(cred(&sim).base[0], (800 + rise).min(1000));
}

#[test]
fn coin_base_never_goes_under_its_floor() {
    for (floor, expected) in [
        (400, [800, 600, 400, 400, 400]),
        (300, [800, 600, 400, 300, 300]),
    ] {
        let mut base = 1000;
        let seen: Vec<i64> = (0..5)
            .map(|_| {
                base = step_coin_base(base, true, 20, 200, floor);
                base
            })
            .collect();
        assert_eq!(seen, expected, "floor {floor}");
        // The same years with the keys of a world built with that floor (the debasement that
        // applies the fall is Task 3; C1 reads the keys).
        let line = format!("credibility.coin_floor_permille,{floor}");
        let sim = build_sample(&[line.as_str(), "credibility.debase_fall_permille,200"]);
        let k = &config(&sim).credibility;
        assert_eq!(k.coin_floor_permille, floor);
        let mut base = 1000;
        let seen: Vec<i64> = (0..5)
            .map(|_| {
                base = step_coin_base(
                    base,
                    true,
                    k.rise_permille,
                    k.debase_fall_permille,
                    k.coin_floor_permille,
                );
                base
            })
            .collect();
        assert_eq!(seen, expected, "world with floor {floor}");
    }
}

#[test]
fn debt_alone_leaves_the_coin_at_full_value() {
    let mut sim = build_sample(&["credibility.bonus_step_permille,0"]);
    sound_snapshot(&mut sim);
    let c = cred_mut(&mut sim);
    c.year_end_debt_ratio[0] = 1000;
    c.year_end_excess[0] = -1;
    c.deficit_years[0] = 3;
    new_year(&mut sim);
    let c = cred(&sim);
    assert_eq!(c.deficit_years[0], 4);
    assert_eq!(c.coin(0), 1000);
    assert_eq!(coin_value(c, 0, 1000, 1000), 1000);
    assert!(c.fiscal[0] < 1000);
}

#[test]
fn debasement_alone_leaves_the_spread_at_zero() {
    let mut sim = build_sample(&[]);
    sound_snapshot(&mut sim);
    cred_mut(&mut sim).fineness[0] = 900;
    new_year(&mut sim);
    assert_eq!(cred(&sim).fiscal[0], 1000);
    let rate = config(&sim).state_bond_interest;
    let accrued = one_week_of_interest(&mut sim, !0, 5200);
    assert_eq!(accrued, rate.mul_int(5200) / 52);
}

#[test]
fn coin_value_test_of_4b_is_rewritten() {
    let sim = build_sample(&[]);
    let c = cred(&sim);
    for issuer in -1..c.nation_count() as i32 {
        assert_eq!(coin_value(c, issuer, 1000, 1000), 1000, "issuer {issuer}");
    }
}

#[test]
fn credibility_config_out_of_range_is_refused() {
    for line in [
        "credibility.rise_permille,-1",
        "credibility.fall_permille,1001",
        "credibility.bonus_step_permille,-1",
        "credibility.bond_spread_permille,1001",
        "credibility.debase_fall_permille,-1",
        "credibility.coin_floor_permille,0",
        "credibility.coin_floor_permille,1001",
        "coinage.standard_min_share_permille,-1",
        "coinage.standard_min_share_permille,1001",
        "coinage.standard_margin_permille,-1",
        "coinage.standard_margin_permille,1001",
        "coinage.debase_step_permille,0",
        "coinage.debase_deficit_years,0",
        "coinage.min_fineness_permille,0",
        "coinage.remint_share_permille,1001",
        "coinage.remint_first_permille,-1",
        "coinage.debase_emergency_debt_permille,1001",
        "coinage.deep_deficit_permille,-1",
        "emergency.chance_permille,1001",
        "emergency.years,0",
        "emergency.cost_permille,-1",
        "emergency.bullion_sale_permille,1001",
        "coinage.coins_per_solith,0",
        "coinage.coins_per_argen,0",
        "coinage.coins_per_argen,-80",
        "bank.initial_reserve_permille,-1",
        "bank.state_reserve_target_permille,-1",
    ] {
        assert!(
            SimulationBuilder::from_data(&sample_config(&[line]), 42).is_err(),
            "{line}"
        );
    }
    assert!(SimulationBuilder::from_data(
        &sample_config(&["credibility.coin_floor_permille,1"]),
        42
    )
    .is_ok());
}

#[test]
fn a_save_with_bad_credibility_is_refused() {
    let spoil: [fn(&mut Credibility); 26] = [
        |c| c.remint_gain[0] = -1,
        |c| c.recoin_metal[0] = -1,
        |c| c.start_supply[0] = -1,
        |c| c.standard_minted[0] = -1,
        |c| c.extra_pieces[0] = -1,
        |c| c.extra_pieces[0] = 1,
        |c| c.fineness[0] = 1100,
        |c| c.trust[0] = 0,
        |c| c.trust[0] = 1001,
        |c| c.quality[0] = 0,
        |c| c.standard_fineness[0] = 0,
        |c| c.year_end_debt_ratio[0] = -1,
        |c| c.year_end_target[0] = -1,
        |c| c.unsold_bonds[0] = -1,
        |c| c.remint_gain[0] = fes_sim::economy::coinage::COIN_LIMIT + 1,
        |c| c.entrusted_sum[0] = -1,
        |c| c.term_written_off[0] = -1,
        |c| c.term_principal_sum[0] = -1,
        |c| c.player_cut_sum[0] = -1,
        |c| c.debt_netted_sum[0] = -1,
        |c| c.last_placeable[0] = -1,
        |c| c.base[0] = 1001,
        |c| c.emergency_kind[0] = 1,
        |c| c.emergency_weeks_left[0] = 1,
        |c| c.bill_dropped[0] = -1,
        |c| c.crown_sales[0] = -1,
    ];
    let load = |sim: &Simulation| {
        let s = &sim.context().services;
        Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
    };
    for (i, spoil) in spoil.into_iter().enumerate() {
        let mut sim = build_sample(&[]);
        assert!(load(&sim).is_ok(), "the unspoiled save loads");
        spoil(cred_mut(&mut sim));
        assert!(load(&sim).is_err(), "spoil {i}");
    }
}

#[test]
fn credibility_is_saved_and_loaded() {
    let mut sim = build_sample(&[]);
    let c = cred_mut(&mut sim);
    c.base[0] = 640;
    c.bonus[0] = 35;
    c.fiscal[0] = 410;
    c.deficit_years[0] = 2;
    c.debased_this_year[0] = 1;
    c.year_end_excess[0] = -7;
    let before = cred(&sim).clone();
    let bytes = sim.save();
    let s = &sim.context().services;
    let loaded = Simulation::load((*s.database).clone(), (*s.map).clone(), &bytes).expect("load");
    assert_eq!(loaded.world().get::<Credibility>(), &before);
}
