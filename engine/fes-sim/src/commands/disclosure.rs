use super::{Command, CommandResult};
use crate::agents::GroupTable;
use crate::stats::fraud::FraudMethod;
use crate::SimContext;

#[derive(Clone, Debug)]
pub struct SetDisclosure {
    pub group: i32,
    pub method: FraudMethod,
    pub amount: i64,
}

impl Command for SetDisclosure {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if !ctx.services.database.config.statistics_fraud_enabled {
            return CommandResult::Error("Disclosure adjustments are disabled.".into());
        }
        let group = self.group as usize;
        if ctx
            .world
            .get::<GroupTable>()
            .is_player
            .get(group)
            .copied()
            .unwrap_or(0)
            == 0
        {
            return CommandResult::Error("The player must own the group.".into());
        }
        if !matches!(
            self.method,
            FraudMethod::FinancingAsOperating | FraudMethod::InsuranceReserve
        ) {
            return CommandResult::Error(
                "There is no independently valued basis for this adjustment.".into(),
            );
        }
        if self.amount == 0 {
            return CommandResult::Ok;
        }
        let period = crate::stats::aggregate::current_quarter(
            &ctx.world,
            ctx.services.get::<crate::world::NodeTable>(),
        );
        let prior = ctx
            .world
            .group_statements
            .latest(group, false, ctx.turn(), 0);
        let limit = crate::stats::disclosure::true_statement(ctx, group, &period, prior, None)
            .map_or(0, |s| ctx.world.fraud.available(group, &s, self.method));
        if self.amount < 0 || self.amount > limit {
            return CommandResult::Error(
                "Amount exceeds the supported disclosure adjustment.".into(),
            );
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        ctx.world
            .fraud
            .set(self.group as usize, self.method, self.amount);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::player_command::PlayerCommand;

    #[test]
    fn validation_requires_enabled_player_group_and_recorded_basis() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let wire = PlayerCommand::SetDisclosure {
            group: 0,
            method: FraudMethod::InsuranceReserve,
            amount: 1,
        };
        let command = wire.clone().into_command();
        assert_eq!(PlayerCommand::from_command(command.as_ref()), Some(wire));
        assert!(matches!(command.validate(ctx), CommandResult::Error(_)));
        std::sync::Arc::make_mut(&mut ctx.services.database)
            .config
            .statistics_fraud_enabled = true;
        ctx.world.get_mut::<GroupTable>().is_player[0] = 0;
        assert!(matches!(command.validate(ctx), CommandResult::Error(_)));
        ctx.world.get_mut::<GroupTable>().is_player[0] = 1;
        let unpaid = ctx
            .world
            .group_statements
            .latest(0, false, ctx.turn(), 0)
            .unwrap()
            .balance
            .claims_due;
        assert_eq!(unpaid, 0);
        assert!(matches!(command.validate(ctx), CommandResult::Error(_)));
        let node = ctx.world.get::<GroupTable>().node[0];
        let paid = crate::stats::transfer(
            &mut ctx.world,
            crate::stats::Account::Households(node),
            crate::stats::Account::Group(0),
            7,
            crate::stats::TransferKind::BondIssue,
        );
        assert_eq!(paid, 7);
        let financing = SetDisclosure {
            group: 0,
            method: FraudMethod::FinancingAsOperating,
            amount: paid,
        };
        let before = ctx.world.journal.records().to_vec();
        assert_eq!(financing.validate(ctx), CommandResult::Ok);
        financing.apply(ctx);
        assert_eq!(ctx.world.journal.records(), before);
        let clear = SetDisclosure {
            group: 0,
            method: FraudMethod::InsuranceReserve,
            amount: 0,
        };
        assert_eq!(clear.validate(ctx), CommandResult::Ok);
    }
}
