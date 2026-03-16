use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::str::FromStr;

use crate::data::store::FundingRateRow;

/// Scored pair for ranking.
#[derive(Debug, Clone)]
pub struct PairScore {
    pub coin: String,
    pub current_rate: Decimal,
    pub avg_rate: Decimal,
    pub persistence_hours: u32,
    pub volatility: Decimal,
    pub score: Decimal,
}

/// Rank pairs by funding rate opportunity quality.
///
/// Score = avg_rate * persistence_factor / (1 + volatility_penalty)
///
/// Prefers: high average rate, long persistence, low volatility
pub fn rank_pairs(
    funding_data: &[(String, Vec<FundingRateRow>)],
    min_rate: Decimal,
    min_persistence_hours: u32,
) -> Vec<PairScore> {
    let mut scores: Vec<PairScore> = funding_data
        .iter()
        .filter_map(|(coin, rates)| {
            if rates.is_empty() {
                return None;
            }
            let score = compute_score(coin, rates, min_rate, min_persistence_hours)?;
            Some(score)
        })
        .collect();

    // Sort by score descending
    scores.sort_by(|a, b| b.score.cmp(&a.score));
    scores
}

fn compute_score(
    coin: &str,
    rates: &[FundingRateRow],
    min_rate: Decimal,
    min_persistence_hours: u32,
) -> Option<PairScore> {
    if rates.is_empty() {
        return None;
    }

    let decimals: Vec<Decimal> = rates
        .iter()
        .filter_map(|r| Decimal::from_str(&r.rate).ok())
        .collect();

    if decimals.is_empty() {
        return None;
    }

    let current_rate = *decimals.last()?;
    let abs_current = current_rate.abs();

    if abs_current < min_rate {
        return None;
    }

    let avg_rate = decimals.iter().copied().sum::<Decimal>() / Decimal::from(decimals.len());

    // Persistence: count consecutive hours where |rate| > min_rate from the end
    let persistence_hours = decimals
        .iter()
        .rev()
        .take_while(|r| r.abs() >= min_rate)
        .count() as u32;

    if persistence_hours < min_persistence_hours {
        return None;
    }

    // Volatility: standard deviation of rates
    let mean = avg_rate;
    let variance = decimals
        .iter()
        .map(|r| (*r - mean) * (*r - mean))
        .sum::<Decimal>()
        / Decimal::from(decimals.len());
    // Approximate sqrt for small numbers using Newton's method
    let volatility = approx_sqrt(variance);

    // Score: avg_rate * sqrt(persistence) / (1 + 100*volatility)
    let persistence_factor = approx_sqrt(Decimal::from(persistence_hours));
    let volatility_penalty = dec!(1) + dec!(100) * volatility;
    let score = avg_rate.abs() * persistence_factor / volatility_penalty;

    Some(PairScore {
        coin: coin.to_string(),
        current_rate,
        avg_rate,
        persistence_hours,
        volatility,
        score,
    })
}

/// Simple Newton's method sqrt for Decimal.
fn approx_sqrt(x: Decimal) -> Decimal {
    if x <= dec!(0) {
        return dec!(0);
    }
    let mut guess = x / dec!(2);
    if guess == dec!(0) {
        guess = dec!(0.0001);
    }
    for _ in 0..20 {
        guess = (guess + x / guess) / dec!(2);
    }
    guess
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rates(coin: &str, rates: &[&str]) -> (String, Vec<FundingRateRow>) {
        let rows: Vec<FundingRateRow> = rates
            .iter()
            .enumerate()
            .map(|(i, r)| FundingRateRow {
                coin: coin.to_string(),
                rate: r.to_string(),
                premium: "0".to_string(),
                timestamp: (i as u64) * 3600000,
            })
            .collect();
        (coin.to_string(), rows)
    }

    #[test]
    fn test_rank_pairs_filters_below_min_rate() {
        let data = vec![make_rates("ETH", &["0.00001", "0.00001", "0.00001"])];
        let ranked = rank_pairs(&data, dec!(0.0001), 1);
        assert!(ranked.is_empty());
    }

    #[test]
    fn test_rank_pairs_filters_below_min_persistence() {
        let data = vec![make_rates("ETH", &["0.0001", "0.00001", "0.0001"])];
        let ranked = rank_pairs(&data, dec!(0.0001), 3);
        assert!(ranked.is_empty()); // only 1 consecutive hour at end
    }

    #[test]
    fn test_rank_pairs_scores_higher_rate_better() {
        let data = vec![
            make_rates("ETH", &["0.0002", "0.0002", "0.0002", "0.0002"]),
            make_rates("BTC", &["0.0001", "0.0001", "0.0001", "0.0001"]),
        ];
        let ranked = rank_pairs(&data, dec!(0.0001), 1);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].coin, "ETH"); // higher rate ranked first
    }

    #[test]
    fn test_rank_pairs_penalizes_volatility() {
        let stable = make_rates("STABLE", &["0.0002", "0.0002", "0.0002", "0.0002"]);
        let volatile = make_rates("VOLATILE", &["0.0004", "0.0000", "0.0004", "0.0002"]);
        let data = vec![stable, volatile];
        let ranked = rank_pairs(&data, dec!(0.0001), 1);
        assert_eq!(ranked[0].coin, "STABLE"); // stable > volatile despite same avg
    }

    #[test]
    fn test_approx_sqrt() {
        let result = approx_sqrt(dec!(4));
        assert!((result - dec!(2)).abs() < dec!(0.0001));

        let result = approx_sqrt(dec!(0));
        assert_eq!(result, dec!(0));
    }

    #[test]
    fn test_empty_data() {
        let data: Vec<(String, Vec<FundingRateRow>)> = vec![];
        let ranked = rank_pairs(&data, dec!(0.0001), 1);
        assert!(ranked.is_empty());
    }
}
