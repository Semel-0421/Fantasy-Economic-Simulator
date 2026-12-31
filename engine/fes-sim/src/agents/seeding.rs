//! The world-level call of C# `MoneyLedger.Seed`: collects the coins held outside the tables the
//! ledger fills (C# `ContinentMoney`'s player, business and noble parts) and runs `ledger::seed`.
use super::banks::BankState;
use super::facilities::FacilityTable;
use super::groups::GroupTable;
use super::ledger::{seed, SeedInputs};
use super::merchants::AgentTable;
use super::nobles::NobleState;
use super::player::PlayerState;
use super::private_banks::deposits::CustodyTable;
use super::private_banks::fund::FundTable;
use super::private_banks::term::TermBuckets;
use super::purses::PurseState;
use super::requests::RequestBoard;
use super::securities::VentureTable;
use super::ContractTable;
use crate::economy::{CurrencyState, HouseholdCash, HouseholdState};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_data::SimulationConfig;

mod opening;
pub(crate) use opening::{
    assign_opening, quarterly_role_candidates, OperatingRow, RelocationOpportunities,
    RoleReservations,
};

/// Per continent: the player's coins, also those parked in open purchases.
fn player_money(world: &WorldState, continents: usize) -> Vec<i64> {
    let mut money = world.get::<PlayerState>().coins.clone();
    money.resize(continents, 0);
    for (c, held) in money.iter_mut().enumerate() {
        *held += super::receipts::escrowed_coins(world, c as i32);
    }
    money
}

/// The cash of the interest groups, and the vaults of those that are banks.
fn add_group_money(world: &WorldState, nodes: &NodeTable, money: &mut [i64]) {
    let groups = world.get::<GroupTable>();
    let custody = world.try_get::<CustodyTable>();
    let vaults = custody.map_or(&[][..], |custody| &custody.vault);
    let cash = groups.node.iter().zip(&groups.cash);
    let term = world.try_get::<TermBuckets>().map_or(&[][..], |t| &t.coins);
    let funds = world.try_get::<FundTable>().map_or(&[][..], |f| &f.coins);
    for (&node, &coins) in cash
        .chain(groups.node.iter().zip(vaults))
        .chain(groups.node.iter().zip(term))
        .chain(groups.node.iter().zip(funds))
    {
        money[nodes.continent[node as usize] as usize] += coins;
    }
}

/// Per continent: the player's coins, the cash of facilities, merchant groups (by home), interest
/// groups and ventures on it, its private banks' vaults and its noble houses' cash.
pub fn other_money(world: &WorldState, nodes: &NodeTable) -> Vec<i64> {
    let continents = nodes.continent_count() as usize;
    let continent_of = |node: i32| nodes.continent[node as usize] as usize;
    let mut money = player_money(world, continents);
    let facilities = world.get::<FacilityTable>();
    for f in 0..facilities.count() {
        money[continent_of(facilities.node[f])] += facilities.cash[f];
    }
    let agents = world.get::<AgentTable>();
    for a in 0..agents.count() {
        money[continent_of(agents.home[a])] += agents.cash[a];
    }
    add_group_money(world, nodes, &mut money);
    let ventures = world.get::<VentureTable>();
    for v in 0..ventures.count() {
        money[ventures.continent[v] as usize] += ventures.cash[v];
    }
    let houses = world.get::<NobleState>();
    for node in 0..nodes.count() {
        money[nodes.continent[node] as usize] += houses.cash[node];
    }
    for (&node, &coins) in &world.contract_cash {
        money[continent_of(node)] += coins;
    }
    if let Some(contracts) = world.try_get::<ContractTable>() {
        for escrow in contracts.intermediation.escrows.values() {
            money[escrow.currency as usize] += escrow.balance;
        }
    }
    for (buyer, amount) in super::order_system::reserved_balances(world) {
        money[continent_of(buyer.node(world))] += amount;
    }
    for (treasury, amount) in Account::company_tax_hold_balances(world) {
        money[continent_of(treasury.node(world))] += amount;
    }
    let kept = Account::kept_apart(world).chain(Account::fiscal_balances(world));
    let kept = kept.chain(Account::hoard_balances(world));
    for (account, amount) in kept.chain(Account::chest_balances(world)) {
        money[continent_of(account.node(world))] += amount;
    }
    for (transit, amount) in Account::relocation_cash_balances(world) {
        money[continent_of(transit.node(world))] += amount;
    }
    if let Some(reserve) = world.opening_reserve {
        for (_, amount) in reserve.balances() {
            money[reserve.currency() as usize] += amount;
        }
    }
    // Coins held in escrow by the request board.
    for (node, escrow) in world.get::<RequestBoard>().escrow_by_node() {
        money[continent_of(node)] += escrow;
    }
    money
}

/// C# `MoneyLedger.Seed(world, config)`.
pub fn seed_money(world: &mut WorldState, nodes: &NodeTable, config: &SimulationConfig) {
    // Sized-start facility cash and noble purses are already in other_money. Opening stock is
    // traders' goods: its value neither removes nor creates coins in the ledger.
    let other = other_money(world, nodes);
    let inputs = SeedInputs {
        nodes,
        config,
        currency: world.get::<CurrencyState>(),
        population: &world.get::<HouseholdState>().population,
        other_money: &other,
    };
    let balances = seed(
        &inputs,
        world.get::<PurseState>(),
        world.get::<BankState>(),
        world.get::<HouseholdCash>(),
    );
    for (account, amount) in balances {
        if amount < 0 {
            transfer(
                world,
                account,
                Account::Genesis,
                -amount,
                TransferKind::WriteOff,
            );
        } else {
            transfer(
                world,
                Account::Genesis,
                account,
                amount,
                TransferKind::Seeding,
            );
        }
    }
    let issued: Vec<i64> = (0..nodes.continent_count() as usize)
        .map(|c| continent_money(world, nodes, c))
        .collect();
    let currency = world.get_mut::<CurrencyState>();
    currency.coin_supply.clone_from(&issued);
    currency.baseline_coin_supply.clone_from(&issued);
    currency.money_total.clone_from(&issued);
    currency.baseline_money_total.clone_from(&issued);
    world.get_mut::<HouseholdCash>().start_year();
}

pub(crate) fn seed_column(
    world: &mut WorldState,
    account: impl Fn(i32) -> Account,
    balances: Vec<i64>,
) {
    for (id, amount) in balances.into_iter().enumerate() {
        transfer(
            world,
            Account::Genesis,
            account(id as i32),
            amount,
            TransferKind::Seeding,
        );
    }
}

/// C# `MoneyLedger.ContinentMoney`: every coin of a continent, wherever it is, debts counted as
/// they stand (the coin-conservation total).
pub fn continent_money(world: &WorldState, nodes: &NodeTable, continent: usize) -> i64 {
    let other = other_money(world, nodes);
    let bank = world.get::<BankState>();
    let purses = world.get::<PurseState>();
    let households = world.get::<HouseholdCash>();
    let tag = continent as i32;
    let mut money = other[continent] + bank.international_reserve[continent];
    for n in 0..purses.nation_count {
        if purses.continent_of(n) == tag {
            money += bank.reserve[n] + bank.national_custody[n];
        }
    }
    for node in 0..nodes.count() {
        if nodes.continent[node] as usize == continent {
            money += households.cash[node] + households.spent[node];
        }
    }
    money
}
