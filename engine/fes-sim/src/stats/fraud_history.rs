use crate::{events::EventBus, WorldState};

/// A default or seizure immediately corrects retained public releases, including during an embargo.
pub(crate) fn force_discovery(world: &mut WorldState, events: &mut EventBus, group: i32) {
    let Ok(index) = usize::try_from(group) else {
        return;
    };
    if world.fraud.detect(index) {
        world
            .group_statements
            .reported
            .retain(|&(g, _, _), _| g != index);
        events.publish(crate::stats::fraud::FraudDetected {
            group,
            turn: world.get::<crate::SimClock>().turn,
        });
    }
}

#[cfg(test)]
mod tests {

    use crate::agents::intermediation::{arrears::record_job_debts, Debt, DebtKind};
    use crate::agents::{BondTable, GroupTable};
    use crate::stats::{
        fraud::{FraudDetected, FraudMethod},
        journal_tests::{fixture, seeded_fixture},
        Account,
    };
    use crate::world::NodeTable;
    use crate::{SimClock, Simulation};
    use std::sync::Arc;

    fn pending_order(mut sim: Simulation, enabled: bool) -> (Simulation, usize) {
        let ctx = sim.context_mut();
        let config = &mut Arc::make_mut(&mut ctx.services.database).config;
        config.statistics_fraud_enabled = enabled;
        config.statistics_audit_base_permille = 1000;
        let g = ctx.world.get_mut::<GroupTable>().add(0, 0, 0, 100, true) as usize;
        let debt = Debt {
            debtor: Account::Group(g as i32),
            creditor: Account::Households(0),
            currency: ctx.services.get::<NodeTable>().continent[0],
            kind: DebtKind::Claim,
            accrual_turn: 12,
            row: None,
            outstanding: 100,
        };
        record_job_debts(&mut ctx.world, vec![debt]);
        ctx.world.fraud.set(g, FraudMethod::InsuranceReserve, 30);
        (sim, g)
    }

    fn listed(sim: &mut Simulation, g: usize) {
        sim.context_mut().world.get_mut::<BondTable>().add(
            g as i32,
            crate::agents::credit_system::BOND_PLAYER_HOLDER,
            100,
        );
    }

    fn close(sim: &mut Simulation, turn: i32) {
        let ctx = sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = turn;
        crate::pipeline::finish_turn(ctx).unwrap();
    }

    #[test]
    fn fraud_close_respects_public_eligibility_and_disabled_switch() {
        for enabled in [true, false] {
            let (mut sim, g) = pending_order(fixture(), enabled);
            if !enabled {
                listed(&mut sim, g);
            }
            close(&mut sim, 12);
            assert!(sim.world().group_statements.reported.is_empty());
            assert_eq!(sim.world().fraud.rows[&g].reserve_gap, 0);
        }
    }

    #[test]
    fn fraud_preview_restores_the_public_filing_and_hidden_gap() {
        use crate::commands::{Command, CommandResult};
        use crate::SimContext;
        #[derive(Debug)]
        struct Discovery(i32);
        impl Command for Discovery {
            fn validate(&self, _: &SimContext) -> CommandResult {
                CommandResult::Ok
            }
            fn apply(&self, ctx: &mut SimContext) {
                super::force_discovery(&mut ctx.world, &mut ctx.events, self.0);
            }
        }
        let (mut sim, g) = pending_order(fixture(), true);
        listed(&mut sim, g);
        close(&mut sim, 12);
        let before = sim.save();
        sim.preview_queued(&Discovery(g as i32));
        assert_eq!(sim.save(), before);
        let ctx = sim.context_mut();
        let cash = ctx.world.get::<GroupTable>().cash[g];
        super::force_discovery(&mut ctx.world, &mut ctx.events, g as i32);
        super::force_discovery(&mut ctx.world, &mut ctx.events, g as i32);
        assert_eq!(ctx.events.pending_len(), 1);
        assert_eq!(ctx.world.get::<GroupTable>().cash[g], cash);
        assert!(ctx.world.group_statements.reported.is_empty());
    }

    #[test]
    fn fraud_public_filing_survives_reload_and_audit_corrects_during_embargo() {
        let (mut sim, g) = pending_order(seeded_fixture(), true);
        listed(&mut sim, g);
        close(&mut sim, 12);
        let history = &sim.world().group_statements;
        assert_eq!(
            history.latest(g, false, 15, 2).unwrap().balance.claims_due,
            100
        );
        assert_eq!(
            history
                .latest_public(g, false, 15, 2)
                .unwrap()
                .balance
                .claims_due,
            70
        );
        let before = sim.world().group_statements.clone();
        let saved = crate::stats::save_section(sim.world());
        let raw = fes_save::RawSection {
            key: saved.key,
            version: saved.version,
            bytes: saved.bytes.as_slice(),
        };
        let world = &mut sim.context_mut().world;
        world.group_statements = Default::default();
        world.fraud = Default::default();
        crate::stats::load_section(world, &raw).unwrap();
        assert_eq!(world.group_statements, before);
        assert_eq!(world.fraud.rows[&g].reserve_gap, 30);
        for turn in [25, 38, 51] {
            close(&mut sim, turn);
        }
        let ctx = sim.context();
        let history = &ctx.world.group_statements;
        assert_eq!(
            history.latest_public(g, false, 52, 2),
            history.latest(g, false, 52, 2)
        );
        assert_eq!(
            ctx.events
                .turn_log()
                .iter()
                .filter_map(|e| e.as_ref().as_any().downcast_ref::<FraudDetected>())
                .copied()
                .collect::<Vec<_>>(),
            vec![FraudDetected {
                group: g as i32,
                turn: 51
            }]
        );
        assert!(ctx.world.fraud.rows.is_empty());
        assert!(ctx.world.group_statements.reported.is_empty());
    }
}
