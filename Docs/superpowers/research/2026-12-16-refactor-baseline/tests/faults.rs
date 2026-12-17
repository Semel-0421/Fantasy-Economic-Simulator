//! Fault injection: each invariant must catch a deliberately broken world. A world of the small
//! `free` dataset is built, checked clean, corrupted through the engine's public API and checked
//! again. Changing a world from outside needs `Simulation::context_mut`, which the engine has only
//! under its `testing` feature, so the tests need the harness feature `shadow`. Run in release
//! (the engine is slow unoptimised):
//! `cargo +1.99.1 test --release --no-default-features --features shadow --test faults`.
//!
//! Not reachable from outside the engine (see README.md): a market shelf whose lots do not add up
//! to its total, an input store whose lots do not add up to its slot, a malformed cash posting, a
//! lot with a reused sequence.
#![cfg(all(not(target_arch = "wasm32"), feature = "shadow"))]
use fes_data::FileDataSource;
use fes_refactor_baseline::Invariants;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::investment::FacilityFounded;
use fes_sim::agents::{
    AuctionTable, BankState, CargoTable, ContractTable, FacilityTable, GroupTable, NpcLoanTable,
};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{record_goods, Account, Accrual, GoodsRecord, TransferKind};
use fes_sim::{SimEventRecord, Simulation, SimulationBuilder, WorldState};
use std::path::Path;

/// A `free` world, seed 1, after its start-up and `weeks` play weeks.
fn world(weeks: i32) -> Simulation {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../data/free");
    let source = FileDataSource::new(root);
    let builder = SimulationBuilder::from_data(&source, 1).expect("definitions");
    let mut sim = builder.build().expect("start-up");
    for _ in 0..weeks {
        sim.step().expect("week");
    }
    sim
}

/// Checks a clean world, breaks it, and expects `check` among the checks that fail.
fn caught(check: &str, events: &[SimEventRecord], corrupt: impl FnOnce(&mut WorldState, i32)) {
    let mut sim = world(2);
    let mut invariants = Invariants::default();
    assert_eq!(invariants.check_all(&sim, &[]), [], "the clean world");
    let now = sim.turn();
    corrupt(&mut sim.context_mut().world, now);
    let failed = invariants.check_all(&sim, events);
    assert!(
        failed.iter().any(|(name, _)| *name == check),
        "{check} did not fire; fired: {failed:?}"
    );
}

#[test]
fn coins_catches_a_coin_from_nowhere() {
    caught("coins", &[], |world, _| {
        world.get_mut::<GroupTable>().cash[0] += 1
    });
}

#[test]
fn goods_catches_a_cargo_row_that_disagrees_with_its_lots() {
    caught("goods", &[], |world, _| {
        let cargo = world.get_mut::<CargoTable>();
        assert!(cargo.count() > 0, "the world has cargo");
        cargo.skew_quantity(0, 1);
    });
}

#[test]
fn journal_catches_an_accrual_between_one_account() {
    caught("journal", &[], |world, now| {
        world.journal.accrue(Accrual {
            week: now,
            payer: Account::Group(0),
            payee: Account::Group(0),
            amount: 1,
            kind: TransferKind::Transfer,
        });
    });
}

#[test]
fn journal_catches_a_future_accrual() {
    caught("journal", &[], |world, now| {
        world.journal.accrue(Accrual {
            week: now + 1,
            payer: Account::Group(0),
            payee: Account::Group(1),
            amount: 1,
            kind: TransferKind::Transfer,
        });
    });
}

#[test]
fn journal_catches_a_sale_to_oneself() {
    caught("journal", &[], |world, now| {
        let sale = GoodsRecord {
            seller: Account::Group(0),
            buyer: Account::Group(0),
            good: 0,
            qty: 1,
            value: 1,
            turn: now - 1,
        };
        record_goods(world, sale);
    });
}

#[test]
fn contracts_catches_a_negative_supply_quantity() {
    caught("contracts", &[], |world, now| {
        let table = world.get_mut::<ContractTable>();
        table.seller.push(0);
        table.buyer.push(1);
        table.from_cell.push(0);
        table.to_cell.push(0);
        table.from_node.push(0);
        table.to_node.push(0);
        table.quantity.push(-1);
        table.unit_price.push(1);
        table.end_turn.push(now + 1);
        table.prepaid.push(0);
        table.undelivered.push(0);
    });
}

#[test]
fn ownership_catches_an_unknown_owner() {
    caught("ownership", &[], |world, _| {
        world.get_mut::<FacilityTable>().owner[0] = 7
    });
}

#[test]
fn holders_catches_cargo_held_by_nobody() {
    caught("holders", &[], |world, _| {
        world.get_mut::<CargoTable>().change(i32::MAX, 0, 1)
    });
}

#[test]
fn bank_catches_a_negative_deposit() {
    caught("bank", &[], |world, _| {
        world.get_mut::<BankState>().player_deposit[0] = -1
    });
}

#[test]
fn loans_catches_a_loan_with_nothing_owed() {
    caught("loans", &[], |world, _| {
        world.get_mut::<NpcLoanTable>().add(0, 0, 0, 1)
    });
}

#[test]
fn loans_catches_a_second_loan_of_one_borrower() {
    caught("loans", &[], |world, _| {
        let loans = world.get_mut::<NpcLoanTable>();
        loans.add(0, 0, 10, 1);
        loans.add(0, 0, 10, 1);
    });
}

fn not_bank_owned(world: &WorldState) -> usize {
    let owner = &world.get::<FacilityTable>().owner;
    owner
        .iter()
        .position(|&o| o == OWNER_NPC)
        .expect("an NPC facility")
}

#[test]
fn auctions_catches_the_sale_of_a_facility_the_bank_does_not_own() {
    caught("auctions", &[], |world, now| {
        let f = not_bank_owned(world) as i32;
        let auctions = world.get_mut::<AuctionTable>();
        auctions.facility.push(f);
        auctions.nation.push(0);
        auctions.closes_turn.push(now + 1);
        auctions.reserve_price.push(1);
        auctions.player_bid.push(0);
        auctions.for_player_loan.push(0);
    });
}

#[test]
fn auctions_catches_a_bank_owned_facility_with_no_auction() {
    caught("auctions", &[], |world, _| {
        let f = not_bank_owned(world);
        world.get_mut::<FacilityTable>().owner[f] = OWNER_BANK;
    });
}

#[test]
fn cash_catches_a_negative_balance() {
    caught("cash", &[], |world, _| {
        world.get_mut::<GroupTable>().cash[0] = -1
    });
}

#[test]
fn markets_catches_a_cell_that_changed_its_good() {
    caught("markets", &[], |world, _| {
        world.get_mut::<MarketStore>().cell_good[0] += 1
    });
}

#[test]
fn rows_catches_a_group_that_changed_hands() {
    caught("rows", &[], |world, _| {
        world.get_mut::<GroupTable>().is_player[0] ^= 1
    });
}

#[test]
fn rows_catches_an_owner_change_with_no_event() {
    caught("rows", &[], |world, _| {
        let f = not_bank_owned(world);
        world.get_mut::<FacilityTable>().owner[f] = OWNER_PLAYER;
    });
}

#[test]
fn rows_catches_a_new_use_with_no_event() {
    caught("rows", &[], |world, _| {
        let defs = &mut world.get_mut::<FacilityTable>().def_index;
        defs[0] = if defs[0] == 0 { 1 } else { 0 };
    });
}

#[test]
fn rows_catches_a_founding_event_for_an_old_row() {
    let founded = FacilityFounded {
        facility: 0,
        group: 0,
    };
    caught(
        "rows",
        &[SimEventRecord::FacilityFounded(founded)],
        |_, _| {},
    );
}

/// The checker is shown a later world and then an earlier one, as a stale index would return:
/// lots that were sold are back.
#[test]
fn lots_catches_lots_that_come_back() {
    let (earlier, later) = (world(2), world(4));
    let mut invariants = Invariants::default();
    assert_eq!(invariants.check_all(&later, &[]), [], "the later world");
    let failed = invariants.check_all(&earlier, &[]);
    assert!(
        failed.iter().any(|(name, _)| *name == "lots"),
        "lots did not fire; fired: {failed:?}"
    );
}

/// Two saves of one world differ only in the section that was changed.
#[test]
fn section_comparison_names_the_changed_section() {
    use fes_refactor_baseline::section_digest::differing_sections;
    let mut sim = world(1);
    let before = sim.save();
    sim.context_mut().world.get_mut::<GroupTable>().cash[0] += 1;
    let after = sim.save();
    let differing = differing_sections(&before, &after).expect("sections");
    assert_eq!(differing.len(), 1, "{differing:?}");
    assert!(differing[0].starts_with("agents.groups "), "{differing:?}");
}
