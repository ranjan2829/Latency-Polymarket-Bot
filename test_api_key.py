#!/usr/bin/env python3
"""
Test Polymarket API key association
Checks if API key is associated with the wallet address
"""

import os
import json
import time
import hmac
import hashlib
import base64
import requests
from dotenv import load_dotenv

load_dotenv()

API_KEY = os.getenv("POLYMARKET_API_KEY", "").strip()
API_SECRET = os.getenv("POLYMARKET_API_SECRET", "").strip()
API_PASSPHRASE = os.getenv("POLYMARKET_PASSPHRASE", "").strip()
WALLET_ADDRESS = os.getenv("WALLET_ADDRESS", "").strip()
PROXY_WALLET = os.getenv("PROXY_WALLET", "").strip()

wallet = (PROXY_WALLET or WALLET_ADDRESS).lower()
if not wallet.startswith("0x"):
    wallet = "0x" + wallet

print("=" * 60)
print("Testing Polymarket API Key Association")
print("=" * 60)
print(f"API_KEY: {API_KEY}")
print(f"Wallet: {wallet}")
print()

# Decode secret
try:
    secret_bytes = base64.urlsafe_b64decode(API_SECRET)
except:
    secret_bytes = base64.b64decode(API_SECRET)

# Test 1: Get user info (if endpoint exists)
print("Test 1: Checking API key validity...")
method = "GET"
path = "/user"
body = ""
timestamp = str(int(time.time()))

prehash = timestamp + method + path + body
mac = hmac.new(secret_bytes, prehash.encode('utf-8'), hashlib.sha256)
signature = base64.b64encode(mac.digest()).decode('utf-8')

headers = {
    "POLY_ADDRESS": wallet,
    "POLY_API_KEY": API_KEY,
    "POLY_PASSPHRASE": API_PASSPHRASE,
    "POLY_TIMESTAMP": timestamp,
    "POLY_SIGNATURE": signature,
    "Content-Type": "application/json"
}

try:
    response = requests.get("https://clob.polymarket.com/user", headers=headers, timeout=10)
    print(f"Status: {response.status_code}")
    if response.status_code == 200:
        print("✅ API key is valid!")
        print(f"Response: {response.text[:200]}")
    else:
        print(f"❌ API key check failed: {response.text}")
except Exception as e:
    print(f"❌ Request failed: {e}")

print()
print("=" * 60)
print("IMPORTANT: Verify API Key Association")
print("=" * 60)
print("The 401 error suggests your API key might not be associated with")
print(f"the wallet address: {wallet}")
print()
print("To fix this:")
print("1. Go to Polymarket Builder Settings")
print("2. Check which wallet address your API key is associated with")
print("3. If it's associated with a different address, either:")
print("   a) Regenerate the API key for the correct wallet, OR")
print("   b) Update WALLET_ADDRESS/PROXY_WALLET to match the API key's wallet")
print()
print("The API key must be created/derived for the exact wallet address")
print("you're using in POLY_ADDRESS header!")
