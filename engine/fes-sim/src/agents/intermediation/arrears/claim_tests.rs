//! Row D5 (user 2026-12-26): the unpaid part of an insurance claim is a debt that is paid later.
use super::*;
use crate::agents::groups::KIND_GUILD;
use crate::agents::intermediation::partnership::closing::pay_retained;
use crate::agents::intermediation::state::CompanyEstate;
use crate::agents::intermediation::tax::settle_weekly_company_tax;
use crate::agents::{BankState, GroupTable, PlayerState};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::{CurrencyState, HouseholdCash};
use crate::stats::aggregate::QuarterStats;
use crate::stats::disclosure::{true_statement, Balance};
use crate::world::node_currency;
use crate::{SimContext, Simulation};

/// The weekly settlement, in which the insurers pay what they owe.
pub(crate) fn close_week(ctx: &mut SimContext, fee_rate: Fx) {
    let nodes = ctx.services.get::<NodeTable>();
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate,
    };
    let fork = ctx.services.fork_join;
    let rules = &ctx.services.database.config.regional;
    settle_weekly_company_tax(&mut ctx.world, nodes, &mut conversion, rules, fork).unwrap();
    budget.put_back(&mut ctx.world);
}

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
        self.owes_kind(DebtKind::Claim, debtor, insured, outstanding);
    }

    fn owes_kind(&mut self, kind: DebtKind, debtor: Account, insured: usize, outstanding: i64) {
        let ctx = self.sim.context_mut();
        let seat = ctx.world.get::<GroupTable>().node[self.insurer as usize];
        let debt = Debt {
            debtor,
            creditor: Account::Group(self.insured[insured]),
            currency: node_currency(ctx.services.get::<NodeTable>(), seat),
            kind,
            accrual_turn: ctx.turn(),
            row: None,
            outstanding,
        };
        record_job_debts(&mut ctx.world, vec![debt]);
    }

    /// The end of the next week, for which `payer` has taken in `coins`; the coins it paid.
    fn next_week(&mut self, payer: Account, coins: i64) -> i64 {
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn += 1;
        match payer {
            Account::Group(id) => ctx.world.get_mut::<GroupTable>().cash[id as usize] += coins,
            Account::Households(id) => {
                ctx.world.get_mut::<HouseholdCash>().cash[id as usize] = coins;
            }
            Account::Player(area) => {
                ctx.world.get_mut::<PlayerState>().coins[area as usize] = coins;
            }
            _ => unreachable!("a group, the households or the player owe"),
        }
        let before = payer.spendable(&ctx.world).unwrap();
        close_week(ctx, Fx::from_permille(50));
        before - payer.spendable(&ctx.world).unwrap()
    }

    /// The first insured group sits in another currency area, whose coin is worth `1 / rate`.
    fn move_abroad(&mut self, rate: Fx) {
        let (insurer, insured) = (self.insurer as usize, self.insured[0] as usize);
        let ctx = self.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let home = node_currency(nodes, ctx.world.get::<GroupTable>().node[insurer]);
        let abroad = (0..nodes.count() as i32).find(|&node| node_currency(nodes, node) != home);
        let abroad = abroad.expect("a second currency area");
        ctx.world.get_mut::<GroupTable>().node[insured] = abroad;
        let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
        rates.fill(Fx::ONE);
        rates[home as usize] = rate;
        let reserves = &mut ctx.world.get_mut::<BankState>().international_reserve;
        reserves.fill(1_000_000);
    }

    /// The coins of the other currency area that its reserve can pay out.
    fn reserve_abroad(&mut self, coins: i64) {
        let ctx = self.sim.context_mut();
        let node = ctx.world.get::<GroupTable>().node[self.insured[0] as usize];
        let abroad = node_currency(ctx.services.get::<NodeTable>(), node);
        ctx.world.get_mut::<BankState>().international_reserve[abroad as usize] = coins;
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
fn households_and_the_player_pay_the_commissions_they_owe() {
    let mut rig = Insurance::new();
    let seat = rig.world().get::<GroupTable>().node[0];
    let area = node_currency(rig.sim.context().services.get::<NodeTable>(), seat);
    let households = Account::Households(rig.world().household_account_node(seat));
    for (insured, owner) in [households, Account::Player(area)].into_iter().enumerate() {
        rig.owes_kind(DebtKind::Commission, owner, insured, 70);
        assert_eq!(rig.next_week(owner, 30), 30);
        assert_eq!(rig.cash(insured), 30);
    }
}

#[test]
fn an_insured_abroad_is_paid_with_the_fee_out_of_the_claim() {
    let mut rig = Insurance::new();
    let insurer = Account::Group(rig.insurer);
    rig.owes(insurer, 0, 100);
    rig.move_abroad(Fx::ONE);
    let insured = rig.insured[0] as usize;
    rig.world().get_mut::<GroupTable>().cash[insured] = -100;
    assert_eq!(rig.next_week(insurer, 60), 60);
    assert_eq!((rig.stated(), rig.cash(0)), ((40, [40, 0]), 57 - 100));
    let fees = rig.world().journal.records().iter();
    let mut fees = fees.filter(|r| r.kind == TransferKind::FxFee);
    assert!(fees.all(|fee| fee.payer == insurer && fee.amount == 3));
    let reserves = &rig.world().get::<BankState>().international_reserve;
    let opening = 1_000_000 * reserves.len() as i64;
    assert_eq!(reserves.iter().sum::<i64>(), opening + 3);
}

#[test]
fn a_rest_worth_no_coin_abroad_is_written_off() {
    let mut rig = Insurance::new();
    let insurer = Account::Group(rig.insurer);
    rig.owes(insurer, 0, 1);
    rig.owes(insurer, 1, 1);
    rig.move_abroad(Fx::from_permille(400));
    assert_eq!(rig.next_week(insurer, 10), 1);
    assert_eq!(
        (rig.stated(), rig.cash(0), rig.cash(1)),
        ((0, [0, 0]), 0, 1)
    );
    let insured = Account::Group(rig.insured[0]);
    let written = rig.world().journal.accruals().iter();
    let written = written.filter(|entry| entry.kind == TransferKind::WriteOff);
    let written: Vec<_> = written.map(|e| (e.payer, e.payee, e.amount)).collect();
    assert_eq!(written, [(insurer, insured, 1)]);
}

#[test]
fn a_claim_without_a_rate_waits_until_the_rate_is_back() {
    let mut rig = Insurance::new();
    let insurer = Account::Group(rig.insurer);
    rig.owes(insurer, 0, 100);
    rig.move_abroad(Fx::ZERO);
    assert_eq!(rig.next_week(insurer, 100), 0);
    assert_eq!((rig.stated().0, rig.cash(0)), (100, 0));
    assert!(rig.world().journal.accruals().is_empty());
    rig.move_abroad(Fx::ONE);
    assert_eq!(rig.next_week(insurer, 0), 100);
    assert_eq!((rig.stated(), rig.cash(0)), ((0, [0, 0]), 95));
}

#[test]
fn an_insurer_without_coins_still_owes_the_claim() {
    let mut rig = Insurance::new();
    let insurer = Account::Group(rig.insurer);
    rig.owes(insurer, 0, 100);
    rig.owes(insurer, 1, 1);
    rig.move_abroad(Fx::ONE);
    assert_eq!(rig.next_week(insurer, 0), 0);
    assert_eq!(rig.stated(), (101, [100, 1]));
    assert!(rig.world().journal.accruals().is_empty());
}

#[test]
fn a_claim_abroad_waits_for_the_reserve_of_the_other_currency() {
    let mut rig = Insurance::new();
    let insurer = Account::Group(rig.insurer);
    rig.owes(insurer, 0, 100);
    rig.move_abroad(Fx::ONE);
    rig.reserve_abroad(0);
    assert_eq!(rig.next_week(insurer, 200), 0);
    assert_eq!((rig.stated(), rig.cash(0)), ((100, [100, 0]), 0));
    rig.reserve_abroad(20);
    // 20 for the insured and the fee of 1.
    assert_eq!(rig.next_week(insurer, 0), 21);
    assert_eq!((rig.stated(), rig.cash(0)), ((79, [79, 0]), 20));
    assert!(rig.world().journal.accruals().is_empty());
}

#[test]
fn a_retained_company_pays_the_claims_and_commissions_it_owes() {
    let mut rig = Insurance::new();
    let insurer = Account::Group(rig.insurer);
    rig.owes(insurer, 0, 70);
    rig.owes_kind(DebtKind::Commission, insurer, 1, 30);
    let (row, receiver) = (0, rig.insured[1]);
    let estate = CompanyEstate { row, receiver };
    let company = rig.insurer;
    let table = rig.world().get_mut::<ContractTable>();
    let estates = &mut table.intermediation.company_estates;
    estates.insert(company, estate);
    // The weekly collection of the others leaves it to its ranks.
    assert_eq!(rig.next_week(insurer, 90), 0);
    pay_retained(rig.sim.context_mut());
    assert_eq!((rig.stated().0, rig.cash(0), rig.cash(1)), (0, 70, 20));
    assert_eq!(
        rig.world().get::<ContractTable>().intermediation.debts[0].outstanding,
        10
    );
}
