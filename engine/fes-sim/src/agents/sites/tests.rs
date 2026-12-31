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
    open_site(&mut ctx.world, &ctx.services, work);
    let [excess, target, bill, floor] = before;
    let after = [excess - price, target, bill, floor + price];
    assert_eq!(seen(&mut sim), after);
}

#[test]
fn a_road_counts_paid_escrow_once_and_refunds_separately() {
    use crate::agents::requests::request_id;
    use crate::stats::Record;
    let mut sim = tile_sim(2);
    let ctx = sim.context_mut();
    let turn = ctx.turn();
    let road = PlayerRoadWeek {
        from: 0,
        to: 1,
        continent: 0,
        paid: 7,
        reserved: 0,
        estimate: 100,
        remaining: 80,
        steps: 1,
        weeks: 5,
        given_up: false,
        staged: true,
        turn,
    };
    let j = &mut ctx.world.journal;
    j.player_roads.insert(4, (38, road));
    let mut balance = 100;
    let mut recipient = 0;
    for (site, kind, amount) in [
        (4, TransferKind::SiteGoods, 16),
        (4, TransferKind::Tax, 4),
        (4, TransferKind::Withdraw, 18),
        (5, TransferKind::SiteGoods, 6),
    ] {
        let payer = Account::RequestEscrow(request_id(Poster::Site(site), 1));
        let payee = if kind == TransferKind::Withdraw {
            Account::Player(0)
        } else {
            Account::Households(0)
        };
        j.transfer_buffered(
            Record {
                payer,
                payee,
                amount,
                kind,
                turn,
            },
            &mut balance,
            &mut recipient,
        );
    }
    finish_player_roads(ctx);
    let mut payments = ctx.events.pending_since::<PlayerRoadWeek>(0);
    let paid = payments.next().unwrap();
    assert_eq!((paid.paid, paid.reserved, paid.remaining), (27, -38, 80));
    assert!(payments.next().is_none());
}
