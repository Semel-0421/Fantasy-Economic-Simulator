//! Plan 4m Task 3A: the detailed merchant's purchase reads the lot book's closed forms
//! (`available_to_lean`, `quote`), so it never sees a noble's or a nation's lot.
use super::{Rig, PACK};
use crate::agents::{BankState, NobleState};
use crate::economy::markets::{consign_sovereign, sovereign_seat};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::NodeTable;
use crate::SimContext;

/// A noble and a nation whose seats lie on `node`'s continent.
pub(in crate::agents::merchants::system) fn sovereigns_near(
    ctx: &SimContext,
    node: usize,
) -> (Account, Account) {
    let nodes = ctx.services.get::<NodeTable>();
    let home = Some(nodes.continent[node]);
    let near = |owner: &Account| sovereign_seat(&ctx.world, nodes, *owner).map(|s| s.1) == home;
    let nobles = ctx.world.get::<NobleState>().cash.len() as i32;
    let nations = ctx.world.get::<BankState>().reserve.len() as i32;
    let noble = (0..nobles).map(Account::Noble).find(near).expect("a noble");
    let crown = (0..nations)
        .map(Account::BankReserve)
        .find(near)
        .expect("a nation");
    (noble, crown)
}

/// The rig's first cell emptied and priced at 25, holding a nation's unit and either a noble's
/// unit or, `mixed`, an ordinary seller's. Returns (cell, noble, crown, seller).
fn stock(rig: &mut Rig, mixed: bool) -> (usize, Account, Account, Account) {
    let node = rig.node as usize;
    let ctx = rig.sim.context_mut();
    let (noble, crown) = sovereigns_near(ctx, node);
    let seller = Account::Households(rig.node);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.market_cell_start[node] as usize;
    rig.good = markets.cell_good[cell];
    markets.lots = Default::default();
    markets.stock[cell] = 0;
    markets.price[cell] = 25;
    assert!(consign_sovereign(ctx, cell, crown, 1, 25));
    let markets = ctx.world.get_mut::<MarketStore>();
    if mixed {
        assert!(markets.consign_owned(cell, seller, 1));
    } else {
        assert!(consign_sovereign(ctx, cell, noble, 1, 25));
    }
    (cell, noble, crown, seller)
}

#[test]
fn detailed_merchant_never_buys_a_sovereign_lot() {
    for mixed in [false, true] {
        let mut rig = Rig::new();
        let node = rig.node;
        let (cell, noble, crown, seller) = stock(&mut rig, mixed);
        rig.with_job(PACK, 0, false, |job, a| {
            job.s.cash[a] = 1_000;
            assert_eq!(job.available_to(a, cell as i32), i64::from(mixed));
            assert_eq!(job.buy_load(a, node, cell as i32, 5), mixed);
            let goods: Vec<_> = job
                .s
                .journal
                .goods()
                .iter()
                .map(|g| (g.seller, g.buyer, g.qty, g.value))
                .collect();
            assert_eq!(job.s.lots.owned_by(cell, crown), 1);
            if mixed {
                let merchant = Account::Merchant(a as i32);
                assert_eq!(goods, [(seller, merchant, 1, 25)]);
                assert_eq!(job.s.cash[a], 1_000 - 25);
                assert_eq!(job.s.cargo_quantity.iter().sum::<i32>(), 1);
                assert_eq!(job.s.lots.physical_units(cell), 1);
            } else {
                assert_eq!(goods, []);
                assert_eq!(job.s.cash[a], 1_000);
                assert_eq!(job.s.lots.owned_by(cell, noble), 1);
                assert_eq!(job.s.lots.physical_units(cell), 2);
            }
            assert_eq!(job.s.lots.units(cell), 0);
        });
    }
}
