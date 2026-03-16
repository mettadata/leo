use rust_decimal::Decimal;
use serde::Deserialize;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config file: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse config: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("invalid config: {0}")]
    Validation(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub exchange: ExchangeConfig,
    pub strategy: StrategyConfig,
    pub risk: RiskConfig,
    pub telegram: TelegramConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExchangeConfig {
    pub network: Network,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    Testnet,
    Mainnet,
}

impl Network {
    pub fn base_url(&self) -> &str {
        match self {
            Network::Testnet => "https://api.hyperliquid-testnet.xyz",
            Network::Mainnet => "https://api.hyperliquid.xyz",
        }
    }

    pub fn ws_url(&self) -> &str {
        match self {
            Network::Testnet => "wss://api.hyperliquid-testnet.xyz/ws",
            Network::Mainnet => "wss://api.hyperliquid.xyz/ws",
        }
    }

    /// Source identifier for EIP-712 phantom agent signing.
    /// "a" = mainnet, "b" = testnet
    pub fn agent_source(&self) -> &str {
        match self {
            Network::Mainnet => "a",
            Network::Testnet => "b",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StrategyConfig {
    pub min_funding_rate: Decimal,
    pub min_persistence_hours: u32,
    pub exit_threshold: Decimal,
    pub max_pairs: usize,
    pub lookback_window_hours: u32,
    pub rebalance_interval_hours: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RiskConfig {
    pub max_position_usd: Decimal,
    pub max_total_exposure_usd: Decimal,
    pub max_pairs: usize,
    pub max_margin_usage: f64,
    pub margin_warning: f64,
    pub auto_deleverage_at: f64,
    pub funding_flip_exit: bool,
    pub max_hourly_loss_usd: Decimal,
    pub max_daily_loss_usd: Decimal,
    pub max_consecutive_losses: u32,
    pub max_correlated_exposure: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TelegramConfig {
    pub enabled: bool,
}

impl Config {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let contents = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&contents)?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), ConfigError> {
        if self.risk.max_margin_usage <= 0.0 || self.risk.max_margin_usage > 1.0 {
            return Err(ConfigError::Validation(
                "max_margin_usage must be between 0 and 1".to_string(),
            ));
        }
        if self.risk.margin_warning >= self.risk.max_margin_usage {
            return Err(ConfigError::Validation(
                "margin_warning must be less than max_margin_usage".to_string(),
            ));
        }
        if self.risk.auto_deleverage_at <= self.risk.max_margin_usage {
            return Err(ConfigError::Validation(
                "auto_deleverage_at must be greater than max_margin_usage".to_string(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_default_config() {
        let config = Config::load("config/default.toml").expect("should load default config");
        assert_eq!(config.exchange.network, Network::Testnet);
        assert_eq!(config.risk.max_pairs, 5);
        assert!(config.risk.margin_warning < config.risk.max_margin_usage);
    }

    #[test]
    fn test_network_urls() {
        assert_eq!(
            Network::Testnet.base_url(),
            "https://api.hyperliquid-testnet.xyz"
        );
        assert_eq!(Network::Mainnet.base_url(), "https://api.hyperliquid.xyz");
    }

    #[test]
    fn test_network_agent_source() {
        assert_eq!(Network::Mainnet.agent_source(), "a");
        assert_eq!(Network::Testnet.agent_source(), "b");
    }

    #[test]
    fn test_invalid_margin_config() {
        let toml_str = r#"
            [exchange]
            network = "testnet"

            [strategy]
            min_funding_rate = 0.0001
            min_persistence_hours = 6
            exit_threshold = 0.0
            max_pairs = 5
            lookback_window_hours = 72
            rebalance_interval_hours = 4

            [risk]
            max_position_usd = 10000
            max_total_exposure_usd = 50000
            max_pairs = 5
            max_margin_usage = 0.70
            margin_warning = 0.80
            auto_deleverage_at = 0.90
            funding_flip_exit = true
            max_hourly_loss_usd = 500
            max_daily_loss_usd = 2000
            max_consecutive_losses = 3
            max_correlated_exposure = 0.60

            [telegram]
            enabled = false
        "#;

        let config: Config = toml::from_str(toml_str).unwrap();
        assert!(config.validate().is_err());
    }
}
