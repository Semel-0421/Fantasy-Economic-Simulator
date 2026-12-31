use fes_sim::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY, KIND_WHOLESALER};
use fes_sim::agents::{AgentTable, ContractTable, GroupTable};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, WorldState};
use std::collections::{BTreeMap, BTreeSet};

type Closing = BTreeMap<Account, i64>;

fn assert_genesis_seeding(world: &WorldState, pooled_rows: &BTreeSet<i32>, payee: Account) {
    let groups = world.get::<GroupTable>();
    assert!(
        pooled_rows.is_empty(),
        "Genesis precedes opening assignment"
    );
    if let Account::Group(group) = payee {
        assert!(!matches!(
            groups.kind[group as usize],
            KIND_CARRIER | KIND_TRADING_COMPANY | KIND_WHOLESALER
        ));
    }
}

fn assert_internal_funding(
    sim: &Simulation,
    record: &Record,
    row: i32,
    group: i32,
    closing: &mut Closing,
) {
    let world = sim.world();
    let nodes = sim.context().services.get::<NodeTable>();
    let agents = world.get::<AgentTable>();
    let groups = world.get::<GroupTable>();
    let contracts = &world.get::<ContractTable>().intermediation;
    let home = record.payer.node(world);
    let headquarters = record.payee.node(world);
    assert!(matches!(
        groups.kind[group as usize],
        KIND_CARRIER | KIND_TRADING_COMPANY
    ));
    assert_eq!(agents.group[row as usize], group);
    assert_eq!(contracts.groups[&group].headquarters, headquarters);
    let title = contracts.membership[&row].last().unwrap();
    assert_eq!(title.turn, record.turn);
    assert_ne!(title.previous_group, group);
    assert_eq!(
        nodes.continent[home as usize],
        nodes.continent[headquarters as usize]
    );
    let wallet = closing.get_mut(&record.payer).expect("seeded row wallet");
    assert!(*wallet >= record.amount, "{record:?}");
    *wallet -= record.amount;
}

fn assert_closing_matches_balances(world: &WorldState, mut closing: Closing) {
    let mut balances = BTreeMap::<_, i64>::new();
    for (account, amount) in Account::balances(world) {
        *balances.entry(account).or_default() += amount;
    }
    for (account, amount) in balances {
        assert_eq!(closing.remove(&account).unwrap_or(0), amount, "{account:?}");
    }
    assert!(closing.is_empty(), "unknown opening wallets: {closing:?}");
}

pub fn assert_opening_ledger(sim: &Simulation) -> BTreeMap<Account, i64> {
    let world = sim.world();
    let mut issued = BTreeMap::new();
    let mut closing = Closing::new();
    let mut pooled_rows = BTreeSet::new();
    assert!(world.journal.foreign_flows().is_empty());
    for record in world.journal.records() {
        assert_eq!(record.turn, 0);
        assert!(record.amount > 0);
        match (record.kind, record.payer, record.payee) {
            (TransferKind::Seeding, Account::Genesis, payee) => {
                assert_genesis_seeding(world, &pooled_rows, payee);
                *issued.entry(payee).or_default() += record.amount;
            }
            (TransferKind::InternalFunding, Account::Merchant(row), Account::Group(group)) => {
                assert!(pooled_rows.insert(row), "row {row} pooled more than once");
                assert_internal_funding(sim, record, row, group, &mut closing);
            }
            _ => panic!("unexpected opening posting: {record:?}"),
        }
        *closing.entry(record.payee).or_default() += record.amount;
    }
    assert_closing_matches_balances(world, closing);
    issued
}
