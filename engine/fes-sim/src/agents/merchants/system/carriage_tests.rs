//! DEC-139: a merchant's per-unit carriage is the route charge times cost over capacity, the
//! per-trip fee stays times cost. These tests reach the private job to read the fee it charges.
use super::*;
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::merchants::statics::unit_factor;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_core::Fx;
use fes_data::{FileDataSource, MapDef};

const PACK: u8 = 0;
const CART: u8 = 1;
const WAGON: u8 = 2;

fn world() -> Simulation {
    let source = FileDataSource::new(flat_free_data_dir());
    let db = fes_data::database::GameDatabase::load(&source).unwrap();
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

/// A world with the system's statics and route caches ready, and a group with a route to leave by.
struct Rig {
    sim: Simulation,
    system: MerchantSystem,
    group: usize,
    node: i32,
    route: i32,
    good: i32,
}

impl Rig {
    fn new() -> Self {
        let mut sim = world();
        let ctx = sim.context_mut();
        let mut system = MerchantSystem {
            statics: Some(Statics::new(ctx)),
            ..MerchantSystem::default()
        };
        refresh_tolls(ctx);
        system.caches.prepare_routes(ctx);
        system.caches.prepare_coins(ctx);
        system.prepare_scratch(ctx);
        system.caches.refresh_insurers(ctx);
        let agents = ctx.world.get::<AgentTable>();
        let routes = ctx.services.get::<RouteTable>();
        let group = (0..agents.count())
            .find(|&a| routes.out_count[agents.node[a] as usize] > 0)
            .expect("a group at a node with routes");
        let node = agents.node[group];
        let route = routes.route_index[routes.out_start[node as usize] as usize];
        Self {
            sim,
            system,
            group,
            node,
            route,
            good: 0,
        }
    }

    /// Runs `f` on the job with this group holding `units` of one good, in `vehicle`.
    fn with_job<T>(
        &mut self,
        vehicle: u8,
        units: i32,
        weigh_sales: bool,
        f: impl FnOnce(&mut DetailedJob, usize) -> T,
    ) -> T {
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<AgentTable>().vehicle[self.group] = vehicle;
        let traits = MerchantTraitTable::new(&ctx.services.database.config);
        let mut state = JobState::take_from(&mut ctx.world);
        let mut rules = job_rules(ctx);
        rules.weigh_sales = weigh_sales;
        state.cargo_holder = vec![MERCHANT_HOLDER_BASE + self.group as i32];
        state.cargo_good = vec![self.good];
        state.cargo_quantity = vec![units];
        let statics = self.system.statics.as_ref().expect("statics");
        let places = places(ctx, statics, &self.system.caches);
        let groups = groups_of(ctx, statics, &traits);
        let scratch = &mut self.system.scratch;
        scratch.rows = vec![0];
        let mut job = DetailedJob {
            r: &rules,
            p: &places,
            g: &groups,
            s: &mut state,
            x: scratch,
        };
        f(&mut job, self.group)
    }

    fn fee(&mut self, vehicle: u8, units: i32) -> i64 {
        let route = self.route;
        self.with_job(vehicle, units, false, |job, a| {
            job.trip_charges(a, route).fee
        })
    }

    fn base(&self) -> i64 {
        let routes = self.sim.context().services.get::<RouteTable>();
        i64::from(routes.base_fee[self.route as usize])
    }
}

fn scaled(value: i64, permille: i64) -> i64 {
    Fx::mul_int_raw(value, Fx::from_permille(permille).raw())
}

fn assert_close(a: i64, b: i64, what: &str) {
    assert!((a - b).abs() <= 1, "{what}: {a} against {b}");
}

#[test]
fn wagon_pays_0_6_of_a_cart_per_unit() {
    let mut rig = Rig::new();
    let (base, units) = (rig.base(), 2000);
    let (wagon, cart) = (rig.fee(WAGON, units), rig.fee(CART, units));
    let cart_units = cart - base;
    assert!(cart_units > 10, "a load that pays something per unit");
    assert_close(
        wagon - scaled(base, 1800),
        scaled(cart_units, 600),
        "wagon per-unit part",
    );
}

#[test]
fn pack_pays_1_2_of_a_cart_per_unit() {
    let mut rig = Rig::new();
    let (base, units) = (rig.base(), 2000);
    let (pack, cart) = (rig.fee(PACK, units), rig.fee(CART, units));
    assert_close(
        pack - scaled(base, 600),
        scaled(cart - base, 1200),
        "pack per-unit part",
    );
}

#[test]
fn base_fee_still_scales_with_cost() {
    let mut rig = Rig::new();
    let base = rig.base();
    assert!(base > 0);
    assert_eq!(scaled(base, 1800), rig.fee(WAGON, 0));
    assert_eq!(scaled(base, 600), rig.fee(PACK, 0));
    assert_eq!(base, rig.fee(CART, 0));
}

#[test]
fn charge_matches_the_search() {
    let mut rig = Rig::new();
    // No tolls, so the planned cost is the fee alone.
    {
        let tolls = rig.sim.context_mut().services.get_mut::<NodeTolls>();
        tolls.tariff.fill(0);
        tolls.specialty_surcharge.fill(0);
    }
    let (node, route) = (rig.node, rig.route);
    for vehicle in [PACK, CART, WAGON] {
        let (fee, planned) = rig.with_job(vehicle, 25, false, |job, a| {
            let reach = job.reach_of(a, node);
            (
                job.trip_charges(a, route).fee,
                job.carry_worth(a, node, route, &reach).1,
            )
        });
        assert_eq!(fee, planned, "vehicle {vehicle}");
    }
}

#[test]
fn aggregate_pool_means_the_unit_factor() {
    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    ctx.services.get_mut::<LodState>().detail.fill(0);
    let node = rig.node;
    let agents = ctx.world.get_mut::<AgentTable>();
    let here: Vec<usize> = (0..agents.count())
        .filter(|&a| agents.node[a] == node)
        .collect();
    assert!(here.len() >= 2, "two groups at one node");
    for (i, &a) in here.iter().enumerate() {
        agents.home[a] = node;
        agents.mode[a] = MODE_AUTOMATED;
        agents.destination[a] = if i < 2 { -1 } else { 0 };
        agents.vehicle[a] = if i == 0 { WAGON } else { PACK };
    }
    let statics = rig.system.statics.as_ref().unwrap();
    let traits = MerchantTraitTable::new(&ctx.services.database.config);
    let mut pool = Pool::default();
    pool.pool_idle_groups(ctx, &traits, statics);
    let (wagon, pack) = (
        statics.vehicle_unit[usize::from(WAGON)],
        statics.vehicle_unit[usize::from(PACK)],
    );
    assert_eq!(2, pool.groups[node as usize]);
    assert_eq!((wagon + pack) / 2, pool.vehicle_unit[node as usize]);
    let mean = Fx::from_permille(900).raw();
    assert!((pool.vehicle_unit[node as usize] - mean).abs() <= 2);
}

#[test]
fn unit_factor_matches_the_table() {
    let rig = Rig::new();
    let statics = rig.system.statics.as_ref().unwrap();
    let permille = |p: i64| Fx::from_permille(p).raw();
    for (vehicle, expected) in [(PACK, 1200), (CART, 1000), (WAGON, 600)] {
        let got = statics.vehicle_unit[usize::from(vehicle)];
        assert!(
            (got - permille(expected)).abs() <= 1,
            "vehicle {vehicle}: {got} against {expected} permille"
        );
    }
}

#[test]
fn capacity_zero_falls_back_to_cost() {
    assert_eq!(1800, unit_factor(1800, 0));
    assert_eq!(1800, unit_factor(1800, -5));
}
