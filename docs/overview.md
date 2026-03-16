# Leo — Project Overview

Leo is an automated crypto trading bot built in Rust, targeting the Hyperliquid DEX. The initial strategy is **funding rate arbitrage** — capturing yield from funding rate payments on perpetual futures while maintaining delta-neutral exposure.

## Why Hyperliquid

- Decentralized exchange — no custodial risk
- Perpetual futures + spot trading on one platform
- Hourly funding rate payments
- Testnet available for paper trading
- REST + WebSocket API, straightforward to integrate

## Why Rust

- **Reliability** — type system catches bugs before they run. A trading bot that panics at 3am costs money.
- **Performance** — WebSocket stream processing, real-time signal computation, concurrent pair monitoring without GC pauses.
- **Async first-class** — tokio gives excellent concurrent WebSocket handling.
- **Single binary deployment** — no virtualenvs, no dependency hell.
- **Decimal math** — `rust_decimal` prevents floating point rounding errors on leveraged positions.

## Strategy: Funding Rate Arbitrage

On perpetual futures, a **funding rate** is paid hourly between longs and shorts to keep the perp price anchored to spot:

- **Positive funding** — longs pay shorts (market is overleveraged long)
- **Negative funding** — shorts pay longs (market is overleveraged short)

The arbitrage: take a **delta-neutral** position (e.g., long spot + short perp) and collect funding payments without directional exposure.

### Where the edge comes from

The strategy itself is well-known. The edge is in execution, timing, and intelligence:

1. **Predictive funding rate modeling** — enter before funding spikes, not after
2. **Smart pair selection** — target structurally persistent funding, avoid mean-reverting spikes
3. **Dynamic hedging** — cross-pair hedging when correlated assets have different funding profiles
4. **Entry/exit timing** — limit orders to avoid spread costs, exit before funding flips
5. **Compounding** — auto-compound collected funding into new positions
6. **Risk management** — position limits, margin monitoring, circuit breakers

### Realistic returns

- Funding rate of 0.01%/hr = ~87% APY theoretical
- Realistic after costs, flips, and downtime: **10-30% APY**
- Higher with good pair selection and predictive modeling

## Build Phases

| Phase | What | Risk |
|---|---|---|
| 1 | Exchange client + auth | Zero — just API connectivity |
| 2 | Historical data fetcher → SQLite | Zero — just collecting data |
| 3 | Backtesting engine | Zero — simulated trading |
| 4 | Analyze results, tune parameters | Zero — just analysis |
| 5 | WebSocket streams + live data recording | Zero — just recording |
| 6 | Execution engine on testnet | Zero — paper trading |
| 7 | Risk management layer | Zero — safety net |
| 8 | Mainnet with small capital | Real money |

Steps 1-7 cost nothing and validate the strategy before risking capital.
