//! Ported from Afraim72.Core/AppEvents.cs — broadcast bus the UI subscribes to.
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "event", content = "data")]
pub enum AppEvent {
    ItemAdded {
        id: String,
        name: String,
    },
    ItemStateChanged {
        id: String,
        state: String,
    },
    ItemProgress {
        id: String,
        received: i64,
        total: i64,
    },
    ItemFinished {
        id: String,
        path: String,
    },
    ItemFailed {
        id: String,
        error: String,
    },
    ItemRemoved {
        id: String,
    },
    /// Extension rpc "moveRename" (R2-03) — the item's file was really moved/renamed
    /// on disk and the record updated; `path` is the new full destination path.
    ItemMoved {
        id: String,
        path: String,
    },
    BridgeStarted {
        port: i32,
    },
    BridgeStopped,
    Message {
        text: String,
    },
    /// Extension rpc "hideToTray" — the window owner (webui/desktop shell) hides to tray.
    /// Core only publishes the request; it never owns a window (honest reply side).
    HideRequested,
    /// Native-messaging/protocol launch `{"type":"show"}` — starts/raises the app.
    ShowRequested,
    /// Extension rpc "appExit" — the host loop closes the window, drops the tray, exits.
    ExitRequested,
}

pub struct AppEvents {
    tx: Mutex<Vec<Sender<AppEvent>>>,
    /// R5-TR-D (item 46): NAMED consumers — a shell that answers HideRequested/
    /// ExitRequested registers itself with an explicit tag, so the bridge can report
    /// honestly whether a real consumer is attached (`delivered:true`). The legacy
    /// anonymous `subscribe()` (webui keep-alive, engine) is deliberately NOT counted.
    named: Mutex<Vec<(String, Sender<AppEvent>)>>,
}

impl Default for AppEvents {
    fn default() -> Self {
        Self {
            tx: Mutex::new(Vec::new()),
            named: Mutex::new(Vec::new()),
        }
    }
}

impl AppEvents {
    pub fn subscribe(&self) -> Receiver<AppEvent> {
        let (tx, rx) = channel();
        self.tx.lock().unwrap().push(tx);
        rx
    }
    /// R5-TR-D (item 46): subscribe under an explicit consumer tag (e.g. "webui-shell").
    /// Named subscribers receive EVERY event exactly like anonymous ones; the only
    /// difference is that their presence is observable via `named_consumer_count`.
    pub fn subscribe_named(&self, tag: &str) -> Receiver<AppEvent> {
        let (tx, rx) = channel();
        self.named.lock().unwrap().push((tag.to_string(), tx));
        rx
    }
    /// R5-TR-D (item 46): how many NAMED consumers with this tag are attached.
    /// Counting only (no probe events are injected into the bus); dead receivers are
    /// pruned by publish()'s retain discipline, so a count taken right AFTER a publish
    /// (the hideToTray order: publish first, then count) reflects live consumers.
    pub fn named_consumer_count(&self, tag: &str) -> usize {
        self.named
            .lock()
            .unwrap()
            .iter()
            .filter(|(t, _)| t == tag)
            .count()
    }
    /// Total number of named consumers regardless of tag (hideToTray honesty check).
    pub fn named_consumers_total(&self) -> usize {
        self.named.lock().unwrap().len()
    }
    pub fn publish(&self, ev: AppEvent) {
        self.tx
            .lock()
            .unwrap()
            .retain(|tx| tx.send(ev.clone()).is_ok());
        // named consumers are real consumers of the same bus — they get every event too
        self.named
            .lock()
            .unwrap()
            .retain(|(_, tx)| tx.send(ev.clone()).is_ok());
    }
}
