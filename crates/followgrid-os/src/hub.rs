//! Weak-reference subscriber list shared by the power and network hubs.

use std::sync::{Arc, Mutex, PoisonError, Weak};

pub(crate) struct Registry<T: ?Sized> {
    subscribers: Mutex<Vec<Weak<T>>>,
}

impl<T: ?Sized> Registry<T> {
    pub(crate) fn new() -> Self {
        Self {
            subscribers: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn subscribe(&self, observer: &Arc<T>) {
        self.subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::downgrade(observer));
    }

    /// Prunes dead subscribers and returns the live ones. The lock is released before
    /// callers invoke observers, so an observer may subscribe from its callback.
    pub(crate) fn live(&self) -> Vec<Arc<T>> {
        let mut guard = self
            .subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut alive = Vec::with_capacity(guard.len());
        guard.retain(|weak| match weak.upgrade() {
            Some(strong) => {
                alive.push(strong);
                true
            }
            None => false,
        });
        alive
    }

    pub(crate) fn len(&self) -> usize {
        self.live().len()
    }
}
