//! Whole-world checks for the splendour switches, pace and yearly voice.
use std::sync::Arc;

use crate::common::land::LandMap;
use fes_sim::agents::policy::PolicyState;
use fes_sim::agents::policy_system::PolicySystem;
use fes_sim::agents::splendour::{Row, Splendour};
use fes_sim::agents::{GroupTable, NobleState};
use fes_sim::clock::WEEKS_PER_YEAR;
use fes_sim::economy::{CurrencyState, HouseholdCash, MarketStore};
use fes_sim::testing::run_alone;
use fes_sim::Simulation;

fn rows(books: &Splendour) -> impl Iterator<Item = &Row> {
    books
        .houses
        .iter()
        .chain(&books.places)
        .chain(&books.owners)
        .chain(&books.player)
}

fn disabled(figure: i64) -> Simulation {
    let switches = [
        "world.sized_start,1",
        "splendour.race_permille,0",
        "splendour.owner_permille,0",
        "splendour.voice_permille,0",
    ];
    let mut sim = LandMap::new(&switches).build();
    let books = sim.context_mut().world.get_mut::<Splendour>();
    assert!(!books.houses.is_empty());
    let all = books
        .houses
        .iter_mut()
        .chain(&mut books.places)
        .chain(&mut books.owners)
        .chain(&mut books.player);
    for row in all {
        *row = Row {
            used: figure,
            lasting: figure,
            sum: figure,
            quarters: [figure; 4],
            ..Row::default()
        };
    }
    sim
}

fn same_economy(quiet: &Simulation, loud: &Simulation, turn: i32) {
    let (a, b) = (quiet.world(), loud.world());
    assert!(
        a.journal.records() == b.journal.records(),
        "coin transfers differ in turn {turn}"
    );
    assert!(
        a.journal.goods() == b.journal.goods(),
        "goods transfers differ in turn {turn}"
    );
    assert_eq!(
        a.get::<CurrencyState>(),
        b.get::<CurrencyState>(),
        "turn {turn}"
    );
    assert_eq!(
        a.get::<HouseholdCash>().cash,
        b.get::<HouseholdCash>().cash,
        "turn {turn}"
    );
    assert_eq!(
        a.get::<NobleState>().cash,
        b.get::<NobleState>().cash,
        "turn {turn}"
    );
    assert_eq!(
        a.get::<GroupTable>().cash,
        b.get::<GroupTable>().cash,
        "turn {turn}"
    );
    assert_eq!(
        a.get::<MarketStore>().price,
        b.get::<MarketStore>().price,
        "turn {turn}"
    );
    assert_eq!(
        a.get::<PolicyState>(),
        b.get::<PolicyState>(),
        "turn {turn}"
    );
    assert!(
        rows(b.get::<Splendour>()).all(|row| row.pace == 1_000),
        "turn {turn}"
    );
}

#[test]
fn with_all_switches_off_nothing_reads_the_figure() {
    let [mut quiet, mut loud] = [0, 1_000_000_000].map(disabled);

    let mut traded = false;
    for turn in 0..=WEEKS_PER_YEAR {
        assert_eq!(quiet.step().unwrap().turn, turn);
        assert_eq!(loud.step().unwrap().turn, turn);
        same_economy(&quiet, &loud, turn);
        traded |= !quiet.world().journal.goods().is_empty();
    }

    assert!(traded, "the world traded during the comparison");
    assert!(
        quiet
            .world()
            .get::<PolicyState>()
            .last_influence
            .iter()
            .any(|&v| v > 0),
        "the yearly review ran"
    );
    assert_ne!(
        quiet.world().get::<Splendour>(),
        loud.world().get::<Splendour>()
    );
}

pub(super) fn check_week(sim: &Simulation) {
    for (index, row) in rows(sim.world().get::<Splendour>()).enumerate() {
        assert!(
            (1_000..=2_000).contains(&row.pace),
            "after {} weeks, row {index} has pace {}",
            sim.turn(),
            row.pace
        );
    }

    if sim.turn() == WEEKS_PER_YEAR {
        parts_never_exceed_the_pot(sim);
    }
}

fn parts_never_exceed_the_pot(sim: &Simulation) {
    let services = &sim.context().services;
    let rules = &services.database.config;
    let voice = rules.splendour.voice_permille;
    let king = i128::from(rules.dispositions.weight_permille);

    // Turn 52 is next. Replay the policy step from one snapshot so both reviews weigh the same world.
    let save = sim.save();
    let [without, with] = [0, voice].map(|permille| {
        let mut copy =
            Simulation::load((*services.database).clone(), (*services.map).clone(), &save)
                .expect("load the world before the yearly review");
        let ctx = copy.context_mut();
        Arc::make_mut(&mut ctx.services.database)
            .config
            .splendour
            .voice_permille = permille;
        run_alone(&mut PolicySystem, ctx).expect("review the world's first year");
        copy.world().get::<PolicyState>().last_influence.clone()
    });

    // The king adds floor(weight * total / 1000) after the pot has been shared out.
    let before_king = |total| {
        let total = i128::from(total);
        let divisor = 1_000 + king;
        let base = (1_000 * total + divisor - 1) / divisor;
        assert_eq!(base + base * king / 1_000, total);
        base
    };
    let mut allocated = false;
    let nations = sim.world().get::<PolicyState>().nation_count;
    assert_eq!(without.len(), nations);
    assert_eq!(with.len(), nations);
    for (nation, (without, with)) in without.into_iter().zip(with).enumerate() {
        let base = before_king(without);
        let parts = before_king(with) - base;
        let pot = base * i128::from(voice) / 1_000;
        assert!(
            (0..=pot).contains(&parts),
            "nation {nation}: parts {parts}, pot {pot}"
        );
        allocated |= parts > 0;
    }
    assert!(
        allocated,
        "the annual review actually allocated some splendour voice"
    );
}
