//! Plan 4c Task 6: every money event is an article of its own kind that names the nation (N1, N2).
use crate::common;

use common::coinage::nation_continents;
use common::{assert_saved_and_loaded, sample_config};
use fes_sim::economy::debasement::Debased;
use fes_sim::economy::emergency::{EmergencyEnded, EmergencyStarted};
use fes_sim::economy::recoinage::{RecoinageCompleted, RecoinageStarted};
use fes_sim::economy::standard_coin::StandardCoinChanged;
use fes_sim::stats::news::{Article, ArticleKind, Paper};
use fes_sim::{
    Module, SimBuilder, SimContext, SimError, SimPhase, Simulation, SimulationBuilder, System,
};

const YEAR: i32 = 0;
const FIRST_MONTH: i32 = 4;

/// Publishes one event of each kind in the first week; a second change of the standard has no
/// issuing nation.
struct Herald;

impl Module for Herald {
    fn id(&self) -> &'static str {
        "test.herald"
    }
    fn requires(&self) -> &[&'static str] {
        &["agents"]
    }
    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        b.add_system(Box::new(Herald))
    }
}

impl System for Herald {
    fn id(&self) -> &'static str {
        "test.herald"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if ctx.turn() != 0 {
            return Ok(());
        }
        let year = YEAR;
        ctx.events.publish(Debased {
            nation: 1,
            old_fineness: 1000,
            new_fineness: 900,
            year,
        });
        ctx.events.publish(RecoinageStarted { nation: 0, year });
        ctx.events.publish(RecoinageCompleted { nation: 1, year });
        for (continent, issuer) in [(0, 1), (1, -1)] {
            ctx.events.publish(StandardCoinChanged {
                continent,
                issuer,
                fineness: 1000,
                year,
            });
        }
        let (nation, kind) = (0, 2);
        ctx.events.publish(EmergencyStarted { nation, kind, year });
        let (nation, kind) = (1, 1);
        ctx.events.publish(EmergencyEnded { nation, kind, year });
        Ok(())
    }
}

/// The world after its first month's papers.
fn first_month() -> Simulation {
    let mut sim = SimulationBuilder::from_data(&sample_config(&[]), 42)
        .expect("builder")
        .add_module(Box::new(Herald))
        .expect("module")
        .build()
        .expect("build");
    while sim.turn() < FIRST_MONTH {
        sim.step().expect("step");
    }
    sim
}

fn articles(sim: &Simulation, kind: ArticleKind) -> Vec<&Article> {
    let issues = sim.world().newspapers.issues.values();
    issues
        .flat_map(|issue| &issue.articles)
        .filter(|a| a.kind == kind)
        .collect()
}

#[test]
fn each_money_event_makes_one_article_of_its_kind() {
    let sim = first_month();
    for (kind, events, tone) in [
        (ArticleKind::Debasement, 1, -1),
        (ArticleKind::RecoinageStarted, 1, 1),
        (ArticleKind::RecoinageCompleted, 1, 1),
        (ArticleKind::StandardCoinChanged, 2, 0),
        (ArticleKind::EmergencyStarted, 1, -1),
        (ArticleKind::EmergencyEnded, 1, 1),
    ] {
        let printed = articles(&sim, kind);
        assert_eq!(printed.len(), events, "{kind:?}");
        for a in printed {
            assert_eq!((a.paper, a.sentiment.signum()), (Paper::Gazette, tone));
            assert_eq!(a.subject, None, "{kind:?} is about no company");
        }
    }
    assert!(articles(&sim, ArticleKind::StateDecision).is_empty());
}

#[test]
fn article_names_the_nation() {
    let sim = first_month();
    let home = nation_continents(&sim);
    for (kind, nation) in [
        (ArticleKind::Debasement, 1),
        (ArticleKind::RecoinageStarted, 0),
        (ArticleKind::RecoinageCompleted, 1),
        (ArticleKind::EmergencyStarted, 0),
        (ArticleKind::EmergencyEnded, 1),
    ] {
        let a = articles(&sim, kind)[0];
        let expected = (home[nation], Some(nation as i32));
        assert_eq!((a.continent, a.nation), expected, "{kind:?}");
    }
    // The issuer is named where its coin is the standard, at home or not.
    let changes = articles(&sim, ArticleKind::StandardCoinChanged);
    let places: Vec<_> = changes.iter().map(|a| (a.continent, a.nation)).collect();
    assert_eq!(places, [(0, Some(1)), (1, None)]);
    assert_saved_and_loaded(&sim);
}

#[test]
fn other_articles_name_no_nation() {
    let mut sim = first_month();
    for _ in 0..60 {
        sim.step().expect("step");
        for issue in sim.world().newspapers.issues.values() {
            for a in &issue.articles {
                assert!(a.nation.is_none() || a.kind >= ArticleKind::Debasement);
            }
        }
    }
}

#[test]
fn old_article_kinds_keep_their_numbers() {
    use ArticleKind::*;
    let kinds = [
        StateDecision,
        Contract,
        Bankruptcy,
        FraudDetected,
        OfficeRelease,
        Disclosure,
        RedFlag,
        FraudRumour,
        ContractBroken,
        Debasement,
        RecoinageStarted,
        RecoinageCompleted,
        StandardCoinChanged,
        EmergencyStarted,
        EmergencyEnded,
    ];
    for (number, kind) in kinds.into_iter().enumerate() {
        assert_eq!(kind as usize, number, "{kind:?}");
    }
}
