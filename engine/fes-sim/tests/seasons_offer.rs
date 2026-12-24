//! Kept grain over whole turns: a year with and without the rule.
use crate::common;
use common::seasons::{build, seed_data, Farmland};
use fes_sim::economy::MarketStore;

/// The highest price of a year at the grain farms' shelves, in permille of the base price, and
/// the weeks a shelf stood empty.
fn grain_year(keep_permille: i32) -> (i32, usize) {
    let (mut db, map) = seed_data();
    db.config.seasons_keep_spoil_permille = keep_permille;
    let mut land = Farmland::of(build((db, map)).expect("start"), "grain_farm");
    let nodes: Vec<i32> = land
        .farms
        .clone()
        .iter()
        .map(|&f| land.table().node[f])
        .collect();
    let goods = &land.sim.context().services.database.goods;
    let grain: Vec<i32> = (0..goods.len() as i32)
        .filter(|&g| goods[g as usize].base_key == "grain")
        .collect();
    let markets = land.sim.world().get::<MarketStore>();
    let cells: Vec<usize> = nodes
        .iter()
        .flat_map(|&node| grain.iter().map(move |&good| (node as usize, good)))
        .filter_map(|(node, good)| markets.try_find_cell(node, good))
        .collect();
    let (mut highest, mut bare) = (0, 0);
    for _ in 0..56 {
        land.step(1);
        let markets = land.sim.world().get::<MarketStore>();
        let base = |c: usize| markets.good_base_price[markets.cell_good[c] as usize];
        let ratios = cells.iter().map(|&c| markets.price[c] * 1000 / base(c));
        highest = highest.max(ratios.max().expect("grain shelves"));
        bare += cells
            .iter()
            .filter(|&&c| markets.owned_units(c) == 0)
            .count();
    }
    (highest, bare)
}

/// The line also decides how much grain the shelves open with (Task 3).
#[test]
fn kept_grain_lasts_the_year() {
    let (kept, whole) = std::thread::scope(|s| {
        let whole = s.spawn(|| grain_year(0));
        (grain_year(5), whole.join().unwrap())
    });
    assert!(
        kept.0 < whole.0 && kept.1 < whole.1,
        "{kept:?} against {whole:?}"
    );
}

#[test]
fn kept_grain_stays_below_one_and_a_half_times_its_base_price() {
    let (highest, _) = grain_year(5);
    assert!(highest < 1500, "dearest {highest} permille");
}
