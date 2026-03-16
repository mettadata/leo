# Leo — Hyperliquid API Reference

Quick reference for the Hyperliquid API endpoints used by Leo.

## Base URLs

| Environment | URL |
|---|---|
| Mainnet | `https://api.hyperliquid.xyz` |
| Testnet | `https://api.hyperliquid-testnet.xyz` |

## Info Endpoint (read-only, no auth required)

All requests: `POST /info` with `Content-Type: application/json`

### All Mid-Prices

```json
{ "type": "allMids" }
```

Returns mid-prices for all perpetual and spot coins. If order book is empty, uses last trade price.

### Funding Rate History

```json
{
  "type": "fundingHistory",
  "coin": "ETH",
  "startTime": 1672531200000,
  "endTime":   1672617600000
}
```

Paginated — 500 records per request. Use `startTime` of last returned record for next page.

### Candle Snapshots

```json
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

Intervals: `5m`, `15m`, `1h`, `4h`, `1d`

### Perpetual Metadata

```json
{ "type": "meta" }
```

Returns universe of available perp markets with asset indices, max leverage, etc.

### Spot Metadata

```json
{ "type": "spotMeta" }
```

Returns token list and trading pair universe.

### User Open Orders

```json
{
  "type": "openOrders",
  "user": "0x..."
}
```

### User State (Positions + Margin)

```json
{
  "type": "clearinghouseState",
  "user": "0x..."
}
```

### Spot Balances

```json
{
  "type": "spotClearinghouseState",
  "user": "0x..."
}
```

### L2 Order Book

```json
{
  "type": "l2Book",
  "coin": "ETH"
}
```

### All Perpetual DEXs

```json
{ "type": "perpDexs" }
```

## Exchange Endpoint (requires auth)

All requests: `POST /exchange` with wallet signature.

### Place Order

```json
{
  "type": "order",
  "orders": [{
    "a": 1,                          // asset index
    "b": true,                       // is_buy
    "p": "2000.0",                   // price
    "s": "0.1",                      // size
    "r": false,                      // reduce_only
    "t": {
      "limit": { "tif": "Gtc" }     // Gtc, Ioc, or Alo (post-only)
    },
    "c": "my-client-id"              // optional client order ID
  }],
  "grouping": "na",                  // "na", "normalTpsl", "positionTpsl"
  "builder": null
}
```

### Order Types

| Type | Description |
|---|---|
| `{ "limit": { "tif": "Gtc" } }` | Good-till-cancelled — stays until filled or cancelled |
| `{ "limit": { "tif": "Ioc" } }` | Immediate-or-cancel — fills immediately or cancels remaining |
| `{ "limit": { "tif": "Alo" } }` | Add-liquidity-only (post-only) — rejected if would cross the spread |
| `{ "trigger": { "isMarket": true, "triggerPx": "1950.0", "tpsl": "sl" } }` | Stop-loss market order |
| `{ "trigger": { "isMarket": false, "triggerPx": "1950.0", "tpsl": "sl" } }` | Stop-loss limit order |
| `{ "trigger": { "isMarket": true, "triggerPx": "2100.0", "tpsl": "tp" } }` | Take-profit market order |

### Cancel Order

```json
{
  "type": "cancel",
  "cancels": [{
    "a": 1,          // asset index
    "o": 91490942    // order ID
  }]
}
```

## WebSocket Streams

Connect to: `wss://api.hyperliquid.xyz/ws` (mainnet) or `wss://api.hyperliquid-testnet.xyz/ws` (testnet)

### Subscribe to All Mid-Prices

```json
{
  "method": "subscribe",
  "subscription": { "type": "allMids" }
}
```

### Subscribe to L2 Book

```json
{
  "method": "subscribe",
  "subscription": { "type": "l2Book", "coin": "ETH" }
}
```

### Subscribe to User Events

```json
{
  "method": "subscribe",
  "subscription": { "type": "userEvents", "user": "0x..." }
}
```

## Authentication

Hyperliquid uses **EIP-712 typed data signing** with an Ethereum wallet. The exchange endpoint requires:

1. Construct the action payload
2. Sign with wallet private key using EIP-712
3. Include signature in the request

The Python SDK handles this with `eth_account`. In Rust, use `ethers-rs` for equivalent signing.

## Rate Limits

- Info endpoint: generous, suitable for polling
- Exchange endpoint: rate limits apply per-user
- WebSocket: preferred for real-time data (no polling needed)

## Fees

- Maker: 0.01% (may vary)
- Taker: 0.035% (may vary)
- Check current fee schedule on Hyperliquid docs

Important for backtesting: always include fees in simulations. Taker fees on both entry and exit legs eat into funding yield.
