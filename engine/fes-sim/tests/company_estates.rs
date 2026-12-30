//! What becomes of a merchant's stake on bankruptcy (NC14).
use crate::common::companies::{merchants, plant, Plant};
use crate::common::eras::fund;
use crate::common::metals::set_turn;
use crate::common::{assert_saved_and_loaded, build_sample, saved_and_loaded};
use fes_sim::agents::cargo::merchant_holder;
use fes_sim::agents::companies::{Companies, CompanyKind, Member};
use fes_sim::agents::groups::{KIND_COMPANY, KIND_MERCHANT_ESTATE, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::intermediation::partnership::Liability::{self, Limited, Unlimited};
use fes_sim::agents::intermediation::{Debt, DebtKind};
use fes_sim::agents::merchant_vehicles::PACK;
use fes_sim::agents::production::upkeep::pass_on_dividends;
use fes_sim::agents::{AgentTable, CargoTable, ContractTable, GroupTable};
use fes_sim::clock::WEEKS_PER_YEAR;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::companies::entry_mut;
use fes_sim::testing::merchant_exits::{pay_estates, settle_bankruptcy};
use fes_sim::world::node_currency;
use fes_sim::Simulation;

const WEEK: i32 = 8;

struct Case {
    sim: Simulation,
    row: i32,
    home: i32,
    owner: i32,
}

impl Case {
    fn new(kind: u8) -> Self {
        let mut sim = build_sample(&["company.estate_years,1"]);
        set_turn(&mut sim, WEEK);
        let groups = sim.world().get::<GroupTable>();
        let agents = sim.world().get::<AgentTable>();
        let row = merchants(&sim)
            .find(|&m| {
                let owner = agents.group[m as usize] as usize;
                groups.kind.get(owner) == Some(&kind) && groups.is_player[owner] == 0
            })
            .expect("a merchant of that kind of owner");
        let at = row as usize;
        let (home, owner) = (agents.home[at], agents.group[at]);
        let world = &mut sim.context_mut().world;
        let agents = world.get_mut::<AgentTable>();
        agents.node[at] = home;
        agents.vehicle[at] = PACK;
        let coins = agents.cash[at];
        transfer(
            world,
            Account::Merchant(row),
            Account::Households(home),
            coins,
            TransferKind::Transfer,
        );
        world.get_mut::<CargoTable>().clear(merchant_holder(row));
        Self {
            sim,
            row,
            home,
            owner,
        }
    }

    fn group(&mut self, kind: u8) -> i32 {
        self.sim
            .context_mut()
            .world
            .get_mut::<GroupTable>()
            .add(kind, self.home, -1, 0, false)
    }

    /// The merchant's stake and loss base differ.
    fn found(&mut self, others: Vec<(Account, i64, Liability)>) -> i32 {
        let mut members = vec![(Account::Merchant(self.row), 30, Unlimited)];
        members.extend(others);
        let plan = Plant {
            members,
            cash: 100,
            ..Plant::default()
        };
        let group = plant(&mut self.sim, self.home, plan);
        entry_mut(&mut self.sim.context_mut().world, group).members[0].base = 60;
        group
    }

    fn members(&self, company: i32) -> &[Member] {
        &self
            .sim
            .world()
            .get::<Companies>()
            .get(company)
            .unwrap()
            .members
    }

    fn owes(&mut self, kind: DebtKind, creditor: i32, outstanding: i64) {
        let debt = Debt {
            debtor: Account::Merchant(self.row),
            creditor: Account::Group(creditor),
            currency: node_currency(self.sim.context().services.get(), self.home),
            kind,
            accrual_turn: self.sim.turn() - 1,
            row: Some(self.row),
            outstanding,
        };
        self.sim
            .context_mut()
            .world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .push(debt);
    }

    fn settle(&mut self) {
        settle_bankruptcy(self.sim.context_mut(), self.row);
    }

    fn week(&mut self, turn: i32) {
        set_turn(&mut self.sim, turn);
        pay_estates(self.sim.context_mut());
    }

    fn dividend(&mut self, company: i32, coins: i64, payee: Account) {
        let before = payee.spendable(self.sim.world()).unwrap();
        let ctx = self.sim.context_mut();
        let mut dividends = vec![0; ctx.world.get::<GroupTable>().count()];
        dividends[company as usize] = coins;
        let services = &ctx.services;
        pass_on_dividends(
            &mut ctx.world,
            services.get(),
            services.get(),
            &services.database,
            &dividends,
        );
        assert_eq!(payee.spendable(self.sim.world()), Some(before + coins / 2));
    }
}

fn inherited(group: i32) -> Member {
    Member {
        holder: Account::Group(group),
        stake: 30,
        base: 60,
        liability: Limited,
        estate_since: -1,
    }
}

#[test]
fn an_estate_with_a_stake_does_not_end_and_shares_its_dividend() {
    let mut c = Case::new(KIND_PRIVATE_ENTERPRISE);
    let upkeep = c.group(KIND_COMPANY);
    let wages = c.group(KIND_COMPANY);
    let company = c.found(vec![]);
    c.owes(DebtKind::OwnUpkeep, upkeep, 30);
    c.owes(DebtKind::Wage, wages, 20);
    c.settle();
    let Account::Group(estate) = c.members(company)[0].holder else {
        panic!("expected an estate")
    };
    assert_eq!(
        c.sim.world().get::<GroupTable>().kind[estate as usize],
        KIND_MERCHANT_ESTATE
    );
    let member = Member {
        estate_since: WEEK,
        ..inherited(estate)
    };
    assert_eq!(c.members(company), std::slice::from_ref(&member));
    c.week(WEEK + 1);
    c.sim = saved_and_loaded(&c.sim);
    c.dividend(company, 60, Account::Group(estate));
    c.week(WEEK + 2);
    let cash = &c.sim.world().get::<GroupTable>().cash;
    assert_eq!(
        (
            cash[wages as usize],
            cash[upkeep as usize],
            cash[estate as usize]
        ),
        (20, 10, 0)
    );
    assert_eq!(c.members(company), [member]);
    c.dividend(company, 40, Account::Group(estate));
    c.week(WEEK + 3);
    assert_eq!(c.sim.world().get::<GroupTable>().cash[upkeep as usize], 30);
    assert_eq!(c.members(company), [inherited(c.owner)]);
}

#[test]
fn the_family_that_is_a_member_already_gets_the_stake_added() {
    let mut c = Case::new(KIND_PRIVATE_ENTERPRISE);
    let company = c.found(vec![(Account::Group(c.owner), 10, Unlimited)]);
    c.owes(DebtKind::OwnUpkeep, c.owner, 10);
    c.settle();
    let Account::Group(estate) = c.members(company)[0].holder else {
        panic!("expected an estate")
    };
    fund(&mut c.sim, estate as usize, 10);
    c.week(WEEK + 1);
    assert_eq!(
        c.members(company),
        [Member {
            stake: 40,
            base: 70,
            liability: Unlimited,
            ..inherited(c.owner)
        }]
    );
    assert_saved_and_loaded(&c.sim);
}

#[test]
fn a_family_that_was_no_member_enters_limited() {
    let mut c = Case::new(KIND_PRIVATE_ENTERPRISE);
    let other = Account::Group(c.group(KIND_PRIVATE_ENTERPRISE));
    let company = c.found(vec![(other, 20, Unlimited)]);
    c.owes(DebtKind::OwnUpkeep, c.owner, 10);
    c.settle();
    c.week(WEEK + WEEKS_PER_YEAR);
    let members = c.members(company);
    assert_eq!(members.len(), 2);
    assert_eq!(members[0].holder, other);
    assert_eq!(members[1], inherited(c.owner));
    assert_eq!(
        c.sim.world().get::<Companies>().get(company).unwrap().kind,
        CompanyKind::General
    );
}

#[test]
fn a_company_of_the_opening_world_and_another_estate_get_none() {
    let mut c = Case::new(KIND_COMPANY);
    let a = Account::Group(c.group(KIND_PRIVATE_ENTERPRISE));
    let b = Account::Group(c.group(KIND_PRIVATE_ENTERPRISE));
    let estate = Account::Group(c.group(KIND_MERCHANT_ESTATE));
    let company = c.found(vec![
        (a, 10, Unlimited),
        (estate, 90, Limited),
        (b, 20, Limited),
    ]);
    c.settle();
    let parts: Vec<_> = c
        .members(company)
        .iter()
        .map(|m| (m.holder, m.stake, m.base, m.liability))
        .collect();
    assert_eq!(
        parts,
        [
            (a, 20, 30, Unlimited),
            (estate, 90, 90, Limited),
            (b, 40, 60, Limited)
        ]
    );
}

#[test]
fn without_an_estate_the_stake_passes_in_the_same_week() {
    let mut c = Case::new(KIND_PRIVATE_ENTERPRISE);
    let company = c.found(vec![]);
    let groups = c.sim.world().get::<GroupTable>().count();
    c.settle();
    assert_eq!(c.members(company), [inherited(c.owner)]);
    assert_eq!(c.sim.world().get::<GroupTable>().count(), groups);
}

#[test]
fn the_players_family_cannot_inherit_a_founders_stake() {
    let mut c = Case::new(KIND_PRIVATE_ENTERPRISE);
    c.sim.context_mut().world.get_mut::<GroupTable>().is_player[c.owner as usize] = 1;
    let other = Account::Group(c.group(KIND_PRIVATE_ENTERPRISE));
    let company = c.found(vec![(other, 20, Unlimited)]);
    c.settle();
    let members = c.members(company);
    assert_eq!(members.len(), 1);
    assert_eq!(
        (members[0].holder, members[0].stake, members[0].base),
        (other, 50, 80)
    );
}

#[test]
fn a_company_whose_last_member_is_gone_pays_the_households() {
    let mut c = Case::new(KIND_COMPANY);
    let company = c.found(vec![]);
    c.settle();
    assert!(c.members(company).is_empty());
    c.dividend(company, 100, Account::Households(c.home));
}

#[test]
fn an_old_estate_does_not_take_a_new_stake_without_a_new_batch() {
    let mut c = Case::new(KIND_PRIVATE_ENTERPRISE);
    let first = c.found(vec![]);
    c.owes(DebtKind::OwnUpkeep, c.owner, 10);
    c.settle();
    let estate = c.members(first)[0].clone();
    c.week(WEEK + 1);
    let second = c.found(vec![]);
    c.settle();
    assert_eq!(c.members(second), [inherited(c.owner)]);
    assert_eq!(c.members(first), [estate]);
    assert_saved_and_loaded(&c.sim);
}

#[test]
fn each_stake_expires_in_its_own_week_and_a_family_in_another_company_is_skipped() {
    let mut c = Case::new(KIND_PRIVATE_ENTERPRISE);
    let first = c.found(vec![]);
    c.owes(DebtKind::OwnUpkeep, c.owner, 10);
    c.settle();
    c.week(WEEK + 1);
    let second = c.found(vec![]);
    c.owes(DebtKind::OwnUpkeep, c.owner, 10);
    c.settle();
    assert_saved_and_loaded(&c.sim);
    let limit = WEEK + WEEKS_PER_YEAR;
    c.week(limit - 1);
    assert_eq!(c.members(first)[0].estate_since, WEEK);
    assert_eq!(c.members(second)[0].estate_since, WEEK + 1);
    c.week(limit);
    assert_eq!(c.members(first), [inherited(c.owner)]);
    assert_eq!(c.members(second)[0].estate_since, WEEK + 1);
    c.week(limit + 1);
    assert!(c.members(second).is_empty());
    assert_eq!(c.members(first), [inherited(c.owner)]);
    assert_saved_and_loaded(&c.sim);
}

use fes_sim::agents::asset_prices::households_holder;
use fes_sim::agents::companies::shares::{merchant_holder as stock_holder, CompanyShareTable};
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::intermediation::partnership::StakeForm;
use fes_sim::agents::PurseState;

impl Case {
    fn stock(&mut self) -> i32 {
        let company = plant(
            &mut self.sim,
            self.home,
            Plant {
                kind: CompanyKind::JointStock,
                cash: 20_000,
                ..Plant::default()
            },
        );
        let world = &mut self.sim.context_mut().world;
        let entry = entry_mut(world, company);
        entry.form = StakeForm::Traded;
        entry.shares = 200;
        world
            .get_mut::<CompanyShareTable>()
            .add(company, stock_holder(self.row), 200);
        company
    }

    fn no_bids(&mut self, turn: i32) {
        let ctx = self.sim.context_mut();
        let conf = &ctx.services.database.config.clone();
        let offers = ctx.services.get_mut::<BondOffers>();
        fes_sim::agents::bond_desk::offers_of(offers, &ctx.world, conf, turn);
        offers.houses.fill(0);
        self.week(turn);
    }
}

#[test]
fn an_estate_with_200_shares_and_no_buyer_lives_on_and_passes_on_the_dividend() {
    let mut c = Case::new(KIND_PRIVATE_ENTERPRISE);
    let upkeep = c.group(KIND_COMPANY);
    let company = c.stock();
    c.owes(DebtKind::OwnUpkeep, upkeep, 30);
    c.settle();
    let table = c.sim.world().get::<CompanyShareTable>();
    let estate = table.holder[0];
    assert_eq!(table.since, [WEEK]);
    assert_eq!(
        c.sim.world().get::<GroupTable>().kind[estate as usize],
        KIND_MERCHANT_ESTATE
    );
    c.no_bids(WEEK + 1);
    c.sim = saved_and_loaded(&c.sim);
    c.dividend(company, 60, Account::Group(estate));
    c.no_bids(WEEK + 2);
    assert_eq!(Account::Group(upkeep).spendable(c.sim.world()), Some(30));
    assert_eq!(
        c.sim
            .world()
            .get::<CompanyShareTable>()
            .held(company, c.owner),
        200
    );
    assert_saved_and_loaded(&c.sim);
}

#[test]
fn unsold_shares_of_an_estate_go_to_the_family_or_the_households() {
    for kind in [KIND_PRIVATE_ENTERPRISE, KIND_COMPANY] {
        let mut c = Case::new(kind);
        let group = c.stock();
        let nation = c.sim.world().get::<PurseState>().node_float[c.home as usize];
        let heir = if kind == KIND_PRIVATE_ENTERPRISE {
            plant(
                &mut c.sim,
                c.home,
                Plant {
                    members: vec![(Account::Group(c.owner), 50, Limited)],
                    ..Plant::default()
                },
            );
            c.owner
        } else {
            households_holder(nation)
        };
        c.settle();
        assert_eq!(
            c.sim.world().get::<CompanyShareTable>().held(group, heir),
            200
        );
        assert_saved_and_loaded(&c.sim);
    }
}

#[test]
fn an_estate_sells_only_what_the_households_can_pay_for() {
    let mut c = Case::new(KIND_PRIVATE_ENTERPRISE);
    let upkeep = c.group(KIND_COMPANY);
    let group = c.stock();
    c.owes(DebtKind::OwnUpkeep, upkeep, 50_000);
    c.settle();
    let price = fes_sim::testing::companies::share_values(c.sim.context(), group)
        .1
        .unwrap();
    let estate = c.sim.world().get::<CompanyShareTable>().holder[0];
    let ctx = c.sim.context_mut();
    let conf = &ctx.services.database.config.clone();
    let offers = ctx.services.get_mut::<BondOffers>();
    fes_sim::agents::bond_desk::offers_of(offers, &ctx.world, conf, WEEK + 1);
    offers.houses.fill(0);
    offers.houses[c.home as usize] = price * 3 + 1;
    c.week(WEEK + 1);
    assert_eq!(
        c.sim.world().get::<CompanyShareTable>().held(group, estate),
        197
    );
    assert_eq!(
        Account::Group(upkeep).spendable(c.sim.world()),
        Some(3 * price)
    );
}
