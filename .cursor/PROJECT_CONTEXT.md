# npc-society-daemon — Project Context

## Purpose
Runs on the Minecraft server host machine (sidecar process). Owns:
- fast/slow autonomy loops
- skill engine (Voyager-inspired, production-safe)
- memory: episodic + vector + KG (beliefs/relationships/rumors)
- ASR/TTS on CPU worker pools
- calls OUR LLM Gateway (not Groq directly)

## Non-negotiables
- No customer Groq key. Always call gateway with X-Server-Id + X-Server-License.
- Autonomy is cheap by design:
  - fast loop: no LLM
  - slow loop: rare commit-point LLM (GPT-OSS 20B via gateway)
  - dialogue: Llama 8B via gateway
  - optional 70B: disabled by default, rare skill compilation only
- Never block gRPC receive loop.
- Strict budgets: calls/min, tokens/day, concurrency caps.
- Degrade gracefully (templates + fewer NPC updates) if gateway says rate limit / exhausted allowance.

## Major modules
- grpc_server/session: plugin<->daemon bidirectional stream
- gateway_client: OpenAI-compatible calls to our gateway + metering headers
- autonomy:
  - active set selection (player bubble)
  - fast loop (drives/emotion/reflex + skill stepper)
  - slow loop (goal selection + commit decisions)
- skills:
  - load skillpacks (DSL)
  - execute/verify/fallback
- memory:
  - SQLite WAL: episodic, beliefs, relationships, rumors, mining logs
  - vector embeddings (CPU)
  - context packer (strict size limits for LLM)
- speech:
  - VAD
  - ASR worker pool
  - TTS worker pool (Piper/Kokoro CPU)
- mining:
  - deterministic mining planner using primitives + verification
  - assumes block breaking allowed only in resource world by default

## NOT in scope here
- Paper/Bukkit APIs
- direct world manipulation (daemon only issues ActionDirectives)
