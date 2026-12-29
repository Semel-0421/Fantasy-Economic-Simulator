//! No entry without a reward above the prices around (design of the regional guilds 8.3, RB5 and
//! RB9): the least reward, the one way an entry is made, what the week changes at its reward, and
//! what a loaded entry must hold.
//!
//! Nothing here knows what a poster is: the caller names the payers and what each can add.
use super::{request_id, settle, NewRequest, Request, RequestBoard};
use crate::agents::regional_guilds::GuildIndex;
use crate::context::{Services, SimContext};
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::stats::{transfer, transfer_to_buffer, Account, Record, TransferKind};
use crate::world::{RouteTable, WorldState};
use crate::SimClock;
use fes_core::io::IoError;
use fes_data::database::GameDatabase;

/// The dearest of the place's own market and the markets one land way off; those that do not
/// trade the good are passed over.
pub fn best_price_around(
    markets: &MarketStore,
    routes: &RouteTable,
    node: i32,
    good: i32,
) -> Option<i64> {
    let ways = routes.out_of(node as usize).iter().map(|&way| way as usize);
    let ends = ways
        .filter(|&way| !routes.is_water(way))
        .map(|way| routes.to[way]);
    ends.chain([node])
        .filter_map(|place| markets.try_find_cell(place as usize, good))
        .map(|cell| i64::from(markets.price[cell]))
        .max()
}

/// The start reward over the dearest market around.
pub fn least_reward(
    db: &GameDatabase,
    markets: &MarketStore,
    routes: &RouteTable,
    node: i32,
    good: i32,
) -> Option<i64> {
    best_price_around(markets, routes, node, good).map(|price| super::post::start_reward(db, price))
}

/// What the least reward makes of an entry nobody has taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopUp {
    pub reward: i64,
    pub open: i64,
    /// Coins the payers add.
    pub pay_in: i64,
    /// Coins of the escrow that buy no unit any more.
    pub back: i64,
}

/// Lifts `open` units at `reward` to the least reward with up to `coins` more; what these do not
/// cover is taken from the units.
pub fn top_up(open: i64, reward: i64, least: i64, coins: i64) -> TopUp {
    if least <= reward {
        return TopUp {
            reward,
            open,
            pay_in: 0,
            back: 0,
        };
    }
    let held = open * reward;
    let units = (held + coins.clamp(0, open * least - held)) / least;
    let cost = units * least;
    TopUp {
        reward: least,
        open: units,
        pay_in: (cost - held).max(0),
        back: (held - cost).max(0),
    }
}

/// Makes an entry from coins its payers hold: the payments come to exactly its reward times its
/// units and go into escrow first. None, and nothing moved, for any other sum, for a reward or
/// units under one, for a payer who is short, or when the poster has an entry for the good.
/// The entry names the guild that receives it.
pub fn open_entry(
    world: &mut WorldState,
    services: &Services,
    new: NewRequest,
    paid: &[(Account, i64)],
) -> Option<usize> {
    let data = (services.get(), &*services.database);
    let guild = GuildIndex::of(world.get()).receiver(data, new.node, new.good);
    enter(world, new, guild.unwrap_or(-1), paid)
}

/// `open_entry` with the guild known.
pub(crate) fn enter(
    world: &mut WorldState,
    new: NewRequest,
    guild: i32,
    paid: &[(Account, i64)],
) -> Option<usize> {
    let coins = new.reward.checked_mul(new.quantity)?;
    let given = paid
        .iter()
        .try_fold(0i64, |sum, &(_, part)| sum.checked_add(part))?;
    let holds = |&(payer, part): &(Account, i64)| {
        part >= 0 && payer.spendable(world).is_some_and(|held| held >= part)
    };
    let open = world
        .get::<RequestBoard>()
        .find(new.poster, new.good)
        .is_some();
    if new.reward < 1 || new.quantity < 1 || given != coins || open || !paid.iter().all(holds) {
        return None;
    }
    let payee = Account::RequestEscrow(request_id(new.poster, new.good));
    let turn = world.get::<SimClock>().turn;
    let mut escrow = 0;
    for &(payer, amount) in paid.iter().filter(|(_, part)| *part > 0) {
        let entry = Record {
            payer,
            payee,
            amount,
            kind: TransferKind::Deposit,
            turn,
        };
        transfer_to_buffer(world, entry, &mut escrow);
    }
    assert_eq!(escrow, coins, "a payer is named once");
    let house = paid.iter().find_map(|&(payer, _)| match payer {
        Account::Noble(node) => Some(node),
        _ => None,
    });
    let request = Request {
        payer: house.unwrap_or(-1),
        guild,
        ..Request::new(new)
    };
    Some(world.get_mut::<RequestBoard>().push(request))
}

/// Adds units at the reward the live entry has.
pub(super) fn add_units(world: &mut WorldState, r: usize, units: i64, payer: Account) {
    let q = world.get::<RequestBoard>().requests()[r];
    let coins = units * q.reward;
    let paid = pay_escrow(world, &q, &[(payer, coins)], coins);
    assert_eq!(paid, coins, "the poster holds what it adds");
    world
        .get_mut::<RequestBoard>()
        .update_request(r, |q| q.open += units);
}

/// Pays `coins` into the entry's escrow, from the first payer as far as its part goes.
fn pay_escrow(
    world: &mut WorldState,
    q: &Request,
    payers: &[(Account, i64)],
    mut coins: i64,
) -> i64 {
    let escrow = Account::RequestEscrow(request_id(q.poster, q.good));
    let mut paid = 0;
    for &(payer, most) in payers {
        let part = coins.min(most);
        coins -= part;
        paid += transfer(world, payer, escrow, part, TransferKind::Deposit);
    }
    paid
}

/// What a week offers an entry nobody has taken from.
pub(super) struct Offer<'a> {
    pub least: i64,
    /// The most the poster pays on its own account; the least reward goes before it.
    pub ceiling: i64,
    /// Who can add coins, and how many, in the order they pay.
    pub payers: &'a [(Account, i64)],
}

/// The week of an entry nobody has taken from: up to the least reward first, then the weekly rise.
/// An entry left without a unit ends.
pub(super) fn reprice(ctx: &mut SimContext, r: usize, offer: &Offer) {
    let q = ctx.world.get::<RequestBoard>().requests()[r];
    let coins = offer.payers.iter().map(|(_, most)| most).sum::<i64>();
    let mut next = top_up(q.open, q.reward, offer.least, coins);
    if next.open == 0 {
        return end(ctx, r);
    }
    let rise = i64::from(ctx.services.database.config.request_weekly_rise_permille);
    if rise > 0 {
        let room = (coins - next.pay_in) / next.open;
        let risen = super::post::risen(next.reward, rise)
            .min(offer.ceiling.max(offer.least))
            .min(next.reward + room)
            .max(next.reward);
        next.pay_in += (risen - next.reward) * next.open;
        next.reward = risen;
    }
    if next.reward == q.reward {
        return;
    }
    ctx.world.probe().count(Counter::RequestsRaised, 1);
    let world = &mut ctx.world;
    let paid = pay_escrow(world, &q, offer.payers, next.pay_in);
    assert_eq!(paid, next.pay_in, "the payers hold what they offer");
    world.get_mut::<RequestBoard>().update_request(r, |q| {
        q.escrow -= next.back;
        q.open = next.open;
        q.reward = next.reward;
    });
    settle::pay_detached(
        world,
        Account::RequestEscrow(request_id(q.poster, q.good)),
        settle::poster_account(q.poster, q.payer),
        next.back,
        TransferKind::Withdraw,
    );
}

/// Ends the entry unfilled and pays its escrow back.
pub(super) fn end(ctx: &mut SimContext, r: usize) {
    let turn = ctx.turn();
    let refund = ctx.world.get_mut::<RequestBoard>().end_entry(r);
    settle::pay_back(&mut ctx.world, &mut ctx.events, turn, vec![refund]);
}

impl RequestBoard {
    /// Whether an entry for the good, in any grade, is open or on its way at the place.
    pub fn on_order(&self, node: i32, good: i32) -> bool {
        self.index.is_ordered(node, good)
    }

    /// Refuses a loaded board with an entry no payment could have made. Goods on the road were
    /// paid when they set off, so their units hold no coins.
    pub(super) fn check_loaded(&self) -> Result<(), IoError> {
        let mut flown = vec![0i64; self.requests.len()];
        for flight in self.flights.iter().filter(|flight| flight.request >= 0) {
            let units = flown
                .get_mut(flight.request as usize)
                .ok_or(IoError::InvalidLength)?;
            *units = units
                .checked_add(flight.qty)
                .ok_or(IoError::InvalidLength)?;
        }
        let sound = self
            .requests
            .iter()
            .zip(flown)
            .all(|(q, flown)| q.is_paid(flown));
        sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}

impl Request {
    /// Whether the escrow is what the units not yet paid for cost.
    fn is_paid(&self, flown: i64) -> bool {
        if self.closed {
            return self.is_done() && self.escrow == 0;
        }
        let held = self.reserved.checked_sub(flown);
        let unpaid = held.and_then(|units| units.checked_add(self.open));
        let whole = self.open >= 0 && (0..=self.reserved).contains(&flown);
        whole
            && (self.is_done() || self.reward >= 1)
            && unpaid.and_then(|units| units.checked_mul(self.reward)) == Some(self.escrow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::requests::Poster;
    use crate::world::Component;
    use fes_core::io::{DotNetReader, DotNetWriter};
    use fes_core::QualityGrade;

    #[test]
    fn topping_up() {
        let topped = |open, reward, least, coins| {
            let next = top_up(open, reward, least, coins);
            (next.reward, next.open, next.pay_in, next.back)
        };
        assert_eq!(topped(100, 20, 25, 0), (25, 80, 0, 0));
        assert_eq!(topped(100, 20, 25, 1_000), (25, 100, 500, 0));
        assert_eq!(topped(100, 20, 25, 200), (25, 88, 200, 0));
        assert_eq!(topped(1, 20, 25, 0), (25, 0, 0, 20));
        assert_eq!(topped(100, 25, 25, 1_000), (25, 100, 0, 0));
        assert_eq!(topped(100, 30, 25, 1_000), (30, 100, 0, 0), "never down");
        assert_eq!(topped(100, 20, 25, -5), (25, 80, 0, 0));
    }

    fn board(change: impl FnOnce(&mut Request)) -> RequestBoard {
        let mut request = Request::new(NewRequest {
            poster: Poster::Town(3),
            node: 3,
            good: 4,
            min_grade: QualityGrade::Low,
            quantity: 10,
            reward: 20,
            posted: 0,
            deadline: 8,
        });
        change(&mut request);
        let mut board = RequestBoard::default();
        board.push(request);
        board
    }

    fn loads(board: &RequestBoard) -> bool {
        let mut w = DotNetWriter::new(Vec::new());
        board.write(&mut w);
        let bytes = w.into_inner();
        let mut read = RequestBoard::default();
        let ok = read.read(&mut DotNetReader::new(&bytes), board.version());
        ok.is_ok() && read == *board
    }

    #[test]
    fn an_entry_without_coins_cannot_be_loaded() {
        assert!(loads(&board(|_| {})));
        assert!(!loads(&board(|q| q.escrow = 0)), "no payment");
        assert!(!loads(&board(|q| q.escrow -= 1)), "one coin short");
        assert!(!loads(&board(|q| q.escrow += 1)), "one coin over");
        assert!(!loads(&board(|q| (q.reward, q.escrow) = (0, 0))));
        assert!(!loads(&board(|q| (q.open, q.reserved) = (-5, 15))));
        assert!(!loads(&board(|q| q.closed = true)), "ended with coins");
        let filled = |q: &mut Request| (q.open, q.escrow) = (0, 0);
        assert!(loads(&board(filled)), "filled, before the sweep");
        assert!(!loads(&board(|q| q.open = 0)), "filled with coins left");
    }

    #[test]
    fn goods_on_the_road_are_paid() {
        let mut board = board(|_| {});
        assert_eq!(board.send_flight(0, 4, 1, 9), Some(80));
        assert!(loads(&board));
        board.update_request(0, |q| q.escrow += 80);
        assert!(!loads(&board), "paid twice");
    }

    #[test]
    fn an_entry_counts_until_it_ends() {
        let mut board = board(|_| {});
        assert!(board.on_order(3, 4) && board.on_order(3, 7), "any grade");
        assert!(!board.on_order(3, 8) && !board.on_order(2, 4));
        assert_eq!(board.reserve(0, 10), 10);
        assert!(board.on_order(3, 4), "taken, not yet here");
        board.deliver(0, 10);
        assert!(!board.on_order(3, 4), "filled");
    }
}
