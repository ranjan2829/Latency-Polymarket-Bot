//! Latency Polymarket Bot - ULTRA LOW LATENCY
//! 
//! Tracks ASK prices (cost to buy) for arbitrage detection
//! Arbitrage exists when: UP_ASK + DOWN_ASK < 100¢

mod clients;

use anyhow::Result;
use clients::{Polymarket, PolymarketWS};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tracing::{error, info};

#[inline(always)]
fn f64_to_bits(f: f64) -> u64 { f.to_bits() }

#[inline(always)]
fn bits_to_f64(bits: u64) -> f64 { f64::from_bits(bits) }

/// Lock-free tracker for both bid and ask prices
struct AtomicTracker {
    up_bid: AtomicU64,
    up_ask: AtomicU64,
    up_bid_sz: AtomicU64,
    up_ask_sz: AtomicU64,
    down_bid: AtomicU64,
    down_ask: AtomicU64,
    down_bid_sz: AtomicU64,
    down_ask_sz: AtomicU64,
}

impl AtomicTracker {
    fn new(up: f64, down: f64) -> Self {
        Self {
            up_bid: AtomicU64::new(f64_to_bits(up)),
            up_ask: AtomicU64::new(f64_to_bits(up)),
            up_bid_sz: AtomicU64::new(0),
            up_ask_sz: AtomicU64::new(0),
            down_bid: AtomicU64::new(f64_to_bits(down)),
            down_ask: AtomicU64::new(f64_to_bits(down)),
            down_bid_sz: AtomicU64::new(0),
            down_ask_sz: AtomicU64::new(0),
        }
    }

    #[inline(always)]
    fn update_up(&self, bid: f64, bid_sz: f64, ask: f64, ask_sz: f64) {
        self.up_bid.store(f64_to_bits(bid), Ordering::Release);
        self.up_bid_sz.store(f64_to_bits(bid_sz), Ordering::Release);
        self.up_ask.store(f64_to_bits(ask), Ordering::Release);
        self.up_ask_sz.store(f64_to_bits(ask_sz), Ordering::Release);
        self.log();
    }

    #[inline(always)]
    fn update_down(&self, bid: f64, bid_sz: f64, ask: f64, ask_sz: f64) {
        self.down_bid.store(f64_to_bits(bid), Ordering::Release);
        self.down_bid_sz.store(f64_to_bits(bid_sz), Ordering::Release);
        self.down_ask.store(f64_to_bits(ask), Ordering::Release);
        self.down_ask_sz.store(f64_to_bits(ask_sz), Ordering::Release);
        self.log();
    }

    #[inline(always)]
    fn log(&self) {
        let up_ask = bits_to_f64(self.up_ask.load(Ordering::Acquire));
        let down_ask = bits_to_f64(self.down_ask.load(Ordering::Acquire));
        let up_ask_sz = bits_to_f64(self.up_ask_sz.load(Ordering::Acquire));
        let down_ask_sz = bits_to_f64(self.down_ask_sz.load(Ordering::Acquire));
        
        let up_bid = bits_to_f64(self.up_bid.load(Ordering::Acquire));
        let down_bid = bits_to_f64(self.down_bid.load(Ordering::Acquire));
        
        // Cost to BUY both sides
        let buy_cost = up_ask + down_ask;
        // Value if you SELL both sides (need positions)
        let sell_value = up_bid + down_bid;
        
        let max_buy_size = up_ask_sz.min(down_ask_sz);

        // Arbitrage exists if cost to buy both < 100¢
        if buy_cost < 1.0 && buy_cost > 0.0 {
            let profit_pct = (1.0 - buy_cost) * 100.0;
            println!(
                "🔥 ARB! BUY UP: {:5.1}¢ ({:>6.0}) + DOWN: {:5.1}¢ ({:>6.0}) = {:5.1}¢ | PROFIT: {:.1}% | SIZE: {:>6.0}",
                up_ask * 100.0, up_ask_sz,
                down_ask * 100.0, down_ask_sz,
                buy_cost * 100.0, profit_pct, max_buy_size
            );
        } else {
            println!(
                "   ASK UP: {:5.1}¢ ({:>6.0}) | ASK DOWN: {:5.1}¢ ({:>6.0}) | COST: {:5.1}¢ | SPREAD: {:4.1}¢",
                up_ask * 100.0, up_ask_sz,
                down_ask * 100.0, down_ask_sz,
                buy_cost * 100.0,
                (buy_cost - sell_value) * 100.0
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
    let _ = dotenvy::dotenv();
    init_logging();

    info!("🚀 Latency Polymarket Bot starting...");

    let pm = Polymarket::new()?;

    let market = match pm.get_15min_market().await? {
        Some(m) => m,
        None => {
            error!("❌ No live 15-min market found");
            return Ok(());
        }
    };

    let odds = pm.get_odds(&market);
    info!("📊 Market: {}", market.slug.as_deref().unwrap_or("unknown"));
    info!("   Initial: UP={:.1}% DOWN={:.1}%", odds.up_odds * 100.0, odds.down_odds * 100.0);

    let (up_token, down_token) = match (odds.up_token, odds.down_token) {
        (Some(up), Some(down)) => (up, down),
        _ => {
            error!("❌ Missing token IDs");
            return Ok(());
        }
    };

    let tracker = Arc::new(AtomicTracker::new(odds.up_odds, odds.down_odds));

    let mut ws = PolymarketWS::new();

    // UP token
    let t1 = tracker.clone();
    let up_id = up_token.clone();
    ws.subscribe(&up_token, move |u| {
        if u.token_id == up_id {
            t1.update_up(u.bid_price, u.bid_size, u.ask_price, u.ask_size);
        }
    }).await;

    // DOWN token
    let t2 = tracker.clone();
    let down_id = down_token.clone();
    ws.subscribe(&down_token, move |u| {
        if u.token_id == down_id {
            t2.update_down(u.bid_price, u.bid_size, u.ask_price, u.ask_size);
        }
    }).await;

    ws.start().await?;
    info!("👀 Watching for arbitrage... (Ctrl+C to stop)");

    tokio::signal::ctrl_c().await?;
    info!("👋 Done");
    ws.stop().await;

    Ok(())
}
