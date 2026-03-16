use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::str::FromStr;

use crate::data::store::FundingRateRow;

/// Simple funding rate prediction using exponential moving average + trend detection.
///
/// Future improvements: incorporate OI, volume, liquidation data.
#[derive(Debug)]
pub struct FundingPredictor {
    /// EMA smoothing factor (0-1, higher = more weight on recent data)
    alpha: f64,
}

#[derive(Debug, Clone)]
pub struct FundingPrediction {
    pub coin: String,
    pub predicted_rate: Decimal,
    pub trend: Trend,
    pub ema: Decimal,
    pub confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trend {
    Rising,
    Falling,
    Stable,
}

impl FundingPredictor {
    pub fn new(alpha: f64) -> Self {
        Self {
            alpha: alpha.clamp(0.01, 0.99),
        }
    }

    /// Predict next funding rate based on historical data.
    pub fn predict(&self, coin: &str, rates: &[FundingRateRow]) -> Option<FundingPrediction> {
        if rates.len() < 3 {
            return None;
        }

        let decimals: Vec<Decimal> = rates
            .iter()
            .filter_map(|r| Decimal::from_str(&r.rate).ok())
            .collect();

        if decimals.len() < 3 {
            return None;
        }

        // Compute EMA
        let ema = self.compute_ema(&decimals);

        // Detect trend from last N rates
        let trend = self.detect_trend(&decimals);

        // Predicted rate: EMA + trend adjustment
        let trend_adjustment = match trend {
            Trend::Rising => ema * dec!(0.1),
            Trend::Falling => ema * dec!(-0.1),
            Trend::Stable => dec!(0),
        };
        let predicted_rate = ema + trend_adjustment;

        // Confidence based on how consistent recent rates are
        let confidence = self.compute_confidence(&decimals);

        Some(FundingPrediction {
            coin: coin.to_string(),
            predicted_rate,
            trend,
            ema,
            confidence,
        })
    }

    fn compute_ema(&self, rates: &[Decimal]) -> Decimal {
        let alpha = Decimal::try_from(self.alpha).unwrap_or(dec!(0.1));
        let one_minus_alpha = dec!(1) - alpha;

        let mut ema = rates[0];
        for rate in &rates[1..] {
            ema = alpha * rate + one_minus_alpha * ema;
        }
        ema
    }

    fn detect_trend(&self, rates: &[Decimal]) -> Trend {
        // Use last 6 data points (or all if fewer)
        let window = &rates[rates.len().saturating_sub(6)..];
        if window.len() < 2 {
            return Trend::Stable;
        }

        // Simple linear regression slope
        let n = Decimal::from(window.len());
        let sum_x: Decimal = (0..window.len()).map(|i| Decimal::from(i)).sum();
        let sum_y: Decimal = window.iter().copied().sum();
        let sum_xy: Decimal = window
            .iter()
            .enumerate()
            .map(|(i, y)| Decimal::from(i) * y)
            .sum();
        let sum_x2: Decimal = (0..window.len()).map(|i| Decimal::from(i * i)).sum();

        let denominator = n * sum_x2 - sum_x * sum_x;
        if denominator.is_zero() {
            return Trend::Stable;
        }

        let slope = (n * sum_xy - sum_x * sum_y) / denominator;

        let threshold = dec!(0.00001);
        if slope > threshold {
            Trend::Rising
        } else if slope < -threshold {
            Trend::Falling
        } else {
            Trend::Stable
        }
    }

    fn compute_confidence(&self, rates: &[Decimal]) -> f64 {
        let window = &rates[rates.len().saturating_sub(12)..];
        if window.len() < 2 {
            return 0.0;
        }

        let mean = window.iter().copied().sum::<Decimal>() / Decimal::from(window.len());
        let variance = window
            .iter()
            .map(|r| (*r - mean) * (*r - mean))
            .sum::<Decimal>()
            / Decimal::from(window.len());

        // Lower variance = higher confidence
        let var_f64 = f64::try_from(variance).unwrap_or(1.0);
        (1.0 / (1.0 + var_f64 * 1_000_000_000.0)).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rates(values: &[&str]) -> Vec<FundingRateRow> {
        values
            .iter()
            .enumerate()
            .map(|(i, r)| FundingRateRow {
                coin: "ETH".to_string(),
                rate: r.to_string(),
                premium: "0".to_string(),
                timestamp: (i as u64) * 3600000,
            })
            .collect()
    }

    #[test]
    fn test_predict_rising_trend() {
        let rates = make_rates(&[
            "0.0001", "0.0002", "0.0003", "0.0004", "0.0005", "0.0006",
        ]);
        let predictor = FundingPredictor::new(0.3);
        let prediction = predictor.predict("ETH", &rates).unwrap();
        assert_eq!(prediction.trend, Trend::Rising);
        assert!(prediction.predicted_rate > dec!(0));
    }

    #[test]
    fn test_predict_falling_trend() {
        let rates = make_rates(&[
            "0.0006", "0.0005", "0.0004", "0.0003", "0.0002", "0.0001",
        ]);
        let predictor = FundingPredictor::new(0.3);
        let prediction = predictor.predict("ETH", &rates).unwrap();
        assert_eq!(prediction.trend, Trend::Falling);
    }

    #[test]
    fn test_predict_stable_trend() {
        let rates = make_rates(&[
            "0.0003", "0.0003", "0.0003", "0.0003", "0.0003", "0.0003",
        ]);
        let predictor = FundingPredictor::new(0.3);
        let prediction = predictor.predict("ETH", &rates).unwrap();
        assert_eq!(prediction.trend, Trend::Stable);
        assert!(prediction.confidence > 0.5);
    }

    #[test]
    fn test_predict_insufficient_data() {
        let rates = make_rates(&["0.0001", "0.0002"]);
        let predictor = FundingPredictor::new(0.3);
        assert!(predictor.predict("ETH", &rates).is_none());
    }

    #[test]
    fn test_confidence_high_for_stable_rates() {
        let rates = make_rates(&[
            "0.0003", "0.0003", "0.0003", "0.0003",
        ]);
        let predictor = FundingPredictor::new(0.3);
        let pred = predictor.predict("ETH", &rates).unwrap();
        assert!(pred.confidence > 0.5);
    }

    #[test]
    fn test_confidence_low_for_volatile_rates() {
        let rates = make_rates(&[
            "0.001", "-0.001", "0.001", "-0.001",
        ]);
        let predictor = FundingPredictor::new(0.3);
        let pred = predictor.predict("ETH", &rates).unwrap();
        assert!(pred.confidence < 0.5);
    }

    #[test]
    fn test_ema_weights_recent_more() {
        let predictor = FundingPredictor::new(0.9); // very high alpha
        let rates = vec![dec!(0.0001), dec!(0.0001), dec!(0.0001), dec!(0.001)];
        let ema = predictor.compute_ema(&rates);
        // EMA should be close to 0.001 (the last value) with high alpha
        assert!(ema > dec!(0.0005));
    }
}
