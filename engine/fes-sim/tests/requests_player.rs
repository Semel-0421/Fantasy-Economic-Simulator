//! The player's board (economy-flow spec 6.6): taking a lot with a bond, delivering at the
//! poster's node, losing the bond when late, the opt-in command and the stable request id.
use crate::common;
use crate::walk::{traveller, Traveller};

use common::land::{node, EAST};
use common::{build_sample, continent_count, continent_money, quiet_merchants};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::facilities::{FacilityTable, OWNER_PLAYER};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::player::PLAYER_GROUP;
use fes_sim::agents::requests::{request_id, NewRequest, Poster, RequestBoard};
use fes_sim::agents::InputStore;
use fes_sim::commands::journey::PlannedJourney;
use fes_sim::commands::requests::SetFacilityRequests;
use fes_sim::economy::{markets::InventoryBasis, MarketStore};
use fes_sim::stats::{Account, PlayerSaleCost};
use fes_sim::testing::requests::post_funded;
use fes_sim::world::{Criterion, NodeTable};
use fes_sim::{views, Command, CommandResult, PlayerCommand, Simulation};

pub(crate) const UNITS: i64 = 12;
/// Above the least reward, so the weekly step leaves it.
const REWARD: i64 = 40_000;
const PURSE: i64 = 1_000_000;
const NO_DIVIDENDS: &str = "facility.dividend_permille,0";

pub(crate) struct Scene {
    pub(crate) money0: Vec<i64>,
    pub(crate) sim: Simulation,
    pub(crate) f: usize,
    pub(crate) node: i32,
    pub(crate) good: i32,
}

fn one_input_facility(sim: &Simulation) -> (usize, i32) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let markets = sim.world().get::<MarketStore>();
    for f in 0..facilities.count() {
        let def = &db.facilities[facilities.def_index[f] as usize];
        let recipe = &db.recipes[def.method(db.era()).recipe];
        if def.state_owned || recipe.inputs.len() != 1 || !recipe.aids.is_empty() {
            continue;
        }
        let good = recipe.inputs[0].good.0;
        if markets
            .try_find_cell(facilities.node[f] as usize, good)
            .is_some()
        {
            return (f, good);
        }
    }
    panic!("no facility with one input");
}

fn request(poster: Poster, node: i32, good: i32, quantity: i64, deadline: i32) -> NewRequest {
    NewRequest {
        poster,
        node,
        good,
        min_grade: fes_core::GoodId(good).grade(),
        quantity,
        reward: REWARD,
        posted: 0,
        deadline,
    }
}

/// A world with one request at facility `f` (after a one-unit town request when `filler`, which
/// is already filled and leaves at the first sweep); the player stands at its node with coins and
/// `have` units of the good in the cart. No merchant interferes.
pub(crate) fn scene(have: i32, filler: bool) -> Scene {
    let mut sim = build_sample(&[NO_DIVIDENDS]);
    quiet_merchants(&mut sim);
    let (f, good) = one_input_facility(&sim);
    let node = sim.world().get::<FacilityTable>().node[f];
    let turn = sim.context().turn();
    let continent = sim.context().services.get::<NodeTable>().continent[node as usize] as usize;
    let w = &mut sim.context_mut().world;
    let store = w.get_mut::<InputStore>();
    let held: Vec<(i32, i64)> = store.slots(f).iter().map(|s| (s.good, s.qty)).collect();
    for (g, q) in held {
        store.take(f, g, q);
    }
    // The facility hands the player's coins over.
    w.get_mut::<FacilityTable>().cash[f] = 1_000_000_000 - PURSE;
    if filler {
        let town = request(Poster::Town(node), node, good, 1, turn + 100);
        let r = post_funded(w, town, Account::Noble(node));
        w.get_mut::<RequestBoard>().deliver(r, 1);
    }
    let poster = Poster::Facility(f as i32);
    let paid = [(Account::Facility(f as i32), REWARD * UNITS)];
    let new = request(poster, node, good, UNITS, turn + 8);
    open_entry(w, new, &paid).expect("a paid entry");
    let p = w.get_mut::<PlayerState>();
    p.node = node;
    p.travel_destination = -1;
    p.coins[continent] += PURSE;
    let cargo = w.get_mut::<CargoTable>();
    cargo.clear(PLAYER_CART);
    cargo.change(PLAYER_CART, good, have);
    let money0 = money(&sim);
    Scene {
        money0,
        sim,
        f,
        node,
        good,
    }
}

fn money(sim: &Simulation) -> Vec<i64> {
    (0..continent_count(sim))
        .map(|c| continent_money(sim, c))
        .collect()
}

/// The coins of every continent are what they were when the scene was set up.
fn assert_money(s: &Scene, what: &str) {
    assert_eq!(s.money0, money(&s.sim), "{what}");
}

fn coins(s: &Scene) -> i64 {
    let c = s.sim.context().services.get::<NodeTable>().continent[s.node as usize] as usize;
    s.sim.world().get::<PlayerState>().coins[c]
}

fn id(s: &Scene) -> i32 {
    request_id(Poster::Facility(s.f as i32), s.good)
}

fn take(s: &mut Scene, quantity: i64) {
    let cmd = PlayerCommand::TakeRequest {
        request: id(s),
        quantity,
    };
    s.sim.queue(cmd.into_command());
}

fn bond() -> i64 {
    RequestBoard::bond_for(100, REWARD, UNITS)
}

#[test]
fn player_takes_and_delivers_a_request() {
    let mut s = scene(UNITS as i32, false);
    let continent = s.sim.context().services.get::<NodeTable>().continent[s.node as usize];
    let cargo = s.sim.context_mut().world.get_mut::<CargoTable>();
    cargo.clear(PLAYER_CART);
    cargo.add_with_basis(
        PLAYER_CART,
        s.good,
        3,
        Some(InventoryBasis {
            book: 17,
            group: None,
            tax: None,
        }),
    );
    cargo.change(PLAYER_CART, s.good, UNITS as i32 - 3);
    let coins0 = coins(&s);
    take(&mut s, UNITS);
    s.sim.step().expect("step");
    // Taken at the start of the week, delivered by the weekly board step: the store has the
    // goods, the escrow paid the player, the bond came back and the entry left the board.
    assert_eq!(s.sim.world().get::<InputStore>().held(s.f, s.good), UNITS);
    assert_eq!(coins(&s), coins0 + REWARD * UNITS);
    let lots = s.sim.world().get::<InputStore>().lots(s.f, s.good);
    assert_eq!(lots[0].basis.unwrap().book, REWARD * UNITS);
    let journal = &s.sim.world().journal;
    let sale_index = journal
        .goods()
        .iter()
        .position(|sale| sale.seller == Account::Player(continent) && sale.good == s.good)
        .unwrap();
    assert_eq!(
        journal.player_sale_costs()[&sale_index],
        [
            PlayerSaleCost {
                units: 3,
                valuation: None
            },
            PlayerSaleCost {
                units: UNITS - 3,
                valuation: None
            },
        ]
    );
    let cart = s.sim.world().get::<CargoTable>();
    assert_eq!(cart.quantity_of(PLAYER_CART, s.good), 0);
    let board = s.sim.world().get::<RequestBoard>();
    assert!(board.player_lot().is_none());
    assert_eq!(board.bond_coins(), 0);
    assert!(board.requests().iter().all(|q| q.reserved == 0));
    assert_money(&s, "after the delivery");
}

#[test]
fn taking_holds_the_bond_and_the_lot_shows_in_the_view() {
    let mut s = scene(0, false);
    let coins0 = coins(&s);
    take(&mut s, UNITS);
    s.sim.step().expect("step");
    let board = s.sim.world().get::<RequestBoard>();
    let lot = *board.player_lot().expect("the lot");
    assert_eq!((lot.units, lot.bond), (UNITS, bond()));
    assert_eq!(coins(&s), coins0 - bond());
    let view = views::requests(s.sim.context());
    let held = view.lot.expect("the lot view");
    assert_eq!(
        (held.id, held.good, held.quantity, held.reward, held.bond),
        (id(&s), s.good, UNITS, REWARD, bond())
    );
    let reserved = board.requests()[lot.request];
    assert_eq!(reserved.reserved, UNITS);
    assert_money(&s, "lot held");
}

#[test]
fn the_view_lists_requests_in_reach_with_distance() {
    let s = scene(0, false);
    let view = views::requests(s.sim.context());
    let r = view
        .requests
        .iter()
        .find(|r| r.id == id(&s))
        .expect("listed");
    assert_eq!(
        (r.node, r.good, r.open, r.reward),
        (s.node, s.good, UNITS, REWARD)
    );
    assert_eq!((r.turns_away, r.poster_kind), (0, 0));
}

#[test]
fn own_facility_requests_are_not_listed() {
    let mut s = scene(0, false);
    assert!(views::requests(s.sim.context())
        .requests
        .iter()
        .any(|r| r.id == id(&s)));
    s.sim.context_mut().world.get_mut::<FacilityTable>().owner[s.f] = OWNER_PLAYER;
    assert!(views::requests(s.sim.context())
        .requests
        .iter()
        .all(|r| r.id != id(&s)));
}

#[test]
fn player_late_loses_bond() {
    let mut s = scene(0, false);
    let coins0 = coins(&s);
    take(&mut s, UNITS);
    s.sim.step().expect("step");
    assert_eq!(coins(&s), coins0 - bond());

    // The deadline comes with the player's goods still on the road.
    let turn = s.sim.context().turn();
    let r = s.sim.world().get::<RequestBoard>().find_id(id(&s)).unwrap();
    let board = s.sim.context_mut().world.get_mut::<RequestBoard>();
    board.set_deadline(r, turn);
    s.sim.step().expect("step");
    let board = s.sim.world().get::<RequestBoard>();
    assert!(board.player_lot().is_none(), "the lot ended");
    assert_eq!(board.bond_coins(), 0);
    assert_eq!(coins(&s), coins0 - bond(), "the bond is lost");
    // Other production purchases occur in the same week; isolate the board's two refund legs.
    use fes_sim::stats::{Account, TransferKind};
    let refunds: i64 = s
        .sim
        .world()
        .journal
        .records()
        .iter()
        .filter(|r| {
            r.turn == turn
                && matches!(r.payer, Account::RequestEscrow(_))
                && r.payee == Account::Facility(s.f as i32)
                && r.kind == TransferKind::Withdraw
        })
        .map(|r| r.amount)
        .sum();
    assert_eq!(refunds, REWARD * UNITS + bond());
    assert_money(&s, "after the deadline");
}

#[test]
fn a_taken_request_keeps_its_id_through_compaction() {
    let mut s = scene(0, true);
    let mine = id(&s);
    assert_eq!(s.sim.world().get::<RequestBoard>().find_id(mine), Some(1));
    take(&mut s, UNITS);
    s.sim.step().expect("step");
    let board = s.sim.world().get::<RequestBoard>();
    // The filled entry before it was swept: the index shifted, the id and the lot held.
    assert_eq!(board.find_id(mine), Some(0));
    assert_eq!(board.player_lot().map(|l| l.request), Some(0));
    let lot = views::requests(s.sim.context()).lot.expect("the lot view");
    assert_eq!(lot.id, mine);
}

#[test]
fn take_rejections() {
    let mut s = scene(0, false);
    let check = |s: &Scene, quantity: i64, request: i32| {
        let cmd = PlayerCommand::TakeRequest { request, quantity }.into_command();
        match cmd.validate(s.sim.context()) {
            CommandResult::Ok => None,
            CommandResult::Error(e) => Some(e),
            CommandResult::Rejected(r) => Some(r.text),
        }
    };
    assert_eq!(check(&s, UNITS, id(&s)), None);
    assert!(check(&s, UNITS + 1, id(&s)).is_some(), "more than is open");
    assert!(check(&s, 0, id(&s)).is_some(), "nothing");
    assert!(check(&s, 1, id(&s) + 1).is_some(), "unknown id");
    let c = s.sim.context().services.get::<NodeTable>().continent[s.node as usize] as usize;
    let saved = coins(&s);
    s.sim.context_mut().world.get_mut::<PlayerState>().coins[c] = 0;
    assert!(check(&s, UNITS, id(&s)).is_some(), "no coins for the bond");
    s.sim.context_mut().world.get_mut::<PlayerState>().coins[c] = saved;
    take(&mut s, UNITS - 2);
    s.sim.step().expect("step");
    assert!(check(&s, 1, id(&s)).is_some(), "one lot at a time");
}

#[test]
fn facility_opt_in_command() {
    let mut s = scene(0, false);
    let f = s.f as i32;
    let on = SetFacilityRequests {
        facility: f,
        on: true,
    };
    assert!(matches!(
        on.validate(s.sim.context()),
        CommandResult::Error(_)
    ));
    s.sim.context_mut().world.get_mut::<FacilityTable>().owner[s.f] = OWNER_PLAYER;
    assert_eq!(on.validate(s.sim.context()), CommandResult::Ok);
    let set = |on| PlayerCommand::SetFacilityRequests { facility: f, on }.into_command();
    s.sim.queue(set(true));
    s.sim.step().expect("step");
    assert!(s.sim.world().get::<RequestBoard>().is_opted_in(f));
    let view = views::requests(s.sim.context());
    assert!(view.facilities.iter().any(|p| p.facility == f && p.on));
    s.sim.queue(set(false));
    s.sim.step().expect("step");
    assert!(!s.sim.world().get::<RequestBoard>().is_opted_in(f));
}

/// The player gone from the town of `traveller`: in transit on a planned trip, and on a bare tile
/// after a walk.
fn gone() -> [Traveller; 2] {
    let (mut trip, mut walk) = (traveller(&[]), traveller(&[]));
    let order = PlannedJourney {
        destination: node(&trip.sim, EAST),
        way: Criterion::Time,
        order: Criterion::ALL,
        guards: false,
        insurance: false,
    };
    assert_eq!(order.validate(trip.sim.context()), CommandResult::Ok);
    order.apply(trip.sim.context_mut());
    let next = walk.row(1, [2]);
    walk.go(&next);
    [trip, walk]
}

#[test]
fn the_town_behind_the_player_offers_no_request() {
    // The town posts two requests; the player holds a lot of the first and owns a facility.
    let post = |sim: &mut Simulation| {
        let town = sim.world().get::<PlayerState>().node;
        let world = &mut sim.context_mut().world;
        let facilities = world.get_mut::<FacilityTable>();
        let own = (0..facilities.count()).find(|&f| facilities.level[f] > 0);
        facilities.owner[own.unwrap()] = OWNER_PLAYER;
        let first = world.get::<RequestBoard>().len();
        for good in [2, 5] {
            let new = request(Poster::Town(town), town, good, UNITS, 6);
            post_funded(world, new, Account::Noble(town));
        }
        let board = world.get_mut::<RequestBoard>();
        assert!(board.take_lot(first, PLAYER_GROUP, 5, 15, 0));
        views::requests(sim.context())
    };
    let there = post(&mut traveller(&[]).sim);
    assert!(!there.on_the_road && !there.requests.is_empty());
    assert!(there.lot.is_some() && !there.facilities.is_empty());
    for mut away in gone() {
        let seen = post(&mut away.sim);
        assert!(seen.on_the_road);
        assert_eq!(seen.requests, []);
        assert_eq!(
            (seen.lot, seen.facilities),
            (there.lot, there.facilities.clone())
        );
    }
}
