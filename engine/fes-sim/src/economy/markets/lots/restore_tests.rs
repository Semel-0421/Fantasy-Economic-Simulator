use super::*;

#[test]
fn restore_keeps_sequence() {
    let (a, b) = (Account::Facility(0), Account::Facility(1));
    let mut market = MarketStore::new(1, 1, 1);
    market.price[0] = 20;
    let known = |book| InventoryBasis {
        book,
        group: Some((2, book + 9)),
        tax: None,
    };
    assert!(market.consign_owned_with_basis(0, a, 7, known(100).with_tax(0, 333)));
    assert!(market.consign_owned_with_basis(0, b, 3, known(41)));
    assert!(market.consign_owned_with_basis(0, a, 5, InventoryBasis::tax_only(1, 77)));
    market.lots.next_sequence = u64::MAX;
    let before = market.clone();
    for units in [2, 7, 9, 12, 15] {
        let quote = market.quote_owned(0, Account::Player(0), units);
        let liens = market.hold_owned(0, &quote).unwrap();
        market.restore_held(0, &quote, &liens);
        assert_eq!(market, before, "{units} units");
    }
    assert!(!market.consign_owned(0, b, 1), "no sequence was free");
}
