use rust_decimal::Decimal;
use std::collections::HashMap;
use std::str::FromStr;

/// Tracked position state for a single coin.
#[derive(Debug, Clone)]
pub struct Position {
    pub coin: String,
    pub size: Decimal,          // positive = long, negative = short
    pub entry_price: Decimal,
    pub unrealized_pnl: Decimal,
    pub margin_used: Decimal,
    pub liquidation_price: Option<Decimal>,
}

/// In-memory position tracker, synced from exchange state.
#[derive(Debug, Default)]
pub struct PositionTracker {
    positions: HashMap<String, Position>,
}

impl PositionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Update positions from clearinghouse state response.
    pub fn update_from_clearinghouse(
        &mut self,
        state: &crate::exchange::types::ClearinghouseState,
    ) {
        self.positions.clear();

        for asset_pos in &state.asset_positions {
            let data = &asset_pos.position;
            let size = Decimal::from_str(&data.szi).unwrap_or_default();

            if size.is_zero() {
                continue;
            }

            let position = Position {
                coin: data.coin.clone(),
                size,
                entry_price: data
                    .entry_px
                    .as_deref()
                    .and_then(|s| Decimal::from_str(s).ok())
                    .unwrap_or_default(),
                unrealized_pnl: Decimal::from_str(&data.unrealized_pnl).unwrap_or_default(),
                margin_used: Decimal::from_str(&data.margin_used).unwrap_or_default(),
                liquidation_price: data
                    .liquidation_px
                    .as_deref()
                    .and_then(|s| Decimal::from_str(s).ok()),
            };

            self.positions.insert(data.coin.clone(), position);
        }
    }

    pub fn get(&self, coin: &str) -> Option<&Position> {
        self.positions.get(coin)
    }

    pub fn all(&self) -> &HashMap<String, Position> {
        &self.positions
    }

    pub fn total_margin_used(&self) -> Decimal {
        self.positions.values().map(|p| p.margin_used).sum()
    }

    pub fn total_unrealized_pnl(&self) -> Decimal {
        self.positions.values().map(|p| p.unrealized_pnl).sum()
    }

    pub fn count(&self) -> usize {
        self.positions.len()
    }

    pub fn has_position(&self, coin: &str) -> bool {
        self.positions.contains_key(coin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn make_tracker_with_positions() -> PositionTracker {
        let mut tracker = PositionTracker::new();
        tracker.positions.insert(
            "ETH".to_string(),
            Position {
                coin: "ETH".to_string(),
                size: dec!(-1.5),
                entry_price: dec!(2000),
                unrealized_pnl: dec!(50),
                margin_used: dec!(600),
                liquidation_price: Some(dec!(2500)),
            },
        );
        tracker.positions.insert(
            "BTC".to_string(),
            Position {
                coin: "BTC".to_string(),
                size: dec!(-0.1),
                entry_price: dec!(40000),
                unrealized_pnl: dec!(-20),
                margin_used: dec!(800),
                liquidation_price: Some(dec!(45000)),
            },
        );
        tracker
    }

    #[test]
    fn test_total_margin_used() {
        let tracker = make_tracker_with_positions();
        assert_eq!(tracker.total_margin_used(), dec!(1400));
    }

    #[test]
    fn test_total_unrealized_pnl() {
        let tracker = make_tracker_with_positions();
        assert_eq!(tracker.total_unrealized_pnl(), dec!(30));
    }

    #[test]
    fn test_has_position() {
        let tracker = make_tracker_with_positions();
        assert!(tracker.has_position("ETH"));
        assert!(!tracker.has_position("SOL"));
    }

    #[test]
    fn test_count() {
        let tracker = make_tracker_with_positions();
        assert_eq!(tracker.count(), 2);
    }

    #[test]
    fn test_empty_tracker() {
        let tracker = PositionTracker::new();
        assert_eq!(tracker.count(), 0);
        assert_eq!(tracker.total_margin_used(), dec!(0));
    }
}
