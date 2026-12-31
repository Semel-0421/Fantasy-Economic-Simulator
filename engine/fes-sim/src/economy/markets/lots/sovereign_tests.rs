use super::*;
use crate::stats::Account;

const NOBLE: Account = Account::Noble(0);

fn market_with_sovereign_lot() -> MarketStore {
    let mut market = MarketStore::new(1, 1, 1);
    market.market_cell_count[0] = 1;
    market.price[0] = 100;
    assert!(market.lots.insert(0, NOBLE, 5, 100, (None, None)));
    market
}

#[test]
fn a_sovereign_lot_cannot_be_pledged_or_valued_as_collateral() {
    let mut market = market_with_sovereign_lot();
    assert_eq!(market.collateral_value(0, NOBLE, 5), 0);
    assert!(!market.pledge(0, NOBLE, 5, 1));
    assert_eq!(market.pledged_units(1), 0);
    assert!(market.pledges().next().is_none());
}

#[test]
fn finance_candidates_leave_sovereign_lots_out_before_eligibility() {
    let mut market = market_with_sovereign_lot();
    let ordinary = Account::Merchant(3);
    assert!(market.consign_owned(0, ordinary, 2));
    let asked = std::cell::RefCell::new(Vec::new());
    let found = market.finance_candidates(|owner| {
        asked.borrow_mut().push(owner);
        true
    });
    assert_eq!(found, [(0, ordinary, 2)]);
    assert!(!asked.borrow().iter().any(|&owner| is_sovereign(owner)));
}

/// Its own lot is no part of the units on offer, so nothing is taken off them.
#[test]
fn a_sovereign_buyer_is_offered_every_ordinary_unit() {
    let mut market = market_with_sovereign_lot();
    assert!(market.consign_owned(0, Account::Merchant(3), 2));
    assert_eq!(market.lots.available_to(0, NOBLE), 2);
}

#[test]
#[should_panic(expected = "sovereign")]
fn an_order_cannot_hold_a_sovereign_fill() {
    let mut market = market_with_sovereign_lot();
    let fills = market
        .lots
        .select(0, 2, market.lots.next_sequence, |_| true);
    assert!(fills.iter().all(|fill| is_sovereign(fill.owner)));
    market.lots.reserve_order(0, 0, 0, fills);
}

#[test]
fn a_saved_order_fill_on_a_sovereign_lot_is_refused() {
    let market = market_with_sovereign_lot();
    let sequence = market.lots.cells[&0].entries[0].sequence;
    let mut writer = DotNetWriter::new(Vec::new());
    writer.write_u64(sequence).unwrap();
    writer.write_i32(2).unwrap();
    let bytes = writer.into_inner();
    let result = market
        .lots
        .read_order_fills(&mut DotNetReader::new(&bytes), 0, 1);
    assert!(matches!(result, Err(IoError::InvalidLength)));
}

#[test]
fn a_sovereign_custodian_cannot_hold_agency_stock() {
    let mut market = MarketStore::new(1, 1, 1);
    market.market_cell_count[0] = 1;
    market.price[0] = 100;
    let owner = Account::Merchant(1);
    let custody = |custodian| ShelfCustody {
        contract: 1,
        custodian,
    };
    assert_eq!(
        market.consign_agency(0, (owner, 3, None, None), custody(NOBLE)),
        None
    );
    assert_eq!(
        market.consign_agency(0, (owner, 3, None, None), custody(Account::BankReserve(0))),
        None
    );
    assert_eq!(
        market.consign_agency(0, (NOBLE, 3, None, None), custody(owner)),
        None
    );
    assert!(!market.has_agency_stock(0));
    assert_eq!(market.owned_units(0), 0);
}

#[test]
fn weekly_storage_skips_sovereign_lots() {
    let mut market = market_with_sovereign_lot();
    market.storage_permille_per_week = 1;
    assert!(market.lots.insert(0, NOBLE, 5, 2_000, (None, None)));
    let operator = Account::Group(1);
    let accrued = market.assess_storage_week(0, |_, _| Some(operator));
    assert!(accrued.unwrap().is_empty());
    assert!(!market.has_storage_debt(NOBLE));
    assert_eq!(market.storage_claims().count(), 0);
}

/// The detached count and quote test `eligible` alike: on every owner, not only a sovereign one.
#[test]
fn open_count_before_the_cutoff_tests_every_owner_as_the_quote() {
    let mut market = market_with_sovereign_lot();
    let refused = Account::Merchant(3);
    assert!(market.consign_owned(0, refused, 2));
    let book = &market.lots;
    let cutoff = book.arrival_cutoff();
    let eligible = |owner: Account| owner != refused;
    let quoted: i32 = book
        .quote_open_before(0, Account::Genesis, 20, cutoff, eligible)
        .iter()
        .map(|fill| fill.units)
        .sum();
    assert_eq!(quoted, 5);
    assert_eq!(book.open_units_before(0, cutoff, eligible), quoted);
}
