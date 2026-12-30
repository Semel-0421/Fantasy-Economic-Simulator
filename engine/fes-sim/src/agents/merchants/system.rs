//! `agents.merchants` (C# `MerchantSystem` with `ArbitrageMerchantBehavior`): the detailed job,
//! the step after it (coins, price cover, tolls, bankruptcies, trip statistics), then
//! the aggregate flow.
use super::aggregate::{run_flow, FlowInputs, Pool};
use super::bankrupt::{go_bankrupt_all, MERCHANT_HOLDER_BASE};
use super::coins_at_bank::{take_back, Teller};
use super::exits::{
    dormancy::{is_dormant, revive_dormant},
    estate::pay_estates,
    list_bankrupts,
    own_debts::collect_own_debts,
    step_down_vehicles,
    waits::end_held_arrivals,
    BankruptcyCause,
};
use super::job::{
    DetailedJob, GuildOf, JobGroups, JobPlaces, JobRules, JobState, OrderTax, Scratch,
};
use super::needs::refresh_needs;
use super::statics::Statics;
use super::traits::MerchantTraitTable;
use super::AgentTable;
use crate::agents::cargo::CargoLot;
use crate::agents::discontent::Discontent;
use crate::agents::intermediation::carriage::utilisation;
use crate::agents::intermediation::custody;
use crate::agents::intermediation::relocation::row_is_committed;
use crate::agents::intermediation::tax_books::company_period;
use crate::agents::local_rule::toll::refresh_tolls;
use crate::agents::private_banks::resolution::resting;
use crate::agents::regional_guilds::names::law::NameLaw;
use crate::agents::regional_guilds::{guild_region, GuildIndex};
use crate::agents::requests::Request;
use crate::agents::splendour::count_homes;
use crate::agents::travel_costs::TravelCosts;
use crate::agents::trip_insurance::GuildOffers;
use crate::agents::{
    DevelopmentState, GroupTable, LodState, MerchantTripStats, PolicyState, PrivateBanks,
    PurseState,
};
use crate::context::SimContext;
use crate::economy::pricing::demand::CurveMemo;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::{CurrencyState, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::{NodeTable, NodeTolls, RoadDistances, RoadState, RouteHazards, RouteTable};
use fes_core::det::det_hash;
use fes_core::Fx;
use std::collections::BTreeMap;

/// `agents.merchants`. Its fields are scratch and caches; none carries state across turns that
/// the saved sections do not determine.
#[derive(Default)]
pub struct MerchantSystem {
    /// C# `IdleMerchantBehavior` instead of `ArbitrageMerchantBehavior`.
    idle: bool,
    // A route with no capacity retains irrelevant scratch from the last active turn. The origins
    // are those of the table this turn's budgets were made on.
    #[cfg(feature = "testing")]
    live_route_origins: Vec<i32>,
    statics: Option<Statics>,
    scratch: Scratch,
    pool: Pool,
    caches: Caches,
    /// The household necessity curve by price ratio, kept across turns (`refresh_needs`, the
    /// wholesale bid pass).
    curve: CurveMemo,
    /// The curve memos of the wholesale bid pass's other workers.
    bid_curves: Vec<CurveMemo>,
}

/// Per-turn derived inputs, and the insurer cache C# keys on the group count.
#[derive(Default)]
struct Caches {
    route_cost: Vec<i64>,
    route_danger: Vec<i64>,
    route_expected_loss: Vec<i64>,
    coin_rate: Vec<i64>,
    continent_index: Vec<i64>,
    node_insurer: Vec<i32>,
    guild_offers: GuildOffers,
    dealer: Vec<i32>,
    insurers_for_groups: Option<usize>,
}

impl System for MerchantSystem {
    fn id(&self) -> &'static str {
        "agents.merchants"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Agents
    }

    fn order(&self) -> i32 {
        sim_order::DEFAULT
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if self.idle {
            // C# keeps tolls current in `PolicySystem`, whatever the merchant behavior.
            refresh_tolls(ctx);
            return Ok(());
        }
        let turn = ctx.turn();
        ctx.world.merchant_freight.observe_week(turn);
        let traits = self.run_detailed(ctx);
        let statics = self.statics.as_ref().expect("statics");
        let mark = ctx.world.probe().timer();
        self.pool.pool_idle_groups(ctx, &traits, statics);
        ctx.world.probe().stop("merchants/pool_idle_groups", mark);
        let pooled = || self.pool.carriers.iter().map(Vec::len).sum::<usize>() as u64;
        ctx.world
            .probe()
            .count_with(Counter::AggregatePooledRows, pooled);
        let inputs = FlowInputs {
            statics,
            coin_rate: &self.caches.coin_rate,
            route_cost: &self.caches.route_cost,
            route_expected_loss: &self.caches.route_expected_loss,
        };
        let mark = ctx.world.probe().timer();
        run_flow(ctx, &mut self.pool, &inputs);
        ctx.world.probe().stop("merchants/run_flow", mark);
        super::aggregate::probe_flow_nodes(ctx, &self.pool);
        #[cfg(feature = "testing")]
        self.live_route_origins
            .clone_from(&ctx.services.get::<RouteTable>().from);
        ctx.timed("merchants/record_utilisation", utilisation::record_week);
        Ok(())
    }

    /// C# `PolicySystem.OnLoaded` -> `ApplyTolls`; Rust derives the tolls here until policy is ported.
    fn on_loaded(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        refresh_tolls(ctx);
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        let mut result = self.live_buffers();
        result.extend(self.live_routes());
        result.extend(self.live_rows());
        result.extend(self.live_markets());
        result
    }
}
impl MerchantSystem {
    #[cfg(feature = "testing")]
    fn live_buffers(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};
        let field = |name, values| LiveValue::new(name, Written::EveryTurn, values);
        vec![
            field("MerchantSystem.pool.capacity", self.pool.capacity.clone()),
            field("MerchantSystem.pool.spend", self.pool.spend.clone()),
            field(
                "MerchantSystem.pool.min_margin",
                self.pool.min_margin.clone(),
            ),
            field("MerchantSystem.pool.vehicles", self.pool.vehicles.clone()),
            field("MerchantSystem.pool.groups", self.pool.groups.clone()),
            field(
                "MerchantSystem.pool.vehicle_cost",
                self.pool.vehicle_cost.clone(),
            ),
            field(
                "MerchantSystem.pool.vehicle_unit",
                self.pool.vehicle_unit.clone(),
            ),
            field(
                "MerchantSystem.pool.vehicle_danger",
                self.pool.vehicle_danger.clone(),
            ),
            field(
                "MerchantSystem.caches.route_cost",
                self.caches.route_cost.clone(),
            ),
            field(
                "MerchantSystem.caches.route_danger",
                self.caches.route_danger.clone(),
            ),
            field(
                "MerchantSystem.caches.route_expected_loss",
                self.caches.route_expected_loss.clone(),
            ),
            field(
                "MerchantSystem.caches.coin_rate",
                self.caches.coin_rate.clone(),
            ),
            field(
                "MerchantSystem.caches.continent_index",
                self.caches.continent_index.clone(),
            ),
        ]
    }
    #[cfg(feature = "testing")]
    fn live_routes(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};
        let field = |name, values| LiveValue::new(name, Written::EveryTurn, values);
        vec![
            field(
                "MerchantSystem.scratch.bid_best",
                self.scratch.bid_best.clone(),
            ),
            field(
                "MerchantSystem.scratch.bid_bound",
                self.scratch.bid_bound.clone(),
            ),
            field(
                "MerchantSystem.scratch.household_need",
                self.scratch.household_need.clone(),
            ),
            field(
                "MerchantSystem.scratch.hedge_room",
                self.scratch.hedge_room.concat(),
            ),
            field(
                "MerchantSystem.pool.carriers",
                self.pool
                    .carriers
                    .iter()
                    .flat_map(|row| {
                        std::iter::once(row.len() as i64)
                            .chain(row.iter().flat_map(|&(a, c)| [a as i64, c]))
                    })
                    .collect(),
            ),
            field(
                "MerchantSystem.pool.route_budget",
                self.live_route_origins
                    .iter()
                    .zip(&self.pool.route_budget)
                    .map(|(&n, &b)| {
                        if self.pool.capacity[n as usize] > 0 {
                            b
                        } else {
                            0
                        }
                    })
                    .collect(),
            ),
            field(
                "MerchantSystem.caches.node_insurer",
                self.caches.node_insurer.iter().map(|&x| x as i64).collect(),
            ),
            field(
                "MerchantSystem.caches.guild_offers",
                self.caches.guild_offers.live_values(),
            ),
            field(
                "MerchantSystem.caches.dealer",
                self.caches.dealer.iter().map(|&x| x as i64).collect(),
            ),
            field(
                "MerchantSystem.caches.insurers_for_groups",
                self.caches
                    .insurers_for_groups
                    .into_iter()
                    .map(|n| n as i64)
                    .collect(),
            ),
        ]
    }
    #[cfg(feature = "testing")]
    fn live_rows(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};
        let x = &self.scratch;
        let field = |name, values| LiveValue::new(name, Written::EveryTurn, values);
        vec![
            field(
                "MerchantSystem.scratch.first_row",
                self.scratch.first_row.iter().map(|&x| x as i64).collect(),
            ),
            field(
                "MerchantSystem.scratch.next_row",
                self.scratch.next_row.iter().map(|&x| x as i64).collect(),
            ),
            LiveValue::new(
                "MerchantSystem.scratch.rows",
                Written::LastUse(x.collected_at),
                self.scratch.rows.iter().map(|&x| x as i64).collect(),
            ),
            field(
                "MerchantSystem.scratch.board",
                x.board
                    .iter()
                    .flat_map(|b| b.slots.into_iter().chain([b.next]).map(i64::from))
                    .collect(),
            ),
            field(
                "MerchantSystem.scratch.stocked_start",
                self.scratch
                    .stocked_start
                    .iter()
                    .map(|&x| x as i64)
                    .collect(),
            ),
            field(
                "MerchantSystem.scratch.stocked_count",
                x.stocked_start
                    .iter()
                    .zip(&x.stocked_count)
                    .map(|(&start, &count)| if start < 0 { 0 } else { i64::from(count) })
                    .collect(),
            ),
            field(
                "MerchantSystem.scratch.stocked_cells",
                self.scratch
                    .stocked_cells
                    .iter()
                    .map(|&x| x as i64)
                    .collect(),
            ),
            field(
                "MerchantSystem.scratch.bid_linked",
                self.scratch.bid_linked.iter().map(|&x| x as i64).collect(),
            ),
        ]
    }
    #[cfg(feature = "testing")]
    fn live_markets(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};
        let x = &self.scratch;
        let field = |name, values| LiveValue::new(name, Written::EveryTurn, values);
        vec![
            field(
                "MerchantSystem.scratch.bid_top_price",
                vec![x.bid_top_price],
            ),
            field(
                "MerchantSystem.scratch.cell_bits",
                self.scratch.cell_bits.iter().map(|&x| x as i64).collect(),
            ),
            field(
                "MerchantSystem.scratch.cells_before",
                self.scratch
                    .cells_before
                    .iter()
                    .map(|&x| x as i64)
                    .collect(),
            ),
            field(
                "MerchantSystem.scratch.resale_room",
                x.resale_room
                    .iter()
                    .flat_map(|(&cell, &room)| [cell as i64, i64::from(room)])
                    .collect(),
            ),
            field(
                "MerchantSystem.scratch.wholesale_bids",
                x.wholesale_bids
                    .iter()
                    .flat_map(|(&cell, b)| std::iter::once(cell as i64).chain(b.live_bids()))
                    .collect(),
            ),
            field("MerchantSystem.scratch.trip_stats", x.trip_stats.to_vec()),
            field(
                "MerchantSystem.scratch.insolvent",
                self.scratch.insolvent.iter().map(|&x| x as i64).collect(),
            ),
            field(
                "MerchantSystem.scratch.resting_rows",
                self.scratch
                    .resting_rows
                    .iter()
                    .map(|&x| x as i64)
                    .collect(),
            ),
        ]
    }
}

impl MerchantSystem {
    /// C# `IdleMerchantBehavior` (tests, or a world without trade): merchant groups exist but
    /// never trade, travel or go bankrupt. Use with `SimulationBuilder::replace_system`.
    pub fn idle() -> Self {
        Self {
            idle: true,
            ..Self::default()
        }
    }

    /// C# `RunDetailed` (after refreshing the tolls), without the aggregate flow. Returns the
    /// trait table it used.
    pub fn run_detailed(&mut self, ctx: &mut SimContext) -> MerchantTraitTable {
        ctx.timed("merchants/refresh_tolls", refresh_tolls);
        take_back(ctx);
        let build = ctx.services.get::<RoadDistances>().generation();
        let built = |statics: &Statics| statics.routes_build == build;
        if !self.statics.as_ref().is_some_and(built) {
            self.statics = Some(Statics::new(ctx));
        }
        let traits = MerchantTraitTable::new(&ctx.services.database.config);
        self.run_job(ctx, &traits);
        traits
    }

    /// The rows a relocation holds, the dormant rows and the rows of estates whose custody is pending.
    fn prepare_job_rows(&mut self, ctx: &SimContext) {
        self.scratch.resting_rows.clear();
        self.scratch
            .resting_rows
            .extend((0..ctx.world.get::<AgentTable>().count()).filter(|&row| {
                let row = row as i32;
                row_is_committed(&ctx.world, row) || is_dormant(&ctx.world, row)
            }));
        self.scratch.insolvent.clear();
        self.scratch.insolvent.extend(
            ctx.world
                .get::<crate::agents::ContractTable>()
                .custody
                .pending_rows
                .keys()
                .copied(),
        );
    }

    fn run_job(&mut self, ctx: &mut SimContext, traits: &MerchantTraitTable) {
        ctx.timed("merchants/prepare_routes", |ctx| {
            self.caches.prepare_routes(ctx)
        });
        let mark = ctx.world.probe().timer();
        self.caches.prepare_coins(ctx);
        self.prepare_scratch(ctx);
        self.prepare_job_rows(ctx);
        ctx.world.probe().stop("merchants/prepare_scratch", mark);
        let workers = ctx.services.fork_join.workers();
        if self.bid_curves.len() < workers - 1 {
            self.bid_curves.resize_with(workers - 1, CurveMemo::default);
        }
        let mut memos: Vec<&mut CurveMemo> = std::iter::once(&mut self.curve)
            .chain(&mut self.bid_curves)
            .take(workers)
            .collect();
        let need = &mut self.scratch.household_need;
        ctx.timed("merchants/refresh_needs", |ctx| {
            refresh_needs(ctx, need, &mut memos)
        });
        drop(memos);
        ctx.timed("merchants/refresh_insurers", |ctx| {
            self.caches.refresh_insurers(ctx)
        });
        ctx.timed("merchants/wholesale_bids", |ctx| {
            self.prepare_wholesale_bids(ctx)
        });
        let mark = ctx.world.probe().timer();
        let company = crate::agents::contract_system::company_job_bookings(ctx);
        let teller = Teller::open(ctx);
        let mut state = JobState::take_from(&mut ctx.world);
        state.teller = teller;
        state.supply_intake = crate::agents::contract_system::SupplyIntake::read(
            &ctx.world,
            ctx.services.database.config.contract_deposit_share,
        );
        state.booked_rows = super::state::booked_rows(&ctx.world, ctx.turn());
        state.booked_rows.extend(company.detailed);
        state.company_returns = company.returning;
        let rules = job_rules(ctx);
        ctx.world.probe().stop("merchants/take_job_state", mark);
        {
            let mark = ctx.world.probe().timer();
            let statics = self.statics.as_ref().expect("statics");
            let places = places(ctx, statics, &self.caches);
            let in_company_tax = |actor, group| {
                company_period(&ctx.world, actor, ctx.turn())
                    .is_some_and(|period| period.taxpayer == Account::Group(group))
            };
            let guilds = GuildIndex::of(ctx.world.get());
            let data = (ctx.services.get(), &*ctx.services.database);
            let guild_of = |facility: i32| guilds.member_of(&ctx.world, data, facility as usize);
            let order_tax = |q: &Request, coins| q.luxury_tax(&ctx.world, &ctx.services, coins);
            let orders = (&guild_of as _, &order_tax as _);
            let names = NameLaw::read(&ctx.world, &ctx.services);
            let groups = groups_of(ctx, (statics, traits), &in_company_tax, orders, &names);
            DetailedJob {
                r: &rules,
                p: &places,
                g: &groups,
                s: &mut state,
                x: &mut self.scratch,
            }
            .execute();
            ctx.world.probe().stop("merchants/execute", mark);
        }
        let progress = state.carriage_progress.len() as u64;
        ctx.world.probe().set(Counter::CarriageProgress, progress);
        let mark = ctx.world.probe().timer();
        let arrivals = std::mem::take(&mut state.supply_arrivals);
        let teller = std::mem::take(&mut state.teller);
        let home_goods = std::mem::take(&mut state.home_goods);
        state.restore(&mut ctx.world);
        teller.book(ctx);
        show_home_goods(ctx, home_goods);
        ctx.world.probe().stop("merchants/restore_job_state", mark);
        ctx.timed("merchants/accept_supply_arrivals", |ctx| {
            crate::agents::contract_system::accept_supply_arrivals(ctx, arrivals)
        });
        self.settle_own_debts(ctx);
    }

    /// The rows pay their own debts, and those that stay insolvent are bankrupt.
    fn settle_own_debts(&mut self, ctx: &mut SimContext) {
        end_held_arrivals(ctx);
        ctx.timed("merchants/own_debts", |ctx| {
            let mut budget = ExchangeBudget::take(&mut ctx.world);
            collect_own_debts(ctx, &mut budget);
            pay_estates(ctx, &mut budget);
            custody::retry_escrows(ctx, &mut budget);
            budget.put_back(&mut ctx.world);
        });
        let mark = ctx.world.probe().timer();
        revive_dormant(ctx);
        step_down_vehicles(ctx);
        let mut bankrupt: BTreeMap<i32, BankruptcyCause> =
            list_bankrupts(ctx).into_iter().collect();
        for &row in &self.scratch.insolvent {
            bankrupt.entry(row).or_insert(BankruptcyCause::OwnDebt);
        }
        let bankrupt = bankrupt.into_iter();
        go_bankrupt_all(ctx, bankrupt.map(|(row, cause)| (row as usize, cause)));
        self.record_trip_stats(ctx);
        ctx.world.probe().stop("merchants/bankruptcies", mark);
    }
}

fn show_home_goods(ctx: &mut SimContext, goods: Vec<(Account, i32, CargoLot)>) {
    let db = &ctx.services.database;
    for (buyer, good, lot) in goods {
        let bought = (good, i64::from(lot.units));
        count_homes(&mut ctx.world, db, buyer, bought, lot.mark);
    }
}

impl Caches {
    /// Roads change week to week (paving, decay).
    fn prepare_routes(&mut self, ctx: &SimContext) {
        let config = &ctx.services.database.config;
        let costs = TravelCosts {
            config,
            routes: ctx.services.get::<RouteTable>(),
            hazards: ctx.services.get::<RouteHazards>(),
            roads: ctx.world.get::<RoadState>(),
            development: ctx.world.get::<DevelopmentState>(),
            purses: ctx.world.get::<PurseState>(),
        };
        let count = costs.routes.count();
        self.route_cost.resize(count, 0);
        self.route_danger.resize(count, 0);
        self.route_expected_loss.resize(count, 0);
        for r in 0..count {
            let danger = costs.route_danger(r);
            self.route_cost[r] = costs.per_unit_charge(r).raw();
            self.route_danger[r] = danger.raw();
            // Far regions apply the expected loss: half the danger hits cargo (DEC-026).
            self.route_expected_loss[r] = (danger * config.encounter_cargo_loss).raw() / 2;
        }
    }

    /// Coins of each continent in each other's (the international reserves are moved into the
    /// job with the other written columns).
    fn prepare_coins(&mut self, ctx: &SimContext) {
        let currency = ctx.world.get::<CurrencyState>();
        let rates = &currency.exchange_rate;
        let n = rates.len();
        self.coin_rate.clear();
        for from in 0..n {
            for to in 0..n {
                self.coin_rate.push((rates[from] / rates[to]).raw());
            }
        }
        self.continent_index.clear();
        self.continent_index
            .extend(currency.price_index.iter().map(|p| p.raw()));
    }
}

/// The cells where facilities lack inputs this week, each lack worth its cap less what a unit
/// consigned there bears for a week: the operator's charges (where the node has an operator) and
/// the good's spoilage.
fn fill_consign_rooms(ctx: &SimContext, rooms: &mut super::consign::ConsignRooms) {
    use crate::agents::production::demand::FacilityDemand;
    use crate::economy::settlement::market_operator;

    let Some(demand) = ctx.services.try_get::<FacilityDemand>() else {
        return;
    };
    let markets = ctx.world.get::<MarketStore>();
    let starts = &markets.market_cell_start;
    let goods = &ctx.services.database.goods;
    for cell in demand.cells() {
        let node = starts.partition_point(|&start| start as usize <= cell) - 1;
        let operated = market_operator(&ctx.world, markets, node as i32).is_some();
        let good = &goods[markets.cell_good[cell] as usize];
        let spoil = i64::from(good.traits.spoil_permille);
        rooms.add(cell, demand.at(cell), |cap| {
            let charge = if operated {
                markets.consign_charge(cell, cap)
            } else {
                0
            };
            cap - charge - (cap * spoil + 999) / 1_000
        });
    }
}

/// The dealers' schedules of the cells where facilities lack inputs this week: each cell's
/// households' schedule (from `priced`, in cell order) with the facilities' bands after it.
fn facility_bids(
    ctx: &SimContext,
    dealers: &[i32],
    priced: &[(usize, crate::economy::markets::WholesaleBids)],
) -> Vec<(usize, crate::economy::markets::WholesaleBids)> {
    use crate::agents::production::demand::FacilityDemand;
    use crate::economy::markets::WholesaleBids;

    let Some(demand) = ctx.services.try_get::<FacilityDemand>() else {
        return Vec::new();
    };

    let groups = ctx.world.get::<GroupTable>();
    let markets = ctx.world.get::<MarketStore>();
    let starts = &markets.market_cell_start;
    let mut out = Vec::new();
    for cell in demand.cells() {
        let node = starts.partition_point(|&start| start as usize <= cell) - 1;
        let end = starts[node] as usize + markets.market_cell_count[node] as usize;
        let dealer = dealers.get(node).copied().unwrap_or(-1);
        if cell >= end || dealer < 0 || groups.cash[dealer as usize] <= 0 {
            continue;
        }
        if markets.price[cell] <= fes_data::money::MOST_PRICE_WITHOUT_BID {
            continue;
        }
        let household = priced
            .binary_search_by_key(&cell, |&(c, _)| c)
            .ok()
            .map(|at| priced[at].1.clone());
        let target = (node as i32, cell);
        if let Some(bids) =
            WholesaleBids::with_facility_lacks(ctx, target, dealer, household, demand.at(cell))
        {
            out.push((cell, bids));
        }
    }
    out
}

impl MerchantSystem {
    fn prepare_wholesale_bids(&mut self, ctx: &SimContext) {
        use crate::economy::markets::WholesaleBidPass;

        self.scratch.resale_room.clear();
        self.scratch.wholesale_bids.clear();
        self.scratch.consign.clear();
        fill_consign_rooms(ctx, &mut self.scratch.consign);
        if ctx.services.database.config.lod_mode == 2 {
            return;
        }
        let groups = ctx.world.get::<GroupTable>();
        let dealers = &self.caches.dealer;
        let targets: Vec<i32> = (0..dealers.len())
            .filter(|&node| dealers[node] >= 0 && groups.cash[dealers[node] as usize] > 0)
            .map(|node| node as i32)
            .collect();
        if targets.is_empty() {
            return;
        }
        let workers = ctx.services.fork_join.workers_for(targets.len());
        if self.bid_curves.len() < workers - 1 {
            self.bid_curves.resize_with(workers - 1, CurveMemo::default);
        }
        let mark = ctx.world.probe().timer();
        let pass = WholesaleBidPass::build(ctx, &targets);
        let mut evaluators: Vec<_> = std::iter::once(&mut self.curve)
            .chain(&mut self.bid_curves)
            .take(workers)
            .map(|curve| pass.scratch(ctx, curve))
            .collect();
        ctx.world.probe().stop("wholesale_bids/build", mark);
        let bids = pass.target_bids(ctx, &mut evaluators, &targets, dealers);
        drop(evaluators);
        #[cfg(feature = "testing")]
        self.check_wholesale_bids(ctx, &bids);
        let facility = facility_bids(ctx, dealers, &bids);
        self.scratch.wholesale_bids.extend(bids);
        // A cell's schedule with the facilities' bands replaces its households' one.
        self.scratch.wholesale_bids.extend(facility);
    }

    /// The pass must price exactly the cells, in the order, of one `WholesaleBids::at` per cell
    /// on this thread, however many workers priced them.
    #[cfg(feature = "testing")]
    fn check_wholesale_bids(
        &self,
        ctx: &SimContext,
        priced: &[(usize, crate::economy::markets::WholesaleBids)],
    ) {
        use crate::economy::markets::WholesaleBids;

        let groups = ctx.world.get::<GroupTable>();
        let markets = ctx.world.get::<MarketStore>();
        let mut expected = Vec::new();
        for (node, &dealer) in self.caches.dealer.iter().enumerate() {
            if dealer < 0 || groups.cash[dealer as usize] <= 0 {
                continue;
            }
            let start = markets.market_cell_start[node] as usize;
            let end = start + markets.market_cell_count[node] as usize;
            expected.extend((start..end).filter_map(|cell| {
                WholesaleBids::at(ctx, node as i32, cell, dealer).map(|bids| (cell, bids))
            }));
        }
        assert_eq!(priced, expected, "wholesale bid pass");
        let mut walked = std::collections::BTreeSet::new();
        for (cell, _) in &expected {
            assert!(walked.insert(cell), "cell {cell} priced twice");
        }
    }

    fn prepare_scratch(&mut self, ctx: &SimContext) {
        let db = &ctx.services.database;
        let nodes = ctx.services.get::<NodeTable>().count();
        let continents = ctx.services.get::<NodeTable>().continent_count() as usize;
        let goods = db.good_count();
        let markets = ctx.world.get::<MarketStore>().market_count();
        let x = &mut self.scratch;
        x.first_row
            .resize(ctx.world.get::<AgentTable>().count(), -1);
        x.board.resize(nodes, super::NodeMemory::EMPTY);
        x.stocked_start.resize(nodes, -1);
        x.stocked_count.resize(nodes, 0);
        x.bid_best.resize(continents * goods, 0);
        x.bid_linked.resize(continents * continents, false);
        x.bid_bound.resize(continents * continents * goods, 0);
        x.cell_bits.resize(markets * goods.div_ceil(64), 0);
        x.cells_before.resize(markets * goods.div_ceil(64), 0);
        x.cell_words = 0;
        let banks = ctx.world.get::<PrivateBanks>();
        let groups = ctx.world.get::<GroupTable>();
        let share = if db.config.hedge_fee.raw() > 0 {
            db.config.hedge_bank_share
        } else {
            Fx::ZERO
        };
        x.hedge_room.clear();
        x.hedge_room
            .extend((0..banks.postal.len() as i32).map(|nation| {
                let room = |bank: i32| {
                    let open = !resting(&ctx.world, bank);
                    i64::from(open) * share.mul_int(groups.cash[bank as usize].max(0))
                };
                banks.of_nation(nation).map(room)
            }));
    }
}

impl Caches {
    /// What the guilds ask changes each week; which guild a node has, only with the group count
    /// (groups are only added).
    fn refresh_insurers(&mut self, ctx: &SimContext) {
        let rules = &ctx.services.database.config.dispositions;
        self.guild_offers = GuildOffers::now(&ctx.world, rules);
        let groups = ctx.world.get::<GroupTable>();
        if self.insurers_for_groups == Some(groups.count()) {
            return;
        }
        let nodes = ctx.services.get::<NodeTable>();
        let guilds = GuildIndex::of(groups);
        self.node_insurer = (0..nodes.count() as i32)
            .map(|n| guilds.merchants(guild_region(nodes, n)).unwrap_or(-1))
            .collect();
        self.dealer = vec![-1; nodes.count()];
        for (g, &kind) in groups.kind.iter().enumerate() {
            if kind == crate::agents::groups::KIND_WHOLESALER {
                self.dealer[groups.node[g] as usize] = g as i32;
            }
        }
        self.insurers_for_groups = Some(groups.count());
    }
}

fn places<'a>(ctx: &'a SimContext, statics: &'a Statics, caches: &'a Caches) -> JobPlaces<'a> {
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let tolls = ctx.services.get::<NodeTolls>();
    let markets = ctx.world.get::<MarketStore>();
    JobPlaces {
        probe: ctx.world.probe(),
        detail: &ctx.services.get::<LodState>().detail,
        household_core: nodes.absorbed().then_some(&nodes.core),
        continent: &nodes.continent,
        parent: &nodes.parent,
        level: &nodes.level,
        core_strength: &nodes.core_strength,
        category_specialty: &statics.category_specialty,
        tariff: &tolls.tariff,
        surcharge: &tolls.specialty_surcharge,
        license_row: &statics.license_row,
        licensed: &ctx.world.get::<PolicyState>().licensed,
        dealer: &caches.dealer,
        node_float: &ctx.world.get::<PurseState>().node_float,
        swing: &ctx.world.get::<Discontent>().swing,
        banks: ctx.world.get(),
        continent_index: &caches.continent_index,
        node_port: &statics.node_port,
        route_toward: &statics.route_toward,
        node_insurer: &caches.node_insurer,
        guild_offers: &caches.guild_offers,
        coin_rate: &caches.coin_rate,
        out_start: &routes.out_start,
        out_count: &routes.out_count,
        route_index: &routes.route_index,
        route_to: &routes.to,
        route_turns: &routes.travel_turns,
        route_base_fee: &routes.base_fee,
        route_cost_raw: &caches.route_cost,
        route_danger_raw: &caches.route_danger,
        route_expected_loss: &caches.route_expected_loss,
        cell_start: &markets.market_cell_start,
        cell_count: &markets.market_cell_count,
        cell_good: &markets.cell_good,
        good_usual_price: &markets.good_usual_price,
        treasure: ctx.world.get(),
        good_weight: &markets.good_weight,
        good_size: &markets.good_size,
        good_category: &markets.good_category,
        price: &markets.price,
        roads: ctx.services.get::<RoadDistances>(),
        routes,
    }
}

impl MerchantSystem {
    fn record_trip_stats(&mut self, ctx: &mut SimContext) {
        let t = std::mem::take(&mut self.scratch.trip_stats);
        let s = ctx.services.get_mut::<MerchantTripStats>();
        let fields = [
            &mut s.trips,
            &mut s.guarded,
            &mut s.insured,
            &mut s.encounters,
            &mut s.loss_sales,
            &mut s.loss_amount,
            &mut s.carried_on,
            &mut s.forced_sales,
            &mut s.sold,
            &mut s.spent_goods,
            &mut s.spent_fees,
            &mut s.spent_tolls,
            &mut s.spent_guards,
            &mut s.spent_cover,
            &mut s.spent_upkeep,
            &mut s.spent_stolen,
            &mut s.spent_discount,
            &mut s.cover_refunds,
            &mut s.spent_hedge,
            &mut s.hedge_paid,
            &mut s.forced_trips,
        ];
        for (field, value) in fields.into_iter().zip(t) {
            *field += value;
        }
    }
}

fn job_rules(ctx: &SimContext) -> JobRules {
    let c = &ctx.services.database.config;
    let nodes = ctx.services.get::<NodeTable>();
    JobRules {
        seed: ctx.seed(),
        turn: ctx.turn(),
        encounter_stream: det_hash::of("agents.encounters"),
        encounters_off: crate::scenario::rules::encounters_off(&ctx.services),
        license_stream: det_hash::of("agents.licenses.merchants"),
        licensed_permille: c.licensed_merchant_permille,
        international_stream: det_hash::of("agents.licenses.international"),
        international_permille: c.international_merchant_permille,
        intercontinental_stream: det_hash::of("agents.licenses.intercontinental"),
        intercontinental_permille: c.intercontinental_merchant_permille,
        base_good_count: ctx.world.get::<PolicyState>().base_good_count as i32,
        category_count: ctx
            .services
            .get::<crate::economy::MarketFlows>()
            .category_count as i32,
        bankrupt_weeks: c.merchant_bankrupt_weeks,
        reserve_upkeep_weeks: c.merchant_reserve_upkeep_weeks,
        warehouse_capacity: crate::agents::cargo::CargoCapacity {
            max_weight: c.warehouse_max_weight,
            max_size: c.warehouse_max_size,
        },
        merchant_holder_base: MERCHANT_HOLDER_BASE,
        cash_loss_raw: c.encounter_cash_loss.raw(),
        cargo_loss_raw: c.encounter_cargo_loss.raw(),
        danger_value_scale: c.danger_value_scale,
        rumors: c.merchant_rumors_enabled,
        weigh_sales: c.merchant_weigh_sales,
        judge_hops: c.merchant_judge_hops,
        bids: c.merchant_bids,
        bids_while_loaded: c.merchant_bids_while_loaded,
        return_home: c.merchant_return_home,
        cross_level: c.merchant_cross_level,
        continent_count: nodes.continent_count(),
        exchange_fee_raw: c.exchange_fee.raw(),
        judge_coin_units: c.merchant_judge_coin_units,
        guard_base_cost: c.guard_base_cost,
        member_premium_raw: c.merchant_member_premium.raw(),
        count_trip_costs: c.merchant_count_trip_costs,
        must_act: c.merchant_must_act,
        hedge_floor_raw: c.hedge_floor.raw(),
        hedge_fee_raw: c.hedge_fee.raw(),
        hedge_fall_raw: c.hedge_fall.raw(),
        hedge_swing_factor: c.regional.hedge_swing_factor,
        hedge_chance_max_permille: c.regional.hedge_chance_max_permille,
        guard_cost_share_raw: c.guard_cost_share.raw(),
        guard_reduction_raw: c.guard_reduction.raw(),
        insurance_premium_raw: c.insurance_premium.raw(),
        insurance_refund_raw: c.insurance_refund.raw(),
        bond_permille: c.request_bond_permille,
        request_reach: c.request_reach_turns,
    }
}

fn groups_of<'a>(
    ctx: &'a SimContext,
    (statics, traits): (&'a Statics, &'a MerchantTraitTable),
    in_company_tax: &'a dyn Fn(Account, i32) -> bool,
    (guild_of, order_tax): (GuildOf<'a>, OrderTax<'a>),
    names: &'a NameLaw,
) -> JobGroups<'a> {
    let agents = ctx.world.get::<AgentTable>();
    let facilities = ctx.world.get::<crate::agents::FacilityTable>();
    let groups = ctx.world.get::<GroupTable>();
    JobGroups {
        group_nodes: &groups.node,
        group_kinds: &groups.kind,
        facility_nodes: &facilities.node,
        buildings: ctx.world.get(),
        facility_levels: &facilities.level,
        home: &agents.home,
        companies: &agents.group,
        facility_companies: &facilities.group,
        in_company_tax,
        guild_of,
        order_tax,
        names,
        association: &agents.association,
        mode: &agents.mode,
        scale: &agents.scale,
        trait_id: &agents.trait_id,
        vehicle: &agents.vehicle,
        traits,
        levels: &statics.levels,
        vehicle_capacity: &statics.vehicle_capacity,
        vehicle_cost: &statics.vehicle_cost,
        vehicle_unit: &statics.vehicle_unit,
        vehicle_danger: &statics.vehicle_danger,
        vehicle_premium: &statics.vehicle_premium,
    }
}

#[cfg(test)]
mod carriage_tests;
#[cfg(test)]
mod custody_transit_tests;
