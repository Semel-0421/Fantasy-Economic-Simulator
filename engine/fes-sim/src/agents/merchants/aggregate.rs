//! The merchants of aggregate nodes (C# `ArbitrageMerchantBehavior.RunAggregate` and
//! `PoolIdleGroups`): idle automated groups pool their capacity and their traits average out, then
//! `MerchantFlowJob` moves goods along the routes. With `lod.mode = 1` every node is detailed and
//! nothing happens here.
use super::flow_job::{FlowJob, OwnedFlow};
use super::job::may_buy_for_own_trade;
use super::statics::Statics;
use super::traits::MerchantTraitTable;
use super::AgentTable;
use crate::agents::credit::Liens;
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::intermediation::relocation::row_is_committed;
use crate::agents::intermediation::{carriage::aggregate_commitments, tax_books};
use crate::agents::local_rule::toll::TollsTaken;
use crate::agents::merchants::exits::dormancy::rests;
use crate::agents::regional_guilds::names::law::NameLaw;
use crate::agents::{
    BankState, ContractTable, DevelopmentState, FacilityTable, GroupTable, LodState, PolicyState,
    PurseState,
};
use crate::context::SimContext;
use crate::economy::markets::LotBook;
use crate::economy::sovereign_sales::SovereignPurses;
use crate::economy::{HouseholdCash, MarketStore};
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::{NodeTable, NodeTolls, RouteTable};
use fes_core::{Fx, SimDetail};
use std::mem::take;

mod carriage;

/// Per node: the pooled capacity of its idle groups and their averaged traits; per route: the
/// weight still to move this week.
#[derive(Default)]
pub struct Pool {
    pub capacity: Vec<i64>,
    pub(super) carriers: Vec<Vec<(usize, i64)>>,
    pub spend: Vec<i64>,
    pub min_margin: Vec<i64>,
    pub vehicles: Vec<i64>,
    pub groups: Vec<i64>,
    pub vehicle_cost: Vec<i64>,
    pub vehicle_unit: Vec<i64>,
    pub vehicle_danger: Vec<i64>,
    pub route_budget: Vec<i64>,
}

impl Pool {
    /// C# `PoolIdleGroups`.
    pub fn pool_idle_groups(
        &mut self,
        ctx: &SimContext,
        traits: &MerchantTraitTable,
        statics: &Statics,
    ) {
        let nodes = ctx.services.get::<NodeTable>().count();
        for v in [
            &mut self.capacity,
            &mut self.spend,
            &mut self.min_margin,
            &mut self.vehicles,
            &mut self.groups,
        ] {
            v.clear();
            v.resize(nodes, 0);
        }
        for v in [
            &mut self.vehicle_cost,
            &mut self.vehicle_unit,
            &mut self.vehicle_danger,
        ] {
            v.clear();
            v.resize(nodes, Fx::ONE_RAW);
        }
        self.carriers.clear();
        self.carriers.resize_with(nodes, Vec::new);
        let agents = ctx.world.get::<AgentTable>();
        let contracts = ctx.world.get::<ContractTable>();
        let commitments =
            aggregate_commitments(contracts, &ctx.world.get::<MarketStore>().good_weight);
        let detail = &ctx.services.get::<LodState>().detail;
        let detailed = |n: i32| detail[n as usize] == SimDetail::Detailed as u8;
        let max_weight = &ctx.services.database.config.merchant_max_weight;
        let reserved = reserved_rows(ctx);
        for a in 0..agents.count() {
            let n = agents.node[a];
            if detailed(n)
                || detailed(agents.home[a])
                || agents.destination[a] >= 0
                || agents.mode[a] != MODE_AUTOMATED
                || rests(&ctx.world, a as i32)
                || reserved.contains(&(a as i32))
                || row_is_committed(&ctx.world, a as i32)
            {
                continue;
            }
            let n = n as usize;
            let t = usize::from(agents.trait_id[a]);
            let v = usize::from(agents.vehicle[a]);
            let base = Fx::mul_int_raw(
                max_weight[usize::from(agents.scale[a])],
                traits.capacity_raw[t],
            );
            let reserved = commitments.get(&(a as i32)).copied().unwrap_or(0);
            let capacity =
                Fx::mul_int_raw(base, statics.vehicle_capacity[v]).saturating_sub(reserved);
            if reserved > 0 && capacity <= 0 {
                continue;
            }
            self.vehicles[n] += statics.vehicle_capacity[v];
            if self.groups[n] == 0 {
                self.vehicle_cost[n] = 0;
                self.vehicle_unit[n] = 0;
                self.vehicle_danger[n] = 0;
            }
            self.vehicle_cost[n] += statics.vehicle_cost[v];
            self.vehicle_unit[n] += statics.vehicle_unit[v];
            self.vehicle_danger[n] += statics.vehicle_danger[v];
            self.groups[n] += 1;
            self.capacity[n] += capacity;
            self.carriers[n].push((a, capacity));
            self.spend[n] += capacity * traits.spend_raw[t];
            self.min_margin[n] += capacity * traits.min_margin_raw[t];
        }
        for n in 0..nodes {
            if self.capacity[n] <= 0 {
                continue;
            }
            // Better vehicles dare move a larger share of the stock (DEC-084).
            let spend = Fx::from_raw(self.spend[n] / self.capacity[n]);
            self.spend[n] = (spend * Fx::from_raw(self.vehicles[n] / self.groups[n])).raw();
            self.vehicle_cost[n] /= self.groups[n];
            self.vehicle_unit[n] /= self.groups[n];
            self.vehicle_danger[n] /= self.groups[n];
            self.min_margin[n] /= self.capacity[n];
        }
    }
}

/// The per-route costs and the coin rates the flow reads.
pub struct FlowInputs<'a> {
    pub statics: &'a Statics,
    pub coin_rate: &'a [i64],
    pub route_cost: &'a [i64],
    pub route_expected_loss: &'a [i64],
}

fn reserved_rows(ctx: &SimContext) -> std::collections::BTreeSet<i32> {
    let mut reserved = super::state::reserved_rows(&ctx.world, ctx.turn());
    let company = crate::agents::contract_system::company_job_bookings(ctx);
    reserved.extend(company.aggregate);
    reserved.extend(company.detailed.into_keys().map(|row| row as i32));
    reserved
}

/// Probe: the aggregate nodes with pooled capacity, which the flow job enters.
pub(super) fn probe_flow_nodes(ctx: &SimContext, pool: &Pool) {
    ctx.world
        .probe()
        .count_with(Counter::AggregateFlowNodes, || {
            let detail = &ctx.services.get::<LodState>().detail;
            let aggregate = |n: usize| detail[n] != SimDetail::Detailed as u8;
            (0..detail.len())
                .filter(|&n| aggregate(n) && pool.capacity[n] > 0)
                .count() as u64
        });
}

/// C# `RunAggregate` after `PoolIdleGroups`: the flow job, with the international reserves.
pub fn run_flow(ctx: &mut SimContext, pool: &mut Pool, inputs: &FlowInputs) {
    super::flow_requests::fill_requests(ctx, pool, inputs);
    let config = &ctx.services.database.config;
    let mut balances = FlowAccounts::take(&mut ctx.world, ctx.services.get::<NodeTable>());
    let (mut lots, mut sold, mut deposited) = take_owned_flow(&mut ctx.world);
    let markets = ctx.world.get::<MarketStore>();
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let tolls = ctx.services.get::<NodeTolls>();
    pool.route_budget.resize(routes.count(), 0);
    let losses = FlowJob {
        category_count: inputs.statics.category_count as i32,
        flow_share_raw: config.merchant_flow_share.raw(),
        licensed_share_raw: Fx::from_permille(i64::from(config.licensed_merchant_permille)).raw(),
        base_good_count: ctx.world.get::<PolicyState>().base_good_count as i32,
        cross_flow_raw: config.merchant_cross_flow.raw(),
        continent_count: nodes.continent_count(),
        coin_rate: inputs.coin_rate,
        exchange_fee_raw: config.exchange_fee.raw(),
        international: &mut balances.international,
        national: &mut balances.national,
        wage_raw: config.merchant_flow_wage.raw(),
        household_cash: &mut balances.household_cash,
        detail: &ctx.services.get::<LodState>().detail,
        continent: &nodes.continent,
        parent: &nodes.parent,
        capacity: &pool.capacity,
        spend_raw: &pool.spend,
        min_margin_raw: &pool.min_margin,
        vehicle_unit_raw: &pool.vehicle_unit,
        vehicle_danger_raw: &pool.vehicle_danger,
        category_specialty: &inputs.statics.category_specialty,
        tariff: &tolls.tariff,
        surcharge: &tolls.specialty_surcharge,
        out_start: &routes.out_start,
        out_count: &routes.out_count,
        route_index: &routes.route_index,
        routes,
        route_cost_raw: inputs.route_cost,
        route_budget: &mut pool.route_budget,
        route_expected_loss: inputs.route_expected_loss,
        cell_start: &markets.market_cell_start,
        cell_count: &markets.market_cell_count,
        cell_good: &markets.cell_good,
        good_category: &markets.good_category,
        good_weight: &markets.good_weight,
        license_row: &inputs.statics.license_row,
        licensed: &ctx.world.get::<PolicyState>().licensed,
        price: &markets.price,
        node_float: &ctx.world.get::<PurseState>().node_float,
        imports: &mut balances.imports,
        tolls_taken: &mut balances.tolls_taken,
    }
    .execute_with_losses(
        &mut balances.journal,
        ctx.turn(),
        nodes.absorbed().then_some(&nodes.core),
        &|buyer, group| is_group_taxpayer(ctx, buyer, group),
        &|row| row_may_buy(ctx, row),
        OwnedFlow {
            cutoff: lots.arrival_cutoff(),
            lots: &mut lots,
            sold: &mut sold,
            deposited: &mut deposited,
            carriers: &mut pool.carriers,
            merchant_cash: &mut balances.merchant_cash,
            merchant_home: &ctx.world.get::<AgentTable>().home,
            facility_cash: &mut balances.facility_cash,
            group_cash: &mut balances.group_cash,
            liens: &mut balances.liens,
            player_cash: &mut balances.player_cash,
            merchant_group: &ctx.world.get::<AgentTable>().group,
            facility_group: &ctx.world.get::<FacilityTable>().group,
            sovereign: &mut balances.sovereign,
            names: &NameLaw::read(&ctx.world, &ctx.services),
        },
    );
    let w = &mut ctx.world;
    restore_flow(w, (lots, sold, deposited), balances);
    let record = |(key, units, basis)| tax_books::record_carrying_loss(w, key, units, basis);
    losses.into_iter().for_each(record);
}

fn take_owned_flow(w: &mut crate::world::WorldState) -> (LotBook, Vec<i32>, Vec<i32>) {
    let markets = w.get_mut::<MarketStore>();
    (
        take(&mut markets.lots),
        take(&mut markets.sold_owned),
        take(&mut markets.deposited_owned),
    )
}

fn restore_flow(
    w: &mut crate::world::WorldState,
    (lots, sold, deposited): (LotBook, Vec<i32>, Vec<i32>),
    balances: FlowAccounts,
) {
    // The lots first: a bill paid in full releases its pledge there.
    let markets = w.get_mut::<MarketStore>();
    markets.lots = lots;
    markets.sold_owned = sold;
    markets.deposited_owned = deposited;
    balances.restore(w);
}

fn is_group_taxpayer(ctx: &SimContext, buyer: Account, group: i32) -> bool {
    tax_books::company_period(&ctx.world, buyer, ctx.turn())
        .is_some_and(|period| period.taxpayer == Account::Group(group))
}

fn row_may_buy(ctx: &SimContext, row: usize) -> bool {
    may_buy_for_own_trade(
        ctx.world.get::<AgentTable>().group[row],
        &ctx.world.get::<GroupTable>().kind,
    )
}

struct FlowAccounts {
    imports: Vec<i64>,
    tolls_taken: TollsTaken,
    journal: crate::stats::Journal,
    national: Vec<i64>,
    international: Vec<i64>,
    household_cash: Vec<i64>,
    merchant_cash: Vec<i64>,
    facility_cash: Vec<i64>,
    group_cash: Vec<i64>,
    liens: Liens,
    player_cash: Vec<i64>,
    sovereign: SovereignPurses,
}

impl FlowAccounts {
    fn take(w: &mut crate::world::WorldState, nodes: &NodeTable) -> Self {
        // The seats are read before the reserves leave the world.
        let sovereign = SovereignPurses::take(w, nodes);
        Self {
            imports: take(&mut w.get_mut::<DevelopmentState>().imports),
            tolls_taken: TollsTaken::default(),
            journal: Default::default(),
            national: take(&mut w.get_mut::<BankState>().reserve),
            international: take(&mut w.get_mut::<BankState>().international_reserve),
            household_cash: take(&mut w.get_mut::<HouseholdCash>().cash),
            merchant_cash: take(&mut w.get_mut::<AgentTable>().cash),
            facility_cash: take(&mut w.get_mut::<FacilityTable>().cash),
            group_cash: take(&mut w.get_mut::<GroupTable>().cash),
            liens: Liens::take(w),
            player_cash: take(&mut w.get_mut::<crate::agents::player::PlayerState>().coins),
            sovereign,
        }
    }

    fn restore(self, w: &mut crate::world::WorldState) {
        w.get_mut::<DevelopmentState>().imports = self.imports;
        w.get_mut::<crate::agents::player::PlayerState>().coins = self.player_cash;
        // V48: the flow job's freight wage, tolls and import fees are in its lots' cost basis.
        tax_books::append_capitalized(w, self.journal);
        self.tolls_taken.settle(w);
        w.get_mut::<BankState>().reserve = self.national;
        w.get_mut::<BankState>().international_reserve = self.international;
        w.get_mut::<HouseholdCash>().cash = self.household_cash;
        w.get_mut::<AgentTable>().cash = self.merchant_cash;
        w.get_mut::<FacilityTable>().cash = self.facility_cash;
        w.get_mut::<GroupTable>().cash = self.group_cash;
        self.sovereign.restore(w);
        self.liens.restore(w);
    }
}
