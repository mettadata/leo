use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use tracing::info;

use crate::strategy::signals::Direction;

/// Represents a delta-neutral hedge position (spot + perp).
#[derive(Debug, Clone)]
pub struct HedgePosition {
    pub coin: String,
    pub direction: Direction,
    pub size: Decimal,
    pub spot_entry_price: Decimal,
    pub perp_entry_price: Decimal,
    pub funding_collected: Decimal,
}

impl HedgePosition {
    pub fn new(
        coin: String,
        direction: Direction,
        size: Decimal,
        spot_price: Decimal,
        perp_price: Decimal,
    ) -> Self {
        Self {
            coin,
            direction,
            size,
            spot_entry_price: spot_price,
            perp_entry_price: perp_price,
            funding_collected: dec!(0),
        }
    }

    /// Record a funding payment received.
    pub fn record_funding(&mut self, amount: Decimal) {
        self.funding_collected += amount;
        info!(
            coin = %self.coin,
            amount = %amount,
            total = %self.funding_collected,
            "funding payment received"
        );
    }

    /// Notional value of the position.
    pub fn notional(&self, current_price: Decimal) -> Decimal {
        self.size * current_price
    }

    /// Basis: difference between perp and spot entry prices.
    pub fn entry_basis(&self) -> Decimal {
        self.perp_entry_price - self.spot_entry_price
    }
}

/// Compute the required perp size for a delta-neutral hedge.
/// For LongSpotShortPerp: short perp = spot size
/// For ShortSpotLongPerp: long perp = spot size
pub fn compute_hedge_size(spot_size: Decimal, _direction: Direction) -> Decimal {
    spot_size // 1:1 hedge ratio for delta-neutral
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hedge_position_creation() {
        let pos = HedgePosition::new(
            "ETH".into(),
            Direction::LongSpotShortPerp,
            dec!(1.5),
            dec!(2000),
            dec!(2001),
        );
        assert_eq!(pos.size, dec!(1.5));
        assert_eq!(pos.entry_basis(), dec!(1)); // perp premium
        assert_eq!(pos.funding_collected, dec!(0));
    }

    #[test]
    fn test_record_funding() {
        let mut pos = HedgePosition::new(
            "ETH".into(),
            Direction::LongSpotShortPerp,
            dec!(1),
            dec!(2000),
            dec!(2000),
        );
        pos.record_funding(dec!(0.5));
        pos.record_funding(dec!(0.3));
        assert_eq!(pos.funding_collected, dec!(0.8));
    }

    #[test]
    fn test_notional_value() {
        let pos = HedgePosition::new(
            "ETH".into(),
            Direction::LongSpotShortPerp,
            dec!(2),
            dec!(2000),
            dec!(2000),
        );
        assert_eq!(pos.notional(dec!(2500)), dec!(5000));
    }

    #[test]
    fn test_compute_hedge_size() {
        let size = compute_hedge_size(dec!(1.5), Direction::LongSpotShortPerp);
        assert_eq!(size, dec!(1.5));
    }
}
