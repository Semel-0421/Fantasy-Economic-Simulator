//! A Nextest run shares immutable files. Plain libtest shares only process memory.
//! Integration binaries include this module separately and may need just one entry point.
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

static WORLDS: LazyLock<Mutex<HashMap<String, Vec<u8>>>> = LazyLock::new(Default::default);

fn run_folder() -> Option<PathBuf> {
    let run = std::env::var_os("NEXTEST_RUN_ID")?;
    assert_eq!(Path::new(&run).file_name(), Some(run.as_os_str()));
    let root = std::env::var_os("FES_SHARED_WORLD_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")))
        .join("shared-worlds");
    if let Ok(entries) = root.read_dir() {
        for entry in entries.flatten().filter(|entry| entry.file_name() != run) {
            let age = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|time| time.elapsed().ok());
            if age.is_some_and(|age| age > Duration::from_secs(86400))
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    Some(root.join(run))
}

/// Return the run's first complete world for this key.
#[allow(dead_code)]
pub fn shared(key: &str, build: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    if let Some(folder) = run_folder() {
        return shared_in(&folder, key, build, || {});
    }
    WORLDS
        .lock()
        .unwrap()
        .entry(key.to_owned())
        .or_insert_with(build)
        .clone()
}

/// A fresh build never waits on another builder. Compare if someone won the race.
#[allow(dead_code)]
pub fn publish(key: &str, bytes: &[u8]) {
    if let Some(folder) = run_folder() {
        publish_in(&folder, key, bytes, || {});
    } else {
        let mut worlds = WORLDS.lock().unwrap();
        let first = worlds
            .entry(key.to_owned())
            .or_insert_with(|| bytes.to_vec());
        assert!(first.as_slice() == bytes, "different snapshots for {key}");
    }
}

fn read(path: &Path) -> Option<Vec<u8>> {
    let start = Instant::now();
    match fs::read(path) {
        Ok(bytes) => {
            eprintln!(
                "loaded {} bytes={} read_s={:.6}",
                path.display(),
                bytes.len(),
                start.elapsed().as_secs_f64()
            );
            Some(bytes)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => panic!("read {}: {e}", path.display()),
    }
}

pub(crate) fn shared_in(
    folder: &Path,
    key: &str,
    build: impl FnOnce() -> Vec<u8>,
    before_publish: impl FnOnce(),
) -> Vec<u8> {
    let target = folder.join(format!("{key}.world"));
    if let Some(bytes) = read(&target) {
        eprintln!("{key} lock_wait_s=0");
        return bytes;
    }
    fs::create_dir_all(folder).unwrap();
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join(format!("{key}.lock")))
        .unwrap();
    let wait = Instant::now();
    lock.lock().unwrap();
    eprintln!("{key} lock_wait_s={:.6}", wait.elapsed().as_secs_f64());
    if let Some(bytes) = read(&target) {
        return bytes;
    }
    let start = Instant::now();
    let bytes = build();
    eprintln!("built {key} build_s={:.6}", start.elapsed().as_secs_f64());
    publish_in(folder, key, &bytes, before_publish);
    bytes
}

pub(crate) fn publish_in(folder: &Path, key: &str, bytes: &[u8], before_publish: impl FnOnce()) {
    fs::create_dir_all(folder).unwrap();
    let target = folder.join(format!("{key}.world"));
    let start = Instant::now();
    // A PID can be reused after a crash. Skip any orphaned temporary names.
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let temp = loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = folder.join(format!("{key}.{}.{id}.tmp", std::process::id()));
        match File::create_new(&path) {
            Ok(mut file) => {
                file.write_all(bytes).unwrap();
                break path;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => panic!("create {}: {e}", path.display()),
        }
    };
    before_publish();
    let result = fs::hard_link(&temp, &target);
    fs::remove_file(temp).unwrap();
    eprintln!(
        "{} bytes={} write_s={:.6}",
        target.display(),
        bytes.len(),
        start.elapsed().as_secs_f64()
    );
    match result {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let first = read(&target).expect("published world disappeared");
            assert!(first.as_slice() == bytes, "different snapshots for {key}");
        }
        Err(e) => panic!("publish {}: {e}", target.display()),
    }
}

#[allow(dead_code)]
pub const FREE: &str = "free-shipped-seed-1";

/// The full map before its history: for rules that need its places, not its past.
#[allow(dead_code)]
pub fn fullscale_opening() -> fes_sim::Simulation {
    let data = || {
        let (mut db, map) = super::seasons::database("fullscale");
        db.config.world_prehistory_weeks = 0;
        (db, map)
    };
    let bytes = shared("fullscale-opening-seed-42", || {
        let start = super::seasons::build(data());
        start.expect("a start that fits").save()
    });
    let (db, map) = data();
    fes_sim::Simulation::load(db, map, &bytes).unwrap()
}

#[allow(dead_code)]
pub fn fullscale_arrival() -> fes_sim::Simulation {
    let source = fes_data::FileDataSource::new(fes_core::testing::fullscale_data_dir());
    let bytes = shared(FREE, || {
        fes_sim::SimulationBuilder::from_data(&source, 1)
            .unwrap()
            .build()
            .unwrap()
            .save()
    });
    let db = fes_data::database::GameDatabase::load(&source).unwrap();
    let map = fes_data::MapDef::load(&source).unwrap();
    fes_sim::Simulation::load(db, map, &bytes).unwrap()
}
