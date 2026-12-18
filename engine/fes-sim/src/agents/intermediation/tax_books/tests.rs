use super::*;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::tax::{
    TaxAccrual, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey, TaxVehicleBook,
};
use crate::agents::merchant_vehicles::{CART, PACK, WAGON};
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::clock::SimClock;
use crate::economy::currency::CurrencyState;
use crate::economy::markets::InventoryBasis;
use crate::stats::{Accrual, GoodsRecord, Record, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use fes_core::{testing::flat_free_data_dir, Fx, WorldLevel};
use fes_data::{FileDataSource, MapDef, SimulationConfig};

pub(super) const TRADER: i32 = 0;
pub(super) const CARRIER: i32 = 1;
pub(super) const OUTSIDER: i32 = 2;

/// Rows 0 and 1 belong to the trading company, row 2 to the carrier and row 3 to an
/// annual-tax group. Both companies are under company tax from turn 0.
pub(super) fn rig() -> (WorldState, NodeTable, i32) {
    let source = FileDataSource::new(flat_free_data_dir());
    let nodes = crate::world::build_nodes(
        &MapDef::load(&source).unwrap(),
        &SimulationConfig::defaults(),
    )
    .unwrap();
    let home = nodes.level_start(WorldLevel::City);
    let mut groups = GroupTable::default();
    groups.add(KIND_TRADING_COMPANY, home, -1, 0, false);
    groups.add(KIND_CARRIER, home, -1, 0, false);
    groups.add(crate::agents::groups::KIND_COMPANY, home, -1, 0, false);
    let agents = AgentTable {
        owner: vec![crate::agents::facilities::OWNER_NPC; 4],
        home: vec![home; 4],
        node: vec![home; 4],
        group: vec![TRADER, TRADER, CARRIER, OUTSIDER],
        cash: vec![0; 4],
        vehicle: vec![PACK; 4],
        ..Default::default()
    };
    let mut world = WorldState::new();
    world.add(SimClock::default()).unwrap();
    world.add(groups).unwrap();
    world.add(agents).unwrap();
    world.add(ContractTable::default()).unwrap();
    world
        .add(CurrencyState::new(
            nodes.continent.iter().copied().max().unwrap() as usize + 1,
        ))
        .unwrap();
    let currency = node_currency(&nodes, home);
    let ledger = &mut world.get_mut::<ContractTable>().company_tax;
    for group in [TRADER, CARRIER] {
        assert!(ledger.open_period(
            TaxPeriodKey {
                taxpayer: Account::Group(group),
                start_turn: 0,
            },
            TaxJurisdictionPeriod {
                nation: 0,
                currency,
                rate_permille: 200,
                end_turn: None,
            },
        ));
    }
    (world, nodes, currency)
}

pub(super) fn set_turn(world: &mut WorldState, turn: i32) {
    world.get_mut::<SimClock>().turn = turn;
}

pub(super) fn entries(world: &WorldState) -> Vec<TaxAccrual> {
    world.get::<ContractTable>().company_tax.accruals().to_vec()
}

/// (actor, kind, raw amount) of every booked entry.
pub(super) fn booked(world: &WorldState) -> Vec<(Account, TaxEntryKind, i128)> {
    entries(world)
        .iter()
        .map(|entry| (entry.actor, entry.kind, entry.amount.raw()))
        .collect()
}

pub(super) fn coins(coins: i64) -> i128 {
    TaxAmount::from_coins(coins).raw()
}

pub(super) fn post(
    world: &mut WorldState,
    payer: Account,
    payee: Account,
    amount: i64,
    kind: TransferKind,
) {
    let turn = world.get::<SimClock>().turn;
    let (mut from, mut to) = (amount, 0);
    let record = Record {
        payer,
        payee,
        amount,
        kind,
        turn,
    };
    assert_eq!(
        world.journal.transfer_buffered(record, &mut from, &mut to),
        amount
    );
}

fn wear(permille: i64) -> Fx {
    Fx::from_permille(permille)
}

fn book(world: &WorldState, row: i32) -> Option<TaxVehicleBook> {
    world
        .get::<ContractTable>()
        .company_tax
        .vehicle_books
        .get(&row)
        .copied()
}

// R7 vehicle books.

#[test]
fn vehicle_life_is_the_expected_weeks_to_pack_fixed_at_purchase() {
    assert_eq!(vehicle_life_weeks(CART, wear(100)), Some(520));
    assert_eq!(vehicle_life_weeks(WAGON, wear(100)), Some(1040));
    // 52 / 0.3 = 173.3 weeks rounds up.
    assert_eq!(vehicle_life_weeks(CART, wear(300)), Some(174));
    assert_eq!(vehicle_life_weeks(WAGON, wear(300)), Some(347));
    assert_eq!(vehicle_life_weeks(CART, wear(0)), None);
    assert_eq!(vehicle_life_weeks(PACK, wear(100)), None);
}

#[test]
fn fractional_depreciation_accumulates_exactly_and_reconciles_the_whole_basis() {
    let (mut world, nodes, currency) = rig();
    // Worked case line 453: 120 over a 156-week fixture life.
    world
        .get_mut::<ContractTable>()
        .company_tax
        .vehicle_books
        .insert(
            0,
            TaxVehicleBook {
                taxpayer: Account::Group(TRADER),
                currency,
                purchase_turn: 4,
                life_weeks: Some(156),
                basis: TaxAmount::from_coins(120),
                depreciated: TaxAmount::default(),
            },
        );
    for turn in 4..17 {
        set_turn(&mut world, turn);
        accrue_vehicle_depreciation(&mut world, &nodes);
        // A repeated weekly call books nothing more.
        accrue_vehicle_depreciation(&mut world, &nodes);
    }
    let deducted: i128 = entries(&world).iter().map(|entry| entry.amount.raw()).sum();
    assert_eq!(entries(&world).len(), 13);
    assert!(entries(&world).iter().all(
        |entry| entry.kind == TaxEntryKind::Depreciation && entry.actor == Account::Merchant(0)
    ));
    assert_eq!(deducted, coins(10));
    assert_eq!(
        book(&world, 0).unwrap().remaining_book_value().raw(),
        coins(110)
    );
    for turn in 17..200 {
        set_turn(&mut world, turn);
        accrue_vehicle_depreciation(&mut world, &nodes);
    }
    let book = book(&world, 0).unwrap();
    let deducted: i128 = entries(&world).iter().map(|entry| entry.amount.raw()).sum();
    assert_eq!(entries(&world).len(), 156);
    assert_eq!(deducted, coins(120));
    assert_eq!(
        book.depreciated.raw() + book.remaining_book_value().raw(),
        coins(120)
    );
    assert_eq!(book.remaining_book_value().raw(), 0);
}

#[test]
fn purchase_capitalizes_and_replacement_derecognizes_the_old_book_once() {
    let (mut world, nodes, currency) = rig();
    set_turn(&mut world, 10);
    buy_vehicle(&mut world, &nodes, 0, CART, 52, currency, wear(100));
    let cart = book(&world, 0).unwrap();
    assert_eq!(
        (cart.purchase_turn, cart.life_weeks, cart.basis.raw()),
        (10, Some(520), coins(52))
    );
    assert!(entries(&world).is_empty());
    for turn in 10..20 {
        set_turn(&mut world, turn);
        accrue_vehicle_depreciation(&mut world, &nodes);
    }
    // Ten weeks of 52/520 each.
    assert_eq!(book(&world, 0).unwrap().depreciated.raw(), coins(1));
    // Annual wear alone triggers nothing: the row still owns its book.
    world.get_mut::<AgentTable>().vehicle[0] = PACK;
    set_turn(&mut world, 20);
    buy_vehicle(&mut world, &nodes, 0, WAGON, 300, currency, wear(100));
    let disposals: Vec<_> = booked(&world)
        .into_iter()
        .filter(|(_, kind, _)| *kind == TaxEntryKind::Disposal)
        .collect();
    assert_eq!(
        disposals,
        [(Account::Merchant(0), TaxEntryKind::Disposal, coins(51))]
    );
    // Purchase price = depreciation deducted + disposal deduction + residual book value.
    assert_eq!(coins(1) + coins(51) + 0, cart.basis.raw());
    let wagon = book(&world, 0).unwrap();
    assert_eq!(
        (
            wagon.purchase_turn,
            wagon.life_weeks,
            wagon.basis.raw(),
            wagon.depreciated.raw()
        ),
        (20, Some(1040), coins(300), 0)
    );
}

#[test]
fn zero_wear_gives_no_periodic_deduction_and_a_full_derecognition() {
    let (mut world, nodes, currency) = rig();
    buy_vehicle(&mut world, &nodes, 1, CART, 40, currency, wear(0));
    for turn in 0..60 {
        set_turn(&mut world, turn);
        accrue_vehicle_depreciation(&mut world, &nodes);
    }
    assert!(entries(&world).is_empty());
    assert_eq!(book(&world, 1).unwrap().life_weeks, None);
    buy_vehicle(&mut world, &nodes, 1, WAGON, 90, currency, wear(0));
    assert_eq!(
        booked(&world),
        [(Account::Merchant(1), TaxEntryKind::Disposal, coins(40))]
    );
}

#[test]
fn vehicles_held_at_entry_start_at_zero_book_value() {
    let (mut world, nodes, currency) = rig();
    world.get_mut::<AgentTable>().vehicle[0] = WAGON;
    world
        .get_mut::<ContractTable>()
        .company_tax
        .vehicle_books
        .insert(
            0,
            TaxVehicleBook {
                taxpayer: Account::Group(TRADER),
                currency,
                purchase_turn: 0,
                life_weeks: Some(10),
                basis: TaxAmount::from_coins(70),
                depreciated: TaxAmount::default(),
            },
        );
    enter_company_tax(&mut world, TRADER);
    assert_eq!(book(&world, 0), None);
    for turn in 0..20 {
        set_turn(&mut world, turn);
        accrue_vehicle_depreciation(&mut world, &nodes);
    }
    // Replacing the inherited wagon deducts nothing: its book value is zero.
    buy_vehicle(&mut world, &nodes, 0, WAGON, 80, currency, wear(100));
    assert!(entries(&world).is_empty());
    assert_eq!(book(&world, 0).unwrap().basis.raw(), coins(80));
}

#[test]
fn bankrupt_listing_deducts_the_remaining_book_once_and_proceeds_are_fully_taxable() {
    let (mut world, nodes, currency) = rig();
    buy_vehicle(&mut world, &nodes, 0, CART, 26, currency, wear(100));
    for turn in 0..20 {
        set_turn(&mut world, turn);
        accrue_vehicle_depreciation(&mut world, &nodes);
    }
    let depreciation = book(&world, 0).unwrap().depreciated.raw();
    assert_eq!(depreciation, coins(1));
    dispose_vehicle(&mut world, &nodes, 0);
    dispose_vehicle(&mut world, &nodes, 0);
    assert_eq!(book(&world, 0), None);
    let disposal: i128 = booked(&world)
        .iter()
        .filter(|(_, kind, _)| *kind == TaxEntryKind::Disposal)
        .map(|(_, _, raw)| raw)
        .sum();
    assert_eq!(disposal, coins(25));
    assert_eq!(depreciation + disposal + 0, coins(26));
    // The listed vehicle has no lot cost, so its later sale is revenue with zero tax cost.
    set_turn(&mut world, 21);
    let count = entries(&world).len();
    let sale = GoodsRecord {
        seller: Account::Merchant(0),
        buyer: Account::Merchant(3),
        good: 0,
        qty: 1,
        value: 15,
        turn: 21,
    };
    world.journal.record_goods(sale);
    accrue_week(&mut world, &nodes);
    assert_eq!(
        booked(&world)[count..],
        [(Account::Merchant(0), TaxEntryKind::GoodsRevenue, coins(15))]
    );
}

// V48 lot tax cost.

#[test]
fn stock_held_at_entry_has_zero_tax_cost_and_its_sale_is_fully_taxable() {
    let (mut world, nodes, currency) = rig();
    let pre_entry = InventoryBasis {
        book: 60,
        group: None,
        tax: None,
    };
    let mut markets = crate::economy::MarketStore::new(1, 1, 1);
    assert!(markets.consign_owned_with_basis(0, Account::Merchant(0), 10, pre_entry));
    world.add(markets).unwrap();
    let mut cargo = crate::agents::CargoTable::default();
    let holder = crate::agents::cargo::merchant_holder(1);
    cargo.add_with_basis(holder, 0, 4, Some(pre_entry));
    world.add(cargo).unwrap();
    enter_company_tax(&mut world, TRADER);
    let shelf = world
        .get::<crate::economy::MarketStore>()
        .quote_owned(0, Account::Merchant(3), 10);
    assert_eq!(shelf[0].basis.unwrap().tax_cost_raw(TRADER), 0);
    let carried = world
        .get::<crate::agents::CargoTable>()
        .first_lot(holder, 0)
        .unwrap();
    assert_eq!(carried.basis.unwrap().tax_cost_raw(TRADER), 0);
    // Entry changes only the tax cost, never the book cost.
    assert_eq!(shelf[0].basis.unwrap().book, 60);
    // Worked case line 416: a sale for 80 is taxable profit 80.
    sell(
        &mut world,
        Account::Merchant(0),
        shelf[0].basis,
        80,
        currency,
    );
    accrue_week(&mut world, &nodes);
    assert_eq!(
        booked(&world),
        [(Account::Merchant(0), TaxEntryKind::GoodsRevenue, coins(80)),]
    );
}

/// A noted external sale, as the existing sale sites record it.
pub(super) fn sell(
    world: &mut WorldState,
    seller: Account,
    basis: Option<InventoryBasis>,
    value: i64,
    currency: i32,
) {
    let turn = world.get::<SimClock>().turn;
    if let Some(group) = super::taxpayer_group(world, seller) {
        world
            .journal
            .note_external_inventory(group, currency, basis);
    }
    world.journal.record_goods(GoodsRecord {
        seller,
        buyer: Account::Merchant(3),
        good: 0,
        qty: 1,
        value,
        turn,
    });
}

#[test]
fn post_entry_purchases_keep_cost_until_sale_and_exit_deducts_unsold_cost_once() {
    let (mut world, nodes, currency) = rig();
    let bought = InventoryBasis {
        book: 50,
        group: None,
        tax: None,
    };
    let mut markets = crate::economy::MarketStore::new(1, 1, 1);
    assert!(markets.consign_owned_with_basis(0, Account::Group(TRADER), 5, bought));
    world.add(markets).unwrap();
    world.add(crate::agents::CargoTable::default()).unwrap();
    enter_company_tax(&mut world, OUTSIDER);
    let exit = exit_inventory(&mut world, &nodes, TRADER);
    assert_eq!(exit, [(currency, TaxAmount::from_coins(50))]);
    assert_eq!(
        booked(&world),
        [(
            Account::Group(TRADER),
            TaxEntryKind::InventoryExit,
            coins(50)
        )]
    );
    // A second exit finds no remaining post-entry cost.
    assert!(exit_inventory(&mut world, &nodes, TRADER).is_empty());
    assert_eq!(entries(&world).len(), 1);
}

#[test]
fn sale_releases_the_sold_units_share_of_tax_cost() {
    let (mut world, nodes, currency) = rig();
    let lot = InventoryBasis {
        book: 70,
        group: Some((TRADER, 56)),
        tax: None,
    };
    // The group's carried cost is the tax cost; three of ten units are sold.
    let sold = lot.allocate(3, 10);
    sell(&mut world, Account::Merchant(1), Some(sold), 30, currency);
    accrue_week(&mut world, &nodes);
    assert_eq!(
        booked(&world),
        [
            (Account::Merchant(1), TaxEntryKind::GoodsRevenue, coins(30)),
            (
                Account::Merchant(1),
                TaxEntryKind::CostOfGoodsSold,
                coins(16)
            ),
        ]
    );
}

#[test]
fn foreign_household_sale_books_revenue_and_withheld_commission_in_market_currency() {
    let (mut world, nodes, home) = rig();
    let foreign = 1 - home;
    world.get_mut::<CurrencyState>().exchange_rate[foreign as usize] = Fx::from_int(2);
    let buyer = Account::Households(0);
    let seller = Account::Merchant(0);
    let operator = Account::Group(OUTSIDER);
    post(
        &mut world,
        buyer,
        operator,
        2,
        TransferKind::MarketCommission,
    );
    let principal = world.journal.records().len();
    post(
        &mut world,
        buyer,
        Account::InternationalReserve(foreign),
        10,
        TransferKind::Purchase,
    );
    post(
        &mut world,
        Account::InternationalReserve(home),
        seller,
        20,
        TransferKind::Purchase,
    );
    world.journal.link_foreign(foreign, home, principal);
    world.journal.record_foreign_household_sale(
        GoodsRecord {
            seller,
            buyer,
            good: 0,
            qty: 1,
            value: 12,
            turn: 0,
        },
        foreign,
        0,
        0,
    );
    accrue_week(&mut world, &nodes);
    let entries = entries(&world);
    let [sale, fee] = entries.as_slice() else {
        panic!("one revenue posting and one commission deduction")
    };
    assert_eq!(sale.kind, TaxEntryKind::GoodsRevenue);
    assert_eq!(sale.amount, TaxAmount::from_coins(12));
    assert_eq!(fee.kind, TaxEntryKind::Fee);
    assert_eq!(fee.amount, TaxAmount::from_coins(2));
    assert!(entries.iter().all(|entry| entry.actor == seller
        && entry.currency == foreign
        && entry.to_jurisdiction_raw == Fx::from_int(2).raw()));
}

#[test]
fn explicit_tax_cost_splits_by_units_and_survives_reload() {
    let basis = InventoryBasis {
        book: 9,
        group: Some((2, 7)),
        tax: None,
    }
    .with_tax(2, 101);
    let part = basis.allocate(1, 3);
    assert_eq!(part.tax_cost_raw(2), 33);
    let mut rest = basis;
    rest.subtract(part);
    assert_eq!(rest.tax_cost_raw(2), 68);
    // Another taxpayer sees the book cost.
    assert_eq!(basis.tax_cost_raw(5), coins(9));
    let mut writer = fes_core::io::DotNetWriter::new(Vec::new());
    for basis in [
        Some(basis),
        Some(InventoryBasis {
            group: None,
            ..basis
        }),
        None,
    ] {
        InventoryBasis::write(basis, &mut writer);
    }
    let bytes = writer.into_inner();
    let mut reader = fes_core::io::DotNetReader::new(&bytes);
    assert_eq!(InventoryBasis::read(&mut reader).unwrap(), Some(basis));
    assert_eq!(
        InventoryBasis::read(&mut reader).unwrap(),
        Some(InventoryBasis {
            group: None,
            ..basis
        })
    );
    assert_eq!(InventoryBasis::read(&mut reader).unwrap(), None);
    assert_eq!(reader.remaining(), 0);
}

#[test]
fn lost_units_release_their_tax_cost_in_the_week_of_loss() {
    let (mut world, _nodes, currency) = rig();
    // Mode 2 worked path: freight, FX fee and toll were capitalized into the import lot.
    let import = InventoryBasis {
        book: 100 + 10 + 2 + 8,
        group: None,
        tax: None,
    };
    let lost = import.allocate(2, 10);
    record_lost_lot(&mut world, Account::Merchant(0), currency, Some(lost));
    record_lost_lot(&mut world, Account::Merchant(3), currency, Some(lost));
    assert_eq!(
        booked(&world),
        [(Account::Merchant(0), TaxEntryKind::CargoLoss, coins(24))]
    );
}

// V49 carrier fault.

#[test]
fn goods_received_in_replacement_carry_the_lost_cost_without_a_loss_deduction() {
    let (mut world, _nodes, _currency) = rig();
    let lost = InventoryBasis {
        book: 56,
        group: None,
        tax: None,
    };
    // The carrier bought the replacement for 80; the owner carries its own cost 56.
    let replacement = InventoryBasis {
        book: 80,
        group: None,
        tax: None,
    };
    let received = carry_replacement_cost(
        &world,
        Account::Group(TRADER),
        Some(lost),
        Some(replacement),
    );
    assert_eq!(received.unwrap().tax_cost_raw(TRADER), coins(56));
    assert_eq!(received.unwrap().book, 80);
    assert!(entries(&world).is_empty());
    // Outside company tax the received goods keep their ordinary cost.
    let outside =
        carry_replacement_cost(&world, Account::Merchant(3), Some(lost), Some(replacement));
    assert_eq!(outside, Some(replacement));
    world.journal.clear();
}

#[test]
fn cash_damages_deduct_the_lost_tax_cost_once_and_book_compensation_income() {
    let (mut world, nodes, currency) = rig();
    let shipper = Account::Group(TRADER);
    let carrier = Account::Group(CARRIER);
    // Worked case lines 388-392: 8 units at unit tax cost 7 are compensated with 96 and a
    // 10 delay penalty; earned freight is 50.
    post(
        &mut world,
        carrier,
        shipper,
        96,
        TransferKind::CarriageDamages,
    );
    post(&mut world, carrier, shipper, 10, TransferKind::DelayPenalty);
    post(
        &mut world,
        Account::ContractEscrow(4),
        carrier,
        50,
        TransferKind::CarriageFreight,
    );
    world.journal.accrue_freight(
        Accrual {
            week: 0,
            payer: shipper,
            payee: carrier,
            amount: 50,
            kind: TransferKind::CarriageFreight,
        },
        crate::stats::freight::FreightDelivery {
            contract: 4,
            dispatch: 0,
            destination: 0,
            currency,
            unallocated_fee: 0,
        },
    );
    let lost = InventoryBasis {
        book: 70,
        group: None,
        tax: None,
    }
    .allocate(8, 10);
    settle_carrier_fault_damages(&mut world, shipper, currency, Some(lost));
    accrue_week(&mut world, &nodes);
    let mut books = booked(&world);
    books.sort_by_key(|entry| format!("{entry:?}"));
    let mut expected = vec![
        (shipper, TaxEntryKind::CargoLoss, coins(56)),
        (shipper, TaxEntryKind::CompensationIncome, coins(96)),
        (shipper, TaxEntryKind::PenaltyIncome, coins(10)),
        (carrier, TaxEntryKind::FreightRevenue, coins(50)),
        (carrier, TaxEntryKind::Compensation, coins(96)),
        (carrier, TaxEntryKind::Penalty, coins(10)),
    ];
    expected.sort_by_key(|entry| format!("{entry:?}"));
    assert_eq!(books, expected);
}

// V37 operating costs and income.

#[test]
fn operating_costs_are_deducted_once_and_the_lobby_fee_is_not() {
    let (mut world, nodes, home_currency) = rig();
    set_turn(&mut world, 3);
    let (row, group, carrier_row) = (
        Account::Merchant(0),
        Account::Group(TRADER),
        Account::Merchant(2),
    );
    let households = Account::Households(0);
    let state = Account::BankReserve(0);
    for (payer, payee, amount, kind) in [
        (row, households, 5, TransferKind::RouteFee),
        (row, households, 3, TransferKind::EscortFee),
        (carrier_row, households, 2, TransferKind::Upkeep),
        (group, households, 10, TransferKind::WeeklyWage),
        (row, Account::Facility(9), 18, TransferKind::Premium),
        (group, state, 4, TransferKind::Interest),
        (row, Account::Group(OUTSIDER), 6, TransferKind::StorageFee),
        (
            row,
            Account::Group(OUTSIDER),
            4,
            TransferKind::MarketCommission,
        ),
        (
            group,
            Account::InternationalReserve(1),
            8,
            TransferKind::FxFee,
        ),
        (row, state, 7, TransferKind::ShipperToll),
        (row, households, 9, TransferKind::StolenCash),
        (group, state, 50, TransferKind::LobbyFee),
        (row, group, 30, TransferKind::InternalFunding),
        (row, state, 40, TransferKind::Tax),
        (row, Account::Merchant(3), 11, TransferKind::Purchase),
        (Account::Facility(9), group, 144, TransferKind::Claim),
        // Postings outside company tax are not booked.
        (Account::Merchant(3), households, 5, TransferKind::RouteFee),
    ] {
        post(&mut world, payer, payee, amount, kind);
    }
    // An unpaid toll is deducted when it accrues; a wage shortfall when it is paid.
    world.journal.accrue(Accrual {
        week: 3,
        payer: row,
        payee: state,
        amount: 2,
        kind: TransferKind::ShipperToll,
    });
    world.journal.accrue(Accrual {
        week: 3,
        payer: group,
        payee: households,
        amount: 6,
        kind: TransferKind::WeeklyWage,
    });
    world.journal.accrue(Accrual {
        week: 3,
        payer: row,
        payee: Account::Group(OUTSIDER),
        amount: 7,
        kind: TransferKind::StorageFee,
    });
    // Earlier weeks' postings were booked in their own week.
    set_turn(&mut world, 2);
    post(&mut world, row, households, 1, TransferKind::RouteFee);
    set_turn(&mut world, 3);
    accrue_week(&mut world, &nodes);
    let mut books = booked(&world);
    books.sort_by_key(|entry| format!("{entry:?}"));
    let mut expected = vec![
        (row, TaxEntryKind::Fee, coins(5)),
        (row, TaxEntryKind::Fee, coins(4)),
        (row, TaxEntryKind::Escort, coins(3)),
        (carrier_row, TaxEntryKind::Upkeep, coins(2)),
        (group, TaxEntryKind::Wage, coins(10)),
        (row, TaxEntryKind::InsurancePremium, coins(18)),
        (group, TaxEntryKind::Interest, coins(4)),
        (row, TaxEntryKind::Storage, coins(7)),
        (group, TaxEntryKind::ExchangeFee, coins(8)),
        (row, TaxEntryKind::Toll, coins(7)),
        (row, TaxEntryKind::Toll, coins(2)),
        (row, TaxEntryKind::CashLoss, coins(9)),
        (group, TaxEntryKind::InsuranceIncome, coins(144)),
    ];
    expected.sort_by_key(|entry| format!("{entry:?}"));
    assert_eq!(books, expected);
    assert!(entries(&world).iter().all(|entry| entry.week == 3
        && entry.currency == home_currency
        && entry.to_jurisdiction_raw == Fx::ONE_RAW));
}

#[test]
fn a_shared_carriage_cost_is_one_entry_with_every_link() {
    let (mut world, nodes, _) = rig();
    let first = world.journal.records().len();
    post(
        &mut world,
        Account::Merchant(2),
        Account::Households(0),
        12,
        TransferKind::RouteFee,
    );
    world
        .journal
        .link_carriage(first..first + 1, &[(5, 1), (3, 0)]);
    accrue_week(&mut world, &nodes);
    let books = entries(&world);
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].amount.raw(), coins(12));
    assert_eq!(books[0].links, [(3, 0), (5, 1)]);
}

#[test]
fn capitalized_postings_follow_the_lot_instead_of_being_deducted() {
    let (mut world, nodes, _) = rig();
    let first = world.journal.records().len();
    post(
        &mut world,
        Account::Merchant(0),
        Account::BankReserve(0),
        8,
        TransferKind::ShipperToll,
    );
    post(
        &mut world,
        Account::Merchant(0),
        Account::InternationalReserve(1),
        2,
        TransferKind::FxFee,
    );
    post(
        &mut world,
        Account::Merchant(0),
        Account::BankReserve(0),
        3,
        TransferKind::ShipperToll,
    );
    mark_capitalized(&mut world, first..first + 2);
    accrue_week(&mut world, &nodes);
    assert_eq!(
        booked(&world),
        [(Account::Merchant(0), TaxEntryKind::Toll, coins(3))]
    );
}

#[test]
fn carrier_funded_replacement_is_the_carriers_expense() {
    let (mut world, nodes, currency) = rig();
    let terms = crate::agents::intermediation::Escrow {
        principal: Account::Group(TRADER),
        currency,
        node: 0,
        balance: 0,
    };
    let state = &mut world.get_mut::<ContractTable>().intermediation;
    state.escrows.insert(4, terms);
    let first = world.journal.records().len();
    post(
        &mut world,
        Account::Group(CARRIER),
        Account::Merchant(3),
        72,
        TransferKind::Purchase,
    );
    post(
        &mut world,
        Account::Group(TRADER),
        Account::Merchant(3),
        60,
        TransferKind::Purchase,
    );
    world.journal.link_carriage(first..first + 2, &[(4, 1)]);
    accrue_week(&mut world, &nodes);
    assert_eq!(
        booked(&world),
        [(
            Account::Group(CARRIER),
            TaxEntryKind::Replacement,
            coins(72)
        )]
    );
}

#[test]
fn a_carrying_loss_records_evidence_and_releases_its_cost_once() {
    use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
    let (mut world, _nodes, currency) = rig();
    let key = |owner| CarryingLossKey {
        group: None,
        node: 0,
        good: 0,
        owner,
        currency,
        cause: CarryingLossCause::RoadTheft,
    };
    let lot = InventoryBasis {
        book: 30,
        group: None,
        tax: None,
    };
    record_carrying_loss(&mut world, key(Account::Merchant(1)), 3, Some(lot));
    record_carrying_loss(&mut world, key(Account::Player(0)), 3, Some(lot));
    record_carrying_loss(&mut world, key(Account::Merchant(0)), 0, Some(lot));
    assert_eq!(
        booked(&world),
        [(Account::Merchant(1), TaxEntryKind::CargoLoss, coins(30))]
    );
    assert!(!world.loss_evidence.carrying.current.is_empty());
}

#[test]
fn an_appended_flow_journal_is_capitalized_as_a_whole() {
    let (mut world, nodes, _) = rig();
    post(
        &mut world,
        Account::Merchant(0),
        Account::BankReserve(0),
        4,
        TransferKind::ShipperToll,
    );
    let mut flow = crate::stats::Journal::default();
    let (mut cash, mut reserve) = (20, 0);
    for (amount, kind) in [(8, TransferKind::ShipperToll), (5, TransferKind::Wage)] {
        let record = crate::stats::Record {
            payer: Account::Merchant(1),
            payee: Account::BankReserve(0),
            amount,
            kind,
            turn: 0,
        };
        flow.transfer_buffered(record, &mut cash, &mut reserve);
    }
    append_capitalized(&mut world, flow);
    assert_eq!(world.journal.records().len(), 3);
    accrue_week(&mut world, &nodes);
    assert_eq!(
        booked(&world),
        [(Account::Merchant(0), TaxEntryKind::Toll, coins(4))]
    );
}

#[test]
fn an_internal_transfer_keeps_the_entry_tax_cost() {
    let (world, _nodes, _) = rig();
    let entered = InventoryBasis {
        book: 40,
        group: Some((TRADER, 30)),
        tax: None,
    }
    .with_tax(TRADER, 0);
    let sale = GoodsRecord {
        seller: Account::Merchant(0),
        buyer: Account::Merchant(1),
        good: 0,
        qty: 4,
        value: 50,
        turn: 0,
    };
    let moved = crate::economy::settlement::acquisition_basis(&world, sale, Some(entered)).unwrap();
    assert_eq!(moved.tax_cost_raw(TRADER), 0);
    // Converted and capitalized costs follow the group cost: 30 old coins are 60 new ones.
    let carried = InventoryBasis {
        book: 40,
        group: Some((TRADER, 30)),
        tax: None,
    }
    .with_tax(TRADER, coins(15));
    assert_eq!(
        carried.carried_tax(TRADER, 30, 60, 5).unwrap().raw,
        coins(35)
    );
    assert_eq!(carried.carried_tax(CARRIER, 30, 60, 5), None);
    // To an outside buyer the explicit record does not travel.
    let outside = GoodsRecord {
        buyer: Account::Merchant(3),
        ..sale
    };
    let sold =
        crate::economy::settlement::acquisition_basis(&world, outside, Some(entered)).unwrap();
    assert_eq!(sold.tax, None);
}
