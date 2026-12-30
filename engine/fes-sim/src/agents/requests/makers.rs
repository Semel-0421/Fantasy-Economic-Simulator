//! Makers answer the orders of their region (regional guilds design 8.3, RB6 and RB7). A member of
//! the guild that received an entry fills it from the week's output before the shelf, at the reward,
//! where it sells at the market of the wanting place. While units are open, the members plan more.
use super::settle::{hand_over, pay_detached, pay_seller, poster_account, room};
use super::{request_id, Request, RequestBoard};
use crate::agents::credit::{settle_liens, PaidLot};
use crate::agents::demand_forecast::facility_plans;
use crate::agents::facilities::FacilityTable;
use crate::agents::input_store::InputLot;
use crate::agents::production::job::capacity_output;
use crate::agents::production::lines::Lines;
use crate::agents::regional_guilds::names::law::proves_origin;
use crate::agents::regional_guilds::GuildIndex;
use crate::agents::sites;
use crate::agents::splendour::record_shown_goods;
use crate::context::{Services, SimContext};
use crate::economy::markets::{LotFill, MarketStore};
use crate::economy::settlement::{acquisition_basis, note_inventory_sale_cost};
use crate::error::SimError;
use crate::pipeline::{SimPhase, System};
use crate::stats::{Account, GoodsRecord, TransferKind};
use crate::world::{NodeTable, WorldState};
use crate::SimClock;
use fes_core::{Fx, GoodId, QualityGrade};
use std::collections::BTreeMap;

/// `agents.makers`.
pub struct MakerSystem;

impl System for MakerSystem {
    fn id(&self) -> &'static str {
        "agents.makers"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Production
    }

    /// Before the sites, which would buy the week's output at the price of the shelf.
    fn order(&self) -> i32 {
        sites::ORDER - 1
    }

    /// Each open entry in board order, at each its guild's makers from the lowest facility, the
    /// wanted grade before a better one.
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let guilds = GuildIndex::of(ctx.world.get());
        for r in 0..ctx.world.get::<RequestBoard>().len() {
            let q = ctx.world.get::<RequestBoard>().requests()[r];
            if !q.takes_output() {
                continue;
            }
            for (cell, lot) in output_for(&ctx.world, &ctx.services, &guilds, &q) {
                fill(&mut ctx.world, &ctx.services, r, (cell, lot));
            }
        }
        ctx.world.get_mut::<MarketStore>().close_output();
        Ok(())
    }
}

impl Request {
    /// Whether the members of its guild answer it.
    fn takes_output(&self) -> bool {
        !self.closed && self.open > 0 && self.guild >= 0
    }

    /// The good in the wanted grade, then in each better one.
    pub(crate) fn wanted_goods(&self) -> impl Iterator<Item = i32> {
        let best = GoodId(self.good).base_index() * QualityGrade::COUNT as i32
            + QualityGrade::COUNT as i32
            - 1;
        self.good..=best
    }
}

/// The lots of this week that may fill the entry, with their cells.
fn output_for(
    world: &WorldState,
    services: &Services,
    guilds: &GuildIndex,
    q: &Request,
) -> Vec<(usize, LotFill)> {
    let (nodes, markets) = (services.get::<NodeTable>(), world.get::<MarketStore>());
    let data = (nodes, &*services.database);
    let member = |facility: i32| guilds.member_of(world, data, facility as usize) == Some(q.guild);
    let cells = q.wanted_goods().filter_map(|good| {
        let cell = markets.try_find_cell(q.node as usize, good)?;
        Some((cell, markets.output_of_week(cell, member)))
    });
    let mut lots: Vec<_> = cells
        .flat_map(|(cell, lots)| lots.into_iter().map(move |lot| (cell, lot)))
        .collect();
    // Stable: a maker's lots stay by grade, then by age.
    lots.sort_by_key(|(_, lot)| match lot.owner {
        Account::Facility(facility) => facility,
        _ => i32::MAX,
    });
    lots
}

/// Takes what the entry still needs of the lot and its poster has room for.
fn fill(world: &mut WorldState, services: &Services, r: usize, (cell, lot): (usize, LotFill)) {
    let q = world.get::<RequestBoard>().requests()[r];
    let markets = world.get::<MarketStore>();
    let good = markets.cell_good[cell];
    let buyer = poster_account(world, q.poster, q.payer);
    // Who ordered from itself may not take back what it pledged.
    let offered = i64::from(markets.units_for(cell, buyer, &lot));
    let units = offered.min(q.open).min(room(world, &q, good));
    if units <= 0 {
        return;
    }
    let lot = markets.clip_fill(cell, lot, units as i32);
    if lot.owner == buyer {
        keep(world, r, &q, (cell, lot));
    } else {
        sell(world, services, r, &q, (cell, lot));
    }
}

/// A maker's own order: its goods leave the shelf for its store at what they cost, and the coins it
/// had set aside for them come back once.
fn keep(world: &mut WorldState, r: usize, q: &Request, (cell, lot): (usize, LotFill)) {
    let markets = world.get_mut::<MarketStore>();
    let good = markets.cell_good[cell];
    assert!(markets.withdraw_named_lot(cell, lot));
    let units = i64::from(lot.units);
    let coins = world.get_mut::<RequestBoard>().deliver_open(r, units);
    let own = InputLot {
        units,
        basis: lot.basis,
        regional: true,
        mark: lot.mark,
    };
    hand_over(world, q, good, own);
    let escrow = Account::RequestEscrow(request_id(q.poster, q.good));
    pay_detached(world, escrow, lot.owner, coins, TransferKind::Withdraw);
}

fn sell(
    world: &mut WorldState,
    services: &Services,
    r: usize,
    q: &Request,
    (cell, lot): (usize, LotFill),
) {
    let markets = world.get_mut::<MarketStore>();
    let good = markets.cell_good[cell];
    assert!(markets.consume_owned(cell, &[lot]));
    let qty = i64::from(lot.units);
    let coins = world.get_mut::<RequestBoard>().deliver_open(r, qty);
    let value = pay_seller(world, services, q, lot.owner, coins);
    let sale = GoodsRecord {
        seller: lot.owner,
        buyer: poster_account(world, q.poster, q.payer),
        good,
        qty,
        value,
        turn: world.get::<SimClock>().turn,
    };
    let basis = acquisition_basis(world, sale, lot.basis);
    let nodes = services.get::<NodeTable>();
    let bought = InputLot {
        units: qty,
        basis,
        regional: proves_origin(world, nodes, lot.owner, q.node),
        mark: lot.mark,
    };
    hand_over(world, q, good, bought);
    settle_liens(world, lot.owner, PaidLot::whole(cell, &lot, value));
    let continent = nodes.continent[q.node as usize];
    note_inventory_sale_cost(world, sale, continent, lot.basis);
    record_shown_goods(world, &services.database, sale, lot.mark);
}

/// The plan with what an order adds: its open units over the weeks it has left, as a part of what
/// its makers can put out in a week. At most full output, and never less than the plan.
pub fn lifted(plan: Fx, open: i64, weeks_left: i32, weekly: i64) -> Fx {
    if open <= 0 || weekly <= 0 {
        return plan;
    }
    let most = i128::from(weekly) * i128::from(weeks_left.max(1));
    let part = i128::from(open) * i128::from(Fx::ONE_RAW) / most;
    let room = (Fx::ONE_RAW - plan.raw()).max(0);
    Fx::from_raw(plan.raw() + part.min(i128::from(room)) as i64)
}

/// A guild and a good whatever its grade.
type Trade = (i32, i32);

/// The share of its capacity each facility runs at: its own plan, lifted by the orders its guild has
/// open for what it makes. Nothing of it is kept.
pub(crate) fn plans_with_orders(
    world: &WorldState,
    services: &Services,
    lines: &Lines,
) -> Vec<i64> {
    let mut plans = facility_plans(world, &services.database, lines);
    let orders = open_orders(world);
    if orders.is_empty() {
        return plans;
    }
    let makers = makers_of(world, services, lines, &orders);
    let mut weekly = BTreeMap::<Trade, i64>::new();
    for &(_, trade, units) in &makers {
        *weekly.entry(trade).or_default() += units;
    }
    let lifts: Vec<(usize, i64)> = makers
        .iter()
        .map(|&(f, trade, _)| {
            let plan = Fx::from_raw(plans[f]);
            let lift = |plan, &(open, weeks)| lifted(plan, open, weeks, weekly[&trade]);
            (f, orders[&trade].iter().fold(plan, lift).raw())
        })
        .collect();
    // Who makes several goods on order runs for the one that asks for most.
    for (f, plan) in lifts {
        plans[f] = plans[f].max(plan);
    }
    plans
}

/// The open units of each entry and the weeks in which output can still fill it.
fn open_orders(world: &WorldState) -> BTreeMap<Trade, Vec<(i64, i32)>> {
    let turn = world.get::<SimClock>().turn;
    let mut orders = BTreeMap::<Trade, Vec<_>>::new();
    let board = world.get::<RequestBoard>().requests().iter();
    for q in board.filter(|q| q.takes_output()) {
        let trade = (q.guild, GoodId(q.good).base_index());
        let weeks = q.deadline.saturating_sub(turn).saturating_add(1);
        orders.entry(trade).or_default().push((q.open, weeks));
    }
    orders
}

/// The members that make what is on order, and what each can put out of it in a week.
fn makers_of(
    world: &WorldState,
    services: &Services,
    lines: &Lines,
    orders: &BTreeMap<Trade, Vec<(i64, i32)>>,
) -> Vec<(usize, Trade, i64)> {
    let data = (services.get::<NodeTable>(), &*services.database);
    let bonus = services.database.config.facility_expansion_bonus.raw();
    let guilds = GuildIndex::of(world.get());
    let facilities = world.get::<FacilityTable>();
    let mut makers = Vec::new();
    for f in 0..facilities.count() {
        let made = (lines.start[f]..lines.start[f + 1]).filter(|&k| lines.is_input[k] == 0);
        let base = |k: usize| GoodId(lines.good[k]).base_index();
        let wanted: Vec<usize> = made
            .filter(|&k| orders.keys().any(|&(_, good)| good == base(k)))
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let Some(guild) = guilds.member_of(world, data, f) else {
            continue;
        };
        let full = capacity_output(facilities.efficiency[f], facilities.level[f], bonus);
        for k in wanted
            .into_iter()
            .filter(|&k| orders.contains_key(&(guild, base(k))))
        {
            let units = Fx::mul_int_raw(super::post::units(lines, k, full), lines.output_mul[k]);
            makers.push((f, (guild, base(k)), units.max(0)));
        }
    }
    makers
}
