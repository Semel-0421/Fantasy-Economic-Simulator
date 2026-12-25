//! `agents.state_spending` (C# `StateSpendingSystem`, `Agents/Purses.cs`): each nation spends a
//! share of its reserve above target on wages, and another share on public wages to its towns.
use super::banks::BankState;
use super::money_ledger::{state_excess, transfer_to_nation_town_wages, transfer_to_nation_wages};
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::macro_accounts::record::{PublicWageMarks, PublicWageSource};
use crate::stats::{Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use fes_data::config::SimulationConfig;

/// C# `FinanceOrder.StateSpending`.
pub const ORDER: i32 = sim_order::LATE + 5;

/// `agents.state_spending`.
pub struct StateSpendingSystem;

impl System for StateSpendingSystem {
    fn id(&self) -> &'static str {
        "agents.state_spending"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let config = &ctx.services.database.config;
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        for n in 0..banks.nation_count(nodes) {
            let mut spend = |share: Fx, source, post: NationWages| {
                let world = &mut ctx.world;
                let excess = state_excess(world, nodes, banks, config, n).max(0);
                let wanted = share.mul_int(excess);
                pay_wages(world, nodes, config, (n, wanted), source, post);
            };
            let (excess, towns) = (PublicWageSource::Excess, PublicWageSource::Towns);
            let public_share = config.state_public_wage_share;
            spend(
                config.state_spending_share,
                excess,
                transfer_to_nation_wages,
            );
            spend(public_share, towns, transfer_to_nation_town_wages);
        }
        Ok(())
    }
}

type NationWages =
    fn(&mut WorldState, &NodeTable, &SimulationConfig, i32, Account, i64, TransferKind) -> i64;

/// Pays up to `wanted` coins of the nation's reserve as wages, marked by what they come from.
fn pay_wages(
    world: &mut WorldState,
    nodes: &NodeTable,
    config: &SimulationConfig,
    (nation, wanted): (i32, i64),
    source: PublicWageSource,
    post: NationWages,
) {
    if wanted <= 0 {
        return;
    }
    let amount = wanted.min(world.get::<BankState>().reserve[nation as usize].max(0));
    let payer = Account::BankReserve(nation);
    PublicWageMarks::pay(world, source, |world| {
        post(
            world,
            nodes,
            config,
            nation,
            payer,
            amount,
            TransferKind::Wage,
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::purses::PurseState;
    use crate::economy::{HouseholdCash, HouseholdState};
    use crate::{Simulation, SimulationBuilder};
    use fes_core::{testing::free_data_dir, WorldLevel};
    use fes_data::{database::GameDatabase, FileDataSource, MapDef};

    fn fixture(zero_weights: bool) -> Simulation {
        let source = FileDataSource::new(free_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.world_prehistory_weeks = 0;
        db.config.state_reserve_target = Fx::ZERO;
        db.config.state_spending_share = Fx::from_ratio(1, 2);
        db.config.state_public_wage_share = Fx::from_ratio(1, 2);
        if zero_weights {
            db.config.level_wage_weight.fill(Fx::ZERO);
        }
        let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let world = &mut sim.context_mut().world;
        world.get_mut::<BankState>().reserve.fill(0);
        world.get_mut::<BankState>().reserve[0] = 120;
        world.get_mut::<HouseholdCash>().desired_necessity.fill(0);
        world.journal.clear();
        sim
    }

    #[test]
    fn state_wages_without_population_destroy_nothing() {
        let mut sim = fixture(false);
        let ctx = sim.context_mut();
        ctx.world.get_mut::<HouseholdState>().population.fill(0);
        StateSpendingSystem.execute(ctx).unwrap();
        assert_eq!(ctx.world.get::<BankState>().reserve[0], 120);
        assert!(ctx.world.journal.records().is_empty());
    }

    #[test]
    fn state_wages_without_weight_destroy_nothing() {
        let mut sim = fixture(true);
        let ctx = sim.context_mut();
        let node = ctx.world.get::<PurseState>().nation_nodes[0][0];
        ctx.world.get_mut::<HouseholdState>().population[node as usize] = 100;
        StateSpendingSystem.execute(ctx).unwrap();
        assert_eq!(ctx.world.get::<BankState>().reserve[0], 120);
        assert!(ctx.world.journal.records().is_empty());
    }

    #[test]
    fn state_spending_journals_both_wage_payments() {
        let mut sim = fixture(false);
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let town = ctx.world.get::<PurseState>().nation_nodes[0]
            .iter()
            .copied()
            .find(|&node| {
                nodes.level_of(node) != WorldLevel::Village
                    && (!nodes.absorbed() || nodes.core[node as usize] == node)
            })
            .unwrap();
        let households = ctx.world.get_mut::<HouseholdCash>();
        households.desired_necessity[town as usize] = 1_000_000;
        let before: i64 = ctx.world.get::<HouseholdCash>().cash.iter().sum();
        StateSpendingSystem.execute(ctx).unwrap();
        assert_eq!(ctx.world.get::<BankState>().reserve[0], 30);
        let after: i64 = ctx.world.get::<HouseholdCash>().cash.iter().sum();
        assert_eq!(after - before, 90);
        let records = ctx.world.journal.records();
        assert_eq!(records.iter().map(|r| r.amount).sum::<i64>(), 90);
        let last = records.last().unwrap();
        assert_eq!((last.payee, last.amount), (Account::Households(town), 30));
        assert!(records.iter().all(|r| r.payer == Account::BankReserve(0)
            && matches!(r.payee, Account::Households(_))
            && r.kind == TransferKind::Wage));
    }
}
