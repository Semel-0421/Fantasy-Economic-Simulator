//! The weekly look at founded companies: behind, bankrupt, winding up, and what a stop does at once
//! (founding design NC11, NC13, NC30, NC31).
use crate::common::build_sample;
use crate::common::companies::{add_workshop, families, merchants, plant, Plant, WORKSHOP};
use crate::common::credibility::{add_player_bond, claim, give_claim};
use crate::common::eras::fund;
use crate::common::metals::set_turn;
use crate::common::research::Lab;
use crate::common::{assert_conserved, assert_saved_and_loaded, on_own_account, sample_config};
use crate::research_rights::{royalties, Trade};
use fes_sim::agents::companies::CompanyState::{self, Bankrupt, Open, WindingUp};
use fes_sim::agents::companies::{Companies, Company};
use fes_sim::agents::groups::KIND_STOPPED_COMPANY;
use fes_sim::agents::intermediation::{Debt, DebtKind, Employment};
use fes_sim::agents::private_banks::term::{open_deposit, TermDeposits};
use fes_sim::agents::research::{Giver, Research};
use fes_sim::agents::{
    AgentTable, BondTable, ContractTable, FacilityTable, GroupTable, PrivateBanks,
};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::national_credibility::keep_level;
use fes_sim::stats::Account;
use fes_sim::testing::companies::{bond_evidence_agrees, stand, stop};
use fes_sim::world::{node_currency, NodeBanks, NodeTable};
use fes_sim::{Simulation, SimulationBuilder, WorldState};

/// More than a company could ever pay.
const HUGE: i64 = 1_000_000_000_000;
const RICH: i64 = 100_000_000;
const OWED: i64 = 10_000;
/// The first week of the runs: an ordinary one.
const WEEK: i32 = 60;

/// An open company with one workshop, without coins, seated with a family.
struct Firm {
    sim: Simulation,
    group: i32,
    shop: usize,
    seat: i32,
}

impl Firm {
    fn new() -> Self {
        Self::found(build_sample(&[]))
    }

    fn found(mut sim: Simulation) -> Self {
        let family = families(&sim).next().expect("a family");
        let seat = sim.world().get::<GroupTable>().node[family as usize];
        let group = plant(&mut sim, seat, Plant::default());
        let shop = add_workshop(&mut sim, seat, group, WORKSHOP);
        set_turn(&mut sim, WEEK);
        Self {
            sim,
            group,
            shop,
            seat,
        }
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    fn table<T: fes_sim::Component>(&self) -> &T {
        self.sim.world().get()
    }

    fn company(&self) -> &Company {
        let company = self.table::<Companies>().get(self.group);
        company.expect("a founded company")
    }

    /// State, the week it stopped, and whether it is behind.
    fn stands(&self) -> (CompanyState, i32, bool) {
        let company = self.company();
        (company.state, company.since, company.behind)
    }

    fn cash(&self) -> i64 {
        self.table::<GroupTable>().cash[self.group as usize]
    }

    fn nation(&self) -> i32 {
        let services = &self.sim.context().services;
        services
            .get::<NodeBanks>()
            .nation_of(services.get(), self.seat)
    }

    fn weeks_allowed(&self) -> i32 {
        let database = &self.sim.context().services.database;
        database.config.company_default_weeks
    }

    fn keep(&self) -> i64 {
        let config = &self.sim.context().services.database.config;
        keep_level(self.sim.world(), config, self.group as usize)
    }

    /// A tax that is `weeks` old when this week is looked at.
    fn owe_tax(&mut self, coins: i64, weeks: i32) {
        let nodes = self.sim.context().services.get::<NodeTable>();
        let debt = Debt {
            debtor: Account::Group(self.group),
            creditor: Account::BankReserve(self.nation()),
            currency: node_currency(nodes, self.seat),
            kind: DebtKind::Tax,
            accrual_turn: self.sim.turn() - weeks,
            row: None,
            outstanding: coins,
        };
        let table = self.world().get_mut::<ContractTable>();
        table.intermediation.debts.push(debt);
    }

    fn owed(&self) -> i64 {
        let debts = &self.table::<ContractTable>().intermediation.debts;
        let own = debts.iter().filter(|d| d.debtor == self.company_account());
        own.map(|debt| debt.outstanding).sum()
    }

    fn company_account(&self) -> Account {
        Account::Group(self.group)
    }

    /// The coins of the company in national custody, and in time deposits.
    fn put_by(&self) -> (i64, i64) {
        let deposits = self.table::<TermDeposits>();
        let own = |&d: &usize| deposits.holder[d] == self.company_account();
        let rows = (0..deposits.count()).filter(own);
        let coins = rows.map(|d| deposits.principal[d]).sum();
        (claim(&self.sim, self.group as usize).0, coins)
    }

    /// Puts `coins` more in custody, in a nation that people trust with `permille` of theirs.
    fn entrust(&mut self, coins: i64, permille: i64) {
        let nation = self.nation() as usize;
        fund(&mut self.sim, self.group as usize, coins);
        give_claim(&mut self.sim, self.group as usize, nation, coins);
        let shares = &mut self.world().get_mut::<Credibility>().custody_share;
        shares.fill(permille);
    }

    fn hire(&mut self) -> i32 {
        let free = |&row: &i32| on_own_account(self.sim.world(), row as usize);
        let row = merchants(&self.sim).find(free).expect("a merchant");
        let employment = Employment {
            employer: self.group,
            pre_hire_group: None,
        };
        let group = self.group;
        self.world().get_mut::<AgentTable>().group[row as usize] = group;
        let table = self.world().get_mut::<ContractTable>();
        table.intermediation.employment.insert(row, employment);
        row
    }

    fn lose_workshop(&mut self) {
        let shop = self.shop;
        self.world().get_mut::<FacilityTable>().level[shop] = 0;
    }

    /// Lives through a week; its number.
    fn step(&mut self) -> i32 {
        let turn = self.sim.turn();
        self.sim.step().expect("a week");
        turn
    }
}

#[test]
fn tax_alone_26_weeks_behind_leads_to_bankruptcy() {
    let limit = Firm::new().weeks_allowed();
    for (weeks, state) in [(limit - 1, Open), (limit, Bankrupt)] {
        let mut firm = Firm::new();
        firm.owe_tax(HUGE, weeks);
        let turn = firm.step();
        let since = if state == Open { -1 } else { turn };
        assert_eq!(firm.stands(), (state, since, true), "{weeks} weeks");
        assert!(!firm.table::<BondTable>().issuer.contains(&firm.group));
        assert_saved_and_loaded(&firm.sim);
    }
}

#[test]
fn a_bond_left_unserved_as_long_does_the_same() {
    let limit = Firm::new().weeks_allowed();
    for (weeks, state) in [(limit - 2, Open), (limit - 1, Bankrupt)] {
        let mut firm = Firm::new();
        let bond = add_player_bond(&mut firm.sim, firm.group, HUGE);
        firm.world().get_mut::<BondTable>().behind_weeks[bond] = weeks;
        firm.step();
        let company = firm.company();
        assert_eq!((company.state, company.behind), (state, true), "{weeks}");
    }
}

#[test]
fn a_debt_paid_in_its_last_week_saves_the_company() {
    let mut firm = Firm::new();
    firm.owe_tax(OWED, firm.weeks_allowed());
    fund(&mut firm.sim, firm.group as usize, 2 * OWED);
    firm.step();
    assert_eq!((firm.owed(), firm.stands()), (0, (Open, -1, false)));
}

#[test]
fn a_company_newly_behind_gets_its_custody_back_pays_and_goes_on() {
    let mut firm = Firm::new();
    let (keep, owed) = (firm.keep(), 3 * firm.keep());
    firm.entrust(10 * keep, 1_000);
    firm.owe_tax(owed, 1);
    firm.step();
    // The week's own move gives no more than what it keeps.
    assert_eq!(firm.stands(), (Open, -1, true));
    assert_eq!(firm.put_by().0, 0);
    let due = firm.owed();
    assert!(due > keep && firm.cash() > due);
    firm.step();
    assert_eq!((firm.owed(), firm.stands()), (0, (Open, -1, false)));
    assert_conserved(&firm.sim, "after two weeks");
}

#[test]
fn a_company_newly_behind_deposits_and_entrusts_nothing_next_week() {
    for is_late in [false, true] {
        let mut firm = Firm::new();
        firm.entrust(OWED, 1);
        if is_late {
            firm.owe_tax(HUGE, 1);
        }
        firm.step();
        assert_eq!(firm.company().behind, is_late);
        fund(&mut firm.sim, firm.group as usize, RICH);
        let before = firm.put_by();
        // The tax takes what it has only after the banks have asked.
        firm.step();
        let after = firm.put_by();
        if is_late {
            assert_eq!((before, after), ((0, 0), (0, 0)));
        } else {
            assert!(after.0 > before.0 && after.1 > before.1);
        }
    }
}

#[test]
fn the_last_workshop_lost_in_january_ends_the_deposits_that_week() {
    let mut firm = Firm::new();
    set_turn(&mut firm.sim, 52);
    fund(&mut firm.sim, firm.group as usize, RICH);
    firm.step();
    let (_, deposits) = firm.put_by();
    assert!(deposits > 0);
    firm.lose_workshop();
    fund(&mut firm.sim, firm.group as usize, RICH);
    let turn = firm.step();
    assert_eq!(firm.stands(), (WindingUp, turn, false));
    let kinds = &firm.table::<GroupTable>().kind;
    assert_eq!(kinds[firm.group as usize], KIND_STOPPED_COMPANY);
    let (custody, last) = firm.put_by();
    assert_eq!(custody, 0);
    fund(&mut firm.sim, firm.group as usize, RICH);
    firm.step();
    assert_eq!(firm.put_by(), (0, last));
    assert_saved_and_loaded(&firm.sim);
}

#[test]
fn custody_and_deposit_come_back_after_a_stop() {
    const TERM: i32 = 26;
    let mut firm = Firm::new();
    firm.entrust(OWED, 500);
    fund(&mut firm.sim, firm.group as usize, OWED);
    let (holder, nation) = (firm.company_account(), firm.nation());
    let bank = firm.table::<PrivateBanks>().of_nation(nation)[0];
    let ctx = firm.sim.context_mut();
    let config = ctx.services.database.config.clone();
    let paid = open_deposit(&mut ctx.world, &config, holder, bank, TERM, OWED);
    assert_eq!((paid, firm.put_by()), (OWED, (OWED, OWED)));

    let before = firm.cash();
    stop(firm.sim.context_mut(), firm.group, WindingUp);
    assert_eq!(firm.put_by(), (0, OWED));
    assert_eq!(firm.cash(), before + OWED);
    for _ in 0..TERM {
        assert_eq!(firm.put_by(), (0, OWED));
        firm.step();
    }
    firm.step();
    assert_eq!(firm.put_by(), (0, 0));
    assert_conserved(&firm.sim, "after the term");
}

#[test]
fn a_hired_merchant_goes_home_at_the_next_quarter() {
    let mut firm = Firm::new();
    let row = firm.hire();
    let is_hired = |firm: &Firm| {
        let hired = &firm.table::<ContractTable>().intermediation.employment;
        hired.contains_key(&row)
    };
    firm.lose_workshop();
    let stopped = firm.step();
    assert_eq!(firm.company().state, WindingUp);
    let quarter = (stopped / 13 + 1) * 13;
    while firm.sim.turn() < quarter {
        assert!(is_hired(&firm), "week {}", firm.sim.turn());
        firm.step();
    }
    firm.step();
    assert!(!is_hired(&firm));
}

#[test]
fn a_winding_up_company_that_goes_bankrupt_keeps_its_week() {
    let mut firm = Firm::new();
    // The employee keeps the company on the books until the next quarter.
    firm.hire();
    firm.lose_workshop();
    let turn = firm.step();
    assert_eq!(firm.stands(), (WindingUp, turn, false));
    firm.step();
    stop(firm.sim.context_mut(), firm.group, Bankrupt);
    assert_eq!(firm.stands(), (Bankrupt, turn, false));
    firm.step();
    assert_eq!(firm.stands(), (Bankrupt, turn, false), "for good");
}

#[test]
#[should_panic(expected = "stops for good")]
fn no_way_leads_back() {
    let mut firm = Firm::new();
    let group = firm.group;
    stand(firm.world(), group, (Bankrupt, false));
    stop(firm.sim.context_mut(), group, WindingUp);
}

#[test]
fn the_bond_evidence_still_agrees_in_a_quarter_with_a_stop() {
    let mut firm = Firm::new();
    set_turn(&mut firm.sim, 0);
    firm.entrust(RICH, 500);
    for _ in 0..12 {
        firm.step();
    }
    assert!(firm.put_by().0 > 0);
    firm.lose_workshop();
    firm.step();
    assert_eq!(
        (firm.stands(), firm.put_by().0),
        ((WindingUp, 12, false), 0)
    );
    assert!(bond_evidence_agrees(firm.sim.world()));
}

#[test]
fn the_pass_runs_without_contracts() {
    let sim = SimulationBuilder::from_data(&sample_config(&[]), 42)
        .expect("a builder")
        .remove_system("agents.contracts")
        .build()
        .expect("a world");
    let mut firm = Firm::found(sim);
    firm.step();
    assert_eq!(firm.stands(), (Open, -1, false));
    let limit = firm.weeks_allowed();
    let bond = add_player_bond(&mut firm.sim, firm.group, HUGE);
    firm.world().get_mut::<BondTable>().behind_weeks[bond] = limit;
    let turn = firm.step();
    assert_eq!(firm.stands(), (Bankrupt, turn, true));
}

#[test]
fn research_houses_close_at_the_stop_and_the_fee_of_a_right_goes_on() {
    let (mut lab, owner) = Lab::first();
    let other = lab.owners(0)[1];
    let houses = [(owner, 0), (owner, 1), (other, 0)];
    for (group, slot) in houses {
        lab.put_up(group, slot, 1);
    }
    stand(&mut lab.sim.context_mut().world, owner, (Open, false));
    stop(lab.sim.context_mut(), owner, WindingUp);
    let stands = houses.map(|house| lab.house(house).is_some());
    assert_eq!(stands, [false, false, true]);

    let mut trade = Trade::baking(false);
    let holder = trade.groups[0];
    let sim = &mut trade.place.sim;
    stand(&mut sim.context_mut().world, holder, (Open, false));
    stop(sim.context_mut(), holder, WindingUp);
    let rights = &sim.world().get::<Research>().rights.rows;
    assert!(rights
        .values()
        .any(|right| right.holder == Giver::Group(holder)));
    let paid = royalties(&trade.work()[2]);
    assert_eq!(paid.len(), 1);
    assert_eq!(paid[0].0, Account::Group(holder));
}
