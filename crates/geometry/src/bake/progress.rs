//! Long work on several threads that can be watched and stopped.

use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// More threads would slow down everything else on the computer.
const MAX_THREADS: usize = 6;

/// How far a long task is. Shared between the task and whoever waits for it.
#[derive(Debug, Default)]
pub struct Progress {
    /// Thousandths.
    done: AtomicU32,
    is_stopped: AtomicBool,
}

impl Progress {
    /// From 0 to 1.
    pub fn part(&self) -> f32 {
        self.done.load(Ordering::Relaxed) as f32 / 1000.0
    }

    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::Relaxed);
    }

    /// `None` when the task should end.
    pub fn set(&self, part: f32) -> Option<()> {
        self.done.fetch_max((part * 1000.0) as u32, Ordering::Relaxed);
        (!self.is_stopped.load(Ordering::Relaxed)).then_some(())
    }
}

/// Calls `fill` for every row of a table, on several threads. The task goes from the start
/// to the end of `span` meanwhile.
pub fn each_row<T: Send>(
    table: &mut [T],
    width: usize,
    progress: &Progress,
    span: Range<f32>,
    fill: impl Fn(usize, &mut [T]) + Sync,
) -> Option<()> {
    let count = table.len().div_ceil(width.max(1)).max(1);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2)).min(MAX_THREADS);
    let rows = Mutex::new(table.chunks_mut(width.max(1)).enumerate());
    let done = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    // Rows take unequal time, so every thread asks for the next one.
                    let next = rows.lock().unwrap_or_else(PoisonError::into_inner).next();
                    let Some((y, row)) = next else { break };
                    fill(y, row);
                    let part = (done.fetch_add(1, Ordering::Relaxed) + 1) as f32 / count as f32;
                    if progress.set(span.start + (span.end - span.start) * part).is_none() {
                        break;
                    }
                }
            });
        }
    });
    progress.set(span.end)
}
