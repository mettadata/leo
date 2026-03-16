use alloy::{
    primitives::{keccak256, Address, FixedBytes},
    signers::{local::PrivateKeySigner, Signer},
    sol,
    sol_types::{eip712_domain, SolStruct},
};
use thiserror::Error;

use crate::config::Network;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("failed to parse private key: {0}")]
    InvalidKey(String),
    #[error("signing failed: {0}")]
    SigningFailed(String),
    #[error("serialization failed: {0}")]
    Serialization(String),
}

sol! {
    #[derive(Debug)]
    struct Agent {
        string source;
        bytes32 connectionId;
    }
}

/// Wallet wrapper for Hyperliquid authentication.
#[derive(Clone)]
pub struct HyperliquidSigner {
    signer: PrivateKeySigner,
    network: Network,
}

impl HyperliquidSigner {
    pub fn new(private_key_hex: &str, network: Network) -> Result<Self, AuthError> {
        let key = private_key_hex.strip_prefix("0x").unwrap_or(private_key_hex);
        let signer: PrivateKeySigner = key
            .parse()
            .map_err(|e: alloy::signers::local::LocalSignerError| {
                AuthError::InvalidKey(e.to_string())
            })?;

        Ok(Self { signer, network })
    }

    /// Generate a new random wallet (useful for testnet).
    pub fn generate(network: Network) -> Self {
        Self {
            signer: PrivateKeySigner::random(),
            network,
        }
    }

    pub fn address(&self) -> Address {
        self.signer.address()
    }

    pub fn network(&self) -> Network {
        self.network
    }

    /// Sign an L1 action (orders, cancels, etc.) using the phantom agent scheme.
    ///
    /// 1. Serialize the action with MessagePack
    /// 2. Append timestamp (8 bytes BE) and vault flag
    /// 3. keccak256 to get connection_id
    /// 4. Sign Agent { source, connectionId } with EIP-712
    pub async fn sign_l1_action(
        &self,
        action: &impl serde::Serialize,
        timestamp: u64,
        vault_address: Option<Address>,
    ) -> Result<Signature712, AuthError> {
        let connection_id = compute_connection_id(action, timestamp, vault_address)?;

        let agent = Agent {
            source: self.network.agent_source().to_string(),
            connectionId: connection_id,
        };

        let domain = l1_domain();
        let signing_hash = agent.eip712_signing_hash(&domain);

        let sig = self
            .signer
            .sign_hash(&signing_hash)
            .await
            .map_err(|e| AuthError::SigningFailed(e.to_string()))?;

        Ok(Signature712 {
            r: sig.r(),
            s: sig.s(),
            v: if sig.v() { 28 } else { 27 },
        })
    }
}

/// EIP-712 domain for L1 actions (phantom agent).
/// Chain ID 1337, used for both mainnet and testnet.
fn l1_domain() -> alloy::sol_types::Eip712Domain {
    eip712_domain! {
        name: "Exchange",
        version: "1",
        chain_id: 1337,
        verifying_contract: Address::ZERO,
    }
}

/// Compute the connection ID for an L1 action.
/// connection_id = keccak256(msgpack(action) ++ timestamp_bytes ++ vault_flag)
fn compute_connection_id(
    action: &impl serde::Serialize,
    timestamp: u64,
    vault_address: Option<Address>,
) -> Result<FixedBytes<32>, AuthError> {
    let mut data =
        rmp_serde::to_vec_named(action).map_err(|e| AuthError::Serialization(e.to_string()))?;

    data.extend_from_slice(&timestamp.to_be_bytes());

    match vault_address {
        Some(addr) => {
            data.push(0x01);
            data.extend_from_slice(addr.as_slice());
        }
        None => {
            data.push(0x00);
        }
    }

    Ok(keccak256(&data))
}

/// Signature components for Hyperliquid API requests.
#[derive(Debug, Clone)]
pub struct Signature712 {
    pub r: alloy::primitives::U256,
    pub s: alloy::primitives::U256,
    pub v: u8,
}

impl Signature712 {
    /// Format as the JSON signature object Hyperliquid expects.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "r": format!("0x{:064x}", self.r),
            "s": format!("0x{:064x}", self.s),
            "v": self.v,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_wallet() {
        let signer = HyperliquidSigner::generate(Network::Testnet);
        let addr = signer.address();
        assert_ne!(addr, Address::ZERO);
        assert_eq!(signer.network(), Network::Testnet);
    }

    #[test]
    fn test_new_from_private_key() {
        // Known test private key (DO NOT use in production)
        let key = "0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80";
        let signer = HyperliquidSigner::new(key, Network::Testnet).unwrap();
        assert_ne!(signer.address(), Address::ZERO);
    }

    #[test]
    fn test_new_without_0x_prefix() {
        let key = "ac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80";
        let signer = HyperliquidSigner::new(key, Network::Testnet).unwrap();
        assert_ne!(signer.address(), Address::ZERO);
    }

    #[test]
    fn test_invalid_private_key() {
        let result = HyperliquidSigner::new("not_a_key", Network::Testnet);
        assert!(result.is_err());
    }

    #[test]
    fn test_connection_id_deterministic() {
        let action = serde_json::json!({"type": "order", "orders": []});
        let id1 = compute_connection_id(&action, 1000, None).unwrap();
        let id2 = compute_connection_id(&action, 1000, None).unwrap();
        assert_eq!(id1, id2);
    }

    #[test]
    fn test_connection_id_changes_with_timestamp() {
        let action = serde_json::json!({"type": "order"});
        let id1 = compute_connection_id(&action, 1000, None).unwrap();
        let id2 = compute_connection_id(&action, 2000, None).unwrap();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_connection_id_with_vault() {
        let action = serde_json::json!({"type": "order"});
        let vault = "0x1234567890123456789012345678901234567890"
            .parse::<Address>()
            .unwrap();
        let id_no_vault = compute_connection_id(&action, 1000, None).unwrap();
        let id_with_vault = compute_connection_id(&action, 1000, Some(vault)).unwrap();
        assert_ne!(id_no_vault, id_with_vault);
    }

    #[tokio::test]
    async fn test_sign_l1_action() {
        let signer = HyperliquidSigner::generate(Network::Testnet);
        let action = serde_json::json!({"type": "order", "orders": []});
        let sig = signer.sign_l1_action(&action, 1000, None).await.unwrap();
        assert!(sig.v == 27 || sig.v == 28);

        let json = sig.to_json();
        assert!(json["r"].as_str().unwrap().starts_with("0x"));
        assert!(json["s"].as_str().unwrap().starts_with("0x"));
    }

    #[test]
    fn test_l1_domain() {
        let domain = l1_domain();
        assert_eq!(domain.name.as_deref(), Some("Exchange"));
        assert_eq!(domain.version.as_deref(), Some("1"));
    }

    #[test]
    fn test_signature_json_format() {
        let sig = Signature712 {
            r: alloy::primitives::U256::from(1),
            s: alloy::primitives::U256::from(2),
            v: 27,
        };
        let json = sig.to_json();
        assert_eq!(json["v"], 27);
        assert!(json["r"].as_str().unwrap().len() == 66); // 0x + 64 hex chars
    }
}
