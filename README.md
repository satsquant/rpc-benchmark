# Solana RPC Endpoint Benchmark

Benchmarks 10 (customizable) requests across QuickNode, Helius, and Whistle RPC endpoints with 10 req/s rate limiting (using the free versions of Helius and Quicknode).

## Quick Start

1. **Setup API keys**
```bash
# Edit .env with your actual Quicknode URL and Helius API keys
```

2. **Run**
```bash
cargo run --release
```

## Configuration

Edit `.env`:
```bash
QUICKNODE_RPC_URL=your_qn_url_here
HELIUS_API_KEY=your_key_here
```

Get API keys:
- QuickNode: https://www.quicknode.com/
- Helius: https://www.helius.dev/
- No API key needed for WHISTLE: https://whistle.ninja/

## Output

The tool provides for each endpoint:
- Success rate
- Latency statistics (avg, min, max, P50, P95, P99)
- Comparison summary showing best performers

## Customization

Edit `src/main.rs`:
```rust
let num_requests = 10;  // Total requests per endpoint
let rate_limit = 10.0;     // Requests per second
method: "getBlockHeight"   // RPC method to test
```

## Notes

- 10 second timeout per request
- Tests run sequentially (one endpoint at a time)
