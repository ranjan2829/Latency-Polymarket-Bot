import json
from typing import Optional

from hyperliquid_agno.client import get_client


def set_take_profit(
    coin: str,
    take_profit_price: float,
    position_size: Optional[float] = None,
) -> str:
    client = get_client()
    client._require_exchange()
    client._require_account()

    try:
        positions = client.get_open_positions()
        if not positions.get("success"):
            return json.dumps(positions, indent=2)

        coin_upper = coin.upper()
        position = None
        for pos in positions.get("positions", []):
            if pos.get("coin", "").upper() == coin_upper:
                position = pos
                break

        if not position:
            return json.dumps(
                {
                    "success": False,
                    "error": f"No open position found for {coin_upper}. Open a position first.",
                },
                indent=2,
            )

        pos_size = float(position.get("size", 0))
        is_long = position.get("side") == "long"
        size = position_size if position_size else abs(pos_size)

        size = client.round_size(size, coin_upper)
        tp_price = client.round_price(take_profit_price, coin_upper)

        entry = float(position.get("entry_price", 0))
        if is_long and tp_price <= entry:
            return json.dumps(
                {
                    "success": False,
                    "error": f"For a long position, take_profit_price ({tp_price}) should be above entry ({entry})",
                },
                indent=2,
            )
        if not is_long and tp_price >= entry:
            return json.dumps(
                {
                    "success": False,
                    "error": f"For a short position, take_profit_price ({tp_price}) should be below entry ({entry})",
                },
                indent=2,
            )

        slippage_price = client.calculate_slippage_price(coin_upper, not is_long, 0.5)

        result = client.exchange.order(
            coin_upper,
            not is_long,
            size,
            slippage_price,
            {"trigger": {"triggerPx": tp_price, "isMarket": True, "tpsl": "tp"}},
            True,
        )

        return json.dumps(
            {
                "success": True,
                "order_result": result,
                "position_details": {
                    "coin": coin_upper,
                    "position_side": position.get("side"),
                    "position_size": abs(pos_size),
                    "tp_size": size,
                    "take_profit_price": tp_price,
                },
            },
            indent=2,
        )

    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)


def set_stop_loss(
    coin: str,
    stop_loss_price: float,
    position_size: Optional[float] = None,
) -> str:
    client = get_client()
    client._require_exchange()
    client._require_account()

    try:
        positions = client.get_open_positions()
        if not positions.get("success"):
            return json.dumps(positions, indent=2)

        coin_upper = coin.upper()
        position = None
        for pos in positions.get("positions", []):
            if pos.get("coin", "").upper() == coin_upper:
                position = pos
                break

        if not position:
            return json.dumps(
                {
                    "success": False,
                    "error": f"No open position found for {coin_upper}. Open a position first.",
                },
                indent=2,
            )

        pos_size = float(position.get("size", 0))
        is_long = position.get("side") == "long"
        size = position_size if position_size else abs(pos_size)

        size = client.round_size(size, coin_upper)
        sl_price = client.round_price(stop_loss_price, coin_upper)

        entry = float(position.get("entry_price", 0))
        if is_long and sl_price >= entry:
            return json.dumps(
                {
                    "success": False,
                    "error": f"For a long position, stop_loss_price ({sl_price}) should be below entry ({entry})",
                },
                indent=2,
            )
        if not is_long and sl_price <= entry:
            return json.dumps(
                {
                    "success": False,
                    "error": f"For a short position, stop_loss_price ({sl_price}) should be above entry ({entry})",
                },
                indent=2,
            )

        slippage_price = client.calculate_slippage_price(coin_upper, not is_long, 0.5)

        result = client.exchange.order(
            coin_upper,
            not is_long,
            size,
            slippage_price,
            {"trigger": {"triggerPx": sl_price, "isMarket": True, "tpsl": "sl"}},
            True,
        )

        return json.dumps(
            {
                "success": True,
                "order_result": result,
                "position_details": {
                    "coin": coin_upper,
                    "position_side": position.get("side"),
                    "position_size": abs(pos_size),
                    "sl_size": size,
                    "stop_loss_price": sl_price,
                },
            },
            indent=2,
        )

    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)


def set_take_profit_stop_loss(
    coin: str,
    take_profit_price: Optional[float] = None,
    stop_loss_price: Optional[float] = None,
    position_size: Optional[float] = None,
) -> str:
    client = get_client()
    client._require_exchange()
    client._require_account()

    if take_profit_price is None and stop_loss_price is None:
        return json.dumps(
            {
                "success": False,
                "error": "At least one of take_profit_price or stop_loss_price must be provided",
            },
            indent=2,
        )

    try:
        positions = client.get_open_positions()
        if not positions.get("success"):
            return json.dumps(positions, indent=2)

        coin_upper = coin.upper()
        position = None
        for pos in positions.get("positions", []):
            if pos.get("coin", "").upper() == coin_upper:
                position = pos
                break

        if not position:
            return json.dumps(
                {
                    "success": False,
                    "error": f"No open position found for {coin_upper}. Open a position first.",
                },
                indent=2,
            )

        pos_size = float(position.get("size", 0))
        is_long = position.get("side") == "long"
        size = position_size if position_size else abs(pos_size)
        entry = float(position.get("entry_price", 0))

        size = client.round_size(size, coin_upper)

        if take_profit_price:
            tp_price = client.round_price(take_profit_price, coin_upper)
            if is_long and tp_price <= entry:
                return json.dumps(
                    {
                        "success": False,
                        "error": f"For a long, TP ({tp_price}) should be above entry ({entry})",
                    },
                    indent=2,
                )
            if not is_long and tp_price >= entry:
                return json.dumps(
                    {
                        "success": False,
                        "error": f"For a short, TP ({tp_price}) should be below entry ({entry})",
                    },
                    indent=2,
                )

        if stop_loss_price:
            sl_price = client.round_price(stop_loss_price, coin_upper)
            if is_long and sl_price >= entry:
                return json.dumps(
                    {
                        "success": False,
                        "error": f"For a long, SL ({sl_price}) should be below entry ({entry})",
                    },
                    indent=2,
                )
            if not is_long and sl_price <= entry:
                return json.dumps(
                    {
                        "success": False,
                        "error": f"For a short, SL ({sl_price}) should be above entry ({entry})",
                    },
                    indent=2,
                )

        slippage_price = client.calculate_slippage_price(coin_upper, not is_long, 0.5)

        order_requests = []

        if take_profit_price:
            tp_order = {
                "coin": coin_upper,
                "is_buy": not is_long,
                "sz": size,
                "limit_px": slippage_price,
                "order_type": {"trigger": {"triggerPx": tp_price, "isMarket": True, "tpsl": "tp"}},
                "reduce_only": True,
            }
            order_requests.append(tp_order)

        if stop_loss_price:
            sl_order = {
                "coin": coin_upper,
                "is_buy": not is_long,
                "sz": size,
                "limit_px": slippage_price,
                "order_type": {"trigger": {"triggerPx": sl_price, "isMarket": True, "tpsl": "sl"}},
                "reduce_only": True,
            }
            order_requests.append(sl_order)

        result = client.exchange.bulk_orders(order_requests)

        return json.dumps(
            {
                "success": True,
                "order_result": result,
                "position_details": {
                    "coin": coin_upper,
                    "position_side": position.get("side"),
                    "position_size": abs(pos_size),
                    "tp_sl_size": size,
                    "take_profit_price": tp_price if take_profit_price else None,
                    "stop_loss_price": sl_price if stop_loss_price else None,
                    "grouping": "positionTpSl",
                },
            },
            indent=2,
        )

    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)


def update_leverage(
    coin: str,
    leverage: int,
    cross_margin: bool = True,
) -> str:
    client = get_client()

    result = client.update_leverage(
        coin=coin.upper(),
        leverage=leverage,
        is_cross=cross_margin,
    )

    return json.dumps(result, indent=2)


def transfer_to_perp(
    amount: float,
) -> str:
    client = get_client()

    result = client.transfer_spot_perp(
        amount=amount,
        to_perp=True,
    )

    return json.dumps(result, indent=2)


def transfer_to_spot(
    amount: float,
) -> str:
    client = get_client()

    result = client.transfer_spot_perp(
        amount=amount,
        to_perp=False,
    )

    return json.dumps(result, indent=2)


def close_position_partial(
    coin: str,
    size: float,
    slippage: float = 0.001,
) -> str:
    client = get_client()
    client._require_exchange()
    client._require_account()

    try:
        positions = client.get_open_positions()
        if not positions.get("success"):
            return json.dumps(positions, indent=2)

        coin_upper = coin.upper()
        position = None
        for pos in positions.get("positions", []):
            if pos.get("coin", "").upper() == coin_upper:
                position = pos
                break

        if not position:
            return json.dumps(
                {
                    "success": False,
                    "error": f"No open position found for {coin_upper}",
                },
                indent=2,
            )

        pos_size = abs(float(position.get("size", 0)))
        is_long = position.get("side") == "long"

        if size > pos_size:
            return json.dumps(
                {
                    "success": False,
                    "error": f"Requested size ({size}) exceeds position size ({pos_size})",
                },
                indent=2,
            )

        result = client.place_market_order(
            coin=coin_upper,
            is_buy=not is_long,
            size=size,
            slippage=slippage,
            reduce_only=True,
        )

        if result.get("success"):
            result["close_details"] = {
                "coin": coin_upper,
                "original_position": pos_size,
                "closed_size": size,
                "remaining_position": pos_size - size,
                "position_side": position.get("side"),
            }

        return json.dumps(result, indent=2)

    except Exception as e:
        return json.dumps({"success": False, "error": str(e)}, indent=2)
