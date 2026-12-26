use super::super::rig::{Solo, TURN};
use super::super::{list_bankrupts, BankruptcyCause, ExitRecord};
use super::*;
use crate::agents::groups::KIND_COMPANY;
use crate::agents::intermediation::DebtKind::OwnUpkeep;
use crate::agents::merchant_generation::MerchantGenerationSystem;
use crate::agents::merchants::{capital_start, go_bankrupt_all};
use crate::agents::{BankState, GroupTable};
use crate::economy::{CurrencyState, HouseholdCash};
use crate::stats::{Account, TransferKind};
use crate::world::node_currency;
use crate::{SimClock, System};
use fes_core::Fx;

const ROW: usize = 0;

impl Solo {
    fn start(&self) -> i64 {
        let ctx = self.sim.context();
        capital_start(&ctx.services.database.config, ctx.seed(), self.row)
    }

    fn fund(&mut self, coins: i64) {
        let owner = self.owner as usize;
        self.world_mut().get_mut::<GroupTable>().cash[owner] = coins;
    }

    fn at(&mut self, week: i32) -> &mut Self {
        self.world_mut().get_mut::<SimClock>().turn = week;
        self
    }

    /// Goes bankrupt over one old debt in `week`.
    fn fail_at(&mut self, week: i32) {
        self.at(week);
        let mut debt = self.debt(OwnUpkeep, 0, 7);
        debt.accrual_turn = week - 6;
        self.table_mut().intermediation.debts.push(debt);
        go_bankrupt_all(self.ctx(), [(ROW, BankruptcyCause::OwnDebt)]);
        assert!(self.debts().is_empty());
    }

    fn dormant(&self) -> bool {
        is_dormant(self.world(), self.row)
    }

    fn dormant_after_revival_at(&mut self, week: i32) -> bool {
        revive_dormant(self.at(week).ctx());
        self.dormant()
    }

    fn record(&self) -> ExitRecord {
        let rows = &self.world().get::<ContractTable>().exits.rows;
        rows[&self.row].clone()
    }
}

#[test]
fn a_first_bankruptcy_restarts_in_the_same_week() {
    let mut solo = Solo::new(0);
    let start = solo.start();
    solo.fund(start + 5);
    let households = solo.world().get::<HouseholdCash>().cash.clone();
    solo.fail_at(TURN);
    assert_eq!((solo.cash(), solo.dormant()), (start, false));
    assert_eq!(
        solo.world().get::<GroupTable>().cash[solo.owner as usize],
        5
    );
    assert_eq!(solo.world().get::<HouseholdCash>().cash, households);
}

#[test]
fn an_unfunded_row_is_dormant_and_costs_nothing() {
    let mut solo = Solo::new(0);
    solo.fail_at(TURN);
    assert!(solo.dormant());
    solo.world_mut().journal.clear();
    for week in 1..=20 {
        solo.at(TURN + week).run_merchants();
    }
    assert!(solo.dormant() && solo.debts().is_empty());
    let row = solo.debtor();
    let journal = solo.world().journal.records().iter();
    assert_eq!(journal.filter(|entry| entry.payer == row).count(), 0);
    assert_eq!(list_bankrupts(solo.ctx()), []);
}

#[test]
fn a_restart_waits_52_weeks_from_the_earlier_bankruptcy() {
    let mut solo = Solo::new(0);
    let start = solo.start();
    solo.fund(3 * start);
    solo.fail_at(10);
    assert!(!solo.dormant());
    solo.world_mut().get_mut::<AgentTable>().cash[ROW] = 0;
    solo.fail_at(20);
    assert!(solo.dormant_after_revival_at(61));
    assert!(!solo.dormant_after_revival_at(62));
    solo.world_mut().get_mut::<AgentTable>().cash[ROW] = 0;
    solo.fail_at(100);
    assert!(!solo.dormant());
    assert_eq!(solo.cash(), start);
}

#[test]
fn dormancy_ends_when_the_group_can_pay() {
    let mut solo = Solo::new(0);
    let start = solo.start();
    solo.fund(start - 1);
    solo.fail_at(TURN);
    assert!(solo.dormant_after_revival_at(TURN + 1));
    solo.fund(start);
    solo.world_mut().journal.clear();
    assert!(!solo.dormant_after_revival_at(TURN + 2));
    let paid = solo.world().journal.records()[0];
    let owner = Account::Group(solo.owner);
    assert_eq!(
        (paid.payer, paid.payee, paid.amount, paid.kind),
        (owner, solo.debtor(), start, TransferKind::Transfer)
    );
}

#[test]
fn a_dormant_row_starts_again_in_a_group_that_can_pay() {
    let mut solo = Solo::new(0);
    let start = solo.start();
    solo.fail_at(TURN);
    let home = solo.home;
    let groups = solo.world_mut().get_mut::<GroupTable>();
    let [poor, funded] =
        [start - 1, start].map(|cash| groups.add(KIND_COMPANY, home, -1, cash, false));
    solo.world_mut().get_mut::<AgentTable>().group[ROW] = poor;
    assert!(solo.dormant_after_revival_at(TURN + 1));
    solo.world_mut().get_mut::<AgentTable>().group[ROW] = funded;
    assert!(!solo.dormant_after_revival_at(TURN + 1));
    assert_eq!(solo.cash(), start);
}

#[test]
fn a_dormant_row_stands_at_home_and_takes_no_business() {
    let mut solo = Solo::new(0);
    let away = (0..solo.nodes().count() as i32).find(|&node| {
        let nodes = solo.nodes();
        node != solo.home && nodes.continent[node as usize] == nodes.continent[solo.home as usize]
    });
    solo.world_mut().get_mut::<AgentTable>().node[ROW] = away.unwrap();
    solo.fail_at(TURN);
    let agents = solo.world().get::<AgentTable>();
    assert_eq!((agents.node[ROW], agents.vehicle[ROW]), (solo.home, 0));
    assert!(rests(solo.world(), solo.row));
    let pending = &solo.world().get::<ContractTable>().custody.pending_rows;
    assert!(!pending.contains_key(&solo.row));
}

#[test]
fn a_generation_change_leaves_debts_and_waits() {
    let mut solo = Solo::with(0, |config| {
        config.merchant_traits_enabled = true;
        config.merchant_generation_share = Fx::ONE;
    });
    solo.fail_at(TURN);
    let row = solo.row;
    let rows = &mut solo.table_mut().exits.rows;
    rows.get_mut(&row).unwrap().waiting_since = Some(TURN);
    let debt = solo.debt(OwnUpkeep, 1, 9);
    solo.table_mut().intermediation.debts.push(debt);
    let before = (solo.record(), solo.debts());
    solo.world_mut().get_mut::<AgentTable>().memory[ROW].learn(3);
    MerchantGenerationSystem::default()
        .execute(solo.at(52).ctx())
        .unwrap();
    let memory = solo.world().get::<AgentTable>().memory[ROW];
    assert_eq!(memory, crate::agents::NodeMemory::EMPTY, "a new generation");
    assert_eq!((solo.record(), solo.debts()), before);
}

#[test]
fn a_dormant_row_does_not_count_for_its_trait() {
    let mut solo = Solo::with(0, |config| config.merchant_traits_enabled = true);
    // The counts left after a run are those of the last continent.
    let continent = &solo.nodes().continent;
    let last = continent.iter().max().copied().unwrap();
    let homes = &solo.world().get::<AgentTable>().home;
    let row = homes
        .iter()
        .position(|&home| continent[home as usize] == last);
    let row = row.unwrap() as i32;
    let lod = solo.ctx().services.get_mut::<crate::agents::LodState>();
    lod.detail.fill(1);
    let mut counted = || {
        let mut system = MerchantGenerationSystem::default();
        system.execute(solo.at(52).ctx()).unwrap();
        let total = system.count.iter().sum::<i64>();
        enter_dormancy(solo.ctx(), row);
        total
    };
    let before = counted();
    assert_eq!(counted(), before - 1);
}

#[test]
fn waits_and_dormancy_survive_a_load() {
    let mut solo = Solo::new(0);
    solo.fail_at(TURN);
    let mut loaded = solo.reload();
    assert!(is_dormant(loaded.world(), solo.row));
    for _ in 0..30 {
        loaded.step().unwrap();
        solo.sim.step().unwrap();
    }
    assert_eq!(loaded.save(), solo.sim.save());
}

/// A row whose group sits abroad, with `coins` of its own and `reserve` coins in every exchange;
/// a coin of the group is `rate` of the row's.
fn group_abroad(coins: i64, reserve: i64, rate: Fx) -> (Solo, usize) {
    let mut solo = Solo::new(coins);
    let here = solo.currency();
    let nodes = solo.nodes();
    let abroad = (0..nodes.count() as i32).find(|&node| node_currency(nodes, node) != here);
    let abroad = abroad.expect("another currency");
    let there = node_currency(nodes, abroad) as usize;
    let owner = solo.owner as usize;
    let world = solo.world_mut();
    world.get_mut::<GroupTable>().node[owner] = abroad;
    world
        .get_mut::<BankState>()
        .international_reserve
        .fill(reserve);
    let rates = &mut world.get_mut::<CurrencyState>().exchange_rate;
    rates[here as usize] = Fx::ONE;
    rates[there] = rate;
    assert_eq!(
        world.get::<CurrencyState>().rate(there, here as usize),
        rate
    );
    (solo, there)
}

/// Coins of the row's currency and of its group's, with both exchanges.
fn by_currency(solo: &Solo, there: usize) -> (i64, i64) {
    let reserves = &solo.world().get::<BankState>().international_reserve;
    let group = solo.world().get::<GroupTable>().cash[solo.owner as usize];
    let here = solo.currency() as usize;
    (solo.cash() + reserves[here], group + reserves[there])
}

#[test]
fn a_group_abroad_pays_the_start_through_the_exchange() {
    let rate = Fx::from_int(3);
    let (mut solo, there) = group_abroad(0, 10_000_000, rate);
    let start = solo.start();
    solo.fund(start);
    let before = by_currency(&solo, there);
    solo.fail_at(TURN);
    assert_eq!((solo.cash(), solo.dormant()), (start, false));
    assert_eq!(by_currency(&solo, there), before);
    let left = solo.world().get::<GroupTable>().cash[solo.owner as usize];
    let price = (start + 2) / 3;
    assert!((0..start - price).contains(&left), "it pays the fee too");
}

#[test]
fn a_restart_waits_for_the_exchange() {
    let (mut solo, there) = group_abroad(0, 0, Fx::ONE);
    let start = solo.start();
    solo.fund(2 * start);
    let before = by_currency(&solo, there);
    solo.fail_at(TURN);
    assert!(solo.dormant_after_revival_at(TURN + 1));
    assert_eq!((solo.cash(), by_currency(&solo, there)), (0, before));
    let bank = solo.world_mut().get_mut::<BankState>();
    bank.international_reserve.fill(start);
    let before = by_currency(&solo, there);
    assert!(!solo.dormant_after_revival_at(TURN + 2));
    assert_eq!((solo.cash(), by_currency(&solo, there)), (start, before));
}

#[test]
fn coins_above_the_start_go_to_a_group_abroad_through_the_exchange() {
    let start = Solo::new(0).start();
    for (extra, rate, kept) in [(50, Fx::ONE, 0), (1, Fx::from_int(3), 1)] {
        let (mut solo, there) = group_abroad(start + extra, 100_000, rate);
        let before = by_currency(&solo, there);
        assert!(restart(solo.ctx(), ROW));
        assert_eq!(solo.cash(), start + kept, "less than one coin is not sent");
        assert_eq!(by_currency(&solo, there), before);
    }
}
