# Leo — Strategy: Funding Rate Arbitrage

## Core Concept

Perpetual futures have no expiry date. To keep the perp price anchored to spot, exchanges use a **funding rate** — a periodic payment between longs and shorts.

- **Positive funding** → longs pay shorts (market is bullish / overleveraged long)
- **Negative funding** → shorts pay longs (market is bearish / overleveraged short)
- On Hyperliquid, funding is paid **every hour**

## The Arbitrage

Take a **delta-neutral** position — no exposure to price movement:

**Example (positive funding on ETH):**

1. Buy ETH spot (or hold the asset)
2. Short ETH perp (collect funding from longs)
3. Price up? Spot gains cancel perp losses. Price down? Perp gains cancel spot losses.
4. Collect the funding payment every hour — risk-free-ish yield.

**The math:**

- ETH funding rate of 0.01% per hour
- 0.01% x 24 hours x 365 days = ~87% APY theoretical
- Realistic after costs, flips, and downtime: 10-30% APY

## Edge #1: Predictive Funding Rate Modeling

Most participants react to the *current* funding rate. We predict where it's **going**.

- Track funding rate history across all pairs
- Correlate with: open interest changes, volume spikes, liquidation cascades, price momentum
- Enter **before** funding spikes, not after everyone else piles in
- Pattern recognition across many signals simultaneously

**Inputs to the model:**
- Historical funding rates (hourly, all pairs)
- Open interest trends
- Volume profiles
- Price momentum indicators
- Liquidation event frequency
- Cross-pair funding correlations

## Edge #2: Smart Pair Selection

Not all funding opportunities are equal:

- **Avoid** pairs where funding is high but about to mean-revert
- **Target** pairs where funding is structurally persistent (e.g., narrative-driven demand during hype cycles)
- Rotate capital to wherever the best risk-adjusted yield is, not just the highest rate

**Pair ranking factors:**
- Funding rate magnitude
- Funding rate persistence (how long has it stayed elevated?)
- Funding rate volatility (stable high rate > spiky high rate)
- Liquidity / spread cost
- Correlation with existing positions

## Edge #3: Dynamic Hedging

Instead of simple spot + short:

- Use **cross-pair hedging** when correlated assets have different funding profiles
- Example: SOL funding is 0.05%/hr but a SOL-correlated token perp is 0.15%/hr — short the high-funding perp, long the low-funding perp as hedge
- Imperfect hedge, but the spread can be massive
- Monitor correlation stability — exit if correlation breaks down

## Edge #4: Entry/Exit Timing

- Use **limit orders** to avoid paying the spread (spread costs eat yield)
- Enter during high-volume periods when books are deep
- Exit *before* funding flips — detect leading indicators:
  - Open interest dropping
  - Price converging toward spot
  - Volume declining
  - Funding rate decelerating

## Edge #5: Compounding

- Auto-compound collected funding into new positions
- Use unrealized PnL as margin for new positions where possible
- Track effective APY per dollar of margin deployed
- Rotate capital to best opportunities continuously

## Signal Types

```
enum Signal {
    Enter {
        coin: String,
        direction: Direction,        // Long spot + short perp, or vice versa
        size_usd: Decimal,
        predicted_funding_persistence: Duration,
        confidence: f64,
    },
    Exit {
        coin: String,
        reason: ExitReason,          // FundingFlip, ThresholdBelow, RiskLimit, etc.
    },
    Rebalance {
        from_coin: String,
        to_coin: String,
        size_usd: Decimal,
    },
    Hold,
}
```

## Strategy Loop

Every minute:

1. Read current funding rates for all pairs
2. Update funding prediction model with new data point
3. Rank all pairs by predicted risk-adjusted yield
4. For each open position: evaluate if exit conditions are met
5. For each top-ranked pair without a position: evaluate if entry conditions are met
6. Emit signals to execution engine
7. Log everything

## Parameters to Optimize via Backtesting

| Parameter | Description | Starting range |
|---|---|---|
| `min_funding_rate` | Minimum rate to consider entry | 0.005% - 0.02% per hour |
| `min_persistence` | How many hours funding must stay elevated before entry | 3 - 24 hours |
| `exit_threshold` | Funding rate below which we exit | 0% - 0.005% |
| `max_pairs` | Maximum concurrent positions | 3 - 10 |
| `position_size` | USD per position | Depends on capital |
| `lookback_window` | Hours of history for prediction model | 24 - 168 hours |
| `rebalance_interval` | How often to rotate capital | 1 - 24 hours |
