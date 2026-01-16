//! Polymarket WebSocket - ULTRA LOW LATENCY
//! Tracks BEST ASK (cost to buy) for arbitrage detection

use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{error, info, warn};

const WS_URL: &str = "wss://ws-subscriptions-clob.polymarket.com/ws/market";

#[derive(Debug, Deserialize)]
struct WsLevel {
    price: String,
    size: String,
}

#[derive(Debug, Deserialize)]
struct WsBook {
    asset_id: Option<String>,
    bids: Option<Vec<WsLevel>>,
    asks: Option<Vec<WsLevel>>,
}

#[derive(Serialize)]
struct SubMsg {
    assets_ids: Vec<String>,
    #[serde(rename = "type")]
    t: String,
}

/// Price update with both bid and ask
#[derive(Clone)]
pub struct PriceUpdate {
    pub bid_price: f64,
    pub bid_size: f64,
    pub ask_price: f64,
    pub ask_size: f64,
    pub token_id: String,
}

type Callback = Arc<dyn Fn(PriceUpdate) + Send + Sync>;

pub struct PolymarketWS {
    subs: HashMap<String, Callback>,
    stop_tx: Option<mpsc::Sender<()>>,
}

impl PolymarketWS {
    pub fn new() -> Self {
        Self {
            subs: HashMap::new(),
            stop_tx: None,
        }
    }

    pub async fn subscribe<F>(&mut self, token_id: &str, cb: F)
    where
        F: Fn(PriceUpdate) + Send + Sync + 'static,
    {
        self.subs.insert(token_id.to_string(), Arc::new(cb));
    }

    pub async fn start(&mut self) -> Result<()> {
        let (stop_tx, mut stop_rx) = mpsc::channel::<()>(1);
        self.stop_tx = Some(stop_tx);

        let tokens: Vec<String> = self.subs.keys().cloned().collect();
        let callbacks: HashMap<String, Callback> = self.subs.clone();

        if tokens.is_empty() {
            return Ok(());
        }

        info!("🔌 Connecting to WebSocket...");

        tokio::spawn(async move {
            loop {
                match run_loop(&callbacks, &tokens, &mut stop_rx).await {
                    Ok(true) => break,
                    Ok(false) => {
                        warn!("Reconnecting in 1s...");
                        tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                    }
                    Err(e) => {
                        error!("WS error: {:?}", e);
                        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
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

impl Default for PolymarketWS {
    fn default() -> Self {
        Self::new()
    }
}

async fn run_loop(
    callbacks: &HashMap<String, Callback>,
    tokens: &[String],
    stop_rx: &mut mpsc::Receiver<()>,
) -> Result<bool> {
    let (ws, _) = connect_async(WS_URL).await.context("Connect failed")?;
    let (mut tx, mut rx) = ws.split();

    info!("✅ WebSocket connected");

    let msg = serde_json::to_string(&SubMsg {
        assets_ids: tokens.to_vec(),
        t: "market".into(),
    })?;
    tx.send(Message::Text(msg.into())).await?;
    info!("📡 Subscribed to {} tokens", tokens.len());

    let mut ping = tokio::time::interval(tokio::time::Duration::from_secs(10));

    loop {
        tokio::select! {
            biased;
            
            msg = rx.next() => {
                match msg {
                    Some(Ok(Message::Text(txt))) => {
                        if txt.as_str() != "PONG" {
                            process_fast(&txt, callbacks);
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

#[inline(always)]
fn process_fast(txt: &str, callbacks: &HashMap<String, Callback>) {
    if let Ok(books) = serde_json::from_str::<Vec<WsBook>>(txt) {
        for b in books {
            handle_book(b, callbacks);
        }
        return;
    }
    
    if let Ok(b) = serde_json::from_str::<WsBook>(txt) {
        handle_book(b, callbacks);
    }
}

#[inline(always)]
fn handle_book(b: WsBook, callbacks: &HashMap<String, Callback>) {
    let Some(id) = b.asset_id else { return };
    let Some(cb) = callbacks.get(&id) else { return };
    
    // Get best bid (highest buy price)
    let (bid_price, bid_size) = b.bids
        .as_ref()
        .and_then(|bids| bids.first())
        .map(|l| (fast_parse(&l.price), fast_parse(&l.size)))
        .unwrap_or((0.0, 0.0));
    
    // Get best ask (lowest sell price) - THIS IS COST TO BUY
    let (ask_price, ask_size) = b.asks
        .as_ref()
        .and_then(|asks| asks.first())
        .map(|l| (fast_parse(&l.price), fast_parse(&l.size)))
        .unwrap_or((1.0, 0.0)); // Default to 1.0 if no asks
    
    cb(PriceUpdate {
        bid_price,
        bid_size,
        ask_price,
        ask_size,
        token_id: id,
    });
}

#[inline(always)]
fn fast_parse(s: &str) -> f64 {
    s.parse().unwrap_or(0.0)
}
