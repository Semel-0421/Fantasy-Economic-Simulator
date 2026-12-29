//! Towns post requests (economy-flow spec 6.2, 6.3), paid by the noble house that holds the node.
//!
//! A town stands for its households as a body. Each week, for each necessity (a good whose class
//! is necessity, bought by households, in the lowest grade the market carries), it compares what
//! the market offers this week (stock, supply and what the households grew at home) with what the
//! households wish to buy at the current price. A cell whose offer stays under
//! `request.town_short_permille` of that wish for `request.town_short_weeks` weeks in a row posts a
//! request for four times the week's shortfall, one request per town and good (a new shortfall
//! raises its quantity).
//!
//! The reward starts at the least reward (`least`) and rises each week it stays unfilled, up to the
//! good's anchor price times `request.town_cap_permille` / 1000. The reward
//! times the quantity leaves the purse of the paying house (`fief_purse`), whose node the request
//! keeps, so a refund goes back to the house that paid. A house with no money posts nothing, and
//! nothing is borrowed: the quantity is what the purse covers. Delivered goods go into the market's
//! stock (`settle::deliver_to_poster`).
use super::least::{self, least_reward, open_entry, Offer};
use super::post::{fillable_units, start_reward};
use super::{NewRequest, Poster, RequestBoard, RequestPosted};
use crate::agents::merchants::needs::household_wish;
use crate::agents::nobles::{fief_purse, NobleState};
use crate::context::SimContext;
use crate::economy::pricing::demand::CurveMemo;
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::stats::Account;
use crate::world::NodeTable;
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;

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

/// Whether the cell is a town necessity: a necessity-class good households buy, in the lowest
/// grade its market carries.
fn is_necessity_cell(db: &GameDatabase, markets: &MarketStore, node: usize, cell: usize) -> bool {
    let def = &db.goods[markets.cell_good[cell] as usize];
    if def.traits.is_luxury || def.traits.is_semi || markets.need_of(def) <= 0 {
        return false;
    }
    let grades = QualityGrade::COUNT as i32;
    cell == markets.market_cell_start[node] as usize
        || markets.cell_good[cell - 1] / grades != def.id.0 / grades
}

/// What one week's look at the towns found.
#[derive(Default)]
struct Scan {
    /// Every short cell with the weeks it has been short, sorted by node and good.
    streaks: Vec<(i32, i32, i32)>,
    /// The cells short for long enough: node, cell and the week's shortfall in units.
    due: Vec<(usize, usize, i64)>,
}

/// Which necessity cells are short now (the offer under the share of the households' wish).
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
        let serial = scan_serial(ctx, db, wish);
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
    let permille = i64::from(db.config.request_town_short_permille);
    let weeks_needed = db.config.request_town_short_weeks;
    let markets = ctx.world.get::<MarketStore>();
    let board = ctx.world.get::<RequestBoard>();
    let home_grown = &ctx.world.get::<HouseholdCash>().home_grown;
    let mut found = Scan::default();
    for cell in cells {
        let wished = wish[cell];
        if wished <= 0 {
            continue;
        }
        let offered = i64::from(home_grown[cell]) + town_units(ctx, markets, cell);
        if offered * 1000 >= wished * permille {
            continue;
        }
        let node = market_of(markets, cell);
        let good = markets.cell_good[cell];
        let weeks = board.short_weeks(node as i32, good) + 1;
        found.streaks.push((node as i32, good, weeks));
        if weeks >= weeks_needed {
            found.due.push((node, cell, wished - offered));
        }
    }
    found
}

/// The scan before chunking, kept to check it.
#[cfg(feature = "testing")]
fn scan_serial(ctx: &SimContext, db: &GameDatabase, wish: &[i64]) -> Scan {
    let permille = i64::from(db.config.request_town_short_permille);
    let weeks_needed = db.config.request_town_short_weeks;
    let markets = ctx.world.get::<MarketStore>();
    let board = ctx.world.get::<RequestBoard>();
    let home_grown = &ctx.world.get::<HouseholdCash>().home_grown;
    let mut found = Scan::default();
    for (cell, &wished) in wish.iter().enumerate() {
        let offered = i64::from(home_grown[cell]) + town_units(ctx, markets, cell);
        if wished <= 0 || offered * 1000 >= wished * permille {
            continue;
        }
        let node = market_of(markets, cell);
        let good = markets.cell_good[cell];
        let weeks = board.short_weeks(node as i32, good) + 1;
        found.streaks.push((node as i32, good, weeks));
        if weeks >= weeks_needed {
            found.due.push((node, cell, wished - offered));
        }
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

/// One week of town posting: counts the weeks each necessity has been short and posts or tops up.
pub fn post_towns(ctx: &mut SimContext, db: &GameDatabase, memo: &mut CurveMemo, turn: i32) {
    let mut wish = Vec::new();
    let mark = ctx.world.probe().timer();
    household_wish(ctx, &mut wish, memo, |node, cell| {
        is_necessity_cell(db, ctx.world.get::<MarketStore>(), node, cell)
    });
    ctx.world.probe().stop("requests/post_towns/wish", mark);
    let found = ctx
        .world
        .probe()
        .time("requests/post_towns/scan", || scan(ctx, db, &wish));
    ctx.timed("requests/post_towns/post", |ctx| {
        ctx.world
            .get_mut::<RequestBoard>()
            .set_short_streaks(found.streaks);
        for (node, cell, shortfall) in found.due {
            post_for_cell(ctx, db, (node, cell), shortfall, turn);
        }
    });
}

/// Posts for the cell's necessity, or raises the quantity of the town's open request for it.
fn post_for_cell(
    ctx: &mut SimContext,
    db: &GameDatabase,
    (node, cell): (usize, usize),
    shortfall: i64,
    turn: i32,
) {
    let markets = ctx.world.get::<MarketStore>();
    let good = markets.cell_good[cell];
    let poster = Poster::Town(node as i32);
    let board = ctx.world.get::<RequestBoard>();
    let existing = board.find(poster, good);
    let asked = existing.map_or(0, |r| board.requests()[r].outstanding());
    let want = 4 * shortfall - asked;
    if want <= 0 {
        return;
    }
    let nobles = ctx.world.get::<NobleState>();
    let (payer, reward) = match existing {
        Some(r) => {
            // A top-up comes from the house that paid the rest, as long as it has money.
            let q = &board.requests()[r];
            let payer = Some(q.payer).filter(|&p| p >= 0 && nobles.cash[p as usize] > 0);
            (payer, q.reward)
        }
        None => {
            let routes = ctx.services.get();
            let least = least_reward(db, markets, routes, node as i32, good);
            let least = least.expect("the place trades the good");
            (fief_purse(nobles, node as i32), least)
        }
    };
    let Some(payer) = payer else {
        return;
    };
    let quantity = want.min(nobles.cash[payer as usize] / reward.max(1));
    if quantity <= 0 {
        return;
    }
    let house = Account::Noble(payer);
    if let Some(r) = existing {
        return least::add_units(&mut ctx.world, r, quantity, house);
    }
    let deadline = turn + db.config.request_deadline_weeks;
    let new = NewRequest {
        poster,
        node: node as i32,
        good,
        min_grade: GoodId(good).grade(),
        quantity,
        reward,
        posted: turn,
        deadline,
    };
    let paid = [(house, reward * quantity)];
    if open_entry(&mut ctx.world, &ctx.services, new, &paid).is_none() {
        return;
    }
    ctx.events.publish(RequestPosted {
        poster,
        node: node as i32,
        good,
        quantity,
        reward,
        deadline,
        turn,
    });
}

/// The week of the place's entry `r`, which nobody has taken from, at the purse of the house that
/// paid for it.
pub fn raise_reward(ctx: &mut SimContext, db: &GameDatabase, r: usize) {
    let q = ctx.world.get::<RequestBoard>().requests()[r];
    let markets = ctx.world.get::<MarketStore>();
    let Some(cell) = markets.try_find_cell(q.node as usize, q.good) else {
        return;
    };
    let least = least_reward(db, markets, ctx.services.get(), q.node, q.good);
    let currency = ctx.world.get::<CurrencyState>();
    let at = (q.node as usize, cell);
    let purses = &ctx.world.get::<NobleState>().cash;
    let house = usize::try_from(q.payer).ok();
    let payer = house.map(|n| (Account::Noble(n as i32), purses[n].max(0)));
    let offer = Offer {
        least: least.expect("the place trades the good"),
        ceiling: reward_cap(db, markets, currency, ctx.services.get(), at),
        payers: payer.as_slice(),
    };
    least::reprice(ctx, r, &offer);
}
