import json
from typing import Optional

from hyperliquid_agno.client import get_client


def get_account_balance(
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    result = client.get_account_balance(account_address)
    return json.dumps(result, indent=2)


def get_open_positions(
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    result = client.get_open_positions(account_address)
    return json.dumps(result, indent=2)


def get_open_orders(
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    result = client.get_open_orders(account_address)
    return json.dumps(result, indent=2)


def get_trade_history(
    days: int = 7,
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    result = client.get_trade_history(days, account_address)
    return json.dumps(result, indent=2)


def get_account_summary(
    account_address: Optional[str] = None,
) -> str:
    client = get_client()

    balance = client.get_account_balance(account_address)
    positions = client.get_open_positions(account_address)
    orders = client.get_open_orders(account_address)

    account_value = "N/A"
    if balance.get("success") and balance.get("data"):
        margin_summary = balance["data"].get("marginSummary", {})
        account_value = margin_summary.get("accountValue", "N/A")

    summary = {
        "success": True,
        "account_address": account_address or client.account_address,
        "balance": balance.get("data") if balance.get("success") else None,
        "positions": positions.get("positions", []) if positions.get("success") else [],
        "orders": orders.get("orders", []) if orders.get("success") else [],
        "summary": {
            "account_value": account_value,
            "total_positions": (
                positions.get("total_positions", 0) if positions.get("success") else 0
            ),
            "total_orders": orders.get("total_orders", 0) if orders.get("success") else 0,
        },
    }

    return json.dumps(summary, indent=2)


def get_account_value(
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    balance = client.get_account_balance(account_address)

    if not balance.get("success"):
        return json.dumps(balance, indent=2)

    data = balance.get("data", {})
    margin_summary = data.get("marginSummary", {})

    result = {
        "success": True,
        "account_address": account_address or client.account_address,
        "account_value": margin_summary.get("accountValue", "0"),
        "total_margin_used": margin_summary.get("totalMarginUsed", "0"),
        "total_ntl_pos": margin_summary.get("totalNtlPos", "0"),
        "total_raw_usd": margin_summary.get("totalRawUsd", "0"),
        "withdrawable": data.get("withdrawable", "0"),
    }

    return json.dumps(result, indent=2)


def get_position_by_coin(
    coin: str,
    account_address: Optional[str] = None,
) -> str:
    client = get_client()
    positions = client.get_open_positions(account_address)

    if not positions.get("success"):
        return json.dumps(positions, indent=2)

    coin_upper = coin.upper()
    position_data = None
    for pos in positions.get("positions", []):
        if pos.get("coin", "").upper() == coin_upper:
            position_data = pos
            break

    result = {
        "success": True,
        "coin": coin_upper,
        "has_position": position_data is not None,
        "position": position_data,
    }

    return json.dumps(result, indent=2)
