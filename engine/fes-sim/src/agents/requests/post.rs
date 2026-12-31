//! Facilities post requests (economy-flow spec 6.2, 6.3) and unfilled rewards rise.
//!
//! A facility posts for an input or an aid (tools, seed) when its store holds less than
//! `request.store_weeks` (one week of a perishable) of the recipe's weekly need and the market of its own cell cannot cover a
//! week of it (stock below the need), so the market comes first (spec 6.7) and the board covers
//! the shortfall. It asks for what tops the store up to that many weeks, less what it already
//! asked for.
use super::least::{self, best_price_around, open_entry, Offer};
use super::purse::OrderPurses;
use super::{player, settle, town};
use super::{NewRequest, Poster, Request, RequestBoard, RequestPosted};
use crate::agents::facilities::{OWNER_BANK, OWNER_PLAYER};
use crate::agents::groups::{business_blocked, GroupTable, HABIT_FRUGAL, KIND_GUILD};
use crate::agents::nobles::NobleState;
use crate::agents::production::aid_habit;
use crate::agents::production::job::capacity_output;
use crate::agents::production::lines::{AidTerms, Lines, AID_LINE};
use crate::agents::production::lines_cache::shared_lines;
use crate::agents::sites::orders::check_loaded;
use crate::agents::{FacilityTable, InputStore};
use crate::context::SimContext;
use crate::economy::pricing::demand::CurveMemo;
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::probe::Counter;
use crate::seasons::spoilage::store_weeks;
use crate::stats::Account;
use crate::world::{NodeTable, RouteTable, WorldState};
use fes_core::{Fx, GoodId};
use fes_data::database::GameDatabase;
use std::sync::Arc;

const SYSTEM_ID: &str = "agents.requests";

/// Posts and raises requests after production, once the week's stocks are known.
#[derive(Default)]
pub struct RequestSystem {
    /// The household necessity curve, kept across weeks (town posting).
    curve: CurveMemo,
}

impl System for RequestSystem {
    fn id(&self) -> &'static str {
        SYSTEM_ID
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Production
    }

    fn order(&self) -> i32 {
        sim_order::LATE
    }

    /// An entry names a guild or none, and only a craft guild's members come first.
    fn on_loaded(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        check_loaded(ctx)?;
        let groups = ctx.world.get::<GroupTable>();
        let rows = ctx.world.get::<RequestBoard>().requests();
        let is_guild = |guild: i32| groups.kind.get(guild as usize) == Some(&KIND_GUILD);
        let houses = ctx.world.get::<NobleState>().cash.len();
        let error = |what: &str| Err(SimError::Invalid(format!("invalid {what} of a request")));
        if !rows.iter().all(|q| q.guild == -1 || is_guild(q.guild)) {
            return error("guild");
        }
        let from_a_craft = |q: &Request| {
            q.members_until > q.posted && q.guild >= 0 && groups.is_craft_guild(q.guild as usize)
        };
        if !rows.iter().all(|q| q.members_until == 0 || from_a_craft(q)) {
            return error("first right");
        }
        if !rows
            .iter()
            .all(|q| q.payer == -1 || (q.payer as usize) < houses)
        {
            return error("payer");
        }
        Ok(())
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let db = Arc::clone(&ctx.services.database);
        let turn = ctx.turn();
        ctx.timed("requests/land_flights", |ctx| {
            settle::land_flights(ctx, turn);
            if !ctx.player_started() {
                return;
            }
            if let Some(settled) = player::deliver_player_lot(&mut ctx.world, &ctx.services, turn) {
                ctx.events.publish(settled);
            }
        });
        ctx.timed("requests/sweep", |ctx| {
            settle::sweep(&mut ctx.world, &mut ctx.events, turn)
        });
        let lines = ctx.timed("requests/lines", shared_lines);
        // Prices and the facility table stay as they are through both passes, so a facility's
        // economics are worked out once, when first needed.
        let mut memo = EconomicsMemo::new(ctx.world.get::<FacilityTable>().count());
        let mut purses = OrderPurses::default();
        ctx.timed("requests/raise_rewards", |ctx| {
            raise_rewards(ctx, &db, &lines, (&mut memo, &mut purses))
        });
        ctx.timed("requests/post_requests", |ctx| {
            post_requests(ctx, &db, &lines, &mut memo, turn)
        });
        ctx.world
            .probe()
            .count(Counter::RequestsEconomicsWorked, memo.worked);
        ctx.timed("requests/post_towns", |ctx| {
            town::post_towns(ctx, &db, (&mut self.curve, &mut purses), turn)
        });
        Ok(())
    }
}

/// What one facility's week looks like at current prices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Economics {
    pub output: Fx,
    /// Upkeep and output wages a week.
    pub upkeep: i64,
    /// What its outputs sell for to the traders.
    pub revenue: i64,
    /// Every input and aid at its price.
    pub inputs: i64,
}

pub fn units(lines: &Lines, k: usize, output: Fx) -> i64 {
    Fx::mul_int_raw(i64::from(lines.quantity[k]), output.raw())
}

pub fn economics(
    db: &GameDatabase,
    facilities: &FacilityTable,
    markets: &MarketStore,
    lines: &Lines,
    f: usize,
) -> Economics {
    let c = &db.config;
    let output = capacity_output(
        facilities.efficiency[f],
        facilities.level[f],
        c.facility_expansion_bonus.raw(),
    );
    let (mut revenue, mut inputs, mut wage_base) = (0i64, 0i64, 0i64);
    for k in lines.start[f]..lines.start[f + 1] {
        let cell = lines.cell[k];
        if cell < 0 {
            continue;
        }
        let n = units(lines, k, output);
        let price = i64::from(markets.price[cell as usize]);
        if lines.is_input[k] == 0 {
            let sold = Fx::mul_int_raw(n, lines.output_mul[k]);
            revenue += sold * price;
            wage_base += sold * i64::from(markets.good_usual_price[lines.good[k] as usize]);
        } else {
            inputs += n * price;
        }
    }
    let tier = db.facilities[facilities.def_index[f] as usize].tier as usize;
    let upkeep = c.facility_upkeep[tier] * i64::from(facilities.level[f])
        + Fx::mul_int_clamped(wage_base, c.facility_output_wage.raw());
    Economics {
        output,
        upkeep,
        revenue,
        inputs,
    }
}

/// Each facility's `economics` within one week's request passes, worked out when first asked.
/// Valid while prices and the facility table are unchanged (the passes only move cash and
/// requests); testing builds check each reuse against a fresh reading.
struct EconomicsMemo {
    rows: Vec<Option<Economics>>,
    worked: u64,
}

impl EconomicsMemo {
    fn new(facilities: usize) -> Self {
        Self {
            rows: vec![None; facilities],
            worked: 0,
        }
    }

    fn get(
        &mut self,
        db: &GameDatabase,
        facilities: &FacilityTable,
        markets: &MarketStore,
        lines: &Lines,
        f: usize,
    ) -> Economics {
        let e = match self.rows[f] {
            Some(e) => e,
            None => {
                self.worked += 1;
                let e = economics(db, facilities, markets, lines, f);
                self.rows[f] = Some(e);
                return e;
            }
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            e,
            economics(db, facilities, markets, lines, f),
            "a facility's economics must not change within the request passes"
        );
        e
    }
}

/// The start reward: the market price plus the premium, at least `LEAST_REQUEST_PREMIUM` more.
pub fn start_reward(db: &GameDatabase, price: i64) -> i64 {
    let premium = i64::from(db.config.request_start_premium_permille);
    if premium == 0 {
        return price;
    }
    price + ((price * premium + 999) / 1000).max(fes_data::money::LEAST_REQUEST_PREMIUM)
}

/// A reward after a week unfilled.
pub(super) fn risen(reward: i64, rise_permille: i64) -> i64 {
    reward + ((reward * rise_permille + 999) / 1000).max(fes_data::money::LEAST_REQUEST_RISE)
}

/// The per-unit price of line `k` at which the facility's outputs just cover its inputs and upkeep
/// (never below the start reward, so a reward that starts above it just stays).
pub fn reward_cap(
    db: &GameDatabase,
    markets: &MarketStore,
    lines: &Lines,
    e: &Economics,
    k: usize,
) -> i64 {
    let n = units(lines, k, e.output).max(1);
    let price = i64::from(markets.price[lines.cell[k] as usize]);
    let others = e.inputs - units(lines, k, e.output) * price;
    let break_even = ((e.revenue - others - e.upkeep) / n).max(0);
    break_even.max(start_reward(db, price))
}

/// Cash the facility may put into escrow: what it has above the floor, `floor_weeks` of its upkeep
/// and its market input cost, so posting never starves it of what it needs to keep running.
pub fn spendable(db: &GameDatabase, cash: i64, e: &Economics) -> i64 {
    let floor = (e.upkeep + e.inputs) * i64::from(db.config.request_facility_upkeep_floor_weeks);
    (cash - floor).max(0)
}

/// The most an NPC facility pays a unit of line `k`: below its aid's gain over `need` units for an
/// aid (the production job's profit test), unbounded for an input or a player's facility. A frugal
/// owner never asks for its aid (design 5.3), so a request it has open just expires.
fn aid_reward_limit(
    (db, world): (&GameDatabase, &WorldState),
    (lines, k): (&Lines, usize),
    (f, output, need): (usize, Fx, i64),
) -> i64 {
    let (facilities, markets) = (world.get::<FacilityTable>(), world.get::<MarketStore>());
    if lines.is_input[k] != AID_LINE || facilities.owner[f] == OWNER_PLAYER {
        return i64::MAX;
    }
    if aid_habit(world, db, f) == HABIT_FRUGAL {
        return i64::MIN;
    }
    // Customary and mandated owners keep the profit limit: "whenever in stock" is market stock.
    let terms = AidTerms::of(&db.config);
    let gain = lines.aid_gain(f, output, &markets.price, terms, lines.recipe_cap(f));
    (gain - fes_data::money::LEAST_AID_GAIN).div_euclid(need.max(1))
}

/// Whether the facility may post at all this week.
fn may_post(board: &RequestBoard, facilities: &FacilityTable, f: usize) -> bool {
    if facilities.level[f] == 0 {
        return false;
    }
    match facilities.owner[f] {
        OWNER_BANK => false,
        OWNER_PLAYER => board.is_opted_in(f as i32),
        _ => true,
    }
}

/// The least reward of facility `f`'s line `k`: over the markets around its place, and over its own
/// market when it buys at another place.
fn least_of_line(
    ctx: &SimContext,
    db: &GameDatabase,
    (lines, k): (&Lines, usize),
    f: usize,
) -> i64 {
    let markets = ctx.world.get::<MarketStore>();
    let node = ctx.world.get::<FacilityTable>().node[f];
    let around = best_price_around(markets, ctx.services.get(), node, lines.good[k]);
    let own = i64::from(markets.price[lines.cell[k] as usize]);
    start_reward(db, around.map_or(own, |price| price.max(own)))
}

/// Entries nobody has taken from go up to the least reward, then rise `weekly_rise_permille` a week
/// up to what the poster can bear. A request with a lot reserved keeps its reward (the taker judged
/// the lot at it). A facility pays from cash above the upkeep floor.
fn raise_rewards(
    ctx: &mut SimContext,
    db: &GameDatabase,
    lines: &Lines,
    (memo, purses): (&mut EconomicsMemo, &mut OrderPurses),
) {
    let requests = ctx.world.get::<RequestBoard>().len();
    ctx.world
        .probe()
        .count(Counter::RequestsVisited, requests as u64);
    for r in 0..requests {
        let q = ctx.world.get::<RequestBoard>().requests()[r];
        if q.closed || q.open == 0 || q.reserved > 0 {
            continue;
        }
        match q.poster {
            Poster::Facility(f) => raise_facility_reward(ctx, db, lines, memo, (r, f as usize)),
            Poster::Town(_) => town::raise_reward(ctx, db, purses, r),
            // It has raised its own (`agents.sites`).
            Poster::Site(_) => {}
        }
    }
}

fn raise_facility_reward(
    ctx: &mut SimContext,
    db: &GameDatabase,
    lines: &Lines,
    memo: &mut EconomicsMemo,
    (r, f): (usize, usize),
) {
    let q = ctx.world.get::<RequestBoard>().requests()[r];
    let account = Account::Facility(f as i32);
    let line = (lines.start[f]..lines.start[f + 1])
        .find(|&k| lines.is_input[k] != 0 && lines.good[k] == q.good && lines.cell[k] >= 0)
        .filter(|_| !business_blocked(&ctx.world, account));
    let Some(k) = line else {
        // It adds nothing, so a least reward above its own takes units.
        let (markets, routes) = (ctx.world.get(), ctx.services.get::<RouteTable>());
        let least = least::least_reward(db, markets, routes, q.node, q.good);
        let offer = Offer {
            least: least.unwrap_or(0),
            ceiling: 0,
            payers: &[],
        };
        least::reprice(ctx, r, &offer);
        return;
    };
    ctx.world.probe().count(Counter::RequestsFacilityPriced, 1);
    let (facilities, markets) = (ctx.world.get::<FacilityTable>(), ctx.world.get());
    let e = memo.get(db, facilities, markets, lines, f);
    let need = units(lines, k, e.output);
    let limit = aid_reward_limit((db, &ctx.world), (lines, k), (f, e.output, need));
    let least = least_of_line(ctx, db, (lines, k), f);
    if q.reward < least && limit < least {
        return least::end(ctx, r); // an aid that would not pay at the least reward
    }
    let offer = Offer {
        least,
        ceiling: reward_cap(db, markets, lines, &e, k).min(limit),
        payers: &[(account, spendable(db, facilities.cash[f], &e))],
    };
    least::reprice(ctx, r, &offer);
}

/// Each short facility posts a request, or raises the quantity of the one it has.
fn post_requests(
    ctx: &mut SimContext,
    db: &GameDatabase,
    lines: &Lines,
    memo: &mut EconomicsMemo,
    turn: i32,
) {
    let short = ctx.timed("requests/post_requests/survey", |ctx| {
        short_lines(ctx, db, lines)
    });
    ctx.world
        .probe()
        .count(Counter::RequestsShortLines, short.len() as u64);
    for group in short.chunk_by(|a, b| a.0 == b.0) {
        let f = group[0].0;
        let board = ctx.world.get::<RequestBoard>();
        let facilities = ctx.world.get::<FacilityTable>();
        if !may_post(board, facilities, f)
            || (facilities.owner[f] == OWNER_PLAYER && !ctx.player_started())
            || business_blocked(&ctx.world, Account::Facility(f as i32))
        {
            continue;
        }
        // The output alone decides whether a line needs the board; the rest of the economics
        // only once one does.
        let output = capacity_output(
            facilities.efficiency[f],
            facilities.level[f],
            db.config.facility_expansion_bonus.raw(),
        );
        for &(_, k) in group {
            post_for_line(ctx, db, (lines, k), (output, &mut *memo), (f, turn));
        }
    }
}

/// Facilities per chunk of the posting survey.
const SHORT_CHUNK: usize = 1024;

/// Every input line the market of its cell cannot cover a week of, as `(facility, line)` in
/// facility and line order, surveyed read-only on several threads. Prices, stocks and outputs do
/// not move while requests post, so each line left out would return at once in `post_for_line`.
fn short_lines(ctx: &SimContext, db: &GameDatabase, lines: &Lines) -> Vec<(usize, usize)> {
    let facilities = ctx.world.get::<FacilityTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let bonus = db.config.facility_expansion_bonus.raw();
    let survey = |range: std::ops::Range<usize>| {
        let mut out = Vec::new();
        for f in range {
            if facilities.level[f] == 0 {
                continue; // may not post
            }
            let output = capacity_output(facilities.efficiency[f], facilities.level[f], bonus);
            out.extend(
                (lines.start[f]..lines.start[f + 1])
                    .filter(|&k| is_short(&ctx.world, nodes, lines, (f, k), output))
                    .map(|k| (f, k)),
            );
        }
        out
    };
    let count = facilities.count();
    let short =
        ctx.services
            .fork_join
            .flat_map_ranges(ctx.world.probe(), 0..count, SHORT_CHUNK, survey);
    #[cfg(feature = "testing")]
    assert_eq!(
        short,
        survey(0..count),
        "the posting survey is the serial one"
    );
    short
}

/// The units of `cell` a request posted at `node` may be filled from (`flow_requests`): the
/// closed count with the sovereign lots of an owner on the continent of `node`.
pub(crate) fn fillable_units(
    world: &WorldState,
    nodes: &NodeTable,
    cell: usize,
    node: i32,
    buyer: Account,
) -> i64 {
    let markets = world.get::<MarketStore>();
    let home = nodes.continent[node as usize];
    let sovereign = markets.open_sovereign_units(cell, buyer, |owner| {
        nodes.continent[owner.node(world) as usize] == home
    });
    i64::from(markets.owned_units(cell)) + i64::from(sovereign)
}

/// An input line of facility `f` whose need the market of its cell cannot cover.
fn is_short(
    world: &WorldState,
    nodes: &NodeTable,
    lines: &Lines,
    (f, k): (usize, usize),
    output: Fx,
) -> bool {
    if lines.is_input[k] == 0 || lines.cell[k] < 0 {
        return false;
    }
    let need = units(lines, k, output);
    need != 0 && facility_units(world, nodes, f, lines.cell[k] as usize) < need
}

/// `fillable_units` of facility `f`'s requests.
fn facility_units(world: &WorldState, nodes: &NodeTable, f: usize, cell: usize) -> i64 {
    let node = world.get::<FacilityTable>().node[f];
    fillable_units(world, nodes, cell, node, Account::Facility(f as i32))
}

/// One input line of facility `f` (`at` is the facility and the turn): posts, raises or does nothing.
fn post_for_line(
    ctx: &mut SimContext,
    db: &GameDatabase,
    (lines, k): (&Lines, usize),
    (output, memo): (Fx, &mut EconomicsMemo),
    (f, turn): (usize, i32),
) {
    let need = units(lines, k, output);
    let (good, cell) = (lines.good[k], lines.cell[k] as usize);
    let nodes = ctx.services.get::<NodeTable>();
    let available = facility_units(&ctx.world, nodes, f, cell);
    let markets = ctx.world.get::<MarketStore>();
    if need == 0 || available >= need {
        return; // nothing needed, or the market covers it
    }
    let facilities = ctx.world.get::<FacilityTable>();
    let e = &memo.get(db, facilities, markets, lines, f);
    #[cfg(feature = "testing")]
    assert_eq!(
        e.output, output,
        "the posting output is the economics' output"
    );
    let poster = Poster::Facility(f as i32);
    let board = ctx.world.get::<RequestBoard>();
    let existing = board.find(poster, good);
    let asked = existing.map_or(0, |r| board.requests()[r].outstanding());
    let held = ctx.world.get::<InputStore>().held_in_any_grade(f, good);
    let weeks = store_weeks(db, good, db.config.request_store_weeks);
    let want = i64::from(weeks) * need - held - asked;
    let reward = existing.map_or_else(
        || least_of_line(ctx, db, (lines, k), f),
        |r| board.requests()[r].reward,
    );
    if reward > aid_reward_limit((db, &ctx.world), (lines, k), (f, output, need)) {
        return; // an aid that would not pay at the reward
    }
    let cash = facilities.cash[f];
    let quantity = want.min(spendable(db, cash, e) / reward.max(1));
    if quantity <= 0 {
        return;
    }
    let paid = [(Account::Facility(f as i32), reward * quantity)];
    if let Some(r) = existing {
        return least::add_units(&mut ctx.world, r, quantity, &paid);
    }
    let node = facilities.node[f];
    let deadline = turn + db.config.request_deadline_weeks;
    let new = NewRequest {
        poster,
        node,
        good,
        min_grade: GoodId(good).grade(),
        quantity,
        reward,
        posted: turn,
        deadline,
    };
    if open_entry(&mut ctx.world, &ctx.services, new, &paid).is_none() {
        return;
    }
    ctx.events.publish(RequestPosted {
        poster,
        node,
        good,
        quantity,
        reward,
        deadline,
        turn,
    });
}
