//! What members pay after a company's own coins are gone (NC11, C-ad).
use crate::common::bank_kit::{banks, cash, NATION};
use crate::common::companies::{families, merchants, plant, Plant};
use crate::common::metals::set_turn;
use crate::common::{build_sample, coin_gap, on_own_account};
use fes_sim::agents::companies::{CompanyKind, CompanyState::Bankrupt};
use fes_sim::agents::groups::{KIND_MERCHANT_ESTATE, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::intermediation::partnership::Liability::{Limited, Unlimited};
use fes_sim::agents::private_banks::deposits::{deposit, CustodyTable};
use fes_sim::agents::private_banks::postal::collect_postage;
use fes_sim::agents::{
    AgentTable, BondTable, GroupTable, IncomeTaxState, PrivateBanks, PurseState,
};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::{entry_mut, stand};
use fes_sim::{Simulation, System, TurnPipeline};

fn bankrupt(sim: &mut Simulation, seat: i32, company: Plant) -> i32 {
    let group = plant(sim, seat, company);
    stand(&mut sim.context_mut().world, group, (Bankrupt, false));
    group
}

fn settle(sim: &mut Simulation, group: i32, seat: i32, face: i64) {
    set_turn(sim, 60);
    sim.context_mut()
        .world
        .get_mut::<BondTable>()
        .add(group, seat, face);
    let gap = coin_gap(sim);
    TurnPipeline::new(Vec::new())
        .advance(sim.context_mut())
        .expect("a week");
    assert_eq!(coin_gap(sim), gap);
}

fn paid(sim: &Simulation, payer: Account, payee: Account, kind: TransferKind) -> i64 {
    sim.world()
        .journal
        .records()
        .iter()
        .filter(|r| r.payer == payer && r.payee == payee && r.kind == kind)
        .map(|r| r.amount)
        .sum()
}

#[test]
fn a_member_short_of_coins_is_made_up_by_the_others_in_order() {
    let mut sim = build_sample(&[]);
    let family = families(&sim).next().unwrap();
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    let seat = groups.node[family as usize];
    let [last, short, first] = [100, 10, 100]
        .map(|coins| Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, seat, -1, coins, false)));
    let estate = Account::Group(groups.add(KIND_MERCHANT_ESTATE, seat, -1, 100, false));
    let company = Plant {
        members: vec![
            (first, 1, Unlimited),
            (short, 2, Unlimited),
            (last, 1, Unlimited),
            (estate, 100, Limited),
        ],
        ..Plant::default()
    };
    let group = bankrupt(&mut sim, seat, company);
    entry_mut(&mut sim.context_mut().world, group).members[2].stake = 50;
    settle(&mut sim, group, seat, 100);
    let called = |member| {
        paid(
            &sim,
            member,
            Account::Group(group),
            TransferKind::ShareIssue,
        )
    };
    // The short member can pay only 10 of its 50. The first adds the missing 40 to its 25.
    assert_eq!([first, short, last, estate].map(called), [65, 10, 25, 0]);
}

#[test]
fn the_merchant_of_a_limited_partnership_pays_from_cash_then_the_vault() {
    for cash in [25, -5] {
        pay_from_cash_and_vault(cash);
    }
}

fn pay_from_cash_and_vault(in_hand: i64) {
    let mut sim = build_sample(&[]);
    let [_, trade] = banks(&sim);
    let world = sim.world();
    let homes = &world.get::<AgentTable>().home;
    let nations = &world.get::<PurseState>().node_float;
    let row = merchants(&sim)
        .find(|&row| {
            on_own_account(world, row as usize)
                && nations[homes[row as usize] as usize] == NATION as i32
        })
        .unwrap();
    let seat = homes[row as usize];
    let (merchant, house) = (Account::Merchant(row), Account::Noble(seat));
    let company = Plant {
        kind: CompanyKind::LimitedPartnership,
        members: vec![(house, 99, Limited), (merchant, 1, Unlimited)],
        ..Plant::default()
    };
    let group = bankrupt(&mut sim, seat, company);
    let world = &mut sim.context_mut().world;
    let savings = 120 - in_hand;
    world.get_mut::<AgentTable>().cash[row as usize] = savings;
    assert_eq!(deposit(world, merchant, trade, savings), savings);
    world.get_mut::<AgentTable>().cash[row as usize] = in_hand;
    IncomeTaxSystem
        .execute(sim.context_mut())
        .expect("open the tax books");
    assert_eq!(
        sim.world().get::<IncomeTaxState>().merchant_start[row as usize],
        120
    );
    settle(&mut sim, group, seat, 100);
    let called = |member| {
        paid(
            &sim,
            member,
            Account::Group(group),
            TransferKind::ShareIssue,
        )
    };
    assert_eq!([house, merchant].map(called), [0, 100]);
    assert_eq!(cash(&sim, merchant), 0);
    assert_eq!(sim.world().get::<CustodyTable>().claim(merchant, trade), 20);
    assert_eq!(
        sim.world().get::<IncomeTaxState>().merchant_start[row as usize],
        20
    );
}

#[test]
fn postage_uses_the_same_shares_and_waives_what_members_cannot_pay() {
    let mut sim = build_sample(&[]);
    let family = families(&sim).next().unwrap();
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    let seat = groups.node[family as usize];
    let [first, short, last, limited] = [80, 10, 50, 100]
        .map(|coins| Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, seat, -1, coins, false)));
    let company = Plant {
        members: vec![
            (first, 1, Unlimited),
            (short, 2, Unlimited),
            (last, 1, Unlimited),
            (limited, 100, Limited),
        ],
        cash: 300,
        facilities: 1,
        ..Plant::default()
    };
    let group = bankrupt(&mut sim, seat, company);
    let nation = sim.world().get::<PurseState>().node_float[seat as usize];
    let post = Account::Group(sim.world().get::<PrivateBanks>().postal[nation as usize]);
    let ctx = sim.context_mut();
    for expected in [[15, 0, 25, 100], [0, 0, 0, 100]] {
        collect_postage(&mut ctx.world, &ctx.services);
        let balances = [first, short, last, limited].map(|a| a.spendable(&ctx.world).unwrap());
        assert_eq!(balances, expected);
        assert_eq!(Account::Group(group).spendable(&ctx.world), Some(300));
    }
    let fees = |member| paid(&sim, member, post, TransferKind::Fee);
    assert_eq!([first, short, last, limited].map(fees), [80, 10, 50, 0]);
}
