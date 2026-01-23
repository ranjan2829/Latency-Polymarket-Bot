# Hyperliquid Agno Toolkit

A comprehensive Python toolkit for AI agents to interact with Hyperliquid Exchange. Provides 41 tools across 7 categories for trading, account management, and market data access.

## Features

- **41 Tools** organized into 7 categories
- **Pre-built Agents** for trading, market analysis, and account monitoring
- **Agno Compatible** - works with the Agno AI agent framework
- **Full Trading Support** - orders, positions, TP/SL, leverage
- **Risk Management** - position sizing, liquidation calculation
- **Read-Only Mode** - safe market analysis without trading risk

## Installation

```bash
# Install dependencies
pip install hyperliquid-python-sdk eth-account agno openai python-dotenv
```

## Quick Start

### Using the Toolkit with Agno

```python
from agno.agent import Agent
from agno.models.openai import OpenAIChat
from hyperliquid_agno import HyperliquidExchangeTools

agent = Agent(
    model=OpenAIChat(id="gpt-4o"),
    tools=[HyperliquidExchangeTools()],
    markdown=True
)

agent.print_response("What's the current BTC price and my positions?", stream=True)
```

### Using Pre-built Agents

```python
from hyperliquid_agno import create_trading_agent, create_market_agent

# Full trading agent (all 41 tools)
trader = create_trading_agent(model="gpt-4o")
trader.print_response("Open a $100 BTC long with 10x leverage", stream=True)

# Read-only market agent (safe, no trading)
analyst = create_market_agent()
analyst.print_response("Compare funding rates for top coins", stream=True)
```

### Direct Tool Usage

```python
from hyperliquid_agno import get_mid_price, calculate_token_amount

# Get BTC price
print(get_mid_price("BTC"))

# Calculate how many tokens $100 buys
print(calculate_token_amount("ETH", 100))
```

## Configuration

Set environment variables:

```bash
export HYPERLIQUID_PRIVATE_KEY="0x..."    # Required for trading
export HYPERLIQUID_ACCOUNT_ADDRESS="0x..."  # Optional
export HYPERLIQUID_TESTNET="false"          # Optional, default false
export OPENAI_API_KEY="sk-..."              # Required for agents
```

Or use a `.env` file.

## Tool Categories

### Account Tools (7)
| Tool | Description |
|------|-------------|
| `get_account_balance` | Balance and margin info |
| `get_open_positions` | All positions with PnL |
| `get_open_orders` | Active pending orders |
| `get_trade_history` | Historical fills |
| `get_account_summary` | Complete overview |
| `get_account_value` | Quick value check |
| `get_position_by_coin` | Position for specific coin |

### Market Tools (7)
| Tool | Description |
|------|-------------|
| `get_market_data` | Price, bid/ask, leverage info |
| `get_orderbook` | Order book depth |
| `get_all_markets` | List all assets |
| `get_asset_info` | Trading parameters |
| `get_mid_price` | Quick price check |
| `get_all_prices` | All asset prices |
| `get_best_bid_ask` | Top of book |

### Order Tools (8)
| Tool | Description |
|------|-------------|
| `place_limit_order` | Limit order |
| `place_market_order` | Market order (IOC) |
| `open_position` | Market open position |
| `close_position` | Market close all |
| `cancel_order` | Cancel by ID |
| `cancel_order_by_client_id` | Cancel by client ID |
| `cancel_all_orders` | Cancel all |
| `place_bracket_order` | Entry + TP + SL |

### Position Tools (7)
| Tool | Description |
|------|-------------|
| `set_take_profit` | Set TP on position |
| `set_stop_loss` | Set SL on position |
| `set_take_profit_stop_loss` | Set both (OCO) |
| `update_leverage` | Change leverage |
| `transfer_to_perp` | USDC to perp |
| `transfer_to_spot` | USDC to spot |
| `close_position_partial` | Partial close |

### Trading History Tools (4)
| Tool | Description |
|------|-------------|
| `get_recent_trades` | Recent fills |
| `get_trades_by_coin` | Trades for coin |
| `get_liquidation_history` | Liquidations |
| `get_trading_summary` | Activity summary |

### Funding Tools (3)
| Tool | Description |
|------|-------------|
| `get_funding_history` | Historical rates |
| `get_current_funding` | Current rate |
| `get_funding_comparison` | Compare rates |

### Utility Tools (5)
| Tool | Description |
|------|-------------|
| `calculate_token_amount` | $ to tokens |
| `calculate_position_size` | Risk-based sizing |
| `get_network_status` | API status |
| `calculate_liquidation_price` | Estimate liq |
| `calculate_pnl` | Calculate P&L |

## Pre-built Agents

| Agent | Tools | Use Case |
|-------|-------|----------|
| `create_trading_agent()` | All 41 | Full trading |
| `create_market_agent()` | 26 (read-only) | Market analysis |
| `create_account_agent()` | 33 (no new orders) | Position monitoring |
| `create_custom_agent()` | Configurable | Custom needs |

## Selective Tool Loading

```python
from hyperliquid_agno import HyperliquidExchangeTools

# Only market data (no trading)
tools = HyperliquidExchangeTools(
    include_orders=False,
    include_positions=False
)

# Only account monitoring
tools = HyperliquidExchangeTools(
    include_markets=False,
    include_orders=False,
    include_positions=False
)
```

## Important Notes

### Size is in Tokens, Not Dollars

All order sizes are in **tokens**, not USD:

```python
# WRONG - this would try to buy 100 BTC!
place_market_order("BTC", "buy", 100)

# CORRECT - first convert dollars to tokens
result = calculate_token_amount("BTC", 100)  # $100 worth
token_amount = json.loads(result)["token_amount"]
place_market_order("BTC", "buy", token_amount)
```

### Private Key Security

- Never commit private keys
- Use environment variables or secure config
- Test on testnet first (`HYPERLIQUID_TESTNET=true`)

### OCO Orders

- `place_bracket_order` - For NEW positions with TP/SL
- `set_take_profit_stop_loss` - For EXISTING positions

## Examples

See `examples/hyperliquid_agent_example.py` for complete examples.

## License

MIT
