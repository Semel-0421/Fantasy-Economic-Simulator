//! Test helpers (behind the `testing` feature).
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_core::testing::fixtures_dir;
use fes_data::database::GameDatabase;
use fes_save::read_save;

pub mod merchant_exits;

/// Whether the merchant row rests after a bankruptcy and takes no new business.
pub fn is_dormant(world: &WorldState, row: i32) -> bool {
    crate::agents::merchants::exits::dormancy::is_dormant(world, row)
}

/// For tests of what moves goods other than spoilage.
pub fn stop_spoilage(db: &mut GameDatabase) {
    for good in &mut db.goods {
        good.traits.spoil_permille = 0;
    }
}

/// For every run's `start.save`: reads section `key` into a fresh `C`, writes it back and asserts
/// the bytes are identical (reporting the first differing offset).
///
/// Takes the component type because a fresh instance cannot be made from the key alone.
pub fn assert_round_trip<C: Component + Default>(key: &str) {
    assert_round_trip_with(key, C::default);
}

/// Like `assert_round_trip`, for a component whose fresh instance depends on the map (a saved count
/// must match its size): `make` builds the instance each run is read into.
pub fn assert_round_trip_with<C: Component>(key: &str, make: impl Fn() -> C) {
    let runs = fixtures_dir().join("runs");
    let mut checked = 0;
    for entry in std::fs::read_dir(&runs).unwrap_or_else(|e| panic!("{}: {e}", runs.display())) {
        let path = entry.expect("dir entry").path().join("start.save");
        if !path.exists() {
            continue;
        }
        let data = std::fs::read(&path).expect("read start.save");
        let (_, sections) = read_save(&data).expect("parse save");
        let section = sections
            .iter()
            .find(|s| s.key == key)
            .unwrap_or_else(|| panic!("{}: no section '{key}'", path.display()));
        round_trip_one(
            make(),
            section.version,
            &section.bytes,
            &path.display().to_string(),
        );
        checked += 1;
    }
    assert!(checked > 0, "no runs found under {}", runs.display());
}

fn round_trip_one<C: Component>(mut component: C, version: i32, bytes: &[u8], what: &str) {
    let mut r = DotNetReader::new(bytes);
    component
        .read(&mut r, version)
        .unwrap_or_else(|e| panic!("{what}: read failed: {e}"));
    assert_eq!(r.remaining(), 0, "{what}: {} trailing bytes", r.remaining());
    let mut w = DotNetWriter::new(Vec::new());
    component.write(&mut w);
    let out = w.into_inner();
    let first_diff = bytes.iter().zip(&out).position(|(a, b)| a != b);
    let offset = first_diff.or((bytes.len() != out.len()).then(|| bytes.len().min(out.len())));
    assert!(
        offset.is_none(),
        "{what}: bytes differ at offset {:?} (in {} bytes, out {} bytes)",
        offset,
        bytes.len(),
        out.len()
    );
}

mod components;
mod services;

use crate::{agents::BondOffers, scenario::ScenarioRules, Simulation};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Written {
    EveryTurn,
    QuarterOpening,
    QuarterClose,
    YearOpening,
    LastUse(Option<i32>),
    DefensePurchase,
    OnDemand,
}

impl Written {
    pub fn since(self, cut: i32, now: i32, interval: i32) -> bool {
        match self {
            Self::EveryTurn => now > cut,
            Self::QuarterOpening => (cut..now).any(|t| t % 13 == 0),
            Self::QuarterClose => cut / 13 != now / 13,
            Self::YearOpening => (cut..now).any(|t| t % 52 == 0),
            Self::DefensePurchase => (cut..now).any(|t| t % interval == 0),
            Self::LastUse(last) => last.is_some_and(|t| t >= cut && t < now),
            Self::OnDemand => true,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct LiveValue {
    pub name: &'static str,
    pub written: Written,
    pub values: Vec<i64>,
}
impl LiveValue {
    pub(crate) fn new(name: &'static str, written: Written, values: Vec<i64>) -> Self {
        Self {
            name,
            written,
            values,
        }
    }
}

pub fn live_values(sim: &Simulation) -> Vec<LiveValue> {
    let mut values = services::values(sim);
    values.extend(components::values(sim));
    values.extend(sim.pipeline.live_values());
    values.push(LiveValue::new(
        "commands.applied",
        Written::EveryTurn,
        vec![sim.ctx.commands.applied_this_turn().len() as i64],
    ));
    let mut budget = Vec::new();
    if let Some((turn, limits)) = &sim.world().exchange_budget {
        budget.push(i64::from(*turn));
        budget.extend(limits.live_limits());
    }
    values.push(LiveValue::new(
        "exchange_budget",
        Written::EveryTurn,
        budget,
    ));
    values
}

/// Reading the next week's offers early must not change the uninterrupted run.
pub fn refreshed_values(sim: &mut Simulation) -> Vec<LiveValue> {
    let old = sim.ctx.services.get::<BondOffers>().clone();
    services::refresh(sim);
    let result = live_values(sim);
    *sim.ctx.services.get_mut::<BondOffers>() = old;
    result
}

pub fn cut_is_empty(sim: &Simulation) -> bool {
    let ctx = sim.context();
    sim.scenario.is_none()
        && ctx.events.pending_len() == 0
        && ctx.commands.is_empty()
        && ctx.world.contract_cash.is_empty()
        && ctx.world.journal.player_consignments.is_empty()
        && components::empty(sim)
        && services::empty(sim)
}

pub fn carry_difference(a: &Simulation, b: &Simulation) -> Option<&'static str> {
    if a.world().opening_reserve != b.world().opening_reserve {
        return Some("opening_reserve");
    }
    if a.ctx.services.try_get::<ScenarioRules>() != b.ctx.services.try_get::<ScenarioRules>() {
        return Some("ScenarioRules");
    }
    None
}

/// A buyer of the tests' own: takes up to `units` of the lots of `seller` in `cell`, of every owner's
/// open lots with none named, at the market's price
/// and pays each owner by the ordinary settlement. Returns the units; the goods are used up.
pub fn buy_open_lots(
    world: &mut crate::WorldState,
    cell: usize,
    buyer: crate::stats::Account,
    seller: Option<crate::stats::Account>,
    units: i32,
) -> i64 {
    use crate::economy::MarketStore;
    let markets = world.get::<MarketStore>();
    let (good, price) = (markets.cell_good[cell], i64::from(markets.price[cell]));
    let lots = markets.quote_open_where(cell, buyer, units, |owner| {
        seller.is_none_or(|s| s == owner)
    });
    assert!(lots.is_empty() || world.get_mut::<MarketStore>().consume_owned(cell, &lots));
    let turn = world.get::<crate::SimClock>().turn;
    let mut taken = 0;
    for lot in lots {
        let qty = i64::from(lot.units);
        let goods = crate::stats::GoodsRecord {
            seller: lot.owner,
            buyer,
            good,
            qty,
            value: qty * price,
            turn,
        };
        crate::economy::settlement::settle_market_purchase(world, cell, goods, lot);
        taken += qty;
    }
    taken
}

/// Runs `system` outside a turn as the pipeline would, with the step's own upkeep.
pub fn run_alone(
    system: &mut dyn crate::System,
    ctx: &mut crate::SimContext,
) -> Result<(), crate::SimError> {
    crate::pipeline::run_step(system, ctx)
}

/// Dispatches the waiting events outside a turn as the end of a phase would.
pub fn dispatch_alone(ctx: &mut crate::SimContext) -> Result<(), crate::SimError> {
    crate::pipeline::dispatch_phase(ctx)
}
