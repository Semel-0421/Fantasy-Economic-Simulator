//! Teaching scenarios (spec 5): the scenario switch, the results statement, scripted events and
//! objectives. Nothing here runs in free mode.
mod contract_text;
pub mod defs;
pub mod objectives;
#[cfg(test)]
mod opening_tests;
pub mod rules;
pub mod script;
pub mod statement;
mod stock;

pub use defs::{
    Effect, EventDef, FacilityKey, Goal, LicensedGood, ObjectiveDef, OpeningBuyerHold, ScenarioDef,
    StartingStock, Trigger,
};
pub use objectives::{ObjectiveView, Objectives};
pub use rules::{Opening, PendingRaid, ScenarioRules, UntoldRaid};
pub use script::{ScenarioContract, Script};
pub use statement::{StatementCosts, StatementLedger, StatementView};

use crate::agents::player::PlayerState;
use crate::agents::policy::PolicyState;
use crate::context::SimContext;
use crate::economy::HouseholdCash;
use crate::event_record::SimEventRecord;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpeningDelivery {
    pub market: i32,
    pub buyer: Account,
    pub good: i32,
    pub units: i32,
}

/// Records a guaranteed delivery that cannot enter the domestic retail lot book.
pub(crate) fn store_opening_delivery(
    ctx: &mut SimContext,
    market: i32,
    buyer: Account,
    good: i32,
    units: i32,
) {
    let receipt = &mut ctx.services.get_mut::<ScenarioRules>().stored_delivery;
    assert!(receipt.is_none() && units > 0);
    *receipt = Some(OpeningDelivery {
        market,
        buyer,
        good,
        units,
    });
}

/// The scenario state a running simulation keeps beside the world (never saved: scenarios do not
/// save, spec 9.2).
#[derive(Clone, Debug)]
pub struct ScenarioRun {
    pub ledger: StatementLedger,
    pub script: Script,
    pub objectives: Objectives,
    /// Weeks the scenario lasts; 0 for rules without a definition (it never ends).
    pub weeks: i32,
    pub ended: bool,
}

impl ScenarioRun {
    /// Starts a scenario on a freshly built world: places the player and its coins, then checks
    /// the script against the world.
    pub fn start(ctx: &mut SimContext, def: Option<&ScenarioDef>) -> Result<Self, String> {
        if let Some(def) = def {
            let at = script::Keys(ctx).node(&def.start_node)?;
            if let Some(stock) = &def.starting_stock {
                stock::place(ctx, at, stock)?;
            }
            place_player(ctx, at, def.start_coins)?;
            license_goods(ctx, &def.licensed)?;
        }
        let ledger = StatementLedger::start(ctx);
        let home = ledger.home();
        let empty = ScenarioDef::default();
        let def = def.unwrap_or(&empty);
        let script = Script::new(def, ctx, home)?;
        script.close_untold_roads(ctx);
        Ok(Self {
            ledger,
            script,
            objectives: Objectives::new(&def.objectives),
            weeks: def.weeks,
            ended: false,
        })
    }

    /// Weeks played.
    pub fn week(&self, ctx: &SimContext) -> i32 {
        ctx.player_weeks()
    }

    /// Called after each turn with the turn's events; appends the scenario's own events.
    pub fn after_turn(&mut self, ctx: &mut SimContext, events: &mut Vec<SimEventRecord>) {
        let week = self.week(ctx);
        let mut own = Vec::new();
        self.script.tick(ctx, week, &mut own);
        events.append(&mut own);
        self.ledger.record(ctx, events);
        let net_profit = self.ledger.view(ctx).net_profit;
        self.objectives
            .check(ctx, &self.script, net_profit, week, events);
        if self.weeks > 0 && week >= self.weeks {
            rules::release_opening(ctx);
            while let Some((&node, &amount)) = ctx.world.contract_cash.first_key_value() {
                crate::stats::release_contract_cash(&mut ctx.world, node, amount);
            }
            self.ended = true;
            events.push(SimEventRecord::ScenarioEnded {
                net_profit,
                objectives_done: self.objectives.done_count(),
                turn: ctx.turn(),
            });
        }
    }
}

/// Moves the player with exactly the requested start coins when local households can fund them.
pub(crate) fn place_player(ctx: &mut SimContext, at: i32, start_coins: i64) -> Result<(), String> {
    if start_coins < 0 {
        return Err("The player's start coins must be nonnegative.".into());
    }
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    let local = nodes.continent[at as usize];
    let player = world.get::<PlayerState>();
    let returns: Vec<_> = player
        .coins
        .iter()
        .enumerate()
        .filter_map(|(c, &cash)| {
            let home = (0..nodes.count() as i32)
                .find(|&node| nodes.continent[node as usize] as usize == c)?;
            (cash > 0).then(|| (c as i32, world.household_account_node(home), cash))
        })
        .collect();
    // The start node's households first, then the rest of the continent's, in node order.
    let mut seen = HashSet::new();
    let donors: Vec<_> = std::iter::once(at)
        .chain((0..nodes.count() as i32).filter(|&node| nodes.continent[node as usize] == local))
        .map(|node| world.household_account_node(node))
        .filter(|&node| seen.insert(node))
        .collect();
    let local_return = returns.iter().find(|&&(c, _, _)| c == local);
    let cash = &world.get::<HouseholdCash>().cash;
    let available: i128 = donors
        .iter()
        .map(|&node| {
            let refund = local_return
                .filter(|&&(_, home, _)| home == node)
                .map_or(0, |&(_, _, coins)| coins);
            (i128::from(cash[node as usize]) + i128::from(refund)).max(0)
        })
        .sum();
    if available < i128::from(start_coins) {
        return Err(format!(
            "The households of the start continent hold less than {} coins.",
            start_coins
        ));
    }
    for (continent, home, cash) in returns {
        transfer(
            world,
            Account::Player(continent),
            Account::Households(home),
            cash,
            TransferKind::Transfer,
        );
    }
    let mut left = start_coins;
    for node in donors {
        if left == 0 {
            break;
        }
        left -= transfer(
            world,
            Account::Households(node),
            Account::Player(local),
            left,
            TransferKind::Transfer,
        );
    }
    world.get_mut::<PlayerState>().node = at;
    Ok(())
}

/// Marks the scenario's special goods as licensed in their nations (the nation's policy list).
fn license_goods(ctx: &mut SimContext, list: &[LicensedGood]) -> Result<(), String> {
    for item in list {
        let keys = script::Keys(ctx);
        let good = keys.good(&item.good)?;
        let node = keys.node(&item.nation)?;
        let nodes = ctx.services.get::<NodeTable>();
        let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, node);
        if nation < 0 {
            return Err(format!("'{}' is in no nation.", item.nation));
        }
        let base = (good / fes_core::QualityGrade::COUNT as i32) as usize;
        let policy = ctx.world.get_mut::<PolicyState>();
        let row = nation as usize * policy.base_good_count + base;
        policy.licensed[row] = 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SimulationBuilder;
    use fes_core::testing::free_data_dir;
    use fes_data::{database::GameDatabase, FileDataSource, MapDef};

    #[test]
    fn arrival_moves_existing_coins_and_refuses_insufficient_funding_atomically() {
        let source = FileDataSource::new(free_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.world_prehistory_weeks = 0;
        let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        let local_home = ctx.world.household_account_node(0) as usize;
        ctx.world.get_mut::<HouseholdCash>().cash.fill(0);
        ctx.world.get_mut::<HouseholdCash>().cash[local_home] = 2;
        let player = ctx.world.get_mut::<PlayerState>();
        player.coins.fill(0);
        player.coins[0] = 1;
        let before = player.clone();
        ctx.world.journal.clear();

        assert!(place_player(ctx, 0, 4).is_err());
        assert_eq!(ctx.world.get::<PlayerState>(), &before);
        assert_eq!(ctx.world.get::<HouseholdCash>().cash[local_home], 2);
        assert!(ctx.world.journal.records().is_empty());

        place_player(ctx, 0, 3).unwrap();
        assert_eq!(ctx.world.get::<PlayerState>().coins[0], 3);
        assert_eq!(ctx.world.get::<HouseholdCash>().cash[local_home], 0);
        let [returned, funded] = ctx.world.journal.records() else {
            panic!("expected one wallet refund and one arrival transfer");
        };
        let local = Account::Households(local_home as i32);
        assert_eq!(
            (
                returned.payer,
                returned.payee,
                returned.amount,
                returned.kind
            ),
            (Account::Player(0), local, 1, TransferKind::Transfer)
        );
        assert_eq!(
            (funded.payer, funded.payee, funded.amount, funded.kind),
            (local, Account::Player(0), 3, TransferKind::Transfer)
        );
    }
}
