//! Deterministic fork-join over a read-only world. A work list is cut into contiguous chunks by
//! index alone; workers take the next free chunk and the results come back in input order, so a
//! result never shows how many workers ran or which one finished first. A caller that keeps
//! each item's work independent of its worker's scratch gets the serial result for any count.
//!
//! One worker runs the same code on the calling thread. `wasm32` has no threads and always
//! does.
use crate::context::SimContext;
use crate::probe::Probe;
#[cfg(not(target_arch = "wasm32"))]
use crate::probe::WorkerSink;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// A parallel section reads the whole context from several threads.
const _: fn() = || {
    fn shared<T: Sync>() {}
    shared::<SimContext>();
};

/// How many threads a parallel section may use. Never saved, and never part of a result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForkJoin {
    workers: usize,
}

impl ForkJoin {
    /// The environment variable that sets the worker count of a new simulation.
    pub const ENV: &'static str = "FES_WORKERS";
    /// The most workers taken from the machine when nothing sets the count.
    const DETECTED_CAP: usize = 8;
    const MAX: usize = 64;
    #[cfg(not(target_arch = "wasm32"))]
    const THREAD: &'static str = "fes-fork-join";

    /// At least one worker: the calling thread.
    pub fn new(workers: usize) -> Self {
        Self {
            workers: workers.clamp(1, Self::MAX),
        }
    }

    /// `FES_WORKERS` when it holds a count, otherwise the machine's parallelism up to eight.
    pub fn detect() -> Self {
        let named = std::env::var(Self::ENV)
            .ok()
            .and_then(|count| count.trim().parse::<usize>().ok())
            .filter(|&count| count > 0);
        let detected = || {
            std::thread::available_parallelism()
                .map_or(1, usize::from)
                .min(Self::DETECTED_CAP)
        };
        Self::new(named.unwrap_or_else(detected))
    }

    pub fn workers(&self) -> usize {
        if cfg!(target_arch = "wasm32") {
            1
        } else {
            self.workers
        }
    }

    /// The workers worth starting for `units` pieces of work; make one scratch for each.
    pub(crate) fn workers_for(&self, units: usize) -> usize {
        self.workers().min(units).max(1)
    }

    /// `f(scratch, index, item)` for every item, in input order. Each worker owns one element
    /// of `scratch` for the whole call; `chunk` items in a row go to the same worker. A worker's
    /// panic continues on the calling thread once every worker has stopped.
    pub(crate) fn map<T: Sync, S: Send, R: Send>(
        &self,
        probe: &Probe,
        items: &[T],
        chunk: usize,
        scratch: &mut [S],
        f: impl Fn(&mut S, usize, &T) -> R + Sync,
    ) -> Vec<R> {
        let chunk = chunk.max(1);
        let chunks = items.len().div_ceil(chunk);
        let section = Section {
            items,
            chunk,
            next: AtomicUsize::new(0),
            stopped: AtomicBool::new(false),
            f,
        };
        let workers = self.workers_for(chunks).min(scratch.len());
        let (own, others) = scratch
            .split_first_mut()
            .expect("a parallel section needs a scratch for the calling thread");
        let done = section.fork(probe, own, &mut others[..workers - 1]);
        let mut slots: Vec<Option<Vec<R>>> = (0..chunks).map(|_| None).collect();
        for (at, results) in done.into_iter().flatten() {
            assert!(slots[at].replace(results).is_none(), "chunk {at} ran twice");
        }
        let mut ordered = Vec::with_capacity(items.len());
        for (at, results) in slots.into_iter().enumerate() {
            ordered.extend(results.unwrap_or_else(|| panic!("chunk {at} never ran")));
        }
        ordered
    }

    /// `f(scratch, range)` for each range of `ranges(span, step)`, one result per range in range
    /// order. Each worker owns one element of `scratch` for the whole call.
    pub(crate) fn map_ranges_with<S: Send, R: Send>(
        &self,
        probe: &Probe,
        span: Range<usize>,
        step: usize,
        scratch: &mut [S],
        f: impl Fn(&mut S, Range<usize>) -> R + Sync,
    ) -> Vec<R> {
        let pieces: Vec<Range<usize>> = ranges(span, step).collect();
        self.map(probe, &pieces, 1, scratch, |scratch, _, range| {
            f(scratch, range.clone())
        })
    }

    /// `map_ranges_with` without scratch.
    pub(crate) fn map_ranges<R: Send>(
        &self,
        probe: &Probe,
        span: Range<usize>,
        step: usize,
        f: impl Fn(Range<usize>) -> R + Sync,
    ) -> Vec<R> {
        let mut scratch = vec![(); self.workers_for(span.len().div_ceil(step.max(1)))];
        self.map_ranges_with(probe, span, step, &mut scratch, |_, range| f(range))
    }

    /// `map_ranges` with each range's items joined in range order.
    pub(crate) fn flat_map_ranges<T: Send>(
        &self,
        probe: &Probe,
        span: Range<usize>,
        step: usize,
        f: impl Fn(Range<usize>) -> Vec<T> + Sync,
    ) -> Vec<T> {
        let parts = self.map_ranges(probe, span, step, f);
        parts.into_iter().flatten().collect()
    }
}

/// `span` cut into ranges of `step` indices, in order; the last may be shorter.
pub(crate) fn ranges(span: Range<usize>, step: usize) -> impl Iterator<Item = Range<usize>> {
    let (step, end) = (step.max(1), span.end);
    span.step_by(step)
        .map(move |start| start..(start + step).min(end))
}

impl Default for ForkJoin {
    fn default() -> Self {
        Self::detect()
    }
}

/// One `ForkJoin::map` call, shared by its workers.
struct Section<'a, T, F> {
    items: &'a [T],
    chunk: usize,
    /// The next chunk nobody has taken.
    next: AtomicUsize,
    /// Set when a worker panicked, so the others stop taking chunks.
    stopped: AtomicBool,
    f: F,
}

/// What one worker finished: chunk index and that chunk's results.
type Done<R> = Vec<(usize, Vec<R>)>;

struct StopOnPanic<'a>(&'a AtomicBool);

impl Drop for StopOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.store(true, Ordering::Relaxed);
        }
    }
}

impl<T: Sync, F> Section<'_, T, F> {
    /// Takes chunks until none is left.
    fn work<S, R>(&self, scratch: &mut S) -> Done<R>
    where
        F: Fn(&mut S, usize, &T) -> R,
    {
        let _guard = StopOnPanic(&self.stopped);
        let mut done = Vec::new();
        while !self.stopped.load(Ordering::Relaxed) {
            let at = self.next.fetch_add(1, Ordering::Relaxed);
            let start = at.saturating_mul(self.chunk);
            if start >= self.items.len() {
                break;
            }
            let end = (start + self.chunk).min(self.items.len());
            let results = (start..end)
                .map(|index| (self.f)(scratch, index, &self.items[index]))
                .collect();
            done.push((at, results));
        }
        done
    }

    /// Runs the calling thread and one thread per element of `others`; what each finished, in
    /// worker order.
    #[cfg(not(target_arch = "wasm32"))]
    fn spawn_worker<'scope, 'env: 'scope, S: Send, R: Send + 'scope>(
        &'scope self,
        scope: &'scope std::thread::Scope<'scope, 'env>,
        scratch: &'scope mut S,
    ) -> std::io::Result<std::thread::ScopedJoinHandle<'scope, (Done<R>, WorkerSink)>>
    where
        F: Fn(&mut S, usize, &T) -> R + Sync,
    {
        std::thread::Builder::new()
            .name(ForkJoin::THREAD.to_owned())
            .spawn_scoped(scope, move || WorkerSink::record(|| self.work(scratch)))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn fork<S: Send, R: Send>(&self, probe: &Probe, own: &mut S, others: &mut [S]) -> Vec<Done<R>>
    where
        F: Fn(&mut S, usize, &T) -> R + Sync,
    {
        if others.is_empty() {
            return vec![self.work(own)];
        }
        probe.forked(|| {
            std::thread::scope(|scope| {
                let spawned: Vec<_> = others
                    .iter_mut()
                    .filter_map(|scratch| self.spawn_worker(scope, scratch).ok())
                    .collect();
                let mut done = vec![self.work(own)];
                let sinks = join_workers(spawned, &mut done);
                (done, sinks)
            })
        })
    }

    #[cfg(target_arch = "wasm32")]
    fn fork<S: Send, R: Send>(&self, _: &Probe, own: &mut S, _: &mut [S]) -> Vec<Done<R>>
    where
        F: Fn(&mut S, usize, &T) -> R + Sync,
    {
        vec![self.work(own)]
    }
}

/// Joins every worker, handing the first panic on to the caller once all have finished.
#[cfg(not(target_arch = "wasm32"))]
fn join_workers<R>(
    handles: Vec<std::thread::ScopedJoinHandle<'_, (Done<R>, WorkerSink)>>,
    done: &mut Vec<Done<R>>,
) -> Vec<WorkerSink> {
    let mut sinks = Vec::with_capacity(handles.len());
    let mut panic = None;
    for handle in handles {
        match handle.join() {
            Ok((finished, sink)) => {
                done.push(finished);
                sinks.push(sink);
            }
            Err(payload) => panic = panic.or(Some(payload)),
        }
    }
    if let Some(payload) = panic {
        std::panic::resume_unwind(payload);
    }
    sinks
}

#[cfg(test)]
#[path = "parallel_tests.rs"]
mod tests;
