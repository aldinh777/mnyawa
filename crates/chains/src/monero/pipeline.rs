//! Four slots cover downloading, scanning and ordered merging.
use super::{
    BAD, Changes, Keys, MAX_WORKERS, Monitor, QUEUE_SIZE, Result, ScannableBlock, Scanner,
    Transfer, inspect, node,
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

struct Task {
    first: u64,
    block: ScannableBlock,
    result: mpsc::Sender<Result<Changes>>,
}

struct PendingBatch {
    first: u64,
    height: u64,
    results: Vec<mpsc::Receiver<Result<Changes>>>,
}

// A single producer reserves a slot before each request. The coordinator
// releases it only after the last block in that batch has merged.
fn produce(
    mut first: u64,
    mut height: u64,
    mut downloads: node::Downloads,
    mut fetch: impl FnMut(u64, u64) -> Result<node::Batch>,
    stopped: impl Fn() -> bool,
    reserve: mpsc::SyncSender<()>,
    send: (mpsc::Sender<Task>, mpsc::Sender<Result<PendingBatch>>),
) {
    let (tasks, batches) = send;
    while first < height && reserve.send(()).is_ok() && !stopped() {
        let blocks = match downloads.next(first, &mut fetch) {
            Ok((tip, blocks)) => {
                height = tip;
                blocks
            }
            Err(e) => {
                let _ = batches.send(Err(e));
                return;
            }
        };
        // Hand off the receivers before workers can return wallet data.
        let (pending, results): (Vec<_>, Vec<_>) = blocks
            .into_iter()
            .map(|block| {
                let (result, rx) = mpsc::channel();
                (
                    Task {
                        first,
                        block,
                        result,
                    },
                    rx,
                )
            })
            .unzip();
        let batch = PendingBatch {
            first,
            height,
            results,
        };
        first += batch.results.len() as u64;
        if batches.send(Ok(batch)).is_err() {
            return;
        }
        for task in pending {
            if stopped() || tasks.send(task).is_err() {
                return;
            }
        }
    }
}

pub(super) enum Flow {
    Continue,
    Rewind,
    Stop,
}

// One result slot per block. Workers take the next available block, while
// the coordinator consumes slots in chain order and alone mutates the wallet.
pub(super) fn parallel(
    keys: &Keys,
    (start, height): (u64, u64),
    monitor: &Monitor,
    cancel: &Arc<AtomicBool>,
    fetch: impl FnMut(u64, u64) -> Result<node::Batch> + Send,
    mut merge: impl FnMut(Changes, u64, bool) -> Result<Flow>,
) -> Result<Flow> {
    let (tasks, work) = mpsc::channel::<Task>();
    let work = Mutex::new(work);
    let stop = AtomicBool::new(false);
    let stopped = || stop.load(Ordering::Acquire) || cancel.load(Ordering::Acquire);
    let outcome = std::thread::scope(|scope| {
        let (reserve, slots) = mpsc::sync_channel(QUEUE_SIZE);
        let (send, batches) = mpsc::channel();
        for worker in 0..MAX_WORKERS {
            let work = &work;
            std::thread::Builder::new()
                .spawn_scoped(scope, move || {
                    let mut scanner = Scanner::new(keys.pair.clone());
                    loop {
                        let Ok(task) = work.lock().unwrap().recv() else {
                            break;
                        };
                        // Drop queued senders on cancellation so a waiting merge wakes up.
                        if stopped() {
                            continue;
                        }
                        monitor.assigned(worker, task.first, task.block.block.number() as u64);
                        let result = inspect(keys, &mut scanner, task.block);
                        monitor.update(|a| {
                            a.workers[worker].block = None;
                            if result.is_ok() {
                                a.workers[worker].completed += 1;
                                a.merging += 1;
                            }
                        });
                        if task.result.send(result).is_err() {
                            break;
                        }
                    }
                })
                .map_err(|_| "Cannot start Monero scan worker.")?;
        }
        let downloads = node::Downloads::new(height, monitor.clone(), cancel.clone());
        std::thread::Builder::new()
            .spawn_scoped(scope, move || {
                produce(
                    start,
                    height,
                    downloads,
                    fetch,
                    stopped,
                    reserve,
                    (tasks, send),
                )
            })
            .map_err(|_| "Cannot start Monero downloader.")?;
        let result = (|| {
            for batch in batches {
                if stopped() {
                    return Ok(Flow::Stop);
                }
                let batch = batch?;
                for (index, rx) in batch.results.into_iter().enumerate() {
                    let result = rx.recv();
                    if stopped() {
                        return Ok(Flow::Stop);
                    }
                    let changes = result.map_err(|_| BAD)??;
                    match merge(changes, batch.height, index == 0)? {
                        Flow::Continue => (),
                        flow => return Ok(flow),
                    }
                }
                monitor.take(batch.first);
                slots.recv().map_err(|_| BAD)?;
            }
            Ok(Flow::Stop)
        })();
        stop.store(true, Ordering::Release);
        result
    });
    monitor.update(|a| {
        a.merging = 0;
        for slot in &mut a.downloads {
            if outcome.is_ok() || !slot.is_some_and(|d| matches!(d.status, Transfer::Failed)) {
                *slot = None;
            }
        }
    });
    outcome
}
