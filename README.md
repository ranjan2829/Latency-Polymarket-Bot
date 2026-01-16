# 🚀 Latency Polymarket Bot

A high-performance Rust bot that monitors 15-minute BTC prediction markets on Polymarket via WebSocket, detecting arbitrage opportunities when odds sum to less than 100%.

## Features

- **Real-time WebSocket monitoring** - Ultra-low latency price updates
- **Arbitrage detection** - Logs 🔥 when combined odds < 100%
- **Auto-reconnection** - Resilient WebSocket connection handling
- **Clean logging** - Timestamped, formatted output

## Quick Start

```bash
# Clone the repository
git clone https://github.com/yourusername/latency-polymarket-bot.git
cd latency-polymarket-bot

# Build the project
cargo build --release

# Run the bot
cargo run --release
```

## Output Example

```
14:32:15.123 | 🚀 Latency Polymarket Bot starting...
14:32:15.456 | 🔍 Finding 15-min BTC market...
14:32:16.789 | ✅ Found market: btc-15min-up-down
14:32:16.790 | 📊 Market: btc-15min-up-down
14:32:16.790 |    UP: 52.3% | DOWN: 47.2%
14:32:16.891 | 🔌 Connecting to Polymarket WebSocket...
14:32:17.012 | ✅ WebSocket connected
14:32:17.013 | 📡 Subscribed to 2 tokens
14:32:17.014 | 👀 Watching odds... (Ctrl+C to stop)
14:32:17.234 |    UP:  52.3¢ (   15000) | DOWN:  47.2¢ (   12000) | SUM:  99.5%
14:32:18.567 | 🔥 UP:  51.8¢ (   18000) | DOWN:  47.0¢ (   14000) | SUM:  98.8% | PROFIT: 1.2% | SIZE:   14000
```

## How It Works

1. **Market Discovery** - Searches Polymarket's Gamma API for active 15-minute BTC markets
2. **Token Identification** - Extracts CLOB token IDs for UP and DOWN outcomes
3. **WebSocket Subscription** - Subscribes to real-time order book updates
4. **Opportunity Detection** - Continuously monitors if `UP_odds + DOWN_odds < 100%`

## Architecture

```
src/
├── main.rs                    # Application entry point & monitoring logic
└── clients/
    ├── mod.rs                 # Module exports
    ├── polymarket.rs          # REST API client for market discovery
    └── polymarket_ws.rs       # WebSocket client for real-time updates
```

## Dependencies

| Crate | Purpose |
|-------|---------|
| `tokio` | Async runtime |
| `tokio-tungstenite` | WebSocket client |
| `reqwest` | HTTP client |
| `serde` | JSON serialization |
| `tracing` | Structured logging |
| `anyhow` | Error handling |

## Configuration

Create a `.env` file (optional):

```bash
cp .env.example .env
```

Currently the bot only requires read access to public Polymarket APIs.

## Building for Production

```bash
# Optimized release build with LTO
cargo build --release

# The binary will be at ./target/release/latency-polymarket-bot
```

## License

MIT

## Disclaimer

This software is for educational purposes only. Trading on prediction markets carries risk. Always do your own research and never trade more than you can afford to lose.
