use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{debug, error, info, warn};

use crate::config::Network;

#[derive(Debug, Error)]
pub enum WsError {
    #[error("WebSocket connection failed: {0}")]
    Connection(String),
    #[error("WebSocket send failed: {0}")]
    Send(String),
    #[error("WebSocket closed")]
    Closed,
}

// --- Subscription Types ---

#[derive(Debug, Clone, Serialize)]
pub struct WsSubscription {
    pub method: String,
    pub subscription: WsChannel,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum WsChannel {
    #[serde(rename = "allMids")]
    AllMids,
    #[serde(rename = "l2Book")]
    L2Book { coin: String },
    #[serde(rename = "userEvents")]
    UserEvents { user: String },
}

// --- Incoming Message Types ---

#[derive(Debug, Clone, Deserialize)]
pub struct WsMessage {
    pub channel: String,
    pub data: serde_json::Value,
}

// --- WebSocket Manager ---

pub struct WsManager {
    network: Network,
}

impl WsManager {
    pub fn new(network: Network) -> Self {
        Self { network }
    }

    /// Connect to the WebSocket and return a channel receiver for incoming messages.
    /// Automatically handles reconnection.
    pub async fn connect(
        &self,
        subscriptions: Vec<WsChannel>,
    ) -> Result<mpsc::Receiver<WsMessage>, WsError> {
        let (tx, rx) = mpsc::channel(1024);
        let url = self.network.ws_url().to_string();
        let subs = subscriptions;

        tokio::spawn(async move {
            ws_loop(url, subs, tx).await;
        });

        Ok(rx)
    }
}

async fn ws_loop(url: String, subscriptions: Vec<WsChannel>, tx: mpsc::Sender<WsMessage>) {
    let mut retry_delay = std::time::Duration::from_secs(1);
    let max_retry_delay = std::time::Duration::from_secs(60);

    loop {
        info!(url = %url, "connecting to WebSocket");

        match connect_async(&url).await {
            Ok((ws_stream, _)) => {
                info!("WebSocket connected");
                retry_delay = std::time::Duration::from_secs(1);

                let (mut write, mut read) = ws_stream.split();

                // Send subscriptions
                for channel in &subscriptions {
                    let sub = WsSubscription {
                        method: "subscribe".to_string(),
                        subscription: channel.clone(),
                    };
                    let msg = serde_json::to_string(&sub).unwrap();
                    debug!(subscription = %msg, "subscribing");
                    if let Err(e) = write.send(Message::Text(msg.into())).await {
                        error!(error = %e, "failed to send subscription");
                        break;
                    }
                }

                // Read loop
                while let Some(msg_result) = read.next().await {
                    match msg_result {
                        Ok(Message::Text(text)) => {
                            match serde_json::from_str::<WsMessage>(&text) {
                                Ok(ws_msg) => {
                                    if tx.send(ws_msg).await.is_err() {
                                        info!("receiver dropped, shutting down WebSocket");
                                        return;
                                    }
                                }
                                Err(e) => {
                                    debug!(error = %e, text = %text, "failed to parse WS message");
                                }
                            }
                        }
                        Ok(Message::Ping(data)) => {
                            let _ = write.send(Message::Pong(data)).await;
                        }
                        Ok(Message::Close(_)) => {
                            warn!("WebSocket closed by server");
                            break;
                        }
                        Err(e) => {
                            error!(error = %e, "WebSocket read error");
                            break;
                        }
                        _ => {}
                    }
                }
            }
            Err(e) => {
                error!(error = %e, "WebSocket connection failed");
            }
        }

        // Reconnect with exponential backoff
        warn!(delay = ?retry_delay, "reconnecting WebSocket");
        tokio::time::sleep(retry_delay).await;
        retry_delay = (retry_delay * 2).min(max_retry_delay);

        if tx.is_closed() {
            info!("receiver dropped, stopping reconnection");
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_mids_subscription_serialization() {
        let sub = WsSubscription {
            method: "subscribe".to_string(),
            subscription: WsChannel::AllMids,
        };
        let json = serde_json::to_string(&sub).unwrap();
        assert!(json.contains("allMids"));
        assert!(json.contains("subscribe"));
    }

    #[test]
    fn test_l2_book_subscription_serialization() {
        let sub = WsSubscription {
            method: "subscribe".to_string(),
            subscription: WsChannel::L2Book {
                coin: "ETH".to_string(),
            },
        };
        let json = serde_json::to_string(&sub).unwrap();
        assert!(json.contains("l2Book"));
        assert!(json.contains("ETH"));
    }

    #[test]
    fn test_ws_message_deserialization() {
        let json = r#"{"channel":"allMids","data":{"mids":{"ETH":"2000.5"}}}"#;
        let msg: WsMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.channel, "allMids");
    }

    #[test]
    fn test_ws_manager_creation() {
        let mgr = WsManager::new(Network::Testnet);
        assert_eq!(mgr.network.ws_url(), "wss://api.hyperliquid-testnet.xyz/ws");
    }
}
