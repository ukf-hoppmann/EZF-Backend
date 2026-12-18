//! Transport-neutral, process-local event distribution for the API.
//!
//! Events are private by default: publishers must choose a session or user audience.
//! SSE is only an adapter over this hub; no transport-specific data is stored here.

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use rocket::tokio::sync::{broadcast, watch};

const EVENT_CHANNEL_CAPACITY: usize = 128;
const EVENT_HISTORY_CAPACITY: usize = 256;
const MAX_EVENT_PAYLOAD_BYTES: usize = 32 * 1024;

#[derive(Clone)]
pub(crate) struct BackendEventHub {
    inner: Arc<BackendEventHubInner>,
}

struct BackendEventHubInner {
    sender: broadcast::Sender<Arc<PublishedEvent>>,
    history: Mutex<VecDeque<Arc<PublishedEvent>>>,
    shutdown_sender: watch::Sender<bool>,
    session_controls: Mutex<HashMap<String, watch::Sender<bool>>>,
    shutting_down: AtomicBool,
    next_id: AtomicU64,
    process_epoch: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct BackendEvent {
    /// Process-epoch plus monotonically increasing sequence, serialized as a string for SSE.
    pub id: String,
    pub event_type: String,
    pub occurred_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    pub payload: Value,
}

#[derive(Debug, Clone)]
enum EventAudience {
    Session(String),
    User(String),
}

impl EventAudience {
    fn matches(&self, user_id: &str, session_id: &str) -> bool {
        match self {
            Self::Session(expected) => expected == session_id,
            Self::User(expected) => expected == user_id,
        }
    }
}

#[derive(Debug)]
pub(crate) struct PublishedEvent {
    pub event: BackendEvent,
    sequence: u64,
    audience: EventAudience,
}

pub(crate) struct EventSubscription {
    pub replay: Vec<BackendEvent>,
    pub history_gap: bool,
    pub checkpoint_id: String,
    pub receiver: broadcast::Receiver<Arc<PublishedEvent>>,
    pub shutdown: watch::Receiver<bool>,
    pub session_closed: watch::Receiver<bool>,
    pub user_id: String,
    pub session_id: String,
    pub watermark: u64,
}

#[derive(Debug)]
pub(crate) enum EventReceive {
    Event(BackendEvent),
    Lagged(u64),
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EventHubError {
    ShuttingDown,
    InvalidAudience,
    InvalidEventType,
    PayloadSerializationFailed,
    PayloadTooLarge { actual_bytes: usize, max_bytes: usize },
}

impl std::fmt::Display for EventHubError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ShuttingDown => write!(f, "event hub is shutting down"),
            Self::InvalidAudience => write!(f, "event audience must not be empty"),
            Self::InvalidEventType => write!(f, "event type contains unsupported characters"),
            Self::PayloadSerializationFailed => write!(f, "event payload could not be serialized as JSON"),
            Self::PayloadTooLarge { actual_bytes, max_bytes } => write!(
                f,
                "event payload is {actual_bytes} bytes; maximum is {max_bytes} bytes"
            ),
        }
    }
}

impl std::error::Error for EventHubError {}

impl Default for BackendEventHub {
    fn default() -> Self {
        let (sender, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        let (shutdown_sender, _) = watch::channel(false);
        Self {
            inner: Arc::new(BackendEventHubInner {
                sender,
                history: Mutex::new(VecDeque::with_capacity(EVENT_HISTORY_CAPACITY)),
                shutdown_sender,
                session_controls: Mutex::new(HashMap::new()),
                shutting_down: AtomicBool::new(false),
                next_id: AtomicU64::new(0),
                process_epoch: uuid::Uuid::new_v4().to_string(),
            }),
        }
    }
}

impl BackendEventHub {
    /// Publishes an event to all tabs/connections sharing the authenticated backend session.
    pub(crate) fn publish_to_session(
        &self,
        session_id: &str,
        event_type: &str,
        job_id: Option<String>,
        payload: Value,
    ) -> Result<BackendEvent, EventHubError> {
        self.publish(EventAudience::Session(session_id.to_owned()), event_type, job_id, payload)
    }

    /// Publishes an event to all active backend sessions belonging to one authenticated user.
    /// Use this only when cross-session delivery is explicitly intended.
    #[allow(dead_code)]
    pub(crate) fn publish_to_user(
        &self,
        user_id: &str,
        event_type: &str,
        job_id: Option<String>,
        payload: Value,
    ) -> Result<BackendEvent, EventHubError> {
        self.publish(EventAudience::User(user_id.to_owned()), event_type, job_id, payload)
    }

    fn publish(
        &self,
        audience: EventAudience,
        event_type: &str,
        job_id: Option<String>,
        payload: Value,
    ) -> Result<BackendEvent, EventHubError> {
        if self.inner.shutting_down.load(Ordering::Acquire) {
            return Err(EventHubError::ShuttingDown);
        }

        let audience_is_empty = match &audience {
            EventAudience::Session(value) | EventAudience::User(value) => value.trim().is_empty(),
        };
        if audience_is_empty {
            return Err(EventHubError::InvalidAudience);
        }

        if event_type.is_empty() ||
            !event_type.bytes().all(|byte|
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
            )
        {
            return Err(EventHubError::InvalidEventType);
        }

        let payload_bytes = serde_json::to_vec(&payload)
            .map_err(|_| EventHubError::PayloadSerializationFailed)?;
        if payload_bytes.len() > MAX_EVENT_PAYLOAD_BYTES {
            return Err(EventHubError::PayloadTooLarge {
                actual_bytes: payload_bytes.len(),
                max_bytes: MAX_EVENT_PAYLOAD_BYTES,
            });
        }

        let event = {
            let mut history = self.inner.history.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            // Serialize sequence assignment, history insertion and broadcast send so concurrent
            // publishers cannot reorder event IDs between the replay buffer and live receivers.
            if self.inner.shutting_down.load(Ordering::Acquire) {
                return Err(EventHubError::ShuttingDown);
            }
            let sequence = self.inner.next_id.fetch_add(1, Ordering::Relaxed) + 1;
            let event = BackendEvent {
                id: format!("{}:{sequence}", self.inner.process_epoch),
                event_type: event_type.to_owned(),
                occurred_at: Utc::now(),
                job_id,
                payload,
            };
            let published = Arc::new(PublishedEvent {
                event: event.clone(),
                sequence,
                audience,
            });
            history.push_back(Arc::clone(&published));
            while history.len() > EVENT_HISTORY_CAPACITY {
                history.pop_front();
            }
            // A missing receiver is expected: the bounded history still supports a later reconnect.
            let _ = self.inner.sender.send(published);
            event
        };
        Ok(event)
    }

    /// Creates a subscription at an exact history boundary. The receiver is registered while
    /// holding the publish/history lock, so the checkpoint plus replay cover everything before
    /// that boundary and live delivery starts strictly after it.
    pub(crate) fn subscribe(
        &self,
        user_id: &str,
        session_id: &str,
        last_event_id: Option<&str>,
    ) -> EventSubscription {
        let shutdown = self.inner.shutdown_sender.subscribe();
        let session_closed = {
            let mut controls = self.inner.session_controls.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            controls
                .entry(session_id.to_owned())
                .or_insert_with(|| watch::channel(false).0)
                .subscribe()
        };
        // Publishers take this same history lock until the broadcast send completes. Registering
        // the receiver while holding it gives the snapshot a precise boundary: replay covers all
        // events up to latest_id, and the receiver sees only later events.
        let history = self.inner.history.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let oldest_id = history.front().map(|item| item.sequence);
        let latest_id = history.back().map(|item| item.sequence).unwrap_or(0);
        let parsed_cursor = last_event_id.and_then(|cursor| {
            let (epoch, sequence) = cursor.split_once(':')?;
            if epoch != self.inner.process_epoch {
                return None;
            }
            sequence.parse::<u64>().ok()
        });
        let history_gap = last_event_id.is_some_and(|_| {
            parsed_cursor.is_none_or(|cursor| {
                cursor > latest_id || oldest_id.is_some_and(|oldest| cursor < oldest.saturating_sub(1))
            })
        });
        // A cursor that cannot be replayed must never receive a partial suffix of the
        // retained history. In particular, replaying the retained tail after detecting a
        // history gap would make the client process an incomplete event sequence as if it
        // were complete. The caller emits `resync_required` with `checkpoint_id` instead.
        let replay = if history_gap {
            Vec::new()
        } else {
            parsed_cursor
                .map(|cursor| {
                    history
                        .iter()
                        .filter(|item| item.sequence > cursor && item.sequence <= latest_id
                            && item.audience.matches(user_id, session_id))
                        .map(|item| item.event.clone())
                        .collect()
                })
                .unwrap_or_default()
        };
        let receiver = self.inner.sender.subscribe();
        let checkpoint_id = format!("{}:{latest_id}", self.inner.process_epoch);

        // Sequence values are meaningful only within this process epoch. When the supplied
        // cursor belongs to another epoch (or cannot be parsed), reset the receive watermark
        // rather than comparing unrelated sequence spaces. A valid same-epoch cursor, even
        // one requiring resynchronization, is anchored at the current history boundary.
        let watermark = if last_event_id.is_some() && parsed_cursor.is_none() {
            0
        } else {
            latest_id
        };

        EventSubscription {
            replay,
            history_gap,
            checkpoint_id,
            receiver,
            shutdown,
            session_closed,
            user_id: user_id.to_owned(),
            session_id: session_id.to_owned(),
            // The receiver was registered under the history lock, so all events through this
            // snapshot are represented by replay/checkpoint and only later events arrive live.
            watermark,
        }
    }

    pub(crate) async fn receive_for_identity(
        receiver: &mut broadcast::Receiver<Arc<PublishedEvent>>,
        user_id: &str,
        session_id: &str,
        watermark: &mut u64,
    ) -> EventReceive {
        loop {
            match receiver.recv().await {
                Ok(published) => {
                    let sequence = published.sequence;
                    if sequence <= *watermark {
                        continue;
                    }
                    *watermark = sequence;
                    if published.audience.matches(user_id, session_id) {
                        return EventReceive::Event(published.event.clone());
                    }
                }
                Err(broadcast::error::RecvError::Lagged(count)) => return EventReceive::Lagged(count),
                Err(broadcast::error::RecvError::Closed) => return EventReceive::Closed,
            }
        }
    }

    /// Returns a cursor at the latest fully published event. Used after a live receiver lag so
    /// clients can advance their Last-Event-ID past the events they must resynchronize.
    pub(crate) fn current_cursor(&self) -> (String, u64) {
        let history = self.inner.history.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let sequence = history.back().map(|item| item.sequence).unwrap_or(0);
        (format!("{}:{sequence}", self.inner.process_epoch), sequence)
    }

    /// Closes all currently connected SSE streams for a backend session.
    /// Called by the authentication session store on logout, expiry or revocation.
    pub(crate) fn revoke_session(&self, session_id: &str) {
        if let Some(sender) = self.inner.session_controls.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(session_id)
        {
            sender.send_replace(true);
        }
    }

    pub(crate) fn shutdown(&self) {
        let _history = self.inner.history.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !self.inner.shutting_down.swap(true, Ordering::AcqRel) {
            self.inner.shutdown_sender.send_replace(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn events_are_replayed_only_to_the_matching_session() {
        let hub = BackendEventHub::default();
        let published = hub
            .publish_to_session("session-a", "process.updated", None, json!({"id": "p1"}))
            .unwrap();

        let cursor = format!("{}:0", published.id.split_once(':').unwrap().0);
        let matching = hub.subscribe("user-a", "session-a", Some(&cursor));
        let other_session = hub.subscribe("user-a", "session-b", Some(&cursor));

        assert_eq!(matching.replay.len(), 1);
        assert_eq!(matching.replay[0].id, published.id);
        assert!(other_session.replay.is_empty());
    }

    #[test]
    fn first_subscription_uses_a_checkpoint_without_replaying_old_events() {
        let hub = BackendEventHub::default();
        let earlier = hub
            .publish_to_session("session-a", "process.updated", None, json!({"n": 1}))
            .unwrap();
        let mut subscription = hub.subscribe("user-a", "session-a", None);

        assert!(subscription.replay.is_empty());
        assert_eq!(subscription.checkpoint_id, earlier.id);

        let later = hub
            .publish_to_session("session-a", "process.updated", None, json!({"n": 2}))
            .unwrap();
        let received = subscription.receiver.try_recv().unwrap();
        assert_eq!(received.event.id, later.id);
    }

    #[test]
    fn user_events_can_be_replayed_across_sessions_of_the_same_user() {
        let hub = BackendEventHub::default();
        let published = hub.publish_to_user("user-a", "notification.created", None, json!({"id": 7})).unwrap();
        let cursor = format!("{}:0", published.id.split_once(':').unwrap().0);

        assert_eq!(hub.subscribe("user-a", "session-a", Some(&cursor)).replay.len(), 1);
        assert!(hub.subscribe("user-b", "session-b", Some(&cursor)).replay.is_empty());
    }


    #[test]
    fn cursor_from_another_process_epoch_requires_resynchronization() {
        let hub = BackendEventHub::default();
        hub.publish_to_session("session-a", "process.updated", None, json!({})).unwrap();
        let subscription = hub.subscribe("user-a", "session-a", Some("previous-process:17"));
        assert!(subscription.history_gap);
        assert!(subscription.replay.is_empty());
        assert_eq!(subscription.watermark, 0);
    }

    #[test]
    fn future_cursor_requires_resynchronization_without_skipping_future_events() {
        let hub = BackendEventHub::default();
        let published = hub
            .publish_to_session("session-a", "process.updated", None, json!({}))
            .unwrap();
        let epoch = published.id.split_once(':').unwrap().0;
        let future_cursor = format!("{epoch}:999");

        let subscription = hub.subscribe("user-a", "session-a", Some(&future_cursor));
        assert!(subscription.history_gap);
        assert!(subscription.replay.is_empty());
        // A syntactically valid cursor from this epoch is anchored at the current
        // boundary, not at the future sequence supplied by the client.
        assert_eq!(subscription.watermark, 1);
    }

    #[test]
    fn invalid_event_types_and_oversized_payloads_are_rejected() {
        let hub = BackendEventHub::default();
        assert!(matches!(
            hub.publish_to_session("session-a", "bad\nevent", None, json!({})),
            Err(EventHubError::InvalidEventType)
        ));
        let large_payload = json!({"content": "x".repeat(MAX_EVENT_PAYLOAD_BYTES + 1)});
        assert!(matches!(
            hub.publish_to_session("session-a", "job.progress", None, large_payload),
            Err(EventHubError::PayloadTooLarge { .. })
        ));
    }

    #[test]
    fn cursor_older_than_retained_history_requires_resynchronization() {
        let hub = BackendEventHub::default();
        let first = hub.publish_to_session("session-a", "process.updated", None, json!({"n": 0})).unwrap();
        let cursor = first.id.clone();
        for n in 1..=(EVENT_HISTORY_CAPACITY + 1) {
            hub.publish_to_session("session-a", "process.updated", None, json!({"n": n})).unwrap();
        }

        let subscription = hub.subscribe("user-a", "session-a", Some(&cursor));
        assert!(subscription.history_gap);
        assert!(subscription.replay.is_empty());
    }

    #[test]
    fn revoking_a_session_signals_its_subscribers() {
        let hub = BackendEventHub::default();
        let subscription = hub.subscribe("user-a", "session-a", None);
        hub.revoke_session("session-a");
        assert!(*subscription.session_closed.borrow());
    }

    #[test]
    fn shutdown_rejects_new_events() {
        let hub = BackendEventHub::default();
        hub.shutdown();
        assert!(matches!(
            hub.publish_to_session("session-a", "process.updated", None, json!({})),
            Err(EventHubError::ShuttingDown)
        ));
    }
}
