//! Sends events from background threads to the event loop: finished file indexes, language
//! server and terminal wake-ups, source control results, command results and the rest of
//! [`UserEvent`]. The loop connects once it runs; events sent before that wait
//! and are delivered in order when it connects.

use crate::app::user_event::UserEvent;
use crate::app::vitral_host::VitralHostMessage;
use std::sync::{Arc, Mutex};

/// The event loop has stopped, as it does while the app exits.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Closed;

/// Sends events to the Vitral runtime's loop, waiting until it runs.
#[derive(Clone)]
pub(crate) struct EventProxy(VitralEvents);

impl EventProxy {
    pub(crate) fn new(events: VitralEvents) -> Self {
        Self(events)
    }

    pub(crate) fn send_event(&self, event: UserEvent) -> Result<(), Closed> {
        self.0.send(event)
    }
}

impl std::fmt::Debug for EventProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EventProxy")
    }
}

/// Where events go in the Vitral runtime: its loop, once connected.
#[derive(Clone, Default)]
pub(crate) struct VitralEvents {
    state: Arc<Mutex<VitralState>>,
}

#[derive(Default)]
struct VitralState {
    sink: Option<Sink>,
    pending: Vec<UserEvent>,
}

pub(crate) type Sink = Box<dyn Fn(UserEvent) -> bool + Send>;

impl VitralEvents {
    /// Delivers events to the Vitral loop from now on, starting with those that waited.
    pub(crate) fn connect(&self, proxy: vitral::platform::ExtensionProxy) {
        self.connect_sink(Box::new(move |event| {
            proxy.send(VitralHostMessage::User(Box::new(event)))
        }));
    }

    /// Delivers events to `sink` from now on, starting with those that waited.
    pub(crate) fn connect_sink(&self, sink: Sink) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        for event in std::mem::take(&mut state.pending) {
            sink(event);
        }
        state.sink = Some(sink);
    }

    fn send(&self, event: UserEvent) -> Result<(), Closed> {
        let Ok(mut state) = self.state.lock() else {
            return Err(Closed);
        };
        match &state.sink {
            Some(sink) => sink(event).then_some(()).ok_or(Closed),
            None => {
                state.pending.push(event);
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn name(event: &UserEvent) -> String {
        format!("{event:?}")
    }

    #[test]
    fn events_sent_before_the_loop_runs_wait_and_arrive_in_order() {
        let events = VitralEvents::default();
        let proxy = EventProxy::new(events.clone());
        assert_eq!(proxy.send_event(UserEvent::FileIndexStale), Ok(()));
        assert_eq!(proxy.send_event(UserEvent::ScmRefresh), Ok(()));
        let (sender, received) = mpsc::channel();
        let open = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let still_open = open.clone();
        events.connect_sink(Box::new(move |event| {
            let _ = sender.send(name(&event));
            still_open.load(std::sync::atomic::Ordering::SeqCst)
        }));
        assert_eq!(proxy.send_event(UserEvent::LspWake), Ok(()));
        let got: Vec<String> = received.try_iter().collect();
        assert_eq!(got, ["FileIndexStale", "ScmRefresh", "LspWake"]);
        // Once the loop stops, senders learn it.
        open.store(false, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(proxy.send_event(UserEvent::FileIndexStale), Err(Closed));
    }
}
