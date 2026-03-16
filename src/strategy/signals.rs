use rust_decimal::Decimal;
use std::time::Duration;

/// Trading signal emitted by the strategy.
#[derive(Debug, Clone)]
pub enum Signal {
    Enter {
        coin: String,
        direction: Direction,
        size_usd: Decimal,
        predicted_persistence: Duration,
        confidence: f64,
    },
    Exit {
        coin: String,
        reason: ExitReason,
    },
    Rebalance {
        from_coin: String,
        to_coin: String,
        size_usd: Decimal,
    },
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Long spot + short perp (collect positive funding)
    LongSpotShortPerp,
    /// Short spot + long perp (collect negative funding)
    ShortSpotLongPerp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitReason {
    FundingFlip,
    BelowThreshold,
    RiskLimit,
    MarginWarning,
    CircuitBreaker,
    Manual,
}

impl std::fmt::Display for ExitReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExitReason::FundingFlip => write!(f, "funding_flip"),
            ExitReason::BelowThreshold => write!(f, "below_threshold"),
            ExitReason::RiskLimit => write!(f, "risk_limit"),
            ExitReason::MarginWarning => write!(f, "margin_warning"),
            ExitReason::CircuitBreaker => write!(f, "circuit_breaker"),
            ExitReason::Manual => write!(f, "manual"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn test_signal_creation() {
        let signal = Signal::Enter {
            coin: "ETH".to_string(),
            direction: Direction::LongSpotShortPerp,
            size_usd: dec!(1000),
            predicted_persistence: Duration::from_secs(3600 * 24),
            confidence: 0.85,
        };
        match signal {
            Signal::Enter { coin, confidence, .. } => {
                assert_eq!(coin, "ETH");
                assert!(confidence > 0.8);
            }
            _ => panic!("expected Enter signal"),
        }
    }

    #[test]
    fn test_exit_reason_display() {
        assert_eq!(ExitReason::FundingFlip.to_string(), "funding_flip");
        assert_eq!(ExitReason::CircuitBreaker.to_string(), "circuit_breaker");
    }
}
