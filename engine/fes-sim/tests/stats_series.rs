//! The statistics series and the published macro figures (plan of 2026-12-22).
use fes_core::testing::flat_free_data_dir as free_data_dir;
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_save::{read_save, STATISTICS_SECTION_KEY};
use fes_sim::agents::{AgentTable, FinanceState, GroupTable};
use fes_sim::stats::aggregate::Scope;
use fes_sim::stats::macro_accounts::{published, MacroFigures};
use fes_sim::stats::office::{office_table, Period, Table, TableView};
use fes_sim::stats::visibility::{can_receive_scope, EconomicActor};
use fes_sim::views::macro_release;
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, SimulationBuilder};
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
    assert_eq!(section.version, 25);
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
        assert!(row.made_units <= row.capacity_units || row.run_weeks > 0);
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

fn check_release(sim: &Simulation, scope: Scope, period: Period) {
    let ctx = sim.context();
    let figures = published(ctx, scope, period).unwrap();
    let view = macro_release(ctx, scope, period).unwrap();
    let shown = view.lines.iter().filter(|line| line.unit == "coins");
    let shown: Vec<_> = shown
        .map(|line| (line.key, line.value.parse::<i128>().unwrap()))
        .collect();
    let mut stored = coin_lines(figures);
    stored.extend(figures.real.map(|real| ("real_gdp", real.gdp)));
    stored.extend(money_lines(figures));
    let rounded = stored.iter().map(|&(key, v)| (key, (v + 32768) >> 16));
    assert_eq!(shown, rounded.collect::<Vec<_>>(), "{scope:?}");

    let Some(actor) = reader(sim, scope) else {
        assert!(matches!(scope, Scope::Continent(_)), "{scope:?}");
        return;
    };
    let table = |table| office_table(ctx, actor, scope, period, table).unwrap();
    let raw = |table: TableView| -> Vec<i128> {
        table
            .rows
            .into_iter()
            .map(|(_, values)| values[0])
            .collect()
    };
    let (gdp, money) = (raw(table(Table::Gdp)), raw(table(Table::MoneyVelocity)));
    let mut coins = coin_lines(figures);
    let memo = coins.split_off(16);
    let mut expected = coins;
    if let Some(real) = figures.real {
        expected.push(("real_gdp", real.gdp));
        expected.push(("goods_deflator", i128::from(real.goods_deflator.raw())));
        expected.push(("gdp_deflator", i128::from(real.deflator.raw())));
    }
    expected.extend(memo);
    let units = [
        figures.memo.unpriced_output_units,
        figures.memo.unpriced_input_units,
    ];
    let expected = expected.into_iter().map(|(_, value)| value);
    let expected: Vec<_> = expected.chain(units.map(i128::from)).collect();
    assert_eq!(gdp, expected, "{scope:?}");
    let stocks: Vec<_> = money_lines(figures).into_iter().map(|(_, v)| v).collect();
    assert_eq!(money[..stocks.len()], stocks, "{scope:?}");
}

#[test]
fn the_view_and_the_table_show_what_was_published() {
    let sim = stepped(1, 28);
    for scope in all_scopes(&sim) {
        for period in [FIRST, Period::Quarter(1, 2)] {
            check_release(&sim, scope, period);
        }
    }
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
