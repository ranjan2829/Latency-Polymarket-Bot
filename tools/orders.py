import json
from typing import Optional

from hyperliquid_agno.client import get_client
from hyperliquid_agno.constants import DEFAULT_SLIPPAGE


def place_limit_order(
    coin: str,
    side: str,
    size: float,
    price: float,
    reduce_only: bool = False,
    post_only: bool = False,
    client_order_id: Optional[str] = None,
) -> str:
    client = get_client()
    is_buy = side.lower() == "buy"

    result = client.place_limit_order(
        coin=coin.upper(),
        is_buy=is_buy,
        size=size,
        price=price,
        reduce_only=reduce_only,
        post_only=post_only,
        cloid=client_order_id,
    )

    return json.dumps(result, indent=2)


def place_market_order(
    coin: str,
    side: str,
    size: float,
    slippage: float = DEFAULT_SLIPPAGE,
    reduce_only: bool = False,
    client_order_id: Optional[str] = None,
) -> str:
    client = get_client()
    is_buy = side.lower() == "buy"

    result = client.place_market_order(
        coin=coin.upper(),
        is_buy=is_buy,
        size=size,
        slippage=slippage,
        reduce_only=reduce_only,
        cloid=client_order_id,
    )

    return json.dumps(result, indent=2)


def open_position(
    coin: str,
    side: str,
    size: float,
    client_order_id: Optional[str] = None,
) -> str:
    client = get_client()
    is_buy = side.lower() == "buy"

    result = client.market_open(
        coin=coin.upper(),
        is_buy=is_buy,
        size=size,
        cloid=client_order_id,
    )

    return json.dumps(result, indent=2)


def close_position(
    coin: str,
    client_order_id: Optional[str] = None,
) -> str:
    client = get_client()

    result = client.market_close(
        coin=coin.upper(),
        cloid=client_order_id,
    )

    return json.dumps(result, indent=2)


def cancel_order(
    coin: str,
    order_id: int,
) -> str:
    client = get_client()

    result = client.cancel_order(
        coin=coin.upper(),
        order_id=order_id,
    )

    return json.dumps(result, indent=2)


def cancel_order_by_client_id(
    coin: str,
    client_order_id: str,
) -> str:
    client = get_client()

    result = client.cancel_order_by_cloid(
        coin=coin.upper(),
        cloid=client_order_id,
    )

    return json.dumps(result, indent=2)


def cancel_all_orders(
    coin: Optional[str] = None,
) -> str:
    client = get_client()

    result = client.cancel_all_orders(
        coin=coin.upper() if coin else None,
    )

    return json.dumps(result, indent=2)


def place_bracket_order(
    coin: str,
    side: str,
    size: float,
    entry_price: float,
    take_profit_price: float,
    stop_loss_price: float,
    client_order_id: Optional[str] = None,
) -> str:
    client = get_client()
    is_buy = side.lower() == "buy"

    if is_buy:
        if take_profit_price <= entry_price:
            return json.dumps(
                {
                    "success": False,
                    "error": f"For a long position, take_profit_price ({take_profit_price}) must be above entry_price ({entry_price})",
                },
                indent=2,
            )
        if stop_loss_price >= entry_price:
            return json.dumps(
                {
                    "success": False,
                    "error": f"For a long position, stop_loss_price ({stop_loss_price}) must be below entry_price ({entry_price})",
                },
                indent=2,
            )
    else:
        if take_profit_price >= entry_price:
            return json.dumps(
                {
                    "success": False,
                    "error": f"For a short position, take_profit_price ({take_profit_price}) must be below entry_price ({entry_price})",
                },
                indent=2,
            )
        if stop_loss_price <= entry_price:
            return json.dumps(
                {
                    "success": False,
                    "error": f"For a short position, stop_loss_price ({stop_loss_price}) must be above entry_price ({entry_price})",
                },
                indent=2,
            )

    try:
        from hyperliquid.utils.types import Cloid

        size = client.round_size(size, coin.upper())
        entry_price = client.round_price(entry_price, coin.upper())
        take_profit_price = client.round_price(take_profit_price, coin.upper())
        stop_loss_price = client.round_price(stop_loss_price, coin.upper())

        order_requests = []

        entry_order = {
            "coin": coin.upper(),
            "is_buy": is_buy,
            "sz": size,
            "limit_px": entry_price,
            "order_type": {"limit": {"tif": "Gtc"}},
            "reduce_only": False,
        }
        if client_order_id:
            entry_order["cloid"] = Cloid(client_order_id)
        order_requests.append(entry_order)

        tp_order = {
            "coin": coin.upper(),
            "is_buy": not is_buy,
            "sz": size,
            "limit_px": take_profit_price,
            "order_type": {
                "trigger": {"triggerPx": take_profit_price, "isMarket": False, "tpsl": "tp"}
            },
            "reduce_only": True,
        }
        if client_order_id:
            tp_order["cloid"] = Cloid(f"{client_order_id[:30]}_tp")
        order_requests.append(tp_order)

        sl_order = {
            "coin": coin.upper(),
            "is_buy": not is_buy,
            "sz": size,
            "limit_px": stop_loss_price,
            "order_type": {
                "trigger": {"triggerPx": stop_loss_price, "isMarket": True, "tpsl": "sl"}
            },
            "reduce_only": True,
        }
        if client_order_id:
            sl_order["cloid"] = Cloid(f"{client_order_id[:30]}_sl")
        order_requests.append(sl_order)

        client._require_exchange()
        bulk_result = client.exchange.bulk_orders(order_requests)

        return json.dumps(
            {
                "success": True,
                "order_result": bulk_result,
                "order_details": {
                    "coin": coin.upper(),
                    "side": "long" if is_buy else "short",
                    "size": size,
                    "entry_price": entry_price,
                    "take_profit_price": take_profit_price,
                    "stop_loss_price": stop_loss_price,
                    "grouping": "normalTpSl",
                },
            },
            indent=2,
        )

    except Exception as e:
        return json.dumps(
            {
                "success": False,
                "error": str(e),
            },
            indent=2,
        )
