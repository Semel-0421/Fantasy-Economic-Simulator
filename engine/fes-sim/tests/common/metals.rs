//! Coin-metal helpers (Plan 4m): the sample's mines, and the staged output of a facility's week.
use super::sample_config;
use fes_data::{database::GameDatabase, MapDef};
use fes_sim::agents::production::StagedOutputs;
use fes_sim::agents::FacilityTable;
use fes_sim::economy::mining_rights::{mined_metal, set_up_rights, yearly_capacity, MiningRights};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{SimClock, Simulation, SimulationBuilder};

/// Y5. Offered bullion is already counted among the market lots.
pub fn assert_physical_balance(sim: &Simulation, what: &str) {
    use fes_sim::economy::coinage::Coinage;
    use fes_sim::economy::metal_flows::{fine_outside_coins, MetalFlows};
    let world = sim.world();
    let f = world.get::<MetalFlows>();
    let t = world.get::<fes_sim::economy::treasure::Treasure>();
    assert!(
        t.household
            .iter()
            .chain(&t.noble)
            .chain(&t.crown)
            .chain(&t.state)
            .all(|&units| units >= 0),
        "{what}: negative treasure stock"
    );
    for m in 0..2 {
        let struck = world.get::<Coinage>().struck[m].iter().sum::<i64>();
        let expected = f.start[m] + f.dug[m] + f.made[m]
            - (f.worked_in[m] - f.pieces_out[m])
            - f.melt_loss[m]
            - f.other_out[m]
            - 1000 * struck;
        assert_eq!(
            fine_outside_coins(world, m),
            expected,
            "{what}, metal {m}: {f:?}"
        );
    }
}

/// The facilities that dig `metal`, by index.
pub fn mines(sim: &Simulation, metal: usize) -> Vec<usize> {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    (0..facilities.count())
        .filter(|&f| mined_metal(db, facilities.def_index[f]) == Some(metal))
        .collect()
}

/// The nation has no mine of `metal`: those it has are closed and hold no right.
pub fn remove_mines(sim: &mut Simulation, nation: usize, metal: usize) {
    let r = sim.world().get::<MiningRights>();
    let of_nation = |f: &usize| {
        r.row(*f)
            .is_some_and(|row| r.nation[row] as usize == nation)
    };
    let closed: Vec<usize> = mines(sim, metal).into_iter().filter(of_nation).collect();
    let ctx = sim.context_mut();
    for f in closed {
        ctx.world.get_mut::<FacilityTable>().level[f] = 0;
    }
    set_up_rights(&mut ctx.world, &ctx.services);
}

/// `yearly_capacity` of the facility.
pub fn capacity_of(sim: &Simulation, facility: usize) -> i64 {
    yearly_capacity(sim.world(), &sim.context().services, facility)
}

pub fn rights(sim: &mut Simulation) -> &mut MiningRights {
    sim.context_mut().world.get_mut::<MiningRights>()
}

/// Sets the facility's cash; the difference comes from, or goes to, its continent's households.
pub fn set_facility_cash(sim: &mut Simulation, facility: usize, coins: i64) {
    let held = sim.world().get::<FacilityTable>().cash[facility];
    move_coins(
        sim,
        Account::Facility(facility as i32),
        facility,
        coins - held,
    );
}

/// Moves `coins` between the households of the facility's continent and `account`.
pub fn move_coins(sim: &mut Simulation, account: Account, facility: usize, coins: i64) {
    let nodes = sim.context().services.get::<NodeTable>();
    let at = |node: usize| nodes.continent[node];
    let home = at(sim.world().get::<FacilityTable>().node[facility] as usize);
    let households: Vec<usize> = (0..nodes.count()).filter(|&n| at(n) == home).collect();
    let world = &mut sim.context_mut().world;
    let mut left = coins.abs();
    for node in households {
        let purse = Account::Households(node as i32);
        let (from, to) = if coins > 0 {
            (purse, account)
        } else {
            (account, purse)
        };
        left -= transfer(world, from, to, left, TransferKind::Transfer);
    }
    assert_eq!(left, 0, "the households have enough coins");
}

pub fn set_turn(sim: &mut Simulation, turn: i32) {
    sim.context_mut().world.get_mut::<SimClock>().turn = turn;
}

/// The price of `item` on the market of `node`.
pub fn set_metal_price(sim: &mut Simulation, node: usize, item: i32, price: i64) {
    let market = sim.context().services.get::<NodeTable>().core[node] as usize;
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(market, item).expect("a market cell");
    markets.price[cell] = price as i32;
}

fn staged(sim: &mut Simulation) -> &mut StagedOutputs {
    let services = &mut sim.context_mut().services;
    if services.try_get::<StagedOutputs>().is_none() {
        services.add(StagedOutputs::default()).expect("one service");
    }
    services.get_mut::<StagedOutputs>()
}

/// The facility's finished outputs of that week, (item, units), in place of what the recipe would
/// plan; inputs, wages and the steps after planning run as usual.
pub fn stage_output(sim: &mut Simulation, facility: usize, week: i32, outputs: &[(i32, i64)]) {
    staged(sim).weeks.insert((facility, week), outputs.to_vec());
}

/// Other batches, besides the staged one, that the week could still bring the facility.
pub fn stage_possible(sim: &mut Simulation, facility: usize, batches: Vec<Vec<(i32, i64)>>) {
    staged(sim).possible.insert(facility, batches);
}

/// The facility puts out nothing in that week.
pub fn idle_week(sim: &mut Simulation, facility: usize, week: i32) {
    stage_output(sim, facility, week, &[]);
}

/// Every week without a staged output puts out exactly the recipe's units at the facility's
/// capacity, at the recipe's grade.
pub fn pin_production(sim: &mut Simulation, facility: usize) {
    let db = &sim.context().services.database;
    let def = sim.world().get::<FacilityTable>().def_index[facility] as usize;
    let outputs = &db.recipes[db.facilities[def].method(db.era()).recipe].outputs;
    assert_eq!(outputs.len(), 1, "a pinned facility has one output line");
    let item = outputs[0].good.0;
    let week = capacity_of(sim, facility) / 52;
    staged(sim).every_week.insert(facility, vec![(item, week)]);
}

/// The free data's world, flat start, with the definitions of `era` (shipped runs load era 1).
pub fn world_at_era(era: u8, seed: u64) -> Simulation {
    world_at_era_with(era, seed, &[])
}

pub fn world_at_era_with(era: u8, seed: u64, rows: &[&str]) -> Simulation {
    let even = [
        "production.variance_permille,0",
        "facility.aided_grade_up_permille,0",
    ];
    let source = sample_config(&[&even[..], rows].concat());
    let db = GameDatabase::load_at_era(&source, era).expect("definitions");
    SimulationBuilder::new(db, MapDef::load(&source).expect("map"), seed)
        .with_default_modules()
        .expect("modules")
        .build()
        .expect("world")
}
