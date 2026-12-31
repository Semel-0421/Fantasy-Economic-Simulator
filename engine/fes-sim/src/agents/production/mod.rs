//! `agents.production` (C# `ProductionSystem`): facilities turn recipe inputs into outputs every
//! week, consign or store them, pay upkeep and dividends, and go bankrupt after weeks of unpaid wages.
pub mod bankruptcy;
pub mod demand;
pub(crate) mod first_costs;
pub mod job;
pub mod lines;
pub(crate) mod lines_cache;
pub(crate) mod machines;
pub mod seed;
#[cfg(feature = "testing")]
mod staging;
pub mod upkeep;

use self::bankruptcy::expire_warehouse_claims;
use self::demand::FacilityDemand;
use self::job::survey::Batching;
use self::job::{FullWeek, Harvests, JobParams, ProductionJob};
use self::lines::{build_lines, Lines};
use self::upkeep::{pass_on_dividends, pay_holders, snapshot_dividends, Upkeep};
use super::cargo::CargoCapacity;
use super::credit::Liens;
use super::development::{AidPolicy, SubsidyPolicy, AID_MANDATE, AID_SUBSIDY};
use super::dispositions::draw_new;
use super::facilities::OWNER_PLAYER;
use super::groups::{work_blocked, HABIT_CALCULATING, HABIT_CUSTOMARY};
use super::intermediation::tax_books::company_period;
use super::local_rule::toll::unpaid_parts;
use super::money_ledger::state_excess;
use super::regional_guilds::books::GuildBooks;
use super::regional_guilds::names::law::NameWeek;
use super::requests::makers::plans_with_orders;
use super::requests::settle;
use super::research::{Dues, Research};
use super::{
    AgentTable, BankState, CargoTable, ContractTable, DemandForecast, DevelopmentState,
    FacilityTable, GroupTable, IncomeTaxState, InputStore, LodState, NobleState, PurseState,
};
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::{Services, SimContext};
use crate::economy::metal_purchases::{close_metal_week, open_metal_week, MetalWeek};
use crate::economy::mining_rights::{fee_savings, weekly_allowances};
use crate::economy::sovereign_sales::SovereignPurses;
use crate::economy::{CurrencyState, HouseholdCash, MarketFlows, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::seasons::calendar::Calendar;
use crate::seasons::crops::{SeasonNow, StandingCrops};
use crate::seasons::sold_out::WeekDemand;
use crate::stats::series::idle::IdleWeek;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeSpecialties, NodeTable, RoadDistances, WorldState};
use fes_core::det::det_hash;
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use fes_data::defs::RecipeDef;
use std::sync::Arc;

#[cfg(feature = "testing")]
pub use staging::StagedOutputs;

pub use bankruptcy::{FacilityBankrupt, LostWarehouseCleared, NpcLoanDefaulted};

const SYSTEM_ID: &str = "agents.production";

/// C# `DevelopmentState.RefreshSubsidyRates`: the rates follow the policies in force. Unsaved, so
/// derived from the saved policies whenever production needs them.
pub fn refresh_subsidy_rates(development: &mut DevelopmentState, goods: usize, rate_raw: i64) {
    let DevelopmentState {
        subsidies,
        subsidy_rate,
        ..
    } = development;
    fill_subsidy_rates(subsidy_rate, subsidies, goods, rate_raw);
}

/// The rates `refresh_subsidy_rates` writes, into `rate`.
pub fn fill_subsidy_rates(rate: &mut [i64], subsidies: &[SubsidyPolicy], goods: usize, raw: i64) {
    rate.fill(0);
    for p in subsidies {
        rate[p.nation as usize * goods + p.good as usize] = raw;
    }
}

/// Each facility's aid terms for the week (aid redesign 5.3), resolved once before the job.
pub struct AidWeek {
    /// The owner group's habit: calculating without a group, customary for the player and under a
    /// live mandate for the facility's float and first output's base good.
    pub habit: Vec<u8>,
    /// Raw Fx share of the aid's cost the state pays under a live aid subsidy, else 0.
    pub subsidy: Vec<i64>,
    /// `float * base goods + base good` of the first output, else -1 (no float or no output).
    pub key: Vec<i32>,
}

/// The aid terms of every facility this week.
pub fn aid_week(w: &WorldState, db: &GameDatabase) -> AidWeek {
    let facilities = w.get::<FacilityTable>();
    let policies = &w.get::<DevelopmentState>().aid_policies;
    let bases = db.base_good_count() as i32;
    let mut week = AidWeek {
        habit: Vec::with_capacity(facilities.count()),
        subsidy: Vec::with_capacity(facilities.count()),
        key: Vec::with_capacity(facilities.count()),
    };
    for f in 0..facilities.count() {
        let (nation, base) = aid_place(w, db, f);
        week.habit.push(aid_habit(w, db, f));
        week.subsidy
            .push(if live(policies, AID_SUBSIDY, nation, base) {
                db.config.aid_subsidy_share.raw()
            } else {
                0
            });
        // Every facility that runs counts, with an aid line or not (design 5.3: "its facilities").
        let counted = nation >= 0 && base >= 0;
        week.key
            .push(if counted { nation * bases + base } else { -1 });
    }
    week
}

/// Facility `f`'s nation (its float) and the base good of its first output (-1 without one).
fn aid_place(w: &WorldState, db: &GameDatabase, f: usize) -> (i32, i32) {
    let facilities = w.get::<FacilityTable>();
    let recipe = facilities.recipe_of(db, f);
    let nation = w.get::<PurseState>().node_float[facilities.node[f] as usize];
    let base = recipe
        .outputs
        .first()
        .map_or(-1, |out| out.good.base_index());
    (nation, base)
}

fn live(policies: &[AidPolicy], kind: u8, nation: i32, base: i32) -> bool {
    policies
        .iter()
        .any(|p| p.kind == kind && p.nation == nation && p.good == base)
}

/// The habit facility `f`'s owner buys its aid by: the player's and any under a live aid mandate
/// are customary, an ownerless one calculating, any other its group's.
pub fn aid_habit(w: &WorldState, db: &GameDatabase, f: usize) -> u8 {
    let facilities = w.get::<FacilityTable>();
    let (nation, base) = aid_place(w, db, f);
    let policies = &w.get::<DevelopmentState>().aid_policies;
    let group = facilities.group[f];
    if facilities.owner[f] == OWNER_PLAYER || live(policies, AID_MANDATE, nation, base) {
        HABIT_CUSTOMARY
    } else if group < 0 {
        HABIT_CALCULATING
    } else {
        w.get::<GroupTable>().aid_habit[group as usize]
    }
}

/// Draws the habits of groups added since last week and starts this week's count of aided runs.
fn open_aid_week(w: &mut WorldState, db: &GameDatabase, seed: u64) {
    w.get_mut::<GroupTable>().draw_habits(seed, &db.config);
    let nodes = w.get::<NobleState>().cash.len();
    draw_new(w, seed, nodes, &db.config.dispositions);
    let floats = w.get::<DevelopmentState>().subsidy_left.len();
    let development = w.get_mut::<DevelopmentState>();
    let size = floats * db.base_good_count();
    for counts in [
        &mut development.aid_runs,
        &mut development.aid_aided,
        &mut development.aid_lined,
    ] {
        counts.clear();
        counts.resize(size, 0);
    }
}

/// C# `IncomeTaxState.EnsureRows`: companies founded since the last call start their books.
fn ensure_rows(world: &mut WorldState) {
    // Copy only the rows added since the last call.
    let books = world.get::<IncomeTaxState>();
    let (facility_from, merchant_from) = (books.facility_start.len(), books.merchant_start.len());
    let cash = &world.get::<FacilityTable>().cash;
    let facility_tail = cash[facility_from.min(cash.len())..].to_vec();
    let merchants = merchant_from..world.get::<AgentTable>().count();
    let merchant_tail: Vec<_> = merchants.map(|row| own_coins(world, row)).collect();
    let books = world.get_mut::<IncomeTaxState>();
    books.facility_start.extend_from_slice(&facility_tail);
    books
        .facility_dividends
        .resize(books.facility_dividends.len() + facility_tail.len(), 0);
    books.merchant_start.extend_from_slice(&merchant_tail);
}

/// What each nation with a product or aid subsidy may pay this week (DEC-074, DEC-150): one cap
/// per nation, shared by both; also sets `subsidy_left`. The lords' parts of the week's tolls are
/// no excess of the state.
fn open_subsidies(ctx: &mut SimContext) {
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let mut budget = vec![0i64; ctx.world.get::<BankState>().reserve.len()];
    let development = ctx.world.get::<DevelopmentState>();
    for p in &development.subsidies {
        budget[p.nation as usize] = 1;
    }
    for p in development
        .aid_policies
        .iter()
        .filter(|p| p.kind == AID_SUBSIDY)
    {
        budget[p.nation as usize] = 1;
    }
    let held = unpaid_parts(&ctx.world, &ctx.services);
    for (n, b) in budget.iter_mut().enumerate() {
        if *b != 0 {
            let excess = state_excess(&ctx.world, nodes, banks, &db.config, n as i32) - held[n];
            *b = db.config.subsidy_share.mul_int(excess.max(0)) / i64::from(WEEKS_PER_YEAR);
        }
    }
    let left = &mut ctx.world.get_mut::<DevelopmentState>().subsidy_left;
    left[..budget.len()].copy_from_slice(&budget);
}

fn job_params(ctx: &SimContext) -> JobParams {
    let c = &ctx.services.database.config;
    JobParams {
        seed: ctx.seed(),
        turn: ctx.turn(),
        stream: det_hash::of(SYSTEM_ID),
        grade_stream: det_hash::of("agents.production.grade"),
        variance_permille: c.production_variance_permille,
        good_count: ctx.world.get::<MarketStore>().good_base_price.len(),
        grade_up_chance_raw: c.specialty_grade_up_chance.raw(),
        expansion_bonus_raw: c.facility_expansion_bonus.raw(),
        unaided_output_raw: c.facility_unaided_output.raw(),
        aided_grade_up_raw: c.facility_aided_grade_up.raw(),
        output_wage_raw: c.facility_output_wage.raw(),
        store_cap_weeks: i64::from(c.request_store_cap_weeks),
    }
}

/// The week's per-facility results the later steps need.
#[derive(Debug, PartialEq)]
struct Week {
    input_cost: Vec<i64>,
    output_wage: Vec<i64>,
    output_worth: Vec<i64>,
    output_capacity: Vec<i64>,
    handed: Vec<i64>,
    idle: IdleWeek,
    lack: job::LackBook,
    seasonal: Vec<FullWeek>,
}

impl Week {
    fn new(count: usize) -> Self {
        Self {
            input_cost: vec![0; count],
            output_wage: vec![0; count],
            output_worth: vec![0; count],
            output_capacity: vec![0; count],
            handed: vec![0; count],
            idle: IdleWeek::new(count),
            lack: job::LackBook::default(),
            seasonal: Vec::new(),
        }
    }
}

/// Every facility's lines, rebuilt each turn.
pub fn lines_of(ctx: &SimContext) -> Lines {
    let w = &ctx.world;
    let mark = w.probe().timer();
    let mut lines = build_lines(
        &ctx.services.database,
        ctx.services.get::<NodeTable>(),
        w.get::<MarketStore>(),
        ctx.services.get::<MarketFlows>(),
        ctx.services.get::<NodeSpecialties>(),
        ctx.services.get::<RoadDistances>(),
        w.get::<FacilityTable>(),
        w.get::<DevelopmentState>(),
    );
    w.probe().stop("lines_of/build", mark);
    w.probe().time("lines_of/crop_yields", || {
        super::start::history::crop_yields(ctx, &mut lines)
    });
    lines
}

fn warehouse_capacity(config: &fes_data::SimulationConfig) -> CargoCapacity {
    CargoCapacity {
        max_weight: config.warehouse_max_weight,
        max_size: config.warehouse_max_size,
    }
}

/// The world columns the production job writes, moved out for the job and back afterwards.
struct TakenColumns {
    markets: MarketStore,
    produced: Vec<i64>,
    cash: Vec<i64>,
    cargo: CargoTable,
    group_cash: Vec<i64>,
    liens: Liens,
    merchant_cash: Vec<i64>,
    player_cash: Vec<i64>,
    household_cash: Vec<i64>,
    bank_reserve: Vec<i64>,
    /// The lords' parts of the week's tolls, by nation: in no reserve while the job runs.
    lords_parts: Vec<i64>,
    sovereign: SovereignPurses,
    household_account_node: Vec<i32>,
    journal: crate::stats::Journal,
    left: Vec<i64>,
    aid_runs: Vec<i32>,
    aid_aided: Vec<i32>,
    aid_lined: Vec<i32>,
    store: InputStore,
    crops: StandingCrops,
    production: crate::stats::production_accounts::ProductionPeriod,
    names: NameWeek,
}

impl TakenColumns {
    /// `unpaid`: what of each treasury is not the state's to spend.
    fn take(w: &mut WorldState, services: &Services, unpaid: &[i64]) -> Self {
        let names = NameWeek::read(w, services);
        let nodes = services.get::<NodeTable>();
        let markets = std::mem::replace(w.get_mut::<MarketStore>(), MarketStore::new(0, 0, 0));
        let produced = std::mem::take(&mut w.get_mut::<DemandForecast>().produced);
        let cash = std::mem::take(&mut w.get_mut::<FacilityTable>().cash);
        let cargo = std::mem::take(w.get_mut::<CargoTable>());
        let group_cash = std::mem::take(&mut w.get_mut::<GroupTable>().cash);
        let merchant_cash = std::mem::take(&mut w.get_mut::<AgentTable>().cash);
        let player_cash =
            std::mem::take(&mut w.get_mut::<crate::agents::player::PlayerState>().coins);
        let household_cash = std::mem::take(&mut w.get_mut::<HouseholdCash>().cash);
        let sovereign = SovereignPurses::take(w, nodes);
        let mut bank_reserve = std::mem::take(&mut w.get_mut::<BankState>().reserve);
        let treasuries = bank_reserve.iter_mut().zip(unpaid);
        let held = |(coins, &unpaid): (&mut i64, &i64)| {
            let part = unpaid.min(*coins).max(0);
            *coins -= part;
            part
        };
        let lords_parts = treasuries.map(held).collect();
        let household_account_node = (0..household_cash.len() as i32)
            .map(|node| w.household_account_node(node))
            .collect();
        let journal = std::mem::take(&mut w.journal);
        let development = w.get_mut::<DevelopmentState>();
        let left = std::mem::take(&mut development.subsidy_left);
        let aid_runs = std::mem::take(&mut development.aid_runs);
        let aid_aided = std::mem::take(&mut development.aid_aided);
        let aid_lined = std::mem::take(&mut development.aid_lined);
        let store = std::mem::take(w.get_mut::<InputStore>());
        let production = std::mem::take(&mut w.production_evidence.current);
        let crops = std::mem::take(w.get_mut::<StandingCrops>());
        Self {
            markets,
            produced,
            cash,
            cargo,
            group_cash,
            liens: Liens::take(w),
            merchant_cash,
            player_cash,
            household_cash,
            bank_reserve,
            lords_parts,
            sovereign,
            household_account_node,
            journal,
            left,
            aid_runs,
            aid_aided,
            aid_lined,
            store,
            crops,
            production,
            names,
        }
    }

    fn restore(mut self, w: &mut WorldState) {
        w.production_evidence.current = self.production;
        *w.get_mut::<MarketStore>() = self.markets;
        w.get_mut::<DemandForecast>().produced = self.produced;
        w.get_mut::<FacilityTable>().cash = self.cash;
        *w.get_mut::<CargoTable>() = self.cargo;
        w.get_mut::<GroupTable>().cash = self.group_cash;
        w.get_mut::<AgentTable>().cash = self.merchant_cash;
        w.get_mut::<crate::agents::player::PlayerState>().coins = self.player_cash;
        w.get_mut::<HouseholdCash>().cash = self.household_cash;
        for (coins, part) in self.bank_reserve.iter_mut().zip(self.lords_parts) {
            *coins += part;
        }
        w.get_mut::<BankState>().reserve = self.bank_reserve;
        self.sovereign.restore(w);
        let development = w.get_mut::<DevelopmentState>();
        development.subsidy_left = self.left;
        development.aid_runs = self.aid_runs;
        development.aid_aided = self.aid_aided;
        development.aid_lined = self.aid_lined;
        *w.get_mut::<InputStore>() = self.store;
        *w.get_mut::<StandingCrops>() = self.crops;
        w.journal = self.journal;
        self.liens.restore(w);
        if let Some(books) = w.try_get_mut::<GuildBooks>() {
            books.note_made(self.names.into_made());
        }
    }
}

/// Whether the group pays company tax for the actor this week.
fn company_taxpayer(w: &WorldState, turn: i32) -> impl Fn(Account, i32) -> bool + '_ {
    let any = w
        .try_get::<ContractTable>()
        .is_some_and(|contracts| !contracts.company_tax.periods().is_empty());
    move |actor, group| {
        any && company_period(w, actor, turn)
            .is_some_and(|period| period.taxpayer == Account::Group(group))
    }
}

/// Per facility, what its level costs to keep up; limited to those with a dividend slot.
fn facility_base_wages(w: &WorldState, db: &fes_data::database::GameDatabase) -> Vec<i64> {
    let facilities = w.get::<FacilityTable>();
    (0..facilities
        .count()
        .min(w.get::<IncomeTaxState>().facility_dividends.len()))
        .map(|f| {
            let tier = db.facilities[facilities.def_index[f] as usize].tier as usize;
            db.config.facility_upkeep[tier] * i64::from(facilities.level[f])
        })
        .collect()
}

/// Read the owner anew each week, outside the recipe cache.
pub(crate) fn facility_quality(w: &WorldState, db: &GameDatabase) -> Vec<i64> {
    let facilities = w.get::<FacilityTable>();
    let quality = &w.get::<Research>().quality;
    if db.last_era() == 1 || quality.points.is_empty() {
        return Vec::new();
    }
    (0..facilities.count())
        .map(|f| {
            let def = &db.facilities[facilities.def_index[f] as usize];
            db.trade(def)
                .map_or(0, |trade| quality.permille(facilities.group[f], trade))
        })
        .collect()
}

/// The harvest every facility's place is at: that of its first seasonal output.
pub(crate) fn seasons_now(ctx: &SimContext) -> Vec<Option<SeasonNow>> {
    let calendar = ctx.services.get::<Calendar>();
    let db = &ctx.services.database;
    let facilities = ctx.world.get::<FacilityTable>();
    (0..facilities.count())
        .map(|f| {
            let good = seasonal_output(db, facilities.recipe_of(db, f))?;
            SeasonNow::at(calendar, facilities.node[f], good, ctx.turn())
        })
        .collect()
}

/// The base good whose calendar facilities that run `recipe` follow.
pub(crate) fn seasonal_output(db: &GameDatabase, recipe: &RecipeDef) -> Option<i32> {
    let mut goods = recipe.outputs.iter().map(|out| out.good.base_index());
    goods.find(|&good| db.is_seasonal(good))
}

/// Runs the production job over the world, moving the written columns out and back.
fn run_production(ctx: &mut SimContext, sizes: Batching) -> Week {
    let p = ctx.timed("production/job_params", |ctx| job_params(ctx));
    let lines = ctx.timed("production/lines", lines_cache::shared_lines);
    let metal_allowance = weekly_allowances(&ctx.world, &ctx.services);
    let mut metal = open_metal_week(&mut ctx.world, &ctx.services, &metal_allowance);
    let unpaid = unpaid_parts(&ctx.world, &ctx.services);
    let (season, take) = (seasons_now(ctx), ctx.world.probe().timer());
    let (w, nodes) = (&mut ctx.world, ctx.services.get::<NodeTable>());
    let mut taken = TakenColumns::take(w, &ctx.services, &unpaid);
    let (mut week, facilities) = (Week::new(taken.cash.len()), w.get::<FacilityTable>());
    w.probe().stop("production/take_columns", take);
    let mark = w.probe().timer();
    let mut job = ProductionJob {
        p,
        lines: &lines,
        facility_plan: &plans_with_orders(w, &ctx.services, &lines),
        facility_node: &facilities.node,
        facility_owner: &facilities.owner,
        facility_group: &facilities.group,
        facility_quality: &facility_quality(w, &ctx.services.database),
        facility_base_wage: &facility_base_wages(w, &ctx.services.database),
        facility_level: &facilities.level,
        facility_efficiency: &facilities.efficiency,
        aid: &aid_week(w, &ctx.services.database),
        node_float: &w.get::<PurseState>().node_float,
        household_account_node: &taken.household_account_node,
        subsidy_rate: &w.get::<DevelopmentState>().subsidy_rate,
        node_detail: &ctx.services.get::<LodState>().detail,
        modifier_mul: &ctx.services.get::<MarketFlows>().multipliers,
        markets: &mut taken.markets,
        continent: &nodes.continent,
        merchant_home: &w.get::<AgentTable>().home,
        merchant_group: &w.get::<AgentTable>().group,
        merchant_cash: &mut taken.merchant_cash,
        player_cash: &mut taken.player_cash,
        cell_produced: &mut taken.produced,
        facility_output_wage: &mut week.output_wage,
        facility_output_worth: &mut week.output_worth,
        facility_output_capacity: &mut week.output_capacity,
        facility_handed: &mut week.handed,
        idle: &mut week.idle,
        facility_input_cost: &mut week.input_cost,
        facility_lack: &mut week.lack,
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
        warehouse: warehouse_capacity(&ctx.services.database.config),
        group_node: &w.get::<GroupTable>().node,
        group_cash: &mut taken.group_cash,
        liens: &mut taken.liens,
        harvests: Harvests::new(&season, &mut taken.crops),
        journal: &mut taken.journal,
        metal_allowance: &metal_allowance,
        metal: &mut metal,
        #[cfg(feature = "testing")]
        staged: ctx.services.try_get(),
    };
    week.seasonal = job.open_harvests();
    job.execute_forked(
        ctx.services.fork_join,
        sizes,
        w.probe(),
        may_work(w, &metal_allowance),
        company_taxpayer(w, p.turn),
        record_observations(
            (w, nodes),
            &mut taken.production,
            &taken.household_account_node,
        ),
    );
    w.probe().stop("production/job", mark);
    close_production(w, &ctx.services.database, nodes, (taken, metal), &week);
    week
}

/// A mine with nothing to dig this week stands idle and buys no aid.
fn may_work<'a>(
    w: &'a WorldState,
    metal_allowance: &'a std::collections::BTreeMap<usize, i64>,
) -> impl Fn(usize) -> bool + 'a {
    |f| metal_allowance.get(&f) != Some(&0) && !work_blocked(w, Account::Facility(f as i32))
}

/// Books each facility's observations in the production accounts at its node.
fn record_observations<'a>(
    (w, nodes): (&'a WorldState, &'a NodeTable),
    production: &'a mut crate::stats::production_accounts::ProductionPeriod,
    account_node: &'a [i32],
) -> impl FnMut(usize, crate::stats::production_accounts::Observation) + 'a {
    let rates = &w.get::<CurrencyState>().exchange_rate;
    let facilities = w.get::<FacilityTable>();
    move |f, event| {
        let node = facilities.node[f];
        production.record_facility(
            nodes,
            rates,
            node,
            account_node[node as usize],
            facilities.def_index[f],
            event,
        );
    }
}

/// Folds the week of every facility into the idle log of its region and definition.
fn log_idle(w: &mut WorldState, nodes: &NodeTable, week: &IdleWeek) {
    let mark = w.probe().timer();
    let mut log = std::mem::take(&mut w.stats_series.idle);
    let facilities = w.get::<FacilityTable>();
    for f in 0..week.outcome.len() {
        let node = facilities.node[f];
        let region = nodes.ancestor_at(node, WorldLevel::Region);
        let place = if region >= 0 { region } else { node };
        let row = log.current.rows.entry((place, facilities.def_index[f]));
        row.or_default()
            .record(week.outcome[f], week.capacity[f], week.made[f]);
    }
    w.stats_series.idle = log;
    w.probe().stop("stats/series/idle", mark);
}

/// Gives the world its columns back and books what the mines dug and sold to the crown.
fn close_production(
    w: &mut WorldState,
    db: &GameDatabase,
    nodes: &NodeTable,
    (taken, metal): (TakenColumns, MetalWeek),
    week: &Week,
) {
    let mark = w.probe().timer();
    taken.restore(w);
    let flows = w.get_mut::<crate::economy::metal_flows::MetalFlows>();
    for m in 0..2 {
        flows.dug[m] += metal.mined_fine[m];
        flows.made[m] += metal.made_fine[m];
        flows.worked_in[m] += metal.worked_in[m];
        flows.pieces_out[m] += metal.pieces_out[m];
    }
    close_metal_week(w, db, metal);
    w.probe().stop("production/restore_columns", mark);
    log_idle(w, nodes, &week.idle);
}

/// Per node, raw Fx: the share of wages that leaves a village for its nation's towns.
fn node_wage_away(ctx: &SimContext) -> Vec<i64> {
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let share = ctx.services.database.config.village_wage_away_share.raw();
    (0..nodes.count() as i32)
        .map(|n| {
            if nodes.level_of(n) == WorldLevel::Village && banks.nation_of(nodes, n) >= 0 {
                share
            } else {
                0
            }
        })
        .collect()
}

pub struct ProductionSystem;

impl System for ProductionSystem {
    fn id(&self) -> &'static str {
        SYSTEM_ID
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Production
    }

    fn order(&self) -> i32 {
        sim_order::DEFAULT
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let mark = ctx.world.probe().timer();
        let db = Arc::clone(&ctx.services.database);
        let goods = ctx.world.get::<MarketStore>().good_base_price.len();
        refresh_subsidy_rates(
            ctx.world.get_mut::<DevelopmentState>(),
            goods,
            db.config.subsidy_rate.raw(),
        );
        let mut group_dividend = vec![0i64; ctx.world.get::<GroupTable>().count()];
        ensure_rows(&mut ctx.world);
        let seed = ctx.seed();
        open_aid_week(&mut ctx.world, &db, seed);
        ctx.world.get_mut::<MarketStore>().open_output();
        ctx.world.probe().stop("production/prepare", mark);

        ctx.timed("production/open_subsidies", open_subsidies);
        let mut week = run_production(ctx, Batching::RELEASE);
        let demand = ctx.world.get_mut::<WeekDemand>();
        demand.set_bids(week.lack.needs());
        FacilityDemand::publish(
            &mut ctx.services,
            std::mem::take(&mut week.lack).into_lacks(),
        );
        let mark = ctx.world.probe().timer();
        let before = snapshot_dividends(&ctx.world);
        let away_share = node_wage_away(ctx);
        let fee_savings = fee_savings(ctx);
        let dues = Dues::of_all(&ctx.world, &ctx.services);
        let mut offers = std::mem::take(ctx.services.get_mut::<super::credit::BondOffers>());
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let mut bankrupt = Vec::new();
        let mut refunds = Vec::new();
        Upkeep {
            db: &db,
            nodes,
            node_wage_away: &away_share,
            input_cost: &week.input_cost,
            output_wage: &week.output_wage,
            output_worth: &week.output_worth,
            output_capacity: &week.output_capacity,
            handed: &week.handed,
            seasonal: &week.seasonal,
            dues: &dues,
            fee_savings: &fee_savings,
            group_dividend: &mut group_dividend,
            bankrupt: &mut bankrupt,
            refunds: &mut refunds,
        }
        .run(&mut ctx.world);
        ctx.world.probe().stop("production/upkeep", mark);
        let mark = ctx.world.probe().timer();
        let turn = ctx.turn();
        settle::announce_refunds(&mut ctx.events, turn, refunds);
        let to_holders = pay_holders(
            &mut ctx.world,
            nodes,
            banks,
            &db,
            &before,
            (&mut offers, turn),
        );
        for (group, paid) in to_holders {
            group_dividend[group] -= paid;
        }
        pass_on_dividends(&mut ctx.world, nodes, banks, &db, &group_dividend);
        *ctx.services.get_mut::<super::credit::BondOffers>() = offers;
        ctx.world.probe().stop("production/dividends", mark);

        let mark = ctx.world.probe().timer();
        #[cfg(feature = "testing")]
        bankruptcy::Listed::record(&mut ctx.services, &bankrupt, turn);
        for f in bankrupt {
            bankruptcy::go_bankrupt(ctx, f);
        }
        expire_warehouse_claims(ctx);
        ctx.world
            .probe()
            .stop("production/bankruptcy_and_claims", mark);
        Ok(())
    }
}

#[cfg(test)]
#[path = "aid_tests.rs"]
mod aid_tests;
