//! A founder buys a new facility's first seed (user rule 2026-12-22, "사서 채우기") through the
//! production job's own purchase path and reach, outside the week's run.
use super::job::{JobParams, ProductionJob};
use super::lines::lines_of_one;
use super::{company_taxpayer, warehouse_capacity, AidWeek, TakenColumns};
use crate::agents::{AgentTable, DemandForecast, DevelopmentState, FacilityTable, GroupTable};
use crate::agents::{LodState, PurseState};
use crate::context::Services;
use crate::economy::metal_purchases::MetalWeek;
use crate::economy::{MarketFlows, MarketStore};
use crate::stats::Account;
use crate::world::{NodeSpecialties, NodeTable, RoadDistances, WorldState};
use fes_core::Fx;
use fes_data::database::GameDatabase;
use fes_data::defs::{RecipeDef, RecipeLine};
use std::collections::BTreeMap;

/// A required input the recipe makes itself: its seed.
pub fn is_seed(recipe: &RecipeDef, line: &RecipeLine) -> bool {
    let base = line.good.base_index();
    recipe.outputs.iter().any(|o| o.good.base_index() == base)
}

/// Whether facilities of type `def_index` need seed to run.
pub fn needs_seed(db: &GameDatabase, def_index: i32) -> bool {
    let recipe = &db.recipes[db.facilities[def_index as usize].recipe];
    recipe.inputs.iter().any(|line| is_seed(recipe, line))
}

/// A facility of type `def` at `node`, as it stands after its founding or change of use: level
/// one at `efficiency`. `facility` may be the next row of the table, not yet added.
#[derive(Clone, Copy, Debug)]
pub struct SeedSite {
    pub facility: usize,
    pub node: i32,
    pub def: i32,
    pub efficiency: Fx,
}

impl SeedSite {
    /// The next facility the table will add, of type `def` at `node`.
    pub fn new_at(world: &WorldState, node: i32, def: i32) -> Self {
        Self {
            facility: world.get::<FacilityTable>().count(),
            node,
            def,
            efficiency: Fx::ONE,
        }
    }

    /// Facility `f` as it stands, or as type `def` after a change of use.
    pub fn of(world: &WorldState, f: usize, def: i32) -> Self {
        let facilities = world.get::<FacilityTable>();
        Self {
            facility: f,
            node: facilities.node[f],
            def,
            efficiency: Fx::from_raw(facilities.efficiency[f]),
        }
    }
}

/// What `times` such facilities pay for one run's seed each, bought from the sellers in reach now;
/// `None` when the reach does not hold it. Nothing in the world changes. A type without seed costs 0.
pub fn seed_cost(
    world: &mut WorldState,
    services: &Services,
    db: &GameDatabase,
    site: SeedSite,
    times: i64,
) -> Option<i64> {
    if !needs_seed(db, site.def) {
        return Some(0);
    }
    with_job(world, services, db, site, |job, _| {
        job.seed_cost(site.facility, times)
    })
}

/// Buys facility `f`'s seed for its current type into its store; the coins spent. The caller has
/// checked `seed_cost` and put the coins in the facility's purse.
pub fn buy_seed(world: &mut WorldState, services: &Services, db: &GameDatabase, f: usize) -> i64 {
    let def = world.get::<FacilityTable>().def_index[f];
    if !needs_seed(db, def) {
        return 0;
    }
    let site = SeedSite::of(world, f, def);
    with_job(world, services, db, site, |job, taxpayer| {
        job.buy_seed(f, taxpayer)
    })
}

/// Runs `act` on a production job over the world's columns whose only lines are `site`'s. A site
/// past the table's end gets level one, its node and no cash or group.
fn with_job<R>(
    world: &mut WorldState,
    services: &Services,
    db: &GameDatabase,
    site: SeedSite,
    act: impl FnOnce(&mut ProductionJob, &dyn Fn(Account, i32) -> bool) -> R,
) -> R {
    let nodes = services.get::<NodeTable>();
    let lines = lines_of_one(
        db,
        nodes,
        world.get::<MarketStore>(),
        services.get::<MarketFlows>(),
        services.get::<NodeSpecialties>(),
        services.get::<RoadDistances>(),
        world.get::<FacilityTable>(),
        world.get::<DevelopmentState>(),
        (site.facility, site.node, site.def),
    );
    let c = &db.config;
    let p = JobParams {
        seed: 0,
        turn: world.get::<crate::SimClock>().turn,
        stream: 0,
        grade_stream: 0,
        variance_permille: 0,
        good_count: world.get::<MarketStore>().good_base_price.len(),
        grade_up_chance_raw: 0,
        expansion_bonus_raw: c.facility_expansion_bonus.raw(),
        unaided_output_raw: c.facility_unaided_output.raw(),
        aided_grade_up_raw: c.facility_aided_grade_up.raw(),
        output_wage_raw: c.facility_output_wage.raw(),
        store_cap_weeks: i64::from(c.request_store_cap_weeks),
    };
    let mut taken = TakenColumns::take(world, nodes);
    let w = &*world;
    let facilities = w.get::<FacilityTable>();
    let count = facilities.count();
    let rows = count.max(site.facility + 1);
    // The site as it will stand: level one at its node and efficiency, its group as it is.
    let mut node = facilities.node.clone();
    let mut owner = facilities.owner.clone();
    let mut group = facilities.group.clone();
    let mut level = facilities.level.clone();
    let mut efficiency = facilities.efficiency.clone();
    node.resize(rows, site.node);
    owner.resize(rows, crate::agents::facilities::OWNER_NPC);
    group.resize(rows, -1);
    level.resize(rows, 1);
    efficiency.resize(rows, site.efficiency.raw());
    level[site.facility] = 1;
    efficiency[site.facility] = site.efficiency.raw();
    taken.cash.resize(rows, 0);
    let mut scratch = vec![vec![0i64; rows]; 4];
    let [output_wage, capacity, handed, input_cost] = &mut scratch[..] else {
        unreachable!("four scratch columns")
    };
    let mut metal = MetalWeek::default();
    let result = act(
        &mut ProductionJob {
            p,
            lines: &lines,
            cell_plan: &w.get::<DemandForecast>().plan,
            facility_node: &node,
            facility_owner: &owner,
            facility_group: &group,
            facility_base_wage: &[],
            facility_level: &level,
            facility_efficiency: &efficiency,
            aid: &AidWeek {
                habit: Vec::new(),
                subsidy: Vec::new(),
                key: Vec::new(),
            },
            node_float: &w.get::<PurseState>().node_float,
            household_account_node: &taken.household_account_node,
            subsidy_rate: &w.get::<DevelopmentState>().subsidy_rate,
            node_detail: &services.get::<LodState>().detail,
            modifier_mul: &services.get::<MarketFlows>().multipliers,
            markets: &mut taken.markets,
            continent: &nodes.continent,
            merchant_home: &w.get::<AgentTable>().home,
            merchant_group: &w.get::<AgentTable>().group,
            merchant_cash: &mut taken.merchant_cash,
            player_cash: &mut taken.player_cash,
            cell_produced: &mut taken.produced,
            facility_output_wage: output_wage,
            facility_output_capacity: capacity,
            facility_handed: handed,
            facility_input_cost: input_cost,
            facility_cash: &mut taken.cash,
            household_cash: &mut taken.household_cash,
            bank_reserve: &mut taken.bank_reserve,
            sovereign: &mut taken.sovereign,
            subsidy_left: &mut taken.left,
            aid_runs: &mut taken.aid_runs,
            aid_aided: &mut taken.aid_aided,
            aid_lined: &mut taken.aid_lined,
            store: &mut taken.store,
            cargo: &mut taken.cargo,
            warehouse: warehouse_capacity(c),
            group_node: &w.get::<GroupTable>().node,
            group_cash: &mut taken.group_cash,
            journal: &mut taken.journal,
            metal_allowance: &BTreeMap::new(),
            metal: &mut metal,
            #[cfg(feature = "testing")]
            staged: None,
        },
        &company_taxpayer(w, p.turn),
    );
    taken.cash.truncate(count);
    taken.restore(world);
    result
}

#[cfg(test)]
#[path = "seed_tests.rs"]
pub(crate) mod tests;
