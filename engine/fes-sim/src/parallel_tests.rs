use super::*;
use std::collections::BTreeSet;
use std::thread::ThreadId;

/// Squares of the items, each with the worker thread that made it.
fn squares(workers: usize, items: &[u64], chunk: usize) -> (Vec<u64>, BTreeSet<String>) {
    let mut scratch = vec![Vec::<ThreadId>::new(); workers];
    let squared = ForkJoin::new(workers).map(
        &Probe::default(),
        items,
        chunk,
        &mut scratch,
        |seen, index, &item| {
            assert_eq!(items[index], item);
            seen.push(std::thread::current().id());
            if index < 3 {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            item * item
        },
    );
    let threads = scratch
        .iter()
        .flatten()
        .map(|id| format!("{id:?}"))
        .collect();
    (squared, threads)
}

#[test]
fn results_keep_input_order_for_every_worker_count_and_chunk_size() {
    let items: Vec<u64> = (0..103).collect();
    let expected: Vec<u64> = items.iter().map(|item| item * item).collect();
    for workers in [1, 2, 3, 8] {
        for chunk in [1, 4, 50, 1000] {
            let (squared, _) = squares(workers, &items, chunk);
            assert_eq!(squared, expected, "{workers} workers, chunks of {chunk}");
        }
    }
    assert_eq!(squares(4, &[], 1).0, Vec::<u64>::new());
}

#[test]
fn one_worker_runs_on_the_calling_thread() {
    let items: Vec<u64> = (0..40).collect();
    let own = format!("{:?}", std::thread::current().id());
    let (_, threads) = squares(1, &items, 1);
    assert_eq!(threads, BTreeSet::from([own.clone()]));
    let (_, threads) = squares(8, &items[..1], 1);
    assert_eq!(threads, BTreeSet::from([own]), "one chunk needs one worker");
}

#[test]
fn several_workers_share_the_work() {
    let items: Vec<u64> = (0..40).collect();
    let (_, threads) = squares(4, &items, 1);
    assert!(threads.len() > 1, "only {threads:?} worked");
}

#[test]
fn each_worker_keeps_its_own_scratch() {
    let items: Vec<u64> = (0..500).collect();
    let mut scratch = vec![0_u64; 4];
    let workers = ForkJoin::new(4);
    workers.map(
        &Probe::default(),
        &items,
        7,
        &mut scratch,
        |sum, _, &item| {
            *sum += item;
        },
    );
    assert_eq!(scratch.iter().sum::<u64>(), items.iter().sum::<u64>());
}

#[test]
fn a_worker_panic_reaches_the_caller() {
    let items: Vec<u64> = (0..64).collect();
    for workers in [1, 4] {
        let caught = std::panic::catch_unwind(|| {
            let mut scratch = vec![(); workers];
            ForkJoin::new(workers).map(&Probe::default(), &items, 1, &mut scratch, |_, _, &item| {
                assert_ne!(item, 37, "item 37 fails");
                item
            })
        });
        let payload = caught.expect_err("the panic was swallowed");
        let message = payload.downcast_ref::<String>().expect("a message");
        assert!(message.contains("item 37 fails"), "{message}");
    }
}

#[test]
fn the_worker_count_is_at_least_one_and_follows_the_work() {
    assert_eq!(ForkJoin::new(0).workers(), 1);
    assert_eq!(ForkJoin::new(6).workers(), 6);
    assert_eq!(ForkJoin::new(6).workers_for(0), 1);
    assert_eq!(ForkJoin::new(6).workers_for(2), 2);
    assert_eq!(ForkJoin::new(6).workers_for(100), 6);
    assert!(ForkJoin::detect().workers() >= 1);
}

#[cfg(feature = "probe")]
#[test]
fn worker_probe_records_are_summed_into_the_probe() {
    use crate::probe::Counter;

    let items: Vec<u64> = (0..200).collect();
    for workers in [1, 4] {
        let mut probe = Probe::default();
        probe.set_clock(Box::new(|| 1.0));
        probe.open();
        let mut scratch = vec![(); workers];
        ForkJoin::new(workers).map(&probe, &items, 1, &mut scratch, |_, _, _| {
            probe.count(Counter::WholesaleCells, 2);
            probe.add_with("fork_join_test/row", || 0.5);
        });
        let cells = Counter::WholesaleCells.label();
        let counted = probe.counters().into_iter().find(|row| row.0 == cells);
        assert_eq!(counted, Some((cells, 400)), "{workers} workers");
        assert_eq!(probe.calls(), vec![("fork_join_test/row", 200)]);
        assert_eq!(probe.close(), vec![("fork_join_test/row", 100.0)]);
    }
}
