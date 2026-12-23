use crate::common::{
    build_sample, coinage::nation_continents, metals::set_turn, sovereign_lots::capital,
};
use fes_sim::economy::coinage::{Coinage, CoinageRules, MetalSource};
use fes_sim::economy::metal_flows::{fine_outside_coins, MetalFlows};
use fes_sim::economy::mining_rights::MiningRights;
use fes_sim::economy::treasure::{keep, offer, Holder};
use fes_sim::views::metals;
use fes_sim::Simulation;

#[test]
fn view_matches_the_metals_state() {
    let sim = build_sample(&[]);
    let view = metals(sim.context());
    let coins = sim.world().get::<Coinage>();
    let rights = sim.world().get::<MiningRights>();
    let continents = nation_continents(&sim);
    assert_eq!(view.nations.len(), coins.nation_count());
    assert_eq!(view.continents.len(), coins.path_target.len());
    for (n, row) in view.nations.iter().enumerate() {
        assert_eq!((row.nation, row.continent), (n as i32, continents[n]));
        for m in 0..2 {
            assert_eq!(row.bullion[m], coins.bullion[m][n]);
            assert_eq!(row.opening[m], coins.start[m][n] * 1000);
            assert_eq!(row.quota[m], rights.quota[MiningRights::key(n, m)]);
            assert_eq!(
                row.rights[m],
                rights
                    .nation
                    .iter()
                    .zip(&rights.metal)
                    .filter(|&(&nation, &metal)| nation == row.nation && metal as usize == m)
                    .count() as i32
            );
        }
    }
}

fn close(sim: &mut Simulation, year: i32) {
    set_turn(sim, 52 * year - 1);
    fes_sim::stats::office::close_metal_year(sim.context_mut());
}

#[test]
fn flows_are_last_years() {
    let mut sim = build_sample(&[]);
    let c = nation_continents(&sim)[0] as usize;
    let rights = sim.context_mut().world.get_mut::<MiningRights>();
    rights.price_sum[0] = 260;
    rights.price_weeks[0] = 2;
    sim.context_mut()
        .world
        .get_mut::<Coinage>()
        .add_fine(0, 0, 600, 0, MetalSource::Bought);
    close(&mut sim, 1);
    sim.context_mut()
        .world
        .get_mut::<Coinage>()
        .add_fine(0, 0, 1800, 0, MetalSource::Bought);
    let first = metals(sim.context());
    assert_eq!(first.nations[0].bought, [600, 0]);
    assert_eq!(first.continents[c].price_sum, [260, 0]);
    assert_eq!(first.continents[c].price_weeks, [2, 0]);
    close(&mut sim, 2);
    assert_eq!(metals(sim.context()).nations[0].bought, [1800, 0]);
}

#[test]
fn gain_is_reported_in_the_year_of_the_mint() {
    use fes_sim::clock::WEEKS_PER_YEAR;
    let mut sim = build_sample(&["mint.wallet_floor_permille,1000000000"]);
    let par = CoinageRules::of(&sim.context().services.database.config).par[0];
    let coins = sim.context_mut().world.get_mut::<Coinage>();
    for m in 0..2 {
        coins.start[m][0] = 0;
        coins.bullion[m][0] = 0;
        coins.cost[m][0] = 0;
    }
    // Only our purchases enter this wallet. Each is struck at the next week zero.
    for (spent, gain, minted) in [(11, 0, 0), (5, par - 11, par), (0, par - 5, par)] {
        for _ in 1..WEEKS_PER_YEAR {
            sim.step().unwrap();
        }
        if spent > 0 {
            let c = sim.context_mut().world.get_mut::<Coinage>();
            c.add_fine(0, 0, 1000, spent, MetalSource::Bought);
            c.spent_on_metal[0] += spent;
        }
        sim.step().unwrap();
        let c = sim.world().get::<Coinage>();
        assert_eq!(
            (c.spent_on_metal[0], c.mint_gain[0], c.minted_last_year[0]),
            (spent, gain, minted)
        );
        let row = &metals(sim.context()).nations[0];
        assert_eq!(
            (row.spent_on_metal, row.mint_gain, row.minted_coins),
            (spent, gain, minted)
        );
    }
}

#[test]
fn treasure_totals_sum_the_stocks_by_nation_and_metal() {
    let mut c = capital(&[]);
    let raw = c.markets().cell_good[c.mid];
    let ctx = c.sim.context_mut();
    let h = Holder::Households(c.market as i32);
    keep(&mut ctx.world, h, raw, 3);
    keep(&mut ctx.world, Holder::Noble(c.house as i32), raw, 2);
    assert_eq!(offer(ctx, h, 25), 1);
    let view = metals(ctx);
    for (kind, units) in [(0, 3), (1, 2)] {
        let total = view
            .treasure
            .iter()
            .find(|t| t.nation == c.nation as i32 && t.metal == 0 && t.holder_kind == kind)
            .unwrap();
        assert_eq!(
            (total.units, total.fine, total.wealth),
            (units, 1000 * units, 25 * units)
        );
    }
}

#[test]
fn nation_rows_balance() {
    let mut sim = build_sample(&[]);
    let c = nation_continents(&sim)[0] as usize;
    let rules = CoinageRules::of(&sim.context().services.database.config);
    let coins = sim.context_mut().world.get_mut::<Coinage>();
    coins.bullion[0][0] = 1;
    coins.carry[0][0] = 250;
    close(&mut sim, 1);
    let goods = fes_sim::economy::metal_purchases::metal_goods(&sim.context().services.database);
    let (&item, _) = goods
        .iter()
        .find(|(_, g)| g.metal == 0 && g.grade == 1000)
        .unwrap();
    let taken = fes_sim::economy::metal_purchases::Preempted {
        nation: 0,
        facility: 0,
        item,
        units: 10,
        coins: 0,
    };
    fes_sim::economy::metal_purchases::book_preempted(
        &mut sim.context_mut().world,
        &goods,
        &[taken],
    );
    let coins = sim.context_mut().world.get_mut::<Coinage>();
    coins.add_fine(0, 0, 600, 0, MetalSource::Bought);
    coins.add_fine(0, 0, 1800, 0, MetalSource::Melted);
    coins.offer_bullion(0, 0, 5);
    coins.settle_offer(0, 0, 2);
    coins.strike((0, 1000), c, (4, 0), &rules);
    close(&mut sim, 2);
    let view = metals(sim.context());
    let r = &view.nations[0];
    assert_eq!((r.preempted[0], r.bought[0]), (10000, 600));
    assert_eq!((r.opening[0], r.sold[0], r.struck[0]), (1250, 2000, 4000));
    assert_eq!((r.bullion[0], r.offered[0], r.carry[0]), (4, 3, 650));
    for n in view.nations {
        for m in 0..2 {
            assert_eq!(
                n.opening[m] + n.preempted[m] + n.bought[m] + n.melted[m] - n.sold[m] - n.struck[m],
                1000 * (n.bullion[m] + n.offered[m]) + n.carry[m]
            );
        }
    }
}

#[test]
fn world_rows_balance() {
    let mut sim = build_sample(&[]);
    let c = nation_continents(&sim)[0] as usize;
    let rules = CoinageRules::of(&sim.context().services.database.config);
    let world = &mut sim.context_mut().world;
    let f = world.get_mut::<MetalFlows>();
    f.dug[0] = 2300;
    f.made[0] = 900;
    f.worked_in[0] = 2600;
    f.pieces_out[0] = 2000;
    f.melt_loss[0] = 200;
    f.other_out[0] = 400;
    let coins = world.get_mut::<Coinage>();
    coins.add_fine(0, 0, 2000, 0, MetalSource::Bought);
    coins.strike((0, 1000), c, (1, 0), &rules);
    let view = metals(sim.context());
    assert_eq!(view.world.len(), 2);
    assert_eq!(
        (view.world[0].working_loss, view.world[0].struck),
        (600, 1000)
    );
    for r in view.world {
        assert_eq!(
            r.outside_coins,
            fine_outside_coins(sim.world(), r.metal as usize)
        );
        assert_eq!(
            r.start + r.dug + r.made - r.working_loss - r.melt_loss - r.other_out - r.struck,
            r.outside_coins
        );
    }
}

#[cfg(feature = "serde")]
#[test]
fn view_round_trips_through_serde() {
    let sim = build_sample(&[]);
    let view = metals(sim.context());
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(
        serde_json::from_str::<fes_sim::views::MetalsView>(&json).unwrap(),
        view
    );
}
