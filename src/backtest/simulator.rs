use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::collections::HashMap;
use std::str::FromStr;
use tracing::info;

use crate::config::StrategyConfig;
use crate::data::store::{CandleRow, FundingRateRow, Store, StoreError};

use super::portfolio::SimPortfolio;
use super::report::{generate_report, BacktestReport};

/// Backtesting simulator configuration.
#[derive(Debug)]
pub struct SimConfig {
    pub starting_capital: Decimal,
    pub position_size_usd: Decimal,
    pub strategy: StrategyConfig,
    pub coins: Vec<String>,
    pub start_time: u64,
    pub end_time: u64,
}

/// Run a backtest simulation over historical data.
pub fn run_backtest(store: &Store, config: &SimConfig) -> Result<BacktestReport, StoreError> {
    let mut portfolio = SimPortfolio::new(config.starting_capital);

    // Load all funding data for the period
    let mut all_funding: HashMap<String, Vec<FundingRateRow>> = HashMap::new();
    for coin in &config.coins {
        let rates = store.get_funding_rates(coin, config.start_time, config.end_time)?;
        all_funding.insert(coin.clone(), rates);
    }

    // Load all candle data for prices
    let mut all_candles: HashMap<String, Vec<CandleRow>> = HashMap::new();
    for coin in &config.coins {
        let candles = store.get_candles(coin, "1h", config.start_time, config.end_time)?;
        all_candles.insert(coin.clone(), candles);
    }

    // Build a time-indexed view: timestamp -> coin -> (funding_rate, price)
    let timestamps = collect_timestamps(&all_funding);

    info!(
        coins = config.coins.len(),
        timestamps = timestamps.len(),
        "starting backtest simulation"
    );

    for ts in &timestamps {
        let mut current_prices: HashMap<String, Decimal> = HashMap::new();

        for coin in &config.coins {
            // Get funding rate at this timestamp
            if let Some(rates) = all_funding.get(coin) {
                if let Some(rate_row) = rates.iter().find(|r| r.timestamp == *ts) {
                    let rate = Decimal::from_str(&rate_row.rate).unwrap_or(dec!(0));

                    // Get current price from candles
                    let price = get_price_at(&all_candles, coin, *ts);
                    current_prices.insert(coin.clone(), price);

                    // Apply funding to open positions
                    portfolio.apply_funding(coin, rate, price);

                    // Check exit conditions for open positions
                    if portfolio.positions.contains_key(coin) {
                        if should_exit(rate, &config.strategy) {
                            portfolio.exit_position(coin, price, *ts);
                        }
                    }

                    // Check entry conditions for new positions
                    if !portfolio.positions.contains_key(coin)
                        && portfolio.positions.len() < config.strategy.max_pairs
                    {
                        let history: Vec<&FundingRateRow> = rates
                            .iter()
                            .filter(|r| r.timestamp <= *ts)
                            .collect();

                        if should_enter(&history, &config.strategy) {
                            let size = config
                                .position_size_usd
                                .min(portfolio.cash / dec!(2)); // don't deploy everything
                            if size > dec!(0) {
                                portfolio.enter_position(coin, size, price, *ts);
                            }
                        }
                    }
                }
            }
        }

        portfolio.snapshot(*ts, &current_prices);
    }

    // Close any remaining positions at end
    for coin in config.coins.clone() {
        if portfolio.positions.contains_key(&coin) {
            let price = get_price_at(&all_candles, &coin, config.end_time);
            portfolio.exit_position(&coin, price, config.end_time);
        }
    }

    Ok(generate_report(&portfolio))
}

fn collect_timestamps(funding: &HashMap<String, Vec<FundingRateRow>>) -> Vec<u64> {
    let mut timestamps: Vec<u64> = funding
        .values()
        .flat_map(|rates| rates.iter().map(|r| r.timestamp))
        .collect();
    timestamps.sort();
    timestamps.dedup();
    timestamps
}

fn get_price_at(candles: &HashMap<String, Vec<CandleRow>>, coin: &str, timestamp: u64) -> Decimal {
    candles
        .get(coin)
        .and_then(|c| {
            c.iter()
                .filter(|c| c.timestamp <= timestamp)
                .last()
                .and_then(|c| Decimal::from_str(&c.close).ok())
        })
        .unwrap_or(dec!(0))
}

fn should_enter(history: &[&FundingRateRow], config: &StrategyConfig) -> bool {
    if history.len() < config.min_persistence_hours as usize {
        return false;
    }

    // Check if recent rates are above threshold
    let recent = &history[history.len().saturating_sub(config.min_persistence_hours as usize)..];
    recent.iter().all(|r| {
        Decimal::from_str(&r.rate)
            .map(|d| d.abs() >= config.min_funding_rate)
            .unwrap_or(false)
    })
}

fn should_exit(current_rate: Decimal, config: &StrategyConfig) -> bool {
    current_rate.abs() < config.exit_threshold
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_test_store() -> Store {
        let store = Store::open_in_memory().unwrap();

        // Insert mock funding data: 24 hours of positive funding
        for i in 0..24 {
            let ts = 1000 + i * 3600000;
            store
                .insert_funding_rate("ETH", "0.0002", "0.0001", ts)
                .unwrap();
            store
                .insert_candle("ETH", "1h", "2000", "2010", "1990", "2005", "50000", ts)
                .unwrap();
        }

        store
    }

    fn test_sim_config() -> SimConfig {
        SimConfig {
            starting_capital: dec!(10000),
            position_size_usd: dec!(1000),
            strategy: StrategyConfig {
                min_funding_rate: dec!(0.0001),
                min_persistence_hours: 3,
                exit_threshold: dec!(0),
                max_pairs: 5,
                lookback_window_hours: 72,
                rebalance_interval_hours: 4,
            },
            coins: vec!["ETH".to_string()],
            start_time: 1000,
            end_time: 1000 + 23 * 3600000,
        }
    }

    #[test]
    fn test_run_backtest() {
        let store = setup_test_store();
        let config = test_sim_config();
        let report = run_backtest(&store, &config).unwrap();

        // Should have made at least one trade
        assert!(report.total_trades > 0);
        // Funding collected should be positive
        assert!(report.total_funding > dec!(0));
    }

    #[test]
    fn test_should_enter_with_persistence() {
        let rates: Vec<FundingRateRow> = (0..6)
            .map(|i| FundingRateRow {
                coin: "ETH".to_string(),
                rate: "0.0002".to_string(),
                premium: "0".to_string(),
                timestamp: i * 3600000,
            })
            .collect();
        let refs: Vec<&FundingRateRow> = rates.iter().collect();

        let config = StrategyConfig {
            min_funding_rate: dec!(0.0001),
            min_persistence_hours: 3,
            exit_threshold: dec!(0),
            max_pairs: 5,
            lookback_window_hours: 72,
            rebalance_interval_hours: 4,
        };

        assert!(should_enter(&refs, &config));
    }

    #[test]
    fn test_should_not_enter_insufficient_persistence() {
        let rates: Vec<FundingRateRow> = (0..2)
            .map(|i| FundingRateRow {
                coin: "ETH".to_string(),
                rate: "0.0002".to_string(),
                premium: "0".to_string(),
                timestamp: i * 3600000,
            })
            .collect();
        let refs: Vec<&FundingRateRow> = rates.iter().collect();

        let config = StrategyConfig {
            min_funding_rate: dec!(0.0001),
            min_persistence_hours: 3,
            exit_threshold: dec!(0),
            max_pairs: 5,
            lookback_window_hours: 72,
            rebalance_interval_hours: 4,
        };

        assert!(!should_enter(&refs, &config));
    }

    #[test]
    fn test_should_exit() {
        let config = StrategyConfig {
            min_funding_rate: dec!(0.0001),
            min_persistence_hours: 3,
            exit_threshold: dec!(0.00005),
            max_pairs: 5,
            lookback_window_hours: 72,
            rebalance_interval_hours: 4,
        };

        assert!(should_exit(dec!(0.00001), &config));
        assert!(!should_exit(dec!(0.0001), &config));
    }
}
