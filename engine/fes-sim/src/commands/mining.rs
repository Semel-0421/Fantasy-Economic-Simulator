//! The player's mining rights (Plan 4m, spec G3).
use super::support::{fail, site_check};
use crate::commands::{Command, CommandResult};
use crate::context::SimContext;
use crate::economy::mining_rights::{grant, offer, RightRefused};

/// Buys a right for the player's solith or argen mine, or renews it in its last year.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyMiningRight {
    pub facility: i32,
}

impl Command for BuyMiningRight {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if let Some(e) = site_check(ctx, self.facility, false) {
            return fail(e);
        }
        match offer(&ctx.world, &ctx.services, self.facility as usize) {
            Ok(_) => CommandResult::Ok,
            Err(RightRefused::NotAMine) => {
                fail("Only a solith or argen mine needs a mining right.")
            }
            Err(RightRefused::NoNation) => fail("No nation grants mining rights here."),
            Err(RightRefused::TooEarly) => fail("The right has more than a year left."),
            Err(RightRefused::NoFunds) => fail("Not enough cash."),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let granted = grant(&mut ctx.world, &ctx.services, self.facility as usize);
        ctx.events.publish(granted.expect("validated"));
    }
}
