MAINNET_URL = "https://api.hyperliquid.xyz"
TESTNET_URL = "https://api.hyperliquid-testnet.xyz"
BASE_URL = MAINNET_URL

TIMEOUT = 30

ORDER_TYPES = {
    "LIMIT_GTC": {"limit": {"tif": "Gtc"}},
    "LIMIT_IOC": {"limit": {"tif": "Ioc"}},
    "LIMIT_ALO": {"limit": {"tif": "Alo"}},
}

TRIGGER_TYPES = {
    "TAKE_PROFIT": "tp",
    "STOP_LOSS": "sl",
}

OCO_GROUPING = {
    "NORMAL_TPSL": "normalTpsl",
    "POSITION_TPSL": "positionTpsl",
    "NA": "na",
}

SIDE_BUY = "buy"
SIDE_SELL = "sell"
SIDES = [SIDE_BUY, SIDE_SELL]

RESOLUTIONS = [
    "1m",
    "5m",
    "15m",
    "1h",
    "4h",
    "1d",
]

MARGIN_CROSS = "cross"
MARGIN_ISOLATED = "isolated"

DEFAULT_SLIPPAGE = 0.001
DEFAULT_ORDERBOOK_DEPTH = 20
DEFAULT_TRADE_HISTORY_DAYS = 7
DEFAULT_FUNDING_HISTORY_DAYS = 7

MIN_LEVERAGE = 1
MAX_LEVERAGE = 100

CLOID_LENGTH = 32

ENV_PRIVATE_KEY = "HYPERLIQUID_PRIVATE_KEY"
ENV_ACCOUNT_ADDRESS = "HYPERLIQUID_ACCOUNT_ADDRESS"
ENV_TESTNET = "HYPERLIQUID_TESTNET"

LOG_FORMAT = "%(asctime)s - %(name)s - %(levelname)s - %(message)s"
