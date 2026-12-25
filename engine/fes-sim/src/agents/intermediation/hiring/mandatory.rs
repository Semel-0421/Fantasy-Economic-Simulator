//! Stage 4a of the quarter opening: releases forced by dismissals, timed by step.
use super::{payroll_employer, release, succession, ExitAction};
use crate::agents::intermediation::custody;
use crate::agents::intermediation::relocation::{group_is_relocating, row_is_committed};
use crate::agents::{ContractTable, RequestBoard};
use crate::{SimContext, SimError};

pub(super) fn release_mandatory(
    ctx: &mut SimContext,
    forced: &[(i32, i32)],
    closing: &mut Vec<(i32, i32, ExitAction)>,
) -> Result<usize, SimError> {
    let mut total = 0;
    for &(employer, row) in forced {
        if payroll_employer(&ctx.world, row) != Some(employer) {
            ctx.world.get_mut::<ContractTable>().dismissals.remove(&row);
            continue;
        }
        if ctx.world.get::<RequestBoard>().lot_of(row).is_some() {
            crate::agents::requests::settle::end_lot_of_bankrupt(&mut ctx.world, row as usize);
        }
        let probe = ctx.world.probe();
        let final_row = probe.time("open_quarter/apply_exits/mandatory/last_row", || {
            succession::last_specialist_row(ctx, employer, row)
        });
        let moving = row_is_committed(&ctx.world, row)
            || final_row && group_is_relocating(&ctx.world, employer);
        let estate = |ctx: &mut SimContext| custody::prepare_company_estate(ctx, row);
        if final_row && !moving && ctx.timed("open_quarter/apply_exits/mandatory/estate", estate) {
            closing.push((
                employer,
                row,
                ExitAction::Release {
                    row,
                    receiver: None,
                    forced: true,
                    purchase: false,
                },
            ));
            continue;
        }
        let close = |ctx: &mut SimContext| custody::close(ctx, row);
        if !ctx.timed("open_quarter/apply_exits/mandatory/custody", close) || moving {
            let now = ctx.turn();
            let table = ctx.world.get_mut::<ContractTable>();
            table.dismissals.get_mut(&row).unwrap().pending = true;
            if moving {
                table.custody.pending_rows.entry(row).or_insert(now);
            }
            continue;
        }
        let released = ctx.timed("open_quarter/apply_exits/mandatory/release", |ctx| {
            release(ctx, row, employer, None, true, false)
        })?;
        total += usize::from(released);
    }
    Ok(total)
}
