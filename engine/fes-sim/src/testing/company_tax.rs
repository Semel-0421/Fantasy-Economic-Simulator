//! Sellers under company tax, and what the books of a week show of their sales.
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::KIND_TRADING_COMPANY;
use crate::agents::intermediation::tax::{TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey};
use crate::agents::{AgentTable, ContractTable, FacilityTable, GroupTable};
use crate::context::SimContext;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
use fes_core::Fx;

/// A new company at `node` that pays company tax from this week on.
pub fn company(ctx: &mut SimContext, node: i32) -> i32 {
    let currency = node_currency(ctx.services.get::<NodeTable>(), node);
    let start_turn = ctx.turn();
    let groups = ctx.world.get_mut::<GroupTable>();
    let group = groups.add(KIND_TRADING_COMPANY, node, -1, 0, false);
    let key = TaxPeriodKey {
        taxpayer: Account::Group(group),
        start_turn,
    };
    let period = TaxJurisdictionPeriod {
        nation: 0,
        currency,
        rate_permille: 200,
        end_turn: None,
    };
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    assert!(ledger.open_period(key, period));
    group
}

/// Gives `seller`, a workshop or a merchant, to a `company` of its own.
pub fn put_under_company(ctx: &mut SimContext, seller: Account) {
    match seller {
        Account::Facility(row) => {
            let node = ctx.world.get::<FacilityTable>().node[row as usize];
            let group = company(ctx, node);
            let facilities = ctx.world.get_mut::<FacilityTable>();
            facilities.owner[row as usize] = OWNER_NPC;
            facilities.group[row as usize] = group;
        }
        Account::Merchant(row) => {
            let node = ctx.world.get::<AgentTable>().home[row as usize];
            let group = company(ctx, node);
            let agents = ctx.world.get_mut::<AgentTable>();
            agents.owner[row as usize] = OWNER_NPC;
            agents.group[row as usize] = group;
        }
        _ => panic!("no seller of a company: {seller:?}"),
    }
}

/// The goods revenue and the fees, in coins, that the books show for `seller` in `week`.
pub fn revenue_and_fees(world: &WorldState, seller: Account, week: i32) -> (i64, i64) {
    let entries = world.get::<ContractTable>().company_tax.accruals().iter();
    let own = entries.filter(|entry| (entry.actor, entry.week) == (seller, week));
    let of = |kind| {
        let entries = own.clone().filter(move |entry| entry.kind == kind);
        let raw: i128 = entries.map(|entry| entry.amount.raw()).sum();
        (raw / i128::from(Fx::ONE_RAW)) as i64
    };
    (of(TaxEntryKind::GoodsRevenue), of(TaxEntryKind::Fee))
}
