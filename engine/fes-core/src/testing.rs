//! Test helpers shared by every crate (behind the `testing` feature).
use std::path::PathBuf;
use std::sync::OnceLock;

/// `FES_FIXTURES` if set, else `engine/fixtures`.
pub fn fixtures_dir() -> PathBuf {
    match std::env::var_os("FES_FIXTURES") {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures"),
    }
}

/// Parses a JSON file under the fixtures directory.
pub fn fixture_json(rel: &str) -> serde_json::Value {
    let path = fixtures_dir().join(rel);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The free-mode CSVs: `<repo>/data/free`.
pub fn free_data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/free")
}

/// The full-scale CSVs: `<repo>/data/fullscale`.
pub fn fullscale_data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/fullscale")
}

/// `config.csv` text with the living-start switches off.
fn flat_config(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().filter(|l| !is_living_start_row(l)).collect();
    lines.extend(["world.sized_start,0", "world.prehistory_weeks,0"]);
    lines.join(
        "
",
    ) + "
"
}

fn is_living_start_row(line: &str) -> bool {
    line.starts_with("world.sized_start,") || line.starts_with("world.prehistory_weeks,")
}

/// Writes `bytes` to `target` unless it already holds them.
fn write_if_changed(target: &std::path::Path, bytes: &[u8]) {
    if std::fs::read(target).ok().as_deref() != Some(bytes) {
        std::fs::write(target, bytes).expect("write data file");
    }
}

/// The free-mode CSVs with the living start switched off (`world.sized_start` 0 and
/// `world.prehistory_weeks` 0): a copy under the system temp directory, made once a process.
/// Tests that rebuild the flat turn-0 world of the kept golden runs read data from here.
pub fn flat_free_data_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join("fes-flat-free-data");
        std::fs::create_dir_all(&dir).expect("flat data dir");
        for entry in std::fs::read_dir(free_data_dir()).expect("free data dir") {
            let path = entry.expect("entry").path();
            let name = path.file_name().expect("file name").to_owned();
            let mut bytes = std::fs::read(&path).expect("read data file");
            if name == "config.csv" {
                bytes = flat_config(&String::from_utf8(bytes).expect("utf-8 config")).into_bytes();
            }
            write_if_changed(&dir.join(name), &bytes);
        }
        dir
    })
    .clone()
}
