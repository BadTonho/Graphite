//! Sends events from background threads to the event loop: finished file indexes, language
//! server and terminal wake-ups, source control results, command results and the rest of
//! [`UserEvent`]. The Vitral runtime connects once its loop runs; events sent before that wait
//! and are delivered in order when it connects.

use crate::app::accessibility::UserEvent;
use crate::app::vitral_host::VitralHostMessage;
use std::sync::{Arc, Mutex};

/// The event loop has stopped, as it does while the app exits.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Closed;

#[derive(Clone)]
pub(crate) enum EventProxy {
    /// Graphite's own winit event loop.
    Winit(winit::event_loop::EventLoopProxy<UserEvent>),
    /// The Vitral runtime.
    Vitral(VitralEvents),
}

impl EventProxy {
    pub(crate) fn send_event(&self, event: UserEvent) -> Result<(), Closed> {
        match self {
            EventProxy::Winit(proxy) => proxy.send_event(event).map_err(|_| Closed),
            EventProxy::Vitral(events) => events.send(event),
        }
    }
}

impl std::fmt::Debug for EventProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            EventProxy::Winit(_) => "EventProxy::Winit",
            EventProxy::Vitral(_) => "EventProxy::Vitral",
        })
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

type Sink = Box<dyn Fn(UserEvent) -> bool + Send>;

impl VitralEvents {
    /// Delivers events to the Vitral loop from now on, starting with those that waited.
    pub(crate) fn connect(&self, proxy: vitral::platform::ExtensionProxy) {
        self.connect_sink(Box::new(move |event| {
            proxy.send(VitralHostMessage::User(Box::new(event)))
        }));
    }

    fn connect_sink(&self, sink: Sink) {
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
        let proxy = EventProxy::Vitral(events.clone());
        assert_eq!(proxy.send_event(UserEvent::Wake), Ok(()));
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
        assert_eq!(got, ["Wake", "ScmRefresh", "LspWake"]);
        // Once the loop stops, senders learn it.
        open.store(false, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(proxy.send_event(UserEvent::Wake), Err(Closed));
    }
}
