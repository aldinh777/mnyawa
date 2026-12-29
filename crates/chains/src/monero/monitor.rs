//! Transient counters only. No payment data, keys or wallet identifiers.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub enum Transfer {
    Fetching(Instant),
    Ready(usize, Duration),
    Failed,
}

#[derive(Clone, Copy)]
pub struct Download {
    pub first: u64,
    pub last: u64,
    pub status: Transfer,
    pub received: u64,
    pub total: Option<u64>,
}

#[derive(Default, Clone, Copy)]
pub struct Worker {
    pub block: Option<u64>,
    pub completed: u64,
}

#[derive(Default, Clone, Copy)]
pub struct Activity {
    pub downloads: [Option<Download>; super::QUEUE_SIZE],
    pub workers: [Worker; 8],
    pub ready: usize,
    pub merging: usize,
    pub batch_size: u64,
    pub(super) scan_cost: f64,
    pub next: u64,
    pub height: u64,
}

impl Activity {
    pub fn downloading(&self) -> usize {
        self.downloads
            .iter()
            .flatten()
            .filter(|d| matches!(d.status, Transfer::Fetching(_)))
            .count()
    }
    pub fn buffered(&self) -> usize {
        self.downloads
            .iter()
            .flatten()
            .filter(|d| matches!(d.status, Transfer::Ready(..)))
            .count()
    }
    pub fn scanning(&self) -> usize {
        self.workers.iter().filter(|w| w.block.is_some()).count()
    }
    pub fn queued(&self) -> usize {
        self.ready
            + self
                .downloads
                .iter()
                .flatten()
                .map(|d| match d.status {
                    Transfer::Ready(n, _) => n,
                    _ => 0,
                })
                .sum::<usize>()
    }
}

#[derive(Default, Clone)]
pub struct Monitor(Arc<Mutex<Activity>>);
impl Monitor {
    pub fn snapshot(&self) -> Activity {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub(super) fn update(&self, change: impl FnOnce(&mut Activity)) {
        change(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
    pub(super) fn processed(&self, blocks: usize, duration: Duration) {
        self.update(|a| a.scan_cost = super::block_cost(a.scan_cost, blocks, duration));
    }
    pub(super) fn progress(&self, first: u64, received: u64, total: Option<u64>) {
        self.update(|a| {
            if let Some(d) = a.downloads.iter_mut().flatten().find(|d| d.first == first) {
                d.received = received;
                d.total = total;
            }
        });
    }

    pub(super) fn download(
        &self,
        first: u64,
        count: u64,
        height: u64,
        fetch: impl FnOnce() -> super::Result<super::node::Batch>,
    ) -> super::Result<super::node::Batch> {
        let started = Instant::now();
        self.update(|a| {
            a.batch_size = count;
            if let Some(slot) = a.downloads.iter_mut().find(|d| d.is_none()) {
                *slot = Some(Download {
                    first,
                    last: (first + count).min(height) - 1,
                    status: Transfer::Fetching(started),
                    received: 0,
                    total: None,
                });
            }
        });
        let result = fetch();
        self.update(|a| {
            if let Some(d) = a.downloads.iter_mut().flatten().find(|d| d.first == first) {
                d.status = match &result {
                    Ok((_, blocks)) if !blocks.is_empty() => {
                        d.last = first + blocks.len() as u64 - 1;
                        Transfer::Ready(blocks.len(), started.elapsed())
                    }
                    _ => Transfer::Failed,
                };
            }
        });
        result
    }
    pub(super) fn take(&self, first: u64) {
        self.update(|a| {
            if a.downloads[0].is_some_and(|d| d.first == first) {
                a.downloads[0] = None;
                a.downloads.rotate_left(1);
            }
        })
    }
}
