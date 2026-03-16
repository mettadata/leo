use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal_macros::dec;
use std::str::FromStr;
use tracing::warn;

use crate::config::RiskConfig;
use crate::exchange::types::ClearinghouseState;

/// Margin health status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarginStatus {
    Healthy,
    Warning,
    Danger,
    Critical,
    Emergency,
}

impl std::fmt::Display for MarginStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MarginStatus::Healthy => write!(f, "healthy"),
            MarginStatus::Warning => write!(f, "warning"),
            MarginStatus::Danger => write!(f, "danger"),
            MarginStatus::Critical => write!(f, "critical"),
            MarginStatus::Emergency => write!(f, "emergency"),
        }
    }
}

/// Evaluate margin status from clearinghouse state.
pub fn evaluate_margin(config: &RiskConfig, state: &ClearinghouseState) -> MarginHealth {
    let account_value =
        Decimal::from_str(&state.margin_summary.account_value).unwrap_or(dec!(0));
    let margin_used =
        Decimal::from_str(&state.margin_summary.total_margin_used).unwrap_or(dec!(0));

    let usage_ratio = if account_value > dec!(0) {
        (margin_used / account_value)
            .to_f64()
            .unwrap_or(0.0)
    } else {
        0.0
    };

    let status = if usage_ratio >= 0.90 {
        MarginStatus::Emergency
    } else if usage_ratio >= config.auto_deleverage_at {
        MarginStatus::Critical
    } else if usage_ratio >= config.max_margin_usage {
        MarginStatus::Danger
    } else if usage_ratio >= config.margin_warning {
        MarginStatus::Warning
    } else {
        MarginStatus::Healthy
    };

    match status {
        MarginStatus::Warning => warn!(usage = usage_ratio, "margin warning"),
        MarginStatus::Danger | MarginStatus::Critical | MarginStatus::Emergency => {
            warn!(usage = usage_ratio, status = %status, "margin alert")
        }
        _ => {}
    }

    MarginHealth {
        account_value,
        margin_used,
        usage_ratio,
        status,
    }
}

#[derive(Debug, Clone)]
pub struct MarginHealth {
    pub account_value: Decimal,
    pub margin_used: Decimal,
    pub usage_ratio: f64,
    pub status: MarginStatus,
}

impl MarginHealth {
    /// Whether new positions should be blocked.
    pub fn should_block_new_positions(&self) -> bool {
        matches!(
            self.status,
            MarginStatus::Danger | MarginStatus::Critical | MarginStatus::Emergency
        )
    }

    /// Whether positions should be force-closed.
    pub fn should_deleverage(&self) -> bool {
        matches!(
            self.status,
            MarginStatus::Critical | MarginStatus::Emergency
        )
    }

    /// Whether ALL positions should be closed immediately.
    pub fn should_emergency_close(&self) -> bool {
        self.status == MarginStatus::Emergency
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange::types::MarginSummary;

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

    fn make_state(account_value: &str, margin_used: &str) -> ClearinghouseState {
        let summary = MarginSummary {
            account_value: account_value.to_string(),
            total_margin_used: margin_used.to_string(),
            total_ntl_pos: "0".to_string(),
            total_raw_usd: "0".to_string(),
        };
        ClearinghouseState {
            margin_summary: summary.clone(),
            cross_margin_summary: summary,
            asset_positions: vec![],
        }
    }

    #[test]
    fn test_healthy_margin() {
        let health = evaluate_margin(&test_config(), &make_state("10000", "2000"));
        assert_eq!(health.status, MarginStatus::Healthy);
        assert!(!health.should_block_new_positions());
        assert!(!health.should_deleverage());
    }

    #[test]
    fn test_warning_margin() {
        let health = evaluate_margin(&test_config(), &make_state("10000", "5500"));
        assert_eq!(health.status, MarginStatus::Warning);
        assert!(!health.should_block_new_positions());
    }

    #[test]
    fn test_danger_margin() {
        let health = evaluate_margin(&test_config(), &make_state("10000", "7500"));
        assert_eq!(health.status, MarginStatus::Danger);
        assert!(health.should_block_new_positions());
        assert!(!health.should_deleverage());
    }

    #[test]
    fn test_critical_margin() {
        let health = evaluate_margin(&test_config(), &make_state("10000", "8500"));
        assert_eq!(health.status, MarginStatus::Critical);
        assert!(health.should_deleverage());
        assert!(!health.should_emergency_close());
    }

    #[test]
    fn test_emergency_margin() {
        let health = evaluate_margin(&test_config(), &make_state("10000", "9500"));
        assert_eq!(health.status, MarginStatus::Emergency);
        assert!(health.should_emergency_close());
    }

    #[test]
    fn test_zero_account_value() {
        let health = evaluate_margin(&test_config(), &make_state("0", "0"));
        assert_eq!(health.status, MarginStatus::Healthy);
    }
}
