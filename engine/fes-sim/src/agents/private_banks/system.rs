//! The weekly step of the private banks.
use super::{fund, invest, postal, resolution, shares, term};
use crate::agents::bond_buyer::offer_fund_coins;
use crate::agents::credit::BondOffers;
use crate::agents::{bank_system, investing, share_capital};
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
        household_hoarding(&mut ctx.world, &db.config);
        term::step(ctx);
        postal::step(ctx);
        invest::step(ctx);
        fund::step(ctx);
        investing::step(ctx);
        shares::step(ctx);
        resolution::step(ctx);
        share_capital::step(ctx);
        let turn = ctx.turn();
        offer_fund_coins(ctx.services.get_mut::<BondOffers>(), &ctx.world, turn);
        Ok(())
    }
}
