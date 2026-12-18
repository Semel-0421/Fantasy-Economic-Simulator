//! Stock-decay plan, Task 1: unsold raw stock above a few weeks of demand shrinks a little each
//! price step (storage loss). The loss goes through `MarketStore::spoil` and moves no coins.
use crate::common;

use common::{assert_conserved, build_sample};
use fes_sim::economy::pricing::decay::decay_loss;
use fes_sim::economy::{MarketStore, PricingSystem};
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, System};

#[test]
fn stock_at_or_below_cover_is_untouched() {
    assert_eq!(0, decay_loss(800, 100, 8, 100, 1));
    assert_eq!(0, decay_loss(700, 100, 8, 100, 1));
}

#[test]
fn stock_above_cover_decays_by_the_rate() {
    // excess 1000 x 100 / 1000
    assert_eq!(100, decay_loss(1800, 100, 8, 100, 1));
}

#[test]
fn loss_scales_with_elapsed_turns() {
    assert_eq!(400, decay_loss(1800, 100, 8, 100, 4));
    // Capped at the excess.
    assert_eq!(200, decay_loss(1000, 100, 8, 500, 4));
}

#[test]
fn zero_rate_loses_nothing() {
    assert_eq!(0, decay_loss(10_000, 0, 8, 0, 3));
}

#[test]
fn zero_demand_has_no_cover() {
    assert_eq!(50, decay_loss(500, 0, 8, 100, 1));
}

const RATE: &str = "market.decay_permille,100";
const COVER: i64 = 8;

/// The first cell of a market whose level reprices on turn 0, with a raw (or non-raw) good.
fn due_cell(sim: &Simulation, raw: bool) -> usize {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let m = ctx.world.get::<MarketStore>();
    (0..m.market_count())
        .filter(|&n| ctx.is_due(nodes.level_of(n as i32)))
        .flat_map(|n| {
            let start = m.market_cell_start[n] as usize;
            start..start + m.market_cell_count[n] as usize
        })
        .find(|&c| (m.good_raw[m.cell_good[c] as usize] == 1) == raw)
        .expect("a due cell")
}

/// Elapsed turns of the level that owns `cell` on turn 0.
fn elapsed_of(sim: &Simulation, cell: usize) -> i64 {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let m = ctx.world.get::<MarketStore>();
    let node = (0..m.market_count())
        .find(|&n| {
            let start = m.market_cell_start[n] as usize;
            (start..start + m.market_cell_count[n] as usize).contains(&cell)
        })
        .expect("owner");
    i64::from(
        ctx.schedule
            .elapsed_turns(nodes.level_of(node as i32), ctx.turn()),
    )
}

/// One pricing step on a sample world (`rate` is a config row) with the cell set up by `prep`.
fn step_with(rate: &str, raw: bool, prep: impl Fn(&mut MarketStore, usize)) -> (Simulation, usize) {
    let mut sim = build_sample(&[rate]);
    let cell = due_cell(&sim, raw);
    prep(sim.context_mut().world.get_mut::<MarketStore>(), cell);
    PricingSystem::default()
        .execute(sim.context_mut())
        .expect("pricing");
    (sim, cell)
}

fn glut(m: &mut MarketStore, cell: usize) {
    common::set_owner_offer(m, cell, Account::Facility(0), 10_000);
    m.demand[cell] = 0;
}

#[test]
fn raw_stock_above_cover_shrinks_in_a_step() {
    let (off, cell) = step_with("market.decay_permille,0", true, glut);
    let (on, _) = step_with(RATE, true, glut);
    let (a, b) = (
        off.world().get::<MarketStore>(),
        on.world().get::<MarketStore>(),
    );
    let kept = i64::from(a.owned_units(cell));
    let loss = decay_loss(
        kept,
        i64::from(a.weekly_demand[cell]),
        COVER,
        100,
        elapsed_of(&on, cell),
    );
    assert!(loss > 0, "the glut is above cover");
    assert_eq!(kept - loss, i64::from(b.owned_units(cell)));
    assert_eq!(a.consigned_owed[cell], b.consigned_owed[cell]);
}

#[test]
fn non_raw_stock_is_untouched() {
    let (off, cell) = step_with("market.decay_permille,0", false, glut);
    let (on, _) = step_with(RATE, false, glut);
    let (a, b) = (
        off.world().get::<MarketStore>(),
        on.world().get::<MarketStore>(),
    );
    assert_eq!(a.owned_units(cell), b.owned_units(cell));
    assert_eq!(a.supply[cell], b.supply[cell]);
    assert_eq!(a.price[cell], b.price[cell]);
    assert_eq!(a.consigned[cell], b.consigned[cell]);
    assert_eq!(a.consigned_owed[cell], b.consigned_owed[cell]);
}

#[test]
fn decay_takes_consigned_in_proportion() {
    let prep = |m: &mut MarketStore, cell: usize| {
        common::set_owner_offer(m, cell, Account::Facility(0), 600);
        assert!(m.consign_owned(cell, Account::Facility(1), 400));
        m.demand[cell] = 0;
    };
    let (off, cell) = step_with("market.decay_permille,0", true, prep);
    let (on, _) = step_with(RATE, true, prep);
    let (a, b) = (
        off.world().get::<MarketStore>(),
        on.world().get::<MarketStore>(),
    );
    let (pool, owned) = (
        i64::from(a.owned_units(cell)),
        i64::from(a.owned_by(cell, Account::Facility(1))),
    );
    let loss = decay_loss(
        pool,
        i64::from(a.weekly_demand[cell]),
        COVER,
        100,
        elapsed_of(&on, cell),
    );
    assert!(
        loss > 0 && owned > 0,
        "a decay with consigned units in the pool"
    );
    let remaining = i64::from(b.owned_by(cell, Account::Facility(1)));
    let loss_share = owned - remaining;
    assert!((loss_share * pool - loss * owned).abs() < pool);
    assert_eq!(pool - loss, i64::from(b.owned_units(cell)));
    assert_eq!(0, b.consigned_owed[cell], "nobody is paid for lost units");
}

#[test]
fn pricing_spoils_titled_stock_once_at_the_owners_expense() {
    let owner = Account::Facility(0);
    let prep = |m: &mut MarketStore, cell: usize| {
        common::set_owner_offer(m, cell, owner, 10_000);
    };
    let (off, cell) = step_with("market.decay_permille,0", true, prep);
    let (on, _) = step_with(RATE, true, prep);
    let before = off.world().get::<MarketStore>();
    let after = on.world().get::<MarketStore>();
    let held = before.owned_by(cell, owner);
    let loss = decay_loss(
        i64::from(held),
        i64::from(before.weekly_demand[cell]),
        COVER,
        100,
        elapsed_of(&on, cell),
    );
    assert!(loss > 0);
    assert_eq!(
        i64::from(after.owned_by(cell, owner)),
        i64::from(held) - loss
    );
    assert_eq!((after.stock[cell], after.supply[cell]), (0, 0));
    assert_eq!(before.consigned_owed[cell], after.consigned_owed[cell]);
}

#[test]
fn zero_rate_changes_nothing() {
    let (explicit, _) = step_with("market.decay_permille,0", true, glut);
    let (default, _) = step_with("market.decay_cover_weeks,8", true, glut);
    assert_eq!(
        explicit.world().get::<MarketStore>(),
        default.world().get::<MarketStore>()
    );
}

#[test]
fn decay_moves_no_coins() {
    let mut sim = build_sample(&[RATE]);
    let cell = due_cell(&sim, true);
    glut(sim.context_mut().world.get_mut::<MarketStore>(), cell);
    for t in 0..10 {
        sim.step().expect("step");
        assert_conserved(&sim, &format!("decay, turn {t}"));
    }
}
