use super::*;
use crate::agents::{FacilityTable, GroupTable};
use crate::economy::settlement::{settle_market_purchase, take_purchase};
use crate::stats::GoodsRecord;
use crate::testing::probed;

/// A purchase of two lots, the later one pledged: the bills are lent out for that one alone.
#[test]
fn a_lot_without_a_lien_is_paid_without_the_bills() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let (free, pledged) = (Account::Facility(0), Account::Facility(1));
    let groups = ctx.world.get_mut::<GroupTable>();
    let (buyer, bank) = (groups.add_wholesaler(0), groups.add_wholesaler(0));
    groups.cash[buyer as usize] = 1_000;
    let (buyer, bank) = (Account::Group(buyer), Account::Group(bank));
    ctx.world.get_mut::<FacilityTable>().cash[..2].fill(0);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = 0;
    let old_stock = markets.quote_owned(cell, Account::Group(-1), markets.owned_units(cell));
    assert!(markets.consume_owned(cell, &old_stock));
    markets.price[cell] = 10;
    assert!(markets.consign_owned(cell, free, 4) && markets.consign_owned(cell, pledged, 4));
    let id = ctx.world.get_mut::<BillRoom>().add(SecuredBill {
        id: 0,
        borrower: pledged,
        lender: bank,
        cell,
        face: 30,
        advance: 30,
        balance: 30,
        due: 9,
        recourse: true,
        guarantor: -1,
        payable_at: -1,
    });
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.pledge(cell, pledged, 4, id));
    let lots = take_purchase(markets, cell, buyer, 8);
    assert_eq!([lots[0].owner, lots[1].owner], [free, pledged]);

    let good = markets.cell_good[cell];
    let ((), counters) = probed(ctx, |ctx| {
        for lot in lots {
            let goods = GoodsRecord {
                seller: lot.owner,
                buyer,
                good,
                qty: 4,
                value: 40,
                turn: 0,
            };
            settle_market_purchase(&mut ctx.world, cell, goods, lot);
        }
    });
    let cash = |account: Account| account.spendable(&ctx.world);
    assert_eq!(
        [free, pledged, bank].map(cash),
        [Some(40), Some(10), Some(30)]
    );
    assert!(ctx.world.get::<BillRoom>().secured.is_empty());
    if cfg!(feature = "probe") {
        assert_eq!(counters[Counter::LiensTaken.label()], 1);
    }
}
