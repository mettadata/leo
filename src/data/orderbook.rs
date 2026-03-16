use crate::exchange::types::L2Book;

use super::store::{Store, StoreError};

/// Store an L2 order book snapshot to SQLite.
pub fn store_snapshot(store: &Store, book: &L2Book) -> Result<(), StoreError> {
    let bids = if book.levels.len() > 0 {
        serde_json::to_string(&book.levels[0]).unwrap_or_default()
    } else {
        "[]".to_string()
    };

    let asks = if book.levels.len() > 1 {
        serde_json::to_string(&book.levels[1]).unwrap_or_default()
    } else {
        "[]".to_string()
    };

    store.conn().execute(
        "INSERT INTO orderbook_snapshots (coin, bids, asks, timestamp) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![book.coin, bids, asks, book.time as i64],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_store_snapshot() {
        let store = Store::open_in_memory().unwrap();
        let book = L2Book {
            coin: "ETH".to_string(),
            levels: vec![
                vec![crate::exchange::types::L2Level {
                    px: "2000".to_string(),
                    sz: "10".to_string(),
                    n: 5,
                }],
                vec![crate::exchange::types::L2Level {
                    px: "2001".to_string(),
                    sz: "8".to_string(),
                    n: 3,
                }],
            ],
            time: 1000,
        };
        store_snapshot(&store, &book).unwrap();
    }
}
