use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use fes_data::{database::GameDatabase, DataSource, FileDataSource, SimulationConfig};

use crate::{
    as_float,
    leontief::{cost_price, margins, turnover_multiplier},
    money::{mint_path, price_level_ceiling, MintRules},
    price_rules::{floor_ratio, resting_price, runaway_pressure, PriceRules},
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
    let source = FileDataSource::new(options.data.clone());
    let data_error =
        |message: &str| ForecastError::Data(format!("{}: {message}", options.data.display()));
    for file in [
        "goods.csv",
        "recipes.csv",
        "facilities.csv",
        "config.csv",
        "eras.csv",
    ] {
        if !source.exists(file) {
            return Err(data_error(&format!(
                "required data file '{file}' is missing"
            )));
        }
    }
    let eras = match options.era {
        Some(era @ 1..=4) => era..=era,
        Some(era) => {
            return Err(data_error(&format!(
                "eras.csv: era {era} is outside 1 to 4"
            )))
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
    let mut config = SimulationConfig::default();
    for era in eras {
        let db =
            GameDatabase::load_at_era(&source, era).map_err(|err| data_error(&err.to_string()))?;
        report_era(&mut out, &mut turnover, &db)?;
        config = db.config;
    }
    report_prices(&mut out, &config);
    out.text
        .push_str("\nTurnover multiplier at base demand and prices\n");
    out.text.push_str(&turnover);
    report_money(&mut out, &config);

    if let Some(path) = &options.csv {
        fs::write(path, &out.csv)
            .map_err(|err| ForecastError::Data(format!("{}: {err}", path.display())))?;
    }
    Ok(out)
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
        let mut demand = vec![0.0; technology.goods.len()];
        for good in &db.goods {
            demand[good.id.base_index() as usize] += f64::from(good.base_demand);
        }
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
