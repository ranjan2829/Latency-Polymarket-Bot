from typing import List, Callable

from hyperliquid_agno.tools.account import (
    get_account_balance,
    get_open_positions,
    get_open_orders,
    get_trade_history,
    get_account_summary,
    get_account_value,
    get_position_by_coin,
)

from hyperliquid_agno.tools.markets import (
    get_market_data,
    get_orderbook,
    get_all_markets,
    get_asset_info,
    get_mid_price,
    get_all_prices,
    get_best_bid_ask,
)

from hyperliquid_agno.tools.trading import (
    get_recent_trades,
    get_trades_by_coin,
    get_liquidation_history,
    get_trading_summary,
)

from hyperliquid_agno.tools.funding import (
    get_funding_history,
    get_current_funding,
    get_funding_comparison,
)

from hyperliquid_agno.tools.orders import (
    place_limit_order,
    place_market_order,
    open_position,
    close_position,
    cancel_order,
    cancel_order_by_client_id,
    cancel_all_orders,
    place_bracket_order,
)

from hyperliquid_agno.tools.positions import (
    set_take_profit,
    set_stop_loss,
    set_take_profit_stop_loss,
    update_leverage,
    transfer_to_perp,
    transfer_to_spot,
    close_position_partial,
)

from hyperliquid_agno.tools.utils import (
    calculate_token_amount,
    calculate_position_size,
    get_network_status,
    calculate_liquidation_price,
    calculate_pnl,
)


class HyperliquidExchangeTools:

    def __init__(
        self,
        include_account: bool = True,
        include_markets: bool = True,
        include_trading: bool = True,
        include_funding: bool = True,
        include_orders: bool = True,
        include_positions: bool = True,
        include_utils: bool = True,
    ):
        self._tools: List[Callable] = []

        if include_account:
            self._tools.extend(
                [
                    get_account_balance,
                    get_open_positions,
                    get_open_orders,
                    get_trade_history,
                    get_account_summary,
                    get_account_value,
                    get_position_by_coin,
                ]
            )

        if include_markets:
            self._tools.extend(
                [
                    get_market_data,
                    get_orderbook,
                    get_all_markets,
                    get_asset_info,
                    get_mid_price,
                    get_all_prices,
                    get_best_bid_ask,
                ]
            )

        if include_trading:
            self._tools.extend(
                [
                    get_recent_trades,
                    get_trades_by_coin,
                    get_liquidation_history,
                    get_trading_summary,
                ]
            )

        if include_funding:
            self._tools.extend(
                [
                    get_funding_history,
                    get_current_funding,
                    get_funding_comparison,
                ]
            )

        if include_orders:
            self._tools.extend(
                [
                    place_limit_order,
                    place_market_order,
                    open_position,
                    close_position,
                    cancel_order,
                    cancel_order_by_client_id,
                    cancel_all_orders,
                    place_bracket_order,
                ]
            )

        if include_positions:
            self._tools.extend(
                [
                    set_take_profit,
                    set_stop_loss,
                    set_take_profit_stop_loss,
                    update_leverage,
                    transfer_to_perp,
                    transfer_to_spot,
                    close_position_partial,
                ]
            )

        if include_utils:
            self._tools.extend(
                [
                    calculate_token_amount,
                    calculate_position_size,
                    get_network_status,
                    calculate_liquidation_price,
                    calculate_pnl,
                ]
            )

    def __iter__(self):
        return iter(self._tools)

    def __len__(self):
        return len(self._tools)

    @property
    def tools(self) -> List[Callable]:
        return self._tools

    def get_tool_names(self) -> List[str]:
        return [tool.__name__ for tool in self._tools]


def get_all_tools() -> List[Callable]:
    return HyperliquidExchangeTools().tools


def get_read_only_tools() -> List[Callable]:
    return HyperliquidExchangeTools(
        include_orders=False,
        include_positions=False,
    ).tools


def get_trading_tools() -> List[Callable]:
    return HyperliquidExchangeTools(
        include_account=False,
        include_markets=False,
        include_trading=False,
        include_funding=False,
        include_utils=False,
    ).tools


def get_account_tools() -> List[Callable]:
    return HyperliquidExchangeTools(
        include_markets=False,
        include_trading=False,
        include_funding=False,
        include_orders=False,
        include_positions=False,
        include_utils=False,
    ).tools


def get_market_tools() -> List[Callable]:
    return HyperliquidExchangeTools(
        include_account=False,
        include_trading=False,
        include_funding=False,
        include_orders=False,
        include_positions=False,
        include_utils=False,
    ).tools


def get_order_tools() -> List[Callable]:
    return HyperliquidExchangeTools(
        include_account=False,
        include_markets=False,
        include_trading=False,
        include_funding=False,
        include_positions=False,
        include_utils=False,
    ).tools


def get_position_tools() -> List[Callable]:
    return HyperliquidExchangeTools(
        include_account=False,
        include_markets=False,
        include_trading=False,
        include_funding=False,
        include_orders=False,
        include_utils=False,
    ).tools


def get_funding_tools() -> List[Callable]:
    return HyperliquidExchangeTools(
        include_account=False,
        include_markets=False,
        include_trading=False,
        include_orders=False,
        include_positions=False,
        include_utils=False,
    ).tools


def get_utility_tools() -> List[Callable]:
    return HyperliquidExchangeTools(
        include_account=False,
        include_markets=False,
        include_trading=False,
        include_funding=False,
        include_orders=False,
        include_positions=False,
    ).tools
