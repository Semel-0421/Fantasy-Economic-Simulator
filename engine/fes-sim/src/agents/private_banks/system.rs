//! The weekly step of the private banks.
use super::{fund, invest, postal, resolution, shares, term, types};
use crate::agents::{bank_system, investing, share_capital};
use crate::clock::WEEKS_PER_QUARTER;
use crate::context::SimContext;
use crate::economy::hoards::household_hoarding;
use crate::error::SimError;
use crate::pipeline::{SimPhase, System};
use std::sync::Arc;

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
        let db = Arc::clone(&ctx.services.database);
        if ctx.turn() % WEEKS_PER_QUARTER == 0 {
            types::set_type_policies(&mut ctx.world, &db.config);
        }
        household_hoarding(&mut ctx.world, &db.config);
        term::step(ctx);
        postal::step(ctx);
        invest::step(ctx);
        fund::step(ctx);
        investing::step(ctx);
        shares::step(ctx);
        resolution::step(ctx);
        share_capital::step(ctx);
        Ok(())
    }
}
