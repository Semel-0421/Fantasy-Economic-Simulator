use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use fes_data::{database::GameDatabase, DataSource, FileDataSource, SimulationConfig};

use crate::{
    actuals::Actuals,
    as_float,
    compare::{compare, AidRow, Comparison, Inputs, Row},
    leontief::{break_even, cost_price, margins, turnover_multiplier},
    money::{mint_path, price_level_ceiling, MintRules},
    price_rules::{
        adjustment_rate, floor_ratio, half_life_weeks, mean_gap, remaining_gap, resting_price,
        runaway_pressure, PriceRules,
    },
    technology::Technology,
    viability::viability,
    ForecastError,
};

pub struct CheckOptions {
    pub data: PathBuf,
    pub era: Option<u8>,
    pub csv: Option<PathBuf>,
}

pub struct CheckOutcome {
    pub text: String,
    pub csv: String,
    pub viable: bool,
    pub warnings: usize,
}

pub fn check(options: &CheckOptions) -> Result<CheckOutcome, ForecastError> {
    let source = data_source(&options.data)?;
    let eras = match options.era {
        Some(era @ 1..=4) => era..=era,
        Some(era) => {
            return Err(path_error(
                &options.data,
                format!("eras.csv: era {era} is outside 1 to 4"),
            ))
        }
        None => 1..=4,
    };

    let mut out = CheckOutcome {
        text: "Production chains (including recipe aids)\n".into(),
        csv: "section,era,key,year,value_a,value_b,value_c,flag\n".into(),
        viable: true,
        warnings: 0,
    };
    let mut turnover = String::new();
    let mut aid = String::new();
    let mut aid_csv = String::new();
    let mut fresh = String::new();
    let mut fresh_csv = String::new();
    let mut config = SimulationConfig::default();
    for era in eras {
        let db = load_database(&source, &options.data, Some(era))?;
        report_era(&mut out, &mut turnover, &db)?;
        crate::aid_choice::report(&mut aid, &mut aid_csv, &db, &db.config);
        crate::fresh_share::report(&mut fresh, &mut fresh_csv, &db);
        config = db.config;
    }
    report_prices(&mut out, &config);
    report_adjustment(&mut out, &config);
    out.text
        .push_str("\nTurnover multiplier at base demand and prices\n");
    out.text.push_str(&turnover);
    report_money(&mut out, &config);
    out.text.push_str(
        "\nAid choice (aid redesign placeholders: grade-up 20%, owners 50% calculating, 30% customary, 20% frugal, subsidy 50%)\n",
    );
    out.text.push_str(&aid);
    out.csv.push_str(&aid_csv);
    report_seasons(&mut out, &fresh, &fresh_csv);

    write_csv(options.csv.as_deref(), &out.csv)?;
    Ok(out)
}

/// Checks of the seasons, manor and patronage spec (F12, F15).
fn report_seasons(out: &mut CheckOutcome, fresh: &str, fresh_csv: &str) {
    out.text.push_str(
        "\nFresh and preserved food (seasons spec placeholders: households leave fresh food between 1.0 and 1.5 times the preserved price ratio)\n",
    );
    out.text.push_str(fresh);
    out.csv.push_str(fresh_csv);
    out.text
        .push_str("\nStanding and privileges (seasons spec placeholders)\n");
    let mut csv = String::new();
    crate::standing::report(&mut out.text, &mut csv);
    out.csv.push_str(&csv);
}

fn data_source(path: &Path) -> Result<FileDataSource, ForecastError> {
    let source = FileDataSource::new(path.to_owned());
    for file in [
        "goods.csv",
        "recipes.csv",
        "facilities.csv",
        "config.csv",
        "eras.csv",
    ] {
        if !source.exists(file) {
            return Err(path_error(
                path,
                format!("required data file '{file}' is missing"),
            ));
        }
    }
    Ok(source)
}

fn path_error(path: &Path, error: impl std::fmt::Display) -> ForecastError {
    ForecastError::Data(format!("{}: {error}", path.display()))
}

fn load_database(
    source: &FileDataSource,
    path: &Path,
    era: Option<u8>,
) -> Result<GameDatabase, ForecastError> {
    let loaded = match era {
        Some(era) => GameDatabase::load_at_era(source, era),
        None => GameDatabase::load(source),
    };
    loaded.map_err(|err| path_error(path, err))
}

fn write_csv(path: Option<&Path>, csv: &str) -> Result<(), ForecastError> {
    if let Some(path) = path {
        fs::write(path, csv).map_err(|err| path_error(path, err))?;
    }
    Ok(())
}

fn base_demand(db: &GameDatabase) -> Vec<f64> {
    let mut demand = vec![0.0; db.base_good_count()];
    for good in &db.goods {
        demand[good.id.base_index() as usize] += f64::from(good.base_demand);
    }
    demand
}

fn report_era(
    out: &mut CheckOutcome,
    turnover: &mut String,
    db: &GameDatabase,
) -> Result<(), ForecastError> {
    let era = db.era();
    let technology = Technology::from_database(db, true)?;
    let coefficients = technology.coefficients();
    let v = viability(&coefficients.a);
    let previous_warnings = out.warnings;
    let radius = v.radius;
    let flag = if v.viable { "" } else { "error" };
    writeln!(out.csv, "viability,{era},chain,,{radius},,,{flag}").unwrap();

    if v.viable {
        match cost_price(&coefficients, &technology.base_price) {
            Ok(cost) => report_costs(out, &technology, &cost, era),
            Err(err) => {
                writeln!(out.text, "WARN era {era}: cost prices unavailable ({err})").unwrap();
                out.warnings += 1;
            }
        }
        let demand = base_demand(db);
        match turnover_multiplier(&coefficients.a, &demand, &technology.base_price) {
            Ok(multiplier) => writeln!(turnover, "era {era}: {multiplier:.4}x").unwrap(),
            Err(err) => {
                writeln!(turnover, "WARN era {era}: turnover unavailable ({err})").unwrap();
                out.warnings += 1;
            }
        }
    } else {
        out.viable = false;
        let goods: Vec<_> = v
            .heaviest
            .iter()
            .map(|&i| technology.goods[i].as_str())
            .collect();
        writeln!(
            out.text,
            "ERROR era {era}: unsustainable chain (radius {radius:.6}, heaviest goods: {})",
            goods.join(", ")
        )
        .unwrap();
        writeln!(
            out.text,
            "era {era}: L2 and L3 skipped because the production chain is unsustainable"
        )
        .unwrap();
    }

    let ratios = break_even(&coefficients, &technology.base_price, 0.0)?;
    report_wage_room(out, era, &technology.goods, &ratios);
    for index in coefficients.left_out {
        let recipe = &technology.activities[index].key;
        writeln!(out.text, "WARN era {era}: recipe {recipe} was not selected").unwrap();
        out.warnings += 1;
    }
    writeln!(
        out.text,
        "era {era}: radius {radius:.6}, {} goods, {} warnings",
        technology.goods.len(),
        out.warnings - previous_warnings
    )
    .unwrap();
    Ok(())
}

fn report_costs(out: &mut CheckOutcome, technology: &Technology, cost: &[f64], era: u8) {
    for margin in margins(cost, &technology.base_price) {
        let good = &technology.goods[margin.good];
        let (cost, base, pct) = (margin.cost, margin.base_price, margin.margin_pct);
        let flag = if cost > base {
            writeln!(
                out.text,
                "WARN era {era}: {good} costs {cost:.2}, base price {base:.2}, margin {pct:.2}%"
            )
            .unwrap();
            out.warnings += 1;
            "warn"
        } else {
            ""
        };
        writeln!(
            out.csv,
            "margin,{era},{},,{cost},{base},{pct},{flag}",
            csv_key(good)
        )
        .unwrap();
    }
}

fn report_wage_room(out: &mut CheckOutcome, era: u8, goods: &[String], ratios: &[Option<f64>]) {
    writeln!(out.text, "\nWage room (era {era})").unwrap();
    let mut ranked = Vec::new();
    for (good, ratio) in goods.iter().zip(ratios) {
        let Some(ratio) = ratio else {
            continue;
        };
        let flag = if *ratio >= 1.0 {
            writeln!(
                out.text,
                "WARN era {era}: {good} break-even ratio {ratio:.6} at zero wages"
            )
            .unwrap();
            out.warnings += 1;
            "warn"
        } else {
            ""
        };
        writeln!(
            out.csv,
            "break_even,{era},{},,{ratio},,,{flag}",
            csv_key(good)
        )
        .unwrap();
        ranked.push((good, ratio));
    }
    ranked.sort_by(|(_, left), (_, right)| right.total_cmp(left));
    for (good, ratio) in ranked.into_iter().take(5) {
        writeln!(
            out.text,
            "  {good}: {:.2}% wage room (break-even {ratio:.4})",
            (1.0 - ratio) * 100.0
        )
        .unwrap();
    }
}

fn csv_key(key: &str) -> String {
    if key.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", key.replace('"', "\"\""))
    } else {
        key.to_owned()
    }
}

fn report_prices(out: &mut CheckOutcome, config: &SimulationConfig) {
    let rules = PriceRules::from_config(config);
    out.text.push_str("\nPrice rules\n");
    if rules.adjust <= 0.0 || rules.max_step < 0.0 || rules.anchor <= 0.0 {
        out.text.push_str("WARN price rules unavailable (config.csv requires positive adjustment and anchor rates and a nonnegative maximum step)\n");
        out.warnings += 1;
        return;
    }
    let floor = floor_ratio(&rules) * 100.0;
    let runaway = runaway_pressure(&rules) * 100.0;
    writeln!(
        out.text,
        "Price floor: {floor:.2}% of anchor\nRunaway pressure: {runaway:.2}%"
    )
    .unwrap();
    let choke = as_float(config.necessity_choke);
    writeln!(
        out.text,
        "Resting ratios (constant elasticity, demand cutoff at {choke:.2}x anchor)"
    )
    .unwrap();
    out.text
        .push_str("Class      Demand/supply  Price/anchor  Unmet demand  Runaway\n");
    for (class, elasticity) in [
        ("necessity", as_float(config.necessity_elasticity)),
        ("luxury", as_float(config.luxury_elasticity)),
    ] {
        for ratio in [0.5, 0.9, 1.1, 1.5, 2.0, 3.0] {
            let resting = resting_price(&rules, ratio * 100.0, 100.0, elasticity, choke);
            let (price, unmet) = (resting.ratio, resting.unmet_share);
            let flag = if resting.runaway { "runaway" } else { "" };
            writeln!(
                out.text,
                "{class:9} {ratio:13.2} {price:13.4} {:12.2}%  {flag}",
                unmet * 100.0
            )
            .unwrap();
            writeln!(out.csv, "resting,,{class},,{ratio},{price},{unmet},{flag}").unwrap();
        }
    }
}

fn report_adjustment(out: &mut CheckOutcome, config: &SimulationConfig) {
    let rules = PriceRules::from_config(config);
    out.text.push_str("\nAdjustment speed\n");
    for (class, elasticity) in [
        ("necessity", config.necessity_elasticity),
        ("luxury", config.luxury_elasticity),
    ] {
        let Some(rate) = adjustment_rate(&rules, 1.0, as_float(elasticity)) else {
            writeln!(out.text, "{class}: unavailable").unwrap();
            continue;
        };
        let half_life = half_life_weeks(rate).unwrap();
        let gap = remaining_gap(rate, 52);
        let mean = mean_gap(rate, 52);
        writeln!(
            out.text,
            "{class}: rate {rate:.4}, half-life {half_life:.2} weeks, gap after 52 weeks {:.2}%, year mean {:.2}%",
            gap * 100.0,
            mean * 100.0,
        )
        .unwrap();
        writeln!(out.csv, "adjust,,{class},,{rate},{half_life},{gap},").unwrap();
    }
}

fn report_money(out: &mut CheckOutcome, config: &SimulationConfig) {
    out.text
        .push_str("\nMoney and price index (minting, per continent)\n");
    let rules = MintRules::from_config(config);
    match mint_path(&rules, 30) {
        Ok(path) => {
            for year in [1, 5, 10, 30] {
                writeln!(out.text, "Year {year:2}: {:.4}x", path[year]).unwrap();
            }
            writeln!(out.text, "Ceiling: {:.4}x", price_level_ceiling(&rules)).unwrap();
            for (year, index) in path.iter().enumerate() {
                writeln!(out.csv, "price_index,,,{year},{index},,,").unwrap();
            }
        }
        Err(err) => {
            writeln!(out.text, "WARN price index unavailable ({err})").unwrap();
            out.warnings += 1;
        }
    }
}

pub struct CompareOptions {
    pub data: PathBuf,
    pub actuals: PathBuf,
    pub era: Option<u8>,
    pub csv: Option<PathBuf>,
}

pub struct CompareOutcome {
    pub text: String,
    pub csv: String,
}

pub fn compare_command(options: &CompareOptions) -> Result<CompareOutcome, ForecastError> {
    let measurements =
        fs::read_to_string(&options.actuals).map_err(|err| path_error(&options.actuals, err))?;
    let actuals = Actuals::parse(&measurements)?;
    let source = data_source(&options.data)?;
    let db = load_database(&source, &options.data, options.era)?;
    let technology = Technology::from_database(&db, true)?;
    let coefficients = technology.coefficients();
    let share = wage_share(&actuals);
    let ratios = break_even(&coefficients, &technology.base_price, share.unwrap_or(0.0))?;
    let ratios: BTreeMap<_, _> = technology
        .goods
        .iter()
        .map(String::as_str)
        .zip(ratios)
        .collect();
    let demand = base_demand(&db);
    let turnover = turnover_multiplier(&coefficients.a, &demand, &technology.base_price);
    let config = &db.config;
    let elasticity = |key: &str| {
        let id = db.try_get_good(key, fes_core::QualityGrade::Mid)?;
        let good = db.good(id);
        let necessity = !good.traits.is_luxury
            && !good.traits.is_semi
            && demand[id.base_index() as usize] > 0.0;
        Some(as_float(if necessity {
            config.necessity_elasticity
        } else {
            config.luxury_elasticity
        }))
    };
    let inputs = Inputs {
        price: &PriceRules::from_config(config),
        mint: &MintRules::from_config(config),
        turnover_multiplier: turnover.as_ref().copied().unwrap_or(f64::NAN),
        elasticity: &elasticity,
        break_even: &|key| ratios.get(key).copied().flatten(),
        unaided: as_float(config.facility_unaided_output),
        choke: as_float(config.necessity_choke),
    };
    let comparison = compare(&inputs, &actuals);
    let mut out = CompareOutcome {
        text: format!("Forecast vs actual (era {})\n", db.era()),
        csv: "seed,year,scope,metric,key,predicted,actual,error_pct\n".into(),
    };
    if let Err(err) = turnover {
        writeln!(out.text, "velocity prediction unavailable: {err}").unwrap();
    }
    report_comparison(&mut out, &comparison);
    report_break_even(&mut out.text, &comparison);
    report_aid(&mut out, &comparison);
    let costs = cost_price(&coefficients, &technology.base_price);
    report_wages(&mut out.text, share, &technology, costs);
    write_csv(options.csv.as_deref(), &out.csv)?;
    Ok(out)
}

fn report_comparison(out: &mut CompareOutcome, comparison: &Comparison) {
    let mut metrics = BTreeMap::<&str, Vec<(&Row, f64)>>::new();
    for row in &comparison.rows {
        if row.metric != "break_even" {
            let entries = metrics.entry(&row.metric).or_default();
            entries.extend(row.error_pct.map(|error| (row, error)));
        }
        let error = row
            .error_pct
            .map(|error| format!("{error:.6}"))
            .unwrap_or_default();
        writeln!(
            out.csv,
            "{},{},continent:{},{},{},{:.6},{:.6},{}",
            row.slot.seed,
            row.slot.year,
            row.slot.continent,
            row.metric,
            csv_key(&row.key),
            row.predicted,
            row.actual,
            error
        )
        .unwrap();
    }
    for (metric, mut entries) in metrics {
        report_metric(&mut out.text, metric, &mut entries);
    }
    let summary_value =
        |value: Option<f64>| value.map_or_else(|| "unavailable".into(), |n| format!("{n:.6}"));
    writeln!(out.text, "\nv_max: {}", summary_value(comparison.v_max)).unwrap();
    writeln!(
        out.text,
        "cash tightness vs bankruptcy correlation: {}",
        summary_value(comparison.tightness_bankruptcy_corr)
    )
    .unwrap();
    writeln!(out.text, "skipped: {}", comparison.skipped).unwrap();
    if let Some((good, gap)) = &comparison.slowest {
        writeln!(
            out.text,
            "slowest adjustment: {good}, {:.2}% of a gap left after 52 weeks",
            gap * 100.0
        )
        .unwrap();
    } else {
        out.text.push_str("slowest adjustment: unavailable\n");
    }
    if !comparison.unknown_goods.is_empty() {
        writeln!(
            out.text,
            "unknown goods: {}",
            comparison.unknown_goods.join(", ")
        )
        .unwrap();
    }
}

fn report_metric(text: &mut String, metric: &str, entries: &mut [(&Row, f64)]) {
    if entries.is_empty() {
        writeln!(text, "{metric}: mean absolute error unavailable").unwrap();
        return;
    }
    let count = entries.len() as f64;
    let mean: f64 = entries.iter().map(|(_, error)| error.abs() / count).sum();
    writeln!(text, "{metric}: mean absolute error {mean:.2}%").unwrap();
    entries.sort_by(|(_, left), (_, right)| right.abs().total_cmp(&left.abs()));
    for (row, error) in entries.iter().take(10) {
        let key = if row.key.is_empty() {
            String::new()
        } else {
            format!(", {}", row.key)
        };
        writeln!(text, "  seed {}, year {}, continent {}{key}: predicted {:.6}, actual {:.6}, error {error:+.2}%",
            row.slot.seed, row.slot.year, row.slot.continent, row.predicted, row.actual).unwrap();
    }
}

fn report_break_even(text: &mut String, comparison: &Comparison) {
    let mut rows: Vec<_> = comparison
        .rows
        .iter()
        .filter(|row| row.metric == "break_even")
        .collect();
    writeln!(
        text,
        "\nBreak-even\nbelow break-even: {} of {}",
        comparison.below_break_even,
        rows.len()
    )
    .unwrap();
    for (group, rate) in [
        ("below", comparison.bankruptcy_rate_below),
        ("above", comparison.bankruptcy_rate_above),
    ] {
        let rate = rate.map_or_else(
            || "unavailable".into(),
            |rate| format!("{:.2}%", rate * 100.0),
        );
        writeln!(text, "bankruptcy rate {group}: {rate}").unwrap();
    }
    let rank = |row: &Row| row.error_pct.unwrap_or(f64::INFINITY);
    rows.sort_by(|left, right| rank(left).total_cmp(&rank(right)));
    for row in rows.into_iter().take(10) {
        let headroom = row
            .error_pct
            .map_or_else(|| "unavailable".into(), |error| format!("{error:+.2}%"));
        writeln!(
            text,
            "  seed {}, year {}, continent {}, {}: break-even {:.6}, actual {:.6}, headroom {headroom}",
            row.slot.seed, row.slot.year, row.slot.continent, row.key, row.predicted, row.actual
        )
        .unwrap();
    }
}

fn report_aid(out: &mut CompareOutcome, comparison: &Comparison) {
    report_aid_text(&mut out.text, &comparison.aid);
    for aid in &comparison.aid {
        writeln!(
            out.csv,
            "{},{},continent:{},aid_sector_revenue,{},{:.6},{:.6},",
            aid.slot.seed,
            aid.slot.year,
            aid.slot.continent,
            csv_key(&aid.key),
            aid.effect.sector_revenue_factor,
            aid.aided_share,
        )
        .unwrap();
    }
}

/// The text keeps the dilemmas and the worst rows; the CSV has every row.
fn report_aid_text(text: &mut String, aid: &[AidRow]) {
    const SHOWN: usize = 10;
    text.push_str("\nAid (F7)\n");
    if aid.is_empty() {
        text.push_str("rows: 0\n");
        return;
    }
    let below = aid
        .iter()
        .filter(|row| row.effect.sector_revenue_factor < 1.0)
        .count();
    let dilemmas = aid.iter().filter(|row| row.dilemma).count();
    writeln!(
        text,
        "rows: {}, sector revenue below 1: {below}, DILEMMA: {dilemmas}",
        aid.len()
    )
    .unwrap();
    let mut rows: Vec<_> = aid.iter().collect();
    rows.sort_by(|left, right| {
        right
            .dilemma
            .cmp(&left.dilemma)
            .then_with(|| {
                let factor = |row: &AidRow| row.effect.sector_revenue_factor;
                factor(left).total_cmp(&factor(right))
            })
            .then_with(|| (&left.slot, &left.key).cmp(&(&right.slot, &right.key)))
    });
    let profit =
        |value: Option<f64>| value.map_or_else(|| "unavailable".into(), |n| format!("{n:.2}"));
    for row in rows.iter().take(SHOWN) {
        let flag = if row.dilemma { ", DILEMMA" } else { "" };
        writeln!(
            text,
            "  seed {}, year {}, continent {}, {}: aided share {:.2}, price factor {:.6}, sector revenue factor {:.6}, profit aided {}, profit unaided {}{flag}",
            row.slot.seed,
            row.slot.year,
            row.slot.continent,
            row.key,
            row.aided_share,
            row.effect.price_factor,
            row.effect.sector_revenue_factor,
            profit(row.profit_aided),
            profit(row.profit_unaided),
        )
        .unwrap();
    }
    if rows.len() > SHOWN {
        writeln!(text, "... {} more rows in the CSV", rows.len() - SHOWN).unwrap();
    }
}

fn wage_share(actuals: &Actuals) -> Option<f64> {
    let (wage_bill, output_value) = actuals
        .slots()
        .into_iter()
        .filter_map(|slot| {
            Some((
                actuals.value(&slot, "wage_bill")?,
                actuals.value(&slot, "output_value")?,
            ))
        })
        .fold((0.0, 0.0), |(wages, output), (w, o)| {
            (wages + w, output + o)
        });
    let share = wage_bill / output_value;
    (output_value > 0.0 && share.is_finite()).then_some(share)
}

fn report_wages(
    text: &mut String,
    share: Option<f64>,
    technology: &Technology,
    costs: Result<Vec<f64>, ForecastError>,
) {
    text.push_str("\nWage-adjusted costs\n");
    let Some(share) = share else {
        text.push_str("wage share: unavailable\n");
        return;
    };
    writeln!(text, "wage share: {:.2}%", share * 100.0).unwrap();
    let Ok(mut costs) = costs else {
        text.push_str("wage-adjusted costs unavailable for this production chain\n");
        return;
    };
    for (cost, &base) in costs.iter_mut().zip(&technology.base_price) {
        *cost += share * base;
    }
    for margin in margins(&costs, &technology.base_price)
        .into_iter()
        .filter(|m| m.cost > m.base_price)
    {
        let good = &technology.goods[margin.good];
        writeln!(
            text,
            "  {good}: adjusted cost {:.2}, base price {:.2}",
            margin.cost, margin.base_price
        )
        .unwrap();
    }
}
