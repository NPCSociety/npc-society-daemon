# NPC Society Daemon

The Rust daemon that powers NPC Society. Handles autonomy, memory, and communication with the Paper plugin via gRPC.

## Current Status

This is the initial implementation with:
- ✅ gRPC server with bidirectional streaming
- ✅ Per-connection session state
- ✅ TOML configuration loading
- ✅ Structured logging with tracing
- ✅ Basic message handling (ChatObservation → SpeakDirective)

Not yet implemented:
- ❌ Groq LLM integration
- ❌ ASR/TTS pipelines
- ❌ Memory (SQLite + vector + knowledge graph)
- ❌ Autonomy loops
- ❌ Skill execution

## Prerequisites

- Rust 1.75 or higher
- protoc (Protocol Buffers compiler)
- The `npc-society-protocol` repo must be adjacent to this repo

## Building

```bash
# From the npc-society-daemon directory
cargo build --release
```

## Configuration

Configuration is loaded from `config/default.toml`:

```toml
[server]
port = 50051
host = "0.0.0.0"

[logging]
level = "info"
```

Environment variables can override config:
```bash
NPC_SOCIETY_SERVER__PORT=50052 cargo run
NPC_SOCIETY_LOGGING__LEVEL=debug cargo run
```

## Running

```bash
# Development
cargo run

# Production
./target/release/npc-society-daemon
```

On startup you should see:
```
INFO npc_society_daemon: /health - daemon starting version=0.1.0 port=50051 host=0.0.0.0
INFO npc_society_daemon: gRPC server listening address=0.0.0.0:50051
```

## Testing Connection

Use the example Java client from `npc-society-protocol`:
```bash
cd ../npc-society-protocol/examples/java
./gradlew run
```

Or use `grpcurl`:
```bash
# List services
grpcurl -plaintext localhost:50051 list

# (Note: bidirectional streaming requires a proper client)
```

## Architecture

```
┌──────────────────────────────────────────┐
│              main.rs                      │
│  - Config loading                         │
│  - Tracing initialization                 │
│  - Server startup                         │
└──────────────────┬───────────────────────┘
                   │
┌──────────────────▼───────────────────────┐
│              server.rs                    │
│  - NpcSocietyService implementation       │
│  - Connect() bidirectional stream         │
│  - Message dispatch                       │
└──────────────────┬───────────────────────┘
                   │
┌──────────────────▼───────────────────────┐
│              session.rs                   │
│  - Per-connection state                   │
│  - NPC/player snapshot tracking           │
│  - Outgoing message queue                 │
└──────────────────────────────────────────┘
```

## Message Flow

1. Plugin connects via `Connect()` RPC
2. Plugin sends `Hello` handshake
3. Plugin streams `WorldTick` at 5-20Hz
4. Plugin sends `ChatObservation` when players chat
5. Daemon responds with `SpeakDirective` (currently hardcoded to debug_npc)
6. Plugin sends `ActionResult` after executing directives

## Logging

Uses `tracing` for structured logging. Set log level via config or environment:

```bash
# Via environment
RUST_LOG=debug cargo run

# Or via config
[logging]
level = "debug"
```

Log levels:
- `error` - Errors only
- `warn` - Warnings and errors
- `info` - Connection events, important state changes
- `debug` - Message details, state updates
- `trace` - Everything including raw data

