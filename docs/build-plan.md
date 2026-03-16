# Leo — Build Plan

Ordered steps from zero to live trading. Each step builds on the previous.

## Step 1: Exchange Client + Auth

**Goal:** Talk to Hyperliquid from Rust.

- [ ] Initialize Rust project with Cargo
- [ ] Implement REST client (`reqwest` + `serde`)
- [ ] Define API types (request/response structs)
- [ ] Implement EIP-712 wallet signing (`ethers-rs`)
- [ ] Fetch mid-prices, metadata, account state
- [ ] Place a test order on testnet
- [ ] Verify: can read data and execute orders

**Deliverable:** Working exchange client that authenticates and trades on testnet.

## Step 2: Historical Data Fetcher

**Goal:** Build the dataset for backtesting.

- [ ] Set up SQLite database with schema
- [ ] Implement paginated funding rate history fetcher (walk backwards, all pairs)
- [ ] Implement candle/OHLCV history fetcher (all pairs, 1h interval)
- [ ] Fetch perpetual and spot metadata
- [ ] Store everything in SQLite
- [ ] Verify: can query historical funding rates and prices for any pair/timerange

**Deliverable:** SQLite database with months of historical funding rates and prices.

## Step 3: Backtesting Engine

**Goal:** Simulate the strategy on historical data.

- [ ] Build simulation loop (iterate hourly through historical data)
- [ ] Implement simulated portfolio (track positions, PnL, margin)
- [ ] Implement basic strategy: enter when funding > threshold, exit when funding < threshold
- [ ] Account for fees (maker/taker) and spread costs
- [ ] Generate report: total return, max drawdown, sharpe ratio, per-pair breakdown
- [ ] Verify: backtest produces reasonable, non-garbage results

**Deliverable:** Backtest report answering "does this strategy work?"

## Step 4: Strategy Optimization

**Goal:** Find the parameters that maximize risk-adjusted returns.

- [ ] Sweep across parameter ranges (funding thresholds, position counts, lookback windows)
- [ ] Implement funding rate prediction model (moving averages, trend detection)
- [ ] Compare prediction-based entry vs. simple threshold entry
- [ ] Identify which pairs have been most profitable historically
- [ ] Test correlation-based position limits
- [ ] Guard against overfitting (out-of-sample testing)

**Deliverable:** Optimized parameter set with out-of-sample validation.

## Step 5: WebSocket Streams + Live Data

**Goal:** Real-time data pipeline.

- [ ] Connect to Hyperliquid WebSocket
- [ ] Subscribe to: allMids, l2Book (per pair), userEvents
- [ ] Parse and store incoming data to SQLite
- [ ] Start collecting proprietary data: order book snapshots, OI proxies
- [ ] Implement reconnection logic (WebSocket drops happen)
- [ ] Verify: data flows reliably for 24+ hours without gaps

**Deliverable:** Live data pipeline recording to SQLite continuously.

## Step 6: Execution Engine (Testnet)

**Goal:** Paper trade the strategy with real market data.

- [ ] Connect strategy signals to order placement
- [ ] Implement limit order placement with retry logic
- [ ] Implement position entry (spot + perp hedge)
- [ ] Implement position exit (close both legs)
- [ ] Handle partial fills
- [ ] Track live PnL and compare to backtest expectations
- [ ] Run on testnet for at least 1 week

**Deliverable:** Bot running on testnet, placing real orders with fake money.

## Step 7: Risk Management

**Goal:** Safety net before real money.

- [ ] Implement position size limits
- [ ] Implement margin monitoring with threshold alerts
- [ ] Implement funding flip circuit breaker
- [ ] Implement loss circuit breakers (hourly, daily, consecutive)
- [ ] Implement emergency kill switch
- [ ] Implement correlation exposure limits
- [ ] Test every circuit breaker on testnet
- [ ] Verify: kill switch closes everything within seconds

**Deliverable:** All risk controls tested and operational.

## Step 8: Mainnet

**Goal:** Go live with real capital.

- [ ] Switch config to mainnet API
- [ ] Start with minimum capital ($100-500)
- [ ] Monitor closely for first 48 hours
- [ ] Compare live performance to backtest/paper results
- [ ] Gradually increase capital if performance matches expectations
- [ ] Set up alerts for risk events

**Deliverable:** Leo trading live on Hyperliquid.

## Step 9: Multi-Exchange Support

**Goal:** Add a second exchange (e.g., Binance) for cross-exchange funding arb.

- [ ] Extract `Exchange` trait from Hyperliquid client
- [ ] Move Hyperliquid-specific code into `exchange/hyperliquid/`
- [ ] Implement Binance connector (`exchange/binance/`)
- [ ] Implement cross-exchange funding rate comparison
- [ ] Add cross-exchange position tracking to risk layer
- [ ] Test on testnet (both exchanges)
- [ ] Deploy with small capital on both venues

**Deliverable:** Leo arbitraging funding rate differentials across exchanges.

## Timeline Estimate

Steps 1-4 can be done without any exchange account or capital — pure development and analysis.
Steps 5-7 require a Hyperliquid testnet wallet.
Step 8 requires real capital and a mainnet wallet.
Step 9 requires accounts and capital on both exchanges.
