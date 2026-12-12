//! Weekly group payroll, including claims retained after a row leaves employment.
use super::{Debt, DebtKind};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::stats::{transfer, Account, Accrual, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use crate::SimClock;

/// Explicit employment takes priority over the row's owning trading group.
pub(crate) fn payroll_employer(world: &WorldState, row: i32) -> Option<i32> {
    let agents = world.get::<AgentTable>();
    if *agents.owner.get(row as usize)? != OWNER_NPC {
        return None;
    }
    let state = &world.get::<ContractTable>().intermediation;
    if let Some(employment) = state.employment.get(&row) {
        return Some(employment.employer);
    }
    let group = *agents.group.get(row as usize)?;
    let kind = *world.get::<GroupTable>().kind.get(group as usize)?;
    matches!(kind, KIND_TRADING_COMPANY | KIND_CARRIER).then_some(group)
}

/// Make up a same-currency group cash shortfall for ordinary payroll or tax payments.
pub fn fund_group_cash(
    world: &mut WorldState,
    nodes: &NodeTable,
    group: i32,
    currency: i32,
    due: i64,
) -> i64 {
    let groups = world.get::<GroupTable>();
    if node_currency(nodes, groups.node[group as usize]) != currency || due <= 0 {
        return 0;
    }
    let mut available = groups.cash[group as usize].max(0).min(due);
    let count = world.get::<AgentTable>().count();
    for row in 0..count {
        if available == due {
            break;
        }
        if payroll_employer(world, row as i32) != Some(group) {
            continue;
        }
        let agents = world.get::<AgentTable>();
        if node_currency(nodes, agents.home[row]) != currency {
            continue;
        }
        available += transfer(
            world,
            Account::Merchant(row as i32),
            Account::Group(group),
            due - available,
            TransferKind::InternalFunding,
        );
    }
    available
}

fn pay(world: &mut WorldState, nodes: &NodeTable, debt: &Debt) -> i64 {
    let (Account::Group(group), Account::Households(home)) = (debt.debtor, debt.creditor) else {
        return 0;
    };
    if node_currency(nodes, home) != debt.currency
        || node_currency(nodes, world.household_account_node(home)) != debt.currency
    {
        return 0;
    }
    let available = fund_group_cash(world, nodes, group, debt.currency, debt.outstanding);
    transfer(
        world,
        debt.debtor,
        debt.creditor,
        available,
        TransferKind::WeeklyWage,
    )
}

/// Accrue current obligations once per week and settle prior claims before new wages.
pub(crate) fn pay_weekly_wages(world: &mut WorldState, nodes: &NodeTable, weekly_wage: i64) -> i64 {
    let turn = world.get::<SimClock>().turn;
    if weekly_wage <= 0
        && !world
            .get::<ContractTable>()
            .intermediation
            .debts
            .iter()
            .any(|debt| debt.kind == DebtKind::Wage && debt.outstanding > 0)
    {
        return 0;
    }
    if world.get::<ContractTable>().intermediation.payroll_turn == Some(turn) {
        return 0;
    }
    world.get_mut::<ContractTable>().intermediation.payroll_turn = Some(turn);
    let mut debts = std::mem::take(&mut world.get_mut::<ContractTable>().intermediation.debts);
    let mut order: Vec<_> = debts
        .iter()
        .enumerate()
        .filter(|(_, d)| d.kind == DebtKind::Wage && d.outstanding > 0)
        .map(|(i, d)| (d.debtor, d.accrual_turn, d.row, i))
        .collect();
    order.sort();
    let mut paid = 0;
    for (_, _, _, index) in order {
        let debt = &mut debts[index];
        let payment = pay(world, nodes, debt);
        debt.outstanding -= payment;
        paid += payment;
    }
    if weekly_wage > 0 {
        let count = world.get::<AgentTable>().count();
        for row in 0..count {
            let Some(group) = payroll_employer(world, row as i32) else {
                continue;
            };
            let home = world.get::<AgentTable>().home[row];
            let mut debt = Debt {
                debtor: Account::Group(group),
                creditor: Account::Households(home),
                currency: node_currency(nodes, home),
                kind: DebtKind::Wage,
                accrual_turn: turn,
                row: Some(row as i32),
                outstanding: weekly_wage,
            };
            let payment = pay(world, nodes, &debt);
            paid += payment;
            debt.outstanding -= payment;
            if debt.outstanding > 0 {
                let payee = debt.creditor.canonical(world);
                world.journal.accrue(Accrual {
                    week: turn,
                    payer: debt.debtor,
                    payee,
                    amount: debt.outstanding,
                    kind: TransferKind::WeeklyWage,
                });
                debts.push(debt);
            }
        }
    }
    debts.retain(|debt| debt.outstanding > 0);
    world.get_mut::<ContractTable>().intermediation.debts = debts;
    paid
}

#[cfg(test)]
mod tests {
    use super::super::Employment;
    use super::*;
    use crate::agents::groups::KIND_COMPANY;
    use crate::economy::HouseholdCash;
    use fes_core::{testing::flat_free_data_dir, WorldLevel};
    use fes_data::{FileDataSource, MapDef, SimulationConfig};

    fn rig(kind: u8, cash: i64, row_cash: &[i64]) -> (WorldState, NodeTable, i32) {
        let source = FileDataSource::new(flat_free_data_dir());
        let nodes = crate::world::build_nodes(
            &MapDef::load(&source).unwrap(),
            &SimulationConfig::defaults(),
        )
        .unwrap();
        let home = nodes.level_start(WorldLevel::City);
        let mut groups = GroupTable::default();
        groups.add(kind, home, -1, cash, false);
        let rows = row_cash.len();
        let agents = AgentTable {
            owner: vec![OWNER_NPC; rows],
            home: vec![home; rows],
            node: vec![home; rows],
            group: vec![0; rows],
            cash: row_cash.to_vec(),
            ..Default::default()
        };
        let mut world = WorldState::new();
        world.add(SimClock::default()).unwrap();
        world.add(groups).unwrap();
        world.add(agents).unwrap();
        world.add(ContractTable::default()).unwrap();
        world.add(HouseholdCash::new(nodes.count(), 0)).unwrap();
        (world, nodes, home)
    }

    #[test]
    fn facility_payroll_uses_only_hired_rows_and_accrues_once() {
        let (mut world, nodes, home) = rig(KIND_COMPANY, 4, &[100, 3]);
        world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                1,
                Employment {
                    employer: 0,
                    pre_hire_group: None,
                },
            );
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 7);
        assert_eq!(world.get::<AgentTable>().cash, [100, 0]);
        assert_eq!(world.get::<HouseholdCash>().cash[home as usize], 7);
        assert_eq!(
            world.get::<ContractTable>().intermediation.debts[0].outstanding,
            3
        );
        assert_eq!(world.journal.accruals()[0].amount, 3);
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 0);
        assert_eq!(world.get::<ContractTable>().intermediation.debts.len(), 1);
    }

    #[test]
    fn dismissed_claim_is_paid_before_idle_rows_current_wage() {
        let (mut world, nodes, home) = rig(KIND_COMPANY, 4, &[0, 0]);
        let state = &mut world.get_mut::<ContractTable>().intermediation;
        state.employment.insert(
            1,
            Employment {
                employer: 0,
                pre_hire_group: None,
            },
        );
        state.debts.push(Debt {
            debtor: Account::Group(0),
            creditor: Account::Households(home),
            currency: node_currency(&nodes, home),
            kind: DebtKind::Wage,
            accrual_turn: -1,
            row: Some(0),
            outstanding: 3,
        });
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 4);
        let debts = &world.get::<ContractTable>().intermediation.debts;
        assert_eq!(debts.len(), 1);
        assert_eq!((debts[0].row, debts[0].outstanding), (Some(1), 9));
        assert_eq!(world.get::<HouseholdCash>().cash[home as usize], 4);
        assert_eq!(
            world
                .journal
                .accruals()
                .iter()
                .map(|a| a.amount)
                .sum::<i64>(),
            9
        );
    }

    #[test]
    fn member_funding_uses_stable_row_order_and_preserves_wage_identity() {
        let (mut world, nodes, home) = rig(KIND_TRADING_COMPANY, 4, &[3, 5]);
        let debt = Debt {
            debtor: Account::Group(0),
            creditor: Account::Households(home),
            currency: node_currency(&nodes, home),
            kind: DebtKind::Wage,
            accrual_turn: 0,
            row: Some(0),
            outstanding: 10,
        };
        assert_eq!(pay(&mut world, &nodes, &debt), 10);
        assert_eq!(world.get::<AgentTable>().cash, [0, 2]);
        let funding: Vec<_> = world
            .journal
            .records()
            .iter()
            .filter(|record| record.kind == TransferKind::InternalFunding)
            .map(|record| (record.payer, record.amount))
            .collect();
        assert_eq!(
            funding,
            [(Account::Merchant(0), 3), (Account::Merchant(1), 3)]
        );
        assert!(world
            .journal
            .records()
            .iter()
            .filter(|record| record.kind == TransferKind::WeeklyWage)
            .all(|record| (record.payer, record.payee)
                == (Account::Group(0), Account::Households(home))));
    }

    #[test]
    fn arrears_use_accrual_turn_then_row_even_without_active_payroll() {
        let (mut world, nodes, home) = rig(KIND_COMPANY, 4, &[0, 0, 0]);
        let debts = &mut world.get_mut::<ContractTable>().intermediation.debts;
        for (turn, row) in [(1, 0), (0, 2), (0, 1)] {
            debts.push(Debt {
                debtor: Account::Group(0),
                creditor: Account::Households(home),
                currency: node_currency(&nodes, home),
                kind: DebtKind::Wage,
                accrual_turn: turn,
                row: Some(row),
                outstanding: 3,
            });
        }
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 0), 4);
        let debts = &world.get::<ContractTable>().intermediation.debts;
        assert_eq!(
            debts
                .iter()
                .map(|debt| debt.outstanding)
                .collect::<Vec<_>>(),
            [3, 2]
        );
        assert_eq!(world.get::<HouseholdCash>().cash[home as usize], 4);
        assert!(world.journal.accruals().is_empty());
    }

    #[test]
    fn foreign_home_accrues_once_and_retains_its_original_currency() {
        let (mut world, mut nodes, home) = rig(KIND_COMPANY, 100, &[100]);
        let foreign = (home + 1) as usize;
        nodes.continent[foreign] = nodes.continent[home as usize] + 1;
        world.get_mut::<AgentTable>().home[0] = foreign as i32;
        world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                0,
                Employment {
                    employer: 0,
                    pre_hire_group: None,
                },
            );
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 0);
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 0);
        assert_eq!(world.get::<GroupTable>().cash[0], 100);
        assert_eq!(world.get::<AgentTable>().cash[0], 100);
        assert_eq!(world.journal.accruals().len(), 1);
        let state = &world.get::<ContractTable>().intermediation;
        assert_eq!(state.payroll_turn, Some(0));
        assert_eq!(state.debts.len(), 1);
        assert_eq!(state.debts[0].outstanding, 10);
        assert_eq!(state.debts[0].currency, nodes.continent[foreign]);
        assert_eq!(state.debts[0].creditor, Account::Households(foreign as i32));
        world.get_mut::<AgentTable>().home[0] = home;
        world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .clear();
        world.get_mut::<SimClock>().turn = 1;
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 0), 0);
        assert_eq!(
            world.get::<ContractTable>().intermediation.debts[0].currency,
            nodes.continent[foreign]
        );
        assert_eq!(world.journal.accruals().len(), 1);
    }
}
