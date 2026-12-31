//! Places post requests for their households (economy-flow spec 6.2, 6.3; regional guilds design
//! 8.3, RB3 and RB4).
//!
//! A town stands for its households as a body. Each week, for each good with a base demand (in the
//! lowest grade a recipe makes that the market carries), it compares what the market offers this
//! week (stock, supply and what the households grew at home) with what the households wish to buy at
//! the current price.
//! A cell whose offer stays under `request.town_short_permille` of that wish for
//! `request.town_short_weeks` weeks in a row posts a request for four times the week's shortfall
//! (once for treasure, which is laid by and fills no shelf), one request per town and good (a new
//! shortfall raises its quantity). Places that share the
//! purse of a core town order there.
//!
//! A place has at most `order.max_open` requests at a time, the last of them for a necessity.
//! Necessities go first, then the larger shortfall as a share of the wish.
//!
//! The households pay from what they can spare (`purse::OrderPurses`); for a necessity the chest for
//! the poor and then the noble house that holds the node (`fief_purse`) add what is missing. Nothing
//! is borrowed: the quantity is what the purses cover, and a refund goes back to all by their parts.
//!
//! The reward starts at the least reward (`least`) and rises each week it stays unfilled, up to the
//! good's anchor price times `request.town_cap_permille` / 1000. Delivered goods go into the
//! market's stock, treasure to what the households keep (`settle::deliver_to_poster`).
use super::least::{self, least_reward, open_entry, Offer};
use super::post::{fillable_units, start_reward};
use super::purse::OrderPurses;
use super::{NewRequest, Poster, Request, RequestBoard, RequestPosted};
use crate::agents::merchants::needs::{household_wish, WishPart};
use crate::agents::nobles::{fief_purse, NobleState};
use crate::context::SimContext;
use crate::economy::pricing::demand::CurveMemo;
use crate::economy::treasure::Treasure;
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use fes_core::{Fx, GoodId};
use fes_data::database::GameDatabase;
use std::cmp::Reverse;

/// The anchor price of the good in cell `cell` of market `node`, as the market prices it: the
/// good's usual price times the continent's price index, lowered for a specialty of the node.
pub fn anchor_price(
    db: &GameDatabase,
    markets: &MarketStore,
    currency: &CurrencyState,
    nodes: &NodeTable,
    (node, cell): (usize, usize),
) -> i64 {
    let good = markets.cell_good[cell] as usize;
    let index = currency.price_index[nodes.continent[node] as usize].raw();
    let mut anchor = Fx::round_shift(i64::from(markets.good_usual_price[good]).wrapping_mul(index));
    if markets.cell_specialty[cell] != 0 {
        anchor = Fx::round_shift(anchor.wrapping_mul(db.config.specialty_price_multiplier.raw()));
    }
    anchor
}

/// The highest reward a town offers for the cell's good: the anchor price times the cap factor,
/// never below the start reward (so a reward that starts above it just stays).
pub fn reward_cap(
    db: &GameDatabase,
    markets: &MarketStore,
    currency: &CurrencyState,
    nodes: &NodeTable,
    (node, cell): (usize, usize),
) -> i64 {
    let anchor = anchor_price(db, markets, currency, nodes, (node, cell));
    let cap = anchor * i64::from(db.config.request_town_cap_permille) / 1000;
    cap.max(start_reward(db, i64::from(markets.price[cell])))
}

/// Whether households buy the good as a necessity: a good without a written class is one to them.
pub(super) fn is_necessity(db: &GameDatabase, good: i32) -> bool {
    let traits = &db.goods[good as usize].traits;
    !traits.is_luxury && !traits.is_semi
}

/// Whether an order of its market for the good asks for the grade of the cell.
fn has_ordered_grade(db: &GameDatabase, markets: &MarketStore, node: usize, cell: usize) -> bool {
    let good = |c: usize| GoodId(markets.cell_good[c]);
    let start = markets.market_cell_start[node] as usize;
    let end = start + markets.market_cell_count[node] as usize;
    let is_same = |&c: &usize| good(c).base_index() == good(cell).base_index();
    let first = (start..cell).rev().take_while(is_same).last();
    let grades = (first.unwrap_or(cell)..end).take_while(is_same).map(good);
    db.grade_to_order(grades) == Some(good(cell))
}

/// The part of the cell's wish its place orders: none unless households buy the good, an order asks
/// for the grade of the cell and the place has a purse of its own.
fn ordered_part(ctx: &SimContext, node: usize, cell: usize) -> Option<WishPart> {
    let (db, markets) = (&ctx.services.database, ctx.world.get::<MarketStore>());
    let good = markets.cell_good[cell];
    let own_purse = ctx.world.household_account_node(node as i32) == node as i32;
    let ordered = own_purse
        && markets.need_of(&db.goods[good as usize]) > 0
        && has_ordered_grade(db, markets, node, cell);
    ordered.then_some(if is_necessity(db, good) {
        WishPart::Necessities
    } else {
        WishPart::Whole
    })
}

/// A cell short for long enough, with the units it lacks of the week's wish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Short {
    node: usize,
    cell: usize,
    necessity: bool,
    lacks: i64,
    wish: i64,
}

impl Short {
    /// The missing share of the wish, comparable within one scan.
    fn share(&self) -> i64 {
        ((i128::from(self.lacks) << SHARE_BITS) / i128::from(self.wish)) as i64
    }
}

/// Bits after the point of a shortfall's share.
const SHARE_BITS: u32 = 32;

/// What one week's look at the towns found.
#[derive(Default)]
struct Scan {
    /// Every short cell with the weeks it has been short, sorted by node and good.
    streaks: Vec<(i32, i32, i32)>,
    due: Vec<Short>,
}

impl Scan {
    /// Counts the cell when what it offers is under the asked share of the wish.
    fn look_at(&mut self, ctx: &SimContext, db: &GameDatabase, cell: usize, wish: i64) {
        let markets = ctx.world.get::<MarketStore>();
        let home_grown = ctx.world.get::<HouseholdCash>().home_grown[cell];
        let offered = i64::from(home_grown) + town_units(ctx, markets, cell);
        if offered * 1000 >= wish * i64::from(db.config.request_town_short_permille) {
            return;
        }
        let (node, good) = (market_of(markets, cell), markets.cell_good[cell]);
        let board = ctx.world.get::<RequestBoard>();
        let weeks = board.short_weeks(node as i32, good) + 1;
        self.streaks.push((node as i32, good, weeks));
        if weeks >= db.config.request_town_short_weeks {
            self.due.push(Short {
                node,
                cell,
                necessity: is_necessity(db, good),
                lacks: wish - offered,
                wish,
            });
        }
    }
}

/// Which cells are short now (the offer under the share of the households' wish).
/// Cells are surveyed in chunks on several threads (read-only) and the chunks joined in cell
/// order, so the result is the serial one for any worker count.
fn scan(ctx: &SimContext, db: &GameDatabase, wish: &[i64]) -> Scan {
    let parts =
        ctx.services
            .fork_join
            .map_ranges(ctx.world.probe(), 0..wish.len(), SCAN_CHUNK, |cells| {
                scan_cells(ctx, db, wish, cells)
            });
    let mut found = Scan::default();
    for part in parts {
        found.streaks.extend(part.streaks);
        found.due.extend(part.due);
    }
    #[cfg(feature = "testing")]
    {
        let serial = scan_cells(ctx, db, wish, 0..wish.len());
        assert_eq!(
            (&found.streaks, &found.due),
            (&serial.streaks, &serial.due),
            "the chunked town scan must match the serial one"
        );
    }
    found
}

/// Cells per chunk of the town scan.
const SCAN_CHUNK: usize = 4096;

/// The scan of `cells`. A cell with no wish is skipped before its stock is read.
fn scan_cells(
    ctx: &SimContext,
    db: &GameDatabase,
    wish: &[i64],
    cells: std::ops::Range<usize>,
) -> Scan {
    let mut found = Scan::default();
    for cell in cells.filter(|&cell| wish[cell] > 0) {
        found.look_at(ctx, db, cell, wish[cell]);
    }
    found
}

/// `fillable_units` of the cell for its town's request; the house that would pay is not known
/// yet, so no seller is left out as the buyer.
fn town_units(ctx: &SimContext, markets: &MarketStore, cell: usize) -> i64 {
    let nodes = ctx.services.get::<NodeTable>();
    let node = market_of(markets, cell) as i32;
    fillable_units(&ctx.world, nodes, cell, node, Account::Genesis)
}

/// The market that owns `cell` (cells are laid out market by market).
fn market_of(markets: &MarketStore, cell: usize) -> usize {
    markets
        .market_cell_start
        .partition_point(|&start| start as usize <= cell)
        - 1
}

/// One week of town posting: counts the weeks each good has been short and posts or tops up.
pub(super) fn post_towns(
    ctx: &mut SimContext,
    db: &GameDatabase,
    (memo, purses): (&mut CurveMemo, &mut OrderPurses),
    turn: i32,
) {
    let mut wish = Vec::new();
    let mark = ctx.world.probe().timer();
    household_wish(ctx, &mut wish, memo, |node, cell| {
        ordered_part(ctx, node, cell)
    });
    ctx.world.probe().stop("requests/post_towns/wish", mark);
    let mut found = ctx
        .world
        .probe()
        .time("requests/post_towns/scan", || scan(ctx, db, &wish));
    let order = |s: &Short| (s.node, !s.necessity, Reverse(s.share()), s.cell);
    found.due.sort_by_key(order);
    ctx.timed("requests/post_towns/post", |ctx| {
        ctx.world
            .get_mut::<RequestBoard>()
            .set_short_streaks(found.streaks);
        for short in &found.due {
            post_for_cell(ctx, db, purses, short, turn);
        }
    });
}

/// Whether the place may have one more entry: the last of them is kept for a necessity.
fn has_slot(ctx: &SimContext, db: &GameDatabase, poster: Poster, necessity: bool) -> bool {
    let most = db.config.regional.order_max_open as usize;
    let goods: Vec<i32> = ctx.world.get::<RequestBoard>().live_goods(poster).collect();
    let others = goods.iter().filter(|&&good| !is_necessity(db, good));
    goods.len() < most && (necessity || others.count() + 1 < most)
}

/// The weeks of its shortfall a place asks for.
fn weeks_ordered(world: &WorldState, good: i32) -> i64 {
    if world.get::<Treasure>().has(good) {
        1
    } else {
        4
    }
}

/// Posts for the cell's good, or raises the quantity of the town's open request for it.
fn post_for_cell(
    ctx: &mut SimContext,
    db: &GameDatabase,
    purses: &mut OrderPurses,
    short: &Short,
    turn: i32,
) {
    let markets = ctx.world.get::<MarketStore>();
    let (node, good) = (short.node as i32, markets.cell_good[short.cell]);
    let poster = Poster::Town(node);
    let board = ctx.world.get::<RequestBoard>();
    let existing = board.find(poster, good);
    let asked = existing.map_or(0, |r| board.requests()[r].outstanding());
    let want = weeks_ordered(&ctx.world, good) * short.lacks - asked;
    if want <= 0 || existing.is_none() && !has_slot(ctx, db, poster, short.necessity) {
        return;
    }
    let (house, reward) = match existing {
        Some(r) => {
            let q = &board.requests()[r];
            (paying_house(ctx, db, q), q.reward)
        }
        None => {
            let least = least_reward(db, markets, ctx.services.get(), node, good);
            let nobles = ctx.world.get::<NobleState>();
            let house = fief_purse(nobles, node).filter(|_| short.necessity);
            (house, least.expect("the place trades the good"))
        }
    };
    let payers = purses.payers(ctx, (node, short.necessity), house);
    let coins = payers.iter().map(|(_, most)| most).sum::<i64>();
    let quantity = want.min(coins / reward.max(1));
    if quantity <= 0 {
        return;
    }
    let cost = quantity * reward;
    if let Some(r) = existing {
        least::add_units(&mut ctx.world, r, quantity, &payers);
        return purses.laid_in(&ctx.world, node, cost);
    }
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
    let paid = least::shares(&payers, cost);
    if open_entry(&mut ctx.world, &ctx.services, new, &paid).is_none() {
        return;
    }
    purses.laid_in(&ctx.world, node, cost);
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

/// The house that adds coins to the place's entry for a necessity: the one that paid before, as
/// long as it has money, else the house that holds the place.
fn paying_house(ctx: &SimContext, db: &GameDatabase, q: &Request) -> Option<i32> {
    let nobles = ctx.world.get::<NobleState>();
    if !is_necessity(db, q.good) {
        None
    } else if q.payer >= 0 {
        Some(q.payer).filter(|&house| nobles.cash[house as usize] > 0)
    } else {
        fief_purse(nobles, q.node)
    }
}

/// The week of the place's entry `r`, which nobody has taken from, at the purses that pay for it.
pub(super) fn raise_reward(
    ctx: &mut SimContext,
    db: &GameDatabase,
    purses: &mut OrderPurses,
    r: usize,
) {
    let q = ctx.world.get::<RequestBoard>().requests()[r];
    let markets = ctx.world.get::<MarketStore>();
    let Some(cell) = markets.try_find_cell(q.node as usize, q.good) else {
        return;
    };
    let least = least_reward(db, markets, ctx.services.get(), q.node, q.good);
    let currency = ctx.world.get::<CurrencyState>();
    let at = (q.node as usize, cell);
    let offer = Offer {
        least: least.expect("the place trades the good"),
        ceiling: reward_cap(db, markets, currency, ctx.services.get(), at),
        payers: &purses.payers(
            ctx,
            (q.node, is_necessity(db, q.good)),
            paying_house(ctx, db, &q),
        ),
    };
    let paid = least::reprice(ctx, r, &offer);
    purses.laid_in(&ctx.world, q.node, paid);
}
