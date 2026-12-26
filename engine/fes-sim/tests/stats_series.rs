//! The statistics series and the published macro figures (plan of 2026-12-22).
use fes_core::testing::flat_free_data_dir as free_data_dir;
use fes_core::{Fx, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_save::{read_save, STATISTICS_SECTION_KEY};
use fes_sim::agents::{AgentTable, FinanceState, GroupTable};
use fes_sim::economy::MarketStore;
use fes_sim::stats::aggregate::Scope;
use fes_sim::stats::macro_accounts::money::QuantityCheck;
use fes_sim::stats::macro_accounts::{published, MacroFigures};
use fes_sim::stats::office::{office_table, Period, Table, TableView};
use fes_sim::stats::visibility::{can_receive_scope, EconomicActor};
use fes_sim::views::{macro_calendar, macro_period, macro_release, MacroStatus};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, SimulationBuilder};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(free_data_dir());
    (
        GameDatabase::load(&source).expect("database"),
        MapDef::load(&source).expect("map"),
    )
}

fn stepped(seed: u64, turns: usize) -> Simulation {
    let (db, map) = definitions();
    let mut sim = SimulationBuilder::new(db, map, seed)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build");
    for _ in 0..turns {
        sim.step().expect("step");
    }
    sim
}

fn statistics_section(save: &[u8]) -> Vec<u8> {
    let (_, sections) = read_save(save).expect("save");
    let section = sections
        .iter()
        .find(|s| s.key == STATISTICS_SECTION_KEY)
        .expect("the statistics section");
    assert_eq!(section.version, 27);
    section.bytes.to_vec()
}

/// Each series holds something after the run, so the two tests below compare more than defaults.
fn covers_every_series(sim: &Simulation) {
    let series = sim.world().stats_series();
    assert!(series
        .shares
        .index
        .iter()
        .all(|ring| ring.values.len() == 2));
    assert!(!series.shares.index.is_empty());
    assert!(series.rates.rate.values().any(|ring| ring.last() > Some(0)));
    assert_eq!(series.boundary.quarters.len(), 2);
    assert!(series.boundary.quarters.iter().all(|q| !q.rows.is_empty()));
    assert!(series.prices.weeks.contains(&30));
    assert!(series.demand.values().any(|row| row.quarters == 2));
    assert_eq!(series.idle.quarters.len(), 2);
    assert!(!series.idle.current.rows.is_empty());
}

#[test]
fn the_section_is_the_same_after_save_and_load() {
    let sim = stepped(1, 30);
    let saved = sim.save();
    let (db, map) = definitions();
    let loaded = Simulation::load(db, map, &saved).expect("load");
    assert_eq!(loaded.world().stats_series(), sim.world().stats_series());
    covers_every_series(&sim);
    assert!(loaded.save() == saved, "the save changed after a load");
}

#[test]
fn two_runs_of_one_seed_give_one_section() {
    let (a, b) = (stepped(1, 30), stepped(1, 30));
    assert!(statistics_section(&a.save()) == statistics_section(&b.save()));
    assert_eq!(a.world().stats_series(), b.world().stats_series());
}

#[test]
fn every_capacity_week_ran_or_has_one_reason() {
    let sim = stepped(1, 26);
    let quarters = &sim.world().stats_series().idle.quarters;
    assert_eq!(quarters.len(), 2);
    let (mut ran, mut idle) = (0, 0);
    for row in quarters.iter().flat_map(|quarter| quarter.rows.values()) {
        let idle_weeks: i64 = row.idle_weeks.iter().sum();
        assert_eq!(row.capacity_weeks, row.run_weeks + idle_weeks);
        ran += row.run_weeks;
        idle += idle_weeks;
    }
    assert!(ran > 0 && idle > 0, "{ran} run weeks, {idle} idle weeks");
}

/// The 13th step closes the first quarter; the office waits two weeks more.
const CLOSE: usize = 13;
const FIRST: Period = Period::Quarter(1, 1);

fn with_lag(lag: u32) -> Simulation {
    let (mut db, map) = definitions();
    db.config.statistics_publish_lag_weeks = lag;
    SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build")
}

fn step(sim: &mut Simulation, turns: usize) {
    for _ in 0..turns {
        sim.step().expect("step");
    }
}

fn reload(sim: &Simulation) -> Simulation {
    let (db, map) = definitions();
    Simulation::load(db, map, &sim.save()).expect("load")
}

fn all_scopes(sim: &Simulation) -> Vec<Scope> {
    let nodes = sim.context().services.get::<NodeTable>();
    let at = |level: WorldLevel| {
        let first = nodes.level_start(level);
        first..first + nodes.level_count(level)
    };
    std::iter::once(Scope::World)
        .chain((0..nodes.continent_count()).map(Scope::Continent))
        .chain(at(WorldLevel::Nation).map(Scope::Nation))
        .chain(at(WorldLevel::Region).map(Scope::Region))
        .collect()
}

/// The figures of every scope, in the order of `all_scopes`.
fn figures(sim: &Simulation, period: Period) -> Vec<Option<MacroFigures>> {
    let ctx = sim.context();
    let scopes = all_scopes(sim).into_iter();
    scopes
        .map(|scope| published(ctx, scope, period).cloned())
        .collect()
}

/// An actor that may read the scope's tables.
fn reader(sim: &Simulation, scope: Scope) -> Option<EconomicActor> {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let nations = 0..nodes.level_count(WorldLevel::Nation);
    let households = 0..nodes.count() as i32;
    let groups = 0..ctx.world.get::<GroupTable>().count() as i32;
    let merchants = 0..ctx.world.get::<AgentTable>().count() as i32;
    std::iter::once(EconomicActor::InternationalBank(0))
        .chain(nations.map(EconomicActor::Government))
        .chain(households.map(EconomicActor::Household))
        .chain(groups.map(EconomicActor::Group))
        .chain(merchants.map(EconomicActor::Merchant))
        .find(|&actor| can_receive_scope(&ctx.world, nodes, actor, scope))
}

#[test]
fn a_period_is_not_readable_before_the_lag() {
    let mut sim = with_lag(2);
    let readable = |sim: &Simulation| {
        let ctx = sim.context();
        let stats = FIRST.published(&ctx.world.stats_history, ctx.turn(), 2);
        let figures = published(ctx, Scope::World, FIRST);
        assert_eq!(stats.is_some(), figures.is_some(), "{}", ctx.turn());
        figures.is_some()
    };
    step(&mut sim, CLOSE);
    assert!(!readable(&sim));
    step(&mut sim, 1);
    assert!(!readable(&sim));
    step(&mut sim, 1);
    assert!(readable(&sim));
}

#[test]
fn lag_zero_is_readable_from_the_turn_after_the_close() {
    let mut sim = with_lag(0);
    step(&mut sim, CLOSE - 1);
    assert!(published(sim.context(), Scope::World, FIRST).is_none());
    step(&mut sim, 1);
    assert!(published(sim.context(), Scope::World, FIRST).is_some());
}

type RawLines = Vec<(&'static str, i128)>;

/// The coin lines of the view from the stored figures.
fn coin_lines(f: &MacroFigures) -> RawLines {
    let (made, earned, memo) = (&f.production, &f.income, &f.memo);
    vec![
        ("market_output", made.market_output),
        ("own_account_output", made.own_account),
        ("government_output", made.government),
        ("construction", made.construction),
        ("intermediate", made.intermediate),
        ("gdp", made.gdp()),
        ("wages", earned.wages),
        ("public_wages", earned.public_wages),
        ("wages_from_excess", memo.wages_from_excess),
        ("wages_to_towns", memo.wages_to_towns),
        ("wages_from_bonds", memo.wages_from_bonds),
        ("wages_for_roads", memo.wages_for_roads),
        ("construction_pay", earned.construction_pay),
        ("own_account_income", earned.own_account),
        ("dividends", earned.dividends),
        ("retained_and_margin", earned.retained_and_margin),
        ("product_subsidy", memo.product_subsidy),
        ("aid_subsidy", memo.aid_subsidy),
        ("subsidy_paid", memo.subsidy_paid),
        ("shipper_toll", memo.shipper_toll),
        ("road_toll", memo.road_toll),
        ("company_tax", memo.company_tax),
        ("tax_households", memo.tax_households),
        ("tax_merchants", memo.tax_merchants),
        ("tax_other", memo.tax_other),
        ("service_wages", memo.service_wages),
        ("company_dividends", memo.company_dividends),
        ("passed_on_dividends", memo.passed_on_dividends),
        ("transport_bought_in", memo.transport_bought_in),
    ]
}

fn money_lines(f: &MacroFigures) -> RawLines {
    let money = &f.money;
    let lines = [
        ("m0", money.m0_mean_q16),
        ("m1", Some(money.m1_mean_q16)),
        ("m2", Some(money.m2_mean_q16)),
        ("real_balances", money.real_balances_q16),
    ];
    let known = lines.into_iter();
    known
        .filter_map(|(key, value)| Some((key, value?)))
        .collect()
}

/// The other lines of the view with their units, in the raw form of the tables.
fn rate_lines(f: &MacroFigures) -> Vec<(&'static str, &'static str, i128)> {
    let raw = |figure: Option<Fx>| figure.map(|figure| i128::from(figure.raw()));
    let (money, rates, check) = (&f.money, f.rates.as_ref(), f.money.check.as_ref());
    let change = |of: fn(&QuantityCheck) -> Option<i64>| check.and_then(of).map(i128::from);
    let lines = [
        ("velocity", "ratio_q16", raw(money.velocity)),
        ("cambridge_k", "ratio_q16", raw(money.cambridge_k)),
        ("inflation", "permille", raw(rates.map(|r| r.inflation))),
        (
            "loan_nominal",
            "permille",
            raw(rates.map(|r| r.loan_nominal)),
        ),
        ("loan_real", "permille", raw(rates.map(|r| r.loan_real))),
        (
            "bond_nominal",
            "permille",
            raw(rates.and_then(|r| r.bond_nominal)),
        ),
        (
            "bond_real",
            "permille",
            raw(rates.and_then(|r| r.bond_real)),
        ),
        ("dln_money", "ratio_q16", change(|c| Some(c.dln_m))),
        ("dln_velocity", "ratio_q16", change(|c| Some(c.dln_v))),
        ("dln_real_gdp", "ratio_q16", change(|c| Some(c.dln_y))),
        (
            "dln_deflator",
            "ratio_q16",
            change(|c| Some(c.dln_p_deflator)),
        ),
        (
            "quantity_residual",
            "ratio_q16",
            change(|c| Some(c.residual_deflator)),
        ),
        ("dln_cpi", "ratio_q16", change(|c| c.dln_p_cpi)),
        (
            "quantity_residual_cpi",
            "ratio_q16",
            change(|c| c.residual_cpi),
        ),
    ];
    let known = lines.into_iter();
    known
        .filter_map(|(key, unit, value)| Some((key, unit, value?)))
        .collect()
}

type ShownLine = (&'static str, &'static str, i128);

/// What the view shows of the stored figures: whole coins and permille, halves up.
fn expected_view(f: &MacroFigures) -> Vec<ShownLine> {
    let mut stored: Vec<ShownLine> = Vec::new();
    let mut coins = coin_lines(f);
    let memo = coins.split_off(16);
    let as_coins = |lines: RawLines| lines.into_iter().map(|(key, v)| (key, "coins", v));
    stored.extend(as_coins(coins));
    if let Some(real) = f.real {
        stored.push(("real_gdp", "coins", real.gdp));
        let deflators = [
            ("goods_deflator", real.goods_deflator),
            ("gdp_deflator", real.deflator),
        ];
        stored.extend(deflators.map(|(key, v)| (key, "ratio_q16", i128::from(v.raw()))));
    }
    stored.extend(as_coins(memo));
    let units = [
        ("unpriced_output_units", f.memo.unpriced_output_units),
        ("unpriced_input_units", f.memo.unpriced_input_units),
    ];
    stored.extend(units.map(|(key, v)| (key, "units", i128::from(v))));
    stored.extend(as_coins(money_lines(f)));
    stored.extend(rate_lines(f));
    let shown = |(key, unit, v): ShownLine| match unit {
        "coins" => (key, unit, (v + 32_768) >> 16),
        "permille" => (key, unit, (v * 1000 + 32_768) >> 16),
        _ => (key, unit, v),
    };
    stored.into_iter().map(shown).collect()
}

/// Checks the view and both tables; gives the units the view showed.
fn check_release(sim: &Simulation, scope: Scope, period: Period) -> BTreeSet<&'static str> {
    let ctx = sim.context();
    let figures = published(ctx, scope, period).unwrap();
    let view = macro_release(ctx, scope, period).unwrap();
    let lines = view.lines.iter();
    let shown: Vec<ShownLine> = lines
        .map(|line| (line.key, line.unit, line.value.parse().unwrap()))
        .collect();
    assert_eq!(shown, expected_view(figures), "{scope:?}");
    let units = shown.iter().map(|line| line.1).collect();

    let Some(actor) = reader(sim, scope) else {
        assert!(matches!(scope, Scope::Continent(_)), "{scope:?}");
        return units;
    };
    let raw = |table| -> Vec<i128> {
        let table: TableView = office_table(ctx, actor, scope, period, table).unwrap();
        let rows = table.rows.into_iter();
        rows.map(|(_, values)| values[0]).collect()
    };
    let (gdp, money) = (raw(Table::Gdp), raw(Table::MoneyVelocity));
    let mut coins = coin_lines(figures);
    let memo = coins.split_off(16);
    let mut expected = coins;
    if let Some(real) = figures.real {
        expected.push(("real_gdp", real.gdp));
        expected.push(("goods_deflator", i128::from(real.goods_deflator.raw())));
        expected.push(("gdp_deflator", i128::from(real.deflator.raw())));
    }
    expected.extend(memo);
    let unpriced = [
        figures.memo.unpriced_output_units,
        figures.memo.unpriced_input_units,
    ];
    let expected = expected.into_iter().map(|(_, value)| value);
    let expected: Vec<_> = expected.chain(unpriced.map(i128::from)).collect();
    assert_eq!(gdp, expected, "{scope:?}");
    let stocks = money_lines(figures).into_iter().map(|(_, v)| v);
    let rates = rate_lines(figures).into_iter().map(|(.., v)| v);
    assert_eq!(money, stocks.chain(rates).collect::<Vec<_>>(), "{scope:?}");
    units
}

#[test]
fn the_view_and_the_table_show_what_was_published() {
    let mut sim = stepped(1, 28);
    for scope in all_scopes(&sim) {
        for period in [FIRST, Period::Quarter(1, 2)] {
            check_release(&sim, scope, period);
        }
    }
    step(&mut sim, 104);
    let period = Period::Quarter(3, 2);
    for scope in all_scopes(&sim) {
        check_release(&sim, scope, period);
    }
    // Every line there is has been shown.
    let figures = published(sim.context(), Scope::World, period).unwrap();
    assert_eq!(rate_lines(figures).len(), 14);
    assert_eq!(money_lines(figures).len(), 4);
    let units = check_release(&sim, Scope::World, period);
    let all = ["coins", "permille", "ratio_q16", "units"];
    assert_eq!(units, BTreeSet::from(all));
}

/// A nation of one empty region: no town, no market, no money and no output.
#[test]
fn a_nation_without_markets_has_figures_of_zero_and_no_ratio() {
    let (mut db, mut map) = definitions();
    db.config.statistics_publish_lag_weeks = 0;
    let like = |level| map.nodes.iter().find(|node| node.level == level).unwrap();
    let mut nation = like(WorldLevel::Nation).clone();
    let mut region = like(WorldLevel::Region).clone();
    nation.key = "waste".into();
    region.key = "waste_r1".into();
    region.parent_key = nation.key.clone();
    for node in [&mut nation, &mut region] {
        node.core_key.clear();
        node.population = 0;
    }
    map.nodes.extend([nation, region]);
    let build = SimulationBuilder::new(db, map, 1).with_default_modules();
    let mut sim = build.and_then(SimulationBuilder::build).expect("build");
    step(&mut sim, 105);
    let nodes = sim.context().services.get::<NodeTable>();
    let node = |key: &str| (0..nodes.count() as i32).find(|&n| nodes.key_of(n) == key);
    let (nation, region) = (node("waste").unwrap(), node("waste_r1").unwrap());
    let markets = &sim.world().get::<MarketStore>().market_cell_count;
    assert_eq!([nation, region].map(|node| markets[node as usize]), [0; 2]);
    for scope in [Scope::Nation(nation), Scope::Region(region)] {
        let period = Period::Quarter(2, 4);
        let figures = published(sim.context(), scope, period).unwrap();
        assert_eq!((figures.production.gdp(), figures.income.gdp()), (0, 0));
        assert_eq!((figures.real, figures.money.check), (None, None));
        let money = &figures.money;
        // Its wallet may hold coins, which then turn over zero times.
        let still = (money.m1_mean_q16 > 0).then_some(Fx::ZERO);
        assert_eq!((money.velocity, money.cambridge_k), (still, None));
        assert_eq!((money.m0_mean_q16, money.real_balances_q16), (None, None));
        assert!(macro_release(sim.context(), scope, period).is_some());
    }
    let government = nation - nodes.level_start(WorldLevel::Nation);
    let actor = EconomicActor::Government(government);
    let scope = Scope::Nation(nation);
    for table in [Table::Gdp, Table::MoneyVelocity] {
        assert!(office_table(sim.context(), actor, scope, Period::Year(2), table).is_some());
    }
}

fn period_of(year: i32, quarter: u8) -> Period {
    match quarter {
        0 => Period::Year(year),
        quarter => Period::Quarter(year, quarter),
    }
}

/// The week a period is told to come out is the first in which it does, and before it the view
/// gives the reason and nothing else.
#[test]
fn the_calendar_says_when_and_why() {
    use MacroStatus::{Compiling, NoFigures, Released, Running};
    let mut sim = with_lag(3);
    let mut told = std::collections::BTreeMap::new();
    for turn in 0..=69 {
        let ctx = sim.context();
        for row in macro_calendar(ctx, Scope::World) {
            let key = (row.year, row.quarter);
            let period = period_of(row.year, row.quarter);
            assert_eq!(macro_period(ctx, Scope::World, period), Some(row));
            let view = macro_release(ctx, Scope::World, period);
            assert_eq!(view.is_some(), row.status == Released, "{row:?} at {turn}");
            assert_eq!(view.map(|v| v.release_week), {
                (row.status == Released).then_some(row.release_week)
            });
            assert_eq!(turn >= row.release_week, row.status == Released);
            assert_eq!(turn < row.release_week - 3, row.status == Running);
            let first = *told.entry(key).or_insert(row.release_week);
            assert_eq!(first, row.release_week);
        }
        step(&mut sim, 1);
    }
    let weeks: Vec<_> = told.into_iter().collect();
    let expected = [
        ((1, 0), 55),
        ((1, 1), 16),
        ((1, 2), 29),
        ((1, 3), 42),
        ((1, 4), 55),
        ((2, 0), 107),
        ((2, 1), 68),
        ((2, 2), 81),
    ];
    assert_eq!(weeks, expected);
    // The office keeps four quarters, and nothing of a scope that does not exist.
    let ctx = sim.context();
    let status = |scope, period| macro_period(ctx, scope, period).unwrap().status;
    assert_eq!(status(Scope::World, FIRST), NoFigures);
    assert_eq!(status(Scope::Region(-1), Period::Year(1)), NoFigures);
    assert_eq!(macro_period(ctx, Scope::World, Period::Quarter(1, 5)), None);
    // What it lacks is not told before the release week.
    let mut early = with_lag(3);
    step(&mut early, CLOSE);
    let nowhere = macro_period(early.context(), Scope::Region(-1), FIRST);
    assert_eq!(nowhere.unwrap().status, Compiling);
}

#[test]
fn a_save_between_close_and_release_changes_nothing() {
    let mut sim = stepped(1, CLOSE);
    let mut loaded = reload(&sim);
    assert!(published(loaded.context(), Scope::World, FIRST).is_none());
    step(&mut sim, 2);
    step(&mut loaded, 2);
    let released = figures(&sim, FIRST);
    assert!(released[0].is_some());
    assert_eq!(figures(&loaded, FIRST), released);
}

#[test]
fn the_figures_are_in_the_save() {
    let sim = stepped(1, CLOSE + 2);
    let released = figures(&sim, FIRST);
    assert!(released.iter().all(Option::is_some));
    assert_eq!(figures(&reload(&sim), FIRST), released);
}

#[test]
fn the_year_is_the_sum_of_its_quarters_for_flow_lines() {
    let sim = stepped(1, 54);
    let flows = |f: &MacroFigures| {
        let (made, earned) = (&f.production, &f.income);
        [
            made.market_output,
            made.own_account,
            made.government,
            made.construction,
            made.intermediate,
            earned.wages,
            earned.dividends,
        ]
    };
    for scope in all_scopes(&sim) {
        let of = |period| flows(published(sim.context(), scope, period).unwrap());
        let quarters = [1, 2, 3, 4].map(|quarter| of(Period::Quarter(1, quarter)));
        let sum = std::array::from_fn(|i| quarters.iter().map(|q| q[i]).sum());
        assert_eq!(of(Period::Year(1)), sum, "{scope:?}");
    }
}

#[test]
fn the_published_income_lines_close_on_gdp_exactly() {
    let sim = reload(&stepped(1, 28));
    let income = [
        "임금",
        "공공 임금",
        "건설 보수",
        "자가 생산 소득",
        "배당",
        "유보 이익과 유통 마진 (맞춤 줄)",
    ];
    let mut read = 0;
    for scope in all_scopes(&sim) {
        let Some(actor) = reader(&sim, scope) else {
            continue;
        };
        for period in [FIRST, Period::Quarter(1, 2)] {
            let table = office_table(sim.context(), actor, scope, period, Table::Gdp).unwrap();
            let row = |label: &str| {
                let row = table.rows.iter().find(|(name, _)| name == label);
                row.expect("the row").1[0]
            };
            let sum: i128 = income.iter().map(|label| row(label)).sum();
            assert_eq!(sum, row("GDP(생산 측)"), "{scope:?}");
            read += 1;
        }
    }
    assert!(read > 4);
}

#[test]
fn the_figures_carry_the_rates_of_the_close() {
    let mut sim = with_lag(2);
    let finance = sim.context_mut().world.get_mut::<FinanceState>();
    finance.published_year = 0;
    step(&mut sim, CLOSE);
    let mut other = reload(&sim);
    let finance = other.context_mut().world.get_mut::<FinanceState>();
    for rate in &mut finance.loan_rate {
        *rate *= 2;
    }
    step(&mut sim, 2);
    step(&mut other, 2);
    let rates = |sim: &Simulation| -> Vec<_> {
        let released = figures(sim, FIRST).into_iter();
        released.map(|figures| figures.unwrap().rates).collect()
    };
    assert!(rates(&sim)[0].is_some());
    assert_eq!(rates(&sim), rates(&other));
}

/// Read while they are held: the store keeps the last four quarters.
fn five_quarters(workers: usize) -> Vec<Vec<Option<MacroFigures>>> {
    let mut sim = with_lag(0);
    sim.set_workers(workers);
    assert_eq!(sim.workers(), workers);
    step(&mut sim, 54);
    let first_year = [1, 2, 3, 4].map(|quarter| Period::Quarter(1, quarter));
    let mut all = first_year.map(|period| figures(&sim, period)).to_vec();
    all.push(figures(&sim, Period::Year(1)));
    step(&mut sim, 12);
    all.push(figures(&sim, Period::Quarter(2, 1)));
    assert!(all.iter().flatten().all(Option::is_some));
    all
}

#[test]
fn two_runs_of_one_seed_publish_the_same() {
    assert_eq!(five_quarters(2), five_quarters(2));
}

#[test]
fn figures_are_equal_with_one_and_four_workers() {
    assert_eq!(five_quarters(1), five_quarters(4));
}

fn rust_files(path: &Path, files: &mut Vec<PathBuf>) {
    if path.is_dir() {
        for entry in std::fs::read_dir(path).expect("folder") {
            rust_files(&entry.expect("entry").path(), files);
        }
    } else if path.extension().is_some_and(|extension| extension == "rs") {
        files.push(path.into());
    }
}

#[test]
fn no_float_in_the_new_statistics_code() {
    let stats = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/stats");
    for part in ["series", "macro_accounts"] {
        let mut files = Vec::new();
        rust_files(&stats.join(part), &mut files);
        assert!(!files.is_empty(), "{part}");
        files.push(stats.join(part).with_extension("rs"));
        for file in files {
            let source = std::fs::read_to_string(&file).expect("source");
            let mut words = source.split(|c: char| !c.is_alphanumeric() && c != '_');
            let float = words.find(|word| word.ends_with("f32") || word.ends_with("f64"));
            assert_eq!(float, None, "{}", file.display());
        }
    }
}
