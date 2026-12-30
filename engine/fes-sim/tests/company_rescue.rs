//! An open company can keep a workshop by paying the whole gap (NC25).
use crate::common::bank_kit::refs;
use crate::common::companies::{add_workshop, families, plant, Plant};
use crate::common::eras::fund;
use crate::common::metals::set_turn;
use crate::common::{fiscal::systems_of, sample_config};
use fes_data::money::SILVER_PER_GOLD as GOLD;
use fes_sim::agents::asset_prices::{asking_price, households_holder, share_fundamental};
use fes_sim::agents::bank_system::BankSystem;
use fes_sim::agents::companies::{Companies, CompanyState};
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC};
use fes_sim::agents::production::bankruptcy::go_bankrupt;
use fes_sim::agents::share_capital::ShareCapital;
use fes_sim::agents::{FacilityTable, GroupTable, IncomeTaxState, NpcLoanTable, ShareTable};
use fes_sim::testing::companies::{bond_evidence_agrees, entry_mut};
use fes_sim::testing::run_alone;
use fes_sim::Simulation;

const DUE: i64 = 30 * GOLD;

struct Mill {
    sim: Simulation,
    group: i32,
    f: usize,
    nation: i32,
}

impl Mill {
    fn new(coins: i64) -> Self {
        let mut sim = systems_of(&sample_config(&[]), &[]);
        let family = families(&sim).next().unwrap();
        let node = sim.world().get::<GroupTable>().node[family as usize];
        let group = plant(&mut sim, node, Plant::default());
        fund(&mut sim, group as usize, coins);
        let f = add_workshop(&mut sim, node, group, "mill");
        let r = refs(&sim);
        let nation = r.banks.nation_of(r.nodes, node);
        let books = sim.context_mut().world.get_mut::<IncomeTaxState>();
        books.facility_start.resize(f + 1, 0);
        books.facility_dividends.resize(f + 1, 0);
        books.facility_start[f] = -17;
        Self {
            sim,
            group,
            f,
            nation,
        }
    }

    fn borrow(&mut self, balance: i64, due: i64) {
        let grace = refs(&self.sim).db.config.loan_grace_weeks;
        let loans = self.sim.context_mut().world.get_mut::<NpcLoanTable>();
        let l = loans.count();
        loans.add(self.f as i32, self.nation, balance, DUE);
        loans.overdue_weeks[l] = grace;
        loans.due[l] = due;
    }

    fn service(&mut self) {
        run_alone(&mut BankSystem, self.sim.context_mut()).unwrap();
    }

    fn loan(&self) -> Option<(i64, i64, i32)> {
        let loans = self.sim.world().get::<NpcLoanTable>();
        loans
            .find(self.f as i32)
            .map(|i| (loans.balance[i], loans.due[i], loans.overdue_weeks[i]))
    }

    fn coins(&self) -> i64 {
        self.sim.world().get::<GroupTable>().cash[self.group as usize]
    }

    fn kept(&self) {
        let shops = self.sim.world().get::<FacilityTable>();
        assert_eq!(
            (shops.owner[self.f], shops.group[self.f]),
            (OWNER_NPC, self.group)
        );
        let books = self.sim.world().get::<IncomeTaxState>();
        assert_eq!(shops.cash[self.f] - books.facility_start[self.f], 17);
    }
}

#[test]
fn a_company_with_the_coins_keeps_a_facility_whose_loan_is_overdue() {
    for balance in [DUE, 2 * DUE] {
        let mut mill = Mill::new(DUE + 7);
        let world = &mut mill.sim.context_mut().world;
        entry_mut(world, mill.group).behind = true;
        world.get_mut::<FacilityTable>().cash[mill.f] = -7;
        world.get_mut::<IncomeTaxState>().facility_start[mill.f] -= 7;
        mill.borrow(balance, 0);
        mill.service();
        mill.kept();
        assert_eq!(mill.coins(), 0);
        assert_eq!(mill.loan(), (balance > DUE).then_some((DUE, 0, 0)));
    }
}

#[test]
fn without_them_it_loses_that_facility_and_lives_on() {
    let mut mill = Mill::new(DUE - 1);
    mill.borrow(2 * DUE, 0);
    mill.service();
    let world = mill.sim.world();
    assert_eq!(world.get::<FacilityTable>().owner[mill.f], OWNER_BANK);
    assert_eq!(
        world.get::<Companies>().get(mill.group).unwrap().state,
        CompanyState::Open
    );
    assert_eq!(mill.coins(), DUE - 1);
}

#[test]
fn a_rescue_with_a_consolidation_pays_both_or_nothing() {
    for coins in [34 * GOLD, 35 * GOLD - 1, 35 * GOLD] {
        let mut mill = Mill::new(coins);
        let f = mill.f;
        // Keep positive equity so consolidation is due at the minimum share price.
        let debt = asking_price(mill.sim.world(), refs(&mill.sim), f) - 1;
        assert!(debt > DUE);
        mill.borrow(debt, 0);
        let holder = households_holder(mill.nation);
        let sim = &mut mill.sim;
        let price = share_fundamental(sim.world(), refs(sim), f);
        assert_eq!(price, GOLD);
        let world = &mut sim.context_mut().world;
        world.get_mut::<ShareTable>().add(f as i32, holder, 25);
        let reference = &mut world.get_mut::<ShareCapital>().facility_reference;
        reference.resize(f + 1, 0);
        reference[f] = price * 10;
        mill.service();
        let world = mill.sim.world();
        let held = world.get::<ShareTable>().held(f as i32, holder);
        if coins < 35 * GOLD {
            assert_eq!((mill.coins(), held), (coins, 25));
            assert_eq!(world.get::<FacilityTable>().owner[f], OWNER_BANK);
        } else {
            mill.kept();
            assert_eq!((mill.coins(), held), (0, 2));
            assert_eq!(mill.loan(), Some((debt - DUE, 0, 0)));
        }
    }
}

#[test]
fn a_rescue_changes_no_company_tax_of_the_year() {
    for loan in [false, true] {
        let mut mill = Mill::new(100_000_000);
        if loan {
            mill.borrow(2 * DUE, DUE);
        }
        let f = mill.f;
        let db = refs(&mill.sim).db;
        let def = mill.sim.world().get::<FacilityTable>().def_index[f];
        let start = db.config.facility_start_cash[db.facilities[def as usize].tier as usize];
        go_bankrupt(mill.sim.context_mut(), f);
        mill.kept();
        assert_eq!(mill.sim.world().get::<FacilityTable>().cash[f], start);
        assert_eq!(
            mill.coins(),
            100_000_000 - start - if loan { DUE } else { 0 }
        );
        assert_eq!(mill.loan(), loan.then_some((DUE, 0, 0)));
    }
}

#[test]
fn a_rescue_in_production_is_in_the_bank_statistics() {
    let mut mill = Mill::new(100_000_000);
    mill.borrow(2 * DUE, DUE);
    set_turn(&mut mill.sim, 0);
    mill.sim.step().unwrap();
    go_bankrupt(mill.sim.context_mut(), mill.f);
    assert_eq!(mill.loan(), Some((DUE, 0, 0)));
    set_turn(&mut mill.sim, 12);
    mill.sim.step().unwrap();
    assert!(bond_evidence_agrees(mill.sim.world()));
}
