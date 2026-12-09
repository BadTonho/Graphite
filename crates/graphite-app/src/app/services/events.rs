use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{sync_channel, SyncSender},
    Arc,
};
struct Subscriber {
    sender: SyncSender<DocumentEvent>,
    cancellation: CancellationToken,
    overflow: Arc<AtomicBool>,
}
#[derive(Default)]
pub(crate) struct DocumentEventHub {
    known: HashMap<DocumentId, DocumentSnapshot>,
    subscribers: HashMap<u64, Subscriber>,
    next: u64,
}
impl DocumentEventHub {
    pub fn reap(&mut self) {
        self.subscribers
            .retain(|_, s| !s.cancellation.is_cancelled());
    }
    /// Whether anyone listens for document events. While no one does, nothing is recorded:
    /// a record copies the document's whole text, and edits would pay for it on every key.
    pub fn is_watched(&self) -> bool {
        self.subscribers
            .values()
            .any(|subscriber| !subscriber.cancellation.is_cancelled())
    }
    /// Starts over from `documents`, the documents open now, for a first subscriber after a
    /// time when no one listened and so nothing was recorded.
    fn restart(&mut self, documents: Vec<DocumentSnapshot>) {
        self.known.clear();
        for document in documents {
            if let Some(id) = document.id {
                self.known.insert(id, document);
            }
        }
    }
    #[cfg(test)]
    pub(crate) fn recorded(&self) -> usize {
        self.known.len()
    }
    pub fn needs_record(&self, id: DocumentId, document: &Document) -> bool {
        self.is_watched()
            && self.known.get(&id).is_none_or(|old| {
                old.version != Some(document.buffer.revision())
                    || old.dirty != document.is_dirty()
                    || old.read_only != document.buffer.is_read_only()
            })
    }
    pub fn record(&mut self, document: DocumentSnapshot) {
        let Some(id) = document.id else {
            return;
        };
        let event = match self.known.get(&id) {
            None => DocumentEvent::Opened(document.clone()),
            Some(old) if old != &document => DocumentEvent::Changed(document.clone()),
            _ => return,
        };
        self.known.insert(id, document);
        self.publish(event);
    }
    fn publish(&mut self, event: DocumentEvent) {
        self.subscribers.retain(|_, subscriber| {
            if subscriber.cancellation.is_cancelled() {
                return false;
            }
            if subscriber.sender.try_send(event.clone()).is_err() {
                subscriber.overflow.store(true, Ordering::Release);
                return false;
            }
            true
        });
    }
    pub fn reconcile(
        &mut self,
        live: std::collections::HashSet<DocumentId>,
        documents: Vec<DocumentSnapshot>,
    ) {
        for document in documents {
            self.record(document);
        }
        let closed: Vec<_> = self
            .known
            .keys()
            .filter(|id| !live.contains(id))
            .copied()
            .collect();
        for id in closed {
            if let Some(doc) = self.known.remove(&id) {
                self.publish(DocumentEvent::Closed(doc));
            }
        }
        self.reap();
    }
    pub fn subscribe(&mut self) -> ServiceResult<DocumentSubscription> {
        self.reap();
        if self.subscribers.len() >= 1024
            || self.known.len() > graphite_core_api::protocol::MAX_PENDING
        {
            return Err(ServiceError::Busy);
        }
        let (sender, receiver) = sync_channel(graphite_core_api::protocol::MAX_PENDING);
        for document in self.known.values() {
            sender
                .try_send(DocumentEvent::Opened(document.clone()))
                .map_err(|_| ServiceError::Busy)?;
        }
        self.next += 1;
        let cancellation = CancellationToken::default();
        let overflow = Arc::new(AtomicBool::new(false));
        self.subscribers.insert(
            self.next,
            Subscriber {
                sender,
                cancellation: cancellation.clone(),
                overflow: overflow.clone(),
            },
        );
        Ok(DocumentSubscription {
            id: self.next,
            receiver,
            cancellation,
            overflow,
        })
    }
}
impl App {
    /// Subscribes to document events, starting with an `Opened` event per open document.
    pub(crate) fn subscribe_document_events(&mut self) -> ServiceResult<DocumentSubscription> {
        if self.document_events.is_watched() {
            self.reconcile_document_events();
        } else {
            let documents = self
                .documents
                .iter()
                .filter_map(|document| snapshot_document(document.id, &document).ok())
                .collect();
            self.document_events.restart(documents);
        }
        self.document_events.subscribe()
    }
    pub(crate) fn reconcile_document_events(&mut self) {
        let live = self.documents.ids().collect();
        let updates = self
            .documents
            .iter()
            .filter(|document| self.document_events.needs_record(document.id, document))
            .filter_map(|document| snapshot_document(document.id, &document).ok())
            .collect();
        self.document_events.reconcile(live, updates);
    }
}
