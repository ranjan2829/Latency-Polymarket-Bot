#!/usr/bin/env python3
"""
Debug script for Polymarket CLOB API order placement
Tests authentication and order creation
"""

import os
import json
import time
import hmac
import hashlib
import base64
import requests
from dotenv import load_dotenv

# Load .env
load_dotenv()

# Get credentials
API_KEY = os.getenv("POLYMARKET_API_KEY", "").strip()
API_SECRET = os.getenv("POLYMARKET_API_SECRET", "").strip()
API_PASSPHRASE = os.getenv("POLYMARKET_PASSPHRASE", "").strip()
WALLET_ADDRESS = os.getenv("WALLET_ADDRESS", "").strip()
PROXY_WALLET = os.getenv("PROXY_WALLET", "").strip()
PRIVATE_KEY = os.getenv("PRIVATE_KEY", "").strip()

print("=" * 60)
print("Polymarket Order Placement Debug Script")
print("=" * 60)
print(f"API_KEY: {API_KEY[:10]}...{API_KEY[-4:] if len(API_KEY) > 14 else ''} (len={len(API_KEY)})")
print(f"API_SECRET: {'*' * 20}...{API_SECRET[-4:] if len(API_SECRET) > 4 else ''} (len={len(API_SECRET)})")
print(f"API_PASSPHRASE: {'*' * 20}...{API_PASSPHRASE[-4:] if len(API_PASSPHRASE) > 4 else ''} (len={len(API_PASSPHRASE)})")
print(f"WALLET_ADDRESS: {WALLET_ADDRESS}")
print(f"PROXY_WALLET: {PROXY_WALLET if PROXY_WALLET else 'NOT SET'}")
print(f"PRIVATE_KEY: {'*' * 20}...{PRIVATE_KEY[-4:] if len(PRIVATE_KEY) > 4 else ''} (len={len(PRIVATE_KEY)})")
print()

# Determine wallet and signature type
# Check for explicit signature type first
SIGNATURE_TYPE_ENV = os.getenv("POLYMARKET_SIGNATURE_TYPE", "").strip()
if SIGNATURE_TYPE_ENV:
    signature_type = int(SIGNATURE_TYPE_ENV)
    print(f"✅ Using POLYMARKET_SIGNATURE_TYPE={signature_type}")
elif PROXY_WALLET:
    wallet = PROXY_WALLET.lower()
    signature_type = 2  # Default proxy wallets are Gnosis Safe (type 2)
    print(f"✅ Using PROXY_WALLET: {wallet}")
    print(f"✅ signatureType: {signature_type} (Gnosis Safe - default for proxy)")
else:
    wallet = WALLET_ADDRESS.lower()
    signature_type = 0
    print(f"✅ Using WALLET_ADDRESS: {wallet}")
    print(f"✅ signatureType: {signature_type} (EOA)")

if PROXY_WALLET:
    wallet = PROXY_WALLET.lower()

wallet_types = {0: "EOA", 1: "Polymarket Proxy", 2: "Gnosis Safe"}
print(f"   Wallet type: {wallet_types.get(signature_type, 'Unknown')}")
print()

# Ensure wallet has 0x prefix
if not wallet.startswith("0x"):
    wallet = "0x" + wallet
wallet = wallet.lower()

# Decode API secret (try URL-safe first, then standard)
try:
    secret_bytes = base64.urlsafe_b64decode(API_SECRET)
    print(f"✅ Decoded secret using URL-safe base64 (len={len(secret_bytes)})")
except Exception:
    try:
        secret_bytes = base64.b64decode(API_SECRET)
        print(f"✅ Decoded secret using standard base64 (len={len(secret_bytes)})")
    except Exception as e:
        print(f"❌ Failed to decode secret: {e}")
        exit(1)

# Test order data (using example token IDs - replace with real ones)
# These are just examples - you'll need real token IDs from a live market
test_order = {
    "token_id": "26452687603369753021913695729824468420071142088992569546248527116482021022876",  # Replace with real UP token
    "side": "BUY",
    "price": "0.5000",
    "size": "100",
    "type": "FOK",
    "signature": "0x00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",  # Placeholder - needs EIP-712 signing
    "signatureType": signature_type,
    "nonce": int(time.time()),
    "expiration": int(time.time()) + 3600
}

print("=" * 60)
print("Creating Authentication Headers")
print("=" * 60)

# Create request
method = "POST"
path = "/orders"
body = json.dumps({"orders": [test_order]}, separators=(',', ':'))
timestamp = str(int(time.time()))

print(f"Method: {method}")
print(f"Path: {path}")
print(f"Body length: {len(body)}")
print(f"Timestamp: {timestamp}")
print()

# Create prehash: timestamp + method + path + body
prehash = timestamp + method + path + body
print(f"Prehash: {prehash[:100]}... (len={len(prehash)})")
print()

# Create HMAC-SHA256 signature
mac = hmac.new(secret_bytes, prehash.encode('utf-8'), hashlib.sha256)
signature = base64.b64encode(mac.digest()).decode('utf-8')

print(f"HMAC signature (base64): {signature[:50]}... (len={len(signature)})")
print()

# Create headers
headers = {
    "POLY_ADDRESS": wallet,
    "POLY_API_KEY": API_KEY,
    "POLY_PASSPHRASE": API_PASSPHRASE,
    "POLY_TIMESTAMP": timestamp,
    "POLY_SIGNATURE": signature,
    "Content-Type": "application/json"
}

print("=" * 60)
print("Request Headers")
print("=" * 60)
for key, value in headers.items():
    if key == "POLY_SIGNATURE":
        print(f"{key}: {value[:50]}...")
    elif key in ["POLY_ADDRESS", "POLY_API_KEY"]:
        print(f"{key}: {value[:20]}...{value[-10:]}")
    else:
        print(f"{key}: {value}")
print()

# Make request
url = "https://clob.polymarket.com/orders"
print("=" * 60)
print(f"POST {url}")
print("=" * 60)
print(f"Request body (first 500 chars):")
print(body[:500])
print()

try:
    response = requests.post(url, headers=headers, json={"orders": [test_order]}, timeout=10)
    
    print(f"Response Status: {response.status_code}")
    print(f"Response Headers: {dict(response.headers)}")
    print()
    
    try:
        response_json = response.json()
        print("Response Body (JSON):")
        print(json.dumps(response_json, indent=2))
    except:
        print("Response Body (Text):")
        print(response.text[:1000])
    
    print()
    if response.status_code == 200 or response.status_code == 201:
        print("✅ SUCCESS! Order placed successfully")
    elif response.status_code == 401:
        print("❌ 401 UNAUTHORIZED - Authentication failed")
        print()
        print("Common causes:")
        print("1. API key/secret/passphrase mismatch")
        print("2. Wrong wallet address (not associated with API key)")
        print("3. Wrong signatureType (should be 1 for proxy, 0 for EOA)")
        print("4. Invalid signature encoding")
        print("5. Clock skew (timestamp too far off)")
    else:
        print(f"❌ Error: {response.status_code}")
        
except Exception as e:
    print(f"❌ Request failed: {e}")
    import traceback
    traceback.print_exc()

print()
print("=" * 60)
print("Debug Info")
print("=" * 60)
print(f"Prehash components:")
print(f"  timestamp: '{timestamp}'")
print(f"  method: '{method}'")
print(f"  path: '{path}'")
print(f"  body: '{body[:100]}...' (len={len(body)})")
print()
print(f"Full prehash string:")
print(f"  '{prehash}'")
print()
print(f"Secret bytes length: {len(secret_bytes)}")
print(f"Signature (base64): {signature}")
print()
