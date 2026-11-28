//! Connectivity notifications. The native reachability hooks are stubs for now.

use std::sync::Arc;

use crate::error::{NATIVE_HOOK_PENDING, Unsupported};
use crate::hub::Registry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkEvent {
    Online,
    Offline,
}

pub trait NetworkObserver: Send + Sync {
    fn on_network_event(&self, event: NetworkEvent);
}

/// Fan-out of connectivity events. Subscribers are held weakly: keep your own
/// `Arc` for as long as you want events.
pub struct NetworkHub {
    observers: Registry<dyn NetworkObserver>,
}

impl NetworkHub {
    pub fn new() -> Self {
        Self {
            observers: Registry::new(),
        }
    }

    pub fn subscribe(&self, observer: Arc<dyn NetworkObserver>) {
        self.observers.subscribe(&observer);
    }

    pub fn broadcast(&self, event: NetworkEvent) {
        for observer in self.observers.live() {
            observer.on_network_event(event);
        }
    }

    pub fn subscriber_count(&self) -> usize {
        self.observers.len()
    }
}

impl Default for NetworkHub {
    fn default() -> Self {
        Self::new()
    }
}

/// Platform source of connectivity events; see [`crate::power::PowerWatcher`].
pub trait NetworkWatcher: Send + Sync {
    fn start(&self, hub: Arc<NetworkHub>) -> Result<(), Unsupported>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct PlatformNetworkWatcher;

impl NetworkWatcher for PlatformNetworkWatcher {
    // Real hooks (SCNetworkReachability on macOS, NLM on Windows) need FFI.
    fn start(&self, _hub: Arc<NetworkHub>) -> Result<(), Unsupported> {
        Err(Unsupported::new("network events", NATIVE_HOOK_PENDING))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<NetworkEvent>>);

    impl NetworkObserver for Recorder {
        fn on_network_event(&self, event: NetworkEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    #[test]
    fn fans_out_and_prunes_dead_subscribers() {
        let hub = NetworkHub::new();
        let a = Arc::new(Recorder::default());
        hub.subscribe(a.clone());
        hub.subscribe(Arc::new(Recorder::default()));

        hub.broadcast(NetworkEvent::Offline);
        hub.broadcast(NetworkEvent::Online);

        assert_eq!(hub.subscriber_count(), 1);
        assert_eq!(
            *a.0.lock().unwrap(),
            vec![NetworkEvent::Offline, NetworkEvent::Online]
        );
    }

    #[test]
    fn platform_watcher_reports_unsupported() {
        let err = PlatformNetworkWatcher
            .start(Arc::new(NetworkHub::new()))
            .unwrap_err();
        assert_eq!(err.feature, "network events");
    }
}
