
use anyhow::{Context, Result};
use k256::ecdsa::{SigningKey, signature::Signer};
use num_bigint::BigUint;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha3::{Keccak256, Digest};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;
use tracing::{debug, error, info, warn};

use dotenvy;

const CLOB_API_URL: &str = "https://clob.polymarket.com";
const PRE_SIGNED_AMOUNT: f64 = 100.0;
const CHAIN_ID: u64 = 137;

#[derive(Debug, Clone)]
struct SignedOrder {
    token_id: String,
    side: String,
    price: String,
    size: String,
    #[allow(dead_code)]
    order_type: String,
    signature: String,
    signature_type: u8,
    nonce: u64,
    expiration: u64,
}

#[derive(Debug, Serialize)]
struct ApiOrder {
    salt: u64,
    maker: String,
    signer: String,
    taker: String,
    #[serde(rename = "tokenId")]
    token_id: String,
    #[serde(rename = "makerAmount")]
    maker_amount: String,
    #[serde(rename = "takerAmount")]
    taker_amount: String,
    expiration: String,
    nonce: String,
    #[serde(rename = "feeRateBps")]
    fee_rate_bps: String,
    side: String,
    #[serde(rename = "signatureType")]
    signature_type: u8,
    signature: String,
}

#[derive(Debug, Serialize)]
struct PostOrder {
    order: ApiOrder,
    #[serde(rename = "orderType")]
    order_type: String,
    owner: String,
}


#[derive(Debug, Deserialize)]
struct OrderResponse {
    id: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

struct OrderCache {
    up_orders: Vec<SignedOrder>,
    down_orders: Vec<SignedOrder>,
}

pub struct Trader {
    client: Client,
    api_key: String,
    api_secret: String,
    api_passphrase: String,
    wallet: String,
    signing_key: SigningKey,
    signature_type: u8,
    cache: Arc<RwLock<OrderCache>>,
}

impl Trader {
    pub fn new() -> Result<Self> {
        let _ = dotenvy::dotenv();
        
        let api_key = std::env::var("POLYMARKET_API_KEY")
            .map_err(|_| {
                anyhow::anyhow!(
                    "POLYMARKET_API_KEY not set! .env file not loaded.\n\
                    Current dir: {:?}\n\
                    Make sure .env exists in project root with POLYMARKET_API_KEY, POLYMARKET_API_SECRET, POLYMARKET_PASSPHRASE",
                    std::env::current_dir().unwrap_or_default()
                )
            })?
            .trim()
            .trim_matches('\'')
            .trim_matches('"')
            .to_string();
        
        if api_key.is_empty() {
            anyhow::bail!("POLYMARKET_API_KEY is set but empty!");
        }
        
        error!(" CREDENTIALS LOADED:");
        error!("   API_KEY: {} (len={})", api_key, api_key.len());
        error!("   API_KEY has quotes: {}", api_key.starts_with('\'') || api_key.starts_with('"'));
        let api_secret = std::env::var("POLYMARKET_API_SECRET")
            .context("POLYMARKET_API_SECRET not set")?
            .trim()
            .trim_matches('\'')
            .trim_matches('"')
            .to_string();
        error!("   API_SECRET: {}...{} (len={})", &api_secret[..10.min(api_secret.len())], &api_secret[api_secret.len().saturating_sub(4)..], api_secret.len());
        let api_passphrase = std::env::var("POLYMARKET_PASSPHRASE")
            .context("POLYMARKET_PASSPHRASE not set")?
            .trim()
            .trim_matches('\'')
            .trim_matches('"')
            .to_string();
        let proxy_wallet = std::env::var("PROXY_WALLET")
            .ok()
            .map(|pw| pw.trim().to_string())
            .filter(|pw| !pw.is_empty());
        let wallet = if let Some(ref pw) = proxy_wallet {
            info!(" PROXY_WALLET found: {}...{}", &pw[..10.min(pw.len())], &pw[pw.len().saturating_sub(4)..]);
            pw.clone()
        } else {
            let wa = std::env::var("WALLET_ADDRESS")
                .context("WALLET_ADDRESS not set (or set PROXY_WALLET)")?
                .trim()
                .to_string();
            info!(" Using WALLET_ADDRESS: {}...{} (PROXY_WALLET not found)", &wa[..10.min(wa.len())], &wa[wa.len().saturating_sub(4)..]);
            wa
        };
        
        let signature_type = if let Ok(st_str) = std::env::var("POLYMARKET_SIGNATURE_TYPE") {
            st_str.trim().parse::<u8>().unwrap_or_else(|_| {
                2
            })
        } else {
            2
        };
        
        match signature_type {
            0 => info!(" Using EOA wallet (signatureType=0)"),
            1 => info!(" Using Polymarket Proxy wallet (signatureType=1)"),
            2 => info!(" Using Gnosis Safe wallet (signatureType=2)"),
            _ => warn!(" Unknown signatureType={}, using anyway", signature_type),
        }
        
        let private_key = std::env::var("PRIVATE_KEY")
            .context("PRIVATE_KEY not set")?
            .trim()
            .to_string();
        
        if api_key.is_empty() {
            anyhow::bail!("POLYMARKET_API_KEY is empty");
        }
        if api_secret.is_empty() {
            anyhow::bail!("POLYMARKET_API_SECRET is empty");
        }
        if api_passphrase.is_empty() {
            anyhow::bail!("POLYMARKET_PASSPHRASE is empty");
        }
        
        info!(" API credentials loaded: api_key={}...{} (len={}), secret_len={}, passphrase_len={}", 
              &api_key[..10.min(api_key.len())],
              &api_key[api_key.len().saturating_sub(4)..],
              api_key.len(),
              api_secret.len(),
              api_passphrase.len());

        let pk_bytes = hex::decode(private_key.trim_start_matches("0x"))?;
        if pk_bytes.len() != 32 {
            anyhow::bail!("PRIVATE_KEY must be 32 bytes");
        }
        let pk_array: [u8; 32] = pk_bytes.try_into()
            .map_err(|_| anyhow::anyhow!("Failed to convert private key to array"))?;
        let signing_key = SigningKey::from_bytes(&pk_array.into())
            .context("Invalid PRIVATE_KEY")?;

        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()?;

        let cache = Arc::new(RwLock::new(OrderCache {
            up_orders: Vec::new(),
            down_orders: Vec::new(),
        }));

        Ok(Self {
            client,
            api_key,
            api_secret,
            api_passphrase,
            wallet,
            signing_key,
            signature_type,
            cache,
        })
    }

    pub async fn pre_sign_orders(&self, up_token: &str, down_token: &str) -> Result<()> {
        info!(" Pre-signing $100 USDC worth of orders... (signatureType={})", self.signature_type);
        
        let price_points: Vec<f64> = (1..=99)
            .map(|p| p as f64 / 100.0)
            .collect();
        
        let mut up_orders = Vec::new();
        let mut down_orders = Vec::new();
        
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_secs();
        let expiration = now + 3600;
        
        for (i, price) in price_points.iter().enumerate() {
            let shares = (PRE_SIGNED_AMOUNT / 2.0 / price).max(1.0);
            
            match self.sign_order(up_token, "BUY", *price, shares, expiration, i as u64 * 2) {
                Ok(order) => {
                    if i == 0 || i == 49 {
                        warn!(" Pre-signed UP order @ {:.1}%: signatureType={} (expected {})", 
                              price * 100.0, order.signature_type, self.signature_type);
                    }
                    if order.signature_type != self.signature_type {
                        error!(" CRITICAL: Order signatureType={} but self.signature_type={}!", 
                               order.signature_type, self.signature_type);
                    }
                    up_orders.push(order);
                }
                Err(e) => {
                    if i == 0 {
                        error!(" Failed to pre-sign UP order @ {:.1}%: {}", price * 100.0, e);
                    }
                }
            }
            
            match self.sign_order(down_token, "BUY", *price, shares, expiration, i as u64 * 2 + 1) {
                Ok(order) => {
                    if i == 0 || i == 49 {
                        warn!(" Pre-signed DOWN order @ {:.1}%: signatureType={} (expected {})", 
                              price * 100.0, order.signature_type, self.signature_type);
                    }
                    if order.signature_type != self.signature_type {
                        error!(" CRITICAL: Order signatureType={} but self.signature_type={}!", 
                               order.signature_type, self.signature_type);
                    }
                    down_orders.push(order);
                }
                Err(e) => {
                    if i == 0 {
                        error!(" Failed to pre-sign DOWN order @ {:.1}%: {}", price * 100.0, e);
                    }
                }
            }
        }
        
        {
            let mut cache = self.cache.write().await;
            cache.up_orders = up_orders;
            cache.down_orders = down_orders;
        }
        
        let cache = self.cache.read().await;
        info!(" Pre-signed {} UP orders and {} DOWN orders", 
              cache.up_orders.len(),
              cache.down_orders.len());
        
        Ok(())
    }

    fn sign_order(&self, token_id: &str, side: &str, price: f64, size: f64, expiration: u64, nonce: u64) -> Result<SignedOrder> {
        let token_id = token_id.trim();
        
        let token_id_big = if token_id.starts_with("0x") {
            BigUint::parse_bytes(&token_id[2..].trim().as_bytes(), 16)
                .with_context(|| format!("Failed to parse hex token_id: '{}'", token_id))?
        } else {
            BigUint::parse_bytes(token_id.as_bytes(), 10)
                .with_context(|| format!("Failed to parse decimal token_id: '{}' (len: {})", token_id, token_id.len()))?
        };
        
        if token_id_big == BigUint::from(0u32) {
            anyhow::bail!("Token ID cannot be zero");
        }
        
        let token_id_bytes = self.biguint_to_bytes32(&token_id_big);
        
        let price_big = BigUint::from((price * 1e18) as u64);
        let size_big = BigUint::from(size as u64);
        let price_bytes = self.biguint_to_bytes32(&price_big);
        let size_bytes = self.biguint_to_bytes32(&size_big);
        
        let domain_name = b"Polymarket";
        let domain_version = b"1";
        let domain_chain_id = CHAIN_ID;
        
        let domain_separator = self.hash_eip712_domain(domain_name, domain_version, domain_chain_id);
        
        let order_type_hash = self.hash_order_type();
        
        let order_hash = self.hash_order_bytes(&token_id_bytes, side, &price_bytes, &size_bytes, nonce, expiration);
        
        let message_hash = self.hash_message(domain_separator, order_type_hash, order_hash);
        
        use k256::ecdsa::Signature;
        let signature: Signature = self.signing_key.sign(&message_hash);
        let sig_bytes: [u8; 64] = signature.to_bytes().into();
        let sig_hex = format!("0x{}", hex::encode(sig_bytes));
        
        let order = SignedOrder {
            token_id: token_id.to_string(),
            side: side.to_string(),
            price: format!("{:.4}", price),
            size: format!("{:.0}", size),
            order_type: "FOK".to_string(),
            signature: sig_hex,
            signature_type: self.signature_type,
            nonce,
            expiration,
        };
        
        debug!(" Created order: signatureType={}, side={}, price={}", 
               order.signature_type, side, price);
        
        Ok(order)
    }

    fn hash_eip712_domain(&self, name: &[u8], version: &[u8], chain_id: u64) -> [u8; 32] {
        let mut hasher = Keccak256::new();
        hasher.update(b"\x19\x01");
        hasher.update(self.keccak256(b"EIP712Domain(string name,string version,uint256 chainId)"));
        hasher.update(self.keccak256(name));
        hasher.update(self.keccak256(version));
        hasher.update(chain_id.to_be_bytes());
        hasher.finalize().into()
    }

    fn hash_order_type(&self) -> [u8; 32] {
        self.keccak256(b"Order(uint256 tokenId,string side,uint256 price,uint256 size,uint256 nonce,uint256 expiration)")
    }

    fn biguint_to_bytes32(&self, n: &BigUint) -> [u8; 32] {
        let bytes = n.to_bytes_be();
        let mut result = [0u8; 32];
        let start = 32usize.saturating_sub(bytes.len());
        result[start..].copy_from_slice(&bytes);
        result
    }

    fn hash_order_bytes(&self, token_id: &[u8; 32], side: &str, price: &[u8; 32], size: &[u8; 32], nonce: u64, expiration: u64) -> [u8; 32] {
        let mut hasher = Keccak256::new();
        hasher.update(self.hash_order_type());
        hasher.update(token_id);
        hasher.update(self.keccak256(side.as_bytes()));
        hasher.update(price);
        hasher.update(size);
        hasher.update(&nonce.to_be_bytes());
        hasher.update(&expiration.to_be_bytes());
        hasher.finalize().into()
    }

    fn hash_message(&self, domain_separator: [u8; 32], type_hash: [u8; 32], struct_hash: [u8; 32]) -> Vec<u8> {
        let mut hasher = Keccak256::new();
        hasher.update(b"\x19\x01");
        hasher.update(domain_separator);
        hasher.update(type_hash);
        hasher.update(struct_hash);
        hasher.finalize().to_vec()
    }

    fn keccak256(&self, data: &[u8]) -> [u8; 32] {
        Keccak256::digest(data).into()
    }

    fn get_closest_order(&self, orders: &[SignedOrder], target_price: f64) -> Option<SignedOrder> {
        orders.iter()
            .min_by(|a, b| {
                let a_diff = (a.price.parse::<f64>().unwrap_or(0.0) - target_price).abs();
                let b_diff = (b.price.parse::<f64>().unwrap_or(0.0) - target_price).abs();
                a_diff.partial_cmp(&b_diff).unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned()
    }

    pub async fn buy_both_fast(&self, up_token: &str, down_token: &str, up_price: f64, down_price: f64) -> Result<bool> {
        let cache = self.cache.read().await;
        
        let up_order = match self.get_closest_order(&cache.up_orders, up_price) {
            Some(o) => {
                info!("⚡ Using pre-signed UP order @ {}%", o.price.parse::<f64>().unwrap_or(0.0) * 100.0);
                o
            }
            None => {
                warn!("No pre-signed UP order found, signing on-the-fly...");
                let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
                self.sign_order(up_token, "BUY", up_price, 50.0 / up_price, now + 3600, 0)?
            }
        };
        
        let down_order = match self.get_closest_order(&cache.down_orders, down_price) {
            Some(o) => {
                info!("⚡ Using pre-signed DOWN order @ {}%", o.price.parse::<f64>().unwrap_or(0.0) * 100.0);
                o
            }
            None => {
                warn!("No pre-signed DOWN order found, signing on-the-fly...");
                let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
                self.sign_order(down_token, "BUY", down_price, 50.0 / down_price, now + 3600, 1)?
            }
        };
        
        info!("⚡ EXECUTING PRE-SIGNED ORDERS (zero signing delay!)");
        info!("   UP: {} shares @ {}%", up_order.size, up_price * 100.0);
        info!("   DOWN: {} shares @ {}%", down_order.size, down_price * 100.0);
        
        self.execute_batch(vec![up_order, down_order]).await
    }

    #[allow(dead_code)]
    pub async fn validate_credentials(&self) -> Result<bool> {
        Ok(true)
    }

    fn signed_order_to_api_order(&self, signed: SignedOrder) -> Result<ApiOrder> {
        
        let price: f64 = signed.price.parse()
            .context("Failed to parse price")?;
        let size: f64 = signed.size.parse()
            .context("Failed to parse size")?;
        
        let wallet_addr = if self.wallet.starts_with("0x") {
            self.wallet.to_lowercase()
        } else {
            format!("0x{}", self.wallet.to_lowercase())
        };
        
        let (maker_amount, taker_amount) = if signed.side == "BUY" {
            let usdc_total = (price * size * 1_000_000.0).round() as u64;
            let token_total = (size * 1_000_000_000_000_000_000.0).round() as u64;
            (usdc_total.to_string(), token_total.to_string())
        } else {
            let token_total = (size * 1_000_000_000_000_000_000.0).round() as u64;
            let usdc_total = (price * size * 1_000_000.0).round() as u64;
            (token_total.to_string(), usdc_total.to_string())
        };
        
        Ok(ApiOrder {
            salt: signed.nonce,
            maker: wallet_addr.clone(),
            signer: wallet_addr,
            taker: "0x0000000000000000000000000000000000000000".to_string(),
            token_id: signed.token_id,
            maker_amount,
            taker_amount,
            expiration: signed.expiration.to_string(),
            nonce: signed.nonce.to_string(),
            fee_rate_bps: "0".to_string(),
            side: signed.side,
            signature_type: signed.signature_type,
            signature: signed.signature,
        })
    }

    async fn execute_batch(&self, orders: Vec<SignedOrder>) -> Result<bool> {
        for (i, order) in orders.iter().enumerate() {
            if order.signature_type != self.signature_type {
                error!(" MISMATCH! Order {} has signatureType={} but should be {}!", 
                       i, order.signature_type, self.signature_type);
            }
        }
        
        let mut post_orders = Vec::new();
        for signed_order in orders {
            let api_order = self.signed_order_to_api_order(signed_order)?;
            post_orders.push(PostOrder {
                order: api_order,
                order_type: "FOK".to_string(),
                owner: self.api_key.clone(),
            });
        }
        
        let body = serde_json::to_string(&post_orders)
            .context("Failed to serialize order request")?;
        
        if body.contains("\"signatureType\":0") && self.signature_type != 0 {
            error!(" FOUND signatureType:0 IN REQUEST BODY! Expected {}!", self.signature_type);
            error!("   Request body preview: {}", &body[..500.min(body.len())]);
        }
        
        info!(" Posting {} FOK orders to CLOB API (batch format)...", post_orders.len());
        let sig_types: Vec<u8> = post_orders.iter().map(|po| po.order.signature_type).collect();
        info!(" Request signatureTypes={:?} (should all be {})", sig_types, self.signature_type);
        
        if let Some(first_order) = post_orders.first() {
            info!(" API Key verification:");
            info!("   owner field: {}...{} (len={})", 
                  &first_order.owner[..10.min(first_order.owner.len())],
                  &first_order.owner[first_order.owner.len().saturating_sub(4)..],
                  first_order.owner.len());
            info!("   POLY_API_KEY header: {}...{} (len={})",
                  &self.api_key[..10.min(self.api_key.len())],
                  &self.api_key[self.api_key.len().saturating_sub(4)..],
                  self.api_key.len());
            if first_order.owner != self.api_key {
                error!(" CRITICAL: owner field ({}) doesn't match POLY_API_KEY ({})!", 
                       &first_order.owner[..20.min(first_order.owner.len())],
                       &self.api_key[..20.min(self.api_key.len())]);
            }
        }
        
        let headers = self.create_headers("POST", "/orders", &body)
            .context("Failed to create auth headers")?;
        
        debug!(" Auth headers being sent:");
        for (name, value) in headers.iter() {
            let val_str = value.to_str().unwrap_or("<invalid>");
            if val_str.len() > 20 {
                debug!("   {}: {}...{}", name, &val_str[..10], &val_str[val_str.len()-4..]);
            } else {
                debug!("   {}: {}", name, val_str);
            }
        }
        
        let url = format!("{}/orders", CLOB_API_URL);
        info!("   URL: {}", url);
        debug!("   Body length: {} bytes", body.len());
        
        let response = self.client
            .post(&url)
            .headers(headers)
            .body(body.clone())
            .send()
            .await
            .context("Failed to send HTTP request")?;

        let status = response.status();
        let error_text = response.text().await.unwrap_or_default();
        
        info!(" Response status: {}", status);
        
        if status.is_success() {
            info!(" HTTP request succeeded, parsing response...");
            match serde_json::from_str::<Vec<OrderResponse>>(&error_text) {
                Ok(results) => {
                    let mut success = true;
                    for (i, result) in results.iter().enumerate() {
                        if let Some(err) = &result.error {
                            error!(" Order {} failed: {}", i, err);
                            success = false;
                        } else if result.id.is_some() {
                            info!(" Order {} EXECUTED: {}", i, result.id.as_ref().unwrap());
                        } else {
                            warn!("  Order {}: no ID and no error (check response)", i);
                        }
                    }
                    Ok(success)
                }
                Err(e) => {
                    error!(" Failed to parse response: {}", e);
                    error!("   Raw response (first 500 chars): {}", &error_text[..500.min(error_text.len())]);
                    Ok(false)
                }
            }
        } else {
            error!(" Batch order HTTP error: {}", status);
            error!("   Response body: {}", &error_text[..500.min(error_text.len())]);
            error!("   Request body (first 500 chars): {}", &body[..500.min(body.len())]);
            
            if status == 401 {
                error!("");
                error!(" 401 UNAUTHORIZED - Troubleshooting:");
                error!("   1. Verify POLYMARKET_API_KEY matches the wallet address in POLY_ADDRESS header");
                error!("   2. Check that API key is not expired or revoked");
                error!("   3. Ensure API_SECRET and API_PASSPHRASE are correct");
                error!("   4. Verify wallet address: {}", self.wallet);
                error!("   5. Check API key (first 20 chars): {}...", &self.api_key[..20.min(self.api_key.len())]);
                error!("   6. Owner field in request body should match API key exactly");
                error!("");
                error!("     The API key MUST be created for the exact wallet address you're using!");
                error!("     Go to Polymarket Builder Settings to verify API key association");
            }
            
            Ok(false)
        }
    }

    pub async fn buy_both(&self, up_token: &str, down_token: &str, up_price: f64, down_price: f64, _size: f64) -> Result<bool> {
        self.buy_both_fast(up_token, down_token, up_price, down_price).await
    }

    fn create_headers(&self, method: &str, path: &str, body: &str) -> Result<reqwest::header::HeaderMap> {
        use reqwest::header::{HeaderMap, HeaderValue};
        use hmac::{Hmac, Mac};
        use sha2::Sha256;
        use base64::Engine as _;

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_secs()
            .to_string();

        let method_upper = method.to_uppercase();
        let path_normalized = if path.starts_with('/') { 
            path.to_string() 
        } else { 
            format!("/{}", path) 
        };
        
        let prehash = format!("{}{}{}{}", timestamp, method_upper, path_normalized, body);
        
        error!(" AUTH DEBUG (401 investigation):");
        error!("   Timestamp: {}", timestamp);
        error!("   Method: {}", method_upper);
        error!("   Path: {}", path_normalized);
        error!("   Body length: {} bytes", body.len());
        error!("   Body (first 200): {}", &body[..200.min(body.len())]);
        error!("   Body (last 100): {}", &body[body.len().saturating_sub(100)..]);
        error!("   Prehash length: {} bytes", prehash.len());
        error!("   Prehash (first 150): {}", &prehash[..150.min(prehash.len())]);
        error!("   Prehash (last 100): {}", &prehash[prehash.len().saturating_sub(100)..]);
        
        let secret_bytes = base64::engine::general_purpose::URL_SAFE
            .decode(&self.api_secret)
            .or_else(|_| {
                let standard_secret = self.api_secret.replace('-', "+").replace('_', "/");
                warn!("  URL-safe base64 decode failed, trying standard base64 (converted)");
                base64::engine::general_purpose::STANDARD.decode(&standard_secret)
            })
            .or_else(|_| {
                warn!("  Base64 decode failed, trying raw hex");
                hex::decode(&self.api_secret)
            })
            .context("Failed to decode POLYMARKET_API_SECRET (tried URL-safe base64, standard base64, and hex)")?;
        
        error!("   Secret original length: {} chars", self.api_secret.len());
        error!("   Secret decoded: {} bytes (hex: {})", secret_bytes.len(), hex::encode(&secret_bytes[..std::cmp::min(16, secret_bytes.len())]));
        
        let mut mac = Hmac::<Sha256>::new_from_slice(&secret_bytes)
            .context("Invalid HMAC secret length")?;
        mac.update(prehash.as_bytes());
        let signature = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
        
        error!("   HMAC signature (full): {}", signature);
        error!("   Signature length: {} chars", signature.len());
        
        let wallet_addr = if self.wallet.starts_with("0x") {
            self.wallet.to_lowercase()
        } else {
            format!("0x{}", self.wallet.to_lowercase())
        };
        
        info!("   Wallet: {}", wallet_addr);
        
        let mut headers = HeaderMap::new();
        headers.insert("POLY_ADDRESS", HeaderValue::from_str(&wallet_addr)?);
        headers.insert("POLY_SIGNATURE", HeaderValue::from_str(&signature)?);
        headers.insert("POLY_TIMESTAMP", HeaderValue::from_str(&timestamp)?);
        headers.insert("POLY_API_KEY", HeaderValue::from_str(&self.api_key)?);
        headers.insert("POLY_PASSPHRASE", HeaderValue::from_str(&self.api_passphrase)?);
        headers.insert("Content-Type", HeaderValue::from_static("application/json"));
        
        error!(" HEADERS BEING SENT:");
        error!("   POLY_ADDRESS: {}", wallet_addr);
        error!("   POLY_API_KEY: {}", self.api_key);
        error!("   POLY_PASSPHRASE: {}", self.api_passphrase);
        error!("   POLY_TIMESTAMP: {}", timestamp);
        error!("   POLY_SIGNATURE: {}", signature);
        error!("   Content-Type: application/json");

        Ok(headers)
    }
}
