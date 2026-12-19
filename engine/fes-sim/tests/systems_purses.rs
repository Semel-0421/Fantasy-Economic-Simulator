//! `agents.household_spending` and `agents.home_surplus` against the recorded C# turns.

use crate::common;

#[test]
fn retail_buyer_pays_the_titled_seller_for_affordable_units() {
    for seller in [
        fes_sim::stats::Account::Facility(0),
        fes_sim::stats::Account::Merchant(0),
    ] {
        check_retail_payment(seller, 10, 43);
        check_retail_payment(seller, 4, 53);
    }
}

fn retail_market(
    ctx: &fes_sim::SimContext,
    seller: fes_sim::stats::Account,
) -> (i32, usize, usize) {
    use fes_core::GoodId;
    use fes_sim::{economy::MarketStore, world::NodeTable};
    let nodes = ctx.services.get::<NodeTable>();
    let currency = nodes.continent[seller.node(&ctx.world) as usize];
    let markets = ctx.world.get::<MarketStore>();
    let (node, cell) = (0..markets.market_count())
        .find_map(|n| {
            if nodes.continent[n] != currency || !ctx.is_due(nodes.level_of(n as i32)) {
                return None;
            }
            let start = markets.market_cell_start[n] as usize;
            (start..start + markets.market_cell_count[n] as usize)
                .find(|&c| {
                    let good = markets.cell_good[c] as usize;
                    markets.good_base_demand[good] > 0
                        && ctx
                            .services
                            .database
                            .good(GoodId(good as i32))
                            .traits
                            .home_output
                            == 0
                })
                .map(|c| (n, c))
        })
        .unwrap();
    (currency, node, cell)
}

fn check_retail_payment(seller: fes_sim::stats::Account, listed: i32, coins: i64) {
    use fes_sim::agents::{AgentTable, FacilityTable, HouseholdSpendingSystem, PurseState};
    use fes_sim::economy::{HouseholdCash, MarketStore, PricingSystem};
    use fes_sim::stats::{
        aggregate::Scope,
        fold_quarter, Account,
        Sector::{S11, S14},
        TransferKind::Purchase,
    };
    use fes_sim::{world::NodeTable, System};

    let mut sim = common::build_sample(&[
        "households.luxury_tax_permille,0",
        "market.decay_permille,0",
    ]);
    let ctx = sim.context_mut();
    let (currency, node, cell) = retail_market(ctx, seller);
    let balance = |world: &fes_sim::world::WorldState| match seller {
        Account::Facility(f) => world.get::<FacilityTable>().cash[f as usize],
        Account::Merchant(m) => world.get::<AgentTable>().cash[m as usize],
        _ => unreachable!(),
    };
    let before = balance(&ctx.world);
    ctx.world.journal.clear();
    let purse = &mut ctx.world.get_mut::<PurseState>().float;
    purse.fill(0);
    let m = ctx.world.get_mut::<MarketStore>();
    m.stock.fill(0);
    m.supply.fill(0);
    m.demand.fill(0);
    m.good_base_demand.fill(0);
    let good = m.cell_good[cell] as usize;
    let category = m.good_category[good];
    m.good_base_demand[good] = 100_000;
    m.good_base_price[good] = 10;
    m.price[cell] = 10;
    // Anonymous legacy quantities cannot be offered by a live seller.
    m.stock[cell] = 100;
    assert!(m.consign_owned(cell, seller, listed));
    let cash = ctx.world.get_mut::<HouseholdCash>();
    cash.cash.fill(0);
    cash.cash[node] = coins;
    cash.desired.fill(0);
    cash.desired_necessity.fill(0);

    PricingSystem::default().execute(ctx).unwrap();
    HouseholdSpendingSystem.execute(ctx).unwrap();
    assert_eq!(
        ctx.world.get::<MarketStore>().owned_by(cell, seller),
        listed - 4
    );
    assert_eq!(balance(&ctx.world) - before, 40);
    assert_eq!(ctx.world.get::<HouseholdCash>().cash[node], coins - 40);
    assert_eq!(ctx.world.get::<HouseholdCash>().spent_year[node], 40);
    assert!(ctx.world.get::<PurseState>().float.iter().all(|&x| x == 0));
    let goods: Vec<_> = ctx
        .world
        .journal
        .goods()
        .iter()
        .filter(|g| g.seller == seller && g.buyer == Account::Households(node as i32))
        .collect();
    assert_eq!(goods.len(), 1);
    assert_eq!((goods[0].qty, goods[0].value), (4, 40));
    let payments = ctx.world.journal.records();
    assert_eq!(payments.len(), 1);
    assert_eq!(
        (payments[0].payer, payments[0].payee, payments[0].amount),
        (Account::Households(node as i32), seller, 40)
    );
    let quarter = fold_quarter(&mut ctx.world, ctx.services.get::<NodeTable>());
    let flows = &quarter.by_scope[&Scope::Continent(currency)];
    assert_eq!(
        flows.cash.iter().collect::<Vec<_>>(),
        [(&(S14, S11, Purchase), &40)]
    );
    assert_eq!(
        flows.goods.iter().collect::<Vec<_>>(),
        [(&(category, S11, S14), &40)]
    );
}
