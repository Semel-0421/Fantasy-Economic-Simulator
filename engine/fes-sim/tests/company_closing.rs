//! Solvent and insolvent endings, the original bases for losses, and the final tax bill (NC13).
use crate::common::companies::{families, plant, Plant};
use crate::common::credibility::records_since;
use crate::common::metals::set_turn;
use crate::common::{build_sample, coin_gap, sample_config};
use fes_core::Fx;
use fes_sim::agents::companies::{Companies, CompanyBankrupt, CompanyClosed, CompanyState};
use fes_sim::agents::groups::KIND_CLOSED_COMPANY;
use fes_sim::agents::intermediation::partnership::Liability::Limited;
use fes_sim::agents::intermediation::tax::{
    TaxAccrual, TaxAmount, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey,
};
use fes_sim::agents::{BondTable, ContractTable, GroupTable};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::{entry_mut, stand};
use fes_sim::world::{node_currency, NodeBanks};
use fes_sim::{Simulation, SimulationBuilder, TurnPipeline};

struct Closing {
    sim: Simulation,
    group: i32,
    seat: i32,
    owners: [Account; 2],
}

impl Closing {
    fn new(cash: i64) -> Self {
        Self::in_world(build_sample(&[]), cash)
    }

    fn in_world(mut sim: Simulation, cash: i64) -> Self {
        let [first, second]: [i32; 2] = families(&sim)
            .take(2)
            .collect::<Vec<_>>()
            .try_into()
            .expect("two families");
        let owners = [Account::Group(first), Account::Group(second)];
        let seat = sim.world().get::<GroupTable>().node[first as usize];
        let group = plant(
            &mut sim,
            seat,
            Plant {
                cash,
                members: vec![(owners[0], 150, Limited), (owners[1], 50, Limited)],
                ..Plant::default()
            },
        );
        set_turn(&mut sim, 4);
        Self {
            sim,
            group,
            seat,
            owners,
        }
    }

    fn bond(&mut self) {
        let bonds = self.sim.context_mut().world.get_mut::<BondTable>();
        let at = bonds.push_holding(self.group, self.seat, 100);
        bonds.interest[at] = 10;
    }

    fn finish(&mut self) -> (Option<CompanyClosed>, Option<CompanyBankrupt>) {
        let gap = coin_gap(&self.sim);
        TurnPipeline::new(Vec::new())
            .advance(self.sim.context_mut())
            .unwrap();
        assert_eq!(coin_gap(&self.sim), gap);
        let world = self.sim.world();
        assert_eq!(
            world.get::<GroupTable>().kind[self.group as usize],
            KIND_CLOSED_COMPANY
        );
        assert_eq!(Account::Group(self.group).spendable(world), Some(0));
        assert!(!world.get::<BondTable>().issuer.contains(&self.group));
        let mut closed = None;
        let mut bankrupt = None;
        for event in self.sim.context().events.turn_log() {
            let event = event.as_ref().as_any();
            if let Some(end) = event
                .downcast_ref::<CompanyClosed>()
                .filter(|e| e.company == self.group)
            {
                assert!(closed.replace(*end).is_none());
            }
            if let Some(end) = event
                .downcast_ref::<CompanyBankrupt>()
                .filter(|e| e.company == self.group)
            {
                assert!(bankrupt.replace(*end).is_none());
            }
        }
        assert_ne!(closed.is_some(), bankrupt.is_some());
        (closed, bankrupt)
    }

    fn parts(&self) -> [i64; 2] {
        let records = records_since(&self.sim, 0);
        self.owners.map(|owner| {
            records
                .iter()
                .filter(|r| {
                    r.0 == Account::Group(self.group)
                        && r.1 == owner
                        && r.3 == TransferKind::Transfer
                })
                .map(|r| r.2)
                .sum()
        })
    }
}

#[test]
fn a_loss_is_shared_by_base_and_a_surplus_by_stake() {
    for (cash, bases, expected) in [
        (100, [150, 50], [75, 25]),
        (120, [100, 100], [110, 10]),
        (280, [100, 100], [210, 70]),
    ] {
        let mut firm = Closing::new(cash);
        let entry = entry_mut(&mut firm.sim.context_mut().world, firm.group);
        for (member, base) in entry.members.iter_mut().zip(bases) {
            member.base = base;
        }
        assert_eq!(firm.finish().0.unwrap().paid_out, cash);
        assert_eq!(firm.parts(), expected);
    }
}

#[test]
fn a_negative_part_is_zero_and_the_others_bear_the_rest_even_in_bankruptcy() {
    for state in [CompanyState::Bankrupt, CompanyState::WindingUp] {
        let mut firm = Closing::new(100);
        let world = &mut firm.sim.context_mut().world;
        stand(world, firm.group, (state, false));
        let entry = entry_mut(world, firm.group);
        entry.members[0].base = 1;
        entry.members[1].base = 199;
        firm.finish();
        assert_eq!(firm.parts(), [100, 0]);
    }
}

#[test]
fn a_long_bond_is_paid_at_once_at_the_closing() {
    let mut firm = Closing::new(200);
    firm.bond();
    let (end, _) = firm.finish();
    assert_eq!(end.unwrap().paid_out, 90);
    let paid = records_since(&firm.sim, 0);
    let own = paid
        .iter()
        .filter(|r| r.0 == Account::Group(firm.group))
        .map(|r| (r.3, r.2))
        .take(2)
        .collect::<Vec<_>>();
    assert_eq!(
        own,
        [
            (TransferKind::Interest, 10),
            (TransferKind::BondRedeem, 100)
        ]
    );
    assert_eq!(firm.parts().iter().sum::<i64>(), 90);
}

#[test]
fn with_too_few_coins_it_is_bankrupt_that_week() {
    let mut firm = Closing::new(90);
    firm.bond();
    let end = firm.finish().1.unwrap();
    assert_eq!(
        (end.proceeds, end.paid, end.lost, end.by_members),
        (90, 90, 20, 0)
    );
    assert_eq!(firm.parts(), [0, 0]);
}

#[test]
fn the_members_may_found_again_after_the_end() {
    let mut firm = Closing::new(110);
    firm.bond();
    assert_eq!(firm.finish().0.unwrap().paid_out, 0);
    let book = firm.sim.world().get::<Companies>();
    assert!(book.get(firm.group).is_none());
    for owner in firm.owners {
        assert!(book.stake_of(owner).is_none());
    }
    crate::common::assert_saved_and_loaded(&firm.sim);
}

#[test]
fn the_open_quarter_is_taxed_before_the_payment() {
    check_final_tax(Closing::new(120));
}

#[test]
fn quarter_end_with_weekly_settlement_is_taxed_once() {
    let mut firm = Closing::new(120);
    set_turn(&mut firm.sim, 12);
    check_final_tax(firm);
}

#[test]
fn quarter_end_without_weekly_settlement_is_taxed_before_payment() {
    let sim = SimulationBuilder::from_data(&sample_config(&[]), 42)
        .unwrap()
        .remove_system("agents.contracts")
        .build()
        .unwrap();
    let mut firm = Closing::in_world(sim, 120);
    set_turn(&mut firm.sim, 12);
    check_final_tax(firm);
}

fn check_final_tax(mut firm: Closing) {
    firm.bond();
    let ctx = firm.sim.context_mut();
    let taxpayer = Account::Group(firm.group);
    let currency = node_currency(ctx.services.get(), firm.seat);
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get(), firm.seat);
    let period = TaxPeriodKey {
        taxpayer,
        start_turn: 0,
    };
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    assert!(ledger.open_period(
        period,
        TaxJurisdictionPeriod {
            nation,
            currency,
            rate_permille: 200,
            end_turn: None
        }
    ));
    assert!(ledger.accrue(TaxAccrual {
        actor: taxpayer,
        week: 3,
        period,
        currency,
        to_jurisdiction_raw: Fx::ONE_RAW,
        kind: TaxEntryKind::GoodsRevenue,
        amount: TaxAmount::from_coins(100),
        links: Vec::new()
    }));
    let quarter_end = ctx.clock().is_quarter_end();
    let end = firm.finish().1.unwrap();
    assert_eq!((end.paid, end.lost), (120, 10));
    if quarter_end {
        // The quarter closes the journal. Of 120, only 100 reached bondholders.
        let credit = firm
            .sim
            .context()
            .services
            .get::<fes_sim::agents::CreditStats>();
        assert_eq!((credit.bonds_paid, credit.bonds_lost), (100, 10));
        return;
    }
    let paid = records_since(&firm.sim, 0);
    let out = paid
        .iter()
        .filter(|r| r.0 == taxpayer)
        .map(|r| (r.3, r.2))
        .collect::<Vec<_>>();
    assert_eq!(
        out,
        [
            (TransferKind::CompanyTax, 20),
            (TransferKind::Interest, 10),
            (TransferKind::BondRedeem, 90)
        ]
    );
}
