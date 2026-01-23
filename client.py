import os
import time
import logging
from typing import Any, Dict, Optional

from hyperliquid_agno.constants import (
    MAINNET_URL,
    TESTNET_URL,
    ENV_PRIVATE_KEY,
    ENV_ACCOUNT_ADDRESS,
    ENV_TESTNET,
    DEFAULT_SLIPPAGE,
    LOG_FORMAT,
)


class HyperliquidClientError(Exception):
    def __init__(self, message: str, operation: Optional[str] = None):
        super().__init__(message)
        self.operation = operation


class HyperliquidClient:
    def __init__(
        self,
        private_key: Optional[str] = None,
        account_address: Optional[str] = None,
        testnet: bool = False,
    ):
        self.private_key = private_key or os.getenv(ENV_PRIVATE_KEY)
        self.account_address = account_address or os.getenv(ENV_ACCOUNT_ADDRESS)
        self.testnet = testnet or os.getenv(ENV_TESTNET, "false").lower() == "true"

        self.logger = logging.getLogger("hyperliquid_agno.client")
        if not self.logger.handlers:
            handler = logging.StreamHandler()
            handler.setFormatter(logging.Formatter(LOG_FORMAT))
            self.logger.addHandler(handler)
            self.logger.setLevel(logging.INFO)

        self.base_url = TESTNET_URL if self.testnet else MAINNET_URL

        self._init_sdk()

        self._asset_cache: Optional[Dict[str, Any]] = None
        self._asset_cache_time: float = 0
        self._cache_ttl: float = 300

    def _init_sdk(self):
        from hyperliquid.info import Info
        from hyperliquid.exchange import Exchange

        self.info = Info(self.base_url, skip_ws=True)

        if self.private_key:
            from eth_account import Account

            self.wallet = Account.from_key(self.private_key)
            self.exchange = Exchange(self.wallet, self.base_url)

            if not self.account_address:
                self.account_address = self.wallet.address

            network = "testnet" if self.testnet else "mainnet"
            self.logger.info(
                f"HyperliquidClient initialized for account {self.account_address} on {network}"
            )
        else:
            self.wallet = None
            self.exchange = None

            if self.account_address:
                network = "testnet" if self.testnet else "mainnet"
                self.logger.info(
                    f"HyperliquidClient initialized (read-only) for {self.account_address} on {network}"
                )
            else:
                self.logger.warning(
                    "HyperliquidClient initialized without account - limited functionality"
                )

    def _require_exchange(self):
        if self.exchange is None:
            raise HyperliquidClientError(
                "Trading operations require a private key. "
                "Initialize client with private_key parameter or set HYPERLIQUID_PRIVATE_KEY environment variable."
            )

    def _require_account(self):
        if not self.account_address:
            raise HyperliquidClientError(
                "Account address required for this operation. "
                "Provide account_address parameter or set HYPERLIQUID_ACCOUNT_ADDRESS environment variable."
            )

    def _get_meta(self) -> Dict[str, Any]:
        now = time.time()
        if self._asset_cache is None or (now - self._asset_cache_time) > self._cache_ttl:
            self._asset_cache = self.info.meta()
            self._asset_cache_time = now
        return self._asset_cache

    def get_asset_info(self, coin: str) -> Dict[str, Any]:
        meta = self._get_meta()
        for asset in meta.get("universe", []):
            if asset.get("name") == coin:
                sz_decimals = asset.get("szDecimals", 0)
                return {
                    "name": coin,
                    "szDecimals": sz_decimals,
                    "maxPriceDecimals": 6 - sz_decimals,
                    "maxLeverage": asset.get("maxLeverage"),
                    "onlyIsolated": asset.get("onlyIsolated", False),
                }

        return {
            "name": coin,
            "szDecimals": 0,
            "maxPriceDecimals": 1,
            "maxLeverage": None,
            "onlyIsolated": False,
        }

    def round_size(self, size: float, coin: str) -> float:
        asset_info = self.get_asset_info(coin)
        sz_decimals = asset_info["szDecimals"]
        multiplier = 10**sz_decimals
        return int(size * multiplier) / multiplier

    def round_price(self, price: float, coin: str) -> float:
        if price == 0:
            return 0

        asset_info = self.get_asset_info(coin)
        max_decimals = asset_info["maxPriceDecimals"]

        rounded_5sf = float(f"{price:.5g}")

        multiplier = 10**max_decimals
        return round(rounded_5sf * multiplier) / multiplier

    def calculate_slippage_price(
        self,
        coin: str,
        is_buy: bool,
        slippage: float = DEFAULT_SLIPPAGE,
        base_price: Optional[float] = None,
    ) -> float:
        if base_price is None:
            base_price = float(self.info.all_mids().get(coin, 0))

        if base_price == 0:
            raise HyperliquidClientError(f"Could not get price for {coin}")

        adjusted = base_price * (1 + slippage) if is_buy else base_price * (1 - slippage)

        return self.round_price(adjusted, coin)

    def get_account_balance(self, address: Optional[str] = None) -> Dict[str, Any]:
        addr = address or self.account_address
        if not addr:
            raise HyperliquidClientError("Account address required")

        try:
            user_state = self.info.user_state(addr)
            return {"success": True, "data": user_state, "account_address": addr}
        except Exception as e:
            self.logger.error(f"Failed to get account balance: {e}")
            return {"success": False, "error": str(e)}

    def get_open_positions(self, address: Optional[str] = None) -> Dict[str, Any]:
        addr = address or self.account_address
        if not addr:
            raise HyperliquidClientError("Account address required")

        try:
            user_state = self.info.user_state(addr)
            positions = user_state.get("assetPositions", [])

            formatted = []
            for pos in positions:
                position = pos.get("position", {})
                szi = position.get("szi", "0")
                if szi != "0" and float(szi) != 0:
                    formatted.append(
                        {
                            "coin": position.get("coin"),
                            "size": szi,
                            "side": "long" if float(szi) > 0 else "short",
                            "entry_price": position.get("entryPx"),
                            "unrealized_pnl": position.get("unrealizedPnl"),
                            "return_on_equity": position.get("returnOnEquity"),
                            "margin_used": position.get("marginUsed"),
                            "liquidation_price": position.get("liquidationPx"),
                        }
                    )

            return {
                "success": True,
                "positions": formatted,
                "total_positions": len(formatted),
            }
        except Exception as e:
            self.logger.error(f"Failed to get positions: {e}")
            return {"success": False, "error": str(e)}

    def get_open_orders(self, address: Optional[str] = None) -> Dict[str, Any]:
        addr = address or self.account_address
        if not addr:
            raise HyperliquidClientError("Account address required")

        try:
            open_orders = self.info.open_orders(addr)

            formatted = []
            for order in open_orders:
                formatted.append(
                    {
                        "order_id": order.get("oid"),
                        "coin": order.get("coin"),
                        "side": "buy" if order.get("side") == "B" else "sell",
                        "size": order.get("sz"),
                        "limit_price": order.get("limitPx"),
                        "reduce_only": order.get("reduceOnly", False),
                        "order_type": order.get("orderType", "unknown"),
                        "timestamp": order.get("timestamp"),
                        "cloid": order.get("cloid"),
                    }
                )

            return {
                "success": True,
                "orders": formatted,
                "total_orders": len(formatted),
            }
        except Exception as e:
            self.logger.error(f"Failed to get open orders: {e}")
            return {"success": False, "error": str(e)}

    def get_trade_history(self, days: int = 7, address: Optional[str] = None) -> Dict[str, Any]:
        addr = address or self.account_address
        if not addr:
            raise HyperliquidClientError("Account address required")

        try:
            fills = self.info.user_fills(addr)

            if days > 0:
                cutoff = int((time.time() - (days * 24 * 60 * 60)) * 1000)
                fills = [f for f in fills if f.get("time", 0) >= cutoff]

            formatted = []
            for fill in fills:
                formatted.append(
                    {
                        "coin": fill.get("coin"),
                        "side": fill.get("side"),
                        "size": fill.get("sz"),
                        "price": fill.get("px"),
                        "time": fill.get("time"),
                        "order_id": fill.get("oid"),
                        "fee": fill.get("fee"),
                        "liquidation": fill.get("liquidation", False),
                    }
                )

            return {
                "success": True,
                "trades": formatted,
                "total_trades": len(formatted),
                "days": days,
            }
        except Exception as e:
            self.logger.error(f"Failed to get trade history: {e}")
            return {"success": False, "error": str(e)}

    def get_all_mids(self) -> Dict[str, str]:
        return self.info.all_mids()

    def get_market_data(self, coin: str) -> Dict[str, Any]:
        try:
            all_mids = self.info.all_mids()
            l2_book = self.info.l2_snapshot(coin)
            asset_info = self.get_asset_info(coin)

            market_data = {
                "coin": coin,
                "mid_price": all_mids.get(coin, "N/A"),
                "timestamp": int(time.time() * 1000),
                "max_leverage": asset_info.get("maxLeverage"),
                "only_isolated": asset_info.get("onlyIsolated", False),
            }

            if l2_book and "levels" in l2_book:
                bids = l2_book["levels"][0] if len(l2_book["levels"]) > 0 else []
                asks = l2_book["levels"][1] if len(l2_book["levels"]) > 1 else []

                market_data["best_bid"] = bids[0]["px"] if bids else "N/A"
                market_data["best_ask"] = asks[0]["px"] if asks else "N/A"
                market_data["bid_size"] = bids[0]["sz"] if bids else "N/A"
                market_data["ask_size"] = asks[0]["sz"] if asks else "N/A"
            else:
                market_data["best_bid"] = "N/A"
                market_data["best_ask"] = "N/A"

            return {"success": True, "market_data": market_data}
        except Exception as e:
            self.logger.error(f"Failed to get market data for {coin}: {e}")
            return {"success": False, "error": str(e)}

    def get_orderbook(self, coin: str, depth: int = 20) -> Dict[str, Any]:
        try:
            l2_book = self.info.l2_snapshot(coin)

            bids = l2_book["levels"][0][:depth] if len(l2_book["levels"]) > 0 else []
            asks = l2_book["levels"][1][:depth] if len(l2_book["levels"]) > 1 else []

            return {
                "success": True,
                "orderbook": {
                    "coin": coin,
                    "bids": bids,
                    "asks": asks,
                    "timestamp": l2_book.get("time"),
                },
            }
        except Exception as e:
            self.logger.error(f"Failed to get orderbook for {coin}: {e}")
            return {"success": False, "error": str(e)}

    def get_all_markets(self) -> Dict[str, Any]:
        try:
            meta = self._get_meta()
            markets = []

            for asset in meta.get("universe", []):
                markets.append(
                    {
                        "name": asset.get("name"),
                        "szDecimals": asset.get("szDecimals"),
                        "maxLeverage": asset.get("maxLeverage"),
                        "onlyIsolated": asset.get("onlyIsolated", False),
                    }
                )

            return {
                "success": True,
                "markets": markets,
                "total_markets": len(markets),
            }
        except Exception as e:
            self.logger.error(f"Failed to get markets: {e}")
            return {"success": False, "error": str(e)}

    def get_funding_history(self, coin: str, days: int = 7) -> Dict[str, Any]:
        try:
            end_time = int(time.time() * 1000)
            start_time = end_time - (days * 24 * 60 * 60 * 1000)

            history = self.info.funding_history(coin, start_time, end_time)

            return {
                "success": True,
                "funding_history": history,
                "coin": coin,
                "days": days,
            }
        except Exception as e:
            self.logger.error(f"Failed to get funding history for {coin}: {e}")
            return {"success": False, "error": str(e)}

    def place_limit_order(
        self,
        coin: str,
        is_buy: bool,
        size: float,
        price: float,
        reduce_only: bool = False,
        post_only: bool = False,
        cloid: Optional[str] = None,
    ) -> Dict[str, Any]:
        self._require_exchange()

        try:
            size = self.round_size(size, coin)
            price = self.round_price(price, coin)

            if post_only:
                order_type = {"limit": {"tif": "Alo"}}
            else:
                order_type = {"limit": {"tif": "Gtc"}}

            self.logger.info(
                f"Placing limit order: {coin} {'BUY' if is_buy else 'SELL'} {size} @ {price}"
            )

            if cloid:
                result = self.exchange.order(
                    coin, is_buy, size, price, order_type, reduce_only, cloid
                )
            else:
                result = self.exchange.order(coin, is_buy, size, price, order_type, reduce_only)

            return {
                "success": True,
                "order_result": result,
                "order_details": {
                    "coin": coin,
                    "side": "buy" if is_buy else "sell",
                    "size": size,
                    "price": price,
                    "reduce_only": reduce_only,
                    "post_only": post_only,
                    "cloid": cloid,
                },
            }
        except Exception as e:
            self.logger.error(f"Failed to place limit order: {e}")
            return {"success": False, "error": str(e)}

    def place_market_order(
        self,
        coin: str,
        is_buy: bool,
        size: float,
        slippage: float = DEFAULT_SLIPPAGE,
        reduce_only: bool = False,
        cloid: Optional[str] = None,
    ) -> Dict[str, Any]:
        self._require_exchange()

        try:
            size = self.round_size(size, coin)
            price = self.calculate_slippage_price(coin, is_buy, slippage)

            self.logger.info(
                f"Placing market order: {coin} {'BUY' if is_buy else 'SELL'} {size} (slippage price: {price})"
            )

            order_type = {"limit": {"tif": "Ioc"}}

            if cloid:
                result = self.exchange.order(
                    coin, is_buy, size, price, order_type, reduce_only, cloid
                )
            else:
                result = self.exchange.order(coin, is_buy, size, price, order_type, reduce_only)

            return {
                "success": True,
                "order_result": result,
                "order_details": {
                    "coin": coin,
                    "side": "buy" if is_buy else "sell",
                    "size": size,
                    "slippage_price": price,
                    "slippage": slippage,
                    "reduce_only": reduce_only,
                    "cloid": cloid,
                },
            }
        except Exception as e:
            self.logger.error(f"Failed to place market order: {e}")
            return {"success": False, "error": str(e)}

    def market_open(
        self,
        coin: str,
        is_buy: bool,
        size: float,
        cloid: Optional[str] = None,
    ) -> Dict[str, Any]:
        self._require_exchange()

        try:
            size = self.round_size(size, coin)

            self.logger.info(
                f"Opening {'long' if is_buy else 'short'} position: {coin} size={size}"
            )

            result = self.exchange.market_open(coin, is_buy, size, cloid)

            return {
                "success": True,
                "order_result": result,
                "order_details": {
                    "coin": coin,
                    "side": "long" if is_buy else "short",
                    "size": size,
                    "order_type": "market_open",
                    "cloid": cloid,
                },
            }
        except Exception as e:
            self.logger.error(f"Failed to open position: {e}")
            return {"success": False, "error": str(e)}

    def market_close(
        self,
        coin: str,
        cloid: Optional[str] = None,
    ) -> Dict[str, Any]:
        self._require_exchange()

        try:
            self.logger.info(f"Closing all positions for {coin}")

            result = self.exchange.market_close(coin, cloid)

            return {
                "success": True,
                "order_result": result,
                "order_details": {
                    "coin": coin,
                    "order_type": "market_close",
                    "cloid": cloid,
                },
            }
        except Exception as e:
            self.logger.error(f"Failed to close position: {e}")
            return {"success": False, "error": str(e)}

    def cancel_order(self, coin: str, order_id: int) -> Dict[str, Any]:
        self._require_exchange()

        try:
            self.logger.info(f"Cancelling order {order_id} for {coin}")
            result = self.exchange.cancel(coin, order_id)

            return {
                "success": True,
                "cancel_result": result,
                "cancelled_order": {"coin": coin, "order_id": order_id},
            }
        except Exception as e:
            self.logger.error(f"Failed to cancel order: {e}")
            return {"success": False, "error": str(e)}

    def cancel_order_by_cloid(self, coin: str, cloid: str) -> Dict[str, Any]:
        self._require_exchange()

        try:
            self.logger.info(f"Cancelling order {cloid} for {coin}")
            result = self.exchange.cancel_by_cloid(coin, cloid)

            return {
                "success": True,
                "cancel_result": result,
                "cancelled_order": {"coin": coin, "cloid": cloid},
            }
        except Exception as e:
            self.logger.error(f"Failed to cancel order: {e}")
            return {"success": False, "error": str(e)}

    def cancel_all_orders(self, coin: Optional[str] = None) -> Dict[str, Any]:
        self._require_exchange()
        self._require_account()

        try:
            open_orders = self.info.open_orders(self.account_address)

            if coin:
                open_orders = [o for o in open_orders if o.get("coin") == coin]

            results = []
            for order in open_orders:
                result = self.cancel_order(order["coin"], order["oid"])
                results.append(result)

            successful = len([r for r in results if r.get("success")])

            return {
                "success": True,
                "cancelled_count": successful,
                "failed_count": len(results) - successful,
                "results": results,
            }
        except Exception as e:
            self.logger.error(f"Failed to cancel all orders: {e}")
            return {"success": False, "error": str(e)}

    def update_leverage(
        self,
        coin: str,
        leverage: int,
        is_cross: bool = True,
    ) -> Dict[str, Any]:
        self._require_exchange()

        try:
            self.logger.info(
                f"Updating leverage for {coin}: {leverage}x ({'cross' if is_cross else 'isolated'})"
            )

            result = self.exchange.update_leverage(leverage, coin, is_cross)

            return {
                "success": True,
                "leverage_result": result,
                "leverage_update": {
                    "coin": coin,
                    "leverage": leverage,
                    "is_cross": is_cross,
                },
            }
        except Exception as e:
            self.logger.error(f"Failed to update leverage: {e}")
            return {"success": False, "error": str(e)}

    def transfer_spot_perp(
        self,
        amount: float,
        to_perp: bool = True,
    ) -> Dict[str, Any]:
        self._require_exchange()

        try:
            direction = "spot to perp" if to_perp else "perp to spot"
            self.logger.info(f"Transferring {amount} {direction}")

            result = self.exchange.usd_class_transfer(amount, to_perp)

            return {
                "success": True,
                "transfer_result": result,
                "transfer_details": {
                    "amount": amount,
                    "direction": "spot_to_perp" if to_perp else "perp_to_spot",
                },
            }
        except Exception as e:
            self.logger.error(f"Failed to transfer: {e}")
            return {"success": False, "error": str(e)}


_client: Optional[HyperliquidClient] = None


def get_client(
    private_key: Optional[str] = None,
    account_address: Optional[str] = None,
    testnet: bool = False,
) -> HyperliquidClient:
    global _client

    if private_key or account_address:
        return HyperliquidClient(
            private_key=private_key,
            account_address=account_address,
            testnet=testnet,
        )

    if _client is None:
        _client = HyperliquidClient(testnet=testnet)

    return _client


def reset_client():
    global _client
    _client = None
