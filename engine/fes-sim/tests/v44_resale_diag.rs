//! Read-only diagnostic for the V44 resale refusals (scratch, not for merging).
use fes_data::FileDataSource;
use fes_sim::agents::groups::{GroupTable, KIND_WHOLESALER};
use fes_sim::agents::player::PlayerState;
use fes_sim::commands::trade::{BuyGoods, SellGoods};
use fes_sim::economy::markets::dealer_offer;
use fes_sim::economy::MarketStore;
use fes_sim::world::NodeTable;
use fes_sim::agents::demand_forecast::retail_queue_at;
use fes_sim::economy::markets::WholesaleBids;
use fes_sim::{Command, CommandResult, SimulationBuilder};

fn ok(r: CommandResult) -> String {
    match r {
        CommandResult::Ok => "OK".into(),
        CommandResult::Error(e) => e,
    }
}

#[test]
#[ignore]
fn resale_diagnosis() {
    let src = FileDataSource::new(fes_core::testing::free_data_dir());
    let mut sim = SimulationBuilder::from_data(&src, 1).unwrap().build().unwrap();
    let start = sim.context().world.get::<PlayerState>().node;
    let (n_nodes, names): (usize, Vec<(i32, String, u8)>) = {
        let n = sim.context().services.get::<NodeTable>();
        (
            n.count(),
            (0..n.count() as i32)
                .map(|i| (i, n.name_of(i).to_string(), n.level[i as usize]))
                .collect(),
        )
    };
    println!("turn={} start_node={} nodes={}", sim.turn(), start, n_nodes);
    let cities: Vec<_> = names.iter().filter(|x| x.2 == 3).take(3).cloned().collect();
    let villages: Vec<_> = names.iter().filter(|x| x.2 == 4).take(3).cloned().collect();
    let mut targets = vec![names[start as usize].clone()];
    targets.extend(cities);
    targets.extend(villages);
    for (node, name, level) in targets {
        {
            let p = sim.context_mut().world.get_mut::<PlayerState>();
            p.node = node;
            for c in p.coins.iter_mut() {
                *c = 100_000;
            }
        }
        let (dealers, dealer_cash): (usize, i64) = {
            let g = sim.context().world.get::<GroupTable>();
            let d: Vec<_> = (0..g.count())
                .filter(|&i| g.kind[i] == KIND_WHOLESALER && g.node[i] == node)
                .collect();
            (d.len(), d.iter().map(|&i| g.cash[i]).sum())
        };
        println!("-- node {node} {name} level={level} C1 dealers={dealers} C2 cash={dealer_cash}");
        let goods = sim.context().services.database.goods.len() as i32;
        let mut tried = 0;
        for good in 0..goods {
            let (cell, stock, price) = {
                let m = sim.context().world.get::<MarketStore>();
                match m.try_find_cell(node as usize, good) {
                    Some(c) => (c, m.stock[c], m.price[c]),
                    None => continue,
                }
            };
            let buy = BuyGoods { good, quantity: 1, pay_from_deposit: false };
            let v = ok(buy.validate(sim.context()));
            if v != "OK" {
                if good < 4 || tried < 1 { println!("  good {good} stock={stock} price={price} buy refused: {v}"); }
                continue;
            }
            buy.apply(sim.context_mut());
            tried += 1;
            let sell = SellGoods { good, quantity: 1 };
            let m = sim.context().world.get::<MarketStore>();
            println!(
                "  good {good:3} stock={stock:4} price={price:4} C4 consign_room={} C5 offer={} sell={}",
                m.consign_room(cell),
                dealer_offer(m.price[cell]),
                ok(sell.validate(sim.context())),
            );
            let c = sim.context();
            let due = c.schedule.is_due(c.services.get::<NodeTable>().level_of(node), c.turn());
            let rq = retail_queue_at(&c.world, &c.services, &c.schedule, node, cell, c.turn());
            let room = rq.room;
            println!("      RQ {rq:?}");
            let dealer = { let g = c.world.get::<GroupTable>(); (0..g.count()).find(|&i| g.kind[i] == KIND_WHOLESALER && g.node[i] == node).unwrap() as i32 };
            let ready = WholesaleBids::at(c, node, cell, dealer).map(|w| w.ready_room());
            println!("      tier_due={due} C6 resale_room={room} C3 ready_room={ready:?}");
            if tried >= 12 {
                break;
            }
        }
    }
}

#[test]
#[ignore]
fn resale_by_week() {
    let src = FileDataSource::new(fes_core::testing::free_data_dir());
    let mut sim = SimulationBuilder::from_data(&src, 1).unwrap().build().unwrap();
    let node = sim.context().world.get::<PlayerState>().node;
    let level = sim.context().services.get::<NodeTable>().level[node as usize];
    for _ in 0..10 {
        let turn = sim.turn();
        for c in sim.context_mut().world.get_mut::<PlayerState>().coins.iter_mut() { *c = 100_000; }
        let good = 4;
        let cell = sim.context().world.get::<MarketStore>().try_find_cell(node as usize, good).unwrap();
        let buy = BuyGoods { good, quantity: 1, pay_from_deposit: false };
        let b = ok(buy.validate(sim.context()));
        if b == "OK" { buy.apply(sim.context_mut()); }
        let c = sim.context();
        let due = c.schedule.is_due(c.services.get::<NodeTable>().level_of(node), c.turn());
        let room = retail_queue_at(&c.world, &c.services, &c.schedule, node, cell, c.turn()).room;
        let sell = SellGoods { good, quantity: 1 };
        println!("turn {turn} level {level} due={due} buy={b} room={room} sell={}", ok(sell.validate(c)).replace("No funded buyer is bidding for this good here.", "NOBID"));
        sim.step().unwrap();
    }
}
