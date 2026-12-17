//! A value computed on another thread and joined by the first reader. The value never depends on
//! when the work finishes; only the time the reader waits does. `wasm32` has no threads and
//! computes in place.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
#[cfg(not(target_arch = "wasm32"))]
use std::{
    sync::{Arc, Mutex, PoisonError},
    thread::JoinHandle,
    time::{Duration, Instant},
};

#[cfg(not(target_arch = "wasm32"))]
struct Job<T> {
    handle: JoinHandle<(T, Duration)>,
    /// The same work done in place when it was handed over.
    #[cfg(feature = "testing")]
    expected: T,
}

pub(super) struct Deferred<T> {
    value: OnceLock<T>,
    #[cfg(not(target_arch = "wasm32"))]
    job: Mutex<Option<Job<T>>>,
}

impl<T> Deferred<T> {
    pub(super) fn ready(value: T) -> Self {
        Self {
            value: OnceLock::from(value),
            #[cfg(not(target_arch = "wasm32"))]
            job: Mutex::new(None),
        }
    }

    /// The value if a reader already has it. Never looks at the worker, so the answer follows
    /// the calls made on this thread alone.
    pub(super) fn peek(&self) -> Option<&T> {
        self.value.get()
    }
}

impl<T: PartialEq + Send + 'static> Deferred<T> {
    /// Hands `input` to a worker that computes `work(&input)`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn start<I: Send + Sync + 'static>(input: I, work: fn(&I) -> T) -> Self {
        #[cfg(feature = "testing")]
        let expected = work(&input);
        let input = Arc::new(input);
        let shared = Arc::clone(&input);
        let spawned = std::thread::Builder::new()
            .name(WORKER.to_owned())
            .spawn(move || {
                let start = Instant::now();
                let value = work(&shared);
                (value, start.elapsed())
            });
        match spawned {
            Ok(handle) => Self {
                value: OnceLock::new(),
                job: Mutex::new(Some(Job {
                    handle,
                    #[cfg(feature = "testing")]
                    expected,
                })),
            },
            Err(_) => Self::ready(work(&input)),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn start<I: Send + Sync + 'static>(input: I, work: fn(&I) -> T) -> Self {
        Self::ready(work(&input))
    }

    /// The value, joining the worker first when no reader has yet. A panic of the worker
    /// continues here.
    pub(super) fn get(&self, meter: &Meter) -> &T {
        self.value.get_or_init(|| self.join(meter))
    }

    #[cfg(test)]
    pub(super) fn get_mut(&mut self, meter: &Meter) -> &mut T {
        self.get(meter);
        self.value.get_mut().expect("joined above")
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn join(&self, meter: &Meter) -> T {
        let job = self
            .job
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .expect("a value without a reader has a worker");
        let waits = !job.handle.is_finished();
        let start = Instant::now();
        let (value, worked) = job
            .handle
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        meter.record(worked, waits.then(|| start.elapsed()));
        #[cfg(feature = "testing")]
        assert!(
            value == job.expected,
            "the worker's result must equal the result computed in place"
        );
        value
    }

    #[cfg(target_arch = "wasm32")]
    fn join(&self, _meter: &Meter) -> T {
        unreachable!("every value is computed in place")
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> Drop for Deferred<T> {
    fn drop(&mut self) {
        let job = self.job.get_mut().unwrap_or_else(PoisonError::into_inner);
        if let Some(job) = job.take() {
            // A worker's panic is reported to a reader only; there is none left.
            let _ = job.handle.join();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
const WORKER: &str = "fes-deferred";

/// Time spent by workers and by readers waiting for them, until taken.
#[derive(Default)]
pub(super) struct Meter {
    worked_nanos: AtomicU64,
    waited_nanos: AtomicU64,
    waits: AtomicU64,
}

#[cfg_attr(not(any(feature = "probe", test)), allow(dead_code))]
impl Meter {
    #[cfg(not(target_arch = "wasm32"))]
    fn record(&self, worked: Duration, waited: Option<Duration>) {
        let nanos = |time: Duration| time.as_nanos() as u64;
        self.worked_nanos
            .fetch_add(nanos(worked), Ordering::Relaxed);
        if let Some(waited) = waited {
            self.waited_nanos
                .fetch_add(nanos(waited), Ordering::Relaxed);
            self.waits.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn take_ms(nanos: &AtomicU64) -> f64 {
        nanos.swap(0, Ordering::Relaxed) as f64 / 1e6
    }

    /// Milliseconds the workers of joined values ran.
    pub(super) fn take_worked_ms(&self) -> f64 {
        Self::take_ms(&self.worked_nanos)
    }

    /// Milliseconds readers waited for a worker that was still running.
    pub(super) fn take_waited_ms(&self) -> f64 {
        Self::take_ms(&self.waited_nanos)
    }

    /// Readers that found the worker still running.
    pub(super) fn take_waits(&self) -> u64 {
        self.waits.swap(0, Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;

    fn slow_square(input: &u64) -> u64 {
        if std::thread::current().name() == Some(WORKER) {
            sleep(Duration::from_millis(150));
        }
        input * input
    }

    fn fails_on_worker(input: &u64) -> u64 {
        assert!(
            std::thread::current().name() != Some(WORKER),
            "worker failure {input}"
        );
        *input
    }

    #[test]
    fn deferred_value_is_the_same_whether_the_reader_waits_or_comes_late() {
        let meter = Meter::default();
        let early = Deferred::start(7, slow_square);
        assert!(early.peek().is_none());
        assert_eq!(*early.get(&meter), 49);
        assert_eq!(early.peek(), Some(&49));
        assert_eq!(meter.take_waits(), 1);
        assert!(meter.take_waited_ms() > 0.0);
        assert!(meter.take_worked_ms() >= 150.0);

        let late = Deferred::start(7, slow_square);
        sleep(Duration::from_millis(400));
        assert!(late.peek().is_none(), "only a reader settles the value");
        assert_eq!(*late.get(&meter), 49);
        assert_eq!(meter.take_waits(), 0);
        assert_eq!(*late.get(&meter), 49);
        assert!(meter.take_worked_ms() >= 150.0);
        assert_eq!(*Deferred::ready(49).get(&meter), 49);
    }

    #[test]
    fn deferred_value_dropped_before_any_reader_joins_its_worker() {
        let start = Instant::now();
        drop(Deferred::start(3, slow_square));
        assert!(start.elapsed() >= Duration::from_millis(150));
        drop(Deferred::start(3, fails_on_worker));
    }

    #[test]
    fn deferred_worker_panic_reaches_the_reader() {
        let failed = Deferred::start(5, fails_on_worker);
        let meter = Meter::default();
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| *failed.get(&meter)))
            .unwrap_err();
        let message = panic.downcast_ref::<String>().unwrap();
        assert!(message.contains("worker failure 5"));
    }
}
