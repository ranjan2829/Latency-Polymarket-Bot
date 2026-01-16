//! Latency Polymarket Bot - Ultra-low latency arbitrage trader
//! Logs 🔥 when both odds sum to < 100% and executes trades

mod clients;
mod trader;

use anyhow::Result;
use chrono::Local;
use clients::{Polymarket, PolymarketWS, UserWS};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{error, info, warn};

#[inline(always)]
fn f2b(f: f64) -> u64 { f.to_bits() }
#[inline(always)]
fn b2f(b: u64) -> f64 { f64::from_bits(b) }

/// Lock-free price tracker with trading
struct Tracker {
    up_price: AtomicU64,
    up_size: AtomicU64,
    down_price: AtomicU64,
    down_size: AtomicU64,
    last_trade_time: AtomicU64,
    trader: Option<Arc<trader::Trader>>,
    up_token: Arc<String>,
    down_token: Arc<String>,
}

impl Tracker {
    fn new(up: f64, down: f64, up_token: String, down_token: String, trader: Option<Arc<trader::Trader>>) -> Self {
        Self {
            up_price: AtomicU64::new(f2b(up)),
            up_size: AtomicU64::new(f2b(0.0)),
            down_price: AtomicU64::new(f2b(down)),
            down_size: AtomicU64::new(f2b(0.0)),
            last_trade_time: AtomicU64::new(0),
            trader,
            up_token: Arc::new(up_token),
            down_token: Arc::new(down_token),
        }
    }

    #[inline(always)]
    fn update_up(&self, price: f64, size: f64) {
        self.up_price.store(f2b(price), Ordering::Release);
        self.up_size.store(f2b(size), Ordering::Release);
        self.check_and_trade();
        self.log();
    }

    #[inline(always)]
    fn update_down(&self, price: f64, size: f64) {
        self.down_price.store(f2b(price), Ordering::Release);
        self.down_size.store(f2b(size), Ordering::Release);
        self.check_and_trade();
        self.log();
    }

    #[inline(always)]
    fn check_and_trade(&self) {
        let up = b2f(self.up_price.load(Ordering::Acquire));
        let down = b2f(self.down_price.load(Ordering::Acquire));
        let up_sz = b2f(self.up_size.load(Ordering::Acquire));
        let down_sz = b2f(self.down_size.load(Ordering::Acquire));
        
        let total = up + down;
        
        // Arbitrage detected: sum < 100%
        if total < 1.0 && total > 0.0 {
            let profit_pct = (1.0 - total) * 100.0;
            let max_size = up_sz.min(down_sz);
            
            // Rate limit: max 1 trade per 5 seconds
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();
            let last = self.last_trade_time.load(Ordering::Acquire);
            let time_since_last = now.saturating_sub(last);
            
            // Log first few opportunities to debug
            static DEBUG_COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let debug_count = DEBUG_COUNT.fetch_add(1, Ordering::Relaxed);
            if debug_count < 10 {
                info!("🔍 CHECK: profit={:.1}%, size={:.0}, time_since_last={}s", profit_pct, max_size, time_since_last);
            }
            
            if time_since_last < 5 {
                // Too soon - rate limited
                if debug_count < 5 {
                    info!("⏱️  Rate limited: {}s since last trade (need 5s)", time_since_last);
                }
                return;
            }
            
            // Minimum size check
            if max_size < 10.0 {
                if debug_count < 5 {
                    info!("⚠️  Size too small: {:.0} < 10.0, skipping", max_size);
                }
                return;
            }
            
            // Log that we're attempting to trade
            info!("💰💰💰 ARBITRAGE DETECTED: {:.1}% profit, size: {:.0}, EXECUTING NOW!", profit_pct, max_size);
            
            // Execute trade
            if let Some(ref trader) = self.trader {
                let trader_clone = trader.clone();
                let up_tok = self.up_token.clone();
                let down_tok = self.down_token.clone();
                let trade_size = max_size.min(50.0); // Max $50 per trade
                
                // Update last trade time immediately to prevent duplicates
                self.last_trade_time.store(now, Ordering::Release);
                
                // Execute in background (non-blocking)
                tokio::spawn(async move {
                    info!("🚀 Executing arbitrage trade...");
                    info!("   UP: {:.4} | DOWN: {:.4} | SIZE: {:.0}", up, down, trade_size);
                    match trader_clone.buy_both(&up_tok, &down_tok, up, down, trade_size).await {
                        Ok(true) => {
                            info!("✅ ARBITRAGE TRADE EXECUTED!");
                        }
                        Ok(false) => {
                            error!("❌ Trade execution failed (check logs above)");
                        }
                        Err(e) => {
                            error!("❌ Trade error: {:?}", e);
                        }
                    }
                });
            } else {
                // Log why trading isn't happening (only once per minute to avoid spam)
                static LAST_WARN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                let last = LAST_WARN.load(Ordering::Acquire);
                if now - last > 60 {
                    LAST_WARN.store(now, Ordering::Release);
                    warn!("⚠️  Trader not available - trades will not execute. Check trader initialization.");
                }
            }
        }
    }

    #[inline(always)]
    fn log(&self) {
        let up = b2f(self.up_price.load(Ordering::Acquire));
        let down = b2f(self.down_price.load(Ordering::Acquire));
        let up_sz = b2f(self.up_size.load(Ordering::Acquire));
        let down_sz = b2f(self.down_size.load(Ordering::Acquire));
        
        let total = up + down;
        let up_pct = up * 100.0;
        let down_pct = down * 100.0;
        let total_pct = total * 100.0;
        let max_size = up_sz.min(down_sz);
        
        let ts = Local::now().format("%H:%M:%S%.3f");

        if total < 1.0 && total > 0.0 {
            let profit_pct = (1.0 - total) * 100.0;
            println!(
                "{} | 🔥 UP: {:5.1}¢ ({:>8.0}) | DOWN: {:5.1}¢ ({:>8.0}) | SUM: {:5.1}% | PROFIT: {:.1}% | SIZE: {:>8.0}",
                ts, up_pct, up_sz, down_pct, down_sz, total_pct, profit_pct, max_size
            );
        } else {
            println!(
                "{} |    UP: {:5.1}¢ ({:>8.0}) | DOWN: {:5.1}¢ ({:>8.0}) | SUM: {:5.1}%",
                ts, up_pct, up_sz, down_pct, down_sz, total_pct
            );
        }
    }
}

fn init_logging() {
    use tracing_subscriber::fmt::time::ChronoLocal;
    tracing_subscriber::fmt()
        .with_timer(ChronoLocal::new("%H:%M:%S%.3f".to_string()))
        .with_target(false)
        .with_level(false)
        .init();
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load .env file
    if let Err(e) = dotenvy::dotenv() {
        warn!("⚠️  Could not load .env file: {} (using system env vars)", e);
    } else {
        info!("✅ Loaded .env file");
    }
    
    // Verify ENABLE_TRADING is set
    let enable_trading = std::env::var("ENABLE_TRADING").unwrap_or_default();
    info!("📋 ENABLE_TRADING={:?}", enable_trading);
    init_logging();

    info!("🚀 Latency Polymarket Bot starting...");

    let pm = Polymarket::new()?;

    info!("🔍 Finding 15-min BTC market...");
    let market = match pm.get_15min_market().await? {
        Some(m) => m,
        None => {
            error!("❌ No 15-min market found");
            return Ok(());
        }
    };

    let odds = pm.get_odds(&market);
    
    // Initialize trader (optional) - after we have token IDs
    let trader: Option<Arc<trader::Trader>> = match trader::Trader::new() {
        Ok(t) => {
            info!("✅ Trader initialized");
            let trader_arc = Arc::new(t);
            
            // VALIDATE CREDENTIALS FIRST
            match trader_arc.validate_credentials().await {
                Ok(true) => {
                    info!("✅ API credentials validated successfully!");
                    
                    // Pre-sign orders for instant execution
                    if let (Some(ref up_tok), Some(ref down_tok)) = (&odds.up_token, &odds.down_token) {
                        if let Err(e) = trader_arc.pre_sign_orders(up_tok, down_tok).await {
                            warn!("⚠️  Failed to pre-sign orders: {} (will sign on-the-fly)", e);
                        }
                    }
                    Some(trader_arc)
                }
                Ok(false) => {
                    error!("❌ API credential validation failed - trading disabled");
                    error!("   Check your .env file and regenerate API keys if needed");
                    error!("   Go to: https://polymarket.com/settings/api");
                    None
                }
                Err(e) => {
                    error!("❌ Credential validation error: {}", e);
                    None
                }
            }
        }
        Err(e) => {
            warn!("⚠️  Trader not available: {} (trading disabled)", e);
            None
        }
    };
    info!("📊 Market: {}", market.slug.as_deref().unwrap_or("unknown"));
    info!("   UP: {:.1}% | DOWN: {:.1}%", odds.up_odds * 100.0, odds.down_odds * 100.0);

    // Get Polymarket prediction tokens (UP token = "BTC goes up", DOWN token = "BTC goes down")
    // These are the tradeable assets, NOT crypto tokens
    let (up_token, down_token) = match (odds.up_token, odds.down_token) {
        (Some(up), Some(down)) => (up, down),
        _ => {
            error!("❌ Missing prediction token IDs");
            return Ok(());
        }
    };
    
    info!("   UP token ID: {}...", &up_token[..20.min(up_token.len())]);
    info!("   DOWN token ID: {}...", &down_token[..20.min(down_token.len())]);

    let trader_available = trader.is_some();
    let trader_for_tracker = trader.clone();
    let tracker = Arc::new(Tracker::new(
        odds.up_odds,
        odds.down_odds,
        up_token.clone(),
        down_token.clone(),
        trader_for_tracker,
    ));
    
    if trader_available {
        info!("✅ Trader is available - trades will execute when arbitrage detected");
    } else {
        warn!("⚠️  Trader is NOT available - trades will NOT execute");
        warn!("   Check: PRIVATE_KEY, WALLET_ADDRESS, POLYMARKET_API_KEY, etc. in .env");
    }
    
    let mut ws = PolymarketWS::new();
    
    // Also connect to user channel to track order status (optional)
    if let Ok(api_key) = std::env::var("POLYMARKET_API_KEY") {
        let mut uw = UserWS::new(api_key);
        tokio::spawn(async move {
            if let Err(e) = uw.start().await {
                warn!("⚠️  User WebSocket failed: {} (order tracking disabled)", e);
            } else {
                info!("✅ User WebSocket connected - tracking order status");
            }
        });
    }

    // Subscribe to UP prediction token (tracks "BTC goes up" price)
    let t1 = tracker.clone();
    let id1 = up_token.clone();
    ws.subscribe(&up_token, move |u| {
        if u.token_id == id1 { t1.update_up(u.price, u.size); }
    }).await;

    // Subscribe to DOWN prediction token (tracks "BTC goes down" price)
    let t2 = tracker.clone();
    let id2 = down_token.clone();
    ws.subscribe(&down_token, move |u| {
        if u.token_id == id2 { t2.update_down(u.price, u.size); }
    }).await;

    ws.start().await?;
    
    if trader_available {
        info!("👀 Watching for arbitrage & trading... (Ctrl+C to stop)");
    } else {
        info!("👀 Watching odds... (Ctrl+C to stop)");
    }

    tokio::signal::ctrl_c().await?;
    info!("\n👋 Done");
    ws.stop().await;

    Ok(())
}
