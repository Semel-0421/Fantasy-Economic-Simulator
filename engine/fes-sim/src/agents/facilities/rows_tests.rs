//! Properties of the closed workshop list and the single traversal of its other owners.
use super::*;
use crate::seasons::crops::Closing;
use crate::stats::journal_tests::fixture;
use std::collections::BTreeSet;

#[test]
fn every_save_section_is_listed() {
    let sim = fixture();
    let (header, sections) = fes_save::read_save(&sim.save()).unwrap();
    assert_eq!(header.turn, sim.turn());
    let keys: BTreeSet<_> = sections
        .iter()
        .map(|s| s.key.as_str())
        .chain(["scenario.run"])
        .collect();
    let mut listed = BTreeSet::new();
    for entry in ROW_TABLES {
        assert!(listed.insert(entry.name), "{}", entry.name);
    }
    for &(name, ref why) in NOT_BY_ROW {
        assert!(listed.insert(name), "{name}");
        match why {
            NoRow::Reason(reason) => assert!(!reason.trim().is_empty(), "{name}"),
            NoRow::Fields(guard) => guard(sim.world()),
        }
    }
    assert_eq!(keys, listed);
}

fn retired(world: &mut WorldState) -> usize {
    let t = world.get_mut::<FacilityTable>();
    let f = t.push(NewFacility {
        node: t.node[0],
        def_index: t.def_index[0],
        owner: super::super::OWNER_NPC,
        mode: super::super::MODE_AUTOMATED,
        level: 0,
        efficiency: fes_core::Fx::ONE,
        cash: 0,
        method: t.method[0],
        method_turn: -1,
    });
    t.closed[f] = 0;
    f
}

#[test]
fn the_tables_are_asked_only_when_a_row_has_rested() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let w = &mut ctx.world;
    let turns = 2 * WEEKS_PER_YEAR;
    let f = retired(w);
    let calls = std::cell::Cell::new(0);
    let check = |w: &WorldState, t| choose_row(w, t, turns, |_| calls.set(calls.get() + 1));
    assert!(check(w, turns - 1).is_none());
    assert_eq!(calls.get(), 0);
    for _ in 1..50 {
        retired(w);
    }
    assert_eq!(check(w, turns), Some(f));
    assert_eq!(calls.get(), ROW_TABLES.len());
}

#[test]
fn a_reference_keeps_the_row() {
    use crate::agents::production::job::bill_holder_facility;
    let mut sim = fixture();
    let w = &mut sim.context_mut().world;
    let f = retired(w);
    let row = f as i32;
    let check = |w: &WorldState, expected, table| {
        assert_eq!(reusable_row(w, 104, 104), expected, "{table}")
    };
    check(w, Some(f), "free");
    macro_rules! guard {
        ($ty:ty, $field:ident, $entry:expr) => {{
            w.get_mut::<$ty>().$field.push($entry);
            check(w, None, stringify!($ty));
            w.get_mut::<$ty>().$field.pop();
            check(w, Some(f), stringify!($ty));
        }};
    }
    guard!(NpcLoanTable, borrower, row);
    guard!(AuctionTable, facility, row);
    guard!(BillTable, holder, bill_holder_facility(row));
    guard!(TermFunding, borrower, row);
    guard!(TermDeposits, holder, Account::Facility(row));
    guard!(MoneyOrders, from, Account::Facility(row));
    guard!(
        BillRoom,
        secured,
        crate::agents::credit::SecuredBill {
            id: 1,
            borrower: Account::Facility(row),
            lender: Account::Group(0),
            cell: 0,
            face: 1,
            advance: 1,
            balance: 1,
            due: 7,
            recourse: false,
            guarantor: -1,
            payable_at: -1
        }
    );
    let rights = w.get_mut::<MiningRights>();
    rights.facility.push(row);
    rights.expires_turn.push(1);
    check(w, None, "in use");
    *w.get_mut::<MiningRights>().expires_turn.last_mut().unwrap() = 0;
    check(w, Some(f), "free");
    w.get_mut::<StandingCrops>()
        .set_closing(f, Closing::WhenFree);
    check(w, None, "in use");
    w.get_mut::<StandingCrops>().set_closing(f, Closing::NotDue);
    check(w, Some(f), "free");
}

#[test]
fn a_reused_row_and_an_appended_row_have_the_same_records() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let w = &mut ctx.world;
    let f = retired(w);
    let t = w.get_mut::<FacilityTable>();
    t.due[f] = 1;
    t.method_turn[f] = 1;
    t.loss_years[f] = 3;
    t.repurposable[f] = 1;
    t.warehouse_claim_until[f] = 2;
    t.negative_cash_weeks[f] = 4;
    t.group[f] = 0;
    w.facility_basis.found(f, 0, 5000);
    let books = w.get_mut::<GuildBooks>();
    books.sales_year.resize(f + 1, 300);
    books.dues_year.resize(f + 1, 30);
    books.dues_to.resize(f + 1, 1);
    let tax = w.get_mut::<IncomeTaxState>();
    tax.facility_start.resize(f + 1, 100);
    tax.facility_dividends.resize(f + 1, 20);
    let t = w.get::<FacilityTable>();
    let (node, def_index, method) = (t.node[0], t.def_index[0], t.method[0]);
    let new = || NewFacility {
        node,
        def_index,
        owner: super::super::OWNER_NPC,
        mode: super::super::MODE_AUTOMATED,
        level: 1,
        efficiency: fes_core::Fx::ONE,
        cash: 0,
        method,
        method_turn: -1,
    };
    let g = t.group[0].max(1);
    open_at(w, &ctx.services, new(), g, Some(f));
    let added = open_at(w, &ctx.services, new(), g, None);
    for entry in ROW_TABLES {
        assert_eq!((entry.dump)(w, f), (entry.dump)(w, added), "{}", entry.name);
    }
}

#[test]
fn old_payments_stay_with_the_old_owner() {
    use crate::stats::{finish_turn, fold_quarter, transfer, TransferKind};
    use crate::world::NodeTable;

    let mut sim = fixture();
    let ctx = sim.context_mut();
    let t = ctx.world.get_mut::<FacilityTable>();
    let (node, def_index, method) = (t.node[0], t.def_index[0], t.method[0]);
    t.group[0] = 0;
    t.cash[0] = 30;
    let pay = |w: &mut WorldState, amount| {
        transfer(
            w,
            Account::Facility(0),
            Account::Households(node),
            amount,
            TransferKind::Wage,
        );
    };
    ctx.world.journal.clear();
    pay(&mut ctx.world, 3);
    for turn in [12, 25, 38, 51] {
        ctx.clock_mut().turn = turn;
        finish_turn(ctx);
    }
    let annual = ctx
        .world
        .group_statements
        .latest(0, true, 52, 0)
        .unwrap()
        .clone();
    assert_eq!(annual.income.cash_paid[&TransferKind::Wage], 3);

    ctx.clock_mut().turn = 155;
    let w = &mut ctx.world;
    w.journal.clear();
    pay(w, 5);
    let new = NewFacility {
        node,
        def_index,
        method,
        owner: super::super::OWNER_NPC,
        mode: super::super::MODE_AUTOMATED,
        level: 1,
        efficiency: fes_core::Fx::ONE,
        cash: 20,
        method_turn: -1,
    };
    open_at(w, &ctx.services, new, 1, Some(0));
    pay(w, 7);
    let stats = fold_quarter(w, ctx.services.get::<NodeTable>());
    let wages = |g: usize| stats.by_group[g].by_node[&node].cash_paid[&TransferKind::Wage];
    assert_eq!((wages(0), wages(1)), (5, 7));
    assert_eq!(w.group_statements.latest(0, true, 156, 0), Some(&annual));
}
