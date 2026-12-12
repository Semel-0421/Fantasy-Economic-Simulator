//! The weekly collector of stored debts (plan line 206). Step 1b collects unpaid tolls only.
use super::hiring::{pay_from_unit, payroll_employer, Conversion};
use super::{Debt, DebtKind};
use crate::agents::ContractTable;
use crate::stats::{Account, TransferKind};
use crate::world::{NodeTable, WorldState};

/// Store tolls a detached job left unpaid. A row paying for its employer owes them as the group.
pub(crate) fn record_toll_debts(world: &mut WorldState, debts: Vec<Debt>) {
    if debts.is_empty() || world.try_get::<ContractTable>().is_none() {
        return;
    }
    let debts: Vec<_> = debts
        .into_iter()
        .map(|mut debt| {
            if let Some(group) = debt.row.and_then(|row| payroll_employer(world, row)) {
                debt.debtor = Account::Group(group);
            }
            debt
        })
        .collect();
    world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .extend(debts);
}

/// Collect each debtor's unpaid tolls, oldest accrual turn first, then by creditor treasury.
/// Funding follows line 280; reserve-blocked amounts remain due. Returns the principal discharged
/// in the obligations' currencies. Treasury receipts are the actual journal postings.
pub(crate) fn collect_toll_arrears(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
) -> i64 {
    if world.try_get::<ContractTable>().is_none() {
        return 0;
    }
    let mut debts = std::mem::take(&mut world.get_mut::<ContractTable>().intermediation.debts);
    let mut order: Vec<_> = debts
        .iter()
        .enumerate()
        .filter(|(_, debt)| debt.kind == DebtKind::Toll && debt.outstanding > 0)
        .map(|(index, debt)| {
            (
                debt.debtor,
                debt.accrual_turn,
                debt.creditor,
                debt.row,
                index,
            )
        })
        .collect();
    order.sort();
    let mut discharged = 0;
    for (_, _, _, _, index) in order {
        let debt = &mut debts[index];
        let kind = match debt.debtor {
            Account::Group(_) => TransferKind::ShipperToll,
            _ => TransferKind::Tax,
        };
        let principal = pay_from_unit(world, nodes, Some(conversion), debt, kind);
        debt.outstanding -= principal;
        discharged += principal;
    }
    debts.retain(|debt| debt.outstanding > 0);
    world.get_mut::<ContractTable>().intermediation.debts = debts;
    discharged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::facilities::OWNER_NPC;
    use crate::agents::groups::KIND_TRADING_COMPANY;
    use crate::agents::{AgentTable, GroupTable};
    use crate::economy::settlement::exchange::ExchangeBudget;
    use crate::world::node_currency;
    use crate::SimClock;
    use fes_core::{testing::flat_free_data_dir, Fx, WorldLevel};
    use fes_data::{FileDataSource, MapDef, SimulationConfig};

    #[test]
    fn member_row_toll_is_owed_and_collected_by_its_company() {
        let source = FileDataSource::new(flat_free_data_dir());
        let nodes = crate::world::build_nodes(
            &MapDef::load(&source).unwrap(),
            &SimulationConfig::defaults(),
        )
        .unwrap();
        let home = nodes.level_start(WorldLevel::City);
        let mut groups = GroupTable::default();
        groups.add(KIND_TRADING_COMPANY, home, -1, 2, false);
        let mut banks = crate::agents::BankState::new(1, 1);
        banks.reserve[0] = 0;
        let mut world = WorldState::new();
        world.add(SimClock::default()).unwrap();
        world.add(groups).unwrap();
        world
            .add(AgentTable {
                owner: vec![OWNER_NPC; 2],
                home: vec![home; 2],
                node: vec![home; 2],
                group: vec![0; 2],
                cash: vec![4, 9],
                ..Default::default()
            })
            .unwrap();
        world.add(ContractTable::default()).unwrap();
        world.add(banks).unwrap();
        let toll = Debt {
            debtor: Account::Merchant(1),
            creditor: Account::BankReserve(0),
            currency: node_currency(&nodes, home),
            kind: DebtKind::Toll,
            accrual_turn: 0,
            row: Some(1),
            outstanding: 7,
        };
        record_toll_debts(&mut world, vec![toll.clone()]);
        let debts = &world.get::<ContractTable>().intermediation.debts;
        assert_eq!(debts[0].debtor, Account::Group(0));

        let mut budget = ExchangeBudget::new(&[0]);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::ZERO,
        };
        assert_eq!(collect_toll_arrears(&mut world, &nodes, &mut conversion), 7);
        assert_eq!(world.get::<GroupTable>().cash[0], 0);
        assert_eq!(world.get::<AgentTable>().cash, [0, 8]);
        assert_eq!(world.get::<crate::agents::BankState>().reserve[0], 7);
        assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
        let legs: Vec<_> = world
            .journal
            .records()
            .iter()
            .map(|record| (record.payer, record.payee, record.amount, record.kind))
            .collect();
        assert_eq!(
            legs,
            [
                (
                    Account::Merchant(0),
                    Account::Group(0),
                    4,
                    TransferKind::InternalFunding
                ),
                (
                    Account::Merchant(1),
                    Account::Group(0),
                    1,
                    TransferKind::InternalFunding
                ),
                (
                    Account::Group(0),
                    Account::BankReserve(0),
                    7,
                    TransferKind::ShipperToll
                ),
            ]
        );
    }
}
