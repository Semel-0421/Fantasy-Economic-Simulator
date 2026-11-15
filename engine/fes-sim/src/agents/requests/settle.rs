//! Settling the board with the world: the weekly sweep (deadline refunds, filled entries leaving),
//! withdrawal when a facility closes, is seized, changes hands or its use, and delivery into a
//! facility's input store.
use super::{Payee, Poster, Refund, RequestBoard, RequestExpired, RequestFilled};
use crate::agents::nobles::NobleState;
use crate::agents::player::PlayerState;
use crate::agents::{AgentTable, FacilityTable, InputStore};
use crate::economy::MarketStore;
use crate::events::EventBus;
use crate::world::WorldState;

/// Coins go back to the poster that escrowed them.
fn credit_poster(world: &mut WorldState, refund: &Refund) {
    let (poster, node, coins) = (refund.poster, refund.node, refund.coins);
    if coins == 0 {
        return;
    }
    match poster {
        Poster::Facility(f) => world.get_mut::<FacilityTable>().cash[f as usize] += coins,
        // Back to the house whose purse paid, whoever holds the fief now.
        Poster::Town(_) => {
            let house = if refund.payer >= 0 {
                refund.payer
            } else {
                node
            };
            world.get_mut::<NobleState>().cash[house as usize] += coins;
        }
    }
}

fn pay_back(world: &mut WorldState, events: &mut EventBus, turn: i32, refunds: Vec<Refund>) {
    for r in &refunds {
        credit_poster(world, r);
    }
    announce_refunds(events, turn, refunds);
    pay_owed(world);
}

/// Pays the bond coins the board owes: back to the groups, or forfeited to the posters.
pub fn pay_owed(world: &mut WorldState) {
    for owed in world.get_mut::<RequestBoard>().take_owed() {
        match owed.to {
            Payee::Group(g) => world.get_mut::<AgentTable>().cash[g as usize] += owed.coins,
            Payee::Player(c) => world.get_mut::<PlayerState>().coins[c as usize] += owed.coins,
            Payee::Poster { poster, payer } => credit_poster(
                world,
                &Refund {
                    poster,
                    payer,
                    node: owed.node,
                    good: -1,
                    coins: owed.coins,
                    units: 0,
                },
            ),
        }
    }
}

/// A merchant group went bankrupt: its lot goes back to the board and its bond to the poster.
pub fn end_lot_of_bankrupt(world: &mut WorldState, group: usize) {
    let board = world.get_mut::<RequestBoard>();
    if let Some(end) = board.end_lot(group as i32, 0, i64::MAX) {
        board.forfeit_to_poster(end.lot.request, end.forfeit);
    }
    pay_owed(world);
}

/// Publishes `RequestExpired` for refunds already credited to the posters.
pub fn announce_refunds(events: &mut EventBus, turn: i32, refunds: Vec<Refund>) {
    for r in refunds {
        events.publish(RequestExpired {
            poster: r.poster,
            node: r.node,
            good: r.good,
            units: r.units,
            refunded: r.coins,
            turn,
        });
    }
}

/// The weekly sweep: requests past their deadline refund their open escrow, then entries with
/// nothing left leave the board (the only place ids shift).
pub fn sweep(world: &mut WorldState, events: &mut EventBus, turn: i32) {
    let refunds = world.get_mut::<RequestBoard>().expire_due(turn);
    pay_back(world, events, turn, refunds);
    for q in world.get_mut::<RequestBoard>().compact() {
        events.publish(RequestFilled {
            poster: q.poster,
            node: q.node,
            good: q.good,
            reward: q.reward,
            turn,
        });
    }
}

/// A facility closed, was seized, changed hands or changed its use: every request it posted is
/// withdrawn and the whole escrow, reserved lots included, goes back to its cash. The entries stay
/// on the board (ids hold) until the next sweep. A taker with goods in transit finds
/// `deliver` paying nothing.
pub fn withdraw_facility(world: &mut WorldState, events: &mut EventBus, turn: i32, f: usize) {
    let refunds = world
        .get_mut::<RequestBoard>()
        .withdraw(Poster::Facility(f as i32));
    pay_back(world, events, turn, refunds);
}

/// A facility changed owner or was lost: it posts no more unless its new owner opts in.
pub fn leave_board(world: &mut WorldState, events: &mut EventBus, turn: i32, f: usize) {
    withdraw_facility(world, events, turn, f);
    world
        .get_mut::<RequestBoard>()
        .set_opted_in(f as i32, false);
}

/// What `deliver_to_poster` did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Delivery {
    /// Units that left the request.
    pub units: i64,
    /// Coins paid out of the escrow; the caller credits them to the deliverer.
    pub coins: i64,
    /// Units the poster could not take (a full input store); the caller keeps them.
    pub overflow: i64,
}

/// Delivers `qty` units of request `r`: the goods go to the poster (a facility's input store; a
/// town's goods go to its market's stock) and the escrow pays
/// out. The caller credits `coins` to the deliverer's cash. Units a full store refuses are not
/// taken from the request: they stay open and `overflow` tells the caller to keep them.
pub fn deliver_to_poster(world: &mut WorldState, r: usize, qty: i64) -> Delivery {
    let Some(q) = world.get::<RequestBoard>().get(r).copied() else {
        return Delivery::default();
    };
    let want = qty.max(0).min(q.outstanding());
    if want == 0 || q.closed {
        return Delivery::default();
    }
    let (units, overflow) = match q.poster {
        Poster::Facility(f) => {
            let spill = world.get_mut::<InputStore>().add(f as usize, q.good, want);
            (want - spill, spill)
        }
        Poster::Town(node) => {
            let markets = world.get_mut::<MarketStore>();
            match markets.try_find_cell(node as usize, q.good) {
                Some(cell) => {
                    let stock = i64::from(markets.stock[cell]) + want;
                    markets.stock[cell] = MarketStore::clamp_to_non_negative_int(stock);
                    (want, 0)
                }
                None => (0, want),
            }
        }
    };
    let coins = world.get_mut::<RequestBoard>().deliver(r, units);
    Delivery {
        units,
        coins,
        overflow,
    }
}

/// Lands the flights due by `turn` (aggregate fills, spec 6.5). The escrow paid for the units when
/// they set off, so nothing is paid here. The goods go to the poster as a delivery would: a
/// facility's input store or a town's market stock, also when the request was closed on the way
/// (the poster paid for them). What the poster cannot take goes into the market of its node, or
/// back into the source market when the node has no cell for the good: no goods vanish.
pub fn land_flights(world: &mut WorldState, turn: i32) {
    for flight in world.get_mut::<RequestBoard>().take_arrived(turn) {
        let mut left = flight.qty;
        if let Poster::Facility(f) = flight.poster {
            if (f as usize) < world.get::<FacilityTable>().count() {
                left = world
                    .get_mut::<InputStore>()
                    .add(f as usize, flight.good, left);
            }
        }
        let markets = world.get_mut::<MarketStore>();
        let places = [flight.node, flight.source];
        for node in places {
            if left == 0 {
                break;
            }
            if let Some(cell) = markets.try_find_cell(node as usize, flight.good) {
                let stock = i64::from(markets.stock[cell]) + left;
                markets.stock[cell] = MarketStore::clamp_to_non_negative_int(stock);
                left = 0;
            }
        }
    }
}
