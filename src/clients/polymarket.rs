//! Polymarket REST API client - finds LIVE markets by timestamp

use anyhow::{Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{info, warn};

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

    /// Get current Unix timestamp
    #[inline(always)]
    fn now_ts() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    }

    /// Get the current 15-min interval timestamp
    #[inline(always)]
    fn current_15min_ts() -> i64 {
        let now = Self::now_ts();
        (now / 900) * 900
    }

    /// Generate market slug for 15-min BTC market
    #[inline(always)]
    fn make_slug(ts: i64) -> String {
        format!("btc-updown-15m-{}", ts)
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
        let now = Self::now_ts();
        let current_bucket = Self::current_15min_ts();
        
        info!("🔍 Searching for LIVE 15-min BTC market...");
        info!("   Current Unix timestamp: {}", now);
        info!("   Current 15m bucket: {}", current_bucket);

        // Check current interval and next few upcoming ones
        for i in 0i64..6 {
            let ts = current_bucket + (i * 900);
            let slug = Self::make_slug(ts);
            let market_end = ts + 900;
            
            // Is this market currently LIVE? (now is within [ts, ts+900))
            let is_live = now >= ts && now < market_end;
            
            if let Ok(Some(market)) = self.get_market_by_slug(&slug).await {
                if market.clob_token_ids.is_some() && market.condition_id.is_some() && is_live {
                    let ends_in = market_end - now;
                    info!("✅ LIVE: {} (ends in {}s)", 
                          market.question.as_deref().unwrap_or(&slug), ends_in);
                    return Ok(Some(market));
                }
            }
        }

        // If no live market found, show what we tried
        warn!("❌ No live 15-min BTC market found!");
        warn!("   Tried timestamps:");
        for i in 0i64..3 {
            let ts = current_bucket + (i * 900);
            let is_live = now >= ts && now < (ts + 900);
            warn!("   - {} (live={})", Self::make_slug(ts), is_live);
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
