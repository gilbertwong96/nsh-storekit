//! Rust observers of `Transaction.updates` and the subscription handle that
//! stops them.

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicU64, Ordering},
};

use crate::{backend::UpdateObserver, model::TransactionUpdate};

/// A registered observer; dropping or calling [`unsubscribe`](Self::unsubscribe)
/// removes it.
pub struct UpdateSubscription {
    unregister: Option<Box<dyn FnOnce() + Send>>,
}

impl UpdateSubscription {
    pub(crate) fn new(unregister: Box<dyn FnOnce() + Send>) -> Self {
        Self {
            unregister: Some(unregister),
        }
    }

    pub fn unsubscribe(mut self) {
        if let Some(unregister) = self.unregister.take() {
            unregister();
        }
    }
}

impl Drop for UpdateSubscription {
    fn drop(&mut self) {
        if let Some(unregister) = self.unregister.take() {
            unregister();
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct UpdateSinks {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    next: AtomicU64,
    sinks: RwLock<Vec<(u64, UpdateObserver)>>,
}

impl UpdateSinks {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn add(&self, observer: UpdateObserver) -> Box<dyn FnOnce() + Send> {
        let id = self.inner.next.fetch_add(1, Ordering::Relaxed);
        self.inner
            .sinks
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, observer));
        let inner = self.inner.clone();
        Box::new(move || {
            inner
                .sinks
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|(sink_id, _)| *sink_id != id);
        })
    }

    pub(crate) fn emit(&self, update: TransactionUpdate) {
        let observers: Vec<UpdateObserver> = self
            .inner
            .sinks
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|(_, observer)| observer.clone())
            .collect();
        for observer in observers {
            observer(update.clone());
        }
    }
}
