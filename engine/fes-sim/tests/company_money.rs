//! What a founded company keeps back, pays its owners and builds (founding design NC4, NC9, NC10).
use crate::common::companies::{add_workshop, families, plant, Plant, STANDINGS};
use crate::common::eras::fund;
use crate::common::metals::set_turn;
use crate::common::{bank_kit, build_sample, coin_gap};
use fes_core::Fx;
use fes_sim::agents::asset_markets::AssetMarketSystem;
use fes_sim::agents::asset_prices::households_holder;
use fes_sim::agents::bond_desk::offers_of;
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::groups::KIND_COMPANY;
use fes_sim::agents::{AssetMarkets, FacilityTable, GroupTable, ShareTable};
use fes_sim::economy::national_credibility::keep_level;
use fes_sim::testing::companies::stand;
use fes_sim::testing::run_alone;
use fes_sim::Simulation;

/// What a family starts with here, and an opening company.
const KEPT: i64 = 100_000;
const RESERVES: [&str; 3] = [
    "groups.private.start_cash,100000",
    "groups.company.start_cash,900000",
    "credit.bond_group_keep_times,2",
];

/// A founded company with `coins` and a workshop in the town of a family.
fn company(sim: &mut Simulation, coins: i64) -> (i32, usize) {
    let family = families(sim).next().expect("a family");
    let seat = sim.world().get::<GroupTable>().node[family as usize];
    let group = plant(sim, seat, Plant::default());
    fund(sim, group as usize, coins);
    let shop = add_workshop(sim, seat, group, "mill");
    (group, shop)
}

fn cash(sim: &Simulation, group: i32) -> i64 {
    sim.world().get::<GroupTable>().cash[group as usize]
}

/// The level above which the group entrusts coins, and what it offers for bonds.
fn kept_and_offered(sim: &Simulation, group: i32) -> (i64, i64) {
    let (ctx, mut offers) = (sim.context(), BondOffers::default());
    let config = &ctx.services.database.config;
    offers_of(&mut offers, &ctx.world, config, ctx.turn());
    let kept = keep_level(&ctx.world, config, group as usize);
    (kept, offers.groups[group as usize])
}

#[test]
fn a_founded_company_keeps_the_start_cash_of_a_family() {
    let mut sim = build_sample(&RESERVES);
    let (group, _) = company(&mut sim, 2 * KEPT + 100_000);
    let part = sim.context().services.database.config.bond_buy_share;
    let offered = part.mul_int(100_000);
    assert!(offered > 0);
    assert_eq!(kept_and_offered(&sim, group), (2 * KEPT, offered));

    // One without an entry in the book counts as an opening company.
    let seat = sim.world().get::<GroupTable>().node[group as usize];
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    let plain = groups.add(KIND_COMPANY, seat, -1, 0, false);
    fund(&mut sim, plain as usize, 2 * KEPT + 100_000);
    assert_eq!(kept_and_offered(&sim, plain), (1_800_000, 0));
}

#[test]
fn help_for_a_workshop_leaves_the_reserve_of_a_family() {
    let mut sim = build_sample(&RESERVES);
    let (group, shop) = company(&mut sim, KEPT + 7);
    sim.context_mut().world.get_mut::<FacilityTable>().cash[shop] = 0;
    let gap = coin_gap(&sim);
    run_alone(&mut CreditSystem::default(), sim.context_mut()).expect("a run");
    assert_eq!(cash(&sim, group), KEPT);
    assert!(sim.world().get::<FacilityTable>().cash[shop] >= 7);
    assert_eq!(coin_gap(&sim), gap);
}

#[test]
fn a_company_buys_back_shares_above_the_reserve_of_a_family() {
    for (coins, buys) in [(2 * KEPT, false), (9 * KEPT, true)] {
        let mut sim = build_sample(&RESERVES);
        let (group, shop) = company(&mut sim, coins);
        let seat = sim.world().get::<GroupTable>().node[group as usize];
        let refs = bank_kit::refs(&sim);
        let holder = households_holder(refs.banks.nation_of(refs.nodes, seat));
        let world = &mut sim.context_mut().world;
        world.get_mut::<ShareTable>().add(shop as i32, holder, 100);
        let premiums = &mut world.get_mut::<AssetMarkets>().premium;
        premiums.fill(Fx::from_permille(500).raw());
        let quarter_end = (0..13).find(|&turn| {
            set_turn(&mut sim, turn);
            sim.context().clock().is_quarter_end()
        });
        assert!(quarter_end.is_some());
        let gap = coin_gap(&sim);
        run_alone(&mut AssetMarketSystem::default(), sim.context_mut()).expect("a run");
        let left = sim.world().get::<ShareTable>().held(shop as i32, holder);
        assert_eq!(left < 100, buys, "{coins}");
        assert_eq!(cash(&sim, group) < coins, buys);
        assert!(cash(&sim, group) >= 2 * KEPT);
        assert_eq!(coin_gap(&sim), gap);
    }
}

#[test]
fn a_company_behind_or_stopped_keeps_nothing_back() {
    let mut sim = build_sample(&RESERVES);
    let (group, _) = company(&mut sim, KEPT);
    let kept = STANDINGS.map(|standing| {
        stand(&mut sim.context_mut().world, group, standing);
        kept_and_offered(&sim, group).0
    });
    assert_eq!(kept, [2 * KEPT, 0, 0, 0]);
}
