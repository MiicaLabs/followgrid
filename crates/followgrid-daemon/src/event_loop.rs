//! The dedicated thread that owns all mutable state, and the event fan-out hub.

use crate::CommandReply;
use crate::error::{DaemonError, DaemonWarning};
use crate::orchestrator::Orchestrator;
use followgrid_domain::ApprovalSource;
use followgrid_os::{NetworkEvent, PowerEvent};
use followgrid_protocol::{Command, Event};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Neither collection can be left inconsistent by a panicking holder.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Delivers every event to every subscriber; a subscriber whose receiver is gone is dropped
/// on the next publish, so a closed window never blocks or leaks.
#[derive(Clone, Default)]
pub struct EventHub {
    subscribers: Arc<Mutex<Vec<Sender<Event>>>>,
}

impl EventHub {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn subscribe(&self) -> Receiver<Event> {
        let (tx, rx) = mpsc::channel();
        lock(&self.subscribers).push(tx);
        rx
    }

    pub fn publish(&self, event: &Event) {
        lock(&self.subscribers).retain(|tx| tx.send(event.clone()).is_ok());
    }

    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        lock(&self.subscribers).len()
    }
}

/// Non-fatal conditions collected for the UI.
#[derive(Clone, Default)]
pub(crate) struct Warnings {
    items: Arc<Mutex<Vec<DaemonWarning>>>,
}

impl Warnings {
    /// Stores each distinct warning once; a source's lost or restored notice replaces
    /// the opposite one for that source.
    pub(crate) fn push(&self, warning: DaemonWarning) {
        let mut items = lock(&self.items);
        let opposite = match &warning {
            DaemonWarning::CaptureSourceLost(source) => {
                Some(DaemonWarning::CaptureSourceRestored(*source))
            }
            DaemonWarning::CaptureSourceRestored(source) => {
                Some(DaemonWarning::CaptureSourceLost(*source))
            }
            _ => None,
        };
        if let Some(opposite) = opposite {
            items.retain(|item| *item != opposite);
        }
        if !items.contains(&warning) {
            items.push(warning);
        }
    }

    pub(crate) fn snapshot(&self) -> Vec<DaemonWarning> {
        lock(&self.items).clone()
    }
}

pub(crate) enum LoopMsg {
    Command {
        origin: ApprovalSource,
        command: Command,
        reply: Sender<Result<CommandReply, DaemonError>>,
    },
    Power(PowerEvent),
    Network(NetworkEvent),
    Shutdown(Sender<()>),
}

pub(crate) fn spawn(
    mut orchestrator: Orchestrator,
    rx: Receiver<LoopMsg>,
    tick: Duration,
) -> std::io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("followgrid-daemon".to_owned())
        .spawn(move || run(&mut orchestrator, &rx, tick))
}

/// How often an idle loop wakes to check whether maintenance is due.
const IDLE_WAKE: Duration = Duration::from_secs(3600);

fn run(orchestrator: &mut Orchestrator, rx: &Receiver<LoopMsg>, tick: Duration) {
    let mut last_pump = Instant::now();
    loop {
        let received = if orchestrator.is_pumping() {
            let wait = tick.saturating_sub(last_pump.elapsed());
            match rx.recv_timeout(wait) {
                Ok(msg) => Some(msg),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            last_pump = Instant::now();
            match rx.recv_timeout(IDLE_WAKE) {
                Ok(msg) => Some(msg),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        };
        match received {
            Some(LoopMsg::Command {
                origin,
                command,
                reply,
            }) => {
                let _ = reply.send(orchestrator.handle_command(origin, command));
            }
            Some(LoopMsg::Power(event)) => orchestrator.on_power(event),
            Some(LoopMsg::Network(event)) => orchestrator.on_network(event),
            Some(LoopMsg::Shutdown(ack)) => {
                orchestrator.finish();
                let _ = ack.send(());
                break;
            }
            None => {}
        }
        orchestrator.maintain_if_due();
        if orchestrator.is_pumping() && last_pump.elapsed() >= tick {
            orchestrator.pump();
            last_pump = Instant::now();
        }
    }
}

/// Bridges OS hubs to the loop. The hubs hold observers weakly, so the daemon keeps these alive.
pub(crate) struct Bridge {
    pub(crate) tx: Sender<LoopMsg>,
}

impl followgrid_os::PowerObserver for Bridge {
    fn on_power_event(&self, event: PowerEvent) {
        let _ = self.tx.send(LoopMsg::Power(event));
    }
}

impl followgrid_os::NetworkObserver for Bridge {
    fn on_network_event(&self, event: NetworkEvent) {
        let _ = self.tx.send(LoopMsg::Network(event));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fans_out_to_every_subscriber() {
        let hub = EventHub::new();
        let a = hub.subscribe();
        let b = hub.subscribe();
        hub.publish(&Event::MeetingStarted {
            meeting_id: "m1".into(),
            title: "Weekly sync".into(),
        });
        assert_eq!(a.try_recv().unwrap(), b.try_recv().unwrap());
    }

    #[test]
    fn drops_dead_subscribers() {
        let hub = EventHub::new();
        let keep = hub.subscribe();
        drop(hub.subscribe());
        assert_eq!(hub.subscriber_count(), 2);
        hub.publish(&Event::MeetingStopped {
            meeting_id: "m1".into(),
        });
        assert_eq!(hub.subscriber_count(), 1);
        assert!(keep.try_recv().is_ok());
    }
}
