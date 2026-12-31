//! The annual tax of a workshop belongs to its founded company (NC24).
use crate::common::companies::{add_workshop, plant, Plant, STANDINGS};
use crate::common::fiscal::systems_of;
use crate::common::land::{node, LandMap, MIDDLE};
use crate::common::metals::set_turn;
use crate::common::{coin_gap, saved_and_loaded};
use fes_sim::agents::income_tax::{close_annual_tax_window, IncomeTaxSystem};
use fes_sim::agents::intermediation::DebtKind;
use fes_sim::agents::local_rule::LocalRule;
use fes_sim::agents::research::RoyaltyYear;
use fes_sim::agents::{ContractTable, FacilityTable, GroupTable, IncomeTaxState};
use fes_sim::stats::Account;
use fes_sim::testing::companies::stand;
use fes_sim::testing::eras::book_royalties;
use fes_sim::testing::run_alone;
use fes_sim::Simulation;

struct Workshop {
    sim: Simulation,
    company: i32,
    shop: usize,
    receivers: [Account; 4],
}

impl Workshop {
    fn new(cash: i64, backing: i64) -> Self {
        let map = LandMap::new(&[
            "tax.company_permille,100",
            "noble.royal_share_permille,200",
            "noble.city_share_permille,200",
            "noble.village_share_permille,200",
        ]);
        let mut sim = systems_of(&map, &[]);
        let village = node(&sim, "x_n1_r2_c1_v1");
        let receivers = [
            Account::Noble(node(&sim, "x_n1")),
            Account::Noble(node(&sim, MIDDLE)),
            Account::Noble(village),
            Account::BankReserve(0),
        ];
        let company = plant(&mut sim, village, Plant::default());
        let shop = add_workshop(&mut sim, village, company, "mill");
        run_alone(&mut IncomeTaxSystem, sim.context_mut()).unwrap();
        let world = &mut sim.context_mut().world;
        world.get_mut::<LocalRule>().relief_step[village as usize] = 2;
        world.get_mut::<FacilityTable>().cash[shop] = cash;
        world.get_mut::<GroupTable>().cash[company as usize] = backing;
        // Profit includes what the workshop already paid out as dividends.
        world.get_mut::<IncomeTaxState>().facility_dividends[shop] = 1_000 - cash;
        Self {
            sim,
            company,
            shop,
            receivers,
        }
    }

    fn close(&mut self) -> i64 {
        let gap = coin_gap(&self.sim);
        let payer = Account::Facility(self.shop as i32);
        let paid = close_annual_tax_window(self.sim.context_mut(), payer);
        assert_eq!(coin_gap(&self.sim), gap);
        paid
    }

    fn balances(&self) -> [i64; 4] {
        self.receivers
            .map(|to| to.spendable(self.sim.world()).unwrap())
    }

    fn owed(&self) -> [i64; 4] {
        let table = self.sim.world().get::<ContractTable>();
        let mut due = [0; 4];
        for debt in &table.intermediation.debts {
            if debt.debtor == Account::Group(self.company) && debt.kind == DebtKind::AnnualTax {
                let i = self
                    .receivers
                    .iter()
                    .position(|&to| to == debt.creditor)
                    .unwrap();
                assert_eq!(due[i], 0, "one claim per receiver");
                due[i] = debt.outstanding;
            }
        }
        due
    }
}

#[test]
fn the_tax_of_a_village_is_shared_once() {
    let mut w = Workshop::new(50, 20);
    let before = w.balances();
    assert_eq!(w.close(), 70);
    let after = w.balances();
    assert_eq!([0, 1, 2, 3].map(|i| after[i] - before[i]), [20, 20, 10, 20]);
    assert_eq!(w.owed(), [0, 0, 0, 20]);
    assert_eq!(w.close(), 0);
    assert_eq!(w.owed(), [0, 0, 0, 20]);
}

#[test]
fn each_receiver_gets_its_share_in_cash_and_debt_together() {
    for (cash, backing) in [
        (0, 0),
        (0, 39),
        (19, 22),
        (40, 9),
        (50, 39),
        (60, 30),
        (99, 50),
    ] {
        let mut w = Workshop::new(cash, backing);
        let before = w.balances();
        assert_eq!(w.close(), (cash + backing).min(90));
        let (after, debts) = (w.balances(), w.owed());
        assert_eq!(
            [0, 1, 2, 3].map(|i| after[i] - before[i] + debts[i]),
            [20, 20, 10, 40]
        );
        let world = w.sim.world();
        assert_eq!(
            world.get::<FacilityTable>().cash[w.shop],
            (cash - 90).max(0)
        );
        assert_eq!(
            world.get::<GroupTable>().cash[w.company as usize],
            backing - (90 - cash).clamp(0, backing)
        );
    }
}

#[test]
fn a_bankrupt_company_owes_the_whole_tax_and_pays_none() {
    let mut w = Workshop::new(80, 30);
    stand(&mut w.sim.context_mut().world, w.company, STANDINGS[3]);
    let before = w.balances();
    assert_eq!(w.close(), 0);
    assert_eq!(w.balances(), before);
    assert_eq!(w.owed(), [20, 20, 10, 40]);
}

#[test]
fn a_tax_on_rights_the_row_cannot_pay_becomes_a_debt() {
    let mut w = Workshop::new(0, 10);
    let world = &mut w.sim.context_mut().world;
    world.get_mut::<IncomeTaxState>().facility_dividends[w.shop] = 0;
    book_royalties(world, 0, w.company, RoyaltyYear::got(1_000));
    set_turn(&mut w.sim, 52);
    run_alone(&mut IncomeTaxSystem, w.sim.context_mut()).unwrap();
    assert_eq!(w.owed(), [10, 20, 10, 40]);
}

#[test]
fn a_house_is_not_a_general_debt_account() {
    let mut w = Workshop::new(0, 0);
    w.close();
    for (kind, house) in [
        (DebtKind::AnnualTax, i32::MAX),
        (DebtKind::Tax, 1),
        (DebtKind::Wage, 1),
    ] {
        let ctx = w.sim.context_mut();
        let debt = &mut ctx.world.get_mut::<ContractTable>().intermediation.debts[0];
        debt.creditor = Account::Noble(house);
        debt.kind = kind;
        let services = &w.sim.context().services;
        let result = Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &w.sim.save(),
        );
        assert!(
            matches!(result, Err(fes_sim::SimError::Invalid(message)) if message == "invalid saved contract account")
        );
    }
}

#[test]
fn a_yearly_tax_debt_loads_and_grows() {
    let mut w = Workshop::new(0, 0);
    w.sim
        .context_mut()
        .world
        .get_mut::<IncomeTaxState>()
        .facility_dividends[w.shop] = 1_000_000;
    assert_eq!(w.close(), 0);
    let due = w.owed();
    assert!(due.iter().all(|&part| part > 0));
    w.sim = saved_and_loaded(&w.sim);
    assert_eq!(w.owed(), due);
    set_turn(&mut w.sim, 1);
    w.sim.step().unwrap();
    assert!(w.owed().iter().zip(due).all(|(&now, then)| now > then));
}
