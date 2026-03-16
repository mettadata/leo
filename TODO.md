# Leo — TODO

## Step 1: Exchange Client + Auth
- [x] Initialize Rust project with Cargo
- [x] Implement REST client (reqwest + serde)
- [x] Define API types (request/response structs)
- [x] Implement EIP-712 wallet signing (alloy)
- [x] Wallet generation for testnet
- [ ] Integration test: fetch mid-prices from testnet
- [ ] Integration test: place test order on testnet (needs funded wallet)

## Step 2: Historical Data Fetcher
- [x] Set up SQLite database with schema
- [x] Implement paginated funding rate history fetcher
- [x] Implement candle/OHLCV history fetcher
- [ ] Fetch perpetual and spot metadata and store
- [ ] Run initial data pull for top 20 pairs
- [ ] Verify: query historical funding rates for any pair/timerange

## Step 3: Backtesting Engine
- [x] Build simulation loop (iterate hourly through historical data)
- [x] Implement simulated portfolio (track positions, PnL, margin)
- [x] Implement basic strategy: enter when funding > threshold, exit when below
- [x] Account for fees (maker/taker) and spread costs
- [x] Generate report: total return, max drawdown, Sharpe ratio
- [ ] Per-pair breakdown in report
- [ ] Avg position duration in report

## Step 4: Strategy Optimization
- [x] Funding rate prediction model (EMA + trend detection)
- [x] Pair ranking by opportunity quality
- [ ] Parameter sweep across ranges
- [ ] Compare prediction-based entry vs simple threshold entry
- [ ] Out-of-sample testing / walk-forward validation
- [ ] Identify which pairs are historically most profitable

## Step 5: WebSocket Streams + Live Data
- [x] WebSocket manager with reconnection logic
- [x] Subscribe to allMids, l2Book, userEvents
- [ ] Parse and store incoming data to SQLite continuously
- [ ] Collect order book snapshots at configurable interval
- [ ] Verify: data flows reliably for 24+ hours without gaps

## Step 6: Execution Engine (Testnet)
- [x] Order placement (limit orders)
- [x] Order cancellation
- [x] Delta-neutral hedge position management
- [x] Entry/exit timing logic
- [ ] Handle partial fills
- [ ] Retry logic for failed orders
- [ ] Live PnL tracking vs backtest comparison
- [ ] Run on testnet for 2-4 weeks

## Step 7: Risk Management
- [x] Position size limits
- [x] Margin monitoring with threshold levels
- [x] Circuit breakers (hourly loss, daily loss, consecutive losses)
- [ ] Funding flip circuit breaker (connected to live data)
- [ ] Correlation exposure limits (need correlation calculation)
- [ ] Emergency kill switch (connected to execution)
- [ ] Test every circuit breaker on testnet

## Step 8: Observability
- [ ] Telegram bot integration (alerts for risk events, trade entries/exits, daily PnL)
- [ ] CLI commands: `leo status`, `leo positions`, `leo pnl`
- [ ] Structured logging for all trade and risk events

## Step 9: Mainnet
- [ ] Config flag for mainnet
- [ ] Start with $500
- [ ] Monitor + compare to backtest
- [ ] Alert system for risk events

## Step 10: Multi-Exchange Support
- [ ] Extract Exchange trait from Hyperliquid client
- [ ] Binance connector
- [ ] Cross-exchange funding rate comparison
- [ ] Cross-exchange position tracking in risk layer

## Known Issues / Loop Back
- Testnet faucet requires mainnet deposit first ($5 USDC on Arbitrum)
- `alloy` v1.7.3 signature API: `sig.v()` returns `bool`, confirmed working
- Spot liquidity on Hyperliquid may be insufficient for some pairs — validate before building spot leg
- Consider `alloy` breaking changes on future updates
- Funding prediction model is basic (EMA + linear regression) — revisit after backtesting with real data
- Dead code warnings from unused re-exports — will resolve as modules get wired together
