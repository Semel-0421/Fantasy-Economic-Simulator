//! Requested heap bytes, not process RSS. Installed for the whole integration binary but counts
//! only after `start_counting`, so other tests pay one relaxed load per allocation. Run the
//! measuring test alone (nextest gives each test its own process; with `cargo test` pass the test
//! name and `--test-threads=1`).
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::time::Instant;

pub struct Counting;
static ON: AtomicBool = AtomicBool::new(false);
// Signed: memory allocated before counting started may be freed while it runs.
static LIVE: AtomicIsize = AtomicIsize::new(0);
static PEAK: AtomicIsize = AtomicIsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() && ON.load(Relaxed) {
            let size = layout.size() as isize;
            let live = LIVE.fetch_add(size, Relaxed) + size;
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        if ON.load(Relaxed) {
            LIVE.fetch_sub(layout.size() as isize, Relaxed);
        }
    }
}

pub fn start_counting() {
    ON.store(true, Relaxed);
}

pub fn measure<T>(name: &str, f: impl FnOnce() -> T) -> (T, usize) {
    let before = LIVE.load(Relaxed);
    PEAK.store(before, Relaxed);
    let start = Instant::now();
    let result = f();
    let elapsed = start.elapsed();
    let retained = (LIVE.load(Relaxed) - before).max(0) as usize;
    let peak = (PEAK.load(Relaxed) - before).max(0) as usize;
    println!("{name}: retained_bytes={retained} peak_extra_bytes={peak} elapsed={elapsed:?}");
    (result, retained)
}
