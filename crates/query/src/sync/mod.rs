//! The synchronization primitives of the engine.
//!
//! Every lock, condition variable, atomic and thread the engine uses for coordination comes
//! from here, so that tests can take over scheduling. With chaos enabled, each operation may
//! first yield or sleep, driven by a seeded generator. In the crate's own tests, the model
//! checker in [`model`] runs threads one at a time and explores their interleavings.
//!
//! The engine relies on sequential consistency only: atomics are always `SeqCst`, which keeps
//! a model that runs one thread at a time sound. Two things bypass this module on purpose:
//! statistics counters, which no decision depends on, and `OnceLock` in append-only storage,
//! whose initializers never block or wait for another thread.

pub(crate) mod chaos;
#[cfg(test)]
pub(crate) mod model;

use std::ops::{Deref, DerefMut};
use std::sync::{self as std_sync, PoisonError, atomic::Ordering::SeqCst};
use std::thread;

/// Called before every operation that another thread can observe.
fn point() {
    #[cfg(test)]
    if model::switch() {
        return;
    }
    chaos::perturb();
}

/// A mutual exclusion lock. Poisoning is ignored: the engine never panics while it holds a
/// lock, and a query that panics holds none.
#[derive(Debug, Default)]
pub(crate) struct Mutex<T> {
    inner: std_sync::Mutex<T>,
    #[cfg(test)]
    model: model::Object,
}

impl<T> Mutex<T> {
    pub(crate) fn new(value: T) -> Self {
        Self {
            inner: std_sync::Mutex::new(value),
            #[cfg(test)]
            model: model::Object::new(),
        }
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, T> {
        point();
        #[cfg(test)]
        self.model.acquire();
        MutexGuard {
            inner: Some(self.inner.lock().unwrap_or_else(PoisonError::into_inner)),
            #[cfg(test)]
            mutex: self,
        }
    }
}

#[derive(Debug)]
pub(crate) struct MutexGuard<'a, T> {
    /// Taken out only while waiting on a condition variable.
    inner: Option<std_sync::MutexGuard<'a, T>>,
    #[cfg(test)]
    mutex: &'a Mutex<T>,
}

impl<T> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.inner.as_ref().expect("guard is held")
    }
}

impl<T> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.inner.as_mut().expect("guard is held")
    }
}

impl<T> Drop for MutexGuard<'_, T> {
    fn drop(&mut self) {
        if self.inner.take().is_some() {
            #[cfg(test)]
            self.mutex.model.release();
        }
    }
}

/// A condition variable. Waiters must check their condition in a loop, since a wakeup does
/// not mean that the condition holds.
#[derive(Debug, Default)]
pub(crate) struct Condvar {
    inner: std_sync::Condvar,
    #[cfg(test)]
    model: model::Object,
}

impl Condvar {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn wait<'a, T>(&self, mut guard: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
        let inner = guard.inner.take().expect("guard is held");
        #[cfg(test)]
        if model::active() {
            drop(inner);
            self.model.wait(&guard.mutex.model);
            guard.inner = Some(guard.mutex.inner.lock().unwrap_or_else(PoisonError::into_inner));
            return guard;
        }
        guard.inner = Some(self.inner.wait(inner).unwrap_or_else(PoisonError::into_inner));
        guard
    }

    pub(crate) fn notify_all(&self) {
        point();
        #[cfg(test)]
        self.model.notify_all();
        self.inner.notify_all();
    }

    pub(crate) fn notify_one(&self) {
        point();
        #[cfg(test)]
        self.model.notify_one();
        self.inner.notify_one();
    }
}

macro_rules! atomic {
    ($name:ident, $std:ty, $value:ty, [$($operation:ident),*]) => {
        /// A sequentially consistent atomic.
        #[derive(Debug, Default)]
        pub(crate) struct $name($std);

        impl $name {
            pub(crate) const fn new(value: $value) -> Self {
                Self(<$std>::new(value))
            }

            pub(crate) fn load(&self) -> $value {
                point();
                self.0.load(SeqCst)
            }

            $(atomic!(@$operation $value);)*
        }
    };
    (@store $value:ty) => {
        pub(crate) fn store(&self, value: $value) {
            point();
            self.0.store(value, SeqCst);
        }
    };
    (@fetch_min $value:ty) => {
        pub(crate) fn fetch_min(&self, value: $value) -> $value {
            point();
            self.0.fetch_min(value, SeqCst)
        }
    };
    (@fetch_add $value:ty) => {
        pub(crate) fn fetch_add(&self, value: $value) -> $value {
            point();
            self.0.fetch_add(value, SeqCst)
        }
    };
}

atomic!(AtomicBool, std_sync::atomic::AtomicBool, bool, [store]);
atomic!(AtomicU32, std_sync::atomic::AtomicU32, u32, [fetch_add]);
atomic!(AtomicU64, std_sync::atomic::AtomicU64, u64, [store, fetch_add]);
atomic!(AtomicUsize, std_sync::atomic::AtomicUsize, usize, [fetch_add, fetch_min]);

/// A thread started through [`spawn`].
#[derive(Debug)]
pub(crate) struct JoinHandle {
    inner: thread::JoinHandle<()>,
    #[cfg(test)]
    model: Option<model::ThreadIndex>,
}

impl JoinHandle {
    /// Waits for the thread to finish. A panic of the thread is not propagated.
    pub(crate) fn join(self) {
        #[cfg(test)]
        if let Some(index) = self.model {
            model::join(index);
        }
        let _ = self.inner.join();
    }
}

/// Starts a thread.
///
/// # Panics
///
/// If the operating system cannot create a thread.
pub(crate) fn spawn(name: String, run: impl FnOnce() + Send + 'static) -> JoinHandle {
    point();
    let builder = thread::Builder::new().name(name);
    #[cfg(test)]
    let run = match model::spawn(run) {
        Ok((index, run)) => {
            return JoinHandle { inner: builder.spawn(run).expect("spawn thread"), model: Some(index) };
        }
        Err(run) => run,
    };
    JoinHandle {
        inner: builder.spawn(run).expect("spawn thread"),
        #[cfg(test)]
        model: None,
    }
}
