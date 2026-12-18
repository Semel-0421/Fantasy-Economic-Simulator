#[path = "common/future.rs"]
mod future;
use fes_core::testing::free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};
use fes_sim::{economy::HouseholdCash, Simulation, SimulationBuilder};
use future::same_future;

fn definitions(mode: i32) -> (GameDatabase, MapDef) {
    let src = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&src).unwrap();
    db.config.lod_mode = mode;
    (db, MapDef::load(&src).unwrap())
}

fn pair(mode: i32, cut: i32) -> (Simulation, Simulation) {
    let (db, map) = definitions(mode);
    let mut original = SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(original.turn(), 26);
    while original.turn() < cut {
        original.step().unwrap();
    }
    let (db, map) = definitions(mode);
    let copy = Simulation::load(db, map, &original.save()).unwrap();
    (original, copy)
}

fn check(cuts: &[i32], end: impl Fn(i32) -> i32) {
    for mode in [1, 2] {
        for &cut in cuts {
            let (mut original, mut copy) = pair(mode, cut);
            same_future(&mut original, &mut copy, end(cut) - cut)
                .unwrap_or_else(|d| panic!("mode {mode}, cut {cut}, {d:?}"));
        }
    }
}

#[test]
fn copies_made_in_mid_quarter_and_at_a_quarter_opening_match() {
    check(&[32, 39], |_| 59)
}

#[test]
#[ignore = "long gate: 52 weeks from four save points"]
fn copies_made_at_four_points_match_for_a_year() {
    check(&[32, 45, 51, 52], |cut| cut + 52)
}

#[test]
fn the_comparison_names_the_section_of_a_moved_coin() {
    for mode in [1, 2] {
        let (mut original, mut copy) = pair(mode, 32);
        let cash = &mut copy.context_mut().world.get_mut::<HouseholdCash>().cash;
        let source = cash.iter().position(|&x| x > 0).unwrap();
        let target = (source + 1) % cash.len();
        cash[source] -= 1;
        cash[target] += 1;
        let d = same_future(&mut original, &mut copy, 0).unwrap_err();
        assert_eq!(d.turn, 32);
        assert_eq!(d.what, "economy.household_cash");
    }
}
