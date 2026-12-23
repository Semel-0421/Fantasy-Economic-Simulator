//! What stored goods lose each week, by the good's own rate: on market shelves after the
//! households' purchases, in facilities' stores before production. No stock is safe, and no coins
//! move.
use crate::agents::orders::DemandForecast;
use crate::agents::{FacilityTable, InputStore};
use crate::context::SimContext;
use crate::economy::markets::InventoryBasis;
use crate::economy::{CurrencyState, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::probe::Counter;
use crate::stats::inventory::owner_group;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey, LossClass, MarketSpoilage};
use crate::stats::Account;
use crate::world::NodeTable;
use fes_core::DetRandom;
use fes_data::database::GameDatabase;

/// Units lost in one week: the rate's whole units, and one more with a chance of the rest.
pub fn spoil_week(units: i64, permille: i32, rng: &mut DetRandom) -> i64 {
    let permille = i64::from(permille);
    let rest = units % 1000 * permille;
    units / 1000 * permille + rest / 1000 + i64::from(rng.chance_permille((rest % 1000) as i32))
}

/// Share of a lot that is left after `weeks` weeks.
pub fn survival_permille(permille: i32, weeks: i32) -> i64 {
    let mut left = 1000;
    if permille <= 0 {
        return left;
    }
    for _ in 0..weeks {
        if left == 0 {
            break;
        }
        left = left * i64::from(1000 - permille) / 1000;
    }
    left
}

/// Weeks of need a facility stores of an input: `configured`, or 1 when it does not keep.
pub fn store_weeks(db: &GameDatabase, good: i32, configured: i32) -> i32 {
    if spoil_rate(db, good) > db.config.seasons_keep_spoil_permille {
        1
    } else {
        configured
    }
}

fn spoil_rate(db: &GameDatabase, good: i32) -> i32 {
    db.goods[good as usize].traits.spoil_permille
}

/// Every market's shelves lose a week, whatever the market's cadence. `markets` is out of the
/// world while the pricing pass holds it.
pub(crate) fn spoil_shelves(
    ctx: &mut SimContext,
    markets: &mut MarketStore,
    lost: &mut Vec<MarketSpoilage>,
) {
    for market in 0..markets.market_count() {
        let first = markets.market_cell_start[market] as usize;
        for cell in first..first + markets.market_cell_count[market] as usize {
            lost.extend(spoil_cell(ctx, markets, (market, cell)));
        }
    }
}

fn spoil_cell(
    ctx: &mut SimContext,
    markets: &mut MarketStore,
    (market, cell): (usize, usize),
) -> Option<MarketSpoilage> {
    let rate = spoil_rate(&ctx.services.database, markets.cell_good[cell]);
    if rate == 0 {
        return None;
    }
    let units = i64::from(markets.shelf_units(cell));
    let mut rng = ctx.random_for("seasons.spoil", cell as i32, 0);
    let loss = spoil_week(units, rate, &mut rng);
    if loss == 0 {
        return None;
    }
    let probe = ctx.world.probe();
    probe.count(Counter::PricingSpoilCells, 1);
    probe.count_with(Counter::PricingSpoilLots, || {
        markets.titled_lot_count(cell) as u64
    });
    let before = markets.owned_units(cell);
    let (_, lots) = markets.spoil_with_owners(cell, loss);
    if let Some(forecast) = ctx.world.try_get_mut::<DemandForecast>() {
        forecast.spoiled[cell] += i64::from(before - markets.owned_units(cell));
    }
    let household = Account::Households(ctx.world.household_account_node(market as i32));
    Some(MarketSpoilage {
        market,
        cell,
        remaining_consigned: i64::from(markets.owned_by(cell, household)),
        lots,
    })
}

/// `seasons.store_spoilage`: every facility's store loses a week before the facility works and
/// before this week's deliveries reach it.
pub struct StoreSpoilageSystem;

impl System for StoreSpoilageSystem {
    fn id(&self) -> &'static str {
        "seasons.store_spoilage"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Production
    }

    fn order(&self) -> i32 {
        sim_order::EARLY
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        for facility in 0..ctx.world.get::<FacilityTable>().count() {
            let store = ctx.world.get::<InputStore>();
            let db = &ctx.services.database;
            let perishable: Vec<(i32, i64)> = store
                .slots(facility)
                .iter()
                .filter(|slot| slot.qty > 0 && spoil_rate(db, slot.good) > 0)
                .map(|slot| (slot.good, slot.qty))
                .collect();
            for (good, held) in perishable {
                spoil_stored(ctx, facility, good, held);
            }
        }
        Ok(())
    }
}

/// Takes the week's loss out of the oldest lots and books each at the facility's expense.
fn spoil_stored(ctx: &mut SimContext, facility: usize, good: i32, held: i64) {
    let rate = spoil_rate(&ctx.services.database, good);
    let mut rng = ctx.random_for("seasons.store", facility as i32, good as u32);
    let loss = spoil_week(held, rate, &mut rng);
    let owner = Account::Facility(facility as i32);
    let node = ctx.world.get::<FacilityTable>().node[facility];
    let currency = ctx.services.get::<NodeTable>().continent[node as usize];
    let exchange = ctx.world.get::<CurrencyState>().exchange_rate[currency as usize];
    let key = CarryingLossKey {
        group: owner_group(&ctx.world, owner),
        node,
        good,
        owner,
        currency,
        cause: CarryingLossCause::StoreSpoilage,
    };
    let store = ctx.world.get_mut::<InputStore>();
    for lot in store.take_with_basis(facility, good, loss) {
        crate::agents::intermediation::tax_books::record_carrying_loss(
            &mut ctx.world,
            key,
            lot.units,
            lot.basis,
        );
        let cost = lot.basis.and_then(InventoryBasis::book_cost).unwrap_or(0);
        let place = (node, good, LossClass::StoreSpoilage);
        let evidence = &mut ctx.world.loss_evidence;
        evidence.record_value(place, lot.units, cost, exchange);
    }
}
