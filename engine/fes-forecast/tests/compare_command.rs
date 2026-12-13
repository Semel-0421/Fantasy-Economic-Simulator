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
