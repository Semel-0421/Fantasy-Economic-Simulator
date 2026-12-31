//! `economy.pricing` (C# `PricingSystem`, `Economy/MarketSystems.cs`, `Economy/PriceKernel.cs`,
//! `Economy/Households.cs`): households settle and consume every turn, and every market whose
//! level is due reprices, consuming the supply and demand accumulated since its previous update.
//! The C# Burst jobs run here as plain loops over markets in index order.
pub mod consumption;
pub mod demand;
mod exchange_setup;
mod foreign;
pub mod fresh;
pub mod luxury;
pub mod reprice;
mod titles;
mod wish_survey;

use self::consumption::{Books, Scratch};
use self::demand::{CurveMemo, DemandParams};
pub(crate) use self::foreign::{ExchangeRoom, ForeignFill, MarketReservations};
use self::luxury::{luxury_weights, LuxuryWeights};
use self::reprice::{PriceParams, Reprice};
use super::{CurrencyState, HouseholdCash, HouseholdState, MarketFlows, MarketStore};
use crate::agents::buildings::temple::{self, chest_of};
use crate::agents::purses_systems::settle_spending;
use crate::agents::splendour::{place_pace, shows};
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::seasons::offer::KeptShelf;
use crate::seasons::sold_out::WeekDemand;
use crate::stats::inventory::owner_group;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey, LossClass, Spoilage};
use crate::stats::production_accounts::{Observation, ProductionClass, ProductionPeriod};
use crate::stats::Account;
use crate::world::{NodeTable, RoadDistances};
use crate::Simulation;
use fes_core::{Fx, GoodId, NodeId, QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::GoodDef;
use fes_data::SimulationConfig;

/// C# `SimulationConfig.LuxuryShare`: how far a good is bought like a luxury.
pub fn luxury_share(config: &SimulationConfig, good: &GoodDef) -> Fx {
    if good.traits.is_luxury {
        return Fx::ONE;
    }
    let shares = if good.traits.is_semi {
        &config.semi_grade_luxury_share
    } else {
        &config.grade_luxury_share
    };
    shares[good.grade() as usize]
}

pub struct PricingSystem {
    /// The household necessity curve by price ratio, kept across turns.
    curve: CurveMemo,
    /// The same, one per worker of the wish survey.
    survey_curves: Vec<CurveMemo>,
    /// `Reprice::step_markets`; tests change it to reach the parallel and serial steps.
    step_markets: usize,
    /// The last pass's per-cell tables, refilled by the next (only their memory carries over).
    tables: foreign::CellTables,
    wish_tables: WishTables,
}

/// `Scratch::wishes`, `reach_span` and `reach_cells` of the last pass, for their memory.
type WishTables = (
    Vec<Option<demand::WeeklyWish>>,
    Vec<Option<(u32, u32)>>,
    Vec<(u32, u32)>,
);

impl Default for PricingSystem {
    fn default() -> Self {
        Self {
            curve: CurveMemo::default(),
            survey_curves: Vec::new(),
            step_markets: reprice::STEP_MARKETS,
            tables: foreign::CellTables::default(),
            wish_tables: WishTables::default(),
        }
    }
}

impl System for PricingSystem {
    fn id(&self) -> &'static str {
        "economy.pricing"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Markets
    }

    fn order(&self) -> i32 {
        sim_order::LATE
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let observe = crate::agents::intermediation::agency::observe_week;
        ctx.timed("pricing/observe_week", observe);
        let mut markets = std::mem::replace(
            ctx.world.get_mut::<MarketStore>(),
            MarketStore::new(0, 0, 0),
        );
        let mut cash = std::mem::replace(
            ctx.world.get_mut::<HouseholdCash>(),
            HouseholdCash::new(0, 0),
        );
        let households = ctx.world.get_mut::<HouseholdState>();
        let mut wanted = std::mem::take(&mut households.necessity_wanted);
        let mut met = std::mem::take(&mut households.necessity_met);

        cash.before_harvest.clone_from(&cash.home_grown);
        let mut production = std::mem::take(&mut ctx.world.production_evidence.current);
        let mark = ctx.world.probe().timer();
        grow_at_home(
            &ctx.services.database,
            ctx.services.get::<NodeTable>(),
            &markets,
            &mut cash,
            ctx.world.get::<HouseholdState>(),
            &ctx.world.get::<CurrencyState>().exchange_rate,
            &mut production,
        );
        ctx.world.probe().stop("pricing/grow_at_home", mark);
        ctx.world.production_evidence.current = production;
        let mut unmet = std::mem::take(&mut ctx.world.get_mut::<WeekDemand>().unmet);
        unmet.fill(0);
        let households = [&mut wanted[..], &mut met, &mut unmet];
        let mut reservations = run(ctx, &mut markets, &mut cash, households, self);
        ctx.world.get_mut::<WeekDemand>().unmet = unmet;

        let mark = ctx.world.probe().timer();
        crate::seasons::spoilage::spoil_shelves(ctx, &mut markets, &mut cash.spoilage);
        close_spoilage(ctx, &markets, &mut cash);
        ctx.world.probe().stop("pricing/close_spoilage", mark);
        let households = ctx.world.get_mut::<HouseholdState>();
        households.necessity_wanted = wanted;
        households.necessity_met = met;
        *ctx.world.get_mut::<MarketStore>() = markets;
        *ctx.world.get_mut::<HouseholdCash>() = cash;
        // Titled inventory and its reserved consideration become final in the same system.
        let mark = ctx.world.probe().timer();
        temple::around_the_market(ctx, |ctx| settle_spending(ctx, Some(&mut reservations)));
        reservations.finish(&mut ctx.world);
        ctx.world.probe().stop("pricing/settle_spending", mark);
        Ok(())
    }
}

fn close_spoilage(ctx: &mut SimContext, markets: &MarketStore, cash: &mut HouseholdCash) {
    let nodes = ctx.services.get::<NodeTable>();
    for loss in cash.spoilage.drain(..) {
        let node = loss.market as i32;
        let good = markets.cell_good[loss.cell];
        let currency = nodes.continent[loss.market];
        let rate = ctx.world.get::<CurrencyState>().exchange_rate[currency as usize];
        let mut observation = Spoilage {
            market: loss.market,
            cell: loss.cell,
            quantity: 0,
            consigned: 0,
            remaining_consigned: loss.remaining_consigned,
        };
        let mut facilities = 0;
        for lot in loss.lots {
            crate::agents::intermediation::agency::note_spoilage(&mut ctx.world, lot);
            let units = i64::from(lot.units);
            match lot.owner {
                Account::Facility(_) => facilities += units,
                Account::Households(_) => observation.consigned += units,
                _ => (),
            }
            observation.quantity += units;
            let group = owner_group(&ctx.world, lot.owner);
            // V48: spoiled company stock releases its tax cost in the week of loss.
            crate::agents::intermediation::tax_books::record_carrying_loss(
                &mut ctx.world,
                CarryingLossKey {
                    node,
                    good,
                    owner: lot.owner,
                    group,
                    currency: lot.basis_currency.unwrap_or(currency),
                    cause: CarryingLossCause::MarketSpoilage,
                },
                units,
                lot.basis,
            );
        }
        observation.quantity -= facilities;
        ctx.world
            .loss_evidence
            .record_spoilage(observation, markets, rate);
        ctx.world.loss_evidence.record(
            node,
            good,
            LossClass::ProducerSpoilage,
            facilities,
            markets.price[loss.cell],
            rate,
        );
    }
}

fn run(
    ctx: &mut SimContext,
    markets: &mut MarketStore,
    cash: &mut HouseholdCash,
    [wanted, met, unmet]: [&mut [i64]; 3],
    system: &mut PricingSystem,
) -> MarketReservations {
    let PricingSystem {
        curve,
        survey_curves,
        step_markets,
        tables,
        wish_tables,
    } = system;
    let db = &ctx.services.database;
    let turn = ctx.turn();
    let mark = ctx.world.probe().timer();
    let mut scratch = scratch(&ctx.services, &ctx.world, turn, cash);
    (scratch.wishes, scratch.reach_span, scratch.reach_cells) = std::mem::take(wish_tables);
    curve.prepare(&scratch.demand);
    scratch.groups = std::mem::take(ctx.world.get_mut::<fresh::FreshGroups>());
    scratch.settle_groups(db, (markets, cash), curve);
    scratch.kept = KeptShelf::of(ctx, markets, turn);
    ctx.world.probe().stop("pricing/scratch", mark);

    let mut inline_mask = 0i32;
    for (l, level) in WorldLevel::ALL.iter().enumerate() {
        if ctx.schedule.cadence(*level).period == 1 {
            inline_mask |= 1 << l;
        }
    }
    let slow_mask = ((1 << WorldLevel::COUNT) - 1) & !inline_mask;
    let mut due_mask = 0i32;
    let mut level_elapsed = vec![0i32; WorldLevel::COUNT];
    for (l, level) in WorldLevel::ALL.iter().enumerate() {
        if ctx.is_due(*level) {
            due_mask |= 1 << l;
            level_elapsed[l] = ctx.schedule.elapsed_turns(*level, turn);
        }
    }
    // Every market of a slow level consumes now, and every due market of an inline level
    // consumes when it is served.
    let mark = ctx.world.probe().timer();
    scratch.survey_wishes(
        ctx.services.fork_join,
        ctx.world.probe(),
        markets,
        survey_curves,
        slow_mask | (inline_mask & due_mask),
    );
    ctx.world.probe().stop("pricing/wish_survey", mark);
    let mark = ctx.world.probe().timer();
    let kept = std::mem::take(tables);
    let fx = foreign::MarketExchange::new(&mut ctx.world, &ctx.services, markets, turn, kept);
    fx.world.probe().stop("pricing/exchange_setup", mark);
    let mut books = Books {
        fx,
        markets,
        cash,
        necessity_wanted: wanted,
        necessity_met: met,
        unmet,
        curve,
    };
    if slow_mask != 0 {
        let mark = books.fx.world.probe().timer();
        scratch.consume(slow_mask, &mut books);
        books.fx.world.probe().stop("pricing/consume_slow", mark);
    }

    let reprice = Reprice {
        params: PriceParams::from_config(&db.config),
        due_level_mask: due_mask,
        inline_level_mask: inline_mask,
        level_elapsed,
        fork: ctx.services.fork_join,
        step_markets: *step_markets,
    };
    reprice.run(&scratch, &mut books);
    let groups = std::mem::take(&mut scratch.groups);
    *wish_tables = (scratch.wishes, scratch.reach_span, scratch.reach_cells);
    let reservations;
    (reservations, *tables) = books.fx.finish();
    *ctx.world.get_mut::<fresh::FreshGroups>() = groups;
    reservations
}

/// Settles every node's households and derives the per-node weights and budgets of this turn.
pub(crate) fn scratch<'a>(
    services: &'a crate::Services,
    world: &crate::WorldState,
    turn: i32,
    cash: &mut HouseholdCash,
) -> Scratch<'a> {
    let db = &services.database;
    let config = &db.config;
    let nodes = services.get::<NodeTable>();
    let flows = services.get::<MarketFlows>();
    let currency = world.get::<CurrencyState>();
    let households = world.get::<HouseholdState>();
    let count = nodes.count();
    let mut s = Scratch {
        demand: DemandParams::from_config(config),
        category_count: flows.category_count,
        specialty_anchor_mul_raw: config.specialty_price_multiplier.raw(),
        turn,
        need_memory_weeks: config.need_memory_weeks,
        level: &nodes.level,
        anchor_mul: vec![0; count],
        necessity_weight: vec![0; count],
        luxury_weight: vec![LuxuryWeights::default(); count],
        budget: vec![0; count],
        luxury_budget: vec![0; count],
        good_luxury_share: db
            .goods
            .iter()
            .map(|g| luxury_share(config, g).raw())
            .collect(),
        good_shows: db.goods.iter().map(|g| shows(db, g.id.0)).collect(),
        level_weight: config.level_demand_weight.iter().map(|w| w.raw()).collect(),
        modifier_mul: &flows.multipliers,
        reach_start: Vec::with_capacity(count + 1),
        reach_market: Vec::new(),
        reach_span: Vec::new(),
        reach_cells: Vec::new(),
        wishes: Vec::new(),
        groups: fresh::FreshGroups::default(),
        kept: Vec::new(),
        min_offer_weeks: config.seasons_min_offer_weeks,
    };
    let roads = services.get::<RoadDistances>();
    for n in 0..count {
        // The markets above the node that its households can reach by road, nearest first.
        s.reach_start.push(s.reach_market.len() as u32);
        let mut market = nodes.parent[n];
        while market >= 0 {
            if roads.cost(n as i32, market).is_some() {
                s.reach_market.push(market);
            }
            market = nodes.parent[market as usize];
        }
        let level = usize::from(nodes.level[n]);
        s.anchor_mul[n] = currency.price_index[nodes.continent[n] as usize].raw();
        s.necessity_weight[n] = households.necessity_weight(n, level, config).raw();
        cash.settle(n, &config.quintile_income_share);
        let pace = place_pace(world, n);
        s.luxury_weight[n] = luxury_weights(cash, households, n, level, pace, config);
        s.budget[n] = cash.necessity_budget_factor(
            n,
            config.household_budget_weeks,
            config.household_alms_share.raw(),
            chest_of(world, n as i32),
        );
        s.luxury_budget[n] = cash.luxury_budget_factor(n, config.household_budget_weeks);
    }
    s.reach_start.push(s.reach_market.len() as u32);
    s
}

/// In proportion to the people of the villages, into their market's lowest grade of each good made
/// at home (DEC-117, DEC-118).
fn grow_at_home(
    db: &GameDatabase,
    nodes: &NodeTable,
    markets: &MarketStore,
    cash: &mut HouseholdCash,
    households: &HouseholdState,
    rates: &[Fx],
    production: &mut ProductionPeriod,
) {
    let home_goods: Vec<&GoodDef> = db
        .goods
        .iter()
        .filter(|g| g.traits.home_output > 0 && g.grade() == QualityGrade::Low)
        .collect();
    for n in 0..nodes.count() {
        if nodes.level_of(n as i32) != WorldLevel::Village {
            continue;
        }
        let market = if nodes.absorbed() {
            nodes.core[n] as usize
        } else {
            n
        };
        for good in &home_goods {
            let Some(cell) = lowest_cell(markets, market, good.id.base_index()) else {
                continue;
            };
            let before = i64::from(cash.home_grown[cell]);
            let grown =
                before + households.population[n] * i64::from(good.traits.home_output) / 1000;
            cash.home_grown[cell] = MarketStore::clamp_to_non_negative_int(grown);
            let units = i64::from(cash.home_grown[cell]) - before;
            if units > 0 {
                let price = markets.price[cell];
                production.record(
                    nodes,
                    rates,
                    n as i32,
                    -1,
                    Observation::goods(
                        ProductionClass::HomeOutput,
                        markets.cell_good[cell],
                        units,
                        Some(units * i64::from(price.max(0))),
                    ),
                );
            }
        }
    }
}

fn lowest_cell(markets: &MarketStore, market: usize, base_good: i32) -> Option<usize> {
    QualityGrade::ALL
        .iter()
        .find_map(|g| markets.try_find_cell(market, GoodId::from(base_good, *g).0))
}

/// One good's quote in a market view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoodQuote {
    pub good: GoodId,
    pub price: Fx,
    pub stock: i64,
}

/// A plain copy of one market's prices and stock (spec 7.2), in the market's cell order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketView {
    pub quotes: Vec<GoodQuote>,
}

/// Copies the market of `node` out of the simulation.
pub fn market_view(sim: &Simulation, node: NodeId) -> MarketView {
    let markets = sim.world().get::<MarketStore>();
    let market = node.0 as usize;
    let start = markets.market_cell_start[market] as usize;
    let end = start + markets.market_cell_count[market] as usize;
    MarketView {
        quotes: (start..end)
            .map(|c| GoodQuote {
                good: GoodId(markets.cell_good[c]),
                price: Fx::from_int(i64::from(markets.price[c])),
                stock: i64::from(markets.owned_units(c)),
            })
            .collect(),
    }
}

#[cfg(test)]
mod era_tests;
