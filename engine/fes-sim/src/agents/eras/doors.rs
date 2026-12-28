//! The doors of goods that are not in trade yet, looked at once a week after the market.
use super::{is_known, TradeState};
use crate::agents::facilities::FacilityTable;
use crate::economy::MarketStore;
use crate::world::WorldState;
use fes_core::QualityGrade;
use fes_data::database::GameDatabase;

/// Opens the door of every known good that came to a shelf anywhere, and of every good made to
/// order that an open workshop makes.
pub(crate) fn open_doors(world: &mut WorldState, db: &GameDatabase) {
    let trade = world.get::<TradeState>();
    if trade.in_trade.iter().all(|&open| open != 0) {
        return;
    }
    let mut opening = on_shelves(world, db, trade);
    opening.extend(in_workshops(world, db, trade));
    world.get_mut::<MarketStore>().clear_rest_marks();
    if opening.is_empty() {
        return;
    }
    let trade = world.get_mut::<TradeState>();
    for base in opening {
        trade.in_trade[base] = 1;
    }
    let trade = trade.clone();
    world.get_mut::<MarketStore>().apply_eras(&trade);
}

/// The base goods found on a shelf. One that was sold in the week it came still counts: the marks
/// of a resting cell last until this look.
fn on_shelves(world: &WorldState, db: &GameDatabase, trade: &TradeState) -> Vec<usize> {
    let waits = |(base, &open): (usize, &u8)| {
        let good = &db.goods[base * QualityGrade::COUNT];
        open == 0 && !good.traits.made_to_order && is_known(world, db, good)
    };
    let mut waiting: Vec<bool> = trade.in_trade.iter().enumerate().map(waits).collect();
    let mut found = Vec::new();
    if !waiting.contains(&true) {
        return found;
    }
    let markets = world.get::<MarketStore>();
    for (cell, &good) in markets.cell_good.iter().enumerate() {
        let base = good as usize / QualityGrade::COUNT;
        if waiting[base] && markets.was_supplied(cell) {
            waiting[base] = false;
            found.push(base);
        }
    }
    found
}

/// The base goods made to order that an open workshop makes.
fn in_workshops<'a>(
    world: &'a WorldState,
    db: &'a GameDatabase,
    trade: &'a TradeState,
) -> impl Iterator<Item = usize> + 'a {
    let facilities = world.get::<FacilityTable>();
    let open = (0..facilities.count()).filter(|&f| facilities.level[f] > 0);
    let outputs = open.flat_map(|f| {
        let def = &db.facilities[facilities.def_index[f] as usize];
        &db.recipes[def.method(db.era()).recipe].outputs
    });
    outputs
        .filter(|line| db.good(line.good).traits.made_to_order)
        .map(|line| line.good.base_index() as usize)
        .filter(|&base| trade.in_trade[base] == 0)
}
