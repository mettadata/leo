use rust_decimal::Decimal;
use thiserror::Error;
use tracing::{info, warn};

use crate::exchange::client::{ClientError, HyperliquidClient};
use crate::exchange::types::*;

#[derive(Debug, Error)]
pub enum OrderError {
    #[error("client error: {0}")]
    Client(#[from] ClientError),
    #[error("order rejected: {0}")]
    Rejected(String),
    #[error("no asset index found for coin: {0}")]
    UnknownCoin(String),
}

/// Place a limit order.
pub async fn place_limit_order(
    client: &HyperliquidClient,
    asset_index: u32,
    is_buy: bool,
    price: Decimal,
    size: Decimal,
    tif: TimeInForce,
) -> Result<ExchangeResponse, OrderError> {
    let order = OrderWire::limit_order(asset_index, is_buy, price, size, tif);

    info!(
        asset = asset_index,
        side = if is_buy { "buy" } else { "sell" },
        price = %price,
        size = %size,
        "placing limit order"
    );

    let response = client.place_order(vec![order]).await?;

    if response.status != "ok" {
        warn!(status = %response.status, "order not accepted");
        return Err(OrderError::Rejected(response.status));
    }

    Ok(response)
}

/// Cancel an order by asset index and order ID.
pub async fn cancel_order(
    client: &HyperliquidClient,
    asset_index: u32,
    order_id: u64,
) -> Result<ExchangeResponse, OrderError> {
    info!(asset = asset_index, order_id = order_id, "cancelling order");
    let cancel = CancelWire {
        a: asset_index,
        o: order_id,
    };
    let response = client.cancel_order(vec![cancel]).await?;
    Ok(response)
}

/// Cancel all open orders for a user.
pub async fn cancel_all_orders(
    client: &HyperliquidClient,
    user: &str,
) -> Result<(), OrderError> {
    let open = client.open_orders(user).await?;

    if open.is_empty() {
        info!("no open orders to cancel");
        return Ok(());
    }

    let cancels: Vec<CancelWire> = open
        .iter()
        .filter_map(|o| {
            let a = o["coin"].as_str().and_then(|_| o["asset"].as_u64()).map(|a| a as u32);
            let oid = o["oid"].as_u64();
            match (a, oid) {
                (Some(a), Some(o)) => Some(CancelWire { a, o }),
                _ => None,
            }
        })
        .collect();

    if !cancels.is_empty() {
        info!(count = cancels.len(), "cancelling all open orders");
        client.cancel_order(cancels).await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn test_order_wire_creation() {
        let order = OrderWire::limit_order(0, true, dec!(2000), dec!(1), TimeInForce::Gtc);
        assert_eq!(order.a, 0);
        assert!(order.b);
        assert_eq!(order.p, "2000");
        assert_eq!(order.s, "1");
    }
}
