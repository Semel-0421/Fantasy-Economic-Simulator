//! No entry without a reward above the prices around (design of the regional guilds 8.3, RB5 and
//! RB9): the least reward, the one way an entry is made, what the week changes at its reward, and
//! what a loaded entry must hold.
//!
//! Nothing here knows what a poster is: the caller names the payers and what each can add.
use super::purse::note_spent;
use super::{request_id, settle, tally, NewRequest, Request, RequestBoard};
use crate::agents::regional_guilds::{types::first_right, GuildIndex};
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

/// What a week makes of an entry nobody has taken from. Coins go in or out, never both.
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

impl TopUp {
    /// The weekly rise to `reward` of an entry with a unit, as far as the coins go: first what the
    /// escrow has over, then the payers' `coins`.
    fn risen_to(self, reward: i64, coins: i64) -> Self {
        let paid = self.pay_in - self.back;
        let room = (coins - paid) / self.open;
        let reward = reward.min(self.reward + room).max(self.reward);
        let due = paid + (reward - self.reward) * self.open;
        Self {
            reward,
            pay_in: due.max(0),
            back: (-due).max(0),
            ..self
        }
    }
}

/// Makes an entry from coins its payers hold: the payments come to exactly its reward times its
/// units and go into escrow first. None, and nothing moved, for any other sum, for a reward or
/// units under one, for a payer who is short, or when the poster has an entry for the good.
/// The entry names the guild that receives it, and how long its members come first. Each payer is
/// named once.
pub fn open_entry(
    world: &mut WorldState,
    services: &Services,
    new: NewRequest,
    paid: &[(Account, i64)],
) -> Option<usize> {
    let data = (services.get(), &*services.database);
    let guild = GuildIndex::of(world.get()).receiver(data, new.node, new.good);
    let guild = guild.unwrap_or(-1);
    let r = enter(world, new, guild, paid)?;
    let until = first_right(world, services, guild, &new);
    let board = world.get_mut::<RequestBoard>();
    board.update_request(r, |q| q.members_until = until);
    Some(r)
}

/// `open_entry` with the guild known, open to all.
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
    let mut request = Request::new(new);
    request.guild = guild;
    for &(payer, amount) in paid.iter().filter(|(_, part)| *part > 0) {
        let entry = Record {
            payer,
            payee,
            amount,
            kind: TransferKind::Deposit,
            turn,
        };
        transfer_to_buffer(world, entry, &mut escrow);
        request.note_payer(payer, amount);
        note_spent(world, payer, amount);
    }
    assert_eq!(escrow, coins, "a payer is named once");
    let board = world.get_mut::<RequestBoard>();
    board.tally.entry(guild, tally::MADE);
    board.tally.units(guild, tally::ORDERED, new.quantity);
    Some(board.push(request))
}

/// Adds units at the reward the live entry has.
pub(crate) fn add_units(world: &mut WorldState, r: usize, units: i64, payers: &[(Account, i64)]) {
    let coins = units * world.get::<RequestBoard>().requests()[r].reward;
    let paid = pay_escrow(world, r, payers, coins);
    assert_eq!(paid, coins, "the payers hold what they add");
    let board = world.get_mut::<RequestBoard>();
    let guild = board.update_request(r, |q| {
        q.open += units;
        q.guild
    });
    board.tally.units(guild, tally::ORDERED, units);
}

/// What each payer gives of `coins`: the first as far as it can, then the next.
pub(super) fn shares(payers: &[(Account, i64)], mut coins: i64) -> Vec<(Account, i64)> {
    let part = |&(payer, most): &(Account, i64)| {
        let part = coins.min(most);
        coins -= part;
        (payer, part)
    };
    payers.iter().map(part).collect()
}

/// Pays `coins` into the entry's escrow, from the first payer as far as its part goes.
fn pay_escrow(world: &mut WorldState, r: usize, payers: &[(Account, i64)], coins: i64) -> i64 {
    let q = world.get::<RequestBoard>().requests()[r];
    let escrow = Account::RequestEscrow(request_id(q.poster, q.good));
    let mut paid = 0;
    for (payer, part) in shares(payers, coins) {
        let part = transfer(world, payer, escrow, part, TransferKind::Deposit);
        if part > 0 {
            let board = world.get_mut::<RequestBoard>();
            board.update_request(r, |q| q.note_payer(payer, part));
            note_spent(world, payer, part);
            paid += part;
        }
    }
    paid
}

/// What a week offers an entry nobody has taken from.
pub(crate) struct Offer<'a> {
    pub least: i64,
    /// The most the poster pays on its own account; the least reward goes before it.
    pub ceiling: i64,
    /// Who can add coins, and how many, in the order they pay.
    pub payers: &'a [(Account, i64)],
}

impl Offer<'_> {
    /// The week of an entry nobody has taken from: up to the least reward first, then the weekly
    /// rise.
    pub(crate) fn week_of(&self, db: &GameDatabase, q: &Request) -> TopUp {
        let coins = self.payers.iter().map(|(_, most)| most).sum::<i64>();
        let next = top_up(q.open, q.reward, self.least, coins);
        let rise = i64::from(db.config.request_weekly_rise_permille);
        if next.open == 0 || rise == 0 {
            return next;
        }
        let risen = super::post::risen(next.reward, rise).min(self.ceiling.max(self.least));
        next.risen_to(risen, coins)
    }
}

/// `Offer::week_of`, paid by those who offer it. Returns the coins paid in.
pub(super) fn reprice(ctx: &mut SimContext, r: usize, offer: &Offer) -> i64 {
    let q = ctx.world.get::<RequestBoard>().requests()[r];
    let next = offer.week_of(&ctx.services.database, &q);
    settle_week(ctx, r, next, offer.payers)
}

/// What a week makes of an entry; one left without a unit ends. Returns the coins paid in.
pub(crate) fn settle_week(
    ctx: &mut SimContext,
    r: usize,
    next: TopUp,
    payers: &[(Account, i64)],
) -> i64 {
    let q = ctx.world.get::<RequestBoard>().requests()[r];
    if next.open == 0 {
        end(ctx, r);
        return 0;
    }
    if next.reward == q.reward {
        return 0;
    }
    ctx.world.probe().count(Counter::RequestsRaised, 1);
    let world = &mut ctx.world;
    let paid = pay_escrow(world, r, payers, next.pay_in);
    assert_eq!(paid, next.pay_in, "the payers hold what they offer");
    let board = world.get_mut::<RequestBoard>();
    board.tally.units(q.guild, tally::LEFT, q.open - next.open);
    let back = board.update_request(r, |q| {
        q.open = next.open;
        q.reward = next.reward;
        q.give_back(next.back)
    });
    settle::refund(world, &back);
    paid
}

/// Takes back up to `units` that nobody has taken, with their coins; an entry left without a unit
/// ends.
pub(crate) fn shrink(ctx: &mut SimContext, r: usize, units: i64) {
    let q = ctx.world.get::<RequestBoard>().requests()[r];
    let units = units.min(q.open);
    if units == q.outstanding() {
        return end(ctx, r);
    }
    let board = ctx.world.get_mut::<RequestBoard>();
    board.tally.units(q.guild, tally::LEFT, units);
    let back = board.update_request(r, |q| {
        q.open -= units;
        q.give_back(units * q.reward)
    });
    settle::refund(&mut ctx.world, &back);
}

/// Ends the entry unfilled and pays its escrow back.
pub(crate) fn end(ctx: &mut SimContext, r: usize) {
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
            .all(|(q, flown)| q.is_paid(flown) && (q.payer == -1 || !q.is_of_site()));
        sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}

impl Request {
    /// Whether the escrow is what the units not yet paid for cost.
    fn is_paid(&self, flown: i64) -> bool {
        if self.closed {
            return self.is_done() && (self.escrow, self.parts()) == (0, [0; 3]);
        }
        let held = self.reserved.checked_sub(flown);
        let unpaid = held.and_then(|units| units.checked_add(self.open));
        let whole = self.open >= 0 && (0..=self.reserved).contains(&flown);
        whole
            && self
                .parts()
                .iter()
                .all(|part| (0..=self.escrow).contains(part))
            && (self.is_done() || self.reward >= 1)
            && unpaid.and_then(|units| units.checked_mul(self.reward)) == Some(self.escrow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::requests::{lots::Payee, Poster};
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

    #[test]
    fn coins_never_go_in_and_out_in_one_week() {
        let mut both = 0;
        // Every mix of 12 numbers of units, 12 rewards, 30 least rewards, 41 purses and 5 rises.
        for week in 0..12 * 12 * 30 * 41 * 5 {
            let [open, reward, least] = [week % 12, week / 12 % 12, week / 144 % 30].map(|n| n + 1);
            let (coins, rise) = (week / 4_320 % 41, week / 177_120);
            let topped = top_up(open, reward, least, coins);
            if topped.open == 0 {
                continue;
            }
            let next = topped.risen_to(topped.reward + rise, coins);
            let case = (open, reward, least, coins, rise, next);
            let paid = next.open * next.reward - open * reward;
            assert_eq!(paid, next.pay_in - next.back, "{case:?}");
            assert!(next.pay_in == 0 || next.back == 0, "{case:?}");
            assert!(
                (0..=coins).contains(&next.pay_in) && next.back >= 0,
                "{case:?}"
            );
            assert!(next.reward >= topped.reward, "{case:?}");
            both += i32::from(topped.back > 0 && next.reward > topped.reward);
        }
        assert!(both > 0, "a week with coins left over and a rise");
    }

    #[test]
    fn a_rise_uses_what_the_least_reward_left_over() {
        let risen = |coins, rise: i64| {
            let next = top_up(10, 10, 16, coins).risen_to(16 + rise, coins);
            (next.reward, next.open, next.pay_in, next.back)
        };
        assert_eq!(risen(10, 0), (16, 6, 0, 4));
        assert_eq!(risen(10, 1), (17, 6, 2, 0));
        assert_eq!(risen(10, 5), (18, 6, 8, 0), "14 coins for 6 units");
        assert_eq!(risen(1, 1), (16, 6, 0, 4), "5 coins for 6 units");
        assert_eq!(risen(2, 1), (17, 6, 2, 0));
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
        let of_a_site =
            |payer: i32| move |q: &mut Request| (q.poster, q.payer) = (Poster::Site(2), payer);
        let mut site = board(of_a_site(-1));
        site.forfeit_to_poster(0, 10);
        assert!(
            loads(&site),
            "the bond of a lot it waits for is its builder's"
        );
        assert!(
            !loads(&board(of_a_site(5))),
            "the builder pays, and no house"
        );
        assert!(!loads(&board(|q| q.open = 0)), "filled with coins left");
    }

    #[test]
    fn the_parts_are_within_the_account() {
        for (part, sound) in [
            (0, true),
            (150, true),
            (200, true),
            (201, false),
            (-1, false),
        ] {
            assert_eq!(loads(&board(|q| q.purse_part = part)), sound, "{part}");
            assert_eq!(loads(&board(|q| q.chest_part = part)), sound, "{part}");
        }
        let both = |q: &mut Request| (q.purse_part, q.chest_part) = (150, 51);
        assert!(!loads(&board(both)), "201 of 200");
        let ended = |q: &mut Request| (q.open, q.escrow, q.purse_part, q.closed) = (0, 0, 1, true);
        assert!(!loads(&board(ended)));
    }

    #[test]
    fn a_forfeited_bond_goes_to_all_payers() {
        let owed = |[part, chest]: [i64; 2], payer: i32| {
            let mut board = board(|q| (q.purse_part, q.chest_part, q.payer) = (part, chest, payer));
            board.forfeit_to_poster(0, 10);
            assert!(loads(&board));
            let coins = board.owed().iter().map(|owed| (owed.to, owed.coins));
            coins.collect::<Vec<_>>()
        };
        let poster = Poster::Town(3);
        let to = |payer: i32| Payee::Poster { poster, payer };
        assert_eq!(owed([150, 0], 5), [(to(-1), 8), (to(5), 2)]);
        assert_eq!(owed([200, 0], -1), [(to(-1), 10)]);
        assert_eq!(owed([0, 0], 5), [(to(5), 10)]);
        let three = [(to(-1), 5), (Payee::Chest, 2), (to(5), 3)];
        assert_eq!(owed([100, 40], 5), three);
        let account = |payer| poster.account(payer, |_| unreachable!("a town"));
        assert_eq!(account(-1), Account::Households(3));
        assert_eq!(account(5), Account::Noble(5));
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
