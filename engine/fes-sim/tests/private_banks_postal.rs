//! The postal network (Plan 4a Task 5): post offices, postage, money orders and bills payable at the
//! post.
use crate::common;
use crate::consignment_bills::{scene, Scene};
use crate::private_banks_founding::refused;

use common::banks::{assert_full_reserve, player_at_branch};
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_sim::agents::credit::{draw_bill, BillTerms};
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::facilities::OWNER_BANK;
use fes_sim::agents::private_banks::postal::{
    collect_postage, has_post_office, send_order, OrderError,
};
use fes_sim::agents::{
    AgentTable, BillRoom, FacilityTable, GroupTable, MoneyOrders, PlayerState, PrivateBanks,
    PurseState,
};
use fes_sim::commands::private_bank::SendMoneyOrder;
use fes_sim::economy::{HouseholdCash, HouseholdState};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable, WorldState};
use fes_sim::{Command, CommandResult, RejectCode, SimContext, Simulation, System};

const NATION: usize = 1;

/// The places of a nation with a post office.
fn offices(sim: &Simulation, nation: usize) -> Vec<i32> {
    let mut places = sim.world().get::<PurseState>().nation_nodes[nation].clone();
    places.retain(|&node| has_post_office(sim.world(), node));
    places
}

fn postal_bank(sim: &Simulation) -> i32 {
    sim.world().get::<PrivateBanks>().postal[NATION]
}

/// The player at a branch of the nation, and another place there with a post office.
fn sender() -> (Simulation, Account, i32, i32) {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    let from = sim.world().get::<PlayerState>().node;
    let continent = sim.context().services.get::<NodeTable>().continent[from as usize];
    let others = offices(&sim, NATION);
    let to = *others.iter().find(|&&node| node != from).expect("a place");
    (sim, Account::Player(continent), from, to)
}

#[test]
fn village_has_a_post_office_but_no_bank_branch() {
    let mut sim = build_sample(&[]);
    let nodes = sim.context().services.get::<NodeTable>();
    let seats = sim.context().services.get::<NodeBanks>();
    let village = offices(&sim, NATION)
        .into_iter()
        .find(|&node| seats.branch_nation(nodes, node) < 0)
        .expect("a place without a branch");
    let world = &mut sim.context_mut().world;
    assert!(!has_post_office(world, -1));
    for node in 0..world.get::<HouseholdState>().population.len() {
        let people = world.get::<HouseholdState>().population[node];
        assert!(people > 0 || !has_post_office(world, node as i32), "{node}");
    }
    world.get_mut::<HouseholdState>().population.fill(0);
    assert!(!has_post_office(world, village), "nobody lives there");
}

#[test]
fn postage_follows_population() {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    let places = world.get::<PurseState>().nation_nodes.clone();
    let population = &mut world.get_mut::<HouseholdState>().population;
    population.fill(0);
    for (nodes, people) in places.iter().zip([200_000, 100_000]) {
        let share = people / nodes.len() as i64;
        for &node in nodes {
            population[node as usize] = share;
        }
        population[nodes[0] as usize] += people - share * nodes.len() as i64;
    }
    world.get_mut::<HouseholdCash>().cash.fill(100_000_000);
    world.journal.clear();
    collect_postage(world, &ctx.services);
    let postage = [0, 1].map(|nation| {
        let bank = Account::Group(world.get::<PrivateBanks>().postal[nation]);
        let records = world.journal.records().iter();
        let paid = records.filter(|r| r.payee == bank && matches!(r.payer, Account::Households(_)));
        paid.map(|r| r.amount).sum::<i64>()
    });
    assert_eq!(postage, [40_000, 20_000], "200 for every 1000 people");
}

#[test]
fn postage_is_capped_by_what_the_payer_holds() {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    world.get_mut::<HouseholdCash>().cash.fill(1);
    world.get_mut::<HouseholdState>().population.fill(5_000);
    world.get_mut::<GroupTable>().cash.fill(0);
    world.journal.clear();
    collect_postage(world, &ctx.services);
    let records = world.journal.records();
    assert!(!records.is_empty());
    let one_coin = |r: &fes_sim::stats::Record| r.amount == 1 && r.kind == TransferKind::Fee;
    assert!(records.iter().all(one_coin));
    let cash = &world.get::<HouseholdCash>().cash;
    assert!(cash.iter().all(|&cash| cash >= 0));
}

#[test]
fn money_order_holds_the_coins_in_full() {
    let (mut sim, player, from, to) = sender();
    let bank = postal_bank(&sim);
    let ctx = sim.context_mut();
    let before = player.spendable(&ctx.world).unwrap();
    send_order(ctx, player, from, to, 300).expect("sent");
    assert_eq!(player.spendable(&ctx.world), Some(before - 303));
    let transit = Account::PostalTransit(bank);
    assert_eq!(transit.spendable(sim.world()), Some(300));
    // Merchants send orders of their own in the weeks that follow.
    let waiting = |sim: &Simulation| {
        let orders = sim.world().get::<MoneyOrders>();
        let all = orders.from.iter().zip(&orders.amount);
        let own = all.filter(|&(&from, _)| from == player);
        own.map(|(_, &amount)| amount).collect::<Vec<_>>()
    };
    assert_full_reserve(&sim, "an order under way");
    assert_conserved(&sim, "an order under way");
    assert_saved_and_loaded(&sim);

    for _ in 0..3 {
        sim.step().expect("step");
        assert_eq!(waiting(&sim), [300], "the player is not there");
        assert_full_reserve(&sim, "an order that waits");
        assert_conserved(&sim, "an order that waits");
    }
    sim.context_mut().world.get_mut::<PlayerState>().node = to;
    sim.step().expect("step");
    assert!(waiting(&sim).is_empty());
    let records = sim.world().journal.records();
    let mut collected = records
        .iter()
        .filter(|r| r.payer == transit && r.payee == player);
    assert_eq!(collected.next().map(|r| r.amount), Some(300));
    assert_full_reserve(&sim, "the order is paid out");
    assert_conserved(&sim, "the order is paid out");
}

#[test]
fn money_order_across_nations_is_refused() {
    let (mut sim, player, from, to) = sender();
    let abroad = offices(&sim, 0)[0];
    let ctx = sim.context_mut();
    let sent =
        |ctx: &mut SimContext, to: i32, amount: i64| send_order(ctx, player, from, to, amount);
    assert_eq!(sent(ctx, abroad, 10), Err(OrderError::OtherNation));
    assert_eq!(sent(ctx, from, 10), Err(OrderError::NoPostOffice));
    assert_eq!(sent(ctx, -1, 10), Err(OrderError::NoPostOffice));
    assert_eq!(sent(ctx, to, 0), Err(OrderError::NoAmount));
    assert_eq!(sent(ctx, to, i64::MAX), Err(OrderError::NoFunds));
    assert!(ctx.world.get::<MoneyOrders>().amount.is_empty());
}

#[test]
fn order_fee_is_income_of_the_postal_bank() {
    let (mut sim, player, _, to) = sender();
    let bank = Account::Group(postal_bank(&sim));
    let before = bank.spendable(sim.world()).unwrap();
    let order = |amount| SendMoneyOrder {
        to_node: to,
        amount,
    };
    let held = player.spendable(sim.world()).unwrap();
    let refused = order(held).validate(sim.context());
    let code = refused.reject().map(|reason| reason.code);
    assert_eq!(code, Some(RejectCode::NoFunds), "the fee comes on top");
    assert_eq!(order(300).validate(sim.context()), CommandResult::Ok);
    order(300).apply(sim.context_mut());
    assert_eq!(bank.spendable(sim.world()), Some(before + 3));
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.travel_destination = to;
    assert_ne!(order(1).validate(sim.context()), CommandResult::Ok);
}

#[test]
fn groups_pay_postage_for_what_they_run() {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    let group = world.get::<FacilityTable>().group[0];
    world.get_mut::<GroupTable>().cash[group as usize] = 1_000_000;
    let merchants = &world.get::<AgentTable>().group;
    let rows = merchants.iter().filter(|&&g| g == group).count();
    let facilities = world.get_mut::<FacilityTable>();
    let own = facilities.group.iter().filter(|&&g| g == group).count();
    facilities.level.fill(1);
    for (seized, units) in [(false, own + rows), (true, own + rows - 1)] {
        if seized {
            world.get_mut::<FacilityTable>().owner[0] = OWNER_BANK;
        }
        world.journal.clear();
        collect_postage(world, &ctx.services);
        let records = world.journal.records().iter();
        let paid = records.filter(|r| r.payer == Account::Group(group));
        assert_eq!(paid.map(|r| r.amount).sum::<i64>(), 100 * units as i64);
    }
}

#[test]
fn a_save_with_money_orders_that_cannot_be_paid_is_refused() {
    let orders = |from: fn(i32, i32) -> Account, amounts: &'static [i64], transit: i64| {
        move |world: &mut WorldState| {
            let banks = world.get::<PrivateBanks>();
            let account = from(banks.postal[0], banks.trade[0]);
            let to = world.get::<PurseState>().nation_nodes[0][0];
            let orders = world.get_mut::<MoneyOrders>();
            orders.from = vec![account; amounts.len()];
            orders.to_node = vec![to; amounts.len()];
            orders.amount = amounts.to_vec();
            orders.due_turn = vec![0; amounts.len()];
            orders.transit[0] = transit;
        }
    };
    let player = |_, _| Account::Player(0);
    assert!(!refused(orders(player, &[5, 6], 11)));
    assert!(refused(orders(player, &[5, 6], 10)));
    assert!(refused(orders(player, &[i64::MAX, 100], i64::MAX)));
    assert!(
        refused(orders(|_, _| Account::Player(1), &[5], 5)),
        "foreign"
    );
    assert!(refused(orders(
        |post, _| Account::PostalTransit(post),
        &[5],
        5
    )));
    assert!(refused(orders(
        |_, trade| Account::BankGuarantee(trade),
        &[5],
        5
    )));
}

/// A bill of 100 held by the guild that the post office at the issuer's place collects, due now.
fn bill_at_the_post(issuer_cash: i64) -> (Scene, u64) {
    let mut s = scene();
    let ctx = s.sim.context_mut();
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    let terms = BillTerms {
        units: 10,
        face: 100,
        recourse: true,
        guarantor: -1,
        payable_at: s.borrower.node(&ctx.world),
    };
    let guild = Account::Group(s.guild);
    let id = draw_bill(ctx, s.cell, s.borrower, guild, terms).expect("a bill");
    let turn = ctx.turn();
    ctx.world.get_mut::<BillRoom>().secured[0].due = turn;
    ctx.world.get_mut::<FacilityTable>().cash[f as usize] = issuer_cash;
    assert_saved_and_loaded(&s.sim);
    (s, id)
}

#[test]
fn bill_payable_at_the_post_is_collected_not_guaranteed() {
    for (issuer_cash, collected, fee) in [(200, 100, 1), (0, 0, 0)] {
        let (mut s, id) = bill_at_the_post(issuer_cash);
        let ctx = s.sim.context_mut();
        CreditSystem::default().execute(ctx).unwrap();
        let guild = Account::Group(s.guild);
        assert_eq!(guild.spendable(&ctx.world), Some(collected));
        assert_eq!(s.bank.spendable(&ctx.world), Some(98 + fee));
        let bills = &ctx.world.get::<BillRoom>().secured;
        let left = bills.iter().find(|bill| bill.id == id);
        assert_eq!(left.map_or(0, |bill| bill.balance), 100 - collected);
    }
}

#[test]
fn a_bankrupt_workshops_collection_fee_falls_on_unlimited_members_only() {
    use common::companies::{plant, Plant};
    use fes_sim::agents::companies::CompanyState::Bankrupt;
    use fes_sim::agents::facilities::OWNER_NPC;
    use fes_sim::agents::intermediation::partnership::Liability::{Limited, Unlimited};
    use fes_sim::testing::companies::stand;

    for (liability, fee) in [(Unlimited, 1), (Limited, 0)] {
        let (mut s, _) = bill_at_the_post(200);
        let Account::Facility(f) = s.borrower else {
            unreachable!()
        };
        let member = Account::Group(s.buyer);
        let seat = s.borrower.node(s.sim.world());
        let company = Plant {
            members: vec![(member, 100, liability)],
            ..Plant::default()
        };
        let group = plant(&mut s.sim, seat, company);
        let ctx = s.sim.context_mut();
        stand(&mut ctx.world, group, (Bankrupt, false));
        let facilities = ctx.world.get_mut::<FacilityTable>();
        facilities.owner[f as usize] = OWNER_NPC;
        facilities.group[f as usize] = group;
        CreditSystem::default().execute(ctx).unwrap();
        assert_eq!(s.borrower.spendable(&ctx.world), Some(100));
        assert_eq!(member.spendable(&ctx.world), Some(120 - fee));
        assert_eq!(s.bank.spendable(&ctx.world), Some(98 + fee));
    }
}
