use crate::system_access::panic_text::panic_text;
use anyhow::Result;
use std::{
    io, iter,
    num::NonZero,
    sync::atomic::{AtomicUsize, Ordering},
    thread::{self, ScopedJoinHandle},
};

const WORKER_STACK: usize = 64 * 1024 * 1024;

pub fn in_parallel<T: Sync, R: Send>(items: &[T], each: impl Fn(&T) -> R + Sync) -> Result<Vec<R>> {
    let available = thread::available_parallelism().map_or(1, NonZero::get);
    let workers = available.min(items.len());
    let taken = AtomicUsize::new(0);
    let (each, taken) = (&each, &taken);
    thread::scope(|scope| {
        let started = (0..workers).map(|_| {
            let builder = thread::Builder::new().stack_size(WORKER_STACK);
            builder.spawn_scoped(scope, move || {
                let next = || {
                    let index = taken.fetch_add(1, Ordering::Relaxed);
                    Some((index, items.get(index)?))
                };
                iter::from_fn(next)
                    .map(|(index, item)| (index, each(item)))
                    .collect::<Vec<_>>()
            })
        });
        let handles = started.collect::<io::Result<Vec<_>>>()?;
        let ended = handles.into_iter().map(ScopedJoinHandle::join);
        let mut done = Vec::with_capacity(items.len());
        for part in ended.collect::<Vec<_>>() {
            let part = part.map_err(|panic| {
                anyhow::anyhow!("source inspection panicked: {}", panic_text(&*panic))
            })?;
            done.extend(part);
        }
        done.sort_by_key(|(index, _)| *index);
        Ok(done.into_iter().map(|(_, result)| result).collect())
    })
}
