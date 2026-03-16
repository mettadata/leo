use reqwest::Client;
use thiserror::Error;
use tracing::{debug, instrument};

use crate::config::Network;

use super::auth::{HyperliquidSigner, Signature712};
use super::types::*;

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("API error: {0}")]
    Api(String),
    #[error("deserialization failed: {0}")]
    Deserialization(String),
    #[error("authentication error: {0}")]
    Auth(#[from] super::auth::AuthError),
}

/// Hyperliquid REST client for info (read-only) and exchange (authenticated) endpoints.
pub struct HyperliquidClient {
    http: Client,
    base_url: String,
    signer: Option<HyperliquidSigner>,
}

impl HyperliquidClient {
    /// Create a read-only client (no signing capability).
    pub fn new(network: Network) -> Self {
        Self {
            http: Client::new(),
            base_url: network.base_url().to_string(),
            signer: None,
        }
    }

    /// Create an authenticated client with signing capability.
    pub fn with_signer(network: Network, signer: HyperliquidSigner) -> Self {
        Self {
            http: Client::new(),
            base_url: network.base_url().to_string(),
            signer: Some(signer),
        }
    }

    /// Get the signer's address, if authenticated.
    pub fn address(&self) -> Option<alloy::primitives::Address> {
        self.signer.as_ref().map(|s| s.address())
    }

    // --- Info Endpoints (read-only, no auth) ---

    #[instrument(skip(self))]
    pub async fn all_mids(&self) -> Result<AllMids, ClientError> {
        self.info_request(&InfoRequest::AllMids).await
    }

    #[instrument(skip(self))]
    pub async fn meta(&self) -> Result<Meta, ClientError> {
        self.info_request(&InfoRequest::Meta).await
    }

    #[instrument(skip(self))]
    pub async fn spot_meta(&self) -> Result<SpotMeta, ClientError> {
        self.info_request(&InfoRequest::SpotMeta).await
    }

    #[instrument(skip(self))]
    pub async fn funding_history(
        &self,
        coin: &str,
        start_time: u64,
        end_time: Option<u64>,
    ) -> Result<Vec<FundingRate>, ClientError> {
        self.info_request(&InfoRequest::FundingHistory {
            coin: coin.to_string(),
            start_time,
            end_time,
        })
        .await
    }

    #[instrument(skip(self))]
    pub async fn candle_snapshot(
        &self,
        coin: &str,
        interval: &str,
        start_time: u64,
        end_time: Option<u64>,
    ) -> Result<Vec<Candle>, ClientError> {
        self.info_request(&InfoRequest::CandleSnapshot {
            req: CandleRequest {
                coin: coin.to_string(),
                interval: interval.to_string(),
                start_time,
                end_time,
            },
        })
        .await
    }

    #[instrument(skip(self))]
    pub async fn l2_book(&self, coin: &str) -> Result<L2Book, ClientError> {
        self.info_request(&InfoRequest::L2Book {
            coin: coin.to_string(),
        })
        .await
    }

    #[instrument(skip(self))]
    pub async fn clearinghouse_state(
        &self,
        user: &str,
    ) -> Result<ClearinghouseState, ClientError> {
        self.info_request(&InfoRequest::ClearinghouseState {
            user: user.to_string(),
        })
        .await
    }

    #[instrument(skip(self))]
    pub async fn open_orders(
        &self,
        user: &str,
    ) -> Result<Vec<serde_json::Value>, ClientError> {
        self.info_request(&InfoRequest::OpenOrders {
            user: user.to_string(),
        })
        .await
    }

    // --- Exchange Endpoints (authenticated) ---

    #[instrument(skip(self, orders))]
    pub async fn place_order(
        &self,
        orders: Vec<OrderWire>,
    ) -> Result<ExchangeResponse, ClientError> {
        let action = PlaceOrderAction::new(orders);
        self.exchange_request(&action).await
    }

    #[instrument(skip(self, cancels))]
    pub async fn cancel_order(
        &self,
        cancels: Vec<CancelWire>,
    ) -> Result<ExchangeResponse, ClientError> {
        let action = CancelAction::new(cancels);
        self.exchange_request(&action).await
    }

    // --- Internal ---

    async fn info_request<T: serde::de::DeserializeOwned>(
        &self,
        request: &InfoRequest,
    ) -> Result<T, ClientError> {
        let url = format!("{}/info", self.base_url);
        debug!(?request, "sending info request");

        let response = self.http.post(&url).json(request).send().await?;

        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(ClientError::Api(format!(
                "HTTP {}: {}",
                status, body
            )));
        }

        serde_json::from_str(&body).map_err(|e| {
            ClientError::Deserialization(format!("{}: body was: {}", e, &body[..body.len().min(500)]))
        })
    }

    async fn exchange_request(
        &self,
        action: &impl serde::Serialize,
    ) -> Result<ExchangeResponse, ClientError> {
        let signer = self
            .signer
            .as_ref()
            .ok_or_else(|| ClientError::Auth(super::auth::AuthError::InvalidKey(
                "no signer configured — use HyperliquidClient::with_signer()".to_string(),
            )))?;

        let timestamp = now_millis();
        let signature = signer.sign_l1_action(action, timestamp, None).await?;

        let url = format!("{}/exchange", self.base_url);
        let payload = build_exchange_payload(action, &signature, timestamp)?;

        debug!("sending exchange request");

        let response = self.http.post(&url).json(&payload).send().await?;
        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(ClientError::Api(format!(
                "HTTP {}: {}",
                status, body
            )));
        }

        serde_json::from_str(&body).map_err(|e| {
            ClientError::Deserialization(format!("{}: body was: {}", e, &body[..body.len().min(500)]))
        })
    }
}

fn build_exchange_payload(
    action: &impl serde::Serialize,
    signature: &Signature712,
    timestamp: u64,
) -> Result<serde_json::Value, ClientError> {
    let action_value = serde_json::to_value(action)
        .map_err(|e| ClientError::Deserialization(e.to_string()))?;

    Ok(serde_json::json!({
        "action": action_value,
        "nonce": timestamp,
        "signature": signature.to_json(),
        "vaultAddress": null,
    }))
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time went backwards")
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange::auth::HyperliquidSigner;
    use rust_decimal_macros::dec;

    #[test]
    fn test_create_read_only_client() {
        let client = HyperliquidClient::new(Network::Testnet);
        assert!(client.address().is_none());
    }

    #[test]
    fn test_create_authenticated_client() {
        let signer = HyperliquidSigner::generate(Network::Testnet);
        let addr = signer.address();
        let client = HyperliquidClient::with_signer(Network::Testnet, signer);
        assert_eq!(client.address(), Some(addr));
    }

    #[test]
    fn test_exchange_payload_structure() {
        let action = PlaceOrderAction::new(vec![OrderWire::limit_order(
            0,
            true,
            dec!(1000),
            dec!(1),
            TimeInForce::Gtc,
        )]);
        let sig = Signature712 {
            r: alloy::primitives::U256::from(1),
            s: alloy::primitives::U256::from(2),
            v: 27,
        };

        let payload = build_exchange_payload(&action, &sig, 1000).unwrap();
        assert!(payload["action"]["type"].as_str() == Some("order"));
        assert_eq!(payload["nonce"], 1000);
        assert!(payload["signature"]["r"].is_string());
        assert!(payload["vaultAddress"].is_null());
    }

    #[tokio::test]
    async fn test_place_order_requires_signer() {
        let client = HyperliquidClient::new(Network::Testnet);
        let result = client.place_order(vec![]).await;
        assert!(result.is_err());
    }
}
