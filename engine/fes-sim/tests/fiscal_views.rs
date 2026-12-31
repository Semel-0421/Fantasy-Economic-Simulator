//! Plan 4c package C1b Task 8: the fiscal figures fixed at a year's close and their view (A10).
use crate::common::build_sample;
use crate::common::fiscal::{
    cap_of, crown_of, drain_wallet, fill_purse, fiscal, fiscal_mut, fund_of, grants,
    indebted_world, lending_free, player_room, push_player_state_bond, raw_excess_of, service_due,
    service_paid, turn_records,
};
use fes_core::QualityGrade;
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::fiscal::FiscalYear;
use fes_sim::economy::fiscal_math::{debt_ratio, tax_cover};
use fes_sim::economy::markets::consign_sovereign;
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{views, Simulation};

fn step_to(sim: &mut Simulation, turn: i32) {
    while sim.turn() < turn {
        sim.step().expect("step");
    }
}

fn published(sim: &Simulation) -> Vec<FiscalYear> {
    let nations = views::fiscal(sim.context()).nations;
    nations.into_iter().map(|n| n.published).collect()
}

#[test]
fn a_nation_without_debt_shows_no_tax_cover() {
    let mut sim = build_sample(&["credit.state_debt_permille,0"]);
    assert!(published(&sim).iter().all(|p| p.year == -1));
    for (turn, year) in [(13, 0), (52, 0)] {
        step_to(&mut sim, turn);
        for p in published(&sim) {
            assert_eq!(p.year, year);
            assert!(p.expected > 0 && p.receipts > 0);
            assert_eq!((p.tax_cover, p.service_due, p.debt_ratio), (None, 0, 0));
        }
    }
}

#[test]
fn the_view_shows_what_the_state_uses() {
    let mut sim = indebted_world();
    step_to(&mut sim, 52);
    let figures = published(&sim);
    assert_eq!(figures.len(), fiscal(&sim).nation_count());
    for (n, p) in figures.iter().enumerate() {
        assert_eq!(p.year, 0);
        assert_eq!(p.expected, fiscal(&sim).expected[n]);
        assert_eq!(p.receipts, fiscal(&sim).last_receipts[n]);
        assert_eq!(p.pledge_cap, cap_of(&sim, n));
        assert_eq!(p.room, player_room(&sim, n));
        let due = service_due(&sim, n, &[]);
        assert!(due > 0, "the nation has a bond");
        assert_eq!(p.service_due, due);
        assert_eq!(p.tax_cover, tax_cover(due, p.expected, 250));
        assert_eq!(p.debt_ratio, debt_ratio(due, p.expected, 250));
        assert!(p.debt_ratio * p.tax_cover.unwrap() <= 1_000_000);
        assert_eq!(
            (p.fund, p.arrears),
            (fund_of(&sim, n), fiscal(&sim).arrears[n])
        );
    }
}

#[test]
fn the_view_shows_what_the_accounts_hold_now() {
    let mut sim = indebted_world();
    fill_purse(&mut sim, 0, 7_000);
    fiscal_mut(&mut sim).arrears[0] = 3;
    let nations = views::fiscal(sim.context()).nations;
    for (n, row) in nations.iter().enumerate() {
        assert_eq!(row.nation, n as i32);
        assert_eq!(
            (row.fund_now, row.crown_now),
            (fund_of(&sim, n), crown_of(&sim, n))
        );
        assert_eq!(row.behind_now, n == 0);
    }
    assert!(nations[0].crown_now >= 7_000);
}

#[test]
fn the_figures_do_not_move_inside_a_year() {
    let mut sim = indebted_world();
    step_to(&mut sim, 52);
    let fixed = published(&sim);
    let mut funds = Vec::new();
    for _ in 0..51 {
        sim.step().expect("step");
        assert_eq!(published(&sim), fixed, "turn {}", sim.turn());
        let now = views::fiscal(sim.context()).nations[0].fund_now;
        assert_eq!(now, fund_of(&sim, 0));
        funds.push(now);
    }
    assert!(funds.iter().any(|&f| f != funds[0]), "the fund moved");
    sim.step().expect("week 51");
    assert!(published(&sim).iter().all(|p| p.year == 1));
}

#[test]
fn the_sources_of_service_sum_to_what_was_paid() {
    let mut sim = lending_free(indebted_world());
    let nations = fiscal(&sim).nation_count();
    for year in 0..2 {
        let mut paid = vec![(0, 0); nations];
        // This world starts in week 26 of year 0 and gets its bonds then: no service came before.
        while sim.turn() < 52 * (year + 1) {
            sim.step().expect("step");
            let records = turn_records(&sim);
            for (n, (fund, wallet)) in paid.iter_mut().enumerate() {
                let (f, w) = service_paid(&records, n);
                *fund += f;
                *wallet += w;
            }
        }
        for (p, (fund, wallet)) in published(&sim).iter().zip(paid) {
            assert_eq!(p.year, year);
            assert!(fund + wallet > 0, "year {year} has service");
            assert_eq!(p.paid_from_fund, fund);
            assert_eq!(p.paid_from_excess + p.paid_under_target, wallet);
        }
        let f = fiscal(&sim);
        assert!(f.paid_from_fund.iter().all(|&c| c == 0), "a new count");
        assert!(f.crown_received.iter().all(|&c| c == 0), "a new count");
    }
}

/// One nation's year as the journal and the weeks' ends have it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Totals {
    fund: i64,
    excess: i64,
    under_target: i64,
    received: i64,
    granted: i64,
    spent: i64,
    behind: i32,
}

impl Totals {
    fn add_week(&mut self, sim: &Simulation, nation: usize, excess: i64) {
        let records = turn_records(sim);
        let purse = Account::CrownPurse(nation as i32);
        let sum = |keep: &dyn Fn(&Record) -> bool| -> i64 {
            records.iter().filter(|r| keep(r)).map(|r| r.amount).sum()
        };
        let (fund, wallet) = service_paid(&records, nation);
        let above = wallet.min(excess.max(0));
        self.fund += fund;
        self.excess += above;
        self.under_target += wallet - above;
        self.received += sum(&|r| r.payee == purse && r.payer != purse);
        self.granted += grants(&records, nation).iter().sum::<i64>();
        self.spent += sum(&|r| r.payer == purse && r.kind == TransferKind::Purchase);
        self.behind += i32::from(fiscal(sim).arrears[nation] > 0);
    }
}

impl From<&FiscalYear> for Totals {
    fn from(p: &FiscalYear) -> Self {
        Self {
            fund: p.paid_from_fund,
            excess: p.paid_from_excess,
            under_target: p.paid_under_target,
            received: p.crown_received,
            granted: p.crown_granted,
            spent: p.crown_spent,
            behind: p.weeks_behind,
        }
    }
}

/// Puts nation 0's court at its bullion target and a noble's plate on its market.
fn offer_plate_to_the_court(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let node = ctx.services.get::<NodeBanks>().nation_node(nodes, 0) as usize;
    let (market, continent) = (nodes.core[node] as usize, nodes.continent[node] as usize);
    ctx.world.get_mut::<Coinage>().path_target[continent] = 0;
    let db = &ctx.services.database;
    let plate = db.try_get_good("argen_plate", QualityGrade::Mid).unwrap().0;
    let markets = ctx.world.get::<MarketStore>();
    let cell = markets.try_find_cell(market, plate).expect("a cell");
    let price = markets.price[cell];
    let noble = Account::Noble(node as i32);
    assert!(consign_sovereign(ctx, cell, noble, 1, price));
}

#[test]
fn the_first_years_figures_count_from_week_zero() {
    let mut sim = lending_free(build_sample(&[]));
    assert_eq!(sim.turn(), 0);
    let nations = fiscal(&sim).nation_count();
    for n in 0..nations {
        // The last nation owes more a week than its fund holds.
        let face = if n + 1 == nations {
            100_000_000
        } else {
            10_400_000
        };
        push_player_state_bond(&mut sim, n, face);
    }
    let mut totals = vec![Totals::default(); nations];
    let mut early = totals.clone();
    while sim.turn() < 52 {
        // Before the first estimate: the last nation loses its coins twice, the first court buys.
        if [2, 6].contains(&sim.turn()) {
            drain_wallet(&mut sim, nations - 1);
        } else if sim.turn() < 6 {
            fill_purse(&mut sim, 0, 1_000_000);
            offer_plate_to_the_court(&mut sim);
        }
        sim.open_week().expect("opens").expect("no scenario");
        let excess: Vec<i64> = (0..nations).map(|n| raw_excess_of(&sim, n)).collect();
        sim.step().expect("step");
        for (n, total) in totals.iter_mut().enumerate() {
            total.add_week(&sim, n, excess[n]);
        }
        if sim.turn() == 12 {
            early.clone_from(&totals);
        }
    }
    let figures = published(&sim);
    for (n, (p, total)) in figures.iter().zip(&totals).enumerate() {
        assert_eq!(&Totals::from(p), total, "nation {n}");
    }
    // Every counter moved before the first publication, so a count that restarts there is seen.
    let any = |of: fn(&Totals) -> i64| early.iter().any(|t| of(t) > 0);
    assert!(any(|t| t.excess) && any(|t| t.under_target), "{early:?}");
    assert!(any(|t| t.received) && any(|t| t.granted), "{early:?}");
    assert!(any(|t| t.fund) && any(|t| t.spent), "{early:?}");
    assert!(any(|t| i64::from(t.behind)), "{early:?}");
}

#[test]
fn closed_figures_survive_a_save() {
    let mut sim = indebted_world();
    step_to(&mut sim, 51);
    fill_purse(&mut sim, 0, 7_000);
    step_to(&mut sim, 53);
    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("loads");
    let view = views::fiscal(sim.context());
    assert!(view.nations[0].published.crown_received >= 7_000);
    assert_eq!(view, views::fiscal(loaded.context()));
}

#[cfg(feature = "serde")]
#[test]
fn the_fiscal_view_round_trips() {
    let mut sim = indebted_world();
    step_to(&mut sim, 52);
    let view = views::fiscal(sim.context());
    assert!(view.nations.iter().all(|n| n.published.tax_cover.is_some()));
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(
        serde_json::from_str::<views::FiscalView>(&json).unwrap(),
        view
    );
}
