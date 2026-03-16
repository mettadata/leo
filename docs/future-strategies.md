# Leo — Future Strategies

Strategies that can be built on the same infrastructure (exchange client, WebSocket feeds, execution engine, risk management, SQLite).

## Low Effort (minor modifications to funding arb)

### Funding Rate Mean Reversion
Trade the *direction* of funding rate changes rather than collecting funding. When funding spikes abnormally high, it tends to revert — short the perp before the rate normalizes, close after.

### Basis Trading
Exploit price divergence between spot and perp. When perp trades at a premium/discount to spot beyond a threshold, arb the spread. Very similar to funding arb, uses the same delta-neutral positioning. **Most natural second strategy.**

### Cross-Exchange Funding Arb
Capture funding rate differentials between venues (e.g., Hyperliquid vs Binance). Same pair, different funding rates. Requires adding a second exchange connector.

## Medium Effort (new strategy logic, same infra)

### Liquidation Hunting
Monitor large positions and margin levels. When a big position is near liquidation, front-run the cascade. Hyperliquid's clearinghouse data provides some visibility.

### Market Making
Post limit orders on both sides, collect the spread. Works well on less liquid Hyperliquid pairs where spreads are wider. Leverages planned order book data collection.

### Momentum / Mean-Reversion on Perps
Classic quant signals (RSI, VWAP deviation, volume profiles) applied to perp trading. Candle data and WebSocket feeds already support this.

### Open Interest Signals
OI spikes often precede large moves. Track OI changes across pairs and trade breakouts/breakdowns.

## Higher Effort (more infrastructure)

### Statistical Arbitrage (Pairs Trading)
Trade mean-reversion of correlated pair ratios on Hyperliquid perps (e.g., SOL/ETH ratio deviating from historical mean).

### Event-Driven
Trade around token unlocks, airdrops, listings. Requires external data source for event calendars.

## Notes

- The architecture supports adding new strategies as new files in `src/strategy/` — the signal enum pattern makes this modular.
- ~80% of infrastructure built for funding arb is reusable across all of the above.
- Basis trading is the recommended second strategy due to similarity with funding arb.
