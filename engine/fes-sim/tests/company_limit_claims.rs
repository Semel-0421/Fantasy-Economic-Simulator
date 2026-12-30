//! A stopped company's outstanding creditor rights (NC26).
use crate::common::build_sample;
use crate::common::companies::{families, plant, Plant};
use crate::common::metals::set_turn;
use fes_sim::agents::companies::CompanyState::{Bankrupt, WindingUp};
use fes_sim::agents::intermediation::partnership::CapitalDebt;
use fes_sim::agents::intermediation::{Debt, DebtKind};
use fes_sim::agents::{ContractTable, GroupTable};
use fes_sim::stats::Account;
use fes_sim::testing::companies::{capital_debts, stand};
use fes_sim::world::node_currency;
use fes_sim::TurnPipeline;

#[test]
fn the_home_households_inherit_both_kinds_of_debt_only_at_the_limit() {
    for state in [Bankrupt, WindingUp] {
        let mut sim = build_sample(&[]);
        let family = families(&sim).next().unwrap();
        let home = sim.world().get::<GroupTable>().node[family as usize];
        let group = plant(&mut sim, home, Plant::default());
        let currency = node_currency(sim.context().services.get(), home);
        let debtor = Account::Group(sim.context_mut().world.get_mut::<GroupTable>().add(
            fes_sim::agents::groups::KIND_PRIVATE_ENTERPRISE,
            home,
            -1,
            0,
            false,
        ));
        let creditor = Account::Group(group);
        let world = &mut sim.context_mut().world;
        stand(world, group, (state, false));
        capital_debts(world).push(CapitalDebt {
            debtor,
            creditor,
            currency,
            made: 155,
            outstanding: 30,
            taken_over: None,
            before_successor: false,
        });
        world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .push(Debt {
                debtor,
                creditor,
                currency,
                kind: DebtKind::Commission,
                accrual_turn: 155,
                row: None,
                outstanding: 13,
            });

        for (week, owner) in [(155, creditor), (156, Account::Households(home))] {
            set_turn(&mut sim, week);
            TurnPipeline::new(Vec::new())
                .advance(sim.context_mut())
                .unwrap();
            let world = &mut sim.context_mut().world;
            let capital = capital_debts(world)
                .iter()
                .find(|debt| debt.debtor == debtor)
                .expect("the debtor has no coins for the capital debt");
            assert_eq!(
                (
                    capital.debtor,
                    capital.creditor,
                    capital.currency,
                    capital.outstanding
                ),
                (debtor, owner, currency, 30)
            );
            let debt = world
                .get::<ContractTable>()
                .intermediation
                .debts
                .iter()
                .find(|debt| debt.debtor == debtor)
                .expect("the debtor has no coins for the commission");
            assert_eq!(
                (debt.debtor, debt.creditor, debt.currency, debt.outstanding),
                (debtor, owner, currency, 13)
            );
        }
        crate::common::assert_saved_and_loaded(&sim);
    }
}

#[test]
fn a_money_order_keeps_the_company_open_beyond_the_limit() {
    use fes_sim::agents::companies::Companies;
    use fes_sim::agents::private_banks::postal::{has_post_office, send_order};
    use fes_sim::agents::{MoneyOrders, PurseState};

    let mut sim = build_sample(&[]);
    let mut offices = sim.world().get::<PurseState>().nation_nodes[1]
        .iter()
        .copied()
        .filter(|&node| has_post_office(sim.world(), node));
    let home = offices.next().unwrap();
    let to = offices.next().unwrap();
    let group = plant(
        &mut sim,
        home,
        Plant {
            cash: 500,
            ..Plant::default()
        },
    );
    let owner = Account::Group(group);
    set_turn(&mut sim, 155);
    send_order(sim.context_mut(), owner, home, to, 300).unwrap();
    set_turn(&mut sim, 156);
    stand(&mut sim.context_mut().world, group, (Bankrupt, false));
    TurnPipeline::new(Vec::new())
        .advance(sim.context_mut())
        .unwrap();
    assert_eq!(sim.world().get::<MoneyOrders>().under_way(owner), 300);
    assert!(sim.world().get::<Companies>().get(group).is_some());
}
