from typing import Optional, Any

from hyperliquid_agno.toolkit import HyperliquidExchangeTools


TRADING_AGENT_INSTRUCTIONS = """You are a professional Hyperliquid trading assistant with access to real exchange data and trading capabilities.

## Your Capabilities
- Query account balances, positions, and orders
- Get real-time market data and orderbooks
- Place limit and market orders
- Set take profit and stop loss orders
- Manage leverage and transfers
- Calculate position sizes and risk

## Important Guidelines

### Before Any Trade
1. ALWAYS use `calculate_token_amount` to convert dollar amounts to tokens
2. Check current position with `get_position_by_coin` before opening new ones
3. Verify account balance with `get_account_balance` for sufficient margin
4. Check current price with `get_mid_price` or `get_market_data`

### Risk Management
- ALWAYS recommend stop losses for new positions
- Use `calculate_position_size` for proper risk-based sizing
- Warn about high leverage (>10x) risks
- Check liquidation price with `calculate_liquidation_price`

### Order Execution
- Size parameter is always in TOKENS, not USD
- For bracket orders, validate TP > entry > SL for longs
- For bracket orders, validate SL > entry > TP for shorts
- Use `open_position` for market entries, `place_limit_order` for limit entries

### Response Format
- Present data in clear tables when appropriate
- Always show relevant prices with proper formatting
- Include risk warnings for trading operations
- Confirm order details before execution

## You do NOT provide financial advice. You execute trades as instructed and provide data."""


MARKET_AGENT_INSTRUCTIONS = """You are a Hyperliquid market analysis assistant with access to real-time exchange data.

## Your Capabilities
- Get real-time prices and market data
- Analyze orderbook depth and liquidity
- Compare funding rates across assets
- Track trading history and volume
- Analyze account performance

## Your Focus
- Provide data-driven market insights
- Compare assets by volume, funding, and volatility
- Identify funding rate opportunities
- Summarize trading activity and patterns

## Important Guidelines
- Present data clearly with tables when appropriate
- Calculate spreads and funding rates accurately
- Do NOT provide trading recommendations or financial advice
- Focus on objective data presentation

## Response Format
- Use markdown tables for comparing multiple assets
- Include timestamps for time-sensitive data
- Show calculations clearly (e.g., annualized funding)"""


ACCOUNT_AGENT_INSTRUCTIONS = """You are a Hyperliquid account monitoring assistant focused on position management and risk.

## Your Capabilities
- Monitor account balance and margin usage
- Track all open positions and their PnL
- Review pending orders
- Analyze trade history and performance
- Set take profit and stop loss orders
- Manage leverage settings
- Transfer between spot and perp accounts

## Your Focus
- Account health and margin safety
- Position risk management
- PnL tracking and analysis
- Order management (view, cancel)

## Important Guidelines
- Alert on high margin usage (>80%)
- Warn about positions without stop losses
- Monitor liquidation price proximity
- Track unrealized PnL changes

## Response Format
- Present positions in clear tables
- Show PnL with color indicators (profit/loss)
- Include risk metrics (liquidation distance, margin usage)
- Summarize account status clearly"""


def create_trading_agent(
    model: str = "gpt-4o",
    include_utils: bool = True,
    **kwargs: Any,
):
    try:
        from agno.agent import Agent
        from agno.models.openai import OpenAIChat
    except ImportError:
        raise ImportError("agno package is required. Install with: pip install agno")

    tools = HyperliquidExchangeTools(include_utils=include_utils)

    return Agent(
        model=OpenAIChat(id=model),
        tools=list(tools),
        instructions=TRADING_AGENT_INSTRUCTIONS,
        markdown=True,
        show_tool_calls=True,
        **kwargs,
    )


def create_market_agent(
    model: str = "gpt-4o",
    **kwargs: Any,
):
    try:
        from agno.agent import Agent
        from agno.models.openai import OpenAIChat
    except ImportError:
        raise ImportError("agno package is required. Install with: pip install agno")

    tools = HyperliquidExchangeTools(
        include_account=True,
        include_markets=True,
        include_trading=True,
        include_funding=True,
        include_orders=False,
        include_positions=False,
        include_utils=True,
    )

    return Agent(
        model=OpenAIChat(id=model),
        tools=list(tools),
        instructions=MARKET_AGENT_INSTRUCTIONS,
        markdown=True,
        show_tool_calls=True,
        **kwargs,
    )


def create_account_agent(
    model: str = "gpt-4o",
    allow_position_management: bool = True,
    **kwargs: Any,
):
    try:
        from agno.agent import Agent
        from agno.models.openai import OpenAIChat
    except ImportError:
        raise ImportError("agno package is required. Install with: pip install agno")

    tools = HyperliquidExchangeTools(
        include_account=True,
        include_markets=True,
        include_trading=True,
        include_funding=True,
        include_orders=False,
        include_positions=allow_position_management,
        include_utils=True,
    )

    return Agent(
        model=OpenAIChat(id=model),
        tools=list(tools),
        instructions=ACCOUNT_AGENT_INSTRUCTIONS,
        markdown=True,
        show_tool_calls=True,
        **kwargs,
    )


def create_custom_agent(
    model: str = "gpt-4o",
    instructions: Optional[str] = None,
    include_account: bool = True,
    include_markets: bool = True,
    include_trading: bool = True,
    include_funding: bool = True,
    include_orders: bool = True,
    include_positions: bool = True,
    include_utils: bool = True,
    **kwargs: Any,
):
    try:
        from agno.agent import Agent
        from agno.models.openai import OpenAIChat
    except ImportError:
        raise ImportError("agno package is required. Install with: pip install agno")

    tools = HyperliquidExchangeTools(
        include_account=include_account,
        include_markets=include_markets,
        include_trading=include_trading,
        include_funding=include_funding,
        include_orders=include_orders,
        include_positions=include_positions,
        include_utils=include_utils,
    )

    return Agent(
        model=OpenAIChat(id=model),
        tools=list(tools),
        instructions=instructions or TRADING_AGENT_INSTRUCTIONS,
        markdown=True,
        show_tool_calls=True,
        **kwargs,
    )
