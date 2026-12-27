use super::shared_world::{publish_in, shared_in};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Barrier};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "files-{}-{nonce}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn world(folder: &Path, bytes: &[u8]) -> Vec<u8> {
    shared_in(folder, "test", || bytes.to_vec(), || {})
}

#[test]
fn concurrent_callers_build_the_world_once() {
    let dir = Scratch::new();
    let ready = Barrier::new(4);
    let builds = AtomicUsize::new(0);
    let call = || {
        ready.wait();
        shared_in(
            &dir.0,
            "test",
            || {
                builds.fetch_add(1, Ordering::Relaxed);
                b"world".to_vec()
            },
            || {},
        )
    };
    thread::scope(|scope| {
        let callers = (0..4).map(|_| scope.spawn(call)).collect::<Vec<_>>();
        for caller in callers {
            assert_eq!(caller.join().unwrap(), b"world");
        }
    });
    assert_eq!(builds.into_inner(), 1);
}

#[test]
fn an_unfinished_world_is_built_again() {
    let dir = Scratch::new();
    let interrupted = std::panic::catch_unwind(|| {
        shared_in(
            &dir.0,
            "test",
            || b"partial".to_vec(),
            || panic!("interrupted"),
        );
    });
    assert!(interrupted.is_err());
    assert_eq!(world(&dir.0, b"complete"), b"complete");
}

#[test]
fn a_killed_process_releases_the_lock() {
    const CHILD: &str = "FES_LOCK_TEST_CHILD_DIR";
    const LIMIT: Duration = Duration::from_secs(10);
    if let Some(dir) = std::env::var_os(CHILD) {
        let folder = Path::new(&dir);
        shared_in(
            folder,
            "test",
            || {
                fs::write(folder.join("ready"), []).unwrap();
                thread::sleep(3 * LIMIT);
                panic!("child outlived its parent");
            },
            || {},
        );
        return;
    }
    let dir = Scratch::new();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "scenario_restore::files::a_killed_process_releases_the_lock",
        ])
        .env(CHILD, &dir.0)
        .spawn()
        .unwrap();
    let start = Instant::now();
    let ready = dir.0.join("ready");
    while !ready.exists() && start.elapsed() < LIMIT {
        assert!(
            child.try_wait().unwrap().is_none(),
            "child exited before locking"
        );
        thread::sleep(Duration::from_millis(10));
    }
    let locked = fs::File::open(dir.0.join("test.lock")).map(|f| f.try_lock());
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(ready.exists());
    assert!(matches!(locked, Ok(Err(fs::TryLockError::WouldBlock))));
    let (tx, rx) = mpsc::channel();
    let folder = dir.0.clone();
    thread::spawn(move || tx.send(world(&folder, b"complete")).unwrap());
    assert_eq!(rx.recv_timeout(LIMIT).unwrap(), b"complete");
}

#[test]
fn a_deleted_folder_is_built_again() {
    let dir = Scratch::new();
    let first = world(&dir.0, b"world");
    fs::remove_dir_all(&dir.0).unwrap();
    let mut built = false;
    let next = shared_in(
        &dir.0,
        "test",
        || {
            built = true;
            b"world".to_vec()
        },
        || {},
    );
    assert!(built);
    assert_eq!(first, next);
}

#[test]
fn a_second_run_does_not_reuse_the_world() {
    let dir = Scratch::new();
    assert_eq!(world(&dir.0.join("one"), b"first"), b"first");
    assert_eq!(world(&dir.0.join("two"), b"second"), b"second");
}

#[test]
fn a_different_world_is_not_published_over_the_first() {
    let dir = Scratch::new();
    publish_in(&dir.0, "test", b"first", || {});
    publish_in(&dir.0, "test", b"first", || {});
    assert!(std::panic::catch_unwind(|| publish_in(&dir.0, "test", b"other", || {})).is_err());
    assert_eq!(world(&dir.0, b"unexpected rebuild"), b"first");
}
