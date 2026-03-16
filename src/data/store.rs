use rusqlite::{params, Connection};
use std::path::Path;
use thiserror::Error;
use tracing::info;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let conn = Connection::open(path)?;
        let store = Self { conn };
        store.initialize()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> Result<(), StoreError> {
        self.conn.execute_batch(
            "
            PRAGMA journal_mode=WAL;
            PRAGMA synchronous=NORMAL;
            PRAGMA foreign_keys=ON;

            CREATE TABLE IF NOT EXISTS funding_rates (
                coin       TEXT    NOT NULL,
                rate       TEXT    NOT NULL,
                premium    TEXT    NOT NULL,
                timestamp  INTEGER NOT NULL,
                PRIMARY KEY (coin, timestamp)
            );

            CREATE TABLE IF NOT EXISTS candles (
                coin       TEXT    NOT NULL,
                interval   TEXT    NOT NULL,
                open       TEXT    NOT NULL,
                high       TEXT    NOT NULL,
                low        TEXT    NOT NULL,
                close      TEXT    NOT NULL,
                volume     TEXT    NOT NULL,
                timestamp  INTEGER NOT NULL,
                PRIMARY KEY (coin, interval, timestamp)
            );

            CREATE TABLE IF NOT EXISTS orderbook_snapshots (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                coin       TEXT    NOT NULL,
                bids       TEXT    NOT NULL,
                asks       TEXT    NOT NULL,
                timestamp  INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS open_interest (
                coin       TEXT    NOT NULL,
                oi         TEXT    NOT NULL,
                timestamp  INTEGER NOT NULL,
                PRIMARY KEY (coin, timestamp)
            );

            CREATE TABLE IF NOT EXISTS trades (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                coin       TEXT    NOT NULL,
                side       TEXT    NOT NULL,
                size       TEXT    NOT NULL,
                price      TEXT    NOT NULL,
                order_type TEXT    NOT NULL,
                timestamp  INTEGER NOT NULL,
                source     TEXT    NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_funding_coin ON funding_rates(coin);
            CREATE INDEX IF NOT EXISTS idx_funding_time ON funding_rates(timestamp);
            CREATE INDEX IF NOT EXISTS idx_candles_coin ON candles(coin, interval);
            CREATE INDEX IF NOT EXISTS idx_trades_source ON trades(source);
            ",
        )?;
        info!("database initialized");
        Ok(())
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    // --- Funding Rates ---

    pub fn insert_funding_rate(
        &self,
        coin: &str,
        rate: &str,
        premium: &str,
        timestamp: u64,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO funding_rates (coin, rate, premium, timestamp) VALUES (?1, ?2, ?3, ?4)",
            params![coin, rate, premium, timestamp as i64],
        )?;
        Ok(())
    }

    pub fn insert_funding_rates_batch(
        &self,
        rates: &[(String, String, String, u64)],
    ) -> Result<usize, StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        let mut count = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO funding_rates (coin, rate, premium, timestamp) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (coin, rate, premium, ts) in rates {
                count += stmt.execute(params![coin, rate, premium, *ts as i64])?;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn get_funding_rates(
        &self,
        coin: &str,
        start_time: u64,
        end_time: u64,
    ) -> Result<Vec<FundingRateRow>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT coin, rate, premium, timestamp FROM funding_rates
             WHERE coin = ?1 AND timestamp >= ?2 AND timestamp <= ?3
             ORDER BY timestamp ASC",
        )?;
        let rows = stmt.query_map(params![coin, start_time as i64, end_time as i64], |row| {
            Ok(FundingRateRow {
                coin: row.get(0)?,
                rate: row.get(1)?,
                premium: row.get(2)?,
                timestamp: row.get::<_, i64>(3)? as u64,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(StoreError::Db)
    }

    pub fn get_latest_funding_timestamp(&self, coin: &str) -> Result<Option<u64>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT MAX(timestamp) FROM funding_rates WHERE coin = ?1",
        )?;
        let result: Option<i64> = stmt.query_row(params![coin], |row| row.get(0))?;
        Ok(result.map(|ts| ts as u64))
    }

    pub fn get_all_funded_coins(&self) -> Result<Vec<String>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT coin FROM funding_rates ORDER BY coin")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(StoreError::Db)
    }

    // --- Candles ---

    pub fn insert_candle(
        &self,
        coin: &str,
        interval: &str,
        open: &str,
        high: &str,
        low: &str,
        close: &str,
        volume: &str,
        timestamp: u64,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO candles (coin, interval, open, high, low, close, volume, timestamp) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![coin, interval, open, high, low, close, volume, timestamp as i64],
        )?;
        Ok(())
    }

    pub fn insert_candles_batch(
        &self,
        candles: &[(String, String, String, String, String, String, String, u64)],
    ) -> Result<usize, StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        let mut count = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO candles (coin, interval, open, high, low, close, volume, timestamp) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for (coin, interval, open, high, low, close, volume, ts) in candles {
                count += stmt.execute(params![coin, interval, open, high, low, close, volume, *ts as i64])?;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn get_candles(
        &self,
        coin: &str,
        interval: &str,
        start_time: u64,
        end_time: u64,
    ) -> Result<Vec<CandleRow>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT coin, interval, open, high, low, close, volume, timestamp FROM candles
             WHERE coin = ?1 AND interval = ?2 AND timestamp >= ?3 AND timestamp <= ?4
             ORDER BY timestamp ASC",
        )?;
        let rows = stmt.query_map(
            params![coin, interval, start_time as i64, end_time as i64],
            |row| {
                Ok(CandleRow {
                    coin: row.get(0)?,
                    interval: row.get(1)?,
                    open: row.get(2)?,
                    high: row.get(3)?,
                    low: row.get(4)?,
                    close: row.get(5)?,
                    volume: row.get(6)?,
                    timestamp: row.get::<_, i64>(7)? as u64,
                })
            },
        )?;
        rows.collect::<Result<Vec<_>, _>>().map_err(StoreError::Db)
    }

    // --- Trades ---

    pub fn insert_trade(
        &self,
        coin: &str,
        side: &str,
        size: &str,
        price: &str,
        order_type: &str,
        timestamp: u64,
        source: &str,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO trades (coin, side, size, price, order_type, timestamp, source) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![coin, side, size, price, order_type, timestamp as i64, source],
        )?;
        Ok(())
    }
}

// --- Row types ---

#[derive(Debug, Clone)]
pub struct FundingRateRow {
    pub coin: String,
    pub rate: String,
    pub premium: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone)]
pub struct CandleRow {
    pub coin: String,
    pub interval: String,
    pub open: String,
    pub high: String,
    pub low: String,
    pub close: String,
    pub volume: String,
    pub timestamp: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_store() -> Store {
        Store::open_in_memory().unwrap()
    }

    #[test]
    fn test_initialize_creates_tables() {
        let store = test_store();
        // Should not error on double init
        store.initialize().unwrap();
    }

    #[test]
    fn test_insert_and_query_funding_rate() {
        let store = test_store();
        store
            .insert_funding_rate("ETH", "0.0001", "0.00005", 1000)
            .unwrap();
        store
            .insert_funding_rate("ETH", "0.0002", "0.00010", 2000)
            .unwrap();

        let rates = store.get_funding_rates("ETH", 0, 3000).unwrap();
        assert_eq!(rates.len(), 2);
        assert_eq!(rates[0].rate, "0.0001");
        assert_eq!(rates[1].rate, "0.0002");
    }

    #[test]
    fn test_funding_rate_upsert_ignores_duplicates() {
        let store = test_store();
        store
            .insert_funding_rate("ETH", "0.0001", "0.00005", 1000)
            .unwrap();
        store
            .insert_funding_rate("ETH", "0.9999", "0.00005", 1000)
            .unwrap();

        let rates = store.get_funding_rates("ETH", 0, 2000).unwrap();
        assert_eq!(rates.len(), 1);
        assert_eq!(rates[0].rate, "0.0001"); // first insert wins
    }

    #[test]
    fn test_batch_insert_funding_rates() {
        let store = test_store();
        let batch = vec![
            ("ETH".into(), "0.0001".into(), "0.00005".into(), 1000u64),
            ("ETH".into(), "0.0002".into(), "0.00010".into(), 2000),
            ("BTC".into(), "0.0003".into(), "0.00015".into(), 1000),
        ];
        let count = store.insert_funding_rates_batch(&batch).unwrap();
        assert_eq!(count, 3);
    }

    #[test]
    fn test_get_latest_funding_timestamp() {
        let store = test_store();
        assert_eq!(store.get_latest_funding_timestamp("ETH").unwrap(), None);

        store
            .insert_funding_rate("ETH", "0.0001", "0.00005", 1000)
            .unwrap();
        store
            .insert_funding_rate("ETH", "0.0002", "0.00010", 5000)
            .unwrap();

        assert_eq!(
            store.get_latest_funding_timestamp("ETH").unwrap(),
            Some(5000)
        );
    }

    #[test]
    fn test_get_all_funded_coins() {
        let store = test_store();
        store
            .insert_funding_rate("ETH", "0.0001", "0", 1000)
            .unwrap();
        store
            .insert_funding_rate("BTC", "0.0002", "0", 1000)
            .unwrap();
        store
            .insert_funding_rate("SOL", "0.0003", "0", 1000)
            .unwrap();

        let coins = store.get_all_funded_coins().unwrap();
        assert_eq!(coins, vec!["BTC", "ETH", "SOL"]); // alphabetical
    }

    #[test]
    fn test_insert_and_query_candles() {
        let store = test_store();
        store
            .insert_candle("ETH", "1h", "2000", "2010", "1990", "2005", "50000", 1000)
            .unwrap();

        let candles = store.get_candles("ETH", "1h", 0, 2000).unwrap();
        assert_eq!(candles.len(), 1);
        assert_eq!(candles[0].open, "2000");
        assert_eq!(candles[0].close, "2005");
    }

    #[test]
    fn test_insert_trade() {
        let store = test_store();
        store
            .insert_trade("ETH", "buy", "1.0", "2000", "limit", 1000, "backtest")
            .unwrap();
    }

    #[test]
    fn test_candle_batch_insert() {
        let store = test_store();
        let candles = vec![
            ("ETH".into(), "1h".into(), "2000".into(), "2010".into(), "1990".into(), "2005".into(), "50000".into(), 1000u64),
            ("ETH".into(), "1h".into(), "2005".into(), "2020".into(), "2000".into(), "2015".into(), "60000".into(), 2000),
        ];
        let count = store.insert_candles_batch(&candles).unwrap();
        assert_eq!(count, 2);
    }
}
