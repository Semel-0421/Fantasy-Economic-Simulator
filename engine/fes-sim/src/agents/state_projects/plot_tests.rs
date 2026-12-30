//! A developed farm can be renewed without developing the village twice.
use super::*;
use crate::agents::facilities::closing::heir_of;
use crate::agents::plots::{plot_closed, plot_for, take_plot, Plot};

fn closed_farm() -> (Simulation, StateProject, Account) {
    SEEDS
        .into_iter()
        .find_map(|seed| {
            let mut sim = tile_sim(seed);
            let (farm, _) = build(&mut sim, kind::FARMLAND, 0)?;
            let works = sim.world().get::<TileWorks>();
            let work = works.iter().find(|w| w.finished && farm.is_of(w))?;
            let f = usize::try_from(work.facility).expect("the farm that stands on this tile");
            let owner = heir_of(sim.world(), f);
            let ctx = sim.context_mut();
            let n = farm.node as usize;
            let level = ctx.world.get::<DevelopmentState>().land_level[n];
            std::sync::Arc::make_mut(&mut ctx.services.database)
                .config
                .state_land_max = level;
            let homes = ctx.world.get_mut::<HouseholdState>();
            homes.necessity_wanted.fill(1);
            homes.necessity_met.fill(1);
            homes.necessity_met[n] = 0;
            let land = ctx.world.get_mut::<LandState>();
            land.plots[n] = land.used[n] + land.player_plots[n];
            ctx.world.get_mut::<FacilityTable>().level[f] = 0;
            plot_closed(&mut ctx.world, farm.node, owner, f as i32);
            ctx.world.get_mut::<BankState>().reserve[0] += 10_000_000;
            Some((sim, farm, owner))
        })
        .expect("a seed with farmland")
}

fn reserve(sim: &mut Simulation, farm: &StateProject) {
    planner(sim, |p| {
        let next = p.site(kind::FARMLAND, 0);
        assert_eq!(next.node, farm.node);
        assert_eq!(next.tiles, farm.tiles);
        p.reserve(0, next);
    });
}

#[test]
fn a_planned_farm_keeps_its_plot() {
    let (mut sim, farm, _) = closed_farm();
    let n = farm.node as usize;
    assert_eq!(sim.world().get::<LandState>().offered(n), 1);
    reserve(&mut sim, &farm);
    planner(&mut sim, |p| {
        let place = (p.nodes, &p.db.config);
        assert_eq!(p.world.get::<LandState>().offered(n), 0);
        assert_eq!(
            plot_for(p.world, place, farm.node, Account::BankReserve(0)),
            None
        );
        let project = p.world.get_mut::<DevelopmentState>().projects.remove(0);
        p.give_up_work(&project);
        assert_eq!(p.world.get::<LandState>().offered(n), 1);
    });
}

fn reload(sim: &Simulation) -> Simulation {
    let services = &sim.context().services;
    Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("the works still fit")
}

#[test]
fn a_closed_farms_tile_is_free_again() {
    let (mut sim, farm, owner) = closed_farm();
    let n = farm.node as usize;
    let counts = |sim: &Simulation| {
        let l = sim.world().get::<LandState>();
        (
            l.plots[n],
            l.used[n],
            sim.world().get::<DevelopmentState>().land_level[n],
        )
    };
    let before = counts(&sim);
    let price = planner(&mut sim, |p| {
        let place = (p.nodes, &p.db.config);
        let Some(Plot::Former { price, .. }) =
            plot_for(p.world, place, farm.node, Account::BankReserve(0))
        else {
            panic!("no former owner")
        };
        price
    });
    reserve(&mut sim, &farm);
    planner(&mut sim, |p| p.start_next(1));
    let mut sim = reload(&sim);
    let cash = owner.spendable(sim.world()).unwrap();
    planner(&mut sim, |p| {
        supply_sites(p.world);
        p.turn += p.db.config.state_project_weeks;
        p.finish();
        assert!(p.development().projects.is_empty());
    });
    assert_eq!(owner.spendable(sim.world()).unwrap(), cash + price);
    assert_eq!(counts(&sim), before);
    assert!(sim.world().get::<LandState>().closed.is_empty());
    let works = sim.world().get::<TileWorks>();
    let mut same = works
        .at(farm.tiles[0] as usize)
        .filter(|w| w.kind == WorkKind::Farmland);
    let f = same.next().unwrap().facility;
    assert!(same.next().is_none());
    assert!(sim.world().get::<FacilityTable>().level[f as usize] > 0);
    reload(&sim);
}

#[test]
fn a_village_at_the_cap_renews_a_farm_and_opens_none() {
    let (mut sim, farm, _) = closed_farm();
    let node = farm.node;
    planner(&mut sim, |p| {
        let free = p.free_land(0);
        assert!(!p.some_type_fits(kind::MINE, (0, node), free.as_ref(), None));
        assert!(p.some_type_fits(kind::FARMLAND, (0, node), free.as_ref(), None));
        let buyer = Account::BankReserve(0);
        let place = (p.nodes, &p.db.config);
        let plot = plot_for(p.world, place, node, buyer).unwrap();
        take_plot(
            p.world,
            place,
            plot,
            node,
            buyer,
            TransferKind::Construction,
        )
        .unwrap();
        let free = p.free_land(0);
        assert!(!p.some_type_fits(kind::FARMLAND, (0, node), free.as_ref(), None));
    });
    reload(&sim);
}

#[test]
fn a_reservation_must_match_the_work_and_its_site() {
    let (mut sim, farm, _) = closed_farm();
    reserve(&mut sim, &farm);
    let mut sim = reload(&sim);
    sim.context_mut().world.get_mut::<LandState>().closed[0].reserved = false;
    assert!(validate(sim.context()).is_err());
    let ctx = sim.context_mut();
    ctx.world.get_mut::<LandState>().closed[0].reserved = true;
    ctx.world.get_mut::<DevelopmentState>().projects.clear();
    assert!(validate(sim.context()).is_err());
}

#[test]
fn no_building_takes_a_closed_mine_before_its_sale() {
    let (mut sim, mine) = SEEDS
        .into_iter()
        .find_map(|seed| {
            let mut sim = tile_sim(seed);
            let (mine, _) = build(&mut sim, kind::MINE, 0)?;
            Some((sim, mine))
        })
        .expect("a seed with a mine");
    let work = sim
        .world()
        .get::<TileWorks>()
        .iter()
        .find(|w| w.finished && mine.is_of(w))
        .unwrap();
    let f = usize::try_from(work.facility).unwrap();
    let owner = heir_of(sim.world(), f);
    let world = &mut sim.context_mut().world;
    world.get_mut::<FacilityTable>().level[f] = 0;
    plot_closed(world, mine.node, owner, f as i32);
    let tile = mine.tiles[0];
    planner(&mut sim, |p| {
        assert!(!p.free_land(0).unwrap().tiles().any(|t| t == tile));
        let place = (p.nodes, &p.db.config);
        let buyer = Account::BankReserve(0);
        let plot = plot_for(p.world, place, mine.node, buyer).unwrap();
        take_plot(
            p.world,
            place,
            plot,
            mine.node,
            buyer,
            TransferKind::Construction,
        )
        .unwrap();
        assert!(p.free_land(0).unwrap().tiles().any(|t| t == tile));
    });
    reload(&sim);
}
