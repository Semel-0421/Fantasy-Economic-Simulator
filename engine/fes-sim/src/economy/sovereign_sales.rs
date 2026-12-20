//! The title side of a sovereign lot's sale (Plan 4m Task 3A). The coins moved where the lot was
//! consumed; here each queued row is booked once, at the end of the Markets and Cleanup phases.
use super::coinage::{Coinage, ARGEN, SOLITH};
use super::MarketStore;
use crate::agents::NobleState;
use crate::context::SimContext;
use crate::economy::markets::sovereign_seat;
use crate::error::SimError;
use crate::pipeline::{SimPhase, System};
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;

/// The metal (`SOLITH` or `ARGEN`) and grade of a raw solith or argen item.
pub(crate) fn raw_metal(db: &GameDatabase, item: i32) -> Option<(usize, QualityGrade)> {
    let base = GoodId(item).base_index();
    [("solith", SOLITH), ("argen", ARGEN)]
        .into_iter()
        .find(|(key, _)| {
            db.try_get_good(key, QualityGrade::Low)
                .is_some_and(|good| good.base_index() == base)
        })
        .map(|(_, metal)| (metal, GoodId(item).grade()))
}

/// Empties the queue of sovereign fills, each row once and in order. Moves no coins.
pub fn settle_sovereign_sales(ctx: &mut SimContext) {
    settle_sales(&mut ctx.world, &ctx.services.database);
}

/// `settle_sovereign_sales` where no context is at hand. A nation's raw metal leaves its offer
/// (`Coinage::settle_offer`); any other row needs no counter.
pub(crate) fn settle_sales(world: &mut WorldState, db: &GameDatabase) {
    for row in world.get_mut::<MarketStore>().take_sovereign_fills() {
        let Account::BankReserve(nation) = row.owner else {
            continue;
        };
        let good = world.get::<MarketStore>().cell_good[row.cell as usize];
        if let Some((metal, _)) = raw_metal(db, good) {
            let coinage = world.get_mut::<Coinage>();
            coinage.settle_offer(nation as usize, metal, i64::from(row.units));
        }
    }
}

/// Called where a nation's wallet is credited for a lot it sold, with the coins it received.
pub fn nation_sale_paid(world: &mut WorldState, nation: usize, coins: i64) {
    world.get_mut::<Coinage>().sale_proceeds[nation] += coins;
}

/// On load: what each nation has on offer is its raw-metal lots, with the units an open purchase
/// holds of them.
pub(crate) fn validate_offers(ctx: &SimContext) -> Result<(), SimError> {
    let db = &ctx.services.database;
    let Some(coinage) = ctx.world.try_get::<Coinage>() else {
        return Ok(());
    };
    let markets = ctx.world.get::<MarketStore>();
    let mut lots = [SOLITH, ARGEN].map(|_| vec![0; coinage.nation_count()]);
    for (cell, lot) in markets.titled_lots() {
        if let Account::BankReserve(nation) = lot.owner {
            if let Some((metal, _)) = raw_metal(db, markets.cell_good[cell]) {
                lots[metal][nation as usize] += i64::from(lot.units);
            }
        }
    }
    for metal in [SOLITH, ARGEN] {
        for (nation, &standing) in lots[metal].iter().enumerate() {
            let held = held_by_open_receipts(&ctx.world, db, nation, metal);
            if coinage.offered[metal][nation] != standing + held {
                return Err(SimError::Invalid(format!(
                    "Nation {nation} offers other metal than its lots hold."
                )));
            }
        }
    }
    Ok(())
}

/// A nation's raw `metal` held by open receipts: taken at the player's order, still the nation's
/// until the window closes and pays it (V44).
pub fn held_by_open_receipts(
    world: &WorldState,
    db: &GameDatabase,
    nation: usize,
    metal: usize,
) -> i64 {
    let Some(book) = world.try_get::<crate::agents::receipts::ReceiptBook>() else {
        return 0;
    };
    let markets = world.get::<MarketStore>();
    let crown = Account::BankReserve(nation as i32);
    book.open()
        .filter(|receipt| receipt.escrow.is_some())
        .flat_map(|receipt| &receipt.fills)
        .filter(|fill| fill.source.is_some_and(|lot| lot.owner == crown))
        .filter(|fill| raw_metal(db, markets.cell_good[fill.cell]).is_some_and(|m| m.0 == metal))
        .map(|fill| i64::from(fill.units))
        .sum()
}

/// The sovereign sellers a buying job may pay: the nobles' purses, moved out of the world for the
/// job, each seat's continent, and the coins each nation received, reported when put back.
#[derive(Default)]
pub struct SovereignPurses {
    noble_cash: Vec<i64>,
    noble_continent: Vec<i32>,
    nation_continent: Vec<i32>,
    takings: Vec<(usize, i64)>,
}

impl SovereignPurses {
    pub fn take(world: &mut WorldState, nodes: &NodeTable) -> Self {
        let seats = |owner: fn(i32) -> Account, count: usize| -> Vec<i32> {
            (0..count as i32)
                .map(|id| sovereign_seat(world, nodes, owner(id)).map_or(-1, |(_, c)| c))
                .collect()
        };
        let nobles = world.try_get::<NobleState>().map_or(0, |n| n.cash.len());
        let nations = world
            .try_get::<crate::agents::BankState>()
            .map_or(0, |b| b.reserve.len());
        let noble_continent = seats(Account::Noble, nobles);
        let nation_continent = seats(Account::BankReserve, nations);
        let noble_cash = world
            .try_get_mut::<NobleState>()
            .map(|n| std::mem::take(&mut n.cash))
            .unwrap_or_default();
        Self {
            noble_cash,
            noble_continent,
            nation_continent,
            takings: Vec::new(),
        }
    }

    /// Puts the purses back and reports each nation's takings once, in nation order.
    pub fn restore(self, world: &mut WorldState) {
        if let Some(nobles) = world.try_get_mut::<NobleState>() {
            nobles.cash = self.noble_cash;
        }
        let mut by_nation = std::collections::BTreeMap::new();
        for (nation, coins) in self.takings {
            *by_nation.entry(nation).or_insert(0) += coins;
        }
        for (nation, coins) in by_nation {
            nation_sale_paid(world, nation, coins);
        }
    }

    /// The continent of a sovereign seller's seat, `None` for any other owner.
    pub fn continent(&self, owner: Account) -> Option<i32> {
        let (table, id) = match owner {
            Account::Noble(id) => (&self.noble_continent, id),
            Account::BankReserve(nation) => (&self.nation_continent, nation),
            _ => return None,
        };
        table.get(id as usize).copied().filter(|&c| c >= 0)
    }

    pub fn noble_cash(&mut self, id: i32) -> &mut i64 {
        &mut self.noble_cash[id as usize]
    }

    /// Notes coins paid to `seller`; only a nation's are reported.
    pub fn paid(&mut self, seller: Account, coins: i64) {
        if let Account::BankReserve(nation) = seller {
            if coins > 0 {
                self.takings.push((nation as usize, coins));
            }
        }
    }
}

/// `settle_sovereign_sales` as the last system of a phase.
pub struct SovereignSalesSystem {
    id: &'static str,
    phase: SimPhase,
}

impl SovereignSalesSystem {
    pub fn markets() -> Self {
        Self {
            id: "economy.sovereign_sales",
            phase: SimPhase::Markets,
        }
    }

    pub fn cleanup() -> Self {
        Self {
            id: "economy.sovereign_sales_cleanup",
            phase: SimPhase::Cleanup,
        }
    }
}

impl System for SovereignSalesSystem {
    fn id(&self) -> &'static str {
        self.id
    }

    fn phase(&self) -> SimPhase {
        self.phase
    }

    fn order(&self) -> i32 {
        i32::MAX
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        settle_sovereign_sales(ctx);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
