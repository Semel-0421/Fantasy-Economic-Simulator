//! Aggregate regions fill requests by flow (economy-flow spec 6.5): units leave the source
//! market's real stock, the escrow pays the source, the rest of the reward stays with the flow,
//! the goods arrive after the road travel time, all within the region's pooled capacity.
use crate::common;

use common::{continent_count, continent_money, sample_config};
use fes_sim::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::groups::{KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::{NewRequest, Poster, RequestBoard};
use fes_sim::agents::{
    AgentTable, CargoTable, ContractTable, FacilityTable, GroupTable, InputStore,
};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::world::{NodeTable, RoadDistances};
use fes_sim::Simulation;

const MERCHANT_HOLDER_BASE: i32 = 2 << 28;
/// Groups that carry little, so the pooled capacity binds before the poster's room does.
const SMALL: [&str; 5] = [
    "merchants.continent.max_weight,20",
    "merchants.nation.max_weight,20",
    "merchants.region.max_weight,20",
    "merchants.city.max_weight,20",
    "merchants.village.max_weight,20",
];

pub(crate) struct Scene {
    pub(crate) sim: Simulation,
    pub(crate) f: usize,
    pub(crate) good: i32,
    pub(crate) source: i32,
    /// Road turns from the source to the poster.
    pub(crate) turns: i32,
    pub(crate) money0: Vec<i64>,
}

fn find_one_input_facility(sim: &Simulation) -> (usize, i32) {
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

fn money(sim: &Simulation) -> Vec<i64> {
    (0..continent_count(sim))
        .map(|c| continent_money(sim, c))
        .collect()
}

fn find_source_market(sim: &Simulation, node: i32, good: i32, min_turns: i32) -> (i32, i32) {
    let roads = sim.context().services.get::<RoadDistances>();
    let continent = sim.context().services.get::<NodeTable>().continent.clone();
    roads
        .within(node, 3)
        .iter()
        .copied()
        .find(|&(n, t)| {
            t >= min_turns
                && continent[n as usize] == continent[node as usize]
                && sim
                    .world()
                    .get::<MarketStore>()
                    .try_find_cell(n as usize, good)
                    .is_some()
        })
        .expect("a market of the good within reach")
}

fn stock_source_market(sim: &mut Simulation, source: i32, cell: usize, stock: i32) {
    let seller = fes_sim::stats::Account::Households(
        fes_sim::stats::Account::Households(source).node(sim.world()),
    );
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    for c in 0..markets.cell_count() {
        for lot in markets.quote_owned(c, fes_sim::stats::Account::Genesis, i32::MAX) {
            markets.withdraw_owned(c, lot.owner, lot.units);
        }
    }
    if stock > 0 {
        assert!(markets.consign_owned(cell, seller, stock));
    }
}

/// Only the poster works, so no producer adds stock to the source during the step.
fn idle_other_facilities(sim: &mut Simulation, f: usize) {
    let level = &mut sim.context_mut().world.get_mut::<FacilityTable>().level;
    for (g, l) in level.iter_mut().enumerate() {
        if g != f {
            *l = 0;
        }
    }
}

fn empty_input_store(sim: &mut Simulation, f: usize) {
    let store = sim.context_mut().world.get_mut::<InputStore>();
    let held: Vec<(i32, i64)> = store.slots(f).iter().map(|s| (s.good, s.qty)).collect();
    for (g, q) in held {
        store.take(f, g, q);
    }
}

fn idle_automated_groups(sim: &mut Simulation, groups: usize, source: i32) {
    let agents = sim.world().get::<AgentTable>();
    let idle: Vec<_> = (0..agents.count())
        .filter(|&a| agents.mode[a] == MODE_AUTOMATED)
        .take(groups)
        .collect();
    assert_eq!(idle.len(), groups, "enough automated groups");
    idle_groups(sim, &idle, source);
}

/// Every node aggregate; a request for `quantity` units at a facility; `groups` identical idle
/// groups at a source market `min_turns`..3 road turns away that stocks `stock` units of the good.
pub(crate) fn scene(
    extra: &[&str],
    quantity: i64,
    stock: i32,
    groups: usize,
    min_turns: i32,
) -> Scene {
    let mut config = vec!["facility.dividend_permille,0", "lod.mode,2"];
    config.extend_from_slice(extra);
    let mut sim = common::build(&sample_config(&config), 42);
    common::open_guilds(&mut sim);
    let (f, good) = find_one_input_facility(&sim);
    let node = sim.world().get::<FacilityTable>().node[f];
    let (source, turns) = find_source_market(&sim, node, good, min_turns);
    let cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(source as usize, good)
        .unwrap();
    stock_source_market(&mut sim, source, cell, stock);
    idle_other_facilities(&mut sim, f);
    let price = i64::from(sim.world().get::<MarketStore>().price[cell]);
    empty_input_store(&mut sim, f);
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = 100_000_000_000;
    if groups > 0 {
        idle_automated_groups(&mut sim, groups, source);
    }
    let turn = sim.context().turn();
    let reward = price * 4;
    let new = NewRequest {
        poster: Poster::Facility(f as i32),
        node,
        good,
        min_grade: fes_core::GoodId(good).grade(),
        quantity,
        reward,
        posted: turn - 1,
        deadline: turn + 12,
    };
    let paid = [(Account::Facility(f as i32), reward * quantity)];
    if quantity > 0 {
        let ctx = sim.context_mut();
        open_entry(&mut ctx.world, &ctx.services, new, &paid).expect("a paid entry");
    }
    let money0 = money(&sim);
    Scene {
        sim,
        f,
        good,
        source,
        turns,
        money0,
    }
}

fn board(s: &Scene) -> &RequestBoard {
    s.sim.world().get::<RequestBoard>()
}

fn held(s: &Scene) -> i64 {
    s.sim.world().get::<InputStore>().held(s.f, s.good)
}

fn step(s: &mut Scene) {
    s.sim.step().expect("step");
}

fn assert_money(s: &Scene, what: &str) {
    assert_eq!(s.money0, money(&s.sim), "{what}");
}

pub(crate) fn in_flight(s: &Scene) -> i64 {
    mine(s).iter().map(|fl| fl.qty).sum()
}

#[test]
fn aggregate_fill_takes_real_stock() {
    let mut s = scene(&[], 20, 6, 1, 1);
    step(&mut s);
    let sent = in_flight(&s);
    assert!(sent > 0, "the flow filled part of the request");
    assert!(sent <= 6, "no more than the source holds: {sent}");
    assert_eq!(sent, 6, "the whole stock went, the request wants more");
    let q = board(&s).requests()[0];
    assert_eq!(q.reserved, sent, "reserved so nobody fills them twice");
    let fl = mine(&s)[0];
    assert_eq!(
        fl.paid,
        q.reward * fl.qty,
        "the escrow paid the units that left"
    );
    assert_eq!(
        q.escrow,
        q.reward * q.open,
        "escrow of the open units stays"
    );
    let cell = s
        .sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(s.source as usize, s.good)
        .unwrap();
    assert_eq!(s.sim.world().get::<MarketStore>().owned_units(cell), 0);
    assert_money(&s, "after departure");
}

#[test]
fn aggregate_fill_sends_nothing_to_a_store_full_of_another_grade() {
    let mut s = scene(&[], 20, 6, 1, 1);
    common::overfill_with_another_grade(&mut s.sim, s.f, s.good);
    step(&mut s);
    assert_eq!(in_flight(&s), 0);
}

/// Plan 4m Task 3A: a nation's lot on the source market fills a request on its continent.
#[test]
fn funded_request_pays_a_sovereign_stock_owner() {
    use fes_sim::agents::{BankState, MerchantSystem};
    use fes_sim::economy::markets::{consign_sovereign, sovereign_seat};
    use fes_sim::stats::{Account, TransferKind};
    use fes_sim::System;
    let mut scene = scene(&[], 20, 0, 1, 1);
    let ctx = scene.sim.context_mut();
    let markets = ctx.world.get::<MarketStore>();
    let cell = markets
        .try_find_cell(scene.source as usize, scene.good)
        .unwrap();
    let price = i64::from(markets.price[cell]);
    let nodes = ctx.services.get::<NodeTable>();
    let home = nodes.continent[scene.source as usize];
    let nations = ctx.world.get::<BankState>().reserve.len() as i32;
    let crown = (0..nations)
        .map(Account::BankReserve)
        .find(|&c| sovereign_seat(&ctx.world, nodes, c).map(|s| s.1) == Some(home))
        .expect("a nation on the source's continent");
    assert!(consign_sovereign(ctx, cell, crown, 6, price as i32));
    MerchantSystem::default().execute(ctx).unwrap();
    assert_eq!(ctx.world.get::<RequestBoard>().requests()[0].reserved, 6);
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, crown), 0);
    let paid: Vec<i64> = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| r.payee == crown && r.kind == TransferKind::Purchase)
        .map(|r| r.amount)
        .collect();
    assert_eq!(paid, [6 * price]);
    let Account::BankReserve(nation) = crown else {
        unreachable!()
    };
    let coinage = ctx.world.get::<fes_sim::economy::coinage::Coinage>();
    assert_eq!(coinage.sale_proceeds[nation as usize], 6 * price);
    let queued: i32 = ctx
        .world
        .get::<MarketStore>()
        .sovereign_fills()
        .iter()
        .map(|row| row.units)
        .sum();
    assert_eq!(queued, 6);
}

#[test]
fn funded_request_pays_the_stock_owner_and_participating_carrier() {
    use fes_sim::agents::MerchantSystem;
    use fes_sim::stats::{Account, TransferKind};
    use fes_sim::System;
    let mut scene = scene(&[], 20, 0, 1, 1);
    let ctx = scene.sim.context_mut();
    // An independent buyer capitalizes the full freight charge paid to an outside carrier.
    ctx.world.get_mut::<FacilityTable>().group[scene.f] = -1;
    let cell = ctx
        .world
        .get::<MarketStore>()
        .try_find_cell(scene.source as usize, scene.good)
        .unwrap();
    let price = i64::from(ctx.world.get::<MarketStore>().price[cell]);
    let seller = Account::Households(Account::Households(scene.source).node(&ctx.world));
    assert!(ctx
        .world
        .get_mut::<MarketStore>()
        .consign_owned(cell, seller, 6));
    MerchantSystem::default().execute(ctx).unwrap();
    let q = &ctx.world.get::<RequestBoard>().requests()[0];
    assert_eq!(q.reserved, 6);
    let escrow = Account::RequestEscrow(fes_sim::agents::requests::request_id(q.poster, q.good));
    let records = ctx.world.journal.records();
    assert!(records.iter().any(|r| r.payer == escrow
        && r.payee == seller
        && r.kind == TransferKind::Purchase
        && r.amount == 6 * price));
    assert!(records.iter().any(|r| r.payer == escrow
        && matches!(r.payee, Account::Merchant(_))
        && r.kind == TransferKind::Fee));
    assert_eq!(
        records
            .iter()
            .filter(|r| r.payer == escrow)
            .map(|r| r.amount)
            .sum::<i64>(),
        q.reward * 6
    );
    assert!(ctx.world.journal.goods().iter().any(|g| g.seller == seller
        && g.buyer == Account::Facility(scene.f as i32)
        && g.qty == 6
        && g.value == price * 6));
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, seller), 0);
    // The buyer already paid before shipping, including units that no longer fit on arrival.
    let flight = ctx.world.get::<RequestBoard>().flights()[0];
    assert_eq!(flight.basis.unwrap().book, flight.paid);
    let destination = ctx
        .world
        .get::<MarketStore>()
        .try_find_cell(flight.node as usize, scene.good)
        .unwrap();
    let before = ctx.world.get::<MarketStore>().stock[destination];
    let purchaser = Account::Facility(scene.f as i32);
    let before_owned = ctx
        .world
        .get::<MarketStore>()
        .owned_by(destination, purchaser);
    ctx.world
        .get_mut::<InputStore>()
        .set_cap(scene.f, scene.good, 0);
    fes_sim::agents::requests::settle::land_flights(ctx, flight.arrives);
    let market = ctx.world.get::<MarketStore>();
    assert_eq!(market.stock[destination], before);
    assert_eq!(market.owned_by(destination, purchaser), before_owned + 6);
    let landed = market
        .titled_lots()
        .filter(|(cell, lot)| *cell == destination && lot.owner == purchaser)
        .last()
        .unwrap()
        .1;
    assert_eq!(landed.basis.unwrap().book, flight.paid);
}

fn domestic_route(scene: &Scene) -> (usize, usize, usize, usize, usize) {
    use fes_sim::world::RouteTable;
    let ctx = scene.sim.context();
    let routes = ctx.services.get::<RouteTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let market = ctx.world.get::<MarketStore>();
    (0..routes.count())
        .find_map(|r| {
            let (a, b) = (routes.from[r] as usize, routes.to[r] as usize);
            if a >= b || nodes.continent[a] != nodes.continent[b] {
                return None;
            }
            let src = market.try_find_cell(a, scene.good)?;
            let mid = market.try_find_cell(b, scene.good)?;
            (0..routes.count()).find_map(|next| {
                let c = routes.to[next] as usize;
                if routes.from[next] != b as i32
                    || c == a
                    || nodes.continent[b] != nodes.continent[c]
                {
                    return None;
                }
                Some((a, b, src, mid, market.try_find_cell(c, scene.good)?))
            })
        })
        .expect("a domestic three-node path carrying the good")
}

fn two_idle_ordinary_traders(world: &fes_sim::WorldState) -> Vec<usize> {
    let agents = world.get::<AgentTable>();
    let kinds = &world.get::<GroupTable>().kind;
    let contracts = world.get::<ContractTable>();
    let terms = &contracts.intermediation;
    (0..agents.count())
        .filter(|&a| {
            let row = a as i32;
            agents.mode[a] == MODE_AUTOMATED
                && agents.owner[a] == OWNER_NPC
                && agents.destination[a] < 0
                && matches!(
                    kinds.get(agents.group[a] as usize),
                    Some(&(KIND_COMPANY | KIND_PRIVATE_ENTERPRISE))
                )
                && !terms.employment.contains_key(&row)
                && !terms.loads.contains_key(&row)
                && !terms
                    .supply
                    .values()
                    .any(|s| s.linked_shipment == Some(row))
                && !terms.shipments.values().any(|s| s.carrying_row == row)
                && !contracts.detailed_carriage.values().any(|s| s.row == row)
        })
        .take(2)
        .collect()
}

fn assert_first_pass_purchase(
    ctx: &fes_sim::context::SimContext,
    (buyer, seller): (fes_sim::stats::Account, fes_sim::stats::Account),
    (cell, destination): (usize, usize),
) {
    use fes_sim::stats::TransferKind;
    let units: i64 = ctx
        .world
        .journal
        .goods()
        .iter()
        .filter(|r| r.seller == seller && r.buyer == buyer)
        .map(|r| r.qty)
        .sum();
    let paid: i64 = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| r.payer == buyer && r.payee == seller && r.kind == TransferKind::Purchase)
        .map(|r| r.amount)
        .sum();
    assert!(units > 0);
    assert_eq!(paid, units * 1_000);
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(i64::from(markets.owned_by(cell, seller)), 1000 - units);
    assert!(markets.owned_by(destination, buyer) > 0);
}

#[test]
fn idle_merchant_buys_titled_stock_with_its_own_cash_and_consigns_arrivals() {
    use fes_sim::agents::MerchantSystem;
    use fes_sim::stats::Account;
    use fes_sim::System;
    let mut scene = scene(&[], 0, 0, 0, 1);
    let (origin, middle, cell, destination, final_cell) = domestic_route(&scene);
    let traders = two_idle_ordinary_traders(scene.sim.world());
    let &[id, next] = traders.as_slice() else {
        panic!("two idle ordinary NPC traders without bookings or commitments");
    };
    idle_groups(&mut scene.sim, &traders, origin as i32);
    let ctx = scene.sim.context_mut();
    ctx.services
        .get_mut::<fes_sim::agents::LodState>()
        .detail
        .fill(0);
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.home[next] = middle as i32;
    agents.node[next] = middle as i32;
    let buyer = Account::Merchant(id as i32);
    let onward_buyer = Account::Merchant(next as i32);
    let seller = Account::Households(Account::Households(origin as i32).node(&ctx.world));
    let market = ctx.world.get_mut::<MarketStore>();
    market.price[cell] = 1_000;
    market.price[destination] = 30_000;
    market.price[final_cell] = 100_000;
    assert!(market.consign_owned(cell, seller, 1000));
    MerchantSystem::default().execute(ctx).unwrap();
    assert_first_pass_purchase(ctx, (buyer, seller), (cell, destination));
    let onward_sales = |ctx: &fes_sim::context::SimContext| {
        ctx.world
            .journal
            .goods()
            .iter()
            .filter(|g| g.seller == buyer && g.buyer == onward_buyer)
            .map(|g| g.qty)
            .sum::<i64>()
    };
    assert_eq!(
        onward_sales(ctx),
        0,
        "new arrivals cannot travel a second leg in the same pass"
    );
    MerchantSystem::default().execute(ctx).unwrap();
    assert!(
        onward_sales(ctx) > 0,
        "the second carrier may purchase the arrived lot in the next pass"
    );
}

#[test]
fn aggregate_fill_arrives_after_travel() {
    let mut s = scene(&[], 20, 2000, 1, 2);
    assert!(s.turns >= 2);
    let start = s.sim.context().turn();
    step(&mut s);
    let fl = *mine(&s).first().expect("a flight");
    assert_eq!(fl.arrives, start + s.turns);
    assert_eq!(held(&s), 0, "still on the road");
    assert_money(&s, "in flight");
    while s.sim.context().turn() <= fl.arrives {
        assert_eq!(held(&s), 0, "not before the road time");
        step(&mut s);
        assert_money(&s, "on the road");
    }
    assert!(held(&s) >= fl.qty, "the goods reached the poster's store");
    assert_money(&s, "after arrival");
}

#[test]
fn a_flight_lands_beside_a_store_that_another_grade_has_filled() {
    let mut s = scene(&[], 20, 6, 1, 1);
    step(&mut s);
    assert_eq!(in_flight(&s), 6);
    common::overfill_with_another_grade(&mut s.sim, s.f, s.good);
    for _ in 0..s.turns {
        step(&mut s);
    }
    assert_eq!((in_flight(&s), held(&s)), (0, 0));
}

#[test]
fn freight_observes_only_unloaded_units_at_their_actual_destinations() {
    use fes_sim::agents::requests::settle::land_flights;
    use fes_sim::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
    use fes_sim::stats::Account;

    let mut s = scene(&[], 3, 0, 1, 1);
    let destination = s.sim.world().get::<FacilityTable>().node[s.f];
    let owner = Account::Facility(s.f as i32);
    let turn = s.sim.turn();
    let year = turn / WEEKS_PER_YEAR + 1;
    let quarter = (turn % WEEKS_PER_YEAR / WEEKS_PER_QUARTER + 1) as u8;
    let world = &mut s.sim.context_mut().world;
    let inputs = world.get_mut::<InputStore>();
    inputs.set_cap(s.f, s.good, 1);
    let markets = world.get_mut::<MarketStore>();
    let source_cell = markets.try_find_cell(s.source as usize, s.good).unwrap();
    let destination_cell = markets.try_find_cell(destination as usize, s.good).unwrap();
    let source_room = markets.consign_room(source_cell);
    let destination_room = markets.consign_room(destination_cell);
    assert!(source_room > 0 && destination_room > 1);
    assert!(markets.consign_owned(source_cell, owner, source_room));
    assert!(markets.consign_owned(destination_cell, owner, destination_room - 1));
    let board = world.get_mut::<RequestBoard>();
    let request = board.find(Poster::Facility(s.f as i32), s.good).unwrap();
    assert!(board.send_flight(request, 3, s.source, turn).is_some());

    land_flights(s.sim.context_mut(), turn);
    let world = &mut s.sim.context_mut().world;
    let freight = world.freight_evidence.quarter(year, quarter).unwrap();
    assert_eq!(freight.delivered.len(), 1);
    assert_eq!(freight.delivered[&(s.source, destination, s.good)], 2);
    assert_eq!(world.get::<RequestBoard>().flights()[0].qty, 1);

    let markets = world.get_mut::<MarketStore>();
    assert_eq!(markets.withdraw_owned(source_cell, owner, 1), 1);
    land_flights(s.sim.context_mut(), turn + 1);
    let world = s.sim.world();
    let next_turn = turn + 1;
    let year = next_turn / WEEKS_PER_YEAR + 1;
    let quarter = (next_turn % WEEKS_PER_YEAR / WEEKS_PER_QUARTER + 1) as u8;
    let freight = world.freight_evidence.quarter(year, quarter).unwrap();
    assert_eq!(freight.delivered[&(s.source, s.source, s.good)], 1);
    assert!(world.get::<RequestBoard>().flights().is_empty());
}

#[test]
fn aggregate_fill_respects_capacity() {
    let shipped = |groups| {
        let mut s = scene(&SMALL, 100_000, 1_000_000, groups, 1);
        step(&mut s);
        let weight = i64::from(s.sim.world().get::<MarketStore>().good_weight[s.good as usize]);
        (in_flight(&s), weight)
    };
    let (one, weight) = shipped(1);
    let (three, _) = shipped(3);
    assert!(one > 0);
    assert!(one < 100_000, "the pooled capacity binds");
    assert!(three <= 3 * one + 3 * weight.max(1), "{three} vs {one}");
    assert!(three >= 3 * one - 3 * weight.max(1), "{three} vs {one}");
}

#[test]
fn closed_request_still_gets_the_goods_in_flight() {
    let mut s = scene(&[], 20, 2000, 1, 2);
    step(&mut s);
    let fl = *mine(&s).first().expect("a flight");
    let turn = s.sim.context().turn();
    s.sim
        .context_mut()
        .world
        .get_mut::<RequestBoard>()
        .set_deadline(0, turn);
    while s.sim.context().turn() <= fl.arrives {
        step(&mut s);
        assert_money(&s, "after the deadline");
    }
    assert!(!mine(&s).contains(&fl), "the flight landed");
    assert!(held(&s) >= fl.qty, "goods delivered to the poster anyway");
}

#[test]
fn save_in_flight_resumes_identically() {
    let mut s = scene(&[], 20, 2000, 1, 2);
    step(&mut s);
    assert!(!mine(&s).is_empty());
    let services = &s.sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &s.sim.save(),
    )
    .expect("load");
    assert_eq!(s.sim.world_hash(), loaded.world_hash());
    for _ in 0..6 {
        s.sim.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(s.sim.world_hash(), loaded.world_hash());
    }
}

fn mine(s: &Scene) -> Vec<fes_sim::agents::requests::Flight> {
    board(s)
        .flights()
        .iter()
        .filter(|fl| fl.poster == Poster::Facility(s.f as i32) && fl.good == s.good)
        .copied()
        .collect()
}

#[test]
fn no_goods_come_from_nowhere() {
    let mut s = scene(&[], 20, 0, 1, 1);
    step(&mut s);
    assert!(mine(&s).is_empty(), "no source holds the good");
    assert_eq!(board(&s).requests()[0].reserved, 0);
    assert_money(&s, "nothing moved");
}

/// The selected rows are identical idle groups at `source`; every other group stands still.
pub(crate) fn idle_groups(sim: &mut Simulation, idle: &[usize], source: i32) {
    let w = &mut sim.context_mut().world;
    let agents = w.get_mut::<AgentTable>();
    let first = idle[0];
    for other in 0..agents.count() {
        if !idle.contains(&other) {
            agents.mode[other] = MODE_AUTOMATED + 1;
        }
    }
    for &a in idle {
        agents.trait_id[a] = agents.trait_id[first];
        agents.vehicle[a] = agents.vehicle[first];
        agents.scale[a] = agents.scale[first];
        agents.home[a] = source;
        agents.node[a] = source;
        agents.destination[a] = -1;
        agents.arrival_turn[a] = -1;
        agents.cash[a] = 100_000_000;
    }
    for &a in idle {
        w.get_mut::<CargoTable>()
            .clear(MERCHANT_HOLDER_BASE + a as i32);
    }
}

struct Agg(fes_data::FileDataSource);

impl fes_data::DataSource for Agg {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }
    fn read_text(&self, name: &str) -> Result<String, fes_data::DataError> {
        let text = self.0.read_text(name)?;
        Ok(if name == fes_data::database::CONFIG_FILE {
            text.replace("lod.mode,1", "lod.mode,2")
        } else {
            text
        })
    }
}

#[test]
#[ignore = "long gate: full-scale world, 53 turns"]
fn fullscale_aggregate_fills_requests() {
    let source = Agg(fes_data::FileDataSource::new(
        fes_core::testing::fullscale_data_dir(),
    ));
    let mut sim = fes_sim::SimulationBuilder::from_data(&source, 1)
        .expect("builder")
        .build()
        .expect("build");
    assert!(
        (0..53).any(|_| {
            sim.step().expect("step");
            !sim.world().get::<RequestBoard>().flights().is_empty()
        }),
        "the flows filled requests"
    );
}
