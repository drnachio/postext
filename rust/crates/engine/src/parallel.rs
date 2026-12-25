//! Work shared out among threads, with the results in their order.
//!
//! Nothing that the engine returns depends on the number of workers.
use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicUsize, Ordering},
};

/// More workers than these gain little: they share the memory.
const MOST: usize = 8;
static LIMIT: AtomicUsize = AtomicUsize::new(0);

/// How many threads the engine may use at once in this process, for a
/// composition or a publication. Zero, the default, takes the cores of the
/// machine up to eight, and one keeps all the work in the calling thread.
/// WebAssembly always has one.
pub fn set_worker_limit(workers: usize) {
    LIMIT.store(workers, Ordering::Relaxed);
}

/// The number of workers for a job.
pub(crate) fn workers() -> usize {
    match LIMIT.load(Ordering::Relaxed) {
        _ if cfg!(target_family = "wasm") => 1,
        0 => std::thread::available_parallelism().map_or(1, |n| n.get().min(MOST)),
        n => n,
    }
}

/// The result of `work` for each item, in the order of the items. Each
/// worker has a tool of its own.
pub(crate) fn map<T: Sync, W, R: Send>(
    items: &[T],
    workers: usize,
    tool: impl Fn() -> W + Sync,
    work: impl Fn(&mut W, &T) -> R + Sync,
) -> Vec<R> {
    let workers = workers.min(items.len());
    if workers < 2 {
        let mut tool = tool();
        return items.iter().map(|item| work(&mut tool, item)).collect();
    }
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(items.len()));
    let run = || {
        let (mut tool, mut own) = (tool(), Vec::new());
        while let Some((index, item)) =
            Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, items.get(i)?)))
        {
            own.push((index, work(&mut tool, item)));
        }
        done.lock().unwrap_or_else(PoisonError::into_inner).append(&mut own);
    };
    std::thread::scope(|scope| {
        for _ in 1..workers {
            // Without a thread this one does the work.
            let _ = std::thread::Builder::new().name("postext-work".into()).spawn_scoped(scope, run);
        }
        run();
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_unstable_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn results_keep_the_order_of_the_items() {
        let items: Vec<usize> = (0..1000).collect();
        for workers in [0, 1, 2, 7, 2000] {
            let doubled = super::map(
                &items,
                workers,
                || 0usize,
                |seen, n| {
                    *seen += 1;
                    n * 2
                },
            );
            assert!(doubled.iter().enumerate().all(|(i, n)| *n == i * 2) && doubled.len() == 1000);
        }
        assert!(super::map(&[] as &[u8], 4, || (), |(), n| *n).is_empty());
    }
}
