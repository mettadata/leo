use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// --- Info API Request Types ---

#[derive(Debug, Serialize)]
#[serde(tag = "type")]
pub enum InfoRequest {
    #[serde(rename = "allMids")]
    AllMids,

    #[serde(rename = "meta")]
    Meta,

    #[serde(rename = "spotMeta")]
    SpotMeta,

    #[serde(rename = "fundingHistory")]
    FundingHistory {
        coin: String,
        #[serde(rename = "startTime")]
        start_time: u64,
        #[serde(rename = "endTime")]
        end_time: Option<u64>,
    },

    #[serde(rename = "candleSnapshot")]
    CandleSnapshot { req: CandleRequest },

    #[serde(rename = "l2Book")]
    L2Book { coin: String },

    #[serde(rename = "clearinghouseState")]
    ClearinghouseState { user: String },

    #[serde(rename = "spotClearinghouseState")]
    SpotClearinghouseState { user: String },

    #[serde(rename = "openOrders")]
    OpenOrders { user: String },
}

#[derive(Debug, Serialize)]
pub struct CandleRequest {
    pub coin: String,
    pub interval: String,
    #[serde(rename = "startTime")]
    pub start_time: u64,
    #[serde(rename = "endTime")]
    pub end_time: Option<u64>,
}

// --- Info API Response Types ---

/// Mid-prices: coin -> price string
pub type AllMids = HashMap<String, String>;

#[derive(Debug, Deserialize)]
pub struct FundingRate {
    pub coin: String,
    #[serde(rename = "fundingRate")]
    pub funding_rate: String,
    pub premium: String,
    pub time: u64,
}

#[derive(Debug, Deserialize)]
pub struct Candle {
    #[serde(rename = "t")]
    pub open_time: u64,
    #[serde(rename = "T")]
    pub close_time: u64,
    #[serde(rename = "s")]
    pub coin: String,
    #[serde(rename = "i")]
    pub interval: String,
    #[serde(rename = "o")]
    pub open: String,
    #[serde(rename = "h")]
    pub high: String,
    #[serde(rename = "l")]
    pub low: String,
    #[serde(rename = "c")]
    pub close: String,
    #[serde(rename = "v")]
    pub volume: String,
    #[serde(rename = "n")]
    pub num_trades: u64,
}

#[derive(Debug, Deserialize)]
pub struct Meta {
    pub universe: Vec<AssetMeta>,
}

#[derive(Debug, Deserialize)]
pub struct AssetMeta {
    pub name: String,
    #[serde(rename = "szDecimals")]
    pub sz_decimals: u32,
    #[serde(rename = "maxLeverage")]
    pub max_leverage: u32,
    #[serde(rename = "onlyIsolated")]
    pub only_isolated: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct SpotMeta {
    pub tokens: Vec<SpotToken>,
    pub universe: Vec<SpotMarket>,
}

#[derive(Debug, Deserialize)]
pub struct SpotToken {
    pub name: String,
    pub index: u32,
    #[serde(rename = "szDecimals")]
    pub sz_decimals: u32,
    #[serde(rename = "weiDecimals")]
    pub wei_decimals: u32,
}

#[derive(Debug, Deserialize)]
pub struct SpotMarket {
    pub name: String,
    pub tokens: Vec<u32>,
    pub index: u32,
    #[serde(rename = "isCanonical")]
    pub is_canonical: bool,
}

#[derive(Debug, Deserialize)]
pub struct L2Book {
    pub coin: String,
    pub levels: Vec<Vec<L2Level>>,
    pub time: u64,
}

#[derive(Debug, Deserialize, serde::Serialize)]
pub struct L2Level {
    pub px: String,
    pub sz: String,
    pub n: u64,
}

// --- User State ---

#[derive(Debug, Deserialize)]
pub struct ClearinghouseState {
    #[serde(rename = "marginSummary")]
    pub margin_summary: MarginSummary,
    #[serde(rename = "crossMarginSummary")]
    pub cross_margin_summary: MarginSummary,
    #[serde(rename = "assetPositions")]
    pub asset_positions: Vec<AssetPosition>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MarginSummary {
    #[serde(rename = "accountValue")]
    pub account_value: String,
    #[serde(rename = "totalMarginUsed")]
    pub total_margin_used: String,
    #[serde(rename = "totalNtlPos")]
    pub total_ntl_pos: String,
    #[serde(rename = "totalRawUsd")]
    pub total_raw_usd: String,
}

#[derive(Debug, Deserialize)]
pub struct AssetPosition {
    pub position: PositionData,
    #[serde(rename = "type")]
    pub position_type: String,
}

#[derive(Debug, Deserialize)]
pub struct PositionData {
    pub coin: String,
    pub szi: String,
    #[serde(rename = "entryPx")]
    pub entry_px: Option<String>,
    #[serde(rename = "positionValue")]
    pub position_value: String,
    #[serde(rename = "unrealizedPnl")]
    pub unrealized_pnl: String,
    #[serde(rename = "returnOnEquity")]
    pub return_on_equity: String,
    pub leverage: Option<LeverageInfo>,
    #[serde(rename = "liquidationPx")]
    pub liquidation_px: Option<String>,
    #[serde(rename = "marginUsed")]
    pub margin_used: String,
}

#[derive(Debug, Deserialize)]
pub struct LeverageInfo {
    #[serde(rename = "type")]
    pub leverage_type: String,
    pub value: u32,
}

// --- Exchange API (Order) Types ---

#[derive(Debug, Clone, Serialize)]
pub struct OrderWire {
    pub a: u32,       // asset index
    pub b: bool,      // is_buy
    pub p: String,    // price
    pub s: String,    // size
    pub r: bool,      // reduce_only
    pub t: OrderType, // order type
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c: Option<String>, // client order id
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OrderType {
    Limit(LimitOrder),
    Trigger(TriggerOrder),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LimitOrder {
    pub limit: LimitParams,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LimitParams {
    pub tif: TimeInForce,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TimeInForce {
    Gtc,
    Ioc,
    Alo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerOrder {
    pub trigger: TriggerParams,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerParams {
    #[serde(rename = "isMarket")]
    pub is_market: bool,
    #[serde(rename = "triggerPx")]
    pub trigger_px: String,
    pub tpsl: String, // "tp" or "sl"
}

#[derive(Debug, Clone, Serialize)]
pub struct PlaceOrderAction {
    #[serde(rename = "type")]
    pub action_type: String,
    pub orders: Vec<OrderWire>,
    pub grouping: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub builder: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CancelAction {
    #[serde(rename = "type")]
    pub action_type: String,
    pub cancels: Vec<CancelWire>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CancelWire {
    pub a: u32, // asset index
    pub o: u64, // order id
}

// --- Exchange API Response ---

#[derive(Debug, Deserialize)]
pub struct ExchangeResponse {
    pub status: String,
    pub response: Option<ExchangeResponseData>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum ExchangeResponseData {
    Order(OrderResponse),
    Cancel(CancelResponse),
}

#[derive(Debug, Deserialize)]
pub struct OrderResponse {
    #[serde(rename = "type")]
    pub response_type: String,
    pub data: Option<OrderResponseData>,
}

#[derive(Debug, Deserialize)]
pub struct OrderResponseData {
    pub statuses: Vec<OrderStatus>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum OrderStatus {
    Filled(OrderFilled),
    Resting(OrderResting),
    Error(OrderError),
}

#[derive(Debug, Deserialize)]
pub struct OrderFilled {
    pub filled: FilledData,
}

#[derive(Debug, Deserialize)]
pub struct FilledData {
    #[serde(rename = "totalSz")]
    pub total_sz: String,
    #[serde(rename = "avgPx")]
    pub avg_px: String,
    pub oid: u64,
}

#[derive(Debug, Deserialize)]
pub struct OrderResting {
    pub resting: RestingData,
}

#[derive(Debug, Deserialize)]
pub struct RestingData {
    pub oid: u64,
}

#[derive(Debug, Deserialize)]
pub struct OrderError {
    pub error: String,
}

#[derive(Debug, Deserialize)]
pub struct CancelResponse {
    #[serde(rename = "type")]
    pub response_type: String,
}

// --- Convenience Builders ---

impl OrderWire {
    pub fn limit_order(
        asset: u32,
        is_buy: bool,
        price: Decimal,
        size: Decimal,
        tif: TimeInForce,
    ) -> Self {
        Self {
            a: asset,
            b: is_buy,
            p: format_decimal(price),
            s: format_decimal(size),
            r: false,
            t: OrderType::Limit(LimitOrder {
                limit: LimitParams { tif },
            }),
            c: None,
        }
    }
}

impl PlaceOrderAction {
    pub fn new(orders: Vec<OrderWire>) -> Self {
        Self {
            action_type: "order".to_string(),
            orders,
            grouping: "na".to_string(),
            builder: None,
        }
    }
}

impl CancelAction {
    pub fn new(cancels: Vec<CancelWire>) -> Self {
        Self {
            action_type: "cancel".to_string(),
            cancels,
        }
    }
}

/// Format a Decimal without trailing zeros (Hyperliquid requirement)
fn format_decimal(d: Decimal) -> String {
    d.normalize().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn test_info_request_serialization() {
        let req = InfoRequest::AllMids;
        let json = serde_json::to_string(&req).unwrap();
        assert_eq!(json, r#"{"type":"allMids"}"#);
    }

    #[test]
    fn test_funding_history_request() {
        let req = InfoRequest::FundingHistory {
            coin: "ETH".to_string(),
            start_time: 1672531200000,
            end_time: Some(1672617600000),
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("fundingHistory"));
        assert!(json.contains("ETH"));
    }

    #[test]
    fn test_order_wire_serialization() {
        let order = OrderWire::limit_order(1, true, dec!(2000.0), dec!(0.1), TimeInForce::Gtc);
        let json = serde_json::to_string(&order).unwrap();
        assert!(json.contains(r#""a":1"#));
        assert!(json.contains(r#""b":true"#));
        assert!(json.contains(r#""p":"2000""#));
        assert!(json.contains(r#""s":"0.1""#));
    }

    #[test]
    fn test_format_decimal_no_trailing_zeros() {
        assert_eq!(format_decimal(dec!(2000.0)), "2000");
        assert_eq!(format_decimal(dec!(0.10)), "0.1");
        assert_eq!(format_decimal(dec!(1234.5600)), "1234.56");
    }

    #[test]
    fn test_place_order_action() {
        let order = OrderWire::limit_order(0, true, dec!(1000), dec!(1), TimeInForce::Alo);
        let action = PlaceOrderAction::new(vec![order]);
        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains(r#""type":"order"#));
        assert!(json.contains(r#""grouping":"na"#));
    }

    #[test]
    fn test_funding_rate_deserialization() {
        let json = r#"{"coin":"ETH","fundingRate":"0.0000125","premium":"0.0001","time":1672531200000}"#;
        let rate: FundingRate = serde_json::from_str(json).unwrap();
        assert_eq!(rate.coin, "ETH");
        assert_eq!(rate.funding_rate, "0.0000125");
        assert_eq!(rate.time, 1672531200000);
    }

    #[test]
    fn test_candle_deserialization() {
        let json = r#"{"t":1672531200000,"T":1672534800000,"s":"ETH","i":"1h","o":"1200","h":"1210","l":"1195","c":"1205","v":"5000","n":150}"#;
        let candle: Candle = serde_json::from_str(json).unwrap();
        assert_eq!(candle.coin, "ETH");
        assert_eq!(candle.open, "1200");
        assert_eq!(candle.num_trades, 150);
    }

    #[test]
    fn test_meta_deserialization() {
        let json = r#"{"universe":[{"name":"ETH","szDecimals":4,"maxLeverage":50}]}"#;
        let meta: Meta = serde_json::from_str(json).unwrap();
        assert_eq!(meta.universe.len(), 1);
        assert_eq!(meta.universe[0].name, "ETH");
        assert_eq!(meta.universe[0].max_leverage, 50);
    }
}
