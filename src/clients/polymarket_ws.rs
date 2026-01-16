//! Polymarket WebSocket - ONLY price_changes, NO orderbook

use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{error, info, warn};

const WS_URL: &str = "wss://ws-subscriptions-clob.polymarket.com/ws/market";

/// Price change event - ONLY THIS
#[derive(Deserialize)]
struct PriceChangeEvent {
    asset_id: String,
    price: String,
    size: String,
}

#[derive(Deserialize)]
struct PriceChangesMessage {
    price_changes: Vec<PriceChangeEvent>,
}

#[derive(Serialize)]
struct SubMsg {
    assets_ids: Vec<String>,
    #[serde(rename = "type")]
    t: String,
}

#[derive(Clone)]
pub struct PriceUpdate {
    pub price: f64,
    pub size: f64,
    pub token_id: String,
}

type Callback = Arc<dyn Fn(PriceUpdate) + Send + Sync>;
type PriceState = Arc<RwLock<HashMap<String, (f64, f64)>>>;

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
        let state: PriceState = Arc::new(RwLock::new(HashMap::new()));

        if tokens.is_empty() {
            return Ok(());
        }

        info!("🔌 Connecting to WebSocket...");

        tokio::spawn(async move {
            loop {
                match run_loop(&callbacks, &tokens, &state, &mut stop_rx).await {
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
    state: &PriceState,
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
                            process(&txt, callbacks, state);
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

fn process(txt: &str, callbacks: &HashMap<String, Callback>, state: &PriceState) {
    // ONLY process price_changes - ignore everything else
    if let Ok(price_changes) = serde_json::from_str::<PriceChangesMessage>(txt) {
        for change in price_changes.price_changes {
            handle_price_change(change, callbacks, state);
        }
    }
}

#[inline(always)]
fn handle_price_change(
    pc: PriceChangeEvent,
    callbacks: &HashMap<String, Callback>,
    state: &PriceState,
) {
    let Some(cb) = callbacks.get(&pc.asset_id) else { return };
    
    if let (Ok(price), Ok(size)) = (pc.price.parse::<f64>(), pc.size.parse::<f64>()) {
        if price > 0.0 && price <= 1.0 {
            // Update state
            {
                let mut s = state.write().unwrap();
                s.insert(pc.asset_id.clone(), (price, size));
            }
            
            // Callback
            cb(PriceUpdate {
                price,
                size,
                token_id: pc.asset_id,
            });
        }
    }
}
