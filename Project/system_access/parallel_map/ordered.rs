use anyhow::Result;
use std::{
    any::Any,
    io, iter,
    num::NonZero,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

const WORKER_STACK: usize = 64 * 1024 * 1024;

fn told(panic: &(dyn Any + Send)) -> &str {
    let fixed = panic.downcast_ref::<&str>().copied();
    let made = || panic.downcast_ref::<String>().map(String::as_str);
    fixed.or_else(made).unwrap_or("the panic told no reason")
}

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
        let mut done = Vec::with_capacity(items.len());
        for handle in handles {
            let part = handle.join().map_err(|panic| {
                anyhow::anyhow!("source inspection panicked: {}", told(&*panic))
            })?;
            done.extend(part);
        }
        done.sort_by_key(|(index, _)| *index);
        Ok(done.into_iter().map(|(_, result)| result).collect())
    })
}
