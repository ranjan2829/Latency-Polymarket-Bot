import json
from typing import Optional

from hyperliquid_agno.client import get_client


def calculate_token_amount(
    coin: str,
    dollar_amount: float,
) -> str:
    client = get_client()
    coin_upper = coin.upper()

    try:
        all_mids = client.get_all_mids()
        current_price = float(all_mids.get(coin_upper, 0))

        if current_price == 0:
            return json.dumps(
                {
                    "success": False,
                    "error": f"Could not get price for {coin_upper}. Check if symbol is correct.",
                },
                indent=2,
            )

        asset_info = client.get_asset_info(coin_upper)
        sz_decimals = asset_info.get("szDecimals", 0)

        raw_amount = dollar_amount / current_price

        multiplier = 10**sz_decimals
        token_amount = int(raw_amount * multiplier) / multiplier

        actual_value = token_amount * current_price

        return json.dumps(
            {
                "success": True,
                "coin": coin_upper,
                "dollar_amount": dollar_amount,
                "current_price": current_price,
                "token_amount": token_amount,
                "actual_value_usd": round(actual_value, 2),
                "sz_decimals": sz_decimals,
                "calculation": f"${dollar_amount} ÷ ${current_price:,.2f} = {token_amount} {coin_upper}",
            },
            indent=2,
        )

    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)


def calculate_position_size(
    coin: str,
    account_risk_percent: float,
    stop_loss_percent: float,
    account_value: Optional[float] = None,
) -> str:
    client = get_client()
    coin_upper = coin.upper()

    try:
        if account_value is None:
            balance = client.get_account_balance()
            if not balance.get("success"):
                return json.dumps(
                    {
                        "success": False,
                        "error": "Could not fetch account value. Provide account_value parameter.",
                    },
                    indent=2,
                )
            margin_summary = balance.get("data", {}).get("marginSummary", {})
            account_value = float(margin_summary.get("accountValue", 0))

        if account_value <= 0:
            return json.dumps(
                {
                    "success": False,
                    "error": "Account value must be positive",
                },
                indent=2,
            )

        all_mids = client.get_all_mids()
        current_price = float(all_mids.get(coin_upper, 0))

        if current_price == 0:
            return json.dumps(
                {
                    "success": False,
                    "error": f"Could not get price for {coin_upper}",
                },
                indent=2,
            )

        asset_info = client.get_asset_info(coin_upper)
        sz_decimals = asset_info.get("szDecimals", 0)
        max_leverage = asset_info.get("maxLeverage", 50)

        risk_amount = account_value * (account_risk_percent / 100)

        position_value = risk_amount / (stop_loss_percent / 100)

        raw_tokens = position_value / current_price

        multiplier = 10**sz_decimals
        token_amount = int(raw_tokens * multiplier) / multiplier

        actual_position_value = token_amount * current_price
        actual_risk = actual_position_value * (stop_loss_percent / 100)
        leverage_required = actual_position_value / account_value

        return json.dumps(
            {
                "success": True,
                "coin": coin_upper,
                "account_value_usd": round(account_value, 2),
                "risk_percent": account_risk_percent,
                "stop_loss_percent": stop_loss_percent,
                "current_price": current_price,
                "recommended_size": token_amount,
                "position_value_usd": round(actual_position_value, 2),
                "risk_amount_usd": round(actual_risk, 2),
                "max_loss_usd": round(actual_risk, 2),
                "leverage_required": round(leverage_required, 2),
                "max_leverage_allowed": max_leverage,
                "within_leverage_limit": leverage_required <= max_leverage,
            },
            indent=2,
        )

    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)


def get_network_status() -> str:
    client = get_client()

    try:
        markets = client.get_all_markets()
        if not markets.get("success"):
            return json.dumps(
                {
                    "success": True,
                    "status": "degraded",
                    "api_reachable": False,
                    "error": markets.get("error"),
                },
                indent=2,
            )

        all_mids = client.get_all_mids()

        sample_coins = ["BTC", "ETH", "SOL", "ARB", "DOGE"]
        sample_prices = {}
        for coin in sample_coins:
            if coin in all_mids:
                sample_prices[coin] = all_mids[coin]

        return json.dumps(
            {
                "success": True,
                "status": "operational",
                "api_reachable": True,
                "total_markets": markets.get("total_markets", 0),
                "sample_prices": sample_prices,
                "network": "mainnet" if not client.testnet else "testnet",
            },
            indent=2,
        )

    except Exception as e:
        return json.dumps(
            {
                "success": True,
                "status": "degraded",
                "api_reachable": False,
                "error": str(e),
            },
            indent=2,
        )


def calculate_liquidation_price(
    coin: str,
    entry_price: float,
    leverage: int,
    is_long: bool,
    maintenance_margin: float = 0.03,
) -> str:
    try:
        max_loss_ratio = (1 / leverage) - maintenance_margin

        if is_long:
            liq_price = entry_price * (1 - max_loss_ratio)
            distance = ((entry_price - liq_price) / entry_price) * 100
            safe_sl = entry_price * (1 - max_loss_ratio * 0.8)
        else:
            liq_price = entry_price * (1 + max_loss_ratio)
            distance = ((liq_price - entry_price) / entry_price) * 100
            safe_sl = entry_price * (1 + max_loss_ratio * 0.8)

        return json.dumps(
            {
                "success": True,
                "coin": coin.upper(),
                "position_type": "long" if is_long else "short",
                "entry_price": entry_price,
                "leverage": leverage,
                "liquidation_price": round(liq_price, 2),
                "distance_to_liquidation_percent": round(distance, 2),
                "safe_stop_loss": round(safe_sl, 2),
                "note": "This is an estimate. Actual liquidation depends on funding and fees.",
            },
            indent=2,
        )

    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)


def calculate_pnl(
    entry_price: float,
    current_price: float,
    size: float,
    is_long: bool,
) -> str:
    try:
        if is_long:
            pnl = (current_price - entry_price) * size
        else:
            pnl = (entry_price - current_price) * size

        pnl_percent = ((current_price - entry_price) / entry_price) * 100
        if not is_long:
            pnl_percent = -pnl_percent

        position_value = entry_price * size

        return json.dumps(
            {
                "success": True,
                "position_type": "long" if is_long else "short",
                "entry_price": entry_price,
                "current_price": current_price,
                "size": size,
                "position_value_usd": round(position_value, 2),
                "pnl_usd": round(pnl, 2),
                "pnl_percent": round(pnl_percent, 2),
                "is_profit": pnl > 0,
            },
            indent=2,
        )

    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)
