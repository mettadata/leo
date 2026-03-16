# Leo — Architecture

## Project Structure

```
leo/
├── Cargo.toml
├── config/
│   └── default.toml              # API keys, risk params, pair configs
├── docs/
│   ├── overview.md
│   ├── architecture.md
│   ├── data-and-backtesting.md
│   ├── strategy.md
│   ├── risk-management.md
│   └── hyperliquid-api.md
├── src/
│   ├── main.rs                   # Entry point, tokio runtime, orchestration
│   ├── config.rs                 # Config loading + validation
│   │
│   ├── exchange/                 # Hyperliquid connectivity
│   │   ├── mod.rs
│   │   ├── client.rs             # REST client (reqwest + serde)
│   │   ├── websocket.rs          # WebSocket streams (tokio-tungstenite)
│   │   ├── types.rs              # API request/response types
│   │   └── auth.rs               # Wallet signing (ethers-rs)
│   │
│   ├── data/                     # Market data layer
│   │   ├── mod.rs
│   │   ├── funding.rs            # Funding rate collection + history
│   │   ├── orderbook.rs          # L2 book snapshots
│   │   ├── positions.rs          # Account state tracking
│   │   └── store.rs              # Local storage (SQLite via rusqlite)
│   │
│   ├── strategy/                 # Signal generation
│   │   ├── mod.rs
│   │   ├── funding_predict.rs    # Funding rate prediction model
│   │   ├── pair_ranker.rs        # Rank pairs by opportunity quality
│   │   └── signals.rs            # Entry/exit signal types
│   │
│   ├── execution/                # Order management
│   │   ├── mod.rs
│   │   ├── orders.rs             # Place, cancel, modify orders
│   │   ├── hedger.rs             # Delta-neutral hedge management
│   │   └── timing.rs             # Entry/exit timing logic
│   │
│   ├── risk/                     # Risk management
│   │   ├── mod.rs
│   │   ├── limits.rs             # Position size, exposure limits
│   │   ├── margin.rs             # Margin monitoring + auto-deleverage
│   │   └── circuit_breaker.rs    # Kill switches
│   │
│   └── backtest/                 # Backtesting engine
│       ├── mod.rs
│       ├── simulator.rs          # Walk through historical data, generate signals
│       ├── portfolio.rs          # Track simulated positions, PnL, margin
│       └── report.rs             # Output results: returns, drawdown, sharpe
│
└── tests/
    ├── backtest/                 # Historical backtesting scenarios
    └── integration/              # Testnet integration tests
```

## System Diagram

```
                    ┌──────────────┐
                    │   main.rs    │
                    │  (tokio rt)  │
                    └──────┬───────┘
                           │ spawns tasks
            ┌──────────────┼──────────────┐
            ▼              ▼              ▼
    ┌──────────────┐ ┌──────────┐ ┌────────────┐
    │  WebSocket   │ │ Strategy │ │    Risk     │
    │  listener    │ │   loop   │ │  monitor    │
    │  (funding,   │ │ (every   │ │ (continuous │
    │   prices,    │ │  minute) │ │  margin +   │
    │   books)     │ │          │ │  exposure)  │
    └──────┬───────┘ └────┬─────┘ └─────┬──────┘
           │              │             │
           ▼              ▼             ▼
    ┌─────────────────────────────────────────┐
    │        Shared State (Arc<RwLock>)       │
    │  - current funding rates per pair       │
    │  - funding history                      │
    │  - open positions                       │
    │  - account margin                       │
    └─────────────────────┬───────────────────┘
                          │
                          ▼
                ┌───────────────────┐
                │ Execution Engine  │
                │ (sends orders to  │
                │  Hyperliquid API) │
                └───────────────────┘
```

## Communication Pattern

Channel-based communication between async tasks. No shared mutexes on the hot path.

```
WebSocket streams
    → mpsc::channel →
        Strategy loop (generates signals)
            → mpsc::channel →
                Execution engine (places orders)
                    ↕
                Risk monitor (can kill orders/positions)
```

## Core Dependencies

```toml
[dependencies]
tokio = { version = "1", features = ["full"] }           # Async runtime
reqwest = { version = "0.12", features = ["json"] }      # HTTP client
tokio-tungstenite = "0.24"                                # WebSocket client
serde = { version = "1", features = ["derive"] }          # Serialization
serde_json = "1"                                          # JSON parsing
ethers = "2"                                              # Wallet signing for auth
rusqlite = { version = "0.32", features = ["bundled"] }   # Local data store
tracing = "0.1"                                           # Structured logging
tracing-subscriber = "0.3"                                # Log output
toml = "0.8"                                              # Config parsing
rust_decimal = "1"                                        # Precise decimal math
chrono = "0.4"                                            # Timestamps
thiserror = "2"                                           # Error types
```

## Key Design Decisions

### 1. Decimal math everywhere

`rust_decimal` for all price/size calculations. A floating point rounding error on a leveraged position is real money lost.

### 2. SQLite for persistence

Store funding rate history, order book snapshots, and trade logs locally. Survives restarts, enables backtesting on collected data. No external database to manage.

### 3. Config-driven risk limits

Risk parameters live in config files, not code. Tighten limits without recompiling.

### 4. Testnet by default

Everything targets testnet. Mainnet requires an explicit config flag.

### 5. Structured logging with tracing

Every order, signal, and risk event is logged with full context for post-mortem analysis.

### 6. Exchange abstraction (future)

Initially built directly against Hyperliquid. When a second exchange is needed (e.g., Binance for cross-exchange funding arb), extract an `Exchange` trait and move Hyperliquid-specific code into `exchange/hyperliquid/`. Strategy, execution, and risk layers work against the trait — exchange-agnostic.

```
exchange/
├── mod.rs                 # Exchange trait
├── types.rs               # Shared types
├── hyperliquid/           # Hyperliquid implementation
└── binance/               # Binance implementation (future)
```
