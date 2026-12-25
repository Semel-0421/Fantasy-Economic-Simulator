//! The three ways against all ways of small random grounds, and the rule of the recommendation.
use super::*;
use fes_core::det::det_hash;
use fes_core::DetRandom;

const PLACES: usize = 7;

/// Steps between places 0 to 6; the last is the end.
struct Sketch(Vec<Vec<(usize, WaySum)>>);

impl Ground for Sketch {
    type Place = usize;

    fn steps(&mut self, from: usize) -> Vec<(usize, WaySum)> {
        self.0[from].clone()
    }

    fn is_end(&self, place: usize) -> bool {
        place == PLACES - 1
    }
}

fn step(time: i64, charge: i64, danger: i64, coins: i64) -> WaySum {
    WaySum {
        cost: WayCost::open(time, charge),
        danger: Fx::from_raw(danger),
        coins,
    }
}

impl Sketch {
    /// Few and coarse values, so that ways are often equal by one criterion.
    fn random(seed: u64) -> Self {
        let mut rng = DetRandom::for_key(seed, 0, det_hash::of("tests.ways"), 0, 0);
        let mut steps = vec![Vec::new(); PLACES];
        for (from, steps) in steps.iter_mut().enumerate() {
            for to in (0..PLACES).filter(|&to| to != from) {
                if rng.next_int(2) == 0 {
                    let time = i64::from(1 + rng.next_int(3)) * 250;
                    let charge = i64::from(1 + rng.next_int(6)) * 400;
                    let danger = i64::from(rng.next_int(3));
                    let coins = i64::from(rng.next_int(4).max(1) - 1) * 3;
                    steps.push((to, step(time, charge, danger, coins)));
                }
            }
        }
        Self(steps)
    }

    /// The sums of all ways to the end that meet no place twice.
    fn all(&self, way: &mut Vec<usize>, sum: WaySum, found: &mut Vec<WaySum>) {
        let at = way[way.len() - 1];
        if self.is_end(at) {
            found.push(sum);
            return;
        }
        for &(to, step) in &self.0[at] {
            if !way.contains(&to) {
                way.push(to);
                self.all(way, sum.and(step), found);
                way.pop();
            }
        }
    }

    fn sum_of(&self, way: &[usize]) -> WaySum {
        way.windows(2).fold(WaySum::default(), |sum, pair| {
            let step = self.0[pair[0]].iter().find(|(to, _)| *to == pair[1]);
            sum.and(step.expect("a step of the ground").1)
        })
    }
}

#[test]
fn each_way_is_the_best_of_all_ways() {
    use Criterion::{Cost, Safety, Time};
    let orders = [
        [Cost, Time, Safety],
        [Safety, Cost, Time],
        [Time, Safety, Cost],
    ];
    let mut met = 0;
    for seed in 0..300 {
        let mut ground = Sketch::random(seed);
        let mut all = Vec::new();
        ground.all(&mut vec![0], WaySum::default(), &mut all);
        for (order, first) in orders.iter().flat_map(|&o| Criterion::ALL.map(|c| (o, c))) {
            for units in [0, 1, 7] {
                let search = WaySearch::by(first, order, units);
                let best = all.iter().map(|sum| search.rank(sum)).min();
                let found = search.best(&mut ground, 0);
                let found = found.map(|way| search.rank(&ground.sum_of(&way)));
                assert_eq!(
                    found, best,
                    "seed {seed}, {first:?} in {order:?}, {units} units"
                );
            }
        }
        met += usize::from(all.len() > 1);
    }
    assert!(met > 200, "the grounds have ways to choose from");
}

#[test]
fn the_leading_criterion_keeps_the_order_of_the_others() {
    use Criterion::{Cost, Safety, Time};
    assert_eq!(Time.leading([Safety, Cost, Time]), [Time, Safety, Cost]);
    assert_eq!(Cost.leading(Criterion::ALL), Criterion::ALL);
}

fn marks(price: i64, weeks: i32, danger_permille: i64) -> WayMarks {
    WayMarks {
        price,
        weeks,
        danger: Fx::from_permille(danger_permille),
    }
}

#[test]
fn the_order_of_the_criteria_picks_the_way() {
    use Criterion::{Cost, Safety, Time};
    let tolerance = Tolerance {
        price_permille: 50,
        danger: Fx::from_permille(10),
    };
    let pick = |ways: &[WayMarks], order| recommend(ways, order, tolerance);
    let apart = [marks(100, 4, 300), marks(200, 2, 200), marks(300, 6, 50)];
    assert_eq!(pick(&apart, [Cost, Time, Safety]), Some(0));
    assert_eq!(pick(&apart, [Time, Cost, Safety]), Some(1));
    assert_eq!(pick(&apart, [Safety, Cost, Time]), Some(2));
    // 105 is within 5% of 100 and faster; 106 is not.
    assert_eq!(
        pick(&[marks(100, 4, 0), marks(105, 3, 0)], Criterion::ALL),
        Some(1)
    );
    assert_eq!(
        pick(&[marks(100, 4, 0), marks(106, 3, 0)], Criterion::ALL),
        Some(0)
    );
    // Whole weeks have no tolerance; 10 permille points of danger are equal, 11 are not.
    let safer = |danger| [marks(100, 4, danger), marks(100, 5, 0), marks(104, 4, 0)];
    assert_eq!(pick(&safer(10), Criterion::ALL), Some(0));
    assert_eq!(pick(&safer(11), Criterion::ALL), Some(2));
    // The best is asked anew among those left: the cheap way is out before cost is asked.
    assert_eq!(
        pick(
            &[marks(10, 9, 0), marks(100, 1, 0), marks(104, 1, 0)],
            [Time, Cost, Safety]
        ),
        Some(1)
    );
    assert_eq!(pick(&[], Criterion::ALL), None);
}
