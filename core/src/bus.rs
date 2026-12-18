//! Bus mínimo: lo que mandan las conexiones de chat llega al motor por un canal de tokio.
//! Tiene los mismos métodos que el `Bus` de StreamerHub que usan los conectores, sin overlays.

use crate::events::{ChatMessage, HubEvent, Platform, PlatformStatus};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

#[derive(Clone)]
pub struct Bus {
    tx: UnboundedSender<HubEvent>,
    status: Arc<Mutex<PlatformStatus>>,
}

impl Bus {
    pub fn new() -> (Self, UnboundedReceiver<HubEvent>) {
        let (tx, rx) = unbounded_channel();
        (Bus { tx, status: Arc::default() }, rx)
    }

    pub fn chat(&self, msg: ChatMessage) {
        let _ = self.tx.send(HubEvent::Chat(msg));
    }

    pub fn alert(&self, input: crate::alerts::AlertInput, chat: bool) {
        let _ = self.tx.send(HubEvent::Alert(crate::alerts::format(input), chat));
    }

    pub fn set_platform(&self, platform: Platform, connected: bool, error: impl Into<String>) {
        self.update_status(|st| st.set(platform, connected, error));
    }

    pub fn update_status(&self, f: impl FnOnce(&mut PlatformStatus)) {
        let status = {
            let mut st = self.status.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut st);
            st.clone()
        };
        let _ = self.tx.send(HubEvent::Status(status));
    }

    pub fn log(&self, line: impl Into<String>) {
        let _ = self.tx.send(HubEvent::Log(line.into()));
    }
}
