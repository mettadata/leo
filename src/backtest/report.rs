use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use super::portfolio::{PnlSnapshot, SimPortfolio};

/// Backtesting report with key performance metrics.
#[derive(Debug)]
pub struct BacktestReport {
    pub total_return: Decimal,
    pub total_return_pct: Decimal,
    pub max_drawdown_pct: Decimal,
    pub sharpe_ratio: f64,
    pub total_trades: u32,
    pub winning_trades: u32,
    pub losing_trades: u32,
    pub win_rate: f64,
    pub total_fees: Decimal,
    pub total_funding: Decimal,
    pub net_yield: Decimal, // funding - fees
    pub avg_position_hours: f64,
}

impl std::fmt::Display for BacktestReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "=== Backtest Report ===")?;
        writeln!(f, "Total Return:      {} ({:.2}%)", self.total_return, self.total_return_pct)?;
        writeln!(f, "Max Drawdown:      {:.2}%", self.max_drawdown_pct)?;
        writeln!(f, "Sharpe Ratio:      {:.3}", self.sharpe_ratio)?;
        writeln!(f, "Trades:            {} (W: {} / L: {})", self.total_trades, self.winning_trades, self.losing_trades)?;
        writeln!(f, "Win Rate:          {:.1}%", self.win_rate * 100.0)?;
        writeln!(f, "Total Fees:        {}", self.total_fees)?;
        writeln!(f, "Total Funding:     {}", self.total_funding)?;
        writeln!(f, "Net Yield:         {}", self.net_yield)?;
        writeln!(f, "Avg Position:      {:.1} hours", self.avg_position_hours)?;
        Ok(())
    }
}

/// Generate a report from a completed backtest portfolio.
pub fn generate_report(portfolio: &SimPortfolio) -> BacktestReport {
    let total_return = portfolio.equity() - portfolio.starting_capital;
    let total_return_pct = portfolio.return_pct();
    let max_drawdown_pct = compute_max_drawdown(&portfolio.pnl_history);
    let sharpe_ratio = compute_sharpe(&portfolio.pnl_history);

    let win_rate = if portfolio.total_trades > 0 {
        portfolio.winning_trades as f64 / portfolio.total_trades as f64
    } else {
        0.0
    };

    BacktestReport {
        total_return,
        total_return_pct,
        max_drawdown_pct,
        sharpe_ratio,
        total_trades: portfolio.total_trades,
        winning_trades: portfolio.winning_trades,
        losing_trades: portfolio.losing_trades,
        win_rate,
        total_fees: portfolio.total_fees_paid,
        total_funding: portfolio.total_funding_collected,
        net_yield: portfolio.total_funding_collected - portfolio.total_fees_paid,
        avg_position_hours: 0.0, // TODO: compute from trade timestamps
    }
}

/// Max drawdown as percentage from peak equity.
fn compute_max_drawdown(history: &[PnlSnapshot]) -> Decimal {
    if history.is_empty() {
        return dec!(0);
    }

    let mut peak = dec!(0);
    let mut max_dd = dec!(0);

    for snap in history {
        if snap.equity > peak {
            peak = snap.equity;
        }
        if peak > dec!(0) {
            let dd = (peak - snap.equity) / peak * dec!(100);
            if dd > max_dd {
                max_dd = dd;
            }
        }
    }

    max_dd
}

/// Annualized Sharpe ratio from equity snapshots.
/// Assumes hourly snapshots.
fn compute_sharpe(history: &[PnlSnapshot]) -> f64 {
    if history.len() < 2 {
        return 0.0;
    }

    let returns: Vec<f64> = history
        .windows(2)
        .filter_map(|w| {
            let prev = f64::try_from(w[0].equity).ok()?;
            let curr = f64::try_from(w[1].equity).ok()?;
            if prev == 0.0 {
                None
            } else {
                Some((curr - prev) / prev)
            }
        })
        .collect();

    if returns.is_empty() {
        return 0.0;
    }

    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;
    let variance = returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / n;
    let std_dev = variance.sqrt();

    if std_dev == 0.0 {
        return 0.0;
    }

    // Annualize: hourly -> yearly = sqrt(8760)
    let annualization = (8760.0_f64).sqrt();
    (mean / std_dev) * annualization
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_report_empty_portfolio() {
        let portfolio = SimPortfolio::new(dec!(10000));
        let report = generate_report(&portfolio);
        assert_eq!(report.total_return, dec!(0));
        assert_eq!(report.total_trades, 0);
    }

    #[test]
    fn test_max_drawdown() {
        let history = vec![
            PnlSnapshot { timestamp: 0, equity: dec!(100), cash: dec!(100), unrealized_pnl: dec!(0), total_funding: dec!(0) },
            PnlSnapshot { timestamp: 1, equity: dec!(110), cash: dec!(110), unrealized_pnl: dec!(0), total_funding: dec!(0) },
            PnlSnapshot { timestamp: 2, equity: dec!(90), cash: dec!(90), unrealized_pnl: dec!(0), total_funding: dec!(0) },
            PnlSnapshot { timestamp: 3, equity: dec!(105), cash: dec!(105), unrealized_pnl: dec!(0), total_funding: dec!(0) },
        ];
        let dd = compute_max_drawdown(&history);
        // Peak was 110, trough was 90 -> 18.18%
        assert!(dd > dec!(18) && dd < dec!(19));
    }

    #[test]
    fn test_max_drawdown_empty() {
        assert_eq!(compute_max_drawdown(&[]), dec!(0));
    }

    #[test]
    fn test_sharpe_constant_growth() {
        let history: Vec<PnlSnapshot> = (0..100)
            .map(|i| PnlSnapshot {
                timestamp: i,
                equity: dec!(10000) + Decimal::from(i) * dec!(10),
                cash: dec!(10000),
                unrealized_pnl: dec!(0),
                total_funding: dec!(0),
            })
            .collect();
        let sharpe = compute_sharpe(&history);
        // Constant positive returns should give very high Sharpe
        assert!(sharpe > 10.0);
    }

    #[test]
    fn test_sharpe_insufficient_data() {
        assert_eq!(compute_sharpe(&[]), 0.0);
    }

    #[test]
    fn test_report_display() {
        let portfolio = SimPortfolio::new(dec!(10000));
        let report = generate_report(&portfolio);
        let display = format!("{}", report);
        assert!(display.contains("Backtest Report"));
        assert!(display.contains("Total Return"));
    }
}
