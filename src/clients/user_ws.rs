//! Polymarket User WebSocket - Track order status and trades
//! Requires API key authentication

use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{error, info, warn};

const USER_WS_URL: &str = "wss://ws-subscriptions-clob.polymarket.com/ws/user";

#[derive(Debug, Deserialize)]
pub struct TradeMessage {
    #[serde(rename = "asset_id")]
    pub asset_id: String,
    #[serde(rename = "event_type")]
    pub event_type: String,
    pub id: String,
    #[serde(rename = "last_update")]
    pub last_update: String,
    #[serde(rename = "maker_orders")]
    pub maker_orders: Option<Vec<MakerOrder>>,
    pub market: String,
    pub matchtime: String,
    pub outcome: String,
    pub owner: String,
    pub price: String,
    pub side: String,
    pub size: String,
    pub status: String,
    #[serde(rename = "taker_order_id")]
    pub taker_order_id: String,
    pub timestamp: String,
    #[serde(rename = "trade_owner")]
    pub trade_owner: String,
    #[serde(rename = "type")]
    pub msg_type: String,
}

#[derive(Debug, Deserialize)]
pub struct MakerOrder {
    #[serde(rename = "asset_id")]
    pub asset_id: String,
    #[serde(rename = "matched_amount")]
    pub matched_amount: String,
    #[serde(rename = "order_id")]
    pub order_id: String,
    pub outcome: String,
    pub owner: String,
    pub price: String,
}

#[derive(Debug, Deserialize)]
pub struct OrderMessage {
    #[serde(rename = "asset_id")]
    pub asset_id: String,
    #[serde(rename = "associate_trades")]
    pub associate_trades: Option<Vec<String>>,
    #[serde(rename = "event_type")]
    pub event_type: String,
    pub id: String,
    pub market: String,
    #[serde(rename = "order_owner")]
    pub order_owner: String,
    #[serde(rename = "original_size")]
    pub original_size: String,
    pub outcome: String,
    pub owner: String,
    pub price: String,
    pub side: String,
    #[serde(rename = "size_matched")]
    pub size_matched: String,
    pub timestamp: String,
    #[serde(rename = "type")]
    pub msg_type: String, // PLACEMENT, UPDATE, CANCELLATION
}

#[derive(Serialize)]
struct UserSubMsg {
    #[serde(rename = "type")]
    t: String,
}

pub struct UserWS {
    api_key: String,
    stop_tx: Option<mpsc::Sender<()>>,
}

impl UserWS {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            stop_tx: None,
        }
    }

    pub async fn start(&mut self) -> Result<()> {
        let (stop_tx, mut stop_rx) = mpsc::channel::<()>(1);
        self.stop_tx = Some(stop_tx);

        let api_key = self.api_key.clone();

        info!("🔌 Connecting to User WebSocket...");

        tokio::spawn(async move {
            loop {
                match run_user_loop(&api_key, &mut stop_rx).await {
                    Ok(true) => break,
                    Ok(false) => {
                        warn!("User WS reconnecting in 2s...");
                        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                    }
                    Err(e) => {
                        error!("User WS error: {:?}", e);
                        tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
                    }
                }
            }
        });

        Ok(())
    }

    pub async fn stop(&self) {
        if let Some(tx) = &self.stop_tx {
            let _ = tx.send(()).await;
        }
    }
}

async fn run_user_loop(
    api_key: &str,
    stop_rx: &mut mpsc::Receiver<()>,
) -> Result<bool> {
    // User channel requires authentication via query param or header
    let url = format!("{}?apikey={}", USER_WS_URL, api_key);
    
    let (ws, _) = connect_async(&url).await.context("User WS connect failed")?;
    let (mut tx, mut rx) = ws.split();

    info!("✅ User WebSocket connected");

    // Subscribe to user channel
    let msg = serde_json::to_string(&UserSubMsg {
        t: "user".into(),
    })?;
    tx.send(Message::Text(msg.into())).await?;
    info!("📡 Subscribed to user channel");

    let mut ping = tokio::time::interval(tokio::time::Duration::from_secs(10));

    loop {
        tokio::select! {
            biased;
            
            msg = rx.next() => {
                match msg {
                    Some(Ok(Message::Text(txt))) => {
                        if txt.as_str() != "PONG" {
                            process_user_message(&txt);
                        }
                    }
                    Some(Ok(Message::Ping(d))) => { let _ = tx.send(Message::Pong(d)).await; }
                    Some(Ok(Message::Close(_))) => return Ok(false),
                    Some(Err(_)) => return Ok(false),
                    None => return Ok(false),
                    _ => {}
                }
            }
            _ = stop_rx.recv() => return Ok(true),
            _ = ping.tick() => { let _ = tx.send(Message::Text("PING".into())).await; }
        }
    }
}

fn process_user_message(txt: &str) {
    // Try to parse as trade message
    if let Ok(trade) = serde_json::from_str::<TradeMessage>(txt) {
        match trade.status.as_str() {
            "MATCHED" => {
                info!("✅ TRADE MATCHED: {} {} @ {} (size: {})", 
                      trade.side, trade.asset_id[..20.min(trade.asset_id.len())].to_string() + "...",
                      trade.price, trade.size);
            }
            "MINED" => {
                info!("⛏️  TRADE MINED: {}", trade.id);
            }
            "CONFIRMED" => {
                info!("✅✅ TRADE CONFIRMED: {}", trade.id);
            }
            "FAILED" => {
                error!("❌ TRADE FAILED: {}", trade.id);
            }
            _ => {
                info!("📊 Trade status: {} -> {}", trade.id, trade.status);
            }
        }
        return;
    }

    // Try to parse as order message
    if let Ok(order) = serde_json::from_str::<OrderMessage>(txt) {
        match order.msg_type.as_str() {
            "PLACEMENT" => {
                info!("📝 ORDER PLACED: {} {} @ {} (size: {})", 
                      order.side, 
                      order.asset_id[..20.min(order.asset_id.len())].to_string() + "...",
                      order.price, 
                      order.original_size);
            }
            "UPDATE" => {
                info!("🔄 ORDER UPDATED: {} (matched: {}/{})", 
                      order.id[..20.min(order.id.len())].to_string() + "...",
                      order.size_matched, 
                      order.original_size);
            }
            "CANCELLATION" => {
                warn!("🚫 ORDER CANCELLED: {}", order.id[..20.min(order.id.len())].to_string() + "...");
            }
            _ => {
                info!("📊 Order event: {} -> {}", order.id[..20.min(order.id.len())].to_string() + "...", order.msg_type);
            }
        }
        return;
    }

    // Unknown message type - log for debugging
    if txt.len() < 200 {
        info!("📨 User WS message: {}", txt);
    }
}
