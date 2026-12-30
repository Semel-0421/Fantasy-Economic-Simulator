//! A facility that closes for good (DEC-051): its row stays at level 0 and what it held passes to
//! its owner.
use super::{FacilityTable, OWNER_NPC};
use crate::agents::cargo::warehouse_holder;
use crate::agents::companies::owner_is_bankrupt;
use crate::agents::groups::{GroupTable, KIND_CLOSED_COMPANY};
use crate::agents::income_tax::{close_annual_tax_window, FacilityClosed};
use crate::agents::input_store::{consign_store, local_market};
use crate::agents::intermediation::tax::quarterly_taxpayer;
use crate::agents::intermediation::CarriageIntake;
use crate::agents::investment::has_crop;
use crate::agents::loans::find_npc_loan;
use crate::agents::merchants::exits::estate::pass_estate_rights;
use crate::agents::production::bankruptcy::has_open_commitments;
use crate::agents::production::upkeep::{pay_facility_holders, pay_owner};
use crate::agents::requests::settle::leave_board;
use crate::agents::share_capital::{with_desk, Desk};
use crate::agents::{CargoTable, ContractTable, IncomeTaxState, InputStore, RequestBoard};
use crate::context::SimContext;
use crate::economy::markets::lot_owner_currency;
use crate::economy::MarketStore;
use crate::events::EventBus;
use crate::seasons::crops::{Closing, StandingCrops};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use std::collections::BTreeMap;

/// Who owns a facility and what it leaves behind: its group, or the households of its node where
/// it has none.
pub(crate) fn heir_of(world: &WorldState, f: usize) -> Account {
    let facilities = world.get::<FacilityTable>();
    match facilities.group[f] {
        group
            if group >= 0
                && world.get::<GroupTable>().kind[group as usize] != KIND_CLOSED_COMPANY =>
        {
            Account::Group(group)
        }
        _ => Account::Households(world.household_account_node(facilities.node[f])),
    }
}

/// Whether an NPC facility is free to close. It waits while anything is tied to its row: a crop, a
/// loan, a bill, an open contract, an unpaid claim, goods on the way, a claim on its warehouse or goods
/// of others in it. A market of its continent must take everything it stores, and its owner must
/// be paid in its currency and able to pay what it lacks. It does not wait for a merchant's estate,
/// which has no time limit: what that may still pay or return passes to the owner. The workshops of
/// a bankrupt company are auctioned.
pub(crate) fn can_close(world: &WorldState, nodes: &NodeTable, f: usize) -> bool {
    let facilities = world.get::<FacilityTable>();
    let (row, heir) = (Account::Facility(f as i32), heir_of(world, f));
    facilities.owner[f] == OWNER_NPC
        && !owner_is_bankrupt(world, f)
        && facilities.warehouse_claim_until[f] < 0
        && !has_crop(world, f)
        && find_npc_loan(world, f as i32).is_none()
        && !has_open_commitments(world, f as i32)
        && !has_open_contract(world, f as i32)
        && lot_owner_currency(world, nodes, heir) == lot_owner_currency(world, nodes, row)
        && shortfall(world, f) <= heir.spendable(world).unwrap_or(0).max(0)
        && world.get::<MarketStore>().has_free_lots(row)
        && stores_fit(world, nodes, f)
}

/// What a facility lacks once the board has paid its escrow back.
fn shortfall(world: &WorldState, f: usize) -> i64 {
    let escrow = world.get::<RequestBoard>().escrow_of(f as i32);
    (-(world.get::<FacilityTable>().cash[f] + escrow)).max(0)
}

/// A seizure can pass the workshop's own bills on to its company, but cannot
/// move an unfinished delivery, a receivable or another owner's goods.
pub(crate) fn has_open_contract(world: &WorldState, f: i32) -> bool {
    let Some(table) = world.try_get::<ContractTable>() else {
        return false;
    };
    let row = Account::Facility(f);
    let mut intakes = table.carriage_progress.iter();
    let mut cargo = world.get::<CargoTable>().basis_lots();
    let claim = if owner_is_bankrupt(world, f as usize) {
        table.has_retained_claim(row)
    } else {
        table.has_open_claim(row)
    };
    table.intermediation.binds(row)
        || claim
        || intakes.any(|(id, progress)| {
            [
                CarriageIntake::FacilityInput(f),
                CarriageIntake::FacilityWarehouse(f),
            ]
            .contains(&progress.intake)
                && table.intermediation.is_open_carriage(*id)
        })
        || cargo.any(|(holder, _, lot)| {
            let (stored, own) = (holder == warehouse_holder(f), lot.title() == Some(row));
            let guest = stored && lot.title().is_some_and(|title| title != row);
            guest || own && (!stored || lot.contract_id().is_some())
        })
}

fn stores_fit(world: &WorldState, nodes: &NodeTable, f: usize) -> bool {
    let node = world.get::<FacilityTable>().node[f];
    let markets = world.get::<MarketStore>();
    let mut held = BTreeMap::<i32, i64>::new();
    for slot in world.get::<InputStore>().slots(f) {
        *held.entry(slot.good).or_default() += slot.qty;
    }
    for (good, units) in warehouse_goods(world, f) {
        *held.entry(good).or_default() += i64::from(units);
    }
    held.into_iter().all(|(good, units)| {
        units == 0
            || local_market(nodes, markets, node, good)
                .is_some_and(|cell| units <= i64::from(markets.consign_room(cell)))
    })
}

/// The facility's own units in its warehouse, by good.
fn warehouse_goods(world: &WorldState, f: usize) -> Vec<(i32, i32)> {
    let cargo = world.get::<CargoTable>();
    cargo.collect_owned(warehouse_holder(f as i32))
}

fn consign_warehouse(world: &mut WorldState, nodes: &NodeTable, f: usize) {
    let (node, row) = (
        world.get::<FacilityTable>().node[f],
        Account::Facility(f as i32),
    );
    for (good, units) in warehouse_goods(world, f) {
        let cell = local_market(nodes, world.get::<MarketStore>(), node, good)
            .expect("a closing facility's goods have a market");
        let holder = warehouse_holder(f as i32);
        let lots = world
            .get_mut::<CargoTable>()
            .take_for_owner(holder, good, row, units);
        for lot in lots {
            assert!(world.get_mut::<MarketStore>().consign_cargo(cell, row, lot));
        }
    }
}

/// Permanent closing path of a facility that `can_close`: its requests are refunded, its stores go
/// on sale and all its goods pass to its owner; its cash is shared by its shareholders, and every
/// share and short sale of it ends.
pub(crate) fn close_facility(desk: &mut Desk, f: usize) {
    let nodes = desk.r.nodes;
    debug_assert!(can_close(desk.world, nodes, f));
    let heir = heir_of(desk.world, f);
    leave_board(desk.world, desk.events, desk.turn, f);
    consign_store(desk.world, nodes, f, |_| true);
    consign_warehouse(desk.world, nodes, f);
    MarketStore::inherit_facility_title(desk.world, nodes, f as i32, heir);
    pass_estate_rights(desk.world, Account::Facility(f as i32), heir);
    settle_cash(desk, f);
    let facilities = desk.world.get_mut::<FacilityTable>();
    facilities.level[f] = 0;
    facilities.closed[f] = desk.turn;
    if let Some(crops) = desk.world.try_get_mut::<StandingCrops>() {
        crops.set_closing(f, Closing::NotDue);
    }
    // The cash is paid out: nothing is left for the write-off to share.
    desk.write_off_facility(f, heir, (0, 0), heir);
    let node = desk.world.get::<FacilityTable>().node[f];
    crate::agents::plots::plot_closed(desk.world, node, heir, f as i32);
    desk.events.publish(FacilityClosed {
        facility: f as i32,
        turn: desk.turn,
    });
}

/// A facility whose closing is due while it has a crop: from now on it sows and orders nothing.
pub(crate) fn close_after_harvest(
    world: &mut WorldState,
    events: &mut EventBus,
    turn: i32,
    f: usize,
) {
    leave_board(world, events, turn, f);
    world
        .get_mut::<StandingCrops>()
        .set_closing(f, Closing::AfterHarvest);
}

/// A workshop waiting for its last commitment may produce but takes no new business.
pub(crate) fn is_leaving(world: &WorldState, f: usize) -> bool {
    world
        .try_get::<StandingCrops>()
        .is_some_and(|crops| crops.closing(f) != Closing::NotDue)
}

pub(crate) fn is_closing(world: &WorldState, f: usize) -> bool {
    world
        .try_get::<StandingCrops>()
        .is_some_and(|crops| crops.is_closing(f))
}

/// The crop is in, but the facility was not free to close.
pub(crate) fn wait_for_years_end(world: &mut WorldState, f: usize) {
    world
        .get_mut::<StandingCrops>()
        .set_closing(f, Closing::AtYearEnd);
}

/// Closes the facilities whose last crop came in this week; one not free to close waits for the
/// year's end as any other.
pub(crate) fn close_harvested(ctx: &mut SimContext) {
    let Some(crops) = ctx.world.try_get::<StandingCrops>() else {
        return;
    };
    for f in crops.harvested() {
        if !close_if_free(ctx, f) {
            wait_for_years_end(&mut ctx.world, f);
        }
    }
}

/// A closure between annual assessments settles its last window before distributing cash.
pub(crate) fn close_if_free(ctx: &mut SimContext, f: usize) -> bool {
    if !can_close(&ctx.world, ctx.services.get::<NodeTable>(), f) {
        return false;
    }
    let row = Account::Facility(f as i32);
    if quarterly_taxpayer(&ctx.world, row, ctx.turn()).is_none() {
        close_annual_tax_window(ctx, row);
    }
    with_desk(ctx, |desk| close_facility(desk, f));
    true
}

/// The cash goes out as a last dividend, split as every week's.
fn settle_cash(desk: &mut Desk, f: usize) {
    let world = &mut *desk.world;
    let cash = world.get::<FacilityTable>().cash[f];
    if cash < 0 {
        let (heir, row) = (heir_of(world, f), Account::Facility(f as i32));
        // The last payment for this row: the owner may spend all it has, with no start cash kept.
        let paid_in = transfer(world, heir, row, -cash, TransferKind::Transfer);
        world
            .get_mut::<IncomeTaxState>()
            .move_facility_capital(f, paid_in);
    } else if cash > 0 {
        let paid = pay_owner(world, f, cash);
        let tables = (desk.r.nodes, desk.r.banks, desk.r.db);
        pay_facility_holders(world, tables, (desk.offers, desk.turn), (f, paid));
    }
    assert_eq!(desk.world.get::<FacilityTable>().cash[f], 0);
}

#[cfg(test)]
#[path = "closing_tests.rs"]
mod tests;
