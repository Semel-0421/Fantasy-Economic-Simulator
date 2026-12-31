use super::*;
use crate::stats::macro_accounts::gdp::{production, Boundary, Production};
use crate::stats::macro_accounts::real::{real, real_goods_output, Real, ReferencePrices};
use crate::stats::production_accounts::{Observation, ProductionPeriod};
use ProductionClass::{FacilityOutput, StoredInput, TransportOutput};

const HOME: Scope = Scope::Continent(0);
const ABROAD: Scope = Scope::Continent(1);

/// One observation: the continent, class, good, quantity and value.
type Row = (i32, ProductionClass, i32, i64, i64);

struct Table {
    sim: Simulation,
}

impl Table {
    fn new() -> Self {
        Self { sim: fixture() }
    }

    fn nodes(&self) -> &NodeTable {
        self.sim.context().services.get::<NodeTable>()
    }

    /// A period of the rows; `rates` are the first two currencies'.
    fn period(&self, rates: [i64; 2], rows: &[Row]) -> ProductionPeriod {
        let mut all = self
            .sim
            .world()
            .get::<CurrencyState>()
            .exchange_rate
            .clone();
        all[0] = Fx::from_int(rates[0]);
        all[1] = Fx::from_int(rates[1]);
        let mut period = ProductionPeriod::default();
        for &(continent, class, good, quantity, value) in rows {
            let node = self.sim.world().account_continent_node(continent);
            let event = if good < 0 {
                Observation::coins(class, value)
            } else {
                Observation::goods(class, good, quantity, Some(value))
            };
            period.record(self.nodes(), &all, node, 0, event);
        }
        period
    }

    fn real(
        &self,
        period: &ProductionPeriod,
        base: &ReferencePrices,
        scope: Scope,
    ) -> Option<Real> {
        let nodes = self.nodes();
        let nominal = production(period, &Boundary::default(), nodes, scope);
        real(period, &nominal, base, nodes, scope)
    }
}

fn close(left: Fx, right: f64) -> bool {
    (left.raw() - (right * 65536.0).round() as i64).abs() <= 1
}

#[test]
fn below_the_world_the_reference_year_shows_the_relative_price_level() {
    let table = Table::new();
    let rows = |times: i64| {
        table.period(
            [1, 1],
            &[
                (0, FacilityOutput, 0, 10, 60 * times),
                (1, FacilityOutput, 0, 10, 40 * times),
            ],
        )
    };
    let base = ReferencePrices::from_reference_year(&rows(1), table.nodes());
    assert_eq!(base.good_q16[&0], 5 << 16);
    for (times, home, abroad) in [(1, 1.2, 0.8), (2, 2.4, 1.6)] {
        let deflator = |scope| {
            let figures = table.real(&rows(times), &base, scope).unwrap();
            figures.goods_deflator
        };
        assert!(close(deflator(HOME), home));
        assert!(close(deflator(ABROAD), abroad));
        assert_eq!(deflator(Scope::World), Fx::from_int(times));
    }
}

/// Two goods, one used as an input, and transport.
fn mixed(quantity: i64, price: i64) -> Vec<Row> {
    vec![
        (0, FacilityOutput, 0, 10 * quantity, 70 * quantity * price),
        (0, FacilityOutput, 1, 4 * quantity, 12 * quantity * price),
        (0, StoredInput, 1, 3 * quantity, 9 * quantity * price),
        (0, TransportOutput, -1, 0, 5 * quantity * price),
    ]
}

#[test]
fn real_gdp_does_not_move_with_the_price_level() {
    let table = Table::new();
    let year = table.period([1, 1], &mixed(1, 1));
    let dear = table.period([1, 1], &mixed(1, 2));
    let base = ReferencePrices::from_reference_year(&year, table.nodes());
    for scope in [Scope::World, HOME] {
        let (then, now) = (
            table.real(&year, &base, scope),
            table.real(&dear, &base, scope),
        );
        let (then, now) = (then.unwrap(), now.unwrap());
        assert_eq!(then.gdp, now.gdp);
        assert!((2 * then.deflator.raw() - now.deflator.raw()).abs() <= 1);
        assert!((2 * then.goods_deflator.raw() - now.goods_deflator.raw()).abs() <= 1);
    }
}

#[test]
fn twice_the_quantities_double_real_gdp() {
    let table = Table::new();
    let year = table.period([1, 1], &mixed(1, 1));
    let more = table.period([1, 1], &mixed(2, 1));
    let base = ReferencePrices::from_reference_year(&year, table.nodes());
    let then = table.real(&year, &base, HOME).unwrap();
    let now = table.real(&more, &base, HOME).unwrap();
    assert_eq!(now.gdp, 2 * then.gdp);
    assert_eq!(now.deflator, then.deflator);
}

#[test]
fn real_output_joins_too() {
    let table = Table::new();
    let nodes = table.nodes();
    let year = |year, rows: &[Row]| ProductionPeriod {
        year,
        ..table.period([1, 1], rows)
    };
    let base = year(2, &[(0, FacilityOutput, 0, 10, 100)]);
    let first = ReferencePrices::from_reference_year(&base, nodes);
    let join = year(
        4,
        &[
            (0, FacilityOutput, 0, 10, 200),
            (0, FacilityOutput, 1, 10, 100),
            (1, FacilityOutput, 1, 10, 100),
        ],
    );
    let linked = ReferencePrices::linked(&join, &Boundary::default(), nodes, &first);
    let gdp = |period: &ProductionPeriod, prices: &ReferencePrices| {
        table.real(period, prices, HOME).unwrap().gdp
    };
    assert_eq!(gdp(&join, &first), 150 << 16);
    assert_eq!(gdp(&join, &linked), gdp(&join, &first));
    assert!(!linked.link.contains_key(&ABROAD));
    assert_eq!(table.real(&join, &linked, ABROAD).unwrap().gdp, 100 << 16);

    // Twice as much of the new good at half the price, then another change of base.
    let output = |number, factor: i64, a: i64, b: i64| {
        let goods = [
            (0, FacilityOutput, 0, 10 * factor, a * factor),
            (0, FacilityOutput, 1, 20 * factor, b * factor),
        ];
        year(number, &goods)
    };
    let later = output(5, 1, 200, 100);
    let next = output(6, 1, 300, 300);
    let last = ReferencePrices::linked(&next, &Boundary::default(), nodes, &linked);
    let series = crate::stats::series::StatsSeries {
        references: vec![first, linked, last],
        ..Default::default()
    };
    let prices = |year| series.reference_for(year).unwrap();
    assert_eq!([4, 5, 6, 7].map(|y| prices(y).year), [2, 4, 4, 6]);
    assert_eq!(gdp(&later, prices(5)), 200 << 16);
    assert_eq!(gdp(&next, prices(6)), gdp(&next, prices(7)));
    for factor in 1..=4 {
        let more = output(7, factor, 300, 300);
        let real = table.real(&more, prices(7), HOME).unwrap();
        assert_eq!(real.gdp, i128::from(factor) * (200 << 16));
        assert_eq!(real.deflator, Fx::from_int(3));
    }
}

#[test]
fn an_exchange_rate_moves_no_real_line_below_the_world() {
    let table = Table::new();
    let goods = (0, FacilityOutput, 0, 10, 50);
    let year = table.period([2, 1], &[goods]);
    let base = ReferencePrices::from_reference_year(&year, table.nodes());
    let later = table.period([3, 1], &[goods, (0, TransportOutput, -1, 0, 20)]);
    let figures = table.real(&later, &base, HOME).unwrap();
    assert_eq!(figures.goods_deflator, Fx::ONE);
    assert_eq!(figures.deflator, Fx::ONE);
    assert_eq!(figures.gdp, 70 << 16);
}

#[test]
fn a_service_line_is_deflated_by_the_gross_goods_deflator() {
    let table = Table::new();
    let year = table.period([1, 1], &[(0, FacilityOutput, 0, 10, 100)]);
    let base = ReferencePrices::from_reference_year(&year, table.nodes());
    let rows = [
        (0, FacilityOutput, 0, 10, 200),
        (0, TransportOutput, -1, 0, 50),
    ];
    let figures = table
        .real(&table.period([1, 1], &rows), &base, HOME)
        .unwrap();
    assert_eq!(figures.gdp, (100 + 25) << 16);
}

#[test]
fn an_empty_scope_and_a_scope_without_a_rate_have_no_real_figure() {
    let table = Table::new();
    let home = [(0, FacilityOutput, 0, 10, 100)];
    let year = table.period([1, 1], &home);
    let base = ReferencePrices::from_reference_year(&year, table.nodes());
    assert_eq!(base.rate[1], 0);
    let both = table.period([1, 1], &[home[0], (1, FacilityOutput, 0, 10, 100)]);
    assert!(table.real(&both, &base, HOME).is_some());
    assert_eq!(table.real(&both, &base, ABROAD), None);
    assert_eq!(table.real(&ProductionPeriod::default(), &base, HOME), None);
    assert_eq!(table.real(&year, &ReferencePrices::default(), HOME), None);
}

#[test]
fn a_deflator_of_zero_gives_no_real_figure() {
    let table = Table::new();
    let year = table.period([1, 1], &[(0, FacilityOutput, 0, 1, 100_000)]);
    let base = ReferencePrices::from_reference_year(&year, table.nodes());
    for value in [0, 1] {
        let period = table.period([1, 1], &[(0, FacilityOutput, 0, 10, value)]);
        assert_eq!(table.real(&period, &base, HOME), None);
        assert_eq!(table.real(&period, &base, Scope::World), None);
    }
}

#[test]
fn a_good_without_a_reference_price_is_deflated_not_dropped() {
    let table = Table::new();
    let year = table.period([1, 1], &[(0, FacilityOutput, 0, 10, 100)]);
    let base = ReferencePrices::from_reference_year(&year, table.nodes());
    let rows = [
        (0, FacilityOutput, 0, 10, 200),
        (0, FacilityOutput, 1, 7, 60),
    ];
    let figures = table
        .real(&table.period([1, 1], &rows), &base, HOME)
        .unwrap();
    assert_eq!(figures.gdp, (100 + 30) << 16);
}

#[test]
fn world_real_goods_output_is_the_sum_of_the_continents() {
    let table = Table::new();
    let continents = table.nodes().continent_count();
    let rows: Vec<Row> = (0..continents)
        .map(|c| {
            (
                c,
                FacilityOutput,
                0,
                7 + i64::from(c),
                31 + 5 * i64::from(c),
            )
        })
        .collect();
    let period = table.period([3, 2], &rows);
    let base = ReferencePrices::from_reference_year(&period, table.nodes());
    let goods = |scope| {
        real_goods_output(&period, &base, table.nodes(), scope)
            .unwrap()
            .1
    };
    let one = i128::from(Fx::ONE_RAW);
    let rate = |c: i32| i128::from(base.rate[c as usize]);
    let sum: i128 = (0..continents)
        .map(|c| goods(Scope::Continent(c)) * rate(c))
        .sum::<i128>()
        / one;
    let bound: i128 = (0..continents).map(|c| rate(c) / one + 1).sum();
    let short = goods(Scope::World) - sum;
    assert!((0..bound).contains(&short), "{short} of {bound}");
}

/// The world's real figures of the newest quarter, or of the newest year.
fn newest(sim: &Simulation, annual: bool) -> Option<Real> {
    let world = sim.world();
    let (made, paid) = (&world.production_evidence, &world.stats_series.boundary);
    let (period, boundary) = if annual {
        (made.yearly.back()?, paid.yearly.back()?)
    } else {
        (made.quarters.back()?, paid.quarters.back()?)
    };
    let nodes = sim.context().services.get::<NodeTable>();
    let nominal: Production = production(period, boundary, nodes, Scope::World);
    let base = world.stats_series.reference_for(period.year)?;
    real(period, &nominal, base, nodes, Scope::World)
}

#[test]
fn real_figures_begin_exactly_when_the_prices_are_set() {
    let mut sim = fixture();
    for quarter in 1..=12 {
        for _ in 0..13 {
            sim.step().unwrap();
        }
        assert_eq!(newest(&sim, false).is_some(), quarter >= 8, "{quarter}");
        if quarter % 4 == 0 {
            assert_eq!(newest(&sim, true).is_some(), quarter >= 8, "{quarter}");
        }
    }
}

/// Year 2 at its own prices: each unit loses less than one raw unit to the truncated price.
#[test]
fn the_reference_year_revalues_to_itself() {
    let mut sim = fixture();
    for _ in 0..104 {
        sim.step().unwrap();
    }
    let world = sim.world();
    let nodes = sim.context().services.get::<NodeTable>();
    let year = world.production_evidence.yearly.back().unwrap();
    let base = world.stats_series.reference_for(year.year).unwrap();
    let (nominal, real) = real_goods_output(year, base, nodes, Scope::World).unwrap();
    let outputs = [FacilityOutput, ProductionClass::HomeOutput];
    let rows = year.rows_in(nodes, Scope::World);
    let quantity: i64 = rows
        .filter(|((_, _, good, class), _)| {
            outputs.contains(class) && base.good_q16.contains_key(good)
        })
        .map(|(_, row)| row.quantity - row.unpriced_quantity)
        .sum();
    assert!(quantity > 0);
    assert!((0..i128::from(quantity)).contains(&(nominal - real)));
}

/// A world that starts in the last quarter of year 2 never saw the year.
#[test]
fn an_incomplete_reference_year_sets_no_prices() {
    let mut sim = fixture();
    sim.context_mut().clock_mut().turn = 91;
    for _ in 0..13 {
        sim.step().unwrap();
    }
    let world = sim.world();
    let year = world.production_evidence.yearly.back().unwrap();
    assert_eq!((year.year, year.weeks), (2, 13));
    assert!(world.stats_series.references.is_empty());
}

/// Values that only a changed save holds: a sum past `i128`, then a figure past the bound.
#[test]
fn real_gdp_past_the_bound_is_absent() {
    let table = Table::new();
    let cases = [(1 << 47, i64::MAX, 1 << 17), (2, 1 << 15, 1 << 96)];
    for (quantity, price, government) in cases {
        let base = ReferencePrices {
            good_q16: [(0, price)].into(),
            rate: vec![1; table.nodes().continent_count() as usize],
            ..Default::default()
        };
        let mut period = table.period([1, 1], &[(0, FacilityOutput, 0, quantity, 1)]);
        let mut rows = period.totals.values_mut();
        rows.next().unwrap().reference_q16 = 1;
        let nominal = Production {
            market_output: 1,
            government,
            ..Default::default()
        };
        let real = real(&period, &nominal, &base, table.nodes(), Scope::World);
        assert_eq!(real, None, "{government}");
    }
}
