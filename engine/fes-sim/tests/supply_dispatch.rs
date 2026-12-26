//! Plan 3 step 11: supply dispatch and settlement (l.338-344, V22-V31, R-43 to R-46). Each
//! dispatch is one carriage contract; a supplier-carried leg settles at acceptance, a
//! buyer-carried leg at dispatch; a contract closes once it stops dispatching and nothing is in
//! transit. Carriers and trading companies are fixture groups (no shipped code creates them).
use crate::common;
#[path = "supply_booking/mod.rs"]
mod supply_booking;
#[path = "supply_dispatch_atomic/mod.rs"]
mod supply_dispatch_atomic;
#[path = "supply_dispatch_fx/mod.rs"]
mod supply_dispatch_fx;
#[path = "supply_dispatch_overflow/mod.rs"]
mod supply_dispatch_overflow;

use common::{build_sample, quiet_merchants};
use fes_core::{QualityGrade, SimDetail, WorldLevel};
use fes_sim::agents::contract_system::{
    buyer_carried_price, carrying_order, fitted_term, ContractRoute, ContractSystem, NewContract,
    SupplyContractBroken,
};
use fes_sim::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use fes_sim::agents::intermediation::{DeliveryTerm, SettlementStatus};
use fes_sim::agents::{
    AgentTable, ContractTable, FacilityTable, GroupTable, LodState, MerchantSystem, PurseState,
};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{SimClock, Simulation, System};

/// The two-term failing scenario's config: signing on as shipped (`contract.per_nation=8`), and
/// free fixture carriage so that the freight is small against the contract value.
const LINES: &[&str] = &[
    "contract.per_nation,8",
    // The carriers wait at the source: a trail would give them another place to go.
    "trail.max_per_place,0",
    "labor.weekly_wage,0",
    "merchants.continent.upkeep,0",
    "merchants.nation.upkeep,0",
    "merchants.region.upkeep,0",
    "merchants.city.upkeep,0",
    "merchants.village.upkeep,0",
];

const SELLER: i32 = 0;
const BUYER: i32 = 1;
const UNIT: i64 = 1_000;

struct Scene {
    sim: Simulation,
    from: i32,
    to: i32,
    cell: usize,
    to_cell: usize,
    carrier: i32,
    breaches: Vec<(i32, i64, i64)>,
}

/// A village grain market supplying its parent. Every shipped merchant is idle; `rows` carrier
/// rows wait at the source.
fn scene(detailed: bool, rows: usize, stock: i32, buyer_cash: i64) -> Scene {
    let mut sim = build_sample(LINES);
    quiet_merchants(&mut sim);
    let db = sim.context().services.database.clone();
    let grain = db.try_get_good("grain", QualityGrade::Mid).unwrap().0;
    let nodes = sim.context().services.get::<NodeTable>();
    let from = (0..nodes.count())
        .find(|&n| nodes.level_of(n as i32) == WorldLevel::Village)
        .unwrap();
    let to = nodes.parent[from];
    let detail = if detailed {
        SimDetail::Detailed
    } else {
        SimDetail::Aggregate
    } as u8;
    let ctx = sim.context_mut();
    ctx.services.get_mut::<LodState>().detail.fill(detail);
    let world = &mut ctx.world;
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(from, grain).unwrap();
    let to_cell = markets.try_find_cell(to as usize, grain).unwrap();
    markets.stock[cell] = 0;
    markets.price[cell] = 300;
    markets.price[to_cell] = 1_200;
    if stock > 0 {
        assert!(markets.consign_owned(cell, Account::Group(SELLER), stock));
    }
    let groups = world.get_mut::<GroupTable>();
    groups.node[SELLER as usize] = from as i32;
    groups.node[BUYER as usize] = to;
    groups.cash[SELLER as usize] = 100_000;
    groups.cash[BUYER as usize] = buyer_cash;
    let carrier = carrier_rows(&mut sim, from as i32, rows);
    Scene {
        sim,
        from: from as i32,
        to,
        cell,
        to_cell,
        carrier,
        breaches: Vec::new(),
    }
}

/// A carrier group with `rows` rows waiting at `node`; returns the group.
fn carrier_rows(sim: &mut Simulation, node: i32, rows: usize) -> i32 {
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    let carrier = groups.add(KIND_CARRIER, node, -1, 100_000_000, false);
    for _ in 0..rows {
        add_row(sim, node, carrier);
    }
    carrier
}

/// A row with no cash of its own buys nothing, so it waits where it stands between legs.
fn add_row(sim: &mut Simulation, node: i32, group: i32) -> i32 {
    let agents = sim.context_mut().world.get_mut::<AgentTable>();
    let row = agents.add(node, OWNER_NPC, 1, MODE_AUTOMATED, 0);
    agents.group[row] = group;
    row as i32
}

impl Scene {
    /// Add a contract dispatching from this turn for `weeks` weeks.
    fn contract(&mut self, term: DeliveryTerm, weekly: i32, weeks: i32, prepaid: i64) -> i32 {
        let turn = self.sim.context().turn();
        let route = ContractRoute {
            from_cell: self.cell as i32,
            to_cell: self.to_cell as i32,
            from_node: self.from,
            to_node: self.to,
        };
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<GroupTable>().cash[BUYER as usize] -= prepaid;
        world.get_mut::<GroupTable>().cash[SELLER as usize] += prepaid;
        let table = world.get_mut::<ContractTable>();
        table.add(NewContract {
            seller: SELLER,
            buyer: BUYER,
            route,
            quantity: weekly,
            unit_price: UNIT,
            end_turn: turn + weeks,
            prepaid,
        });
        let id = *table.intermediation.supply_ids.last().unwrap();
        let terms = table.intermediation.supply.get_mut(&id).unwrap();
        terms.term = Some(term);
        terms.shipper = Some(Account::Group(match term {
            DeliveryTerm::SupplierCarries => SELLER,
            DeliveryTerm::BuyerCarries => BUYER,
        }));
        id
    }

    /// The contract pass (Finance) of this turn, then the next turn's merchant pass (Agents):
    /// the pipeline order, starting from a contract signed before the first dispatch.
    fn turn(&mut self) {
        let ctx = self.sim.context_mut();
        ContractSystem::default().execute(ctx).unwrap();
        ctx.dispatch_events().unwrap();
        self.breaches.extend(
            ctx.events
                .turn_log()
                .iter()
                .filter_map(|e| e.as_ref().as_any().downcast_ref::<SupplyContractBroken>())
                .map(|e| (e.responsible, e.undelivered, e.unpaid)),
        );
        ctx.events.reset();
        ctx.world.get_mut::<SimClock>().turn += 1;
        MerchantSystem::default().run_detailed(ctx);
    }

    /// Run turns until the supply row is gone, at most `limit`.
    fn run_out(&mut self, limit: i32) -> i32 {
        for week in 0..limit {
            if self.world_contracts().count() == 0 {
                return week;
            }
            self.turn();
        }
        panic!("the contract did not close in {limit} turns");
    }

    fn world_contracts(&self) -> &ContractTable {
        self.sim.world().get::<ContractTable>()
    }

    fn cash(&self, group: i32) -> i64 {
        self.sim.world().get::<GroupTable>().cash[group as usize]
    }

    fn shelf(&self, owner: Account) -> i32 {
        self.sim
            .world()
            .get::<MarketStore>()
            .owned_by(self.to_cell, owner)
    }

    fn contract_goods(&self) -> (i64, i64) {
        self.sim
            .world()
            .journal
            .goods()
            .iter()
            .filter(|g| g.seller == Account::Group(SELLER) && g.buyer == Account::Group(BUYER))
            .fold((0, 0), |(qty, value), g| (qty + g.qty, value + g.value))
    }
}

// ---- pure rules ----

#[test]
fn buyer_carried_price_follows_the_supply_b_case() {
    // Supply B: P = 1,200, source 800, buyer quote 2,000 for 10 units a week.
    assert_eq!(buyer_carried_price(800, 1_200, 2_000, 10), 1_000);
    // The floor keeps the price above the source.
    assert_eq!(buyer_carried_price(800, 1_200, 20_000, 10), 900);
    assert_eq!(buyer_carried_price(800, 1_200, 900, 10), 1_110);
}

#[test]
fn the_cheaper_side_carries_and_the_seller_wins_a_tie() {
    use DeliveryTerm::{BuyerCarries, SupplierCarries};
    assert_eq!(
        carrying_order(Some(20), Some(20)),
        [SupplierCarries, BuyerCarries]
    );
    // Supply B: supplier quote 28, buyer quote 20: the buyer carries first.
    assert_eq!(
        carrying_order(Some(28), Some(20)),
        [BuyerCarries, SupplierCarries]
    );
    assert_eq!(carrying_order(None, Some(20)), [BuyerCarries]);
    assert!(carrying_order(None, None).is_empty());
}

#[test]
fn dated_schedule_keeps_only_terms_whose_last_week_departs() {
    assert_eq!(fitted_term(10, 1), 10);
    assert_eq!(fitted_term(10, 4), 9);
    assert_eq!(fitted_term(9, 4), 9);
    assert_eq!(fitted_term(3, 4), 1);
    assert_eq!(fitted_term(0, 4), 0);
}

// ---- the two-term failing scenario, both modes ----

/// Two weeks of 4 units with stock for one: week 1 leaves and is accepted, week 2 cannot be
/// offered, so its units remain the supplier's fault at expiry, with one advance refund.
fn two_term_failing(detailed: bool) {
    let mut s = scene(detailed, 2, 4, 100_000);
    let id = s.contract(DeliveryTerm::SupplierCarries, 4, 2, 1_600);
    s.run_out(30);
    assert_eq!(s.shelf(Account::Group(BUYER)), 4, "week 1 accepted");
    assert_eq!(s.contract_goods(), (4, 4_000));
    assert_eq!(s.breaches, [(SELLER, 4, 0)], "failure to offer");
    let terms = &s.world_contracts().intermediation.supply[&id];
    let drawn = terms.advance_applied;
    let refunds: Vec<i64> = terms
        .settlements
        .iter()
        .filter(|x| x.refund > 0)
        .map(|x| x.refund)
        .collect();
    assert_eq!(
        refunds,
        [1_600 - drawn],
        "one refund of the remaining advance"
    );
    assert_eq!(
        s.cash(BUYER),
        100_000 - 1_600 - (4_000 - drawn) + (1_600 - drawn)
    );
}

#[test]
fn a_week_without_a_carrier_rolls_over_against_the_carrying_buyer() {
    // Detailed rows travel: the only carrier row is away in week 2.
    let mut s = scene(true, 1, 8, 100_000);
    let id = s.contract(DeliveryTerm::BuyerCarries, 4, 2, 0);
    s.turn();
    s.turn();
    let terms = &s.world_contracts().intermediation.supply[&id];
    assert_eq!(terms.dispatch_schedule.len(), 1);
    assert_eq!(terms.offered_unsent_units, 4);
    assert_eq!(terms.unoffered_units, 0);
    s.run_out(30);
    assert_eq!(s.shelf(Account::Group(BUYER)), 4);
    assert_eq!(s.breaches, [(BUYER, 4, 0)], "carrying-side fault");
}

#[test]
fn two_term_failing_scenario_detailed() {
    two_term_failing(true);
}

#[test]
fn two_term_failing_scenario_aggregate() {
    two_term_failing(false);
}

#[test]
fn supplier_carriage_settles_every_accepted_unit_and_refunds_the_advance_once() {
    let mut s = scene(true, 2, 8, 100_000);
    let id = s.contract(DeliveryTerm::SupplierCarries, 4, 2, 2_000);
    let seller_before = s.cash(SELLER);
    s.run_out(30);
    assert_eq!(s.shelf(Account::Group(BUYER)), 8);
    assert!(s.breaches.is_empty(), "{:?}", s.breaches);
    // Price × accepted units = buyer cash + advance drawn = seller consideration (l.344).
    let terms = &s.world_contracts().intermediation.supply[&id];
    let paid: i64 = terms.settlements.iter().map(|x| x.payment).sum();
    assert_eq!(terms.settled_units, 8);
    assert_eq!(paid + terms.advance_applied, 8_000);
    assert_eq!(s.contract_goods(), (8, 8_000));
    let refund: i64 = terms.settlements.iter().map(|x| x.refund).sum();
    assert_eq!(refund, 2_000 - terms.advance_applied);
    assert_legs_reconcile(&s, id);
    // The seller's cash moves only by the buyer's payments, the refund and its carriage outlay.
    let outlay = carriage_outlay(&s, Account::Group(SELLER));
    assert!(outlay > 0);
    assert_eq!(s.cash(SELLER), seller_before + paid - refund - outlay);
}

/// What `party` spent carrying its legs: escrowed freight and shipper tolls, less escrow
/// returned to it.
fn carriage_outlay(s: &Scene, party: Account) -> i64 {
    use fes_sim::stats::TransferKind;
    let records = s.sim.world().journal.records();
    records
        .iter()
        .map(|r| match (r.payer, r.payee, r.kind) {
            (p, Account::ContractEscrow(_), _) if p == party => r.amount,
            (p, _, TransferKind::ShipperToll) if p == party => r.amount,
            (Account::ContractEscrow(_), p, _) if p == party => -r.amount,
            _ => 0,
        })
        .sum()
}

#[test]
fn a_shelf_shortfall_is_the_suppliers_fault_and_a_partial_week_still_leaves() {
    let mut s = scene(true, 2, 2, 100_000);
    let id = s.contract(DeliveryTerm::SupplierCarries, 4, 1, 0);
    s.turn();
    let terms = &s.world_contracts().intermediation.supply[&id];
    assert_eq!(
        terms.dispatch_schedule[0].units, 2,
        "partially dispatched week"
    );
    assert_eq!(terms.unoffered_units, 2);
    assert_eq!(terms.in_transit_units, 2);
    s.run_out(30);
    assert_eq!(s.shelf(Account::Group(BUYER)), 2);
    assert_eq!(s.breaches, [(SELLER, 2, 0)]);
}

#[test]
fn an_underfunded_arrival_settles_funded_units_and_stops_the_contract() {
    let mut s = scene(true, 2, 8, 1_500);
    let id = s.contract(DeliveryTerm::SupplierCarries, 4, 2, 0);
    s.run_out(30);
    // One unit is funded; the rest of the leg stays the supplier's consignment.
    assert_eq!(s.shelf(Account::Group(BUYER)), 1);
    assert!(s.shelf(Account::Group(SELLER)) >= 3);
    assert_eq!(s.breaches.iter().filter(|b| b.0 == BUYER).count(), 1);
    assert_eq!(s.breaches[0], (BUYER, 3, 3_000));
    let terms = &s.sim.world().get::<ContractTable>().intermediation.supply[&id];
    assert_eq!(terms.settled_units, 1);
    assert!(terms.closed_turn.is_some());
}

#[test]
fn buyer_carriage_passes_title_and_pays_at_dispatch() {
    let mut s = scene(true, 2, 8, 100_000);
    let id = s.contract(DeliveryTerm::BuyerCarries, 4, 1, 0);
    s.turn();
    // Paid and retitled at dispatch, before arrival.
    assert_eq!(s.contract_goods(), (4, 4_000));
    assert!(s.cash(BUYER) <= 100_000 - 4_000);
    let terms = &s.world_contracts().intermediation.supply[&id];
    let leg = terms.dispatch_schedule[0].shipment;
    assert_eq!(terms.title_events[0].lot, leg);
    assert_eq!(terms.title_events[0].owner, Account::Group(BUYER));
    let carriage = &s.world_contracts().intermediation.carriage[&leg];
    assert_eq!(carriage.shipper, Account::Group(BUYER));
    s.run_out(30);
    // Physical intake only at arrival.
    assert_eq!(s.shelf(Account::Group(BUYER)), 4);
    assert_eq!(s.contract_goods(), (4, 4_000));
    assert!(s.breaches.is_empty());
}

#[test]
fn a_final_week_dispatch_arriving_after_expiry_is_settled_before_the_row_closes() {
    let mut s = scene(true, 1, 4, 100_000);
    let id = s.contract(DeliveryTerm::SupplierCarries, 4, 1, 0);
    s.turn();
    let turn = s.sim.context().turn();
    let table = s.world_contracts();
    assert!(turn >= table.end_turn[0], "expired");
    assert_eq!(table.count(), 1, "the row waits for its transit");
    assert_eq!(table.intermediation.supply[&id].in_transit_units, 4);
    s.run_out(30);
    assert_eq!(s.shelf(Account::Group(BUYER)), 4);
    assert!(s.breaches.is_empty());
}

#[test]
fn save_and_restore_mid_transit_continues_identically() {
    let mut s = scene(true, 2, 8, 100_000);
    s.contract(DeliveryTerm::SupplierCarries, 4, 2, 2_000);
    s.turn();
    let services = &s.sim.context().services;
    let bytes = s.sim.save();
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &bytes,
    )
    .expect("load");
    assert_eq!(loaded.save(), bytes);
    assert_eq!(loaded.world_hash(), s.sim.world_hash());
}

#[test]
fn a_merchant_row_party_carries_with_its_own_booked_vehicle() {
    let mut s = scene(true, 0, 8, 100_000);
    let row = add_row(&mut s.sim, s.from, -1);
    s.sim.context_mut().world.get_mut::<AgentTable>().home[row as usize] = s.from;
    let markets = s.sim.context_mut().world.get_mut::<MarketStore>();
    let lots = markets.withdraw_owned_with_basis(s.cell, Account::Group(SELLER), 8);
    assert_eq!(lots.iter().map(|l| l.units).sum::<i32>(), 8);
    assert!(markets.consign_owned(s.cell, Account::Merchant(row), 8));
    let id = {
        let id = s.contract(DeliveryTerm::SupplierCarries, 4, 1, 0);
        let table = s.sim.context_mut().world.get_mut::<ContractTable>();
        table.seller[0] = !row;
        let terms = table.intermediation.supply.get_mut(&id).unwrap();
        terms.shipper = Some(Account::Merchant(row));
        terms.linked_shipment = Some(row);
        id
    };
    s.turn();
    let terms = &s.world_contracts().intermediation.supply[&id];
    let leg = terms.dispatch_schedule[0].shipment;
    let carriage = &s.world_contracts().intermediation.carriage[&leg];
    assert_eq!(carriage.shipper, Account::Merchant(row));
    assert_eq!(carriage.carrier, Account::Merchant(row));
    assert_eq!(carriage.freight, 0);
    s.run_out(30);
    assert_eq!(s.shelf(Account::Group(BUYER)), 4);
    assert!(s.breaches.is_empty(), "{:?}", s.breaches);
}

#[test]
fn a_trading_company_carries_on_its_member_rows_without_freight() {
    let mut s = scene(true, 0, 8, 100_000);
    let company = {
        let groups = s.sim.context_mut().world.get_mut::<GroupTable>();
        groups.kind[SELLER as usize] = KIND_TRADING_COMPANY;
        SELLER
    };
    add_row(&mut s.sim, s.from, company);
    let id = s.contract(DeliveryTerm::SupplierCarries, 4, 1, 0);
    s.turn();
    let terms = &s.world_contracts().intermediation.supply[&id];
    let leg = terms.dispatch_schedule[0].shipment;
    let carriage = &s.world_contracts().intermediation.carriage[&leg];
    assert_eq!(carriage.carrier, Account::Group(company));
    assert_eq!(carriage.freight, 0);
    s.run_out(30);
    assert_eq!(s.shelf(Account::Group(BUYER)), 4);
}

#[test]
fn signing_ranks_by_net_gap_and_fixes_the_delivery_term() {
    let mut sim = build_sample(LINES);
    for _ in 0..52 {
        sim.step().unwrap();
    }
    let ctx = sim.context_mut();
    for c in &mut ctx.world.get_mut::<GroupTable>().cash {
        *c += 100_000_000;
    }
    let nodes = ctx.services.get::<NodeTable>().count() as i32;
    let carrier = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_CARRIER, 0, -1, 100_000_000, false);
    for node in 0..nodes {
        let agents = ctx.world.get_mut::<AgentTable>();
        let row = agents.add(node, OWNER_NPC, 1, MODE_AUTOMATED, 100_000);
        agents.group[row] = carrier;
    }
    sim.step().unwrap();
    let table = sim.world().get::<ContractTable>();
    assert!(table.count() > 0, "contracts signed with fixture carriers");
    for r in 0..table.count() {
        let terms = &table.intermediation.supply[&table.intermediation.supply_ids[r]];
        let term = terms.term.expect("delivery term stored at signing (V23)");
        let carrying = match term {
            DeliveryTerm::SupplierCarries => table.seller[r],
            DeliveryTerm::BuyerCarries => table.buyer[r],
        };
        let party = if carrying < 0 {
            Account::Merchant(!carrying)
        } else {
            Account::Group(carrying)
        };
        assert_eq!(terms.shipper, Some(party));
        assert_ne!(table.seller[r], table.buyer[r]);
    }
}

/// Each dispatch is one carriage contract, closed after delivery, whose escrow is paid in and
/// out in full; dispatched units = intake units (no loss, return or pending here).
fn assert_legs_reconcile(s: &Scene, id: i32) {
    let terms = &s.world_contracts().intermediation.supply[&id];
    assert_eq!(terms.dispatch_schedule.len(), 2);
    let dispatched: i32 = terms.dispatch_schedule.iter().map(|d| d.units).sum();
    let intake: i32 = terms.settlements.iter().map(|x| x.units).sum();
    assert_eq!(dispatched, intake);
    let records = s.sim.world().journal.records();
    for dispatch in &terms.dispatch_schedule {
        let carriage = &s.world_contracts().intermediation.carriage[&dispatch.shipment];
        assert_eq!(carriage.delivered_units, dispatch.units);
        assert_eq!(carriage.status, SettlementStatus::Closed);
        assert_eq!(carriage.shipper, Account::Group(SELLER));
        assert_eq!(carriage.carrier, Account::Group(s.carrier));
        let escrow = Account::ContractEscrow(dispatch.shipment);
        let paid_in: i64 = records
            .iter()
            .filter(|r| r.payee == escrow)
            .map(|r| r.amount)
            .sum();
        let paid_out: i64 = records
            .iter()
            .filter(|r| r.payer == escrow)
            .map(|r| r.amount)
            .sum();
        assert_eq!((paid_in, paid_out), (carriage.freight, carriage.freight));
    }
}

// ---- the step 3 supply fixture, revised for dispatch (plan l.374): a facility-owned shelf ----

/// A grain contract from a village to its parent, dispatching for `weeks` weeks from turn 0 on
/// fixture carrier rows (step 11: each dispatch is one carriage leg).
fn supply_contract(
    quantity: i32,
    offered: i32,
    buyer_cash: i64,
    prepaid: i64,
    weeks: i32,
) -> (Simulation, usize, usize) {
    let lines: Vec<&str> = ["contract.per_nation,0"]
        .iter()
        .chain(&LINES[1..])
        .copied()
        .collect();
    let mut sim = build_sample(&lines);
    quiet_merchants(&mut sim);
    let db = sim.context().services.database.clone();
    let grain = db.try_get_good("grain", QualityGrade::Mid).unwrap().0;
    let nodes = sim.context().services.get::<NodeTable>();
    let from = (0..nodes.count())
        .find(|&n| nodes.level_of(n as i32) == WorldLevel::Village)
        .unwrap();
    let to = nodes.parent[from];
    let world = &mut sim.context_mut().world;
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(from, grain).unwrap();
    let to_cell = markets.try_find_cell(to as usize, grain).unwrap();
    markets.stock[cell] = 0;
    markets.price[cell] = 300;
    markets.price[to_cell] = 600;
    if offered > 0 {
        assert!(markets.consign_owned(cell, Account::Facility(0), offered));
    }
    world.get_mut::<PurseState>().float.fill(0);
    let groups = world.get_mut::<GroupTable>();
    groups.node[0] = from as i32;
    groups.node[1] = to;
    groups.cash[0] = 1_200 + SELLER_FREIGHT_FLOAT;
    groups.cash[1] = buyer_cash;
    world.get_mut::<ContractTable>().add(NewContract {
        seller: 0,
        buyer: 1,
        route: ContractRoute {
            from_cell: cell as i32,
            to_cell: to_cell as i32,
            from_node: from as i32,
            to_node: to,
        },
        quantity,
        unit_price: 1_000,
        end_turn: weeks,
        prepaid,
    });
    carrier_rows(&mut sim, from as i32, 2);
    (sim, cell, to_cell)
}

/// Cash the seller holds beyond the purchases, for the freight escrow of its legs.
const SELLER_FREIGHT_FLOAT: i64 = 10_000;

/// Alternate the contract pass and the merchant pass until the supply row closes; returns the
/// breaches as (responsible, undelivered, unpaid) in order.
fn run_supply(sim: &mut Simulation) -> Vec<(i32, i64, i64)> {
    let mut breaches = Vec::new();
    for _ in 0..30 {
        if sim.world().get::<ContractTable>().count() == 0 {
            return breaches;
        }
        supply_week(sim, &mut breaches);
    }
    panic!("the supply contract did not close");
}

fn supply_week(sim: &mut Simulation, breaches: &mut Vec<(i32, i64, i64)>) {
    let ctx = sim.context_mut();
    ContractSystem::default().execute(ctx).unwrap();
    ctx.dispatch_events().unwrap();
    breaches.extend(
        ctx.events
            .turn_log()
            .iter()
            .filter_map(|e| e.as_ref().as_any().downcast_ref::<SupplyContractBroken>())
            .map(|e| (e.responsible, e.undelivered, e.unpaid)),
    );
    ctx.events.reset();
    ctx.world.get_mut::<SimClock>().turn += 1;
    MerchantSystem::default().run_detailed(ctx);
}

/// What the seller spent on carrying its legs: escrowed freight and shipper tolls, less escrow
/// returned to it.
fn seller_freight(sim: &Simulation) -> i64 {
    use fes_sim::stats::TransferKind;
    let seller = Account::Group(0);
    sim.world()
        .journal
        .records()
        .iter()
        .map(|r| match (r.payer, r.payee, r.kind) {
            (p, Account::ContractEscrow(_), _) if p == seller => r.amount,
            (p, _, TransferKind::ShipperToll) if p == seller => r.amount,
            (Account::ContractEscrow(_), p, _) if p == seller => -r.amount,
            _ => 0,
        })
        .sum()
}

#[test]
fn contract_delivers_at_its_price() {
    let (mut sim, from, to) = supply_contract(4, 4, 4_000, 0, 1);
    let source_cash = sim.world().get::<FacilityTable>().cash[0];
    let breaches = run_supply(&mut sim);
    assert!(breaches.is_empty());
    let world = sim.world();
    let m = world.get::<MarketStore>();
    assert_eq!(m.owned_units(from), 0);
    assert_eq!(m.owned_by(to, Account::Group(1)), 4);
    assert_eq!(world.get::<FacilityTable>().cash[0], source_cash + 1_200);
    let freight = seller_freight(&sim);
    assert_eq!(
        &sim.world().get::<GroupTable>().cash[..2],
        &[4_000 + SELLER_FREIGHT_FLOAT - freight, 0]
    );
    assert!(sim
        .world()
        .journal
        .goods()
        .iter()
        .any(|g| g.seller == Account::Group(0)
            && g.buyer == Account::Group(1)
            && g.qty == 4
            && g.value == 4_000));
}

#[test]
fn contract_separates_supplier_shortfall_from_unpaid_tendered_units() {
    let (mut sim, from, to) = supply_contract(4, 2, 1_500, 0, 1);
    let breaches = run_supply(&mut sim);
    let world = sim.world();
    // Both offered units left; one is funded at arrival, the other stays the seller's.
    assert_eq!(world.get::<MarketStore>().owned_units(from), 0);
    assert_eq!(
        world.get::<MarketStore>().owned_by(to, Account::Group(1)),
        1
    );
    assert_eq!(
        world.get::<MarketStore>().owned_by(to, Account::Group(0)),
        1
    );
    let freight = seller_freight(&sim);
    assert_eq!(
        &sim.world().get::<GroupTable>().cash[..2],
        &[1_200 - 600 + 1_000 + SELLER_FREIGHT_FLOAT - freight, 500]
    );
    assert_eq!(sim.world().get::<ContractTable>().count(), 0);
    // The buyer fault is named at the arrival, the supplier's at the close.
    assert_eq!(breaches, [(1, 1, 1_000), (0, 2, 0)]);
}

#[test]
fn contract_unfunded_buyer_returns_unused_advance_and_records_breach() {
    let (mut sim, _from, to) = supply_contract(4, 4, 0, 2_000, 1);
    let stopped = |sim: &Simulation| {
        let supply = &sim.world().get::<ContractTable>().intermediation.supply;
        supply.values().any(|terms| terms.closed_turn.is_some())
    };
    let mut breaches = Vec::new();
    for _ in 0..30 {
        if stopped(&sim) {
            break;
        }
        supply_week(&mut sim, &mut breaches);
    }
    assert!(stopped(&sim), "the unfunded arrival stops the contract");
    assert_eq!(
        sim.world()
            .get::<MarketStore>()
            .owned_by(to, Account::Group(0)),
        4,
        "unfunded units stay the supplier's consignment"
    );
    // The seller can refund only 800 of the advance: the rest is kept as a claim.
    sim.context_mut().world.get_mut::<GroupTable>().cash[0] = 800;
    breaches.extend(run_supply(&mut sim));
    assert_eq!(breaches.len(), 1, "one breach: {breaches:?}");
    let breach = breaches[0];
    assert_eq!((breach.0, breach.1), (1, 4));
    assert!(breach.2 > 0);
    let world = sim.world();
    assert_eq!(world.get::<ContractTable>().count(), 0);
    assert_eq!(world.get::<GroupTable>().cash[1], 800);
    let debt = &world.get::<ContractTable>().intermediation.debts[0];
    assert_eq!(
        (debt.debtor, debt.creditor, debt.outstanding),
        (Account::Group(0), Account::Group(1), 1_200)
    );
}

#[test]
fn contract_carries_unfilled_supplier_duty_until_the_following_delivery() {
    let (mut sim, from, to) = supply_contract(4, 2, 8_000, 0, 2);
    let mut breaches = Vec::new();
    supply_week(&mut sim, &mut breaches);
    assert_eq!(sim.world().get::<ContractTable>().undelivered, [2]);
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    assert!(m.consign_owned(from, Account::Group(0), 6));
    breaches.extend(run_supply(&mut sim));
    assert!(breaches.is_empty());
    assert_eq!(
        sim.world()
            .get::<MarketStore>()
            .owned_by(to, Account::Group(1)),
        8
    );
    assert_eq!(sim.world().get::<GroupTable>().cash[1], 0);
}

/// A noble and a nation whose seats lie on `node`'s continent.
fn sovereigns_near(sim: &Simulation, node: i32) -> (Account, Account) {
    use fes_sim::agents::{BankState, NobleState};
    use fes_sim::economy::markets::sovereign_seat;
    let world = sim.world();
    let nodes = sim.context().services.get::<NodeTable>();
    let home = Some(nodes.continent[node as usize]);
    let near = |owner: &Account| sovereign_seat(world, nodes, *owner).map(|s| s.1) == home;
    let nobles = world.get::<NobleState>().cash.len() as i32;
    let nations = world.get::<BankState>().reserve.len() as i32;
    let noble = (0..nobles).map(Account::Noble).find(near).expect("a noble");
    let crown = (0..nations)
        .map(Account::BankReserve)
        .find(near)
        .expect("a nation");
    (noble, crown)
}

/// Plan 4m Task 3A: the supplier's spot purchase at the source never sees a sovereign lot. With
/// only a noble's and a nation's unit it buys nothing; with a dealer's unit beside the nation's it
/// buys that one unit for 2,500.
#[test]
fn contract_procurement_never_buys_a_sovereign_lot() {
    use fes_sim::economy::markets::consign_sovereign;
    for mixed in [false, true] {
        let mut s = scene(true, 2, 0, 100_000);
        let (noble, crown) = sovereigns_near(&s.sim, s.from);
        let (cell, from) = (s.cell, s.from);
        let ctx = s.sim.context_mut();
        let dealer = Account::Group(ctx.world.get_mut::<GroupTable>().add_wholesaler(from));
        ctx.world.get_mut::<MarketStore>().price[cell] = 2_500;
        assert!(consign_sovereign(ctx, cell, crown, 1, 2_500));
        let markets = ctx.world.get_mut::<MarketStore>();
        if mixed {
            assert!(markets.consign_owned(cell, dealer, 1));
        } else {
            assert!(consign_sovereign(ctx, cell, noble, 1, 2_500));
        }
        s.contract(DeliveryTerm::SupplierCarries, 1, 1, 0);
        s.turn();
        let world = s.sim.world();
        let sold = |owner: Account| -> Vec<(Account, i64, i64)> {
            world
                .journal
                .goods()
                .iter()
                .filter(|g| g.seller == owner)
                .map(|g| (g.buyer, g.qty, g.value))
                .collect()
        };
        assert_eq!((sold(noble), sold(crown)), (vec![], vec![]));
        let markets = world.get::<MarketStore>();
        assert_eq!(markets.owned_by(cell, crown), 1);
        let bought = if mixed {
            vec![(Account::Group(SELLER), 1, 2_500)]
        } else {
            assert_eq!(markets.owned_by(cell, noble), 1);
            vec![]
        };
        assert_eq!(sold(dealer), bought, "mixed {mixed}");
        assert_eq!(markets.owned_units(cell), 0);
    }
}
