use std::{path::PathBuf, process::Command};

use fes_core::testing::free_data_dir;
use fes_forecast::{
    report::{compare_command, CompareOptions},
    ForecastError,
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn compares_the_small_fixture_against_free_data() {
    let out = compare_command(&CompareOptions {
        data: free_data_dir(),
        actuals: fixture("actuals_small.csv"),
        era: None,
        csv: None,
    })
    .unwrap();
    assert!(out
        .csv
        .starts_with("seed,year,scope,metric,key,predicted,actual,error_pct\n"));
    // The configured mint rate is the Q16 value of 30 permille.
    assert!(
        out.csv
            .contains("\n1,1,continent:0,price_index,,1.119995,1.100000,-1.785286\n"),
        "{}",
        out.csv
    );
    assert!(out.text.contains("wage share: 30.00%"));
    assert!(out.text.contains("skipped:"));
    assert!(out.text.contains("slowest adjustment: bread"));
    assert!(out.text.contains("below break-even:"));
    assert!(out.text.contains("bankruptcy rate"));
    assert!(out.csv.contains(",break_even,bread,"));
    assert!(out.text.contains("Aid (F7)"));
    assert!(out.text.contains("bread: aided share"));
    assert!(out.csv.contains(",aid_sector_revenue,bread,"));
}

#[test]
fn a_missing_actuals_file_is_an_error_naming_the_path() {
    let err = compare_command(&CompareOptions {
        data: free_data_dir(),
        actuals: "no/such.csv".into(),
        era: None,
        csv: None,
    })
    .err()
    .unwrap();
    assert!(matches!(err, ForecastError::Data(m) if m.contains("no/such.csv")));
}

#[test]
fn compare_requires_an_actuals_file() {
    let output = Command::new(env!("CARGO_BIN_EXE_fes-forecast"))
        .args(["compare", "--data"])
        .arg(free_data_dir())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn the_aid_section_lists_ten_rows_with_dilemmas_first() {
    let mut measurements = String::from("seed,year,continent,metric,key,value\n");
    for year in 1..=12 {
        // Between a glut and balance the necessity revenue factor rises with demand.
        let demand_supply = 0.70 + 0.02 * f64::from(year);
        let unaided_profit = if year > 10 { 30 } else { 50 };
        measurements.push_str(&format!(
            "1,{year},0,demand_supply,bread,{demand_supply:.2}\n\
             1,{year},0,aided_share,bread,1.0\n\
             1,{year},0,profit_aided,bread,40\n\
             1,{year},0,profit_unaided,bread,{unaided_profit}\n"
        ));
    }
    let actuals = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("actuals_aid.csv");
    std::fs::write(&actuals, measurements).unwrap();
    let out = compare_command(&CompareOptions {
        data: free_data_dir(),
        actuals,
        era: None,
        csv: None,
    })
    .unwrap();

    let section = out.text.split("\nAid (F7)\n").nth(1).unwrap();
    let lines: Vec<_> = section
        .lines()
        .take_while(|line| !line.is_empty())
        .collect();
    assert_eq!(lines[0], "rows: 12, sector revenue below 1: 12, DILEMMA: 2");
    let years: Vec<_> = lines[1..lines.len() - 1]
        .iter()
        .map(|line| line.split(", ").nth(1).unwrap())
        .collect();
    let want: Vec<_> = [11, 12, 1, 2, 3, 4, 5, 6, 7, 8]
        .iter()
        .map(|year| format!("year {year}"))
        .collect();
    assert_eq!(years, want);
    assert!(lines[1].ends_with("DILEMMA") && lines[2].ends_with("DILEMMA"));
    assert!(!lines[3].ends_with("DILEMMA"));
    assert_eq!(lines.last(), Some(&"... 2 more rows in the CSV"));
    assert_eq!(out.csv.matches(",aid_sector_revenue,bread,").count(), 12);
}
