//! Sleep/wake notifications.
//!
//! A platform watcher feeds a [`PowerHub`]; consumers (the audio pipeline, the
//! scheduler) subscribe once and never touch OS APIs. The native watchers are
//! stubs for now and report [`Unsupported`].

use std::sync::Arc;

use crate::error::{NATIVE_HOOK_PENDING, Unsupported};
use crate::hub::Registry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEvent {
    Sleep,
    Wake,
}

pub trait PowerObserver: Send + Sync {
    fn on_power_event(&self, event: PowerEvent);
}

/// Fan-out of power events. Subscribers are held weakly: keep your own `Arc`
/// for as long as you want events, and dropping it unsubscribes you.
pub struct PowerHub {
    observers: Registry<dyn PowerObserver>,
}

impl PowerHub {
    pub fn new() -> Self {
        Self {
            observers: Registry::new(),
        }
    }

    pub fn subscribe(&self, observer: Arc<dyn PowerObserver>) {
        self.observers.subscribe(&observer);
    }

    pub fn broadcast(&self, event: PowerEvent) {
        for observer in self.observers.live() {
            observer.on_power_event(event);
        }
    }

    pub fn subscriber_count(&self) -> usize {
        self.observers.len()
    }
}

impl Default for PowerHub {
    fn default() -> Self {
        Self::new()
    }
}

/// Platform source of power events. `start` registers the native hook and returns
/// immediately; events then arrive on a thread owned by the watcher.
pub trait PowerWatcher: Send + Sync {
    fn start(&self, hub: Arc<PowerHub>) -> Result<(), Unsupported>;
}

/// Watcher for the current target.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlatformPowerWatcher;

impl PowerWatcher for PlatformPowerWatcher {
    // Real hooks (IOKit on macOS, power broadcast messages on Windows) need FFI.
    fn start(&self, _hub: Arc<PowerHub>) -> Result<(), Unsupported> {
        Err(Unsupported::new("power events", NATIVE_HOOK_PENDING))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<PowerEvent>>);

    impl PowerObserver for Recorder {
        fn on_power_event(&self, event: PowerEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    #[test]
    fn fans_out_to_all_subscribers_in_order() {
        let hub = PowerHub::new();
        let a = Arc::new(Recorder::default());
        let b = Arc::new(Recorder::default());
        hub.subscribe(a.clone());
        hub.subscribe(b.clone());

        hub.broadcast(PowerEvent::Sleep);
        hub.broadcast(PowerEvent::Wake);

        let expected = vec![PowerEvent::Sleep, PowerEvent::Wake];
        assert_eq!(*a.0.lock().unwrap(), expected);
        assert_eq!(*b.0.lock().unwrap(), expected);
    }

    #[test]
    fn dropped_subscribers_are_pruned() {
        let hub = PowerHub::new();
        let keep = Arc::new(Recorder::default());
        hub.subscribe(keep.clone());
        hub.subscribe(Arc::new(Recorder::default()));

        hub.broadcast(PowerEvent::Wake);

        assert_eq!(hub.subscriber_count(), 1);
        assert_eq!(*keep.0.lock().unwrap(), vec![PowerEvent::Wake]);
    }

    #[test]
    fn broadcast_is_thread_safe() {
        let hub = Arc::new(PowerHub::new());
        let rec = Arc::new(Recorder::default());
        hub.subscribe(rec.clone());
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let hub = Arc::clone(&hub);
                std::thread::spawn(move || {
                    for _ in 0..25 {
                        hub.broadcast(PowerEvent::Wake);
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(rec.0.lock().unwrap().len(), 100);
    }

    #[test]
    fn observer_may_subscribe_from_its_callback() {
        struct Reentrant(Arc<PowerHub>);
        impl PowerObserver for Reentrant {
            fn on_power_event(&self, _event: PowerEvent) {
                self.0.subscribe(Arc::new(Recorder::default()));
            }
        }
        let hub = Arc::new(PowerHub::new());
        let obs = Arc::new(Reentrant(Arc::clone(&hub)));
        hub.subscribe(obs.clone());
        hub.broadcast(PowerEvent::Sleep);
    }

    #[test]
    fn platform_watcher_reports_unsupported() {
        let err = PlatformPowerWatcher
            .start(Arc::new(PowerHub::new()))
            .unwrap_err();
        assert_eq!(err.feature, "power events");
    }
}
