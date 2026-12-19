//! Settings of the request-board studies (request-board plan, Task 2), from the environment:
//! `FES_STUDY_CONFIG` (`key,value;key,value`) replaces config rows of the shipped free data,
//! `FES_STUDY_YEARS` (default 5) and `FES_STUDY_SEEDS` (default `1,2,3`).
use super::Sample;
use fes_core::testing::free_data_dir;
use fes_data::database::CONFIG_FILE;
use fes_data::{DataSource, FileDataSource};

/// The config rows `FES_STUDY_CONFIG` asks for, as `key,value`.
pub fn overrides() -> Vec<String> {
    parse_rows(&std::env::var("FES_STUDY_CONFIG").unwrap_or_default())
}

fn parse_rows(text: &str) -> Vec<String> {
    text.split(';')
        .map(str::trim)
        .filter(|row| !row.is_empty())
        .map(|row| {
            assert!(
                row.contains(','),
                "FES_STUDY_CONFIG row `{row}` needs key,value"
            );
            row.to_string()
        })
        .collect()
}

pub fn years() -> usize {
    std::env::var("FES_STUDY_YEARS")
        .ok()
        .map_or(5, |v| v.trim().parse().expect("FES_STUDY_YEARS"))
}

pub fn seeds() -> Vec<u64> {
    std::env::var("FES_STUDY_SEEDS")
        .unwrap_or_else(|_| "1,2,3".into())
        .split(',')
        .map(|s| s.trim().parse().expect("FES_STUDY_SEEDS"))
        .collect()
}

/// The shipped free data (living start included) with `rows` replacing their keys' rows.
pub fn free_with(rows: &[String]) -> Sample {
    let inner = FileDataSource::new(free_data_dir());
    let base = inner.read_text(CONFIG_FILE).expect("config.csv");
    let replaced = |line: &str| {
        let key = line.split(',').next().unwrap_or("");
        rows.iter().any(|row| row.split(',').next() == Some(key))
    };
    let mut config: Vec<&str> = base.lines().filter(|line| !replaced(line)).collect();
    config.extend(rows.iter().map(String::as_str));
    Sample {
        inner,
        config: config.join("\n") + "\n",
    }
}

#[test]
fn rows_split_on_semicolons() {
    assert_eq!(
        parse_rows(" a.b,1; c.d,2 ;"),
        vec!["a.b,1".to_string(), "c.d,2".to_string()]
    );
    assert!(parse_rows("").is_empty());
}
