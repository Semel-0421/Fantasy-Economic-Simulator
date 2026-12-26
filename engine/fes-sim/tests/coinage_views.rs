use crate::common::build_sample;
use fes_sim::economy::{coinage::Coinage, CurrencyState};
use fes_sim::views;

#[test]
fn view_matches_the_coinage_state() {
    let sim = build_sample(&[]);
    let c = sim.world().get::<Coinage>();
    let v = views::coinage(sim.context());
    assert_eq!(v.nations.len(), c.nation_count());
    for (i, n) in v.nations.iter().enumerate() {
        assert_eq!(n.nation, i as i32);
        assert_eq!(n.bullion_solith, c.bullion[0][i]);
        assert_eq!(n.bullion_argen, c.bullion[1][i]);
        assert_eq!(n.minted_coins, c.minted_last_year[i]);
    }
}

#[test]
fn issued_rows_sum_to_the_supply() {
    let sim = build_sample(&[]);
    let supply = &sim.world().get::<CurrencyState>().coin_supply;
    let v = views::coinage(sim.context());
    assert_eq!(v.continents.len(), supply.len());
    for (i, row) in v.continents.iter().enumerate() {
        assert_eq!(row.coin_supply, supply[i]);
        assert_eq!(row.path_target, sim.world().get::<Coinage>().path_target[i]);
        assert_eq!(row.gap, row.path_target - row.coin_supply);
        assert_eq!(row.issued.iter().map(|r| r.coins).sum::<i64>(), supply[i]);
    }
}

#[test]
#[cfg(feature = "serde")]
fn view_round_trips_through_serde() {
    let sim = build_sample(&[]);
    let v = views::coinage(sim.context());
    let json = serde_json::to_string(&v).unwrap();
    assert_eq!(
        v,
        serde_json::from_str::<views::CoinageView>(&json).unwrap()
    );
}

#[test]
fn closed_publications_survive_a_save() {
    let mut sim = build_sample(&[]);
    sim.context_mut().world.get_mut::<Coinage>().mint_gain[0] = -7;
    crate::common::metals::set_turn(&mut sim, 51);
    fes_sim::stats::office::close_metal_year(sim.context_mut());
    let services = &sim.context().services;
    let loaded = fes_sim::Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    let stats = |sim: &fes_sim::Simulation| {
        fes_save::read_save(&sim.save())
            .unwrap()
            .1
            .into_iter()
            .find(|s| s.key == "stats.history")
            .unwrap()
            .bytes
    };
    assert_eq!(views::metals(loaded.context()).nations[0].mint_gain, -7);
    assert_eq!(stats(&sim), stats(&loaded));
    assert_eq!(sim.world().metal_years, loaded.world().metal_years);
    assert_eq!(
        views::coinage(sim.context()),
        views::coinage(loaded.context())
    );
    assert_eq!(
        views::metals(sim.context()),
        views::metals(loaded.context())
    );
}

/// A debasement may leave more coins than the path has (Plan 4c D1); such a year closes and loads.
#[test]
fn a_year_closed_above_the_path_loads_and_plays_on() {
    let mut sim = build_sample(&[]);
    crate::common::metals::set_turn(&mut sim, 51);
    sim.context_mut().world.get_mut::<Coinage>().path_target[0] -= 5;
    fes_sim::stats::office::close_metal_year(sim.context_mut());
    let gap = |sim: &fes_sim::Simulation| views::coinage(sim.context()).continents[0].gap;
    assert_eq!(gap(&sim), -5);
    let services = &sim.context().services;
    let mut loaded = fes_sim::Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("a year above the path loads");
    assert_eq!(gap(&loaded), -5);
    for sim in [&mut sim, &mut loaded] {
        sim.step().expect("the next turn");
    }
    assert_eq!(sim.world().metal_years, loaded.world().metal_years);
    assert_eq!(sim.world_hash(), loaded.world_hash());
}
