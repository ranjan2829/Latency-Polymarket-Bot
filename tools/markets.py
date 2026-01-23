import json

from hyperliquid_agno.client import get_client
from hyperliquid_agno.constants import DEFAULT_ORDERBOOK_DEPTH


def get_market_data(
    coin: str,
) -> str:
    client = get_client()
    result = client.get_market_data(coin.upper())
    return json.dumps(result, indent=2)


def get_orderbook(
    coin: str,
    depth: int = DEFAULT_ORDERBOOK_DEPTH,
) -> str:
    client = get_client()
    result = client.get_orderbook(coin.upper(), depth)
    return json.dumps(result, indent=2)


def get_all_markets() -> str:
    client = get_client()
    result = client.get_all_markets()
    return json.dumps(result, indent=2)


def get_asset_info(
    coin: str,
) -> str:
    client = get_client()
    result = client.get_asset_info(coin.upper())
    return json.dumps({"success": True, "asset_info": result}, indent=2)


def get_mid_price(
    coin: str,
) -> str:
    client = get_client()
    try:
        all_mids = client.get_all_mids()
        coin_upper = coin.upper()
        price = all_mids.get(coin_upper)

        if price is None:
            return json.dumps(
                {
                    "success": False,
                    "error": f"Price not found for {coin_upper}. Check if the symbol is correct.",
                },
                indent=2,
            )

        return json.dumps(
            {
                "success": True,
                "coin": coin_upper,
                "mid_price": price,
            },
            indent=2,
        )
    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)


def get_all_prices() -> str:
    client = get_client()
    try:
        all_mids = client.get_all_mids()

        return json.dumps(
            {
                "success": True,
                "prices": all_mids,
                "total_assets": len(all_mids),
            },
            indent=2,
        )
    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)


def get_best_bid_ask(
    coin: str,
) -> str:
    client = get_client()
    result = client.get_orderbook(coin.upper(), depth=1)

    if not result.get("success"):
        return json.dumps(result, indent=2)

    orderbook = result.get("orderbook", {})
    bids = orderbook.get("bids", [])
    asks = orderbook.get("asks", [])

    best_bid = float(bids[0]["px"]) if bids else None
    best_ask = float(asks[0]["px"]) if asks else None
    bid_size = bids[0]["sz"] if bids else None
    ask_size = asks[0]["sz"] if asks else None

    spread = None
    spread_bps = None
    if best_bid and best_ask:
        spread = best_ask - best_bid
        mid = (best_ask + best_bid) / 2
        spread_bps = (spread / mid) * 10000 if mid > 0 else None

    return json.dumps(
        {
            "success": True,
            "coin": coin.upper(),
            "best_bid": best_bid,
            "best_ask": best_ask,
            "bid_size": bid_size,
            "ask_size": ask_size,
            "spread": spread,
            "spread_bps": round(spread_bps, 2) if spread_bps else None,
        },
        indent=2,
    )
