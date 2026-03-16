use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::collections::HashMap;

/// Simulated position for backtesting.
#[derive(Debug, Clone)]
pub struct SimPosition {
    pub coin: String,
    pub size: Decimal,
    pub entry_price: Decimal,
    pub funding_collected: Decimal,
    pub fees_paid: Decimal,
    pub entry_time: u64,
}

/// Simulated portfolio for backtesting.
#[derive(Debug)]
pub struct SimPortfolio {
    pub starting_capital: Decimal,
    pub cash: Decimal,
    pub positions: HashMap<String, SimPosition>,
    pub total_fees_paid: Decimal,
    pub total_funding_collected: Decimal,
    pub total_trades: u32,
    pub winning_trades: u32,
    pub losing_trades: u32,
    pub pnl_history: Vec<PnlSnapshot>,
    pub maker_fee: Decimal,
    pub taker_fee: Decimal,
    pub spread_cost: Decimal, // assumed spread cost as fraction of price
}

#[derive(Debug, Clone)]
pub struct PnlSnapshot {
    pub timestamp: u64,
    pub equity: Decimal,      // cash + unrealized pnl
    pub cash: Decimal,
    pub unrealized_pnl: Decimal,
    pub total_funding: Decimal,
}

impl SimPortfolio {
    pub fn new(starting_capital: Decimal) -> Self {
        Self {
            starting_capital,
            cash: starting_capital,
            positions: HashMap::new(),
            total_fees_paid: dec!(0),
            total_funding_collected: dec!(0),
            total_trades: 0,
            winning_trades: 0,
            losing_trades: 0,
            pnl_history: Vec::new(),
            maker_fee: dec!(0.0001),   // 0.01%
            taker_fee: dec!(0.00035),  // 0.035%
            spread_cost: dec!(0.0002), // assumed 0.02% spread
        }
    }

    /// Enter a delta-neutral position.
    /// Opens both spot (buy) and perp (short) at given price.
    pub fn enter_position(
        &mut self,
        coin: &str,
        size_usd: Decimal,
        price: Decimal,
        timestamp: u64,
    ) {
        if price <= dec!(0) || size_usd <= dec!(0) {
            return;
        }

        let size = size_usd / price;

        // Fee: taker on entry (both legs)
        let entry_fee = size_usd * self.taker_fee * dec!(2);
        // Spread cost
        let spread = size_usd * self.spread_cost;
        let total_cost = entry_fee + spread;

        self.cash -= total_cost;
        self.total_fees_paid += total_cost;

        let position = SimPosition {
            coin: coin.to_string(),
            size,
            entry_price: price,
            funding_collected: dec!(0),
            fees_paid: total_cost,
            entry_time: timestamp,
        };

        self.positions.insert(coin.to_string(), position);
        self.total_trades += 1;
    }

    /// Exit a position. Returns PnL (funding collected minus costs).
    pub fn exit_position(&mut self, coin: &str, price: Decimal, _timestamp: u64) -> Option<Decimal> {
        let position = self.positions.remove(coin)?;

        // Exit fees
        let position_value = position.size * price;
        let exit_fee = position_value * self.taker_fee * dec!(2);
        let spread = position_value * self.spread_cost;
        let exit_cost = exit_fee + spread;

        self.cash -= exit_cost;
        self.total_fees_paid += exit_cost;

        // PnL from delta-neutral: should be ~0 from price movement
        // (long spot cancels short perp), so PnL = funding - fees
        let pnl = position.funding_collected - position.fees_paid - exit_cost;

        if pnl > dec!(0) {
            self.winning_trades += 1;
        } else {
            self.losing_trades += 1;
        }

        self.cash += position.funding_collected;

        Some(pnl)
    }

    /// Apply a funding payment to an open position.
    pub fn apply_funding(&mut self, coin: &str, rate: Decimal, price: Decimal) {
        if let Some(pos) = self.positions.get_mut(coin) {
            // Funding payment = position_size * price * rate
            let payment = pos.size * price * rate;
            pos.funding_collected += payment;
            self.total_funding_collected += payment;
        }
    }

    /// Record a PnL snapshot at a given timestamp.
    pub fn snapshot(&mut self, timestamp: u64, prices: &HashMap<String, Decimal>) {
        let unrealized: Decimal = self
            .positions
            .values()
            .map(|p| {
                let _current_price = prices.get(&p.coin).copied().unwrap_or(p.entry_price);
                // Delta-neutral: unrealized from price movement ≈ 0
                // Unrealized from funding collected but not yet realized
                p.funding_collected
            })
            .sum();

        self.pnl_history.push(PnlSnapshot {
            timestamp,
            equity: self.cash + unrealized,
            cash: self.cash,
            unrealized_pnl: unrealized,
            total_funding: self.total_funding_collected,
        });
    }

    /// Current equity (approximate).
    pub fn equity(&self) -> Decimal {
        self.cash
            + self
                .positions
                .values()
                .map(|p| p.funding_collected)
                .sum::<Decimal>()
    }

    pub fn return_pct(&self) -> Decimal {
        if self.starting_capital == dec!(0) {
            return dec!(0);
        }
        (self.equity() - self.starting_capital) / self.starting_capital * dec!(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_portfolio_creation() {
        let portfolio = SimPortfolio::new(dec!(10000));
        assert_eq!(portfolio.cash, dec!(10000));
        assert_eq!(portfolio.equity(), dec!(10000));
    }

    #[test]
    fn test_enter_position() {
        let mut portfolio = SimPortfolio::new(dec!(10000));
        portfolio.enter_position("ETH", dec!(1000), dec!(2000), 0);

        assert!(portfolio.positions.contains_key("ETH"));
        assert!(portfolio.cash < dec!(10000)); // fees deducted
        assert_eq!(portfolio.total_trades, 1);
    }

    #[test]
    fn test_exit_position() {
        let mut portfolio = SimPortfolio::new(dec!(10000));
        portfolio.enter_position("ETH", dec!(1000), dec!(2000), 0);

        // Simulate funding
        portfolio.apply_funding("ETH", dec!(0.0001), dec!(2000));

        let pnl = portfolio.exit_position("ETH", dec!(2000), 1000);
        assert!(pnl.is_some());
        assert!(!portfolio.positions.contains_key("ETH"));
    }

    #[test]
    fn test_apply_funding() {
        let mut portfolio = SimPortfolio::new(dec!(10000));
        portfolio.enter_position("ETH", dec!(1000), dec!(2000), 0);

        let size = portfolio.positions["ETH"].size;
        portfolio.apply_funding("ETH", dec!(0.0001), dec!(2000));

        let expected_payment = size * dec!(2000) * dec!(0.0001);
        assert_eq!(
            portfolio.positions["ETH"].funding_collected,
            expected_payment
        );
    }

    #[test]
    fn test_return_pct() {
        let mut portfolio = SimPortfolio::new(dec!(10000));
        // Manually add some cash as profit
        portfolio.cash = dec!(11000);
        assert_eq!(portfolio.return_pct(), dec!(10));
    }

    #[test]
    fn test_snapshot() {
        let mut portfolio = SimPortfolio::new(dec!(10000));
        let prices = HashMap::new();
        portfolio.snapshot(0, &prices);
        assert_eq!(portfolio.pnl_history.len(), 1);
    }

    #[test]
    fn test_exit_nonexistent_position() {
        let mut portfolio = SimPortfolio::new(dec!(10000));
        assert!(portfolio.exit_position("NOPE", dec!(100), 0).is_none());
    }
}
