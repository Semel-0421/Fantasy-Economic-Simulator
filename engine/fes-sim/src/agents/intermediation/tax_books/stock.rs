//! V48 and V49: the company-tax cost of stock, at entry, loss, replacement and exit.
use super::{account_currency, book, company_period, taxpayer_group};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::intermediation::hiring::payroll_rows;
use crate::agents::intermediation::tax::{quarterly_taxpayer, TaxAmount, TaxEntryKind};
use crate::agents::{CargoTable, ContractTable, FacilityTable, InputStore, RequestBoard};
use crate::clock::SimClock;
use crate::context::Services;
use crate::economy::markets::InventoryBasis;
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::stats::losses::CarryingLossKey;
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use fes_core::Fx;
use std::collections::{BTreeMap, BTreeSet};

/// The group's own stock and vehicles enter company tax at zero tax cost (V48, R7). Book
/// costs are unchanged and annual tax is not reopened. Call when the group's first company-tax
/// period opens, before any activity of that turn.
pub fn enter_company_tax(world: &mut WorldState, group: i32) {
    let owned = Ownership::of(world, group);
    zero_entry_books(world, &owned, group);
}

/// A formerly annual row enters a continuing taxpayer without inherited deductions.
pub(crate) fn enter_merchant_tax(world: &mut WorldState, row: i32, group: i32) {
    let owned = Ownership {
        group: None,
        rows: BTreeSet::from([row]),
        facilities: BTreeSet::new(),
    };
    zero_entry_books(world, &owned, group);
}

fn zero_entry_books(world: &mut WorldState, owned: &Ownership, group: i32) {
    world
        .get_mut::<ContractTable>()
        .company_tax
        .vehicle_books
        .retain(|row, _| !owned.rows.contains(row));
    visit_stock(
        world,
        owned,
        (Some(InventoryBasis::tax_only(group, 0)), None),
        |_, basis| {
            *basis = basis.with_tax(group, 0);
        },
    );
}

/// V07 cost in the lot's basis currency. Annual windows use acquisition cost and
/// quarterly taxpayers use the stock's company-tax basis.
pub(crate) fn lot_basis(basis: Option<InventoryBasis>, quarterly: bool, group: i32) -> i128 {
    basis.map_or(0, |basis| {
        if quarterly {
            basis.tax_cost_raw(group)
        } else {
            i128::from(basis.book_cost().unwrap_or(0)) * i128::from(Fx::ONE_RAW)
        }
    })
}

/// Follow the row's legal stock and vehicle into the receiving group and carry
/// their tax bases with them without booking another taxable event.
pub(crate) fn transfer_row_tax_bases(
    world: &mut WorldState,
    row: i32,
    previous_group: i32,
    receiving_group: i32,
) {
    if previous_group == receiving_group {
        return;
    }
    let turn = world.get::<SimClock>().turn;
    let previous = Account::Group(previous_group);
    let receiving = Account::Group(receiving_group);
    let quarterly = quarterly_taxpayer(world, previous, turn).is_some();
    let receiver_quarterly = quarterly_taxpayer(world, receiving, turn).is_some();
    let books = &mut world.get_mut::<ContractTable>().company_tax.vehicle_books;
    if receiver_quarterly {
        if let Some(vehicle) = books.get_mut(&row) {
            vehicle.taxpayer = receiving;
        }
    } else {
        books.remove(&row);
        return;
    }

    let merchant = Account::Merchant(row);
    let update = |owner, _, basis: &mut InventoryBasis| {
        if owner == merchant {
            let raw = lot_basis(Some(*basis), quarterly, previous_group);
            *basis = basis.with_tax(receiving_group, raw);
        }
    };
    world.get_mut::<MarketStore>().for_each_basis(update);
    world.get_mut::<CargoTable>().for_each_basis(update);
}

/// V48 exit: consume the unsold post-entry tax cost once, per basis currency. Reads only the
/// group's shelf cells when `services` hold a quarter opening's shelf owner index.
pub(crate) fn take_exit_inventory_in(
    world: &mut WorldState,
    nodes: &NodeTable,
    group: i32,
    services: Option<&Services>,
) -> Vec<(i32, TaxAmount)> {
    let owned = Ownership::of(world, group);
    let mut owners = BTreeMap::<Account, i32>::new();
    for &row in &owned.rows {
        let owner = Account::Merchant(row);
        owners.extend(account_currency(world, nodes, owner).map(|currency| (owner, currency)));
    }
    for owner in std::iter::once(Account::Group(group))
        .chain(owned.facilities.iter().map(|&id| Account::Facility(id)))
    {
        owners.extend(account_currency(world, nodes, owner).map(|currency| (owner, currency)));
    }
    let mut totals = BTreeMap::<i32, i128>::new();
    visit_stock(
        world,
        &owned,
        (None, services),
        |(owner, currency), basis| {
            let cost = basis.tax_cost_raw(group);
            if let Some(currency) = currency.or_else(|| owners.get(&owner).copied()) {
                *totals.entry(currency).or_default() += cost;
                *basis = basis.with_tax(group, 0);
            }
        },
    );
    totals
        .into_iter()
        .filter(|&(_, raw)| raw > 0)
        .map(|(currency, raw)| (currency, TaxAmount::from_raw(raw)))
        .collect()
}

/// Apply a V48 deduction to a currently open company-tax period.
pub fn exit_inventory(
    world: &mut WorldState,
    nodes: &NodeTable,
    group: i32,
) -> Vec<(i32, TaxAmount)> {
    let mut deductions = take_exit_inventory_in(world, nodes, group, None);
    deductions.retain(|&(currency, amount)| {
        book(
            world,
            Account::Group(group),
            TaxEntryKind::InventoryExit,
            currency,
            amount,
            Vec::new(),
        )
    });
    deductions
}

/// Record carrying-loss evidence and release the lost lot's tax cost in the same week.
pub(crate) fn record_carrying_loss(
    world: &mut WorldState,
    key: CarryingLossKey,
    units: i64,
    lost: Option<InventoryBasis>,
) {
    world.loss_evidence.carrying.record(key, units, lost);
    if units > 0 {
        crate::economy::metal_flows::destroy(world, key.good, units);
        record_lost_lot(world, key.owner, key.currency, lost);
    }
}

/// Release a lost lot's tax cost in the week of loss (V37 stolen cargo at cost, V48).
pub fn record_lost_lot(
    world: &mut WorldState,
    owner: Account,
    currency: i32,
    lost: Option<InventoryBasis>,
) {
    let (Some(group), Some(lost)) = (taxpayer_group(world, owner), lost) else {
        return;
    };
    let cost = TaxAmount::from_raw(lost.tax_cost_raw(group));
    book(
        world,
        owner,
        TaxEntryKind::CargoLoss,
        currency,
        cost,
        Vec::new(),
    );
}

/// V49 with cash damages: the cargo owner deducts the lost goods' tax cost once, when the
/// damages settle the shortfall. The damages themselves are compensation income.
pub fn settle_carrier_fault_damages(
    world: &mut WorldState,
    owner: Account,
    currency: i32,
    lost: Option<InventoryBasis>,
) {
    record_lost_lot(world, owner, currency, lost);
}

/// V49 with replacement in kind: goods received in replacement of a carrier-fault shortfall
/// carry the lost goods' tax cost, and the owner deducts no loss. The carrier's purchase
/// price stays the lot's book cost.
pub fn carry_replacement_cost(
    world: &WorldState,
    owner: Account,
    lost: Option<InventoryBasis>,
    received: Option<InventoryBasis>,
) -> Option<InventoryBasis> {
    let turn = world.get::<SimClock>().turn;
    let group = taxpayer_group(world, owner);
    let (Some(group), Some(_)) = (group, company_period(world, owner, turn)) else {
        return received;
    };
    let carried = lost.map_or(0, |lost| lost.tax_cost_raw(group));
    let received = received.unwrap_or(InventoryBasis {
        book: 0,
        group: None,
        tax: None,
    });
    Some(received.with_tax(group, carried))
}

/// The group, its member rows and its facilities.
struct Ownership {
    group: Option<i32>,
    rows: BTreeSet<i32>,
    facilities: BTreeSet<i32>,
}

impl Ownership {
    fn of(world: &WorldState, group: i32) -> Self {
        Self {
            group: Some(group),
            rows: payroll_rows(world, group),
            facilities: world
                .try_get::<FacilityTable>()
                .map_or_else(BTreeSet::new, |facilities| {
                    (0..facilities.count())
                        .filter(|&row| {
                            facilities.group[row] == group && facilities.owner[row] == OWNER_NPC
                        })
                        .map(|row| row as i32)
                        .collect()
                }),
        }
    }

    fn owns(&self, owner: Account) -> bool {
        match owner {
            Account::Group(id) => self.group == Some(id),
            Account::Merchant(id) => self.rows.contains(&id),
            Account::Facility(id) => self.facilities.contains(&id),
            _ => false,
        }
    }

    /// Every owner `owns` accepts.
    fn accounts(&self) -> BTreeSet<Account> {
        let rows = self.rows.iter().map(|&row| Account::Merchant(row));
        let facilities = self.facilities.iter().map(|&id| Account::Facility(id));
        self.group
            .map(Account::Group)
            .into_iter()
            .chain(rows)
            .chain(facilities)
            .collect()
    }
}

/// Visit recorded bases of the group's own lots on shelves, in cargo and at facilities. A store
/// that holds none of them is only read. With a quarter opening's shelf owner index in
/// `services`, only the owners' shelf cells are read.
fn visit_stock(
    world: &mut WorldState,
    owned: &Ownership,
    (unvalued_at_entry, services): (Option<InventoryBasis>, Option<&Services>),
    mut visit: impl FnMut((Account, Option<i32>), &mut InventoryBasis),
) {
    let owns = |owner| owned.owns(owner);
    let unvalued = unvalued_at_entry.is_some();
    let mut visit_own = |owner, currency, basis: &mut InventoryBasis| {
        if owned.owns(owner) {
            visit((owner, currency), basis);
        }
    };
    let markets = world.try_get::<MarketStore>();
    let cells = markets.zip(services).and_then(|(markets, services)| {
        MarketStore::shelf_cells_of_any(services, markets, &owned.accounts())
    });
    let probe = world.probe();
    match cells {
        Some(cells) => {
            probe.count(Counter::ExitInventoryShelfIndexed, 1);
            let markets = world.get::<MarketStore>();
            #[cfg(feature = "testing")]
            assert!(
                !markets.lots.holds_basis_outside(&cells, owns),
                "an owner's shelf lot outside its indexed cells"
            );
            if markets.lots.holds_basis_in(&cells, owns) {
                world
                    .get_mut::<MarketStore>()
                    .for_each_basis_in(&cells, &mut visit_own);
            }
        }
        None => {
            probe.count(
                Counter::ExitInventoryShelfFull,
                u64::from(markets.is_some()),
            );
            if markets.is_some_and(|markets| markets.lots.holds_basis(owns)) {
                world
                    .get_mut::<MarketStore>()
                    .for_each_basis(&mut visit_own);
            }
        }
    }
    let cargo = world.try_get::<CargoTable>();
    if cargo.is_some_and(|cargo| cargo.holds_basis(owns)) {
        world.get_mut::<CargoTable>().for_each_basis(&mut visit_own);
    }
    if let Some(crops) = world.try_get_mut::<crate::seasons::crops::StandingCrops>() {
        for &facility in &owned.facilities {
            crops.for_each_basis(facility as usize, |basis| {
                visit((Account::Facility(facility), None), basis);
            });
        }
    }
    let mut visit_facility_basis = |facility, basis: &mut Option<InventoryBasis>| {
        *basis = basis.or(unvalued_at_entry);
        if let Some(basis) = basis {
            visit((Account::Facility(facility), None), basis);
        }
    };
    let mut held = owned.facilities.iter();
    let inputs = world.try_get::<InputStore>();
    if inputs.is_some_and(|inputs| held.any(|&id| inputs.holds_basis(id as usize, unvalued))) {
        let inputs = world.get_mut::<InputStore>();
        for &facility in &owned.facilities {
            inputs.for_each_basis(facility as usize, |basis| {
                visit_facility_basis(facility, basis);
            });
        }
    }
    let flown = |(facility, basis): (i32, Option<InventoryBasis>)| {
        owned.facilities.contains(&facility) && (unvalued || basis.is_some())
    };
    let board = world.try_get::<RequestBoard>();
    if board.is_some_and(|board| board.facility_flight_bases().any(flown)) {
        let board = world.get_mut::<RequestBoard>();
        board.for_each_facility_flight_basis(|facility, basis| {
            if owned.facilities.contains(&facility) {
                visit_facility_basis(facility, basis);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::facilities::{NewFacility, OWNER_NPC};
    use crate::agents::intermediation::tax_books::tests::{rig, TRADER};
    use crate::agents::requests::{NewRequest, Poster};
    use crate::agents::GroupTable;
    use crate::testing::requests::post_funded;
    use fes_core::{Fx, QualityGrade};

    #[test]
    fn facility_request_flights_follow_company_tax_regime() {
        let (mut world, nodes, currency) = rig();
        let node = world.get::<GroupTable>().node[TRADER as usize];
        let mut facilities = FacilityTable::default();
        let facility = facilities.add(NewFacility {
            node,
            def_index: 0,
            owner: OWNER_NPC,
            mode: 0,
            level: 1,
            efficiency: Fx::ONE,
            cash: 0,
            method: 1,
            method_turn: -1,
        });
        facilities.group[facility] = TRADER;
        world.add(facilities).unwrap();
        world.add(RequestBoard::default()).unwrap();
        let new = NewRequest {
            poster: Poster::Facility(facility as i32),
            node,
            good: 0,
            min_grade: QualityGrade::Mid,
            quantity: 2,
            reward: 60,
            posted: 0,
            deadline: 8,
        };
        let request = post_funded(&mut world, new, Account::Facility(facility as i32));
        let board = world.get_mut::<RequestBoard>();
        let basis = InventoryBasis {
            book: 60,
            group: None,
            tax: None,
        };
        assert_eq!(
            board.send_flight_with_basis(request, 1, (node, 2), Some(basis), (false, None)),
            Some(60)
        );
        enter_company_tax(&mut world, TRADER);
        let board = world.get_mut::<RequestBoard>();
        assert_eq!(board.flights()[0].basis, Some(basis.with_tax(TRADER, 0)));

        assert_eq!(
            board.send_flight_with_basis(request, 1, (node, 2), Some(basis), (false, None)),
            Some(60)
        );
        assert_eq!(
            exit_inventory(&mut world, &nodes, TRADER),
            [(currency, TaxAmount::from_coins(60))]
        );
        assert!(exit_inventory(&mut world, &nodes, TRADER).is_empty());
    }
}
