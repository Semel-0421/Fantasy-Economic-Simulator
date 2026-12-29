use super::*;
use crate::agents::road_works::samples::tile_sim;
use crate::economy::credibility::Credibility;
use crate::economy::emergency::bill_of as emergency_bill;
use crate::economy::fiscal_year::snapshot_year_end;
use crate::economy::metal_purchases::preempt_budget;
use crate::world::{SettlementLand, TileGround};
use crate::{SimClock, Simulation};

/// K-f: what a state has promised to its works is not free, and it raises no target.
#[test]
fn a_promise_is_neither_free_nor_a_target() {
    let mut sim = tile_sim(2);
    let nation = 0;
    let world = &mut sim.context_mut().world;
    world.get_mut::<SimClock>().turn = 51;
    world.get_mut::<BankState>().reserve[nation] += 5_000_000;
    let seen = |sim: &mut Simulation| {
        let ctx = sim.context_mut();
        snapshot_year_end(ctx);
        let year = ctx.world.get::<Credibility>();
        let (excess, target) = (year.year_end_excess[nation], year.year_end_target[nation]);
        let floor = preempt_budget(&ctx.world, &ctx.services).floor[nation];
        [excess, target, emergency_bill(ctx, nation), floor]
    };
    let before = seen(&mut sim);
    assert!(before.iter().all(|&coins| coins > 0), "{before:?}");

    let services = &sim.context().services;
    let ground = TileGround::of(services).unwrap();
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let land = services.get::<SettlementLand>();
    let own = |&node: &i32| banks.nation_of(nodes, node) == nation as i32;
    let mut places = (0..nodes.count() as i32).filter(own);
    let place = places.find_map(|node| Some((node, land.tile_of(node)?)));
    let (place, tile) = place.expect("a place of the nation");
    let holder = WorkHolder::Nation(nation as i32);
    let tiles = vec![tile as u32];
    let work = ground.work(WorkKind::Harbour, tiles, holder, (place, place), 99);
    let price = services.database.config.state_harbor_cost;
    let ctx = sim.context_mut();
    open_site(&mut ctx.world, &ctx.services.database, work);
    let [excess, target, bill, floor] = before;
    let after = [excess - price, target, bill, floor + price];
    assert_eq!(seen(&mut sim), after);
}
