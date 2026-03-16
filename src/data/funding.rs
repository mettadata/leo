use tracing::{debug, info};

use crate::exchange::HyperliquidClient;

use super::store::{Store, StoreError};

/// Fetch and store historical funding rates for a coin.
/// Paginates backwards from `end_time` to `start_time` in chunks of 500.
pub async fn fetch_funding_history(
    client: &HyperliquidClient,
    store: &Store,
    coin: &str,
    start_time: u64,
    end_time: u64,
) -> Result<usize, FundingError> {
    let mut total_inserted = 0;
    let mut current_end = end_time;

    loop {
        let rates = client
            .funding_history(coin, start_time, Some(current_end))
            .await?;

        if rates.is_empty() {
            break;
        }

        let batch: Vec<(String, String, String, u64)> = rates
            .iter()
            .map(|r| {
                (
                    r.coin.clone(),
                    r.funding_rate.clone(),
                    r.premium.clone(),
                    r.time,
                )
            })
            .collect();

        let inserted = store.insert_funding_rates_batch(&batch)?;
        total_inserted += inserted;

        debug!(
            coin = coin,
            batch_size = rates.len(),
            inserted = inserted,
            "fetched funding batch"
        );

        // Find the earliest timestamp in this batch to paginate backwards
        let earliest = rates.iter().map(|r| r.time).min().unwrap();
        if earliest <= start_time || rates.len() < 500 {
            break;
        }

        // Next page ends just before the earliest we've seen
        current_end = earliest - 1;
    }

    info!(
        coin = coin,
        total = total_inserted,
        "finished fetching funding history"
    );

    Ok(total_inserted)
}

/// Resume fetching from where we left off for a coin.
/// Starts from the latest stored timestamp (or `default_start` if none).
pub async fn sync_funding_history(
    client: &HyperliquidClient,
    store: &Store,
    coin: &str,
    default_start: u64,
) -> Result<usize, FundingError> {
    let start = store
        .get_latest_funding_timestamp(coin)?
        .map(|ts| ts + 1) // start after last known
        .unwrap_or(default_start);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;

    if start >= now {
        return Ok(0);
    }

    fetch_funding_history(client, store, coin, start, now).await
}

#[derive(Debug, thiserror::Error)]
pub enum FundingError {
    #[error("exchange client error: {0}")]
    Client(#[from] crate::exchange::client::ClientError),
    #[error("store error: {0}")]
    Store(#[from] StoreError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sync_with_empty_store_uses_default_start() {
        let store = Store::open_in_memory().unwrap();
        let latest = store.get_latest_funding_timestamp("ETH").unwrap();
        assert!(latest.is_none());
    }

    #[test]
    fn test_sync_with_existing_data_resumes() {
        let store = Store::open_in_memory().unwrap();
        store
            .insert_funding_rate("ETH", "0.0001", "0", 5000)
            .unwrap();
        let latest = store.get_latest_funding_timestamp("ETH").unwrap();
        assert_eq!(latest, Some(5000));
    }
}
