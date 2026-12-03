# Default task: run the full quality gate
default: check

# Format code
fmt:
    cargo fmt --all

# Check formatting without modifying files
fmt-check:
    cargo fmt --all -- --check

# Run Clippy with all warnings treated as errors
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Run tests with cargo-nextest (falls back to cargo test if nextest unavailable)
test:
    if command -v cargo-nextest >/dev/null 2>&1; then cargo nextest run --workspace; else cargo test --workspace; fi

# Check insta snapshots without modifying them
snapshots:
    cargo insta test --workspace --check

# Audit dependencies for licenses, advisories, and unused crates
audit:
    cargo deny check
    cargo machete

# Full local & CI quality bar
check: fmt-check lint test audit

# Build release binary and install locally to ~/.cargo/bin/stratify
install:
    cargo install --path crates/stratify-cli --locked

# Smoke-test the stdio MCP server end-to-end
mcp-smoke:
    cargo build --bin stratify
    printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"smoke","version":"0.1.0"}}}\n{"jsonrpc":"2.0","method":"notifications/initialized"}\n{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}\n{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"calculate_meld3","arguments":{"variant":"with_albumin","age":54,"age_at_registration":54,"sex":"female","bilirubin":{"value":41.05,"unit":"umol/L"},"inr":1.6,"creatinine":{"value":159.12,"unit":"umol/L"},"sodium":{"value":131.0,"unit":"mmol/L"},"albumin":{"value":28.0,"unit":"g/L"},"dialysis":false,"anticoagulated":false}}}\n' | ./target/debug/stratify mcp

# Run zero-dependency core performance benchmarks
bench:
    cargo bench -p stratify-core --bench perf
