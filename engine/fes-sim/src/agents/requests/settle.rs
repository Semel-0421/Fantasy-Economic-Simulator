//! Settling the board with the world: the weekly sweep (deadline refunds, filled entries leaving),
//! withdrawal when a facility closes, is seized, changes hands or its use, and delivery into a
//! facility's input store.
use super::purse::note_spent;
use super::{
    Flight, Payee, PlayerRequestSettled, PlayerRequestStatus, Poster, Refund, Request,
    RequestBoard, RequestExpired, RequestFilled,
};
use crate::agents::buildings::BuildingState;
use crate::agents::input_store::{InputLot, InputStore};
use crate::agents::local_rule::LocalRule;
use crate::agents::sites::orders::receive;
use crate::agents::FacilityTable;
use crate::context::{Services, SimContext};
use crate::economy::markets::{consign_sovereign, is_sovereign, InventoryBasis, LotMark};
use crate::economy::treasure::{keep, Holder, Treasure};
use crate::economy::MarketStore;
use crate::events::EventBus;
use crate::stats::{transfer_from_buffer, Account, Record, TransferKind};
use crate::world::WorldState;
use crate::SimClock;

/// `Poster::account` by the world.
pub(crate) fn poster_account(world: &WorldState, poster: Poster, payer: i32) -> Account {
    poster.account(payer, |site| world.get::<BuildingState>().builder(site))
}

/// Pay out coins that have already been detached from the board under its account.
pub(crate) fn pay_detached(
    world: &mut WorldState,
    payer: Account,
    payee: Account,
    mut amount: i64,
    kind: TransferKind,
) {
    if amount <= 0 {
        return;
    }
    let turn = world.get::<SimClock>().turn;
    transfer_from_buffer(
        world,
        Record {
            payer,
            payee,
            amount,
            kind,
            turn,
        },
        &mut amount,
    );
}

/// Pays coins that left the account of `q` to who brought the goods, less the luxury tax; what the
/// seller got. `q` is the entry as it stood before they left.
pub(crate) fn pay_seller(
    world: &mut WorldState,
    services: &Services,
    q: &Request,
    seller: Account,
    coins: i64,
) -> i64 {
    let escrow = Account::RequestEscrow(super::request_id(q.poster, q.good));
    let (tax, state) = q.luxury_tax(world, services, coins);
    let rest = coins - tax;
    pay_detached(world, escrow, state, tax, TransferKind::Tax);
    pay_detached(world, escrow, seller, rest, q.poster.pays_as());
    rest
}

/// Pays coins of an entry back to those who paid them in, each by its part. A house sets the coins
/// of its site aside again.
pub(super) fn refund(world: &mut WorldState, r: &Refund) {
    let escrow = Account::RequestEscrow(super::request_id(r.poster, r.good));
    let homes = (Account::Households(r.node), r.purse_part);
    let chest = (Account::PoorChest(r.node), r.chest_part);
    let rest = (
        poster_account(world, r.poster, r.payer),
        r.coins - r.purse_part - r.chest_part,
    );
    for (payer, coins) in [homes, chest] {
        note_spent(world, payer, -coins);
    }
    if let (Poster::Site(_), Account::Noble(house)) = (r.poster, rest.0) {
        world.get_mut::<LocalRule>().set_aside[house as usize] += rest.1;
    }
    for (payee, coins) in [homes, chest, rest] {
        pay_detached(world, escrow, payee, coins, TransferKind::Withdraw);
    }
}

pub(super) fn pay_back(
    world: &mut WorldState,
    events: &mut EventBus,
    turn: i32,
    refunds: Vec<Refund>,
) {
    refunds.iter().for_each(|r| refund(world, r));
    announce_refunds(events, turn, refunds);
    pay_owed(world);
}

/// Pays the bond coins the board owes: back to the groups, or forfeited to the posters.
pub fn pay_owed(world: &mut WorldState) {
    for owed in world.get_mut::<RequestBoard>().take_owed() {
        let payee = match owed.to {
            Payee::Group(g) => Account::Merchant(g),
            Payee::Player(c) => Account::Player(c),
            Payee::Poster { poster, payer } => poster_account(world, poster, payer),
            Payee::Chest => {
                let home = world.household_account_node(owed.node);
                world.get_mut::<BuildingState>().chest_given[home as usize] += owed.coins;
                Account::PoorChest(home)
            }
        };
        pay_detached(
            world,
            Account::request_pending(owed.node),
            payee,
            owed.coins,
            TransferKind::Withdraw,
        );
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
        if let Some((lot, status)) = r.player_lot {
            let forfeited = if status == PlayerRequestStatus::Expired {
                lot.bond
            } else {
                0
            };
            events.publish(PlayerRequestSettled {
                request: super::request_id(r.poster, r.good),
                node: r.node,
                good: r.good,
                currency: lot.source.max(0),
                units: lot.units,
                gross: 0,
                tax: 0,
                returned: lot.bond - forfeited,
                forfeited,
                turn,
                status,
            });
        }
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
    withdraw(world, events, turn, Poster::Facility(f as i32));
}

/// Every order of the poster ends, and its coins come back.
pub(crate) fn withdraw(world: &mut WorldState, events: &mut EventBus, turn: i32, poster: Poster) {
    let refunds = world.get_mut::<RequestBoard>().withdraw(poster);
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
    /// Coins paid out of the escrow; the caller hands them on (`pay_seller`).
    pub coins: i64,
    /// Units the poster could not take (a full input store); the caller keeps them.
    pub overflow: i64,
}

/// Delivers `qty` units of request `r`: the goods go to the poster (a facility's input store, a
/// site; a town's goods go to its market's stock, treasure to what its households keep) and the
/// escrow pays out. The caller pays `coins` on by `pay_seller`. Units a full store refuses are not
/// taken from the request: they stay open and `overflow` tells the caller to keep them.
pub fn deliver_to_poster(world: &mut WorldState, r: usize, qty: i64) -> Delivery {
    deliver_lots(world, r, qty, |_, units| vec![(units, None)])
}

/// `deliver_to_poster` of the units and seals that `take` gets for what the poster has room for.
pub(super) fn deliver_lots(
    world: &mut WorldState,
    r: usize,
    qty: i64,
    take: impl FnOnce(&mut WorldState, i64) -> Vec<(i64, Option<LotMark>)>,
) -> Delivery {
    let Some(q) = world.get::<RequestBoard>().get(r).copied() else {
        return Delivery::default();
    };
    let want = qty.max(0).min(q.outstanding());
    if want == 0 || q.closed {
        return Delivery::default();
    }
    let units = want.min(room(world, &q, q.good));
    let coins = world.get_mut::<RequestBoard>().deliver(r, units);
    let mut left = (coins > 0).then_some(InventoryBasis {
        book: coins,
        group: None,
        tax: None,
    });
    let mut open = units;
    for (part, mark) in take(world, units) {
        let basis = left.as_mut().map(|left| {
            let cost = left.allocate_quantity(part, open);
            left.subtract(cost);
            cost
        });
        open -= part;
        let lot = InputLot {
            mark,
            ..InputLot::new(part, basis)
        };
        hand_over(world, &q, q.good, lot);
    }
    assert_eq!(open, 0);
    Delivery {
        units,
        coins,
        overflow: want - units,
    }
}

/// The units of `good`, in any grade the entry takes, that its poster has room for.
pub(super) fn room(world: &WorldState, q: &Request, good: i32) -> i64 {
    match q.poster {
        Poster::Facility(f) => world.get::<InputStore>().room_under(f as usize, q.good),
        Poster::Town(_) if world.get::<Treasure>().has(good) => q.outstanding(),
        Poster::Town(node) => {
            let markets = world.get::<MarketStore>();
            let cell = markets.try_find_cell(node as usize, good);
            cell.map_or(0, |cell| i64::from(markets.consign_room(cell)))
        }
        // It orders no more than it lacks, and buys nothing that is on order.
        Poster::Site(_) => q.outstanding(),
    }
}

/// Puts units its poster has `room` for where it keeps them. What a facility paid is its cost.
pub(super) fn hand_over(world: &mut WorldState, q: &Request, good: i32, lot: InputLot) {
    let units = lot.units;
    if units <= 0 {
        return;
    }
    match q.poster {
        Poster::Facility(f) => {
            let store = world.get_mut::<InputStore>();
            let spill = store.add_lot_under(f as usize, (q.good, good), lot);
            assert_eq!(spill, 0);
        }
        Poster::Town(node) if world.get::<Treasure>().has(good) => {
            keep(world, Holder::Households(node), good, units);
        }
        Poster::Town(node) => {
            let owner = Account::Households(world.household_account_node(node));
            let markets = world.get_mut::<MarketStore>();
            let cell = markets.try_find_cell(node as usize, good);
            let cell = cell.expect("the place has room for the good");
            let old = markets.titled_to(cell, owner);
            assert!(markets.consign_owned(cell, owner, units as i32));
            markets.seal_last(cell, lot.mark);
            world.loss_evidence.consign_bought(cell, old, units);
        }
        Poster::Site(site) => assert_eq!(receive(world, site, good, units), units),
    }
}

/// Puts `units` of a landed flight into the consignment of `cell` at `node`; none where the market
/// does not admit a sovereign owner.
fn consign_landed(
    ctx: &mut SimContext,
    flight: &mut Flight,
    (node, cell): (i32, usize),
    owner: Account,
    (units, turn): (i32, i32),
) {
    let markets = ctx.world.get_mut::<MarketStore>();
    let (old, price) = (markets.titled_to(cell, owner), markets.price[cell]);
    let basis = flight
        .basis
        .map(|cost| cost.allocate_quantity(i64::from(units), flight.qty));
    let has_landed = match basis {
        _ if is_sovereign(owner) => consign_sovereign(ctx, cell, owner, units, price),
        Some(basis) => markets.consign_owned_with_basis(cell, owner, units, basis),
        None => markets.consign_owned(cell, owner, units),
    };
    assert!(has_landed || is_sovereign(owner));
    if !has_landed {
        return;
    }
    let world = &mut ctx.world;
    let markets = world.get_mut::<MarketStore>();
    markets.seal_last(cell, flight.mark);
    if matches!(owner, Account::Households(_)) {
        let evidence = &mut world.loss_evidence;
        evidence.consign_bought(cell, old, i64::from(units));
    }
    world
        .freight_evidence
        .record(turn, flight.source, node, flight.good, i64::from(units));
    flight.unload(i64::from(units));
}

/// Puts a landed flight where its poster keeps it, if that is no shelf: the node and the units.
fn take_in(world: &mut WorldState, flight: &Flight) -> (i32, i64) {
    let (node, good, qty) = (flight.node, flight.good, flight.qty);
    match flight.poster {
        Poster::Facility(f) if (f as usize) < world.get::<FacilityTable>().count() => {
            let node = world.get::<FacilityTable>().node[f as usize];
            let lot = InputLot {
                units: qty,
                basis: flight.basis,
                regional: flight.regional,
                mark: flight.mark,
            };
            let store = world.get_mut::<InputStore>();
            (
                node,
                qty - store.add_lot_under(f as usize, (good, good), lot),
            )
        }
        Poster::Site(site) => (node, receive(world, site, good, qty)),
        Poster::Town(town) if world.get::<Treasure>().has(good) => {
            keep(world, Holder::Households(town), good, qty);
            (node, qty)
        }
        Poster::Facility(_) | Poster::Town(_) => (node, 0),
    }
}

/// Lands the flights due by `turn` (aggregate fills, spec 6.5). The escrow paid for the units when
/// they set off, so nothing is paid here. The goods go to the poster as a delivery would: a
/// facility's input store, a site, the treasure or the market stock of a town, also when the request was closed on the
/// way (the poster paid for them). What the poster cannot take, and all of it when the site is gone,
/// goes into the market of its node, or back into the source market when the node has no cell for
/// the good: no goods vanish.
pub fn land_flights(ctx: &mut SimContext, turn: i32) {
    let world = &mut ctx.world;
    world.freight_evidence.observe_week(turn);
    for mut flight in world.get_mut::<RequestBoard>().take_arrived(turn) {
        let world = &mut ctx.world;
        let (node, units) = take_in(world, &flight);
        world
            .freight_evidence
            .record(turn, flight.source, node, flight.good, units);
        flight.unload(units);
        let owner = match flight.poster {
            Poster::Town(n) => Account::Households(world.household_account_node(n)),
            _ => poster_account(world, flight.poster, -1),
        };
        let places = [flight.node, flight.source];
        for node in places {
            if flight.qty == 0 {
                break;
            }
            let markets = ctx.world.get::<MarketStore>();
            let Some(cell) = markets.try_find_cell(node as usize, flight.good) else {
                continue;
            };
            let units = flight.qty.min(i64::from(markets.consign_room(cell))) as i32;
            if units > 0 {
                consign_landed(ctx, &mut flight, (node, cell), owner, (units, turn));
            }
        }
        if flight.qty > 0 {
            ctx.world
                .get_mut::<RequestBoard>()
                .hold_undelivered(flight, turn);
        }
    }
}
