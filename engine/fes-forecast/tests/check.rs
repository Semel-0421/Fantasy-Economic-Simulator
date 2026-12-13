use std::{fs, path::PathBuf, process::Command};

use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_forecast::{
    report::{check, CheckOptions},
    ForecastError,
};

#[test]
fn free_and_fullscale_pass() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let out = check(&CheckOptions {
            data: dir,
            era: None,
            csv: None,
        })
        .unwrap();
        assert!(out.viable);
        assert!(out.text.contains("era 4: radius"));
        assert!(out.text.contains("Wage room"));
        assert!(out
            .csv
            .lines()
            .any(|line| line.starts_with("break_even,1,")));
        assert!(out.text.contains("half-life 6.94 weeks"));
        assert!(out
            .csv
            .lines()
            .any(|line| line.starts_with("adjust,,necessity,")));
        assert!(out
            .csv
            .starts_with("section,era,key,year,value_a,value_b,value_c,flag\n"));
        assert_eq!(
            out.csv
                .lines()
                .filter(|l| l.starts_with("price_index,"))
                .count(),
            31
        );
    }
}

#[test]
fn a_missing_directory_is_an_error_naming_the_path() {
    let err = check(&CheckOptions {
        data: "no/such/dir".into(),
        era: None,
        csv: None,
    })
    .err()
    .unwrap();
    assert!(matches!(err, ForecastError::Data(m) if m.contains("no/such/dir")));
}

#[test]
fn an_era_the_data_lacks_is_an_error() {
    let err = check(&CheckOptions {
        data: free_data_dir(),
        era: Some(9),
        csv: None,
    })
    .err()
    .unwrap();
    assert!(matches!(err, ForecastError::Data(_)));
}

#[test]
fn an_unviable_chain_fails_the_check() {
    let data = FreeDataCopy::new("loop");
    let path = data.0.join("recipes.csv");
    let recipes = fs::read_to_string(&path).unwrap();
    let changed = recipes.replacen(
        "mine_e1,aid,hand_tools,Mid,1",
        "mine_e1,aid,hand_tools,Mid,10000",
        1,
    );
    assert_ne!(recipes, changed);
    fs::write(path, changed).unwrap();
    let out = check(&CheckOptions {
        data: data.0.clone(),
        era: Some(1),
        csv: None,
    })
    .unwrap();
    assert!(!out.viable);
    assert!(out.text.contains("ERROR"));
    assert!(out.text.contains("L2 and L3 skipped"));
    let output = Command::new(env!("CARGO_BIN_EXE_fes-forecast"))
        .args(["check", "--era", "1", "--data"])
        .arg(&data.0)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn unreadable_data_uses_exit_code_two_and_names_the_file() {
    let data = FreeDataCopy::new("missing");
    fs::remove_file(data.0.join("recipes.csv")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_fes-forecast"))
        .args(["check", "--data"])
        .arg(&data.0)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(stderr.lines().count(), 1);
    assert!(stderr.contains("recipes.csv"));
}

#[test]
fn a_single_era_writes_the_requested_csv() {
    let data = FreeDataCopy::new("csv");
    let csv = data.0.join("forecast_static.csv");
    let output = Command::new(env!("CARGO_BIN_EXE_fes-forecast"))
        .args(["check", "--era", "2", "--data"])
        .arg(&data.0)
        .arg("--csv")
        .arg(&csv)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let csv = fs::read_to_string(csv).unwrap();
    assert_eq!(
        csv.lines()
            .filter(|l| l.starts_with("viability,"))
            .collect::<Vec<_>>(),
        vec![csv
            .lines()
            .find(|l| l.starts_with("viability,2,chain,"))
            .unwrap()]
    );
}

struct FreeDataCopy(PathBuf);

impl FreeDataCopy {
    fn new(case: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("fes-forecast-{}-{case}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let copy = Self(dir);
        for entry in fs::read_dir(free_data_dir()).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                fs::copy(entry.path(), copy.0.join(entry.file_name())).unwrap();
            }
        }
        copy
    }
}

impl Drop for FreeDataCopy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn invalid_minting_is_a_warning() {
    let data = FreeDataCopy::new("mint");
    let config = data.0.join("config.csv");
    let original = fs::read_to_string(&config).unwrap();
    fs::write(config, format!("{original}\ncurrency.coin_supply,0\n")).unwrap();
    let out = check(&CheckOptions {
        data: data.0.clone(),
        era: Some(1),
        csv: None,
    })
    .unwrap();
    assert!(out.viable);
    assert!(out
        .text
        .contains("WARN price index unavailable (baseline money must be positive)"));
    assert!(!out.csv.lines().any(|line| line.starts_with("price_index,")));
}
