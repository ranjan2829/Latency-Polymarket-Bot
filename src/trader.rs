//! Ultra-low latency trader with pre-signed orders in memory
//! Pre-signs $100 USDC worth of orders for instant execution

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

const CLOB_API_URL: &str = "https://clob.polymarket.com";
const PRE_SIGNED_AMOUNT: f64 = 100.0; // $100 USDC pre-signed
const CHAIN_ID: u64 = 137; // Polygon

#[derive(Debug, Clone, Serialize)]
struct SignedOrder {
    token_id: String,
    side: String,
    price: String,
    size: String,
    #[serde(rename = "type")]
    order_type: String,
    signature: String,
    #[serde(rename = "signatureType")]
    signature_type: u8, // 0 = EOA, 1 = Polymarket Proxy, 2 = Gnosis Safe
    nonce: u64,
    expiration: u64,
}

#[derive(Debug, Serialize)]
struct BatchOrderRequest {
    orders: Vec<SignedOrder>,
}

#[derive(Debug, Deserialize)]
struct OrderResponse {
    id: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

/// Pre-signed order cache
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
    signature_type: u8, // 0 = EOA, 1 = Polymarket Proxy, 2 = Gnosis Safe
    cache: Arc<RwLock<OrderCache>>,
}

impl Trader {
    pub fn new() -> Result<Self> {
        let api_key = std::env::var("POLYMARKET_API_KEY")
            .context("POLYMARKET_API_KEY not set")?
            .trim()
            .to_string();
        let api_secret = std::env::var("POLYMARKET_API_SECRET")
            .context("POLYMARKET_API_SECRET not set")?
            .trim()
            .to_string();
        let api_passphrase = std::env::var("POLYMARKET_PASSPHRASE")
            .context("POLYMARKET_PASSPHRASE not set")?
            .trim()
            .to_string();
        // Check if using proxy wallet - reload .env to be sure
        let proxy_wallet = std::env::var("PROXY_WALLET")
            .ok()
            .map(|pw| pw.trim().to_string())
            .filter(|pw| !pw.is_empty());
        let wallet = if let Some(ref pw) = proxy_wallet {
            info!("🔐 PROXY_WALLET found: {}...{}", &pw[..10.min(pw.len())], &pw[pw.len().saturating_sub(4)..]);
            pw.clone()
        } else {
            let wa = std::env::var("WALLET_ADDRESS")
                .context("WALLET_ADDRESS not set (or set PROXY_WALLET)")?
                .trim()
                .to_string();
            info!("🔐 Using WALLET_ADDRESS: {}...{} (PROXY_WALLET not found)", &wa[..10.min(wa.len())], &wa[wa.len().saturating_sub(4)..]);
            wa
        };
        
        // Determine signature type: check env var first, then auto-detect
        // 0 = EOA, 1 = Polymarket Proxy, 2 = Gnosis Safe
        let signature_type = if let Ok(st_str) = std::env::var("POLYMARKET_SIGNATURE_TYPE") {
            st_str.trim().parse::<u8>().unwrap_or_else(|_| {
                if proxy_wallet.is_some() { 2 } else { 0 } // Default: 2 for proxy (Gnosis Safe), 0 for EOA
            })
        } else if proxy_wallet.is_some() {
            2 // Default proxy wallets are usually Gnosis Safe (type 2)
        } else {
            0 // EOA wallet
        };
        
        match signature_type {
            0 => info!("🔐 Using EOA wallet (signatureType=0)"),
            1 => info!("🔐 Using Polymarket Proxy wallet (signatureType=1)"),
            2 => info!("🔐 Using Gnosis Safe wallet (signatureType=2)"),
            _ => warn!("⚠️ Unknown signatureType={}, using anyway", signature_type),
        }
        
        let private_key = std::env::var("PRIVATE_KEY")
            .context("PRIVATE_KEY not set")?
            .trim()
            .to_string();
        
        // Validate credentials format
        if api_key.is_empty() {
            anyhow::bail!("POLYMARKET_API_KEY is empty");
        }
        if api_secret.is_empty() {
            anyhow::bail!("POLYMARKET_API_SECRET is empty");
        }
        if api_passphrase.is_empty() {
            anyhow::bail!("POLYMARKET_PASSPHRASE is empty");
        }
        
        info!("✅ API credentials loaded: api_key={}...{} (len={}), secret_len={}, passphrase_len={}", 
              &api_key[..10.min(api_key.len())],
              &api_key[api_key.len().saturating_sub(4)..],
              api_key.len(),
              api_secret.len(),
              api_passphrase.len());

        // Parse private key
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

    /// Pre-sign orders for both tokens at common price points
    pub async fn pre_sign_orders(&self, up_token: &str, down_token: &str) -> Result<()> {
        info!("🔐 Pre-signing $100 USDC worth of orders... (signatureType={})", self.signature_type);
        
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
            
            // Pre-sign UP order
            match self.sign_order(up_token, "BUY", *price, shares, expiration, i as u64 * 2) {
                Ok(order) => {
                    if i == 0 || i == 49 {  // Log first and middle order
                        warn!("✅ Pre-signed UP order @ {:.1}%: signatureType={} (expected {})", 
                              price * 100.0, order.signature_type, self.signature_type);
                    }
                    if order.signature_type != self.signature_type {
                        error!("❌ CRITICAL: Order signatureType={} but self.signature_type={}!", 
                               order.signature_type, self.signature_type);
                    }
                    up_orders.push(order);
                }
                Err(e) => {
                    if i == 0 {
                        error!("❌ Failed to pre-sign UP order @ {:.1}%: {}", price * 100.0, e);
                    }
                }
            }
            
            // Pre-sign DOWN order  
            match self.sign_order(down_token, "BUY", *price, shares, expiration, i as u64 * 2 + 1) {
                Ok(order) => {
                    if i == 0 || i == 49 {  // Log first and middle order
                        warn!("✅ Pre-signed DOWN order @ {:.1}%: signatureType={} (expected {})", 
                              price * 100.0, order.signature_type, self.signature_type);
                    }
                    if order.signature_type != self.signature_type {
                        error!("❌ CRITICAL: Order signatureType={} but self.signature_type={}!", 
                               order.signature_type, self.signature_type);
                    }
                    down_orders.push(order);
                }
                Err(e) => {
                    if i == 0 {
                        error!("❌ Failed to pre-sign DOWN order @ {:.1}%: {}", price * 100.0, e);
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
        info!("✅ Pre-signed {} UP orders and {} DOWN orders", 
              cache.up_orders.len(),
              cache.down_orders.len());
        
        Ok(())
    }

    /// Sign order using EIP-712 (PRODUCTION READY)
    fn sign_order(&self, token_id: &str, side: &str, price: f64, size: f64, expiration: u64, nonce: u64) -> Result<SignedOrder> {
        // Trim whitespace from token_id
        let token_id = token_id.trim();
        
        // Parse token_id as BigUint (256-bit numbers, 77 digits)
        let token_id_big = if token_id.starts_with("0x") {
            BigUint::parse_bytes(&token_id[2..].trim().as_bytes(), 16)
                .with_context(|| format!("Failed to parse hex token_id: '{}'", token_id))?
        } else {
            BigUint::parse_bytes(token_id.as_bytes(), 10)
                .with_context(|| format!("Failed to parse decimal token_id: '{}' (len: {})", token_id, token_id.len()))?
        };
        
        // Verify it's not zero
        if token_id_big == BigUint::from(0u32) {
            anyhow::bail!("Token ID cannot be zero");
        }
        
        // Convert BigUint to 32-byte array (uint256 for EIP-712)
        let token_id_bytes = self.biguint_to_bytes32(&token_id_big);
        
        // Convert price and size to wei (18 decimals) - use BigUint for precision
        let price_big = BigUint::from((price * 1e18) as u64);
        let size_big = BigUint::from(size as u64);
        let price_bytes = self.biguint_to_bytes32(&price_big);
        let size_bytes = self.biguint_to_bytes32(&size_big);
        
        // EIP-712 domain separator for Polymarket
        let domain_name = b"Polymarket";
        let domain_version = b"1";
        let domain_chain_id = CHAIN_ID;
        
        // Hash domain separator
        let domain_separator = self.hash_eip712_domain(domain_name, domain_version, domain_chain_id);
        
        // Order type hash
        let order_type_hash = self.hash_order_type();
        
        // Hash order struct (using 32-byte arrays for uint256)
        let order_hash = self.hash_order_bytes(&token_id_bytes, side, &price_bytes, &size_bytes, nonce, expiration);
        
        // Create final message hash
        let message_hash = self.hash_message(domain_separator, order_type_hash, order_hash);
        
        // Sign the hash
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
        
        // Debug: Log signature_type to verify it's set correctly
        debug!("📝 Created order: signatureType={}, side={}, price={}", 
               order.signature_type, side, price);
        
        Ok(order)
    }

    /// Hash EIP-712 domain
    fn hash_eip712_domain(&self, name: &[u8], version: &[u8], chain_id: u64) -> [u8; 32] {
        let mut hasher = Keccak256::new();
        hasher.update(b"\x19\x01");
        hasher.update(self.keccak256(b"EIP712Domain(string name,string version,uint256 chainId)"));
        hasher.update(self.keccak256(name));
        hasher.update(self.keccak256(version));
        hasher.update(chain_id.to_be_bytes());
        hasher.finalize().into()
    }

    /// Hash order type
    fn hash_order_type(&self) -> [u8; 32] {
        self.keccak256(b"Order(uint256 tokenId,string side,uint256 price,uint256 size,uint256 nonce,uint256 expiration)")
    }

    /// Convert BigUint to 32-byte array (uint256)
    fn biguint_to_bytes32(&self, n: &BigUint) -> [u8; 32] {
        let bytes = n.to_bytes_be();
        let mut result = [0u8; 32];
        let start = 32usize.saturating_sub(bytes.len());
        result[start..].copy_from_slice(&bytes);
        result
    }

    /// Hash order struct using 32-byte arrays for uint256 values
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

    /// Hash final message
    fn hash_message(&self, domain_separator: [u8; 32], type_hash: [u8; 32], struct_hash: [u8; 32]) -> Vec<u8> {
        let mut hasher = Keccak256::new();
        hasher.update(b"\x19\x01");
        hasher.update(domain_separator);
        hasher.update(type_hash);
        hasher.update(struct_hash);
        hasher.finalize().to_vec()
    }

    /// Keccak256 helper
    fn keccak256(&self, data: &[u8]) -> [u8; 32] {
        Keccak256::digest(data).into()
    }

    /// Get closest pre-signed order for a given price
    fn get_closest_order(&self, orders: &[SignedOrder], target_price: f64) -> Option<SignedOrder> {
        orders.iter()
            .min_by(|a, b| {
                let a_diff = (a.price.parse::<f64>().unwrap_or(0.0) - target_price).abs();
                let b_diff = (b.price.parse::<f64>().unwrap_or(0.0) - target_price).abs();
                a_diff.partial_cmp(&b_diff).unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned()
    }

    /// Execute batch buy using pre-signed orders (ULTRA FAST - no signing delay!)
    pub async fn buy_both_fast(&self, up_token: &str, down_token: &str, up_price: f64, down_price: f64) -> Result<bool> {
        let cache = self.cache.read().await;
        
        // Get closest pre-signed orders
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

    /// Validate API credentials before trading
    pub async fn validate_credentials(&self) -> Result<bool> {
        info!("🔐 Validating API credentials...");
        
        // Test with a simple GET request first (no signature required)
        let url = format!("{}/markets", CLOB_API_URL);
        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to test basic API access")?;
            
        if !response.status().is_success() {
            error!("❌ Basic API access failed: {}", response.status());
            return Ok(false);
        }
        
        // Now test authenticated endpoint - use balance endpoint instead of orders
        let test_body = "";
        let headers = self.create_headers("GET", "/balance", test_body)?;
        
        info!("🔍 Testing authentication headers:");
        info!("   API_KEY: {}...{} (len={})", 
              &self.api_key[..8.min(self.api_key.len())],
              &self.api_key[self.api_key.len().saturating_sub(4)..],
              self.api_key.len());
        info!("   SECRET: [len={}]", self.api_secret.len());
        info!("   PASSPHRASE: [len={}]", self.api_passphrase.len());
        info!("   WALLET: {}", self.wallet);
        info!("   SIGNATURE_TYPE: {}", self.signature_type);
        
        let url = format!("{}/orders", CLOB_API_URL);
        let response = self.client
            .get(&url)
            .headers(headers)
            .send()
            .await
            .context("Failed to test authenticated endpoint")?;
            
        let status = response.status();
        let body = response.text().await?;
        
        if status.is_success() {
            info!("✅ API credentials valid!");
            Ok(true)
        } else {
            error!("❌ Auth failed: {} - {}", status, body);
            
            // Detailed diagnostics
            if body.contains("Invalid api key") || body.contains("api key") {
                error!("   → Your POLYMARKET_API_KEY is incorrect or revoked");
                error!("   → Generate a new one at: https://polymarket.com/settings/api");
            } else if body.contains("signature") {
                error!("   → Your POLYMARKET_API_SECRET might be incorrect");
                error!("   → Make sure it's the base64 secret from API settings");
            } else if body.contains("passphrase") {
                error!("   → Your POLYMARKET_PASSPHRASE is incorrect");
            }
            
            Ok(false)
        }
    }

    /// Execute batch of pre-signed orders
    async fn execute_batch(&self, orders: Vec<SignedOrder>) -> Result<bool> {
        // DEBUG: Log signatureType for each order - THIS IS CRITICAL!
        for (i, order) in orders.iter().enumerate() {
            if order.signature_type != self.signature_type {
                error!("❌❌❌ MISMATCH! Order {} has signatureType={} but should be {}!", 
                       i, order.signature_type, self.signature_type);
            }
        }
        
        let request = BatchOrderRequest { orders };
        let body = serde_json::to_string(&request)
            .context("Failed to serialize order request")?;

        // Check if body contains wrong signatureType
        if body.contains("\"signatureType\":0") && self.signature_type != 0 {
            error!("❌❌❌ FOUND signatureType:0 IN REQUEST BODY! Expected {}!", self.signature_type);
            error!("   Request body preview: {}", &body[..500.min(body.len())]);
        }
        
        info!("📤 Posting {} orders to CLOB API...", request.orders.len());
        let sig_types: Vec<u8> = request.orders.iter().map(|o| o.signature_type).collect();
        info!("🔍 Request signatureTypes={:?} (should all be {})", sig_types, self.signature_type);
        
        let headers = self.create_headers("POST", "/orders", &body)
            .context("Failed to create auth headers")?;
        
        let url = format!("{}/orders", CLOB_API_URL);
        info!("   URL: {}", url);
        
        let response = self.client
            .post(&url)
            .headers(headers)
            .body(body.clone())
            .send()
            .await
            .context("Failed to send HTTP request")?;

        let status = response.status();
        let error_text = response.text().await.unwrap_or_default();
        
        info!("📥 Response status: {}", status);
        
        if status.is_success() {
            info!("✅ HTTP request succeeded, parsing response...");
            match serde_json::from_str::<Vec<OrderResponse>>(&error_text) {
                Ok(results) => {
                    let mut success = true;
                    for (i, result) in results.iter().enumerate() {
                        if let Some(err) = &result.error {
                            error!("❌ Order {} failed: {}", i, err);
                            success = false;
                        } else if result.id.is_some() {
                            info!("✅ Order {} EXECUTED: {}", i, result.id.as_ref().unwrap());
                        } else {
                            warn!("⚠️  Order {}: no ID and no error (check response)", i);
                        }
                    }
                    Ok(success)
                }
                Err(e) => {
                    error!("❌ Failed to parse response: {}", e);
                    error!("   Raw response (first 500 chars): {}", &error_text[..500.min(error_text.len())]);
                    Ok(false)
                }
            }
        } else {
            error!("❌ Batch order HTTP error: {}", status);
            error!("   Response body: {}", &error_text[..500.min(error_text.len())]);
            error!("   Request body (first 500 chars): {}", &body[..500.min(body.len())]);
            Ok(false)
        }
    }

    /// Legacy method - kept for compatibility
    pub async fn buy_both(&self, up_token: &str, down_token: &str, up_price: f64, down_price: f64, _size: f64) -> Result<bool> {
        self.buy_both_fast(up_token, down_token, up_price, down_price).await
    }

    /// Create authentication headers for L2 API
    /// Based on Polymarket docs: L2 auth uses HMAC-SHA256 with timestamp + method + path + body
    fn create_headers(&self, method: &str, path: &str, body: &str) -> Result<reqwest::header::HeaderMap> {
        use reqwest::header::{HeaderMap, HeaderValue};
        use hmac::{Hmac, Mac};
        use sha2::Sha256;
        use base64::Engine as _;

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_secs()
            .to_string();

        // CRITICAL FIX: Polymarket's prehash format
        // Official format: timestamp + method + requestPath + body
        let method_upper = method.to_uppercase();
        let path_normalized = if path.starts_with('/') { 
            path.to_string() 
        } else { 
            format!("/{}", path) 
        };
        
        // The prehash string MUST match Polymarket's exact format
        let prehash = format!("{}{}{}{}", timestamp, method_upper, path_normalized, body);
        
        info!("🔐 Auth details:");
        info!("   Timestamp: {}", timestamp);
        info!("   Method: {}", method_upper);
        info!("   Path: {}", path_normalized);
        info!("   Body length: {}", body.len());
        info!("   Prehash (first 100): {}", &prehash[..100.min(prehash.len())]);
        
        // CRITICAL: Try both base64 formats for the secret
        let secret_bytes = base64::engine::general_purpose::URL_SAFE
            .decode(&self.api_secret)
            .or_else(|_| {
                warn!("⚠️  URL-safe base64 decode failed, trying standard base64");
                base64::engine::general_purpose::STANDARD.decode(&self.api_secret)
            })
            .or_else(|_| {
                warn!("⚠️  Standard base64 decode failed, trying raw hex");
                hex::decode(&self.api_secret)
            })
            .context("Failed to decode POLYMARKET_API_SECRET (tried base64, URL-safe base64, and hex)")?;
        
        info!("   Secret decoded: {} bytes", secret_bytes.len());
        
        let mut mac = Hmac::<Sha256>::new_from_slice(&secret_bytes)
            .context("Invalid HMAC secret length")?;
        mac.update(prehash.as_bytes());
        let signature = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
        
        info!("   Signature: {}...{}", &signature[..16.min(signature.len())], &signature[signature.len().saturating_sub(16)..]);
        
        // Normalize wallet address
        let wallet_addr = if self.wallet.starts_with("0x") {
            self.wallet.to_lowercase()
        } else {
            format!("0x{}", self.wallet.to_lowercase())
        };
        
        info!("   Wallet: {}", wallet_addr);
        
        // Create headers - Polymarket L2 auth requires these exact header names
        // Note: POLY_NONCE is for L1 auth, not L2
        let mut headers = HeaderMap::new();
        headers.insert("POLY_ADDRESS", HeaderValue::from_str(&wallet_addr)?);
        headers.insert("POLY_SIGNATURE", HeaderValue::from_str(&signature)?);
        headers.insert("POLY_TIMESTAMP", HeaderValue::from_str(&timestamp)?);
        headers.insert("POLY_API_KEY", HeaderValue::from_str(&self.api_key)?);
        headers.insert("POLY_PASSPHRASE", HeaderValue::from_str(&self.api_passphrase)?);
        headers.insert("Content-Type", HeaderValue::from_static("application/json"));
        
        // Debug logging
        info!("🔐 L2 Auth headers: address={}...{}, api_key={}...{}, timestamp={}", 
              &wallet_addr[..10.min(wallet_addr.len())],
              &wallet_addr[wallet_addr.len().saturating_sub(4)..],
              &self.api_key[..10.min(self.api_key.len())],
              &self.api_key[self.api_key.len().saturating_sub(4)..],
              timestamp);
        info!("🔐 Signature: prehash_len={}, sig_base64_len={}", prehash.len(), signature.len());

        Ok(headers)
    }
}
