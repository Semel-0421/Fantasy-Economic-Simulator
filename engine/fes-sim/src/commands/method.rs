//! The player gives a workshop another method (era change C1).
use super::facility::{coins_at, player_at};
use super::support::{fail, fail_code, site_check};
use crate::agents::eras::{EraCtx, MethodChange, NoChange};
use crate::agents::FacilityTable;
use crate::commands::{Command, CommandResult, RejectCode};
use crate::context::SimContext;

/// Changes the method of the player's workshop to that of the era `method`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeMethod {
    pub facility: i32,
    pub method: u8,
}

impl ChangeMethod {
    fn quote(&self, ctx: &SimContext) -> Result<MethodChange, NoChange> {
        MethodChange::quote(
            &ctx.world,
            &ctx.services,
            self.facility as usize,
            self.method,
        )
    }

    fn node(&self, ctx: &SimContext) -> i32 {
        ctx.world.get::<FacilityTable>().node[self.facility as usize]
    }
}

impl Command for ChangeMethod {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if let Some(e) = site_check(ctx, self.facility, false) {
            return fail(e);
        }
        match self.quote(ctx) {
            Err(why) => refuse(why),
            Ok(change) if coins_at(ctx, self.node(ctx)) < change.total() => {
                fail_code(RejectCode::NoFunds, &[], "Not enough cash.")
            }
            Ok(_) => CommandResult::Ok,
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let payer = player_at(ctx, self.node(ctx));
        let change = self.quote(ctx).expect("validated");
        change.carry_out(&mut EraCtx::of(ctx), payer);
    }
}

fn refuse(why: NoChange) -> CommandResult {
    match why {
        NoChange::Closed => fail("The facility is closed."),
        NoChange::SameMethod => fail("The facility works by this method."),
        NoChange::NotOpen(_) => fail("This method is not open here."),
        NoChange::Resting { .. } => fail("The facility changed its method too short a time ago."),
        NoChange::PlaceFull => fail("Enough facilities of the place changed their method this year."),
        NoChange::Busy => fail(
            "The facility closes, is seized, or must settle its bills, deliveries and storage fees first.",
        ),
        NoChange::NoMachines {
            good,
            units,
            missing,
        } => fail_code(
            RejectCode::NoStock,
            &[
                ("good", i64::from(good.0)),
                ("units", units),
                ("missing", missing),
            ],
            "The markets in reach do not hold enough machines.",
        ),
    }
}
