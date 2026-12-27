use super::rules::{authorize_opening, opening_bid, opening_purchase_limit, release_opening};
use super::{Opening, ScenarioRules};
use crate::agents::places::state_enterprise_of;
use crate::agents::seeding::continent_money;
use crate::agents::{GroupTable, NobleState, PlayerState};
use crate::stats::Account;
use crate::world::NodeTable;
use crate::SimulationBuilder;
use fes_core::{testing::flat_free_data_dir, WorldLevel};
use fes_data::FileDataSource;

fn assert_balances(ctx: &crate::SimContext, balances: [(Account, i64); 2]) {
    for (who, expected) in balances {
        assert_eq!(
            Account::balances(&ctx.world)
                .filter(|(a, _)| *a == who)
                .map(|(_, cash)| cash)
                .sum::<i64>(),
            expected
        );
    }
}

fn assert_purchase_limits(ctx: &mut crate::SimContext, node: i32, buyer: i32) {
    let (sponsor, upstream) = (node, ctx.world.get::<NobleState>().lord[node as usize]);
    ctx.world.get_mut::<NobleState>().cash[upstream as usize] = 100;
    ctx.world.get_mut::<NobleState>().cash[sponsor as usize] = 0;
    ctx.world.get_mut::<GroupTable>().cash[buyer as usize] = 20;
    assert_eq!(opening_purchase_limit(ctx, 10, 4), 0);
    assert_eq!(opening_purchase_limit(ctx, 1, 4), 4);
    ctx.world.get_mut::<NobleState>().cash[sponsor as usize] = 9;
    ctx.world.get_mut::<GroupTable>().cash[buyer as usize] = 0;
    assert_eq!(opening_purchase_limit(ctx, 10, 4), 0);
    ctx.world.get_mut::<GroupTable>().cash[buyer as usize] = 20;
}

#[test]
fn both_parties_reserve_only_funded_units_and_recover_unused_cash() {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut rules = ScenarioRules::scenario();
    rules.opening = Opening::Waiting;
    let mut sim = SimulationBuilder::from_data(&source, 42)
        .unwrap()
        .scenario_rules(rules)
        .build()
        .unwrap();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let node = nodes.try_find("aur_n1_r1_c1_v1").unwrap().0;
    let continent = nodes.continent[node as usize];
    let nation = nodes.ancestor_at(node, WorldLevel::Nation);
    let buyer = state_enterprise_of(ctx.world.get::<GroupTable>(), nation);
    ctx.world.get_mut::<PlayerState>().node = node;
    let sponsor = node;
    assert_purchase_limits(ctx, node, buyer);
    let base = 10;
    let premium = 15 - base;
    let money = continent_money(
        &ctx.world,
        ctx.services.get::<NodeTable>(),
        continent as usize,
    );
    assert_eq!(opening_purchase_limit(ctx, 10, 4), 1);
    assert_eq!(authorize_opening(ctx, 7, 10, 1), None);
    let bid = opening_bid(ctx, 7).unwrap();
    assert_eq!(bid.buyer, Account::Group(buyer));
    assert_eq!(bid.sponsor, Account::Noble(sponsor));
    assert_eq!(
        (bid.continent, bid.base_price, bid.floor, bid.quantity),
        (continent, base, 15, 1)
    );
    assert!(opening_bid(ctx, 8).is_none());
    assert_eq!(
        ctx.world.get::<GroupTable>().cash[buyer as usize],
        20 - i64::from(base)
    );
    assert_eq!(
        ctx.world.get::<NobleState>().cash[sponsor as usize],
        9 - i64::from(premium)
    );
    assert_eq!(
        continent_money(
            &ctx.world,
            ctx.services.get::<NodeTable>(),
            continent as usize
        ),
        money
    );
    assert_balances(ctx, [(bid.buyer, 20), (bid.sponsor, 9)]);
    release_opening(ctx);
    release_opening(ctx);
    assert!(opening_bid(ctx, 7).is_none());
    assert_eq!(ctx.world.get::<GroupTable>().cash[buyer as usize], 20);
    assert_eq!(ctx.world.get::<NobleState>().cash[sponsor as usize], 9);
}
