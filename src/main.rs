mod backtest;
mod config;
mod data;
mod exchange;
mod execution;
mod risk;
mod strategy;

use config::Config;
use data::Store;
use exchange::{HyperliquidClient, HyperliquidSigner};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("leo=info")),
        )
        .init();

    // Load environment variables
    if let Err(e) = dotenvy::dotenv() {
        info!(error = %e, ".env file not found, using environment");
    }

    // Load config
    let config = match Config::load("config/default.toml") {
        Ok(c) => c,
        Err(e) => {
            error!(error = %e, "failed to load config");
            std::process::exit(1);
        }
    };

    info!(network = ?config.exchange.network, "leo starting");

    // Create exchange client
    let client = match std::env::var("HYPERLIQUID_PRIVATE_KEY") {
        Ok(key) => {
            let signer = match HyperliquidSigner::new(&key, config.exchange.network) {
                Ok(s) => s,
                Err(e) => {
                    error!(error = %e, "failed to create signer");
                    std::process::exit(1);
                }
            };
            info!(address = %signer.address(), "authenticated");
            HyperliquidClient::with_signer(config.exchange.network, signer)
        }
        Err(_) => {
            info!("no private key found, running in read-only mode");
            HyperliquidClient::new(config.exchange.network)
        }
    };

    // Initialize data store
    let _store = match Store::open("leo.db") {
        Ok(s) => s,
        Err(e) => {
            error!(error = %e, "failed to open database");
            std::process::exit(1);
        }
    };

    // Fetch and display current mid-prices as a connectivity test
    match client.all_mids().await {
        Ok(mids) => {
            info!(pairs = mids.len(), "connected — fetched mid-prices");
        }
        Err(e) => {
            error!(error = %e, "failed to fetch mid-prices");
        }
    }

    info!("leo initialized successfully");
}
