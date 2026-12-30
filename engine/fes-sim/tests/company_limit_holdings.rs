//! A stopped company's securities before and at the sale limit (NC26).
use crate::common::build_sample;
use crate::common::companies::{add_workshop, families, plant, Plant, WORKSHOP};
use crate::common::credibility::records_since;
use crate::common::metals::set_turn;
use fes_sim::agents::asset_prices::households_holder;
use fes_sim::agents::companies::Companies;
use fes_sim::agents::companies::CompanyState::{self, Bankrupt, WindingUp};
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::private_banks::fund::{subscribe, units_held, FundTable};
use fes_sim::agents::{BondTable, GroupTable, PrivateBanks, ShareTable};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::stand;
use fes_sim::world::NodeBanks;
use fes_sim::{Simulation, TurnPipeline};

fn company() -> (Simulation, i32, i32, i32, i32) {
    let mut sim = build_sample(&[]);
    let issuer = families(&sim).next().unwrap();
    let node = sim.world().get::<GroupTable>().node[issuer as usize];
    let services = &sim.context().services;
    let nation = services.get::<NodeBanks>().nation_of(services.get(), node);
    let group = plant(
        &mut sim,
        node,
        Plant {
            cash: 1_000,
            ..Plant::default()
        },
    );
    (sim, group, issuer, node, nation)
}

fn advance(sim: &mut Simulation, group: i32, state: CompanyState, week: i32) {
    stand(&mut sim.context_mut().world, group, (state, false));
    set_turn(sim, week);
    TurnPipeline::new(Vec::new())
        .advance(sim.context_mut())
        .unwrap();
}

#[test]
fn a_bond_goes_to_the_households_with_its_unpaid_interest() {
    for state in [Bankrupt, WindingUp] {
        let (mut sim, group, issuer, node, _) = company();
        let bonds = sim.context_mut().world.get_mut::<BondTable>();
        let row = bonds.push_holding(issuer, !group, 1);
        bonds.interest[row] = 50;
        bonds.behind_weeks[row] = 1;
        advance(&mut sim, group, state, 155);
        assert_eq!(sim.world().get::<BondTable>().holder[row], !group);
        assert!(sim.world().get::<Companies>().get(group).is_some());
        advance(&mut sim, group, state, 156);
        let bonds = sim.world().get::<BondTable>();
        assert_eq!(
            (
                bonds.holder[row],
                bonds.face[row],
                bonds.interest[row],
                bonds.behind_weeks[row]
            ),
            (node, 1, 50, 1)
        );
        set_turn(&mut sim, 157);
        TurnPipeline::new(vec![Box::new(CreditSystem::default())])
            .advance(sim.context_mut())
            .unwrap();
        assert!(records_since(&sim, 0)
            .iter()
            .any(
                |&(payer, payee, amount, kind)| payer == Account::Group(issuer)
                    && payee == Account::Households(node)
                    && kind == TransferKind::Interest
                    && amount >= 50
            ));
    }
}

#[test]
fn shares_and_units_join_existing_household_holdings_without_a_sale_at_the_limit() {
    for state in [Bankrupt, WindingUp] {
        let (mut sim, group, issuer, node, nation) = company();
        let shop = add_workshop(&mut sim, node, issuer, WORKSHOP) as i32;
        let homes = households_holder(nation);
        let world = &mut sim.context_mut().world;
        let shares = world.get_mut::<ShareTable>();
        shares.add(shop, homes, 2);
        shares.add(shop, group, 1);
        let bank = world.get::<PrivateBanks>().postal[nation as usize];
        let fund = world.get::<FundTable>().of_bank(bank).unwrap();
        let owner = Account::Group(group);
        let payee = Account::Households(node);
        let units = subscribe(world, fund, owner, 1_000);
        assert!(units > 0);
        assert!(subscribe(world, fund, payee, 1_000) > 0);
        let held = units_held(world, fund, payee);
        let total = world.get::<FundTable>().units[fund];
        advance(&mut sim, group, state, 156);
        let world = sim.world();
        let shares = world.get::<ShareTable>();
        assert_eq!(shares.held(shop, group), 0);
        assert_eq!(shares.held(shop, homes), 3);
        assert_eq!(units_held(world, fund, owner), 0);
        assert_eq!(units_held(world, fund, payee), held + units);
        assert_eq!(world.get::<FundTable>().units[fund], total);
    }
}

#[test]
fn a_stopped_company_redeems_units_before_the_limit() {
    for state in [Bankrupt, WindingUp] {
        let (mut sim, group, _, _, nation) = company();
        let world = &mut sim.context_mut().world;
        let bank = world.get::<PrivateBanks>().postal[nation as usize];
        let fund = world.get::<FundTable>().of_bank(bank).unwrap();
        let owner = Account::Group(group);
        let total = world.get::<FundTable>().units[fund];
        assert!(subscribe(world, fund, owner, 1_000) > 0);
        advance(&mut sim, group, state, 1);
        assert_eq!(units_held(sim.world(), fund, owner), 0);
        assert_eq!(sim.world().get::<FundTable>().units[fund], total);
        assert!(records_since(&sim, 0)
            .iter()
            .any(|r| r.0 == Account::BankFund(bank) && r.1 == owner && r.2 > 0));
    }
}

#[test]
fn an_issuer_buys_back_a_single_share_before_the_limit() {
    for state in [Bankrupt, WindingUp] {
        let (mut sim, group, issuer, node, _) = company();
        let shop = add_workshop(&mut sim, node, issuer, WORKSHOP) as i32;
        let world = &mut sim.context_mut().world;
        world.get_mut::<ShareTable>().add(shop, group, 1);
        fes_sim::stats::transfer(
            world,
            Account::Genesis,
            Account::Group(issuer),
            1_000_000,
            TransferKind::Seeding,
        );
        advance(&mut sim, group, state, 1);
        assert_eq!(sim.world().get::<ShareTable>().held(shop, group), 0);
        assert!(records_since(&sim, 0)
            .iter()
            .any(|r| r.0 == Account::Group(issuer) && r.1 == Account::Group(group) && r.2 > 0));
    }
}

#[test]
fn one_unit_worth_less_than_a_coin_waits_then_passes_in_full() {
    for state in [Bankrupt, WindingUp] {
        let (mut sim, group, _, node, nation) = company();
        let world = &mut sim.context_mut().world;
        let bank = world.get::<PrivateBanks>().postal[nation as usize];
        let fund = world.get::<FundTable>().of_bank(bank).unwrap();
        let owner = Account::Group(group);
        let homes = Account::Households(node);
        let held = units_held(world, fund, homes);
        world.get_mut::<FundTable>().price[fund] = fes_core::Fx::ONE_RAW;
        assert_eq!(subscribe(world, fund, owner, 1), 1);
        world.get_mut::<FundTable>().price[fund] = fes_core::Fx::ONE_RAW / 2;
        let total = world.get::<FundTable>().units[fund];
        advance(&mut sim, group, state, 155);
        assert_eq!(units_held(sim.world(), fund, owner), 1);
        assert!(sim.world().get::<Companies>().get(group).is_some());
        advance(&mut sim, group, state, 156);
        assert_eq!(units_held(sim.world(), fund, owner), 0);
        assert_eq!(units_held(sim.world(), fund, homes), held + 1);
        assert_eq!(sim.world().get::<FundTable>().units[fund], total);
    }
}
