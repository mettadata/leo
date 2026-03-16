# Leo — Data & Backtesting

## Historical Data Availability

| Data | Available from Hyperliquid API? | Method |
|---|---|---|
| Candles/OHLCV | Yes | `/info` with `type: "candleSnapshot"` — 5m, 15m, 1h, 4h, 1d |
| Funding rate history | Yes | `/info` with `type: "fundingHistory"` — paginated, 500 records/request |
| User fills/trades | Yes | Per-user only |
| Historical L2 books | No | Must collect live |
| Historical open interest | No | Must collect live |
| Liquidation history | Partial | Via user events |

## Two-Phase Data Approach

### Phase 1: Backtest with available historical data

Pull historical funding rates and candles going back months. Enough to validate the core strategy: "does entering when funding is high and persistent yield positive returns after costs?"

### Phase 2: Collect proprietary live data

Start recording from WebSocket streams on day one into SQLite. Within weeks we'll have a rich dataset that compounds as an edge:

- Funding rates (every hour, all pairs)
- L2 order book snapshots (every N seconds)
- Open interest changes
- Price + volume ticks
- Liquidation events

## API Endpoints for Historical Data

### Funding Rate History

```
POST https://api.hyperliquid.xyz/info
Content-Type: application/json

{
  "type": "fundingHistory",
  "coin": "ETH",
  "startTime": 1672531200000,
  "endTime":   1672617600000
}

Response:
[
  {
    "coin": "ETH",
    "fundingRate": "0.0000125",
    "premium": "0.0001",
    "time": 1672531200000
  },
  ...
]
```

Paginated — 500 records per request. Walk backwards from now to collect full history.

### Candle Data

```
POST https://api.hyperliquid.xyz/info
Content-Type: application/json

{
  "type": "candleSnapshot",
  "req": {
    "coin": "ETH",
    "interval": "1h",
    "startTime": 1672531200000,
    "endTime":   1672617600000
  }
}
```

### All Mid-Prices

```
POST https://api.hyperliquid.xyz/info
Content-Type: application/json

{
  "type": "allMids"
}
```

### Spot Metadata

```
POST https://api.hyperliquid.xyz/info
Content-Type: application/json

{
  "type": "spotMeta"
}
```

## SQLite Schema

```sql
-- Funding rates (historical + live collected)
CREATE TABLE funding_rates (
    coin       TEXT    NOT NULL,
    rate       TEXT    NOT NULL,    -- decimal as string, never float
    premium    TEXT    NOT NULL,
    timestamp  INTEGER NOT NULL,
    PRIMARY KEY (coin, timestamp)
);

-- Price candles
CREATE TABLE candles (
    coin       TEXT    NOT NULL,
    interval   TEXT    NOT NULL,    -- '1h', '4h', etc.
    open       TEXT    NOT NULL,
    high       TEXT    NOT NULL,
    low        TEXT    NOT NULL,
    close      TEXT    NOT NULL,
    volume     TEXT    NOT NULL,
    timestamp  INTEGER NOT NULL,
    PRIMARY KEY (coin, interval, timestamp)
);

-- Live-collected order book snapshots (phase 2)
CREATE TABLE orderbook_snapshots (
    coin       TEXT    NOT NULL,
    bids       TEXT    NOT NULL,    -- JSON array
    asks       TEXT    NOT NULL,    -- JSON array
    timestamp  INTEGER NOT NULL
);

-- Live-collected open interest (phase 2)
CREATE TABLE open_interest (
    coin       TEXT    NOT NULL,
    oi         TEXT    NOT NULL,
    timestamp  INTEGER NOT NULL,
    PRIMARY KEY (coin, timestamp)
);

-- Trade log for analysis
CREATE TABLE trades (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    coin       TEXT    NOT NULL,
    side       TEXT    NOT NULL,    -- 'buy' or 'sell'
    size       TEXT    NOT NULL,
    price      TEXT    NOT NULL,
    order_type TEXT    NOT NULL,    -- 'market', 'limit', 'trigger'
    timestamp  INTEGER NOT NULL,
    source     TEXT    NOT NULL     -- 'backtest' or 'live'
);
```

## Backtesting Engine

### Structure

```
src/backtest/
├── mod.rs
├── simulator.rs    # Walk through historical data, generate signals
├── portfolio.rs    # Track simulated positions, PnL, margin
└── report.rs       # Output results: returns, drawdown, sharpe
```

### Simulation Loop

```
for each hourly timestamp in historical data:
    1. Feed funding rates + prices to strategy
    2. Strategy emits signals (enter / exit / hold)
    3. Simulator executes signals at historical prices
    4. Account for: funding collected, trading fees, spread cost
    5. Apply same risk rules as live (circuit breakers, limits)
    6. Record state: positions, PnL, margin usage
```

### Output Metrics

| Metric | What it tells us |
|---|---|
| Total return | Did we make money? |
| Annualized return | Comparable across timeframes |
| Max drawdown | Worst peak-to-trough loss |
| Sharpe ratio | Risk-adjusted return (> 1.0 is good, > 2.0 is great) |
| Win rate per pair | Which pairs are profitable? |
| Avg time in position | How long do we hold? |
| Funding collected vs fees paid | Is the yield real after costs? |
| Funding flip frequency | How often does the trade go against us? |

### Key Questions Backtesting Answers

1. **What funding rate threshold is worth entering?** (0.01%/hr? 0.005%/hr?)
2. **How long do high-funding regimes last?** (hours? days? weeks?)
3. **How often does funding flip and destroy the trade?**
4. **What's the optimal number of concurrent pairs?**
5. **What position sizing maximizes risk-adjusted returns?**
6. **Does the prediction model outperform simple threshold-based entry?**
7. **What is the real cost of spread + fees relative to funding collected?**

### Backtesting Pitfalls to Avoid

- **Look-ahead bias** — only use data available at simulation time
- **Survivorship bias** — include delisted pairs in the dataset
- **Ignoring fees** — Hyperliquid charges taker/maker fees, include them
- **Ignoring spread** — use realistic fill prices, not mid-prices
- **Overfitting** — if it only works on one specific 3-month window, it's not real
- **Ignoring slippage** — large orders move the book, especially on smaller pairs
