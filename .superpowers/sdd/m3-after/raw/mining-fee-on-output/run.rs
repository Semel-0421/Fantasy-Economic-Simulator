//! data, weeks: the mining rights of a run, by year. `G`/`L`: a right granted or lapsed, `Y`: a year.
use fes_data::{database::GameDatabase, FileDataSource, MapDef};
use fes_sim::agents::FacilityTable;
use fes_sim::economy::mining_rights::{mined_metal, MiningRights};
use fes_sim::{SimEventRecord, Simulation, SimulationBuilder};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let source = FileDataSource::new(a[1].clone().into());
    let mut sim = SimulationBuilder::from_data(&source, 1).unwrap().build().unwrap();
    let start = sim.turn();
    println!("# start turn {start}");
    let weeks: i32 = a[2].parse().unwrap();
    let (mut granted, mut free, mut lapsed, mut fees, mut worst) = (0, 0, 0, 0i64, 0i64);
    for week in 1..=weeks {
        let turn = sim.turn();
        for event in sim.step().unwrap().events {
            match event {
                SimEventRecord::MiningRightGranted(g) => {
                    println!("G,{week},{turn},{},{},{},{},{}", g.facility, g.nation, g.metal, g.expires_turn, g.fee);
                    granted += 1;
                    free += i32::from(g.fee == 0);
                    fees += g.fee;
                }
                SimEventRecord::MiningRightLapsed(l) => {
                    println!("L,{week},{turn},{},{},{}", l.facility, l.nation, l.metal);
                    lapsed += 1;
                }
                _ => {}
            }
        }
        let world = sim.world();
        let nodes = sim.context().services.get::<fes_sim::world::NodeTable>();
        let supply = &world.get::<fes_sim::economy::CurrencyState>().coin_supply;
        for c in 0..supply.len() {
            worst = worst.max((fes_sim::agents::seeding::continent_money(world, nodes, c) - supply[c]).abs());
        }
        let now = sim.turn();
        if now % 52 != 0 && week != weeks {
            continue;
        }
        let db = &sim.context().services.database;
        let (table, rights) = (world.get::<FacilityTable>(), world.get::<MiningRights>());
        let mut mines = (0, 0);
        let mut dug = [0i64; 2];
        let mut share = [0i64; 2];
        for f in (0..table.count()).filter(|&f| table.level[f] > 0) {
            let Some(metal) = mined_metal(db, table.def_index[f]) else { continue };
            let row = rights.row(f);
            // At a year's end a right that ends this very turn still held to its last week.
            let held = row.is_some_and(|r| rights.expires_turn[r] >= now);
            mines.0 += 1;
            mines.1 += i32::from(!held);
            dug[metal] += row.map_or(0, |r| rights.dug[r]);
            share[metal] += row.map_or(0, |r| rights.share[r]);
            println!("M,{week},{now},{f},{metal},{},{},{},{}", u8::from(held), table.cash[f], row.map_or(-1, |r| rights.dug[r]), row.map_or(-1, |r| rights.expires_turn[r]));
        }
        let bytes = sim.save();
        let services = &sim.context().services;
        let (db, map): (GameDatabase, MapDef) = ((*services.database).clone(), (*services.map).clone());
        let same = Simulation::load(db, map, &bytes).unwrap().save() == bytes;
        println!("Y,{week},{now},granted={granted},free={free},lapsed={lapsed},fees={fees},mines={},without={},dug={dug:?},share={share:?},gap={worst},same_bytes={same}", mines.0, mines.1);
        (granted, free, lapsed, fees) = (0, 0, 0, 0);
    }
    println!("# done {:x}", sim.world_hash());
}
