//! DEC-139: the per-node cap counts processors and other secondary buildings, not primaries. The
//! tests run the private investor on a node of a world saved just before a new year.
use super::*;
use crate::agents::development::StateProject;
use crate::agents::places::project_kind;
use crate::agents::LandState;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::{FileDataSource, MapDef};

/// A node where founding a type under the cap is the best first project, with primaries on it.
struct Case {
    bytes: Vec<u8>,
    db: GameDatabase,
    map: MapDef,
    node: i32,
    nation: i32,
    primaries: i32,
    others: i32,
    planned: i32,
}

fn db_with(base: &GameDatabase, cap: i32, per_node: i32) -> GameDatabase {
    let mut db = base.clone();
    db.config.investment_max_per_node = cap;
    db.config.investment_projects_per_node = per_node;
    db
}

fn fresh(case: &Case) -> Simulation {
    Simulation::load(case.db.clone(), case.map.clone(), &case.bytes).expect("load")
}

/// Runs `f` on an investor over this world's facilities, with `db` as the rules.
pub(super) fn with_investor<T>(
    sim: &mut Simulation,
    db: &GameDatabase,
    f: impl FnOnce(&mut Investor) -> T,
) -> T {
    let ctx = sim.context_mut();
    let turn = ctx.turn();
    let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
    let mut sys = InvestmentSystem::default();
    let nodes = ctx.services.get::<NodeTable>();
    sys.list_by_node(&ctx.world, &ctx.services.database, nodes.count());
    let mut investor = Investor {
        founders: Default::default(),
        sys: &mut sys,
        world: &mut ctx.world,
        events: &mut ctx.events,
        offers: &mut offers,
        db,
        services: &ctx.services,
        nodes,
        turn,
        raised: 0,
    };
    f(&mut investor)
}

fn rows(sim: &Simulation) -> usize {
    sim.context().world.get::<FacilityTable>().count()
}

/// (live primaries, live others) standing at a node.
fn stand(sim: &Simulation, node: i32) -> (i32, i32) {
    let db = &sim.context().services.database;
    let facilities = sim.context().world.get::<FacilityTable>();
    let (mut primaries, mut others) = (0, 0);
    for f in 0..facilities.count() {
        if facilities.node[f] != node || facilities.level[f] == 0 {
            continue;
        }
        if db.facilities[facilities.def_index[f] as usize].tier == IndustryTier::Primary {
            primaries += 1;
        } else {
            others += 1;
        }
    }
    (primaries, others)
}

fn towns(sim: &Simulation) -> Vec<(i32, i32)> {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let purses = ctx.world.get::<PurseState>();
    let mut out = Vec::new();
    for n in 0..banks.nation_count(nodes) {
        let nation = banks.nation_node(nodes, n);
        out.extend(purses.nation_nodes[n as usize].iter().map(|&t| (t, nation)));
    }
    out
}

fn build_world() -> (Simulation, GameDatabase, MapDef) {
    let source = FileDataSource::new(flat_free_data_dir());
    let db = GameDatabase::load(&source).unwrap();
    let map = MapDef::load(&source).unwrap();
    let sim = SimulationBuilder::new(db.clone(), map.clone(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    (sim, db, map)
}

fn find_case() -> Case {
    let (mut sim, db, map) = build_world();
    sim.step().expect("step");
    for _ in 0..3 {
        while !sim.context().clock().is_new_year() {
            sim.step().expect("step");
        }
        let bytes = sim.save();
        let mut case = Case {
            bytes,
            db: db.clone(),
            map: map.clone(),
            node: -1,
            nation: -1,
            primaries: 0,
            others: 0,
            planned: 0,
        };
        let base = fresh(&case);
        for (node, nation) in towns(&base) {
            let (primaries, others) = stand(&base, node);
            if primaries == 0 {
                continue;
            }
            let mut trial = fresh(&case);
            let before = rows(&trial);
            let open = db_with(&db, 1000, 2);
            with_investor(&mut trial, &open, |i| i.invest(node, nation));
            if rows(&trial) != before + 1 || stand(&trial, node).1 != others + 1 {
                continue;
            }
            case.node = node;
            case.nation = nation;
            case.primaries = primaries;
            case.others = others;
            case.planned = base
                .context()
                .world
                .get::<DevelopmentState>()
                .land_projects_at(node);
            return case;
        }
        sim.step().expect("step");
    }
    panic!("a node with primaries where a new facility is founded");
}

/// New facility rows after one project at the case's node under this cap.
fn founded_under(case: &Case, cap: i32, plan_land: bool) -> usize {
    let mut sim = fresh(case);
    if plan_land {
        sim.context_mut()
            .world
            .get_mut::<DevelopmentState>()
            .projects
            .push(StateProject {
                kind: project_kind::FARMLAND,
                nation: case.nation,
                node: case.node,
                to: -1,
                tiles: Vec::new(),
                paves: false,
                def_index: 0,
                done_turn: -1,
            });
    }
    let before = rows(&sim);
    let db = db_with(&case.db, cap, 2);
    with_investor(&mut sim, &db, |i| i.invest(case.node, case.nation));
    rows(&sim) - before
}

/// What `weigh_expansions` counts at a node.
fn counted(sim: &mut Simulation, node: i32) -> i32 {
    let db = (*sim.context().services.database).clone();
    with_investor(sim, &db, |i| {
        let mut best = Project {
            facility: -1,
            def: -1,
            ..Project::default()
        };
        i.weigh_expansions(node, -1, 0, &mut best)
    })
}

fn cap_ignores_primaries(c: &Case) {
    assert!(c.primaries >= 1, "primaries stand at the node");
    let mut sim = fresh(c);
    assert_eq!(
        c.others,
        counted(&mut sim, c.node),
        "primaries are not counted"
    );
    // The cap leaves room for one more besides the processors; the old count (primaries
    // included) would have been full.
    let cap = c.others + c.planned + 1;
    assert!(
        c.primaries + c.others + c.planned >= cap,
        "cap_ignores_primaries: the old count would be full"
    );
    assert_eq!(
        1,
        founded_under(c, cap, false),
        "cap_ignores_primaries: one founded under the cap"
    );
}

fn cap_counts_processors(c: &Case) {
    let cap = c.others + c.planned;
    assert_eq!(
        0,
        founded_under(c, cap, false),
        "the processors fill the cap"
    );
}

#[test]
fn closed_facilities_free_their_place() {
    let (mut sim, _, _) = build_world();
    let db = sim.context().services.database.clone();
    let pick = |sim: &Simulation, primary: bool| -> Option<(usize, i32)> {
        let facilities = sim.context().world.get::<FacilityTable>();
        (0..facilities.count())
            .filter(|&f| {
                let is_primary =
                    db.facilities[facilities.def_index[f] as usize].tier == IndustryTier::Primary;
                facilities.level[f] > 0 && is_primary == primary
            })
            .map(|f| (f, facilities.node[f]))
            .next()
    };
    let (processor, node) = pick(&sim, false).expect("a live processor");
    let before = counted(&mut sim, node);
    sim.context_mut().world.get_mut::<FacilityTable>().level[processor] = 0;
    assert_eq!(
        before - 1,
        counted(&mut sim, node),
        "a closed processor frees its place"
    );
    let (primary, node) = pick(&sim, true).expect("a live primary");
    let before = counted(&mut sim, node);
    sim.context_mut().world.get_mut::<FacilityTable>().level[primary] = 0;
    assert_eq!(
        before,
        counted(&mut sim, node),
        "a primary never held a place"
    );
}

fn planned_land_projects_still_hold_places(c: &Case) {
    let cap = c.others + c.planned + 1;
    assert_eq!(1, founded_under(c, cap, false), "room without the project");
    assert_eq!(
        0,
        founded_under(c, cap, true),
        "a planned land project takes the room"
    );
}

fn projects_per_node_still_limits_a_pass(c: &Case) {
    for per_node in [1, 2] {
        let mut sim = fresh(c);
        let before = rows(&sim);
        let db = db_with(&c.db, 1000, per_node);
        with_investor(&mut sim, &db, |i| i.invest_at(c.node, c.nation));
        let added = rows(&sim) - before;
        assert!(
            (1..=per_node as usize).contains(&added),
            "{added} new facilities"
        );
    }
}

/// DEC-139: at a node already full of processors, an acquired primary cannot become one.
fn use_change_cannot_pass_the_cap(c: &Case) {
    let sim = fresh(c);
    let db = &c.db;
    let primaries: Vec<(usize, i32)> = {
        let facilities = sim.context().world.get::<FacilityTable>();
        (0..facilities.count())
            .filter(|&f| {
                facilities.node[f] == c.node
                    && facilities.level[f] > 0
                    && db.facilities[facilities.def_index[f] as usize].tier == IndustryTier::Primary
            })
            .map(|f| (f, facilities.group[f]))
            .collect()
    };
    // Where the use change of primary `f` goes under `cap`.
    let target = |(f, group): (usize, i32), cap: i32| -> Option<IndustryTier> {
        let mut sim = fresh(c);
        {
            let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
            facilities.repurposable[f] = 1;
            facilities.owner[f] = OWNER_NPC;
        }
        let rules = db_with(db, cap, 2);
        with_investor(&mut sim, &rules, |i| {
            let mut best = Project {
                facility: -1,
                def: -1,
                ..Project::default()
            };
            i.weigh_new_uses(c.node, group, i64::MAX / 4, &mut best);
            (best.def >= 0).then(|| db.facilities[best.def as usize].tier)
        })
    };
    // With room, a primary at the node becomes a processor.
    let primary = primaries
        .iter()
        .copied()
        .find(|&p| target(p, 1000).is_some_and(counts_toward_node_cap))
        .expect("with room a primary becomes a processor");
    let full = target(primary, c.others + c.planned);
    assert!(
        !full.is_some_and(counts_toward_node_cap),
        "a full node takes no new processor by a use change: {full:?}"
    );
}

/// DEC-139: a node at the cap still founds primary producers (bound by free plots), never a
/// processor. Villages are where primaries fit, so the test looks for one with a free plot.
fn full_node_still_founds_primaries_only(c: &Case) {
    let mut sim = fresh(c);
    let rules = db_with(&c.db, 0, 2); // cap 0: every node is full
    let pick = |i: &Investor, node: i32, full: bool| -> Option<IndustryTier> {
        let mut best = Project {
            facility: -1,
            def: -1,
            ..Project::default()
        };
        i.weigh_new_facilities(node, -1, i64::MAX / 4, full, None, &mut best);
        (best.def >= 0).then(|| c.db.facilities[best.def as usize].tier)
    };
    let found = with_investor(&mut sim, &rules, |i| {
        let mut with_primary = 0;
        for node in 0..i.nodes.count() as i32 {
            if !is_land(i.nodes, node) || i.world.get::<LandState>().free(node as usize) == 0 {
                continue;
            }
            if let Some(tier) = pick(i, node, true) {
                assert!(
                    !counts_toward_node_cap(tier),
                    "a full node founds no processor"
                );
                with_primary += 1;
            }
        }
        with_primary
    });
    assert!(
        found > 0,
        "a full node with a free plot still founds a primary"
    );
}

/// The six checks share one case: finding it steps a world to a new year, which each nextest
/// process would pay again, so they run as one test. A failing assertion names its check.
#[test]
fn node_cap_cases() {
    let c = &find_case();
    cap_ignores_primaries(c);
    cap_counts_processors(c);
    planned_land_projects_still_hold_places(c);
    projects_per_node_still_limits_a_pass(c);
    use_change_cannot_pass_the_cap(c);
    full_node_still_founds_primaries_only(c);
}

#[test]
fn a_closed_row_is_not_listed_twice_when_it_reopens() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let t = ctx.world.get_mut::<FacilityTable>();
    t.level[0] = 0;
    t.closed[0] = 0;
    let mut system = InvestmentSystem::default();
    system.list_by_node(
        &ctx.world,
        &ctx.services.database,
        ctx.services.get::<NodeTable>().count(),
    );
    assert!(!system.facilities_at.iter().flatten().any(|&f| f == 0));
}
