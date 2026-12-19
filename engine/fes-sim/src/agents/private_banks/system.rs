//! The weekly step of the private banks.
use super::{fund, guarantee, invest, postal, resolution, shares, term};
use crate::agents::{bank_system, share_capital};
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{SimPhase, System};

/// `agents.private_banks`, right after the national banks have collected the week's instalments.
pub struct PrivateBankSystem;

impl System for PrivateBankSystem {
    fn id(&self) -> &'static str {
        "agents.private_banks"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        bank_system::ORDER + 1
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        term::step(ctx);
        postal::step(ctx);
        guarantee::step(ctx);
        invest::step(ctx);
        fund::step(ctx);
        shares::step(ctx);
        resolution::step(ctx);
        share_capital::step(ctx);
        Ok(())
    }
}
