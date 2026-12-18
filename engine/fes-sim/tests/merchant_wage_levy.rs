//! Merchant surplus levy and V03 payroll are recorded as separate cash postings.
use crate::common;

use common::build_sample;
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use fes_sim::agents::merchants::capital_start;
use fes_sim::agents::{AgentTable, ContractTable, GroupTable};
use fes_sim::stats::{transfer, Account, TransferKind};

fn wages(lines: &[&str]) -> (i64, i64) {
    let mut sim = build_sample(lines);
    let ctx = sim.context_mut();
    let rows = ctx.world.get::<AgentTable>();
    let groups = ctx.world.get::<GroupTable>();
    let employment = &ctx.world.get::<ContractTable>().intermediation.employment;
    let row = (0..rows.count())
        .find(|&a| {
            rows.owner[a] == OWNER_NPC
                && !employment.contains_key(&(a as i32))
                && !matches!(
                    groups.kind.get(rows.group[a] as usize),
                    Some(&(KIND_CARRIER | KIND_TRADING_COMPANY))
                )
        })
        .expect("an independent NPC merchant subject to the levy");
    let config = &ctx.services.database.config;
    let buffer =
        config
            .labor_merchant_buffer
            .mul_int(capital_start(config, ctx.seed(), row as i32));
    // Independent rows in the opening fixture have no taxable surplus in these weeks.
    let funding = buffer + 1_000 - rows.cash[row];
    assert_eq!(
        transfer(
            &mut ctx.world,
            Account::Genesis,
            Account::Merchant(row as i32),
            funding,
            TransferKind::Seeding,
        ),
        funding
    );
    // All eight weeks are in the current quarter's journal.
    for _ in 0..8 {
        sim.step().expect("step");
    }
    let mut levy = 0;
    let mut payroll = 0;
    for record in sim.world().journal.records() {
        match record.kind {
            TransferKind::SurplusLevy => {
                assert!(matches!(record.payer, Account::Merchant(_)));
                assert!(matches!(record.payee, Account::Households(_)));
                levy += record.amount;
            }
            TransferKind::WeeklyWage if matches!(record.payee, Account::Households(_)) => {
                payroll += record.amount;
            }
            _ => {}
        }
    }
    (levy, payroll)
}

#[test]
fn the_sample_levies_merchants() {
    let (levy, _) = wages(&[]);
    assert!(levy > 0, "the sample config must levy merchant wages");
}

#[test]
fn zero_rate_levies_nothing() {
    let (levy, payroll) = wages(&["labor.merchant_wage_permille,0"]);
    assert_eq!(levy, 0);
    assert!(payroll > 0, "V03 payroll still pays households");
}
