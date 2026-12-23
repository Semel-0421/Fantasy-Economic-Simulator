//! A facility that closes for good (DEC-051): its row stays at level 0 and what it held passes to
//! its owner.
use super::{FacilityTable, OWNER_NPC};
use crate::agents::cargo::warehouse_holder;
use crate::agents::income_tax::FacilityClosed;
use crate::agents::input_store::{consign_store, local_market};
use crate::agents::intermediation::tax_books::record_carrying_loss;
use crate::agents::intermediation::CarriageIntake;
use crate::agents::loans::find_npc_loan;
use crate::agents::production::bankruptcy::has_other_claims;
use crate::agents::production::upkeep::{pay_facility_holders, pay_owner};
use crate::agents::requests::settle::leave_board;
use crate::agents::share_capital::Desk;
use crate::agents::{CargoTable, ContractTable, IncomeTaxState, InputStore, RequestBoard};
use crate::economy::markets::lot_owner_currency;
use crate::economy::MarketStore;
use crate::seasons::crops::StandingCrops;
use crate::stats::inventory::owner_group;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use std::collections::BTreeMap;

/// Who owns a facility and what it leaves behind: its group, or the households of its node where
/// it has none.
pub(crate) fn heir_of(world: &WorldState, f: usize) -> Account {
    let facilities = world.get::<FacilityTable>();
    match facilities.group[f] {
        group if group >= 0 => Account::Group(group),
        _ => Account::Households(world.household_account_node(facilities.node[f])),
    }
}

/// Whether an NPC facility is free to close. It waits while anything is tied to its row: a loan,
/// a bill, an open contract, an unpaid claim, goods on the way, a claim on its warehouse or goods
/// of others in it. A market of its continent must take everything it stores, and its owner must
/// be paid in its currency and able to pay what it lacks.
pub(crate) fn can_close(world: &WorldState, nodes: &NodeTable, f: usize) -> bool {
    let facilities = world.get::<FacilityTable>();
    let (row, heir) = (Account::Facility(f as i32), heir_of(world, f));
    facilities.owner[f] == OWNER_NPC
        && facilities.warehouse_claim_until[f] < 0
        && find_npc_loan(world, f as i32).is_none()
        && !has_other_claims(world, f as i32)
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

fn has_open_contract(world: &WorldState, f: i32) -> bool {
    let table = world.get::<ContractTable>();
    let row = Account::Facility(f);
    let mut intakes = table.carriage_progress.iter();
    let mut cargo = world.get::<CargoTable>().basis_lots();
    table.intermediation.binds(row)
        || table.has_open_claim(row)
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
fn warehouse_goods(world: &WorldState, f: usize) -> BTreeMap<i32, i32> {
    let row = Account::Facility(f as i32);
    let mut goods = BTreeMap::new();
    for (holder, good, lot) in world.get::<CargoTable>().basis_lots() {
        let own = lot.title().is_none_or(|title| title == row);
        if holder == warehouse_holder(f as i32) && own && lot.units > 0 {
            *goods.entry(good).or_default() += lot.units;
        }
    }
    goods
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
/// on sale and all its goods pass to its owner; its crop is lost; its cash is shared by its
/// shareholders, and every share and short sale of it ends.
pub(crate) fn close_facility(desk: &mut Desk, f: usize) {
    let nodes = desk.r.nodes;
    debug_assert!(can_close(desk.world, nodes, f));
    let heir = heir_of(desk.world, f);
    leave_board(desk.world, desk.events, desk.turn, f);
    consign_store(desk.world, nodes, f, |_| true);
    consign_warehouse(desk.world, nodes, f);
    MarketStore::inherit_facility_title(desk.world, nodes, f as i32, heir);
    abandon_crop(desk.world, nodes, f);
    settle_cash(desk, f);
    desk.world.get_mut::<FacilityTable>().level[f] = 0;
    // The cash is paid out: nothing is left for the write-off to share.
    desk.write_off_facility(f, heir, (0, 0), heir);
    desk.events.publish(FacilityClosed {
        facility: f as i32,
        turn: desk.turn,
    });
}

/// A crop is no stock and cannot pass to the owner: it is written off at its cost, which the owner
/// deducts from company tax as for any lost lot.
fn abandon_crop(world: &mut WorldState, nodes: &NodeTable, f: usize) {
    let Some(crops) = world.try_get_mut::<StandingCrops>() else {
        return;
    };
    let lost = crops.abandon(f);
    let (node, owner) = (
        world.get::<FacilityTable>().node[f],
        Account::Facility(f as i32),
    );
    for (good, units, basis) in lost {
        let key = CarryingLossKey {
            group: owner_group(world, owner),
            node,
            good,
            owner,
            currency: nodes.continent[node as usize],
            cause: CarryingLossCause::AbandonedCrop,
        };
        record_carrying_loss(world, key, units, Some(basis));
    }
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
