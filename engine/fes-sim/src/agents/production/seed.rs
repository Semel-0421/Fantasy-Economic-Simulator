//! A founder buys a new facility's first seed (user rule 2026-12-22, "사서 채우기") through the
//! production job's own purchase path and reach, outside the week's run.
use super::job::{capacity_output, Harvests, JobParams, LackBook, ProductionJob};
use super::lines::{input_grades, input_sources, lines_of_one};
use super::{company_taxpayer, warehouse_capacity, AidWeek, TakenColumns};
use crate::agents::{AgentTable, DevelopmentState, FacilityTable, GroupTable};
use crate::agents::{InputStore, LodState, PurseState};
use crate::context::Services;
use crate::economy::markets::sovereign_seat;
use crate::economy::metal_purchases::MetalWeek;
use crate::economy::{HouseholdCash, MarketFlows, MarketStore};
use crate::stats::series::idle::IdleWeek;
use crate::stats::Account;
use crate::world::{NodeSpecialties, NodeTable, RoadDistances, WorldState};
use fes_core::{Fx, GoodId};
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
    takes_seed(db.starting_recipe(def_index))
}

fn takes_seed(recipe: &RecipeDef) -> bool {
    recipe.inputs.iter().any(|line| is_seed(recipe, line))
}

/// A facility of type `def` at `node`, as it stands after its founding or change of use: level
/// one at `efficiency`, or at `level` when it stands as it is. `facility` may be the next row of
/// the table, not yet added.
#[derive(Clone, Copy, Debug)]
pub struct SeedSite {
    pub facility: usize,
    pub node: i32,
    pub def: i32,
    pub efficiency: Fx,
    pub level: i32,
    /// The era of the method it runs.
    pub method: u8,
}

impl SeedSite {
    /// The next facility the table will add, of type `def` at `node`, built for `method`.
    pub fn new_at(world: &WorldState, node: i32, def: i32, method: u8) -> Self {
        Self {
            facility: world.get::<FacilityTable>().count(),
            node,
            def,
            efficiency: Fx::ONE,
            level: 1,
            method,
        }
    }

    /// Facility `f` as type `def` after a change of use, which sets level one and `method`.
    pub fn of(world: &WorldState, f: usize, def: i32, method: u8) -> Self {
        let facilities = world.get::<FacilityTable>();
        Self {
            facility: f,
            node: facilities.node[f],
            def,
            efficiency: Fx::from_raw(facilities.efficiency[f]),
            level: 1,
            method,
        }
    }

    /// Facility `f` as it stands, at its own level.
    pub(crate) fn standing(world: &WorldState, f: usize) -> Self {
        let facilities = world.get::<FacilityTable>();
        Self {
            level: facilities.level[f],
            ..Self::of(world, f, facilities.def_index[f], facilities.method[f])
        }
    }

    pub(crate) fn recipe<'d>(&self, db: &'d GameDatabase) -> &'d RecipeDef {
        &db.recipes[db.facilities[self.def as usize].method(self.method).recipe]
    }
}

/// Seed units already promised to earlier sites of one batch, by cell: a later quote does not
/// count them again. Only new sites (`SeedSite::new_at`) may share one: an existing facility's
/// own lots are not in it, so two existing facilities must each quote on their own.
pub type SeedTaken = BTreeMap<usize, i64>;

/// What `site` pays for one run's seed, bought from the sellers in reach now as `buy_seed` buys
/// it, less the units `taken` promised before; `None` when the reach does not hold it. On `Some`
/// the units are added to `taken`. A read of the world, no more: a type without seed costs 0.
pub fn seed_cost(
    world: &WorldState,
    services: &Services,
    db: &GameDatabase,
    site: SeedSite,
    taken: &mut SeedTaken,
) -> Option<i64> {
    let recipe = site.recipe(db);
    if !takes_seed(recipe) {
        return Some(0);
    }
    // A store that may hold no seed cannot be seeded.
    if db.config.request_store_cap_weeks < 1 {
        return None;
    }
    debug_assert!(
        taken.is_empty() || site.facility >= world.get::<FacilityTable>().count(),
        "a shared seed ledger is for new sites only"
    );
    let store = world.get::<InputStore>();
    let bonus = db.config.facility_expansion_bonus.raw();
    let capacity = capacity_output(site.efficiency.raw(), site.level, bonus);
    let mut basket = Basket::new(world, services, (site.facility, site.node), taken);
    for line in recipe.inputs.iter().filter(|line| is_seed(recipe, line)) {
        let held: i64 = input_grades(line.good.0)
            .iter()
            .map(|&g| store.held(site.facility, g))
            .sum();
        let need = Fx::mul_int_raw(i64::from(line.quantity), capacity.raw()) - held;
        if basket.add(line.good, need.max(0)) > 0 {
            return None;
        }
    }
    let Basket { cost, took, .. } = basket;
    for (cell, units) in took {
        *taken.entry(cell).or_default() += units;
    }
    Some(cost)
}

/// What a facility would buy from the shelves in reach now, as `ProductionJob::buy_from` buys:
/// nearest market first, its own lots for nothing, the road paid for every unit.
pub(crate) struct Basket<'a> {
    world: &'a WorldState,
    services: &'a Services,
    buyer: Account,
    node: i32,
    /// Units of others promised before, by cell.
    promised: &'a SeedTaken,
    took: SeedTaken,
    own_took: SeedTaken,
    pub cost: i64,
}

impl<'a> Basket<'a> {
    pub fn new(
        world: &'a WorldState,
        services: &'a Services,
        (facility, node): (usize, i32),
        promised: &'a SeedTaken,
    ) -> Self {
        Self {
            world,
            services,
            buyer: Account::Facility(facility as i32),
            node,
            promised,
            took: SeedTaken::new(),
            own_took: SeedTaken::new(),
            cost: 0,
        }
    }

    /// Adds `units` of a good in any grade; the units the reach lacks.
    pub fn add(&mut self, good: GoodId, units: i64) -> i64 {
        let (nodes, roads) = (self.services.get(), self.services.get::<RoadDistances>());
        let markets = self.world.get::<MarketStore>();
        let mut left = units;
        for (_, cell, haul) in input_sources(nodes, markets, roads, self.node, good) {
            if left == 0 {
                break;
            }
            let (others, own) = self.on_offer(nodes, cell);
            let units = left.min(others + own);
            if units > 0 {
                let from_own = own.min(units);
                let price = i64::from(markets.price[cell]);
                self.cost += (units - from_own) * price + units * i64::from(haul);
                *self.took.entry(cell).or_default() += units - from_own;
                *self.own_took.entry(cell).or_default() += from_own;
                left -= units;
            }
        }
        left
    }

    /// Units of other sellers and of its own in `cell`, less those promised or in the basket.
    fn on_offer(&self, nodes: &NodeTable, cell: usize) -> (i64, i64) {
        let home = nodes.continent[self.node as usize];
        let sells = |owner| sells_to(self.world, nodes, home, owner);
        let markets = self.world.get::<MarketStore>();
        let (others, own) = markets.buyable_units(cell, self.buyer, sells);
        let of = |ledger: &SeedTaken| ledger.get(&cell).copied().unwrap_or(0);
        let others = i64::from(others) - of(self.promised) - of(&self.took);
        (others.max(0), (i64::from(own) - of(&self.own_took)).max(0))
    }
}

/// The job's `eligible_owner` read from the world: whether `owner` sells to a facility on
/// continent `home`.
fn sells_to(world: &WorldState, nodes: &NodeTable, home: i32, owner: Account) -> bool {
    if let Account::Player(coin) = owner {
        return coin == home;
    }
    if let Some((_, seat)) = sovereign_seat(world, nodes, owner) {
        return seat == home;
    }
    let node = match owner {
        Account::Facility(id) => world.get::<FacilityTable>().node.get(id as usize).copied(),
        Account::Merchant(id) => world.get::<AgentTable>().home.get(id as usize).copied(),
        Account::Group(id) => world.get::<GroupTable>().node.get(id as usize).copied(),
        Account::Households(node) if (node as usize) < world.get::<HouseholdCash>().cash.len() => {
            Some(node)
        }
        _ => None,
    };
    node.and_then(|n| nodes.continent.get(n as usize)) == Some(&home)
}

/// Buys facility `f`'s seed for the method it runs into its store from its own cash; the coins
/// spent. `None` when the reach does not hold it or `f` cannot pay it: then nothing changes.
pub fn buy_seed(
    world: &mut WorldState,
    services: &Services,
    db: &GameDatabase,
    f: usize,
) -> Option<i64> {
    let site = SeedSite::standing(world, f);
    if !takes_seed(site.recipe(db)) {
        return Some(0);
    }
    let quote = seed_cost(world, services, db, site, &mut SeedTaken::new())?;
    // A quote of nothing moves no coins: a cash below nothing (a loaded save) does not stop it.
    if quote > 0 && world.get::<FacilityTable>().cash[f] < quote {
        return None;
    }
    let spent = with_job(world, services, db, f, |job, taxpayer| {
        job.buy_seed(f, taxpayer)
    });
    debug_assert_eq!(spent, quote, "the seed costs what it was quoted");
    Some(spent)
}

/// The parameters of a job that only buys: no draw, no variance.
fn seed_params(world: &WorldState, db: &GameDatabase) -> JobParams {
    let c = &db.config;
    JobParams {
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
    }
}

/// Runs `act` on a production job over the world's columns whose only lines are facility `f`'s.
pub(super) fn with_job<R>(
    world: &mut WorldState,
    services: &Services,
    db: &GameDatabase,
    f: usize,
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
        world.get::<DevelopmentState>(),
        SeedSite::standing(world, f),
    );
    let (c, p) = (&db.config, seed_params(world, db));
    // A purchase takes nothing out of a treasury, and in Finance the lords have their parts.
    let mut taken = TakenColumns::take(world, services, &[]);
    let w = &*world;
    let facilities = w.get::<FacilityTable>();
    let [mut output_wage, mut output_worth, mut capacity, mut handed, mut input_cost] =
        [(); 5].map(|()| vec![0i64; f + 1]);
    let mut metal = MetalWeek::default();
    let result = act(
        &mut ProductionJob {
            p,
            lines: &lines,
            facility_plan: &[],
            facility_node: &facilities.node,
            facility_owner: &facilities.owner,
            facility_group: &facilities.group,
            facility_quality: &[],
            facility_base_wage: &[],
            facility_level: &facilities.level,
            facility_efficiency: &facilities.efficiency,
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
            facility_output_wage: &mut output_wage,
            facility_output_worth: &mut output_worth,
            facility_output_capacity: &mut capacity,
            facility_handed: &mut handed,
            idle: &mut IdleWeek::new(f + 1),
            facility_input_cost: &mut input_cost,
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
            names: &mut taken.names,
            warehouse: warehouse_capacity(c),
            group_node: &w.get::<GroupTable>().node,
            group_cash: &mut taken.group_cash,
            liens: &mut taken.liens,
            harvests: Harvests::new(&[], &mut taken.crops),
            journal: &mut taken.journal,
            metal_allowance: &BTreeMap::new(),
            metal: &mut metal,
            // Such a purchase is no weekly run: it records no lack and counts no unit for one.
            facility_lack: &mut LackBook::default(),
            #[cfg(feature = "testing")]
            staged: None,
        },
        &company_taxpayer(w, p.turn),
    );
    taken.restore(world);
    result
}

#[cfg(test)]
#[path = "seed_tests.rs"]
pub(crate) mod tests;
