//! A subsidy looks only at what the nation knows how to make (era change U1).
use super::seed_tests::opener;
use super::*;
use crate::agents::production::seed::tests::offer;
use crate::agents::BankState;
use crate::testing::eras::{finish, four_eras, make_dear};

#[test]
fn a_nation_subsidises_only_what_it_can_make() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let paper = db.try_get_good("paper", QualityGrade::Mid).unwrap();
    make_dear(&mut ctx.world, paper, 50);
    let looked_at = |ctx: &mut crate::SimContext, nation: i32| {
        let s = &ctx.services;
        let o = Opener {
            world: &mut ctx.world,
            db: &s.database,
            services: s,
            nodes: s.get::<NodeTable>(),
            banks: s.get::<NodeBanks>(),
            count: &mut Vec::new(),
        };
        let maker = Opener::producer_of((o.world, o.db), nation, paper.0);
        (
            o.dearest_good(nation) == paper.0,
            maker.map(|def| def.key.clone()),
        )
    };
    assert_eq!(looked_at(ctx, 0), (false, None));
    let mill = db.facilities.iter().find(|d| d.key == "paper_mill");
    let tech = db.tech(mill.unwrap(), 2).expect("a node of era 2");
    finish(&mut ctx.world, 0, tech);
    assert_eq!(looked_at(ctx, 0), (true, Some("paper_mill".into())));
    assert_eq!(looked_at(ctx, 1), (false, None), "its neighbour has not");
}

/// The machines count in the money test to the coin; without them the same place gets the first way.
#[test]
fn a_state_a_coin_short_of_the_machines_builds_the_first_way() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = db.facilities.iter().find(|def| def.key == "bakery");
    let def = def.expect("a bakery");
    finish(&mut ctx.world, 0, db.tech(def, 2).expect("a node of era 2"));
    let gear = db.machine_need(2).expect("a machine").0;
    let markets = ctx.world.get::<MarketStore>();
    let cells = (0..markets.cell_count()).filter(|&cell| markets.cell_good[cell] == gear.0);
    let cells = cells.map(|cell| (markets.market_for_cell(cell), cell));
    for (market, cell) in cells.collect::<Vec<_>>() {
        offer(ctx, market, cell, 1000);
    }
    ctx.world.get_mut::<BankState>().reserve[0] += 1_000_000_000;
    let (nodes, banks) = (ctx.services.get(), ctx.services.get());
    let excess = state_excess(&ctx.world, nodes, banks, &db.config, 0);
    let mut at = |cost| opener(ctx, |o| o.site(0, def, cost)).expect("a site");
    let site = at(0);
    assert_eq!(site.method.era, 2);
    let most = excess - site.plot.cost() - site.first.total();
    assert_eq!(at(most), site);
    let short = at(most + 1);
    assert_eq!((short.node, short.method.era), (site.node, 1));
    assert_eq!(short.first.total(), 0);
}
