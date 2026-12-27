//! Test helpers shared by every crate (behind the `testing` feature).
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn enclosing_engine(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|dir| dir.join("fes-core/Cargo.toml").is_file())
        .map(Path::to_path_buf)
}

fn engine_dir() -> PathBuf {
    // Shared build artifacts can contain the compile-time path of a different checkout.
    std::env::var_os("CARGO_MANIFEST_DIR")
        .and_then(|dir| enclosing_engine(Path::new(&dir)))
        .or_else(|| enclosing_engine(&std::env::current_exe().ok()?))
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."))
}

/// `FES_FIXTURES` if set, else `engine/fixtures`.
pub fn fixtures_dir() -> PathBuf {
    match std::env::var_os("FES_FIXTURES") {
        Some(p) => PathBuf::from(p),
        None => engine_dir().join("fixtures"),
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
    engine_dir().join("../data/free")
}

/// The full-scale CSVs: `<repo>/data/fullscale`.
pub fn fullscale_data_dir() -> PathBuf {
    engine_dir().join("../data/fullscale")
}

#[test]
fn cargo_crates_and_standalone_test_binaries_locate_their_checkout() {
    let engine = engine_dir();
    for path in [
        engine.join("fes-sim"),
        engine.join("target/debug/deps/test"),
    ] {
        assert_eq!(enclosing_engine(&path).as_deref(), Some(engine.as_path()));
    }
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

/// Writes `bytes` to `target` unless it already holds them, through a temp file and a rename so a
/// parallel process never reads a half-written file.
fn write_if_changed(target: &std::path::Path, bytes: &[u8]) {
    if std::fs::read(target).ok().as_deref() == Some(bytes) {
        return;
    }
    let mut temp = target.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, bytes).expect("write data file");
    std::fs::rename(&temp, target).expect("rename data file");
}

/// The free-mode CSVs with the living start switched off (`world.sized_start` 0 and
/// `world.prehistory_weeks` 0): a copy under the system temp directory, made once a process. The
/// folder name carries a hash of the source path and contents, so checkouts and edits never share
/// a folder; files that left the source are removed. Tests that rebuild the flat turn-0 world of
/// the kept golden runs read data from here.
pub fn flat_free_data_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| flat_copy("fes-flat-free-data", None))
        .clone()
}

/// `flat_free_data_dir` with the sample map `fixtures/written_roads`: a small world whose land
/// routes are written in `map_routes.csv` and whose tiles hold no roads.
pub fn written_roads_data_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    let map = engine_dir().join("fixtures/written_roads");
    DIR.get_or_init(|| flat_copy("fes-written-roads-data", Some(map)))
        .clone()
}

/// A flat copy of the free data, with the files of `over` in place of its own.
fn flat_copy(prefix: &str, over: Option<PathBuf>) -> PathBuf {
    let source = free_data_dir();
    let mut files = std::collections::BTreeMap::new();
    for folder in std::iter::once(&source).chain(&over) {
        for entry in std::fs::read_dir(folder).expect("data dir") {
            let path = entry.expect("entry").path();
            if !path.is_file() {
                continue;
            }
            let name = path.file_name().expect("file name").to_owned();
            let mut bytes = std::fs::read(&path).expect("read data file");
            if name == "config.csv" {
                bytes = flat_config(&String::from_utf8(bytes).expect("utf-8 config")).into_bytes();
            }
            files.insert(name, bytes);
        }
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(
        &std::fs::canonicalize(&source).unwrap_or_else(|_| source.clone()),
        &mut hasher,
    );
    std::hash::Hash::hash(&files, &mut hasher);
    let hash = std::hash::Hasher::finish(&hasher);
    let dir = std::env::temp_dir().join(format!("{prefix}-{hash:016x}"));
    std::fs::create_dir_all(&dir).expect("flat data dir");
    for (name, bytes) in &files {
        write_if_changed(&dir.join(name), bytes);
    }
    for entry in std::fs::read_dir(&dir).expect("flat data dir").flatten() {
        let name = entry.file_name();
        let stale_temp = name.to_string_lossy().ends_with(".tmp");
        if !stale_temp && !files.contains_key(&name) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    dir
}
