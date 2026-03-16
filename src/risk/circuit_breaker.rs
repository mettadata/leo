use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use tracing::{info, warn};

use crate::config::RiskConfig;

/// Circuit breaker state machine.
#[derive(Debug)]
pub struct CircuitBreaker {
    hourly_loss: Decimal,
    daily_loss: Decimal,
    consecutive_losses: u32,
    hour_start: DateTime<Utc>,
    day_start: DateTime<Utc>,
    tripped: bool,
    trip_reason: Option<TripReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TripReason {
    HourlyLoss,
    DailyLoss,
    ConsecutiveLosses,
    Manual,
}

impl std::fmt::Display for TripReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TripReason::HourlyLoss => write!(f, "hourly_loss"),
            TripReason::DailyLoss => write!(f, "daily_loss"),
            TripReason::ConsecutiveLosses => write!(f, "consecutive_losses"),
            TripReason::Manual => write!(f, "manual"),
        }
    }
}

impl CircuitBreaker {
    pub fn new() -> Self {
        let now = Utc::now();
        Self {
            hourly_loss: dec!(0),
            daily_loss: dec!(0),
            consecutive_losses: 0,
            hour_start: now,
            day_start: now,
            tripped: false,
            trip_reason: None,
        }
    }

    /// Record a trade result. Returns true if circuit breaker tripped.
    pub fn record_trade(&mut self, pnl: Decimal, config: &RiskConfig) -> bool {
        self.reset_periods_if_needed();

        if pnl < dec!(0) {
            let loss = pnl.abs();
            self.hourly_loss += loss;
            self.daily_loss += loss;
            self.consecutive_losses += 1;
        } else {
            self.consecutive_losses = 0;
        }

        self.check_limits(config)
    }

    /// Check if any limits are breached.
    fn check_limits(&mut self, config: &RiskConfig) -> bool {
        if self.hourly_loss > config.max_hourly_loss_usd {
            self.trip(TripReason::HourlyLoss);
            return true;
        }

        if self.daily_loss > config.max_daily_loss_usd {
            self.trip(TripReason::DailyLoss);
            return true;
        }

        if self.consecutive_losses >= config.max_consecutive_losses {
            self.trip(TripReason::ConsecutiveLosses);
            return true;
        }

        false
    }

    fn trip(&mut self, reason: TripReason) {
        warn!(reason = %reason, "circuit breaker tripped");
        self.tripped = true;
        self.trip_reason = Some(reason);
    }

    /// Manual trip (kill switch).
    pub fn manual_trip(&mut self) {
        self.trip(TripReason::Manual);
    }

    /// Reset the circuit breaker (manual acknowledgment).
    pub fn reset(&mut self) {
        info!("circuit breaker reset");
        self.tripped = false;
        self.trip_reason = None;
        self.consecutive_losses = 0;
    }

    /// Whether trading is halted.
    pub fn is_tripped(&self) -> bool {
        self.tripped
    }

    pub fn trip_reason(&self) -> Option<TripReason> {
        self.trip_reason
    }

    pub fn hourly_loss(&self) -> Decimal {
        self.hourly_loss
    }

    pub fn daily_loss(&self) -> Decimal {
        self.daily_loss
    }

    fn reset_periods_if_needed(&mut self) {
        let now = Utc::now();

        // Reset hourly counter
        if (now - self.hour_start).num_hours() >= 1 {
            self.hourly_loss = dec!(0);
            self.hour_start = now;

            // Auto-reset hourly trip
            if self.trip_reason == Some(TripReason::HourlyLoss) {
                info!("hourly circuit breaker auto-reset");
                self.tripped = false;
                self.trip_reason = None;
            }
        }

        // Reset daily counter
        if (now - self.day_start).num_hours() >= 24 {
            self.daily_loss = dec!(0);
            self.day_start = now;

            // Auto-reset daily trip
            if self.trip_reason == Some(TripReason::DailyLoss) {
                info!("daily circuit breaker auto-reset");
                self.tripped = false;
                self.trip_reason = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> RiskConfig {
        RiskConfig {
            max_position_usd: dec!(10000),
            max_total_exposure_usd: dec!(50000),
            max_pairs: 5,
            max_margin_usage: 0.70,
            margin_warning: 0.50,
            auto_deleverage_at: 0.80,
            funding_flip_exit: true,
            max_hourly_loss_usd: dec!(500),
            max_daily_loss_usd: dec!(2000),
            max_consecutive_losses: 3,
            max_correlated_exposure: 0.60,
        }
    }

    #[test]
    fn test_no_trip_on_profit() {
        let mut cb = CircuitBreaker::new();
        let config = test_config();
        assert!(!cb.record_trade(dec!(100), &config));
        assert!(!cb.is_tripped());
    }

    #[test]
    fn test_trip_on_hourly_loss() {
        let mut cb = CircuitBreaker::new();
        let config = test_config();
        cb.record_trade(dec!(-300), &config);
        assert!(cb.record_trade(dec!(-300), &config)); // total 600 > 500
        assert!(cb.is_tripped());
        assert_eq!(cb.trip_reason(), Some(TripReason::HourlyLoss));
    }

    #[test]
    fn test_trip_on_consecutive_losses() {
        let mut cb = CircuitBreaker::new();
        let config = test_config();
        cb.record_trade(dec!(-10), &config);
        cb.record_trade(dec!(-10), &config);
        assert!(cb.record_trade(dec!(-10), &config)); // 3 consecutive
        assert_eq!(cb.trip_reason(), Some(TripReason::ConsecutiveLosses));
    }

    #[test]
    fn test_consecutive_reset_on_profit() {
        let mut cb = CircuitBreaker::new();
        let config = test_config();
        cb.record_trade(dec!(-10), &config);
        cb.record_trade(dec!(-10), &config);
        cb.record_trade(dec!(10), &config); // profit resets consecutive
        assert!(!cb.record_trade(dec!(-10), &config)); // only 1 consecutive now
    }

    #[test]
    fn test_manual_trip() {
        let mut cb = CircuitBreaker::new();
        cb.manual_trip();
        assert!(cb.is_tripped());
        assert_eq!(cb.trip_reason(), Some(TripReason::Manual));
    }

    #[test]
    fn test_manual_reset() {
        let mut cb = CircuitBreaker::new();
        cb.manual_trip();
        cb.reset();
        assert!(!cb.is_tripped());
    }

    #[test]
    fn test_daily_loss_accumulates() {
        let mut cb = CircuitBreaker::new();
        let config = test_config();
        // Multiple small losses that don't trip hourly but trip daily
        for _ in 0..8 {
            cb.consecutive_losses = 0; // reset consecutive to isolate test
            cb.record_trade(dec!(-300), &config);
            if cb.trip_reason() == Some(TripReason::HourlyLoss) {
                cb.hourly_loss = dec!(0);
                cb.tripped = false;
                cb.trip_reason = None;
            }
        }
        assert!(cb.daily_loss > dec!(2000));
    }
}
