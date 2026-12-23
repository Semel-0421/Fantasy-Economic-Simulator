use super::*;
use crate::stats::Account;

#[test]
fn only_dispatched_cargo_contributes_to_freight_when_unloaded() {
    let mut rig = Rig::new();
    let source = rig.node;
    let ctx = rig.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let markets = ctx.world.get::<MarketStore>();
    let mut source_cells = (0..markets.market_cell_count[source as usize])
        .map(|n| (markets.market_cell_start[source as usize] + n) as usize);
    let (cell, route, destination, resale_cell) = source_cells
        .find_map(|cell| {
            let start = routes.out_start[source as usize] as usize;
            (start..start + routes.out_count[source as usize] as usize).find_map(|index| {
                let route = routes.route_index[index];
                let dest = routes.to[route as usize] as usize;
                if nodes.continent[dest] != nodes.continent[source as usize] {
                    return None;
                }
                Some((
                    cell,
                    route,
                    dest,
                    markets.try_find_cell(dest, markets.cell_good[cell])?,
                ))
            })
        })
        .expect("a domestic route with a shared good");
    rig.good = markets.cell_good[cell];
    let groups = ctx.world.get_mut::<GroupTable>();
    let local = groups.add_wholesaler(source) as usize;
    let remote = groups.add_wholesaler(destination as i32) as usize;
    rig.system.caches.refresh_insurers(ctx);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[cell] = 10;
    markets.price[resale_cell] = 10;
    assert!(markets.consign_owned(cell, Account::Group(local as i32), 10));

    rig.with_job(PACK, 0, false, |job, a| {
        job.x.first_row[a] = 0;
        job.x.next_row = vec![-1];
        job.s.cash[a] = 100_000;
        assert!(job.buy_load(a, source, cell as i32, 4));
        job.s.group_cash[local] = 8;
        job.x.resale_room.insert(cell, 4);
        let mut carried = 4;
        job.sell_for_coins(a, source, 0, cell as i32, 8, &mut carried);
        assert_eq!(carried, 3);
        job.depart(a, source, route);
        assert_eq!(job.s.destination[a], destination as i32);
        job.s.group_cash[remote] = 16;
        job.x.resale_room.insert(resale_cell, 3);
        job.sell_for_coins(
            a,
            destination as i32,
            0,
            resale_cell as i32,
            8,
            &mut carried,
        );
        assert_eq!(carried, 1);
    });

    let freight = &rig.sim.context().world.merchant_freight;
    let delivered = &freight.quarter(1, 1).unwrap().delivered;
    assert_eq!(delivered.len(), 1);
    assert_eq!(
        delivered.get(&(source, destination as i32, rig.good)),
        Some(&2)
    );
}
