//! Asset sales at the weekly close of a founded company (NC11, NC31).
use super::{entry, CompanyState};
use crate::agents::bank_npc::pay_npc_loan;
use crate::agents::facilities::closing::has_open_contract;
use crate::agents::loans::find_npc_loan;
use crate::agents::private_banks::invest::{sell_bonds, Seller};
use crate::agents::production::bankruptcy::{has_open_commitments, seize_facility_in};
use crate::agents::production::upkeep::{pay_facility_holders, pay_owner};
use crate::agents::requests::settle::leave_board;
use crate::agents::share_capital::{with_desk, Desk};
use crate::agents::{ContractTable, FacilityTable, NpcLoanTable};
use crate::stats::bond_evidence::NpcRepaid;
use crate::stats::Account;
use crate::{SimContext, WorldState};

pub(super) fn step(ctx: &mut SimContext, group: i32, workshops: &[usize]) {
    let state = entry(&ctx.world, group)
        .expect("an entry of the book")
        .state;
    if state == CompanyState::Open {
        return;
    }
    with_desk(ctx, |desk| {
        if state == CompanyState::Bankrupt {
            for &f in workshops {
                seize(desk, group, f);
            }
        }
        // Goods stay on the shelf. Only the bonds need a sale here.
        let terms = (&desk.r.db.config, desk.turn);
        sell_bonds(
            desk.world,
            desk.offers,
            terms,
            Seller::group(group),
            i64::MAX,
        );
    });
}

fn seize(desk: &mut Desk<'_>, group: i32, f: usize) {
    let row = f as i32;
    let world = &mut *desk.world;
    if has_open_commitments(world, row) || has_open_contract(world, row) {
        return;
    }
    // Escrow belongs to the old workshop, so release it before counting the coins.
    leave_board(world, desk.events, desk.turn, f);
    if let Some(l) = find_npc_loan(world, row) {
        let mut repaid = NpcRepaid::default();
        let balance = world.get::<NpcLoanTable>().balance[l];
        pay_npc_loan(world, &desk.r.db.config, l, balance, &mut repaid);
        repaid.post(world);
        let loans = world.get_mut::<NpcLoanTable>();
        if loans.balance[l] == 0 {
            loans.remove_row_swap_back(l);
        }
    }
    let cash = world.get::<FacilityTable>().cash[f];
    if cash > 0 {
        let paid = pay_owner(world, f, cash);
        let tables = (desk.r.nodes, desk.r.banks, desk.r.db);
        pay_facility_holders(world, tables, (desk.offers, desk.turn), (f, paid));
    }
    pass_debts(world, row, group);
    seize_facility_in(world, desk.events, desk.r, desk.turn, f);
}

fn pass_debts(world: &mut WorldState, f: i32, group: i32) {
    let Some(table) = world.try_get_mut::<ContractTable>() else {
        return;
    };
    let tolls = table
        .carriage_progress
        .values_mut()
        .flat_map(|progress| &mut progress.toll_arrears)
        .map(|arrear| &mut arrear.debt);
    for debt in table.intermediation.debts.iter_mut().chain(tolls) {
        if debt.debtor == Account::Facility(f) {
            debt.debtor = Account::Group(group);
        }
    }
}
