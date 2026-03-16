# Leo — Risk Management

Risk management is not optional. Most blowups come from poor risk controls, not bad strategy.

## Risk Parameters (config-driven)

```toml
[risk]
# Position limits
max_position_usd = 10000        # Max USD per single position
max_total_exposure_usd = 50000  # Max total USD across all positions
max_pairs = 5                   # Max concurrent pair positions

# Margin
max_margin_usage = 0.70         # Exit positions if margin usage exceeds 70%
margin_warning = 0.50           # Log warning at 50% margin usage
auto_deleverage_at = 0.80       # Force-close worst position at 80%

# Funding
min_funding_rate = 0.0001       # 0.01%/hr minimum to enter
funding_flip_exit = true        # Auto-exit if funding flips direction
funding_exit_threshold = 0.0    # Exit if funding drops below this

# Correlation
max_correlated_exposure = 0.60  # Max 60% of capital in correlated positions

# Circuit breakers
max_hourly_loss_usd = 500       # Pause trading if hourly loss exceeds this
max_daily_loss_usd = 2000       # Halt all trading for the day
max_consecutive_losses = 3      # Pause and alert after 3 consecutive losing trades
```

## Risk Layers

### 1. Position Size Limits

Never deploy more than a configured percentage of capital per pair. Prevents concentration risk.

- Per-position cap in USD
- Total exposure cap across all positions
- Maximum number of concurrent positions

### 2. Margin Monitoring

Continuously monitor margin ratio on the perp side:

- **Warning level** (50%) — log alert, no action
- **Danger level** (70%) — stop opening new positions
- **Critical level** (80%) — auto-close worst-performing position to free margin
- **Emergency** (90%) — close all positions immediately

### 3. Funding Flip Circuit Breaker

If funding flips direction on an open position:

- Immediately evaluate: is this a temporary blip or a regime change?
- If `funding_flip_exit = true`: exit the position
- If manual mode: alert and wait for confirmation

### 4. Loss Circuit Breakers

- **Hourly loss limit** — if losses exceed threshold in any hour, pause all new entries for 1 hour
- **Daily loss limit** — if losses exceed threshold in a day, halt all trading until next day
- **Consecutive loss limit** — after N consecutive losing trades, pause and alert

### 5. Correlation Limits

Prevent having 80% of capital in correlated positions (e.g., all in ETH-ecosystem tokens):

- Track correlation between pairs
- Block new entries that would exceed correlated exposure limits
- Alert when correlation structure changes significantly

### 6. Emergency Kill Switch

A manual override that:

- Cancels all open orders
- Closes all positions at market
- Halts all trading
- Sends alert notification

Triggered by: config flag, signal handler (Ctrl+C), or extreme market conditions.

## Monitoring & Alerts

### Continuous monitoring (risk task runs every 10 seconds)

- Current margin usage across all positions
- Unrealized PnL per position
- Funding rate changes on open positions
- Account equity vs. starting equity

### Alert conditions

- Margin usage crosses warning/danger thresholds
- Funding flips on any open position
- Loss limits approaching
- Position liquidation price within 10% of current price
- API connectivity lost (can't manage positions)

### Logging

Every risk event is logged with full context via `tracing`:

```
[RISK] margin_usage=0.52 level=warning positions=3 total_exposure=25000
[RISK] funding_flip coin=SOL old_rate=0.0003 new_rate=-0.0001 action=exit
[RISK] circuit_breaker type=hourly_loss loss=520 threshold=500 action=pause
```

## Pre-Mainnet Checklist

Before deploying with real capital, verify:

- [ ] All circuit breakers tested on testnet
- [ ] Margin monitoring correctly tracks all positions
- [ ] Kill switch works and closes everything within seconds
- [ ] Loss limits correctly pause/halt trading
- [ ] Funding flip detection works reliably
- [ ] Alert system delivers notifications
- [ ] Backtest confirms positive risk-adjusted returns
- [ ] Paper trading on testnet for at least 1 week with no issues
- [ ] Start with minimum viable capital (e.g., $100-500)
