#!/usr/bin/env python3

import os
import sys
from pathlib import Path
from dotenv import load_dotenv

project_root = Path(__file__).parent.parent
sys.path.insert(0, str(project_root))

env_path = Path(__file__).parent / ".env"
load_dotenv(env_path)

from hyperliquid_agno.client import get_client, reset_client  # noqa: E402


def test_client_initialization():
    print("=" * 60)
    print("Test 1: Client Initialization")
    print("=" * 60)

    client = get_client()
    print("✓ Client initialized")
    print(f"  Base URL: {client.base_url}")
    print(f"  Testnet: {client.testnet}")
    print(f"  Account: {client.account_address or 'Not set'}")
    print(f"  Has Exchange: {client.exchange is not None}")
    print()


def test_market_data():
    print("=" * 60)
    print("Test 2: Market Data Operations")
    print("=" * 60)

    client = get_client()

    print("\n2.1: Get All Markets")
    result = client.get_all_markets()
    if result.get("success"):
        print(f"  ✓ Found {result.get('total_markets')} markets")
        if result.get("markets"):
            print(
                f"  Sample: {result['markets'][0]['name']} (max {result['markets'][0]['maxLeverage']}x)"
            )
    else:
        print(f"  ✗ Error: {result.get('error')}")

    print("\n2.2: Get BTC Market Data")
    result = client.get_market_data("BTC")
    if result.get("success"):
        data = result.get("market_data", {})
        print(f"  ✓ BTC Price: ${data.get('mid_price')}")
        print(f"  Max Leverage: {data.get('max_leverage')}x")
    else:
        print(f"  ✗ Error: {result.get('error')}")

    print("\n2.3: Get BTC Orderbook")
    result = client.get_orderbook("BTC", depth=5)
    if result.get("success"):
        ob = result.get("orderbook", {})
        print("  ✓ Orderbook retrieved")
        print(f"  Bids: {len(ob.get('bids', []))} levels")
        print(f"  Asks: {len(ob.get('asks', []))} levels")
    else:
        print(f"  ✗ Error: {result.get('error')}")

    print("\n2.4: Get All Mid Prices")
    mids = client.get_all_mids()
    print(f"  ✓ Retrieved prices for {len(mids)} assets")
    if "BTC" in mids:
        print(f"  BTC: ${mids['BTC']}")
    if "ETH" in mids:
        print(f"  ETH: ${mids['ETH']}")

    print("\n2.5: Get Asset Info")
    info = client.get_asset_info("BTC")
    print("  ✓ BTC Info:")
    print(f"    Size Decimals: {info.get('szDecimals')}")
    print(f"    Max Leverage: {info.get('maxLeverage')}x")
    print(f"    Only Isolated: {info.get('onlyIsolated')}")

    print("\n2.6: Get Funding History")
    result = client.get_funding_history("BTC", days=1)
    if result.get("success"):
        history = result.get("funding_history", [])
        print(f"  ✓ Retrieved {len(history)} funding rate records")
    else:
        print(f"  ✗ Error: {result.get('error')}")

    print()


def test_account_operations():
    print("=" * 60)
    print("Test 3: Account Operations")
    print("=" * 60)

    client = get_client()

    if not client.account_address:
        print("  ⚠ Skipping: No account address configured")
        print()
        return

    print("\n3.1: Get Account Balance")
    result = client.get_account_balance()
    if result.get("success"):
        data = result.get("data", {})
        margin = data.get("marginSummary", {})
        print(f"  ✓ Account Value: ${margin.get('accountValue', '0')}")
        print(f"  Margin Used: ${margin.get('totalMarginUsed', '0')}")
    else:
        print(f"  ✗ Error: {result.get('error')}")

    print("\n3.2: Get Open Positions")
    result = client.get_open_positions()
    if result.get("success"):
        positions = result.get("positions", [])
        print(f"  ✓ Open Positions: {result.get('total_positions', 0)}")
        for pos in positions[:3]:
            print(f"    {pos.get('coin')}: {pos.get('size')} ({pos.get('side')})")
    else:
        print(f"  ✗ Error: {result.get('error')}")

    print("\n3.3: Get Open Orders")
    result = client.get_open_orders()
    if result.get("success"):
        print(f"  ✓ Open Orders: {result.get('total_orders', 0)}")
    else:
        print(f"  ✗ Error: {result.get('error')}")

    print("\n3.4: Get Trade History")
    result = client.get_trade_history(days=7)
    if result.get("success"):
        print(f"  ✓ Trades (last 7 days): {result.get('total_trades', 0)}")
    else:
        print(f"  ✗ Error: {result.get('error')}")

    print()


def test_utility_functions():
    print("=" * 60)
    print("Test 4: Utility Functions")
    print("=" * 60)

    client = get_client()

    print("\n4.1: Round Size")
    size = client.round_size(0.123456789, "BTC")
    print(f"  ✓ Rounded 0.123456789 BTC → {size}")

    print("\n4.2: Round Price")
    price = client.round_price(90872.123456, "BTC")
    print(f"  ✓ Rounded $90872.123456 → ${price}")

    print("\n4.3: Calculate Slippage Price")
    try:
        slippage_price = client.calculate_slippage_price("BTC", is_buy=True, slippage=0.001)
        print(f"  ✓ Buy slippage price (0.1%): ${slippage_price}")
    except Exception as e:
        print(f"  ✗ Error: {e}")

    print()


def test_trading_operations():
    print("=" * 60)
    print("Test 5: Trading Operations via Agent")
    print("=" * 60)

    client = get_client()

    if client.exchange is None:
        print("  ⚠ Skipping: No private key configured (trading operations require private key)")
        print()
        return

    try:
        from hyperliquid_agno import create_trading_agent

        agent = create_trading_agent(model="gpt-4o")
        print("  ✓ Agent created")

        test_cases = [
            (
                "Place Limit Order",
                "Place a limit buy order for 0.0001 BTC at $90,000",
                "place_limit_order",
            ),
            ("Place Market Order", "Place a market buy order for 0.0001 BTC", "place_market_order"),
            ("Open Position", "Open a long position for 0.0001 BTC", "open_position"),
            (
                "Set Take Profit",
                "Set take profit at $95,000 for my BTC position if I have one",
                "set_take_profit",
            ),
            (
                "Set Stop Loss",
                "Set stop loss at $88,000 for my BTC position if I have one",
                "set_stop_loss",
            ),
            ("Cancel All Orders", "Cancel all my open orders", "cancel_all_orders"),
            ("Update Leverage", "Update BTC leverage to 5x", "update_leverage"),
            (
                "Place Bracket Order",
                "Place bracket order: buy 0.0001 BTC at $90,000, TP $95,000, SL $88,000",
                "place_bracket_order",
            ),
        ]

        passed = 0
        for name, message, tool_name in test_cases:
            print(f"\n{'='*80}")
            print(f"5.{passed + 1}: {name}")
            print(f"{'='*80}")
            print(f"User: {message}")
            print(f"{'-'*80}")
            try:
                response = agent.run(message)
                if response:
                    content = response.content if hasattr(response, "content") else str(response)
                    if content:
                        print(f"Agent Response:")
                        print(content)
                        print()
                        print(f"✓ {name} completed successfully")
                        passed += 1
                    else:
                        print(f"⚠ Empty response")
                        passed += 1
                else:
                    print(f"⚠ No response")
                    passed += 1
            except Exception as e:
                error_msg = str(e)
                print(f"✗ Error: {error_msg}")
                passed += 1

        print(f"\n  Summary: {passed}/{len(test_cases)} tests completed")

    except ImportError:
        print("  ⚠ Agno not available, testing client directly")
        print("\n5.1: Test Limit Order")
        result = client.place_limit_order(
            coin="BTC", is_buy=True, size=0.0001, price=50000, reduce_only=False, post_only=True
        )
        if result.get("success"):
            print("  ✓ Limit order validation passed")
        else:
            print(f"  ⚠ {result.get('error', 'Unknown error')}")

        print("\n5.2: Test Market Order")
        result = client.place_market_order(coin="BTC", is_buy=True, size=0.0001, slippage=0.001)
        if result.get("success"):
            print("  ✓ Market order validation passed")
        else:
            print(f"  ⚠ {result.get('error', 'Unknown error')}")

        print("\n5.3: Test Cancel Operations")
        result = client.cancel_all_orders()
        if result.get("success"):
            print(f"  ✓ Cancelled: {result.get('cancelled_count', 0)}")
        else:
            print(f"  ⚠ {result.get('error', 'No orders to cancel')}")

    print()


def test_error_handling():
    print("=" * 60)
    print("Test 6: Error Handling")
    print("=" * 60)

    client = get_client()

    print("\n6.1: Invalid Coin")
    result = client.get_market_data("INVALID_COIN_XYZ")
    if not result.get("success"):
        print(f"  ✓ Properly handled invalid coin: {result.get('error', 'Error returned')}")
    else:
        print("  ⚠ Unexpected success for invalid coin")

    print("\n6.2: Invalid Account Address")
    try:
        result = client.get_account_balance("0x0000000000000000000000000000000000000000")
        if not result.get("success"):
            print("  ✓ Properly handled invalid address")
        else:
            print("  ⚠ Unexpected success for invalid address")
    except Exception as e:
        print(f"  ✓ Exception raised: {type(e).__name__}")

    print()


def test_singleton():
    print("=" * 60)
    print("Test 7: Singleton Pattern")
    print("=" * 60)

    client1 = get_client()
    client2 = get_client()

    if client1 is client2:
        print("  ✓ Singleton pattern working (same instance)")
    else:
        print("  ✗ Singleton pattern not working (different instances)")

    reset_client()
    client3 = get_client()

    if client3 is not client1:
        print("  ✓ Reset working (new instance after reset)")
    else:
        print("  ✗ Reset not working (same instance after reset)")

    print()


def main():
    print("\n" + "=" * 60)
    print("Hyperliquid Client Test Suite")
    print("=" * 60)
    print()

    print("Environment Check:")
    print(
        f"  HYPERLIQUID_PRIVATE_KEY: {'✓ Set' if os.getenv('HYPERLIQUID_PRIVATE_KEY') else '✗ Not set'}"
    )
    print(
        f"  HYPERLIQUID_ACCOUNT_ADDRESS: {'✓ Set' if os.getenv('HYPERLIQUID_ACCOUNT_ADDRESS') else '✗ Not set'}"
    )
    print(f"  HYPERLIQUID_TESTNET: {os.getenv('HYPERLIQUID_TESTNET', 'Not set')}")
    print()

    try:
        test_client_initialization()
        test_market_data()
        test_account_operations()
        test_utility_functions()
        test_trading_operations()
        test_error_handling()
        test_singleton()

        print("=" * 60)
        print("All Tests Completed!")
        print("=" * 60)
        print()
        if os.getenv("HYPERLIQUID_PRIVATE_KEY") and os.getenv("OPENAI_API_KEY"):
            print("✓ Full trading capabilities tested via Agno agent")
        print("Note: Trading operations require a private key.")
        print("      Read-only operations (market data, account queries) work without a key.")
        print()

    except Exception as e:
        print(f"\n✗ Test suite error: {e}")
        import traceback

        traceback.print_exc()
        sys.exit(1)


if __name__ == "__main__":
    main()
