//! What a seasonal good that keeps offers: its stock spread over the weeks to the next harvest.
use super::calendar::Calendar;
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::production::lines::find_nearest_market;
use crate::agents::FacilityTable;
use crate::economy::MarketStore;
use crate::seasons::crops::StandingCrops;
use crate::world::NodeTable;
use crate::{Services, SimContext, WorldState};
use fes_core::GoodId;
use fes_data::database::GameDatabase;
use fes_data::defs::GoodDef;

/// `stock` over the weeks to the next start, rounded up.
pub fn kept_offer(stock: i64, weeks: i32, min_weeks: i32) -> i64 {
    let weeks = i64::from(weeks.max(min_weeks));
    (stock + weeks - 1) / weeks
}

/// The `(stock, supply)` a price step of `elapsed` turns reads.
pub fn kept_cell(offered: i64, weeks: i32, min_weeks: i32, elapsed: i32) -> (i64, i64) {
    let weekly = kept_offer(offered, weeks + elapsed - 1, min_weeks);
    (0, weekly * i64::from(elapsed))
}

/// What is left of `stock` once `weekly` is kept for each week to the next start.
pub fn free_stock(stock: i64, weekly: i64, weeks: Option<i32>) -> i64 {
    (stock - weekly * i64::from(weeks.unwrap_or(0))).max(0)
}

/// A seasonal good that spoils slowly enough to last to the next harvest.
pub fn is_kept(db: &GameDatabase, good: &GoodDef) -> bool {
    db.is_seasonal(good.id.base_index())
        && good.traits.spoil_permille <= db.config.seasons_keep_spoil_permille
}

/// Weeks to the next start of a seasonal good that keeps; `None` for any other good.
pub fn kept_weeks(services: &Services, node: i32, good: i32, turn: i32) -> Option<i32> {
    let db: &GameDatabase = &services.database;
    let good = &db.goods[good as usize];
    let base = good.id.base_index();
    if !is_kept(db, good) {
        return None;
    }
    let calendar = services.try_get::<Calendar>()?;
    calendar.weeks_to_next_start(node, base, turn)
}

/// `kept_weeks` of every cell.
pub fn shelf_weeks(services: &Services, markets: &MarketStore, turn: i32) -> Vec<Option<i32>> {
    (0..markets.cell_count())
        .map(|c| {
            kept_weeks(
                services,
                markets.market_for_cell(c),
                markets.cell_good[c],
                turn,
            )
        })
        .collect()
}

/// A shelf that must last to the next harvest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeptShelf {
    /// Weeks to the next start.
    pub weeks: i32,
    /// Units of begun harvests its farms still bring.
    pub due: i64,
}

impl KeptShelf {
    /// Per cell; `None` where the good is not kept.
    pub fn of(ctx: &SimContext, markets: &MarketStore, turn: i32) -> Vec<Option<Self>> {
        let due = still_due(&ctx.services, &ctx.world, markets);
        shelf_weeks(&ctx.services, markets, turn)
            .into_iter()
            .zip(due)
            .map(|(weeks, due)| weeks.map(|weeks| Self { weeks, due }))
            .collect()
    }
}

/// Per cell: units of begun harvests its farms still bring to it.
fn still_due(services: &Services, world: &WorldState, markets: &MarketStore) -> Vec<i64> {
    let nodes = services.get::<NodeTable>();
    let mut due = vec![0; markets.cell_count()];
    let (Some(facilities), Some(crops)) = (
        world.try_get::<FacilityTable>(),
        world.try_get::<StandingCrops>(),
    ) else {
        return due;
    };
    for f in (0..facilities.count()).filter(|&f| facilities.owner[f] != OWNER_PLAYER) {
        for line in crops.lines(f) {
            let good = GoodId(line.good);
            let cell = find_nearest_market(nodes, markets, facilities.node[f], good.0);
            if let Some((_, cell)) = cell {
                due[cell] += line.target - line.taken;
            }
        }
    }
    due
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_cell_offers_its_weeks() {
        assert_eq!(kept_cell(1000, 20, 4, 4), (0, 176));
        assert_eq!(kept_cell(1000, 20, 4, 1), (0, 50));
        assert_eq!(kept_offer(1200, 2, 4), 300);
        assert_eq!(kept_offer(10, 30, 4), 1);
        assert_eq!(kept_offer(0, 30, 4), 0);
        assert_eq!(free_stock(5200, 100, Some(46)), 600);
        assert_eq!(free_stock(5200, 100, None), 5200);
    }

    /// Four weeks of 100 a week with a start inside: 200 were left for the two weeks before it,
    /// a harvest of 5,200 came, 400 were sold. The step is made on the new year's stock.
    #[test]
    fn a_slow_market_across_a_start_offers_from_the_new_harvest() {
        let (_, supply) = kept_cell(200 + 5200, 50, 4, 4);
        assert!((400..=420).contains(&supply), "{supply}");
    }
}
