use crate::models::HubEvent;
use crate::ports::EventBusPort;
use anyhow::Result;
use async_trait::async_trait;
use tokio::sync::broadcast;

pub struct InMemoryEventBus {
    tx: broadcast::Sender<HubEvent>,
}

impl InMemoryEventBus {
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity.max(64));
        Self { tx }
    }
}

impl Default for InMemoryEventBus {
    fn default() -> Self {
        Self::new(4096)
    }
}

#[async_trait]
impl EventBusPort for InMemoryEventBus {
    async fn publish(&self, event: HubEvent) -> Result<()> {
        let _ = self.tx.send(event);
        Ok(())
    }

    fn subscribe(&self) -> broadcast::Receiver<HubEvent> {
        self.tx.subscribe()
    }
}
