//! Row D5 (user 2026-12-26): the unpaid part of an insurance claim is a debt that is paid later.
use super::*;
use crate::agents::groups::KIND_GUILD;
use crate::agents::{BankState, GroupTable};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::{CurrencyState, HouseholdCash};
use crate::stats::aggregate::QuarterStats;
use crate::stats::disclosure::{true_statement, Balance};
use crate::world::node_currency;
use crate::Simulation;
use fes_core::Fx;

/// An insurer with no coins and two insured groups at its seat.
struct Insurance {
    sim: Simulation,
    insurer: i32,
    insured: [i32; 2],
}

impl Insurance {
    fn new() -> Self {
        let mut sim = crate::stats::journal_tests::fixture();
        let groups = sim.context_mut().world.get_mut::<GroupTable>();
        let seat = groups.node[0];
        let insurer = groups.add(KIND_GUILD, seat, -1, 0, false);
        let insured = [0, 0].map(|cash| groups.add(0, seat, -1, cash, false));
        let mut this = Self {
            sim,
            insurer,
            insured,
        };
        this.world().get_mut::<SimClock>().turn = 1;
        this
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    fn owes(&mut self, debtor: Account, insured: usize, outstanding: i64) {
        let ctx = self.sim.context_mut();
        let seat = ctx.world.get::<GroupTable>().node[self.insurer as usize];
        let debt = Debt {
            debtor,
            creditor: Account::Group(self.insured[insured]),
            currency: node_currency(ctx.services.get::<NodeTable>(), seat),
            kind: DebtKind::Claim,
            accrual_turn: ctx.turn(),
            row: None,
            outstanding,
        };
        record_job_debts(&mut ctx.world, vec![debt]);
    }

    /// The next week's collection, for which `payer` has taken in `coins`; the coins it paid.
    fn next_week(&mut self, payer: Account, coins: i64) -> i64 {
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn += 1;
        match payer {
            Account::Group(id) => ctx.world.get_mut::<GroupTable>().cash[id as usize] += coins,
            Account::Households(id) => {
                ctx.world.get_mut::<HouseholdCash>().cash[id as usize] = coins;
            }
            _ => unreachable!("an insurer is a guild or the households"),
        }
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::from_permille(50),
        };
        let nodes = ctx.services.get::<NodeTable>();
        let paid = collect_arrears(&mut ctx.world, nodes, &mut conversion);
        budget.put_back(&mut ctx.world);
        paid
    }

    fn balance(&self, group: i32) -> Balance {
        let period = QuarterStats::default();
        let filed = true_statement(self.sim.context(), group as usize, &period, None, None);
        filed.expect("a known group").balance
    }

    /// What the insurer's statement owes, and what the insured's statements are owed.
    fn stated(&self) -> (i64, [i64; 2]) {
        let owed = self.insured.map(|group| self.balance(group).receivables);
        (self.balance(self.insurer).claims_due, owed)
    }

    fn cash(&mut self, insured: usize) -> i64 {
        let group = self.insured[insured] as usize;
        self.world().get::<GroupTable>().cash[group]
    }
}

#[test]
fn an_unpaid_claim_is_paid_as_the_insurer_takes_coins_in() {
    let mut rig = Insurance::new();
    let insurer = Account::Group(rig.insurer);
    rig.owes(insurer, 0, 70);
    assert_eq!(rig.stated(), (70, [70, 0]));
    assert_eq!(rig.next_week(insurer, 50), 50);
    assert_eq!((rig.stated(), rig.cash(0)), ((20, [20, 0]), 50));
    assert_eq!(rig.next_week(insurer, 0), 0);
    assert_eq!(rig.next_week(insurer, 90), 20);
    assert_eq!((rig.stated(), rig.cash(0)), ((0, [0, 0]), 70));
    let table = rig.world().get::<ContractTable>();
    assert!(table.intermediation.debts.is_empty());
    let journal = &rig.world().journal;
    let paid = journal.records().iter().filter(|r| r.payer == insurer);
    let paid: Vec<_> = paid.map(|r| (r.kind, r.amount)).collect();
    assert_eq!(paid, [(TransferKind::Claim, 50), (TransferKind::Claim, 20)]);
}

#[test]
fn the_older_claim_is_paid_first() {
    let mut rig = Insurance::new();
    let insurer = Account::Group(rig.insurer);
    // The younger claim is that of the lower account.
    rig.owes(insurer, 1, 40);
    rig.world().get_mut::<SimClock>().turn += 1;
    rig.owes(insurer, 0, 40);
    assert_eq!(rig.next_week(insurer, 50), 50);
    assert_eq!((rig.cash(0), rig.cash(1)), (10, 40));
    assert_eq!(rig.stated(), (30, [30, 0]));
}

#[test]
fn households_pay_the_claims_they_owe() {
    let mut rig = Insurance::new();
    let seat = rig.world().get::<GroupTable>().node[0];
    let households = Account::Households(rig.world().household_account_node(seat));
    rig.owes(households, 0, 70);
    assert_eq!(rig.next_week(households, 30), 30);
    assert_eq!((rig.stated(), rig.cash(0)), ((0, [40, 0]), 30));
}

#[test]
fn an_insured_abroad_bears_the_exchange_fee() {
    let mut rig = Insurance::new();
    let insurer = Account::Group(rig.insurer);
    rig.owes(insurer, 0, 100);
    let ctx = rig.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let seat = ctx.world.get::<GroupTable>().node[rig.insurer as usize];
    let home = node_currency(nodes, seat);
    let abroad = (0..nodes.count() as i32).find(|&node| node_currency(nodes, node) != home);
    let abroad = abroad.expect("a second currency area");
    ctx.world.get_mut::<GroupTable>().node[rig.insured[0] as usize] = abroad;
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates.fill(Fx::ONE);
    let reserves = &mut ctx.world.get_mut::<BankState>().international_reserve;
    reserves.fill(1_000_000);
    assert_eq!(rig.next_week(insurer, 60), 60);
    assert_eq!((rig.stated(), rig.cash(0)), ((40, [40, 0]), 57));
    let reserves = &rig.world().get::<BankState>().international_reserve;
    assert_eq!(
        reserves.iter().sum::<i64>(),
        1_000_003 + 1_000_000 * (reserves.len() as i64 - 1)
    );
}
