//! A section with a state the engine cannot have written is refused, and the check panics on none.
use super::*;
use crate::stats::macro_accounts::gdp::{Income, Production};
use crate::stats::macro_accounts::lines::{boundary_line, BoundaryLine};
use crate::stats::macro_accounts::money::{Money, RealRates};
use crate::stats::macro_accounts::real::Real;
use crate::stats::macro_accounts::record::BoundaryTotals;
use crate::stats::macro_accounts::{MacroFigures, MacroPeriod};
use crate::stats::regional::RegionalTotals;
use crate::stats::series::demand_moments::DemandMoments;
use crate::stats::series::idle::IdleTotals;
use crate::stats::series::okun::OkunMoments;
use crate::world::NodeTable;
use fes_core::{Fx, WorldLevel};

type Change = (&'static str, fn(&mut WorldState));

fn load(world: &mut WorldState, saved: &RawSection) -> Result<(), SimError> {
    let section = RawSection {
        key: saved.key.clone(),
        version: saved.version,
        bytes: saved.bytes.as_slice(),
    };
    load_section(world, &section)
}

/// Two closed quarters and a running one, and a state with a bond whatever the play brought.
fn played() -> crate::Simulation {
    let mut sim = crate::stats::journal_tests::fixture();
    for _ in 0..28 {
        sim.step().unwrap();
    }
    let rates = &mut sim.context_mut().world.stats_series.rates;
    if rates.rate.is_empty() {
        rates.observe(1, &BTreeMap::from([(!0, (0, 1))]));
    }
    sim
}

/// Saves the played world with each change in turn and loads it.
fn check(changes: &[Change], refused: bool) {
    let mut sim = played();
    let world = &mut sim.context_mut().world;
    let good = save_section(world);
    let mut wrong = Vec::new();
    for (name, change) in changes {
        change(world);
        let bad = save_section(world);
        assert!(bad.bytes != good.bytes, "{name} changes nothing");
        let loaded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| load(world, &bad)));
        let right = match loaded {
            Ok(Err(SimError::Invalid(_))) => refused,
            Ok(Ok(())) => !refused,
            _ => false,
        };
        if !right {
            wrong.push(*name);
        }
        load(world, &good).unwrap();
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

fn refuse(changes: &[Change]) {
    check(changes, true);
}

fn world_stocks(world: &mut WorldState) -> &mut RegionalTotals {
    let quarter = world.regional_evidence.quarters.back_mut().unwrap();
    quarter.by_scope.get_mut(&Scope::World).unwrap()
}

#[test]
fn money_classes() {
    refuse(&[
        ("least sum", |w| {
            world_stocks(w).overdrawn_sum_q16 = i128::MIN
        }),
        ("least close", |w| {
            world_stocks(w).overdrawn_close_q16 = i128::MIN
        }),
        ("sum in no class", |w| world_stocks(w).held_sum_q16 += 1),
        ("class above the sum", |w| {
            world_stocks(w).outside_sum_q16 += 1
        }),
        ("class above the close", |w| {
            world_stocks(w).demand_close_q16 -= 1
        }),
        ("past the bound", |w| {
            let stocks = world_stocks(w);
            stocks.held_sum_q16 += 1 << 120;
            stocks.outside_sum_q16 += 1 << 120;
        }),
    ]);
}

fn idle_row(world: &mut WorldState) -> &mut IdleTotals {
    let rows = &mut world.stats_series.idle.quarters.back_mut().unwrap().rows;
    let mut rows = rows.values_mut();
    rows.find(|row| row.run_weeks > 0).unwrap()
}

#[test]
fn idle_weeks() {
    refuse(&[
        ("sum past i64", |w| {
            idle_row(w).idle_weeks = [i64::MAX, 1, 0, 0, 0]
        }),
        ("too many weeks", |w| {
            *idle_row(w) = IdleTotals {
                capacity_weeks: i64::MAX / 2,
                run_weeks: i64::MAX / 2,
                ..Default::default()
            }
        }),
        ("a week without a reason", |w| {
            idle_row(w).capacity_weeks += 1
        }),
        ("negative", |w| idle_row(w).made_units = -1),
        ("capacity without a week", |w| {
            *idle_row(w) = IdleTotals {
                capacity_units: 999,
                ..Default::default()
            }
        }),
        ("rows of no week", |w| {
            let log = &mut w.stats_series.idle;
            log.current = Default::default();
            log.current.rows.insert((0, 0), IdleTotals::default());
        }),
    ]);
}

/// Adds a figure of the first quarter of year 9 for the scope.
fn publish(world: &mut WorldState, scope: Scope, figures: MacroFigures) {
    world.stats_series.figures.push(MacroPeriod {
        year: 9,
        quarter: 1,
        by_scope: [(scope, figures)].into(),
    });
}

fn with_money(world: &mut WorldState, scope: Scope, money: Money) {
    let figures = MacroFigures {
        money,
        ..Default::default()
    };
    publish(world, scope, figures);
}

fn with_real(world: &mut WorldState, gdp: i128, deflator: Fx) {
    let real = Real {
        gdp,
        goods_deflator: deflator,
        deflator,
    };
    let figures = MacroFigures {
        real: Some(real),
        ..Default::default()
    };
    publish(world, Scope::World, figures);
}

fn with_output(world: &mut WorldState, output: i128, income: i128) {
    let figures = MacroFigures {
        production: Production {
            market_output: output,
            ..Default::default()
        },
        income: Income {
            retained_and_margin: income,
            ..Default::default()
        },
        ..Default::default()
    };
    publish(world, Scope::World, figures);
}

/// The first node of a nation or a region; the save has them in level order.
fn seat(world: &WorldState, region: bool) -> i32 {
    let scopes = &world.regional_evidence.quarters[0].by_scope;
    let mut nodes = scopes.keys().filter_map(|scope| match scope {
        Scope::Region(node) if region => Some(*node),
        Scope::Nation(node) if !region => Some(*node),
        _ => None,
    });
    nodes.next().unwrap()
}

#[test]
fn published_figures() {
    refuse(&[
        ("real of nothing", |w| with_real(w, 0, Fx::ONE)),
        ("negative real", |w| with_real(w, -1, Fx::ONE)),
        ("no deflator", |w| with_real(w, 5, Fx::ZERO)),
        ("two sides apart", |w| with_output(w, 7, 6)),
        ("past the bound", |w| with_output(w, i128::MAX, i128::MAX)),
        ("least output", |w| with_output(w, i128::MIN, i128::MIN)),
        ("negative money", |w| {
            let money = Money {
                m1_mean_q16: -1,
                ..Default::default()
            };
            with_money(w, Scope::World, money);
        }),
        ("greatest real balances", |w| {
            let money = Money {
                real_balances_q16: Some(i128::MAX),
                ..Default::default()
            };
            with_money(w, Scope::World, money);
        }),
        ("m2 under m1", |w| {
            let money = Money {
                m1_mean_q16: 2,
                m2_mean_q16: 1,
                ..Default::default()
            };
            with_money(w, Scope::World, money);
        }),
        ("a nation that issues", |w| {
            let money = Money {
                m0_mean_q16: Some(1),
                ..Default::default()
            };
            with_money(w, Scope::Nation(seat(w, false)), money);
        }),
        ("rates of a region", |w| {
            let figures = MacroFigures {
                rates: Some(RealRates::default()),
                ..Default::default()
            };
            publish(w, Scope::Region(seat(w, true)), figures);
        }),
        ("negative units", |w| {
            let mut figures = MacroFigures::default();
            figures.memo.unpriced_input_units = -1;
            publish(w, Scope::World, figures);
        }),
    ]);
}

fn boundary_row(world: &mut WorldState, line: BoundaryLine) -> &mut BoundaryTotals {
    let quarter = world.stats_series.boundary.quarters.back_mut().unwrap();
    quarter.rows.entry((0, line as u8)).or_default()
}

#[test]
fn boundary_flows() {
    refuse(&[
        ("rows of no week", |w| {
            let current = &mut w.stats_series.boundary.current;
            (current.year, current.quarter, current.weeks) = (0, 0, 0);
        }),
        ("negative wages", |w| {
            boundary_row(w, BoundaryLine::PrivateWages).local = -1
        }),
        ("negative reference", |w| {
            boundary_row(w, BoundaryLine::Dividends).reference_q16 = -1
        }),
        ("past the shift", |w| {
            boundary_row(w, BoundaryLine::Construction).local = i128::MAX
        }),
        ("least tax", |w| {
            boundary_row(w, BoundaryLine::CompanyTax).local = i128::MIN
        }),
        ("rows whose sum is past the bound", |w| {
            for line in [BoundaryLine::PrivateWages, BoundaryLine::Construction] {
                boundary_row(w, line).reference_q16 = i128::MAX / 2 + 1;
            }
        }),
    ]);
}

/// A refund may be more than the tax of its period.
#[test]
fn a_negative_company_tax_loads() {
    check(
        &[("refund", |w| {
            boundary_row(w, BoundaryLine::CompanyTax).local = -5
        })],
        false,
    );
}

/// Marks the first record that is, or is not, a public wage.
fn mark(world: &mut WorldState, public: bool) {
    let mut records = world.journal.records().iter();
    let is_public = |record| boundary_line(record) == Some(BoundaryLine::PublicWages);
    let index = records.position(|r| is_public(r) == public).unwrap() as u32;
    world.stats_series.public_wages.ranges = vec![(0, index, index + 1)];
}

#[test]
fn public_wage_marks() {
    refuse(&[
        ("another record", |w| mark(w, false)),
        ("past the records", |w| {
            let end = w.journal.records().len() as u32 + 1;
            w.stats_series.public_wages.ranges = vec![(0, end - 1, end)];
        }),
        ("no source", |w| {
            mark(w, true);
            w.stats_series.public_wages.ranges[0].0 = 9;
        }),
    ]);
    check(&[("a public wage", |w| mark(w, true))], false);
}

/// The rate and the spread of the first issuer.
fn rate_rings(world: &mut WorldState) -> [&mut crate::stats::series::shares::Ring; 2] {
    let rates = &mut world.stats_series.rates;
    let first = |rings: &mut BTreeMap<i32, _>| *rings.keys().next().unwrap();
    let issuer = first(&mut rates.rate);
    [
        rates.rate.get_mut(&issuer).unwrap(),
        rates.spread.get_mut(&issuer).unwrap(),
    ]
}

#[test]
fn bond_rates() {
    refuse(&[
        ("another quarter", |w| rate_rings(w)[1].first_quarter += 1),
        ("another length", |w| rate_rings(w)[1].values.push_back(0)),
        ("negative spread", |w| rate_rings(w)[1].values[0] = -1),
    ]);
}

/// The first priced cell.
fn price_cell(world: &WorldState) -> usize {
    let weeks = &world.stats_series.prices.weeks;
    weeks.iter().position(|&weeks| weeks > 0).unwrap()
}

#[test]
fn price_moments() {
    refuse(&[
        ("greatest mean", |w| {
            let cell = price_cell(w);
            w.stats_series.prices.mean[cell] = i64::MAX;
        }),
        ("least mean", |w| {
            let cell = price_cell(w);
            w.stats_series.prices.mean[cell] = i64::MIN;
        }),
        ("moments of no week", |w| {
            let cell = price_cell(w);
            w.stats_series.prices.mean[cell] = 1;
            w.stats_series.prices.weeks[cell] = 0;
        }),
    ]);
}

fn demand_row(world: &mut WorldState) -> &mut DemandMoments {
    let rows = &mut world.stats_series.demand;
    rows.values_mut().find(|row| row.quarters > 0).unwrap()
}

#[test]
fn demand_moments() {
    refuse(&[
        ("least units", |w| demand_row(w).mean_ln_q = i64::MIN),
        ("greatest price", |w| demand_row(w).mean_ln_p = i64::MAX),
        ("least covariance", |w| demand_row(w).cov = i64::MIN),
        ("moments of no quarter", |w| {
            let row = demand_row(w);
            (row.mean_ln_q, row.quarters) = (1, 0);
        }),
        ("negative variance", |w| demand_row(w).var_units = -1),
    ]);
}

fn okun_row(world: &mut WorldState) -> &mut OkunMoments {
    let row = world.stats_series.okun.entry(Scope::World).or_default();
    row.years = 2;
    row
}

#[test]
fn okun_moments() {
    refuse(&[
        ("least unemployment", |w| {
            okun_row(w).last_unemployment = i64::MIN
        }),
        ("more than everyone", |w| {
            okun_row(w).last_unemployment = (1 << 32) + 1
        }),
        ("less than no one", |w| okun_row(w).last_unemployment = -1),
        ("least trend", |w| okun_row(w).trend_ln_y = i64::MIN),
        ("greatest gap", |w| okun_row(w).mean_gap = i64::MAX),
        ("greatest change", |w| okun_row(w).mean_du = i64::MAX),
        ("negative variance", |w| okun_row(w).var_gap = -1),
        ("moments of no year", |w| {
            let row = okun_row(w);
            (row.years, row.trend_ln_y) = (0, 1);
        }),
    ]);
}

fn sold_row(world: &mut WorldState) -> &mut Sold {
    let quarter = world.stats_history.quarters.back_mut().unwrap();
    quarter.seller_units.values_mut().next().unwrap()
}

#[test]
fn seller_units() {
    refuse(&[
        ("negative value", |w| sold_row(w).value = -1),
        ("greatest value", |w| sold_row(w).value = i64::MAX),
        ("greatest units", |w| sold_row(w).units = i64::MAX),
    ]);
}

#[test]
fn shares_and_reference_prices() {
    refuse(&[
        ("a price of zero", |w| {
            let mut rings = w.stats_series.shares.price.values_mut();
            rings.next().unwrap().values[0] = 0;
        }),
        ("negative shares", |w| {
            *w.stats_series.shares.shares.values_mut().next().unwrap() = -1;
        }),
        ("negative index", |w| {
            w.stats_series.shares.index[0].values[0] = -1
        }),
        ("prices without rates", |w| {
            w.stats_series
                .references
                .push(crate::stats::macro_accounts::real::ReferencePrices {
                    year: 2,
                    good_q16: [(0, 1)].into(),
                    ..Default::default()
                });
        }),
        ("a reference price of zero", |w| {
            let continents = w.stats_series.shares.index.len();
            w.stats_series
                .references
                .push(crate::stats::macro_accounts::real::ReferencePrices {
                    year: 2,
                    rate: vec![1; continents],
                    good_q16: [(0, 0)].into(),
                    link: Default::default(),
                });
        }),
    ]);
}

fn accrue_in(world: &mut WorldState, weeks_from_now: i32) {
    let week = world.get::<crate::SimClock>().turn + weeks_from_now;
    world.journal.accrue(Accrual {
        week,
        payer: Account::Households(0),
        payee: Account::Households(1),
        amount: 1,
        kind: TransferKind::Fee,
    });
}

/// The weekly readings stop at the first accrual of another week.
#[test]
fn weeks_of_accruals() {
    refuse(&[
        ("a week after the clock", |w| accrue_in(w, 1)),
        ("a week that falls", |w| {
            accrue_in(w, 0);
            accrue_in(w, -1);
        }),
        ("a week before the first", |w| {
            w.journal.clear();
            let turn = w.get::<crate::SimClock>().turn;
            accrue_in(w, -1 - turn);
        }),
    ]);
    check(&[("this week again", |w| accrue_in(w, 0))], false);
}

/// What the engine can write at the edge of a setting or of a figure's range.
#[test]
fn unusual_states_of_the_engine_load() {
    check(
        &[
            ("an interest setting below zero", |w| {
                rate_rings(w)[0].values[0] = -1
            }),
            ("prices of a cell whose cadence was changed", |w| {
                let cell = price_cell(w);
                w.stats_series.prices.var[cell] = 25_000 << 32;
            }),
            ("a year whose real GDP is past the logarithm", |w| {
                w.stats_series.okun.insert(Scope::World, Default::default());
            }),
        ],
        false,
    );
}

/// No rule refuses what the engine wrote, in any week of the first two years.
#[test]
fn every_week_of_a_played_world_is_accepted() {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    for week in 0..110 {
        sim.step().unwrap();
        let world = sim.world();
        assert!(world.stats_series.valid_for(world, false), "{week}");
        assert!(world.regional_evidence.valid_for(world), "{week}");
        assert!(world.production_evidence.valid_for(world), "{week}");
        if week % 13 >= 11 || week < 2 {
            let saved = save_section(world);
            load(&mut sim.context_mut().world, &saved).unwrap();
        }
    }
}

/// Production logs its week before the week is counted; a job rolled back in between must load.
#[test]
fn a_rollback_in_the_first_week_of_a_quarter_restores_the_idle_log() {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    while sim.context().world.stats_series.idle.quarters.is_empty() {
        sim.step().unwrap();
    }
    let ctx = sim.context_mut();
    let place = ctx
        .services
        .get::<NodeTable>()
        .level_start(WorldLevel::Region);
    let world = &mut ctx.world;
    assert_eq!(world.stats_series.idle.current.weeks, 0);
    let row = world.stats_series.idle.current.rows.entry((place, 0));
    let ran = crate::stats::series::idle::Outcome::Ran as u8;
    row.or_default().record(ran, 5, 4);
    let before = world.stats_series.clone();
    let rollback = super::StatsRollback::capture(world);
    rollback.restore(world);
    assert_eq!(world.stats_series, before);
}
