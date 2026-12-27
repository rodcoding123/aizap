use anyhow::Result;
use async_trait::async_trait;
use azp_core::{EventBusPort, HubEvent};
use futures_util::StreamExt;
use tokio::sync::broadcast;
use tracing::{info, warn};

/// Distributed multi-node EventBusPort backed by NATS / JetStream.
/// Publishes serialized `HubEvent`s to `azp.events.<subject>` and fans them out to local subscribers.
pub struct NatsEventBus {
    client: async_nats::Client,
    subject: String,
    local_tx: broadcast::Sender<HubEvent>,
}

impl NatsEventBus {
    pub async fn connect(nats_url: &str, hub_domain: &str) -> Result<Self> {
        let client = async_nats::connect(nats_url).await?;
        let clean_domain = hub_domain.replace(|c: char| !c.is_ascii_alphanumeric(), "_");
        let subject = format!("azp.events.{clean_domain}");
        let (local_tx, _) = broadcast::channel(4096);

        let mut sub = client.subscribe(subject.clone()).await?;
        let tx_clone = local_tx.clone();
        let subj_log = subject.clone();
        tokio::spawn(async move {
            info!(subject = %subj_log, "NATS EventBus subscription active");
            while let Some(msg) = sub.next().await {
                match serde_json::from_slice::<HubEvent>(&msg.payload) {
                    Ok(ev) => {
                        let _ = tx_clone.send(ev);
                    }
                    Err(e) => warn!(error = %e, "ignoring malformed HubEvent on NATS"),
                }
            }
        });

        Ok(Self {
            client,
            subject,
            local_tx,
        })
    }
}

#[async_trait]
impl EventBusPort for NatsEventBus {
    async fn publish(&self, event: HubEvent) -> Result<()> {
        let bytes = serde_json::to_vec(&event)?;
        self.client
            .publish(self.subject.clone(), bytes.into())
            .await?;
        Ok(())
    }

    fn subscribe(&self) -> broadcast::Receiver<HubEvent> {
        self.local_tx.subscribe()
    }
}
