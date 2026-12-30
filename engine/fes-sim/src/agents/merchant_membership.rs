//! `agents.merchant_membership` (C# `MerchantMembershipSystem`, DEC-086): each year a group not in
//! an association may join the merchant guild of its home's region, else the richest company of its
//! nation. Members pay a yearly fee on cash above their starting cash, and the association tops up
//! a member running short from a share of its own cash.
use super::companies::Companies;
use super::facilities::OWNER_NPC;
use super::finance::IncomeTaxState;
use super::groups::{GroupTable, KIND_COMPANY, KIND_GUILD};
use super::intermediation::hiring::payroll_employer;
use super::merchants::{capital_start, AgentTable};
use super::orders::MerchantTripStats;
use super::regional_guilds::guild_region;
use crate::agents::merchants::coins_at_bank::{draw, own_coins};
use crate::agents::merchants::exits::dormancy::is_dormant;
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_core::det::det_hash;
use fes_core::{DetRandom, WorldLevel};
use fes_data::SimulationConfig;

/// C# `FinanceOrder.MerchantMembership`.
pub const ORDER: i32 = sim_order::LATE + 25;

/// `agents.merchant_membership`. `open_at` (per node, the groups a merchant could join there, in
/// table order) is rebuilt each new year before use.
#[derive(Default)]
pub struct MerchantMembershipSystem {
    open_at: Vec<Vec<i32>>,
}

impl System for MerchantMembershipSystem {
    fn id(&self) -> &'static str {
        "agents.merchant_membership"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let config = &ctx.services.database.config;
        let enabled = config.merchant_join_share.raw() > 0;
        let (seed, turn) = (ctx.seed(), ctx.turn());
        let nodes = ctx.services.get::<NodeTable>();
        let year = ctx.clock().is_new_year();
        let world = &mut ctx.world;
        if year && enabled {
            self.list_open_groups(world, nodes.count());
        }
        let stream = det_hash::of("agents.merchant_join");
        let mut fees = 0i64;
        for a in 0..world.get::<AgentTable>().count() {
            let agents = world.get::<AgentTable>();
            if agents.owner[a] != OWNER_NPC {
                continue;
            }
            if payroll_employer(world, a as i32).is_some() {
                world.get_mut::<AgentTable>().association[a] = -1;
                continue;
            }
            if !enabled {
                continue;
            }
            let association = agents.association[a];
            if is_dormant(world, a as i32) {
                continue;
            }
            if association >= 0 {
                fees += deal(world, config, seed, a, association as usize, year);
            } else if year
                && DetRandom::for_key(seed, turn, stream, a as i32, 0)
                    .next_fx01()
                    .raw()
                    < config.merchant_join_share.raw()
            {
                let found = self.find(world.get::<GroupTable>(), nodes, agents.home[a]);
                world.get_mut::<AgentTable>().association[a] = found;
            }
        }
        ctx.services
            .get_mut::<MerchantTripStats>()
            .spent_fees_to_associations += fees;
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};

        vec![LiveValue::new(
            "MerchantMembershipSystem.open_at",
            Written::YearOpening,
            self.open_at
                .iter()
                .flat_map(|row| {
                    std::iter::once(row.len() as i64).chain(row.iter().copied().map(i64::from))
                })
                .collect(),
        )]
    }
}

impl MerchantMembershipSystem {
    fn find(&self, groups: &GroupTable, nodes: &NodeTable, home: i32) -> i32 {
        let guild = self.richest(groups, KIND_GUILD, guild_region(nodes, home));
        let nation = nodes.ancestor_at(home, WorldLevel::Nation);
        let association = guild.or_else(|| self.richest(groups, KIND_COMPANY, nation));
        association.unwrap_or(-1)
    }

    /// The first of the richest open groups of a kind at a node.
    fn richest(&self, groups: &GroupTable, kind: u8, node: i32) -> Option<i32> {
        let open = self.open_at.get(node as usize)?.iter().copied();
        let of_kind = open.filter(|&g| groups.kind[g as usize] == kind);
        of_kind.max_by_key(|&g| (groups.cash[g as usize], std::cmp::Reverse(g)))
    }

    /// A founded company is no association: its coins are its owners'.
    fn list_open_groups(&mut self, world: &WorldState, node_count: usize) {
        let (groups, companies) = (world.get::<GroupTable>(), world.get::<Companies>());
        self.open_at.resize_with(node_count, Vec::new);
        for list in &mut self.open_at {
            list.clear();
        }
        for g in 0..groups.count() {
            let joined = groups.is_merchant_guild(g) || groups.kind[g] == KIND_COMPANY;
            if groups.is_player[g] == 0 && joined && companies.get(g as i32).is_none() {
                self.open_at[groups.node[g] as usize].push(g as i32);
            }
        }
    }
}

/// C# `DealWithAssociation`; returns the fee paid.
fn deal(
    world: &mut WorldState,
    config: &SimulationConfig,
    seed: u64,
    a: usize,
    association: usize,
    year: bool,
) -> i64 {
    let start = capital_start(config, seed, a as i32);
    let member = Account::Merchant(a as i32);
    let group = Account::Group(association as i32);
    let coins = own_coins(world, a);
    let mut fee = 0;
    if year && coins > start {
        let due = config.merchant_member_fee.mul_int(coins - start);
        draw(world, a as i32, due);
        fee = transfer(world, member, group, due, TransferKind::Fee);
    }
    let floor = config.merchant_support_floor.mul_int(start);
    let need = floor - own_coins(world, a);
    if need <= 0 {
        return fee;
    }
    let budget = config
        .merchant_support_share
        .mul_int(world.get::<GroupTable>().cash[association].max(0));
    let grant = transfer(
        world,
        group,
        member,
        need.min(budget),
        TransferKind::Subsidy,
    );
    world
        .get_mut::<IncomeTaxState>()
        .move_merchant_capital(a, grant);
    fee
}

#[cfg(test)]
mod tests {
    use super::*;
    use fes_core::{testing::free_data_dir, Fx};
    use fes_data::{database::GameDatabase, FileDataSource};

    #[test]
    fn v09_owned_and_hired_rows_leave_associations_and_can_rejoin_after_exit() {
        use super::super::groups::KIND_TRADING_COMPANY;
        use super::super::intermediation::Employment;
        use super::super::ContractTable;

        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        std::sync::Arc::make_mut(&mut ctx.services.database)
            .config
            .merchant_join_share = Fx::ONE;
        let agents = ctx.world.get::<AgentTable>();
        let nodes = ctx.services.get::<NodeTable>();
        let rows: Vec<_> = (0..agents.count())
            .filter(|&row| {
                agents.owner[row] == OWNER_NPC && payroll_employer(&ctx.world, row as i32).is_none()
            })
            .take(2)
            .collect();
        let [member, hired] = rows[..] else {
            unreachable!()
        };
        let (home, previous) = (agents.home[member], agents.group[member]);
        let company =
            ctx.world
                .get_mut::<GroupTable>()
                .add(KIND_TRADING_COMPANY, home, -1, 0, false);
        let region = guild_region(nodes, home);
        let association = ctx
            .world
            .get_mut::<GroupTable>()
            .add(KIND_GUILD, region, -1, 0, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.group[member] = company;
        agents.association[member] = association;
        agents.association[hired] = association;
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                hired as i32,
                Employment {
                    employer: company,
                    pre_hire_group: None,
                },
            );

        let mut system = MerchantMembershipSystem::default();
        system.execute(ctx).unwrap();
        for row in [member, hired] {
            assert_eq!(ctx.world.get::<AgentTable>().association[row], -1);
        }
        ctx.world.get_mut::<AgentTable>().group[member] = previous;
        system.execute(ctx).unwrap();
        assert!(ctx.world.get::<AgentTable>().association[member] >= 0);
        assert_eq!(ctx.world.get::<AgentTable>().association[hired], -1);
    }

    #[test]
    fn membership_fee_and_support_settle_between_member_and_association() {
        let mut config = GameDatabase::load(&FileDataSource::new(free_data_dir()))
            .unwrap()
            .config;
        config.merchant_member_fee = Fx::ONE;
        config.merchant_support_floor = Fx::ONE;
        config.merchant_support_share = Fx::ONE;
        let start = capital_start(&config, 42, 0);
        let mut agents = AgentTable::default();
        agents.add(0, OWNER_NPC, 0, 0, start + 10);
        agents.add(0, OWNER_NPC, 0, 0, 0);
        let mut groups = GroupTable::default();
        groups.add(KIND_GUILD, 0, 0, 0, false);
        let mut tax = IncomeTaxState::new(1);
        tax.merchant_start.resize(2, 0);
        let mut world = WorldState::new();
        world.add(crate::SimClock::default()).unwrap();
        world.add(agents).unwrap();
        world.add(groups).unwrap();
        world.add(tax).unwrap();

        assert_eq!(deal(&mut world, &config, 42, 0, 0, true), 10);
        assert_eq!(deal(&mut world, &config, 42, 1, 0, false), 0);
        assert_eq!(world.get::<AgentTable>().cash, [start, 10]);
        assert_eq!(world.get::<GroupTable>().cash, [0]);
        assert_eq!(world.get::<IncomeTaxState>().merchant_start[1], 10);
        let [fee, grant] = world.journal.records() else {
            panic!("expected one fee and one support payment");
        };
        assert_eq!(
            (fee.payer, fee.payee, fee.amount, fee.kind),
            (
                Account::Merchant(0),
                Account::Group(0),
                10,
                TransferKind::Fee
            )
        );
        assert_eq!(
            (grant.payer, grant.payee, grant.amount, grant.kind),
            (
                Account::Group(0),
                Account::Merchant(1),
                10,
                TransferKind::Subsidy
            )
        );
    }
}
