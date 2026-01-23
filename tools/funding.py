import json
from typing import Optional

from hyperliquid_agno.client import get_client
from hyperliquid_agno.constants import DEFAULT_FUNDING_HISTORY_DAYS


def get_funding_history(
    coin: str,
    days: int = DEFAULT_FUNDING_HISTORY_DAYS,
) -> str:
    client = get_client()
    result = client.get_funding_history(coin.upper(), days)

    if not result.get("success"):
        return json.dumps(result, indent=2)

    history = result.get("funding_history", [])

    if history:
        rates = [float(h.get("fundingRate", 0)) for h in history]
        avg_rate = sum(rates) / len(rates) if rates else 0
        min_rate = min(rates) if rates else 0
        max_rate = max(rates) if rates else 0

        annualized = avg_rate * 24 * 365 * 100

        summary = {
            "data_points": len(history),
            "average_rate": f"{avg_rate:.6f}",
            "min_rate": f"{min_rate:.6f}",
            "max_rate": f"{max_rate:.6f}",
            "annualized_rate_pct": f"{annualized:.2f}%",
        }
    else:
        summary = {
            "data_points": 0,
            "average_rate": "N/A",
            "min_rate": "N/A",
            "max_rate": "N/A",
            "annualized_rate_pct": "N/A",
        }

    return json.dumps(
        {
            "success": True,
            "coin": coin.upper(),
            "funding_history": history,
            "days": days,
            "summary": summary,
        },
        indent=2,
    )


def get_current_funding(
    coin: str,
) -> str:
    client = get_client()

    result = client.get_funding_history(coin.upper(), days=1)

    if not result.get("success"):
        return json.dumps(result, indent=2)

    history = result.get("funding_history", [])

    if not history:
        return json.dumps(
            {
                "success": True,
                "coin": coin.upper(),
                "funding_rate": None,
                "message": "No recent funding data available",
            },
            indent=2,
        )

    latest = history[0] if history else {}
    rate = float(latest.get("fundingRate", 0))

    rate_pct = rate * 100
    annualized = rate * 24 * 365 * 100

    if rate > 0:
        direction = "longs pay shorts"
    elif rate < 0:
        direction = "shorts pay longs"
    else:
        direction = "neutral"

    return json.dumps(
        {
            "success": True,
            "coin": coin.upper(),
            "funding_rate": rate,
            "funding_rate_pct": f"{rate_pct:.4f}%",
            "annualized_pct": f"{annualized:.2f}%",
            "direction": direction,
            "timestamp": latest.get("time"),
        },
        indent=2,
    )


def get_funding_comparison(
    coins: Optional[str] = None,
) -> str:
    client = get_client()

    if coins:
        coin_list = [c.strip().upper() for c in coins.split(",")]
    else:
        coin_list = ["BTC", "ETH", "SOL", "DOGE", "ARB", "AVAX", "MATIC", "OP"]

    rates = []
    for coin in coin_list:
        try:
            result = client.get_funding_history(coin, days=1)
            if result.get("success"):
                history = result.get("funding_history", [])
                if history:
                    latest = history[0]
                    rate = float(latest.get("fundingRate", 0))
                    rates.append(
                        {
                            "coin": coin,
                            "funding_rate": rate,
                            "funding_rate_pct": f"{rate * 100:.4f}%",
                            "annualized_pct": f"{rate * 24 * 365 * 100:.2f}%",
                            "direction": (
                                "longs pay shorts"
                                if rate > 0
                                else "shorts pay longs" if rate < 0 else "neutral"
                            ),
                        }
                    )
        except Exception:
            pass

    rates.sort(key=lambda x: x["funding_rate"], reverse=True)

    highest_positive = None
    lowest_negative = None

    for r in rates:
        if r["funding_rate"] > 0 and (
            highest_positive is None or r["funding_rate"] > highest_positive["funding_rate"]
        ):
            highest_positive = r
        if r["funding_rate"] < 0 and (
            lowest_negative is None or r["funding_rate"] < lowest_negative["funding_rate"]
        ):
            lowest_negative = r

    return json.dumps(
        {
            "success": True,
            "rates": rates,
            "total_coins": len(rates),
            "highest_positive": highest_positive,
            "lowest_negative": lowest_negative,
            "analysis": {
                "best_to_short": highest_positive["coin"] if highest_positive else None,
                "best_to_long": lowest_negative["coin"] if lowest_negative else None,
            },
        },
        indent=2,
    )
