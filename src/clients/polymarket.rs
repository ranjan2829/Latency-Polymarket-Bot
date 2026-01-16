//! Polymarket REST API client - finds LIVE markets

use anyhow::{Context, Result};
use chrono::{FixedOffset, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

const GAMMA_API_URL: &str = "https://gamma-api.polymarket.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Market {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(rename = "conditionId")]
    pub condition_id: Option<String>,
    pub question: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub outcomes: Option<String>,
    #[serde(rename = "outcomePrices")]
    pub outcome_prices: Option<String>,
    #[serde(rename = "clobTokenIds")]
    pub clob_token_ids: Option<String>,
    pub active: Option<bool>,
    pub closed: Option<bool>,
    #[serde(rename = "endDate")]
    pub end_date: Option<String>,
    #[serde(default)]
    pub volume: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MarketOdds {
    pub up_odds: f64,
    pub down_odds: f64,
    pub up_token: Option<String>,
    pub down_token: Option<String>,
}

pub struct Polymarket {
    client: Client,
}

impl Polymarket {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self { client })
    }

    /// Get current ET timestamp
    fn get_et_now() -> i64 {
        let et = FixedOffset::west_opt(5 * 3600).unwrap();
        Utc::now().with_timezone(&et).timestamp()
    }

    /// Get interval timestamps for 15m - starting from current, going forward
    fn get_intervals_15m(count: usize) -> Vec<i64> {
        let now = Self::get_et_now();
        let duration = 900i64; // 15 minutes
        let current = (now / duration) * duration;
        
        (0..count as i64)
            .map(|i| current + (i * duration))
            .collect()
    }

    /// Generate market slug for 15-min BTC market
    fn make_slug(ts: i64) -> String {
        format!("btc-updown-15m-{}", ts)
    }

    /// Check if a timestamp represents a currently LIVE market
    /// Market is live if: ts <= now < ts + 900
    fn is_market_live(market_ts: i64) -> bool {
        let now = Self::get_et_now();
        let end_ts = market_ts + 900; // Market ends 15 min after start
        
        // Market is live if we're within its time window
        now >= market_ts && now < end_ts
    }

    /// Fetch market by exact slug
    pub async fn get_market_by_slug(&self, slug: &str) -> Result<Option<Market>> {
        let url = format!("{}/markets/slug/{}", GAMMA_API_URL, slug);
        
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .context("Failed to fetch market")?;

        if !response.status().is_success() {
            return Ok(None);
        }

        match response.json().await {
            Ok(m) => Ok(Some(m)),
            Err(_) => Ok(None),
        }
    }

    /// Find the CURRENT LIVE 15-minute BTC market
    pub async fn get_15min_market(&self) -> Result<Option<Market>> {
        info!("🔍 Searching for LIVE 15-min BTC market...");
        
        let intervals = Self::get_intervals_15m(6);
        let now = Self::get_et_now();
        
        debug!("Current ET timestamp: {}", now);
        
        for ts in intervals {
            let slug = Self::make_slug(ts);
            let is_live = Self::is_market_live(ts);
            
            debug!("Checking {} (ts={}, live={})", slug, ts, is_live);
            
            // Only fetch if this timestamp represents a potentially live market
            // (current interval or next upcoming)
            if let Ok(Some(market)) = self.get_market_by_slug(&slug).await {
                let has_tokens = market.clob_token_ids.is_some();
                let has_condition = market.condition_id.is_some();
                
                if has_tokens && has_condition {
                    if is_live {
                        info!("✅ LIVE: {}", market.question.as_deref().unwrap_or(&slug));
                        return Ok(Some(market));
                    } else {
                        // Check if it's an upcoming market (starts in future)
                        let starts_in = ts - now;
                        if starts_in > 0 && starts_in <= 900 {
                            info!("⏳ UPCOMING (starts in {}s): {}", starts_in, market.question.as_deref().unwrap_or(&slug));
                            return Ok(Some(market));
                        }
                    }
                }
            }
        }

        warn!("❌ No live 15-min BTC market found");
        warn!("   Markets may not be running at this time");
        
        // Print what we tried
        for ts in Self::get_intervals_15m(3) {
            let slug = Self::make_slug(ts);
            let is_live = Self::is_market_live(ts);
            warn!("   Tried: {} (live={})", slug, is_live);
        }
        
        Ok(None)
    }

    /// Get current odds for a market
    pub fn get_odds(&self, market: &Market) -> MarketOdds {
        let mut up_odds = 0.5;
        let mut down_odds = 0.5;
        let mut up_token: Option<String> = None;
        let mut down_token: Option<String> = None;

        if let Some(prices_str) = &market.outcome_prices {
            if let Ok(prices) = serde_json::from_str::<Vec<String>>(prices_str) {
                if prices.len() >= 2 {
                    up_odds = prices[0].parse().unwrap_or(0.5);
                    down_odds = prices[1].parse().unwrap_or(0.5);
                }
            }
        }

        if let Some(tokens_str) = &market.clob_token_ids {
            if let Ok(tokens) = serde_json::from_str::<Vec<String>>(tokens_str) {
                if tokens.len() >= 2 {
                    up_token = Some(tokens[0].clone());
                    down_token = Some(tokens[1].clone());
                }
            }
        }

        MarketOdds {
            up_odds,
            down_odds,
            up_token,
            down_token,
        }
    }
}

impl Default for Polymarket {
    fn default() -> Self {
        Self::new().expect("Failed to create Polymarket client")
    }
}
