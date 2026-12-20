//! The seller's side of a sovereign sale: the market's charges, as any seller bears them.
use super::*;
use crate::agents::{BankState, GroupTable};
use crate::economy::markets::consign_sovereign;
use crate::economy::settlement::cash_market_sale;
use crate::stats::{GoodsRecord, TransferKind};
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::{FileDataSource, MapDef};

fn simulation() -> Simulation {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.market_commission_permille = 40;
    let map = MapDef::load(&source).unwrap();
    SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

/// Nation 0's capital market and a produce cell there.
fn capital_cell(ctx: &SimContext) -> (i32, usize) {
    let nodes = ctx.services.get::<NodeTable>();
    let crown = Account::BankReserve(0);
    let (market, _) = sovereign_seat(&ctx.world, nodes, crown).expect("nation 0");
    let produce = ctx
        .services
        .database
        .try_get_good("produce", QualityGrade::Mid);
    let cell = ctx
        .world
        .get::<MarketStore>()
        .try_find_cell(market as usize, produce.unwrap().0);
    (market, cell.expect("produce at the capital"))
}

#[test]
fn seller_bears_the_markets_charges() {
    let mut sim = simulation();
    let ctx = sim.context_mut();
    let (market, cell) = capital_cell(ctx);
    let crown = Account::BankReserve(0);
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.add_wholesaler(market); // the operator, unless the market has one
    assert!(consign_sovereign(ctx, cell, crown, 4, 25));
    let good = ctx.world.get::<MarketStore>().cell_good[cell];
    let wallet = ctx.world.get::<BankState>().reserve[0];
    #[cfg(feature = "testing")]
    testing_log::take_paid();
    // 4 units at 25, a tax of 10 already taken: 90 left for the seller and the market.
    let mut funds = 90;
    let sale = GoodsRecord {
        seller: crown,
        buyer: Account::Households(market),
        good,
        qty: 4,
        value: 90,
        turn: ctx.turn(),
    };
    let from = ctx.world.journal.records().len();
    assert_eq!(
        cash_market_sale(&mut ctx.world, cell, sale, Some(&mut funds), None),
        (87, 0)
    );
    assert_eq!(funds, 0);
    assert_eq!(ctx.world.get::<BankState>().reserve[0] - wallet, 87);
    let commission: i64 = ctx.world.journal.records()[from..]
        .iter()
        .filter(|r| r.kind == TransferKind::MarketCommission)
        .map(|r| r.amount)
        .sum();
    assert_eq!(commission, 3);
    // The 600‰ carried: 10 more coins of sales owe 1 coin, not 0.
    assert_eq!(
        ctx.world
            .get::<MarketStore>()
            .preview_commission(cell, crown, 10),
        1
    );
    #[cfg(feature = "testing")]
    assert_eq!(testing_log::take_paid(), [(0, 87)]);
}
