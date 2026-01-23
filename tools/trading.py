import json
from typing import Optional

from hyperliquid_agno.client import get_client
from hyperliquid_agno.constants import DEFAULT_TRADE_HISTORY_DAYS


def get_recent_trades(
    days: int = DEFAULT_TRADE_HISTORY_DAYS,
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    result = client.get_trade_history(days, account_address)
    return json.dumps(result, indent=2)


def get_trades_by_coin(
    coin: str,
    days: int = DEFAULT_TRADE_HISTORY_DAYS,
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    result = client.get_trade_history(days, account_address)

    if not result.get("success"):
        return json.dumps(result, indent=2)

    coin_upper = coin.upper()
    all_trades = result.get("trades", [])

    coin_trades = [t for t in all_trades if t.get("coin", "").upper() == coin_upper]

    total_volume = 0
    total_fees = 0
    buy_volume = 0
    sell_volume = 0

    for trade in coin_trades:
        size = float(trade.get("size", 0))
        price = float(trade.get("price", 0))
        fee = float(trade.get("fee", 0))
        volume = size * price

        total_volume += volume
        total_fees += fee

        if trade.get("side") == "B":
            buy_volume += volume
        else:
            sell_volume += volume

    return json.dumps(
        {
            "success": True,
            "coin": coin_upper,
            "trades": coin_trades,
            "total_trades": len(coin_trades),
            "days": days,
            "summary": {
                "total_volume_usd": round(total_volume, 2),
                "buy_volume_usd": round(buy_volume, 2),
                "sell_volume_usd": round(sell_volume, 2),
                "total_fees": round(total_fees, 6),
            },
        },
        indent=2,
    )


def get_liquidation_history(
    days: int = 30,
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    result = client.get_trade_history(days, account_address)

    if not result.get("success"):
        return json.dumps(result, indent=2)

    all_trades = result.get("trades", [])

    liquidations = [t for t in all_trades if t.get("liquidation", False)]

    total_value = 0
    for liq in liquidations:
        size = float(liq.get("size", 0))
        price = float(liq.get("price", 0))
        total_value += size * price

    return json.dumps(
        {
            "success": True,
            "liquidations": liquidations,
            "total_liquidations": len(liquidations),
            "days": days,
            "total_liquidation_value_usd": round(total_value, 2),
            "has_liquidations": len(liquidations) > 0,
        },
        indent=2,
    )


def get_trading_summary(
    days: int = DEFAULT_TRADE_HISTORY_DAYS,
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    result = client.get_trade_history(days, account_address)

    if not result.get("success"):
        return json.dumps(result, indent=2)

    all_trades = result.get("trades", [])

    by_coin = {}
    total_volume = 0
    total_fees = 0
    liquidation_count = 0

    for trade in all_trades:
        coin = trade.get("coin", "UNKNOWN")
        size = float(trade.get("size", 0))
        price = float(trade.get("price", 0))
        fee = float(trade.get("fee", 0))
        volume = size * price

        if trade.get("liquidation", False):
            liquidation_count += 1

        total_volume += volume
        total_fees += fee

        if coin not in by_coin:
            by_coin[coin] = {
                "trade_count": 0,
                "volume_usd": 0,
                "fees": 0,
                "buy_count": 0,
                "sell_count": 0,
            }

        by_coin[coin]["trade_count"] += 1
        by_coin[coin]["volume_usd"] += volume
        by_coin[coin]["fees"] += fee

        if trade.get("side") == "B":
            by_coin[coin]["buy_count"] += 1
        else:
            by_coin[coin]["sell_count"] += 1

    for coin in by_coin:
        by_coin[coin]["volume_usd"] = round(by_coin[coin]["volume_usd"], 2)
        by_coin[coin]["fees"] = round(by_coin[coin]["fees"], 6)

    sorted_coins = dict(sorted(by_coin.items(), key=lambda x: x[1]["volume_usd"], reverse=True))

    return json.dumps(
        {
            "success": True,
            "total_trades": len(all_trades),
            "total_volume_usd": round(total_volume, 2),
            "total_fees": round(total_fees, 6),
            "liquidation_count": liquidation_count,
            "unique_assets_traded": len(by_coin),
            "by_coin": sorted_coins,
            "days": days,
        },
        indent=2,
    )
