//! The five projects on small maps whose tiles hold the roads (tile territory, section 9, "Works").
use super::*;
use crate::agents::road_works::{samples::*, validate};
use crate::world::Component;
use crate::world::{SettlementLand, TileRoads, Work, WorkHolder, WorkKind};
use crate::Simulation;
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_data::RoadGrade;

const SEEDS: std::ops::Range<u64> = 0..12;

fn planner<T>(sim: &mut Simulation, act: impl FnOnce(&mut Planner) -> T) -> T {
    let mut count = Vec::new();
    let mut p = Planner::new(sim.context_mut(), &mut count);
    p.count_facilities();
    act(&mut p)
}

fn coins(sim: &Simulation) -> i128 {
    crate::agents::production::seed::tests::coins(sim.context())
}

/// Reserves the project of a kind for a nation, begins it and finishes it.
fn build(sim: &mut Simulation, kind: u8, nation: i32) -> Option<(StateProject, Work)> {
    let bank = sim.context_mut().world.get_mut::<BankState>();
    bank.reserve[nation as usize] += 10_000_000;
    let before = coins(sim);
    let weeks = sim.context().services.database.config.state_project_weeks;
    let done = planner(sim, |p| {
        let mut project = p.site(kind, nation);
        if project.node < 0 {
            return None;
        }
        (project.nation, project.done_turn) = (nation, -1);
        let price = p.cost_of(&project);
        let (held, turn) = (p.world.get::<BankState>().reserve.clone(), p.turn);
        p.world.get_mut::<DevelopmentState>().projects = vec![project.clone()];
        p.start_next(nation + 1);
        assert_eq!(p.world.get::<BankState>().reserve, held, "paid by the week");
        let begun = p.world.get::<TileWorks>().find_begun(|w| project.is_of(w));
        let work = p.world.get::<TileWorks>().get(begun.unwrap()).clone();
        assert_eq!(work.finished_by, turn + weeks);
        let site = work.site.as_ref().unwrap();
        assert_eq!((site.price, site.weeks, site.steps), (price, weeks, 0));
        supply_sites(p.world);
        p.turn += weeks - 1;
        p.finish();
        assert_eq!(p.development().projects.len(), 1, "a week early");
        p.turn += 1;
        p.finish();
        assert!(p.development().projects.is_empty());
        p.turn = turn;
        Some((project, work))
    });
    assert_eq!(coins(sim), before);
    validate(sim.context()).unwrap();
    done
}

fn tag_fits(sim: &Simulation, def_index: i32, tile: usize) -> bool {
    let services = &sim.context().services;
    let def = &services.database.facilities[def_index as usize];
    let tiles = services.map.tiles.as_ref().unwrap();
    let bit = |tag: &str| services.database.tag_bit(tag).unwrap_or(0);
    let coast = tiles.land.as_ref().unwrap().shore[tile];
    let own = bit(tiles.terrain[tile].name()) | if coast { bit("coast") } else { 0 };
    def.terrain_mask == 0 || def.terrain_mask & own != 0
}

/// What a finished work on land is checked by.
struct OnLand<'a> {
    sim: &'a Simulation,
    ground: TileGround<'a>,
    land: &'a SettlementLand,
    /// The tiles of the works before it.
    taken: &'a [u32],
}

impl OnLand<'_> {
    fn is_free(&self, project: &StateProject, tile: usize) -> bool {
        let ours = self
            .ground
            .banks
            .nation_node(self.ground.nodes, project.nation);
        self.land.of(tile) == project.node
            && self.ground.holders.nation(tile) == ours
            && self.ground.tiles.node_key[tile].is_none()
            && !self.taken.contains(&(tile as u32))
            && tag_fits(self.sim, project.def_index, tile)
    }

    /// Whether it stands on waste.
    fn check(&self, project: &StateProject, work: &Work) -> bool {
        let tile = work.tiles[0] as usize;
        assert!(work.tiles.len() == 1 && self.is_free(project, tile));
        assert_eq!(work.holder, WorkHolder::Nation(project.nation));
        let held = |t: usize| self.ground.holders.region(t) >= 0;
        assert_eq!(work.granted_by, [self.ground.holders.of(tile)]);
        let better = |t: usize| held(t) && self.is_free(project, t);
        let size = self.ground.tiles.terrain.len();
        assert!(held(tile) || !(0..size).any(better), "the territory first");
        !held(tile)
    }
}

/// Builds on land as long as a tile fits; the works on territory and on waste.
fn fill_land(seed: u64) -> [usize; 2] {
    let mut sim = tile_sim(seed);
    let (mut taken, mut on) = (Vec::new(), [0, 0]);
    for (kind, nation) in [(kind::FARMLAND, 0), (kind::MINE, 1)].repeat(6) {
        let Some((project, work)) = build(&mut sim, kind, nation) else {
            continue;
        };
        let on_land = OnLand {
            sim: &sim,
            ground: TileGround::of(&sim.context().services).unwrap(),
            land: sim.context().services.get(),
            taken: &taken,
        };
        on[usize::from(on_land.check(&project, &work))] += 1;
        taken.push(work.tiles[0]);
    }
    let levels = &sim.world().get::<DevelopmentState>().land_level;
    let most = sim.context().services.database.config.state_land_max;
    assert_eq!(levels.iter().sum::<i32>(), taken.len() as i32);
    assert!(levels.iter().all(|&level| level <= most));
    on
}

#[test]
fn farmland_and_mines_take_a_fitting_free_tile_and_the_waste_last() {
    let on: Vec<[usize; 2]> = SEEDS.map(fill_land).collect();
    let count = |k: usize| on.iter().map(|on| on[k]).sum::<usize>();
    assert!(count(0) > 20 && count(1) > 0, "{on:?}");
}

#[test]
fn without_a_fitting_tile_there_is_no_project_on_land() {
    let mut sim = tile_sim(1);
    let land = sim.context().services.get::<SettlementLand>().clone();
    let ground = TileGround::of(&sim.context().services).unwrap();
    let size = ground.tiles.terrain.len();
    let held = |&tile: &usize| land.of(tile) >= 0;
    let works: Vec<Work> = (0..size)
        .filter(held)
        .map(|tile| {
            let place = (land.of(tile), land.of(tile));
            let holder = WorkHolder::Player;
            ground.work(WorkKind::Farmland, vec![tile as u32], holder, place, 1)
        })
        .collect();
    assert!(planner(&mut sim, |p| p.site(kind::FARMLAND, 0).node) >= 0);
    let all = sim.context_mut().world.get_mut::<TileWorks>();
    works.into_iter().for_each(|work| all.begin(work));
    for kind in [kind::FARMLAND, kind::MINE] {
        assert_eq!(planner(&mut sim, |p| p.site(kind, 0).node), -1);
    }
}

#[test]
fn a_harbour_stands_on_the_tile_of_its_port() {
    let mut sim = tile_sim(3);
    let (project, work) = build(&mut sim, kind::HARBOR, 0).unwrap();
    let services = &sim.context().services;
    assert!(services.get::<NodePorts>().contains(project.node));
    let port = services.get::<SettlementLand>().tile_of(project.node);
    assert_eq!(work.tiles, [port.unwrap() as u32]);
    let development = sim.world().get::<DevelopmentState>();
    assert_eq!(development.harbor_level[project.node as usize], 1);
}

/// The kind of work a project over a way became, once its tiles are checked.
fn build_way(seed: u64, project_kind: u8) -> Option<WorkKind> {
    let mut sim = tile_sim(seed);
    if seed.is_multiple_of(2) {
        open_the_roads(&mut sim);
    }
    let start = sim.world().get::<TileRoads>().clone();
    let (project, work) = build(&mut sim, project_kind, 0)?;
    let routes = sim.context().services.get::<RouteTable>();
    let route = routes.between(project.node, project.to, Way::Land).unwrap();
    let way = &routes.entry(route).unwrap().tiles;
    let is_open = |&t: &u32| start.grade(t as usize) == RoadGrade::None;
    let (kind, grade) = match (project_kind, way.iter().any(is_open)) {
        (kind::HIGHWAY, _) => (WorkKind::Highway, RoadGrade::Highway),
        (_, true) => (WorkKind::Road, RoadGrade::Road),
        (_, false) => (WorkKind::Paving, RoadGrade::Paved),
    };
    assert_eq!(work.kind, kind);
    let now = sim.world().get::<TileRoads>();
    for tile in 0..now.counted().len() {
        let on_way = way.contains(&(tile as u32));
        let least = if on_way { grade } else { RoadGrade::None };
        assert_eq!(now.grade(tile), start.grade(tile).max(least));
    }
    Some(kind)
}

#[test]
fn a_road_lays_or_paves_its_way_and_a_highway_covers_it() {
    let kinds = SEEDS.flat_map(|seed| [kind::ROAD, kind::HIGHWAY].map(|k| build_way(seed, k)));
    let built: Vec<WorkKind> = kinds.flatten().collect();
    for kind in [WorkKind::Road, WorkKind::Paving, WorkKind::Highway] {
        assert!(built.contains(&kind), "{built:?}");
    }
}

#[test]
fn a_project_under_way_is_saved_and_loaded_and_two_runs_are_equal() {
    let try_seed = |seed| {
        let mut sim = tile_sim(seed);
        for kind in [kind::ROAD, kind::FARMLAND] {
            build(&mut sim, kind, 0)?;
        }
        sim.context_mut().world.get_mut::<BankState>().reserve[1] += 10_000_000;
        planner(&mut sim, |p| {
            let mut project = p.site(kind::HARBOR, 1);
            (project.nation, project.done_turn) = (1, -1);
            p.world.get_mut::<DevelopmentState>().projects.push(project);
            p.start_next(2);
        });
        let begun = |work: &Work| !work.finished;
        let is_begun = sim.world().get::<TileWorks>().iter().any(begun);
        is_begun.then_some(sim)
    };
    let run = || SEEDS.into_iter().find_map(try_seed).unwrap();
    let sim = run();
    assert_eq!(sim.world_hash(), run().world_hash());
    let services = &sim.context().services;
    let data = || ((*services.database).clone(), (*services.map).clone());
    let load = |bytes: &[u8]| Simulation::load(data().0, data().1, bytes);
    let loaded = load(&sim.save()).unwrap();
    assert_eq!(loaded.world_hash(), sim.world_hash());
    let mut w = DotNetWriter::new(Vec::new());
    let mut development = sim.world().get::<DevelopmentState>().clone();
    development.write(&mut w);
    let mut bytes = w.into_inner();
    let mut read = |bytes: &[u8]| {
        let version = development.version();
        development.read(&mut DotNetReader::new(bytes), version)
    };
    assert!(read(&bytes).is_ok());
    bytes.push(0);
    assert!(read(&bytes).is_err(), "a byte left over");
    let mut wrong = run();
    let development = wrong.context_mut().world.get_mut::<DevelopmentState>();
    development.projects.clear();
    assert!(load(&wrong.save()).is_err(), "a work of no project");
    let mut wrong = run();
    let development = wrong.context_mut().world.get_mut::<DevelopmentState>();
    development.land_level[0] += 1;
    assert!(load(&wrong.save()).is_err(), "a level of no work");
    let mut wrong = run();
    let works = wrong.context_mut().world.get_mut::<TileWorks>();
    let at = works.find_begun(|_| true).unwrap();
    works.get_mut(at).site.as_mut().unwrap().got.push(0);
    assert!(load(&wrong.save()).is_err(), "a good of no bill");
}

#[test]
fn a_project_is_finished_after_its_way_left_the_table() {
    let begin = |seed| {
        let mut sim = tile_sim(seed);
        open_the_roads(&mut sim);
        lay(&mut sim, &[]);
        sim.context_mut().world.get_mut::<BankState>().reserve[0] += 10_000_000;
        let (route, other) = way_crowded_out(&sim, |_, _| true)?;
        let ends = planner(&mut sim, |p| {
            let mut project = p.site(kind::ROAD, 0);
            (project.nation, project.done_turn) = (0, -1);
            p.lead_over(&mut project, route as i32);
            let ends = (project.node, project.to);
            let is_open = !project.tiles.is_empty();
            p.world.get_mut::<DevelopmentState>().projects = vec![project];
            p.start_next(1);
            is_open.then_some(ends)
        })?;
        Some((sim, ends, other))
    };
    let (mut sim, ends, other) = SEEDS.into_iter().find_map(begin).expect("a way pushed out");
    let state = |sim: &Simulation| {
        let projects = sim.world().get::<DevelopmentState>().projects.clone();
        let works = sim.world().get::<TileWorks>();
        let begun = works.find_begun(|work| projects[0].is_of(work)).unwrap();
        (projects, works.get(begun).clone())
    };
    let begun = state(&sim);
    assert!(has_entry(&sim, ends));
    lay(&mut sim, &other);
    assert!(!has_entry(&sim, ends));
    assert_eq!(state(&sim), begun);
    validate(sim.context()).unwrap();

    let work = begun.1;
    planner(&mut sim, |p| {
        p.turn = work.finished_by;
        p.finish();
        assert_eq!(p.development().projects.len(), 1, "its site is open");
        supply_sites(p.world);
        p.finish();
        assert!(p.development().projects.is_empty());
    });
    let done = sim.world().get::<TileWorks>().iter().last().unwrap();
    assert_eq!((done.finished, &done.tiles), (true, &work.tiles));
    let roads = sim.world().get::<TileRoads>();
    let is_road = |&tile: &u32| roads.grade(tile as usize) >= RoadGrade::Road;
    assert!(work.tiles.iter().all(is_road));
}

/// A paving one step down is still a road to a state (7.7); the player's road order mends it.
#[test]
fn a_worn_way_is_no_road_project_until_its_paving_is_gone() {
    let mut sim = tile_sim(1);
    let ctx = sim.context_mut();
    let routes = ctx.services.get::<RouteTable>();
    let ways: Vec<Vec<u32>> = (0..routes.count())
        .filter_map(|r| routes.entry(r).map(|way| way.tiles.clone()))
        .collect();
    let roads = ctx.world.get_mut::<TileRoads>();
    for &tile in ways.iter().flatten() {
        roads.set_grade(tile as usize, RoadGrade::Paved);
        roads.set_paving(tile as usize, 1);
    }
    let config = &ctx.services.database.config;
    let mends = |way: &Vec<u32>| RoadPlan::road(way, ctx.world.get(), config).is_some();
    assert!(ways.iter().all(mends));
    let site = |sim: &mut Simulation| planner(sim, |p| p.road_site(0));
    assert_eq!(site(&mut sim), -1);
    let roads = sim.context_mut().world.get_mut::<TileRoads>();
    for &tile in ways.iter().flatten() {
        roads.set_paving(tile as usize, 0);
    }
    assert!(site(&mut sim) >= 0);
}

/// A road reserved over the open part of a way: `lay` puts others' road on some of its tiles before
/// the state begins. The tiles it had, and the project and work after that.
fn overtaken(lay: impl Fn(&[u32]) -> &[u32]) -> (Vec<u32>, Vec<StateProject>, Vec<Work>) {
    let begin = |seed| {
        let mut sim = tile_sim(seed);
        open_the_roads(&mut sim);
        sim.context_mut().world.get_mut::<BankState>().reserve[0] += 10_000_000;
        planner(&mut sim, |p| {
            let mut project = p.site(kind::ROAD, 0);
            (project.nation, project.done_turn) = (0, -1);
            let tiles = project.tiles.clone();
            if tiles.len() < 2 {
                return None;
            }
            p.world.get_mut::<DevelopmentState>().projects = vec![project];
            for &tile in lay(&tiles) {
                let roads = p.world.get_mut::<TileRoads>();
                roads.set_grade(tile as usize, RoadGrade::Road);
            }
            p.start_next(1);
            let begun = p.world.get::<TileWorks>().iter().filter(|w| !w.finished);
            Some((
                tiles,
                p.development().projects.clone(),
                begun.cloned().collect(),
            ))
        })
    };
    SEEDS.into_iter().find_map(begin).expect("an open way")
}

#[test]
fn a_reserved_road_that_others_laid_does_not_turn_into_paving() {
    let (tiles, projects, begun) = overtaken(|tiles| &tiles[..1]);
    assert_eq!((projects.len(), begun.len()), (1, 1));
    assert_eq!(
        (begun[0].kind, &begun[0].tiles[..]),
        (WorkKind::Road, &tiles[1..])
    );
    let (_, projects, begun) = overtaken(|tiles| tiles);
    assert_eq!((projects, begun), (Vec::new(), Vec::new()));
}

#[path = "plot_tests.rs"]
mod plots;
