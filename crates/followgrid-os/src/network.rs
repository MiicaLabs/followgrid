//! Connectivity notifications and a lightweight reachability probe.
//!
//! Native reachability hooks are stubs for now. Until they exist, callers can
//! poll [`probe`] and feed the result to [`NetworkHub::report`], which only
//! broadcasts on a state change.

use std::io;
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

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
    last: Mutex<Option<NetworkEvent>>,
}

impl NetworkHub {
    pub fn new() -> Self {
        Self {
            observers: Registry::new(),
            last: Mutex::new(None),
        }
    }

    pub fn subscribe(&self, observer: Arc<dyn NetworkObserver>) {
        self.observers.subscribe(&observer);
    }

    /// Delivers `event` to every live subscriber, even if the state did not change.
    pub fn broadcast(&self, event: NetworkEvent) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(event);
        for observer in self.observers.live() {
            observer.on_network_event(event);
        }
    }

    /// Broadcasts only when the state differs from the last one seen (the first
    /// report always counts). Returns whether a broadcast happened.
    pub fn report(&self, event: NetworkEvent) -> bool {
        let changed = *self.last.lock().unwrap_or_else(PoisonError::into_inner) != Some(event);
        if changed {
            self.broadcast(event);
        }
        changed
    }

    pub fn current(&self) -> Option<NetworkEvent> {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner)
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

/// Opens a TCP connection; injectable so probes are testable without a network.
pub trait TcpProbe: Send + Sync {
    fn connect(&self, addr: SocketAddr, timeout: Duration) -> io::Result<()>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct TcpConnector;

impl TcpProbe for TcpConnector {
    fn connect(&self, addr: SocketAddr, timeout: Duration) -> io::Result<()> {
        TcpStream::connect_timeout(&addr, timeout).map(drop)
    }
}

/// `Online` as soon as one target accepts a connection within `timeout`.
/// Targets are literal addresses so the probe never depends on DNS.
pub fn probe(connector: &dyn TcpProbe, targets: &[SocketAddr], timeout: Duration) -> NetworkEvent {
    if targets
        .iter()
        .any(|addr| connector.connect(*addr, timeout).is_ok())
    {
        NetworkEvent::Online
    } else {
        NetworkEvent::Offline
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<NetworkEvent>>);

    impl NetworkObserver for Recorder {
        fn on_network_event(&self, event: NetworkEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    struct FakeProbe {
        reachable: SocketAddr,
    }

    impl TcpProbe for FakeProbe {
        fn connect(&self, addr: SocketAddr, _timeout: Duration) -> io::Result<()> {
            if addr == self.reachable {
                Ok(())
            } else {
                Err(io::ErrorKind::TimedOut.into())
            }
        }
    }

    fn addr(s: &str) -> SocketAddr {
        s.parse().unwrap()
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
        assert_eq!(hub.current(), Some(NetworkEvent::Online));
    }

    #[test]
    fn report_only_broadcasts_changes() {
        let hub = NetworkHub::new();
        let rec = Arc::new(Recorder::default());
        hub.subscribe(rec.clone());

        assert!(hub.report(NetworkEvent::Online));
        assert!(!hub.report(NetworkEvent::Online));
        assert!(hub.report(NetworkEvent::Offline));

        assert_eq!(
            *rec.0.lock().unwrap(),
            vec![NetworkEvent::Online, NetworkEvent::Offline]
        );
    }

    #[test]
    fn probe_is_online_when_any_target_answers() {
        let fake = FakeProbe {
            reachable: addr("10.0.0.2:443"),
        };
        let targets = [addr("10.0.0.1:443"), addr("10.0.0.2:443")];
        assert_eq!(
            probe(&fake, &targets, Duration::from_millis(10)),
            NetworkEvent::Online
        );
        assert_eq!(
            probe(&fake, &targets[..1], Duration::from_millis(10)),
            NetworkEvent::Offline
        );
        assert_eq!(
            probe(&fake, &[], Duration::from_millis(10)),
            NetworkEvent::Offline
        );
    }

    #[test]
    fn tcp_connector_against_local_listener() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap();
        let timeout = Duration::from_secs(1);
        assert_eq!(probe(&TcpConnector, &[open], timeout), NetworkEvent::Online);

        drop(listener);
        assert_eq!(
            probe(&TcpConnector, &[open], timeout),
            NetworkEvent::Offline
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
