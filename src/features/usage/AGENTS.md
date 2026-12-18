# Usage providers and rendering

## OVERVIEW
Converts Claude, Codex, and Agy inputs into a common deck usage model (score 8: distinct provider boundary).

## WHERE TO LOOK
| Change | Location |
|---|---|
| Provider IDs, normalized limits and service model | `model.rs` |
| Pacing, forecast, recommendation, reset logic | `calculation.rs` |
| Summary and Limits tiles | `render.rs` |
| Provider registration, config keys, fetch and status flows | `service.rs` |
| Raw data formats and source-specific expiry | `providers/{claude,codex,agy}.rs` |
| Test providers and fixtures | `fake.rs`, `tests.rs`; `service.rs::fixtures` for snapshots |
| Claude status-line ingestion | `../../integrations/claude_statusline/mod.rs` |

## CONVENTIONS
- Normalize units at the provider boundary. `Limit.remaining` is a fraction; `providers::used` reads upstream percent used.
- Calculations take the current time as input; keep time-dependent arithmetic testable with fixed inputs.
- Keep provider identity (`ProviderId`) separate from the display name.
- For a new config-dependent source, check both the service registration and `CONFIG_KEYS`; web status routes are separate.
- Check fixture-backed snapshots as well as parsing tests when a change affects what appears on the deck.

## ANTI-PATTERNS
- Don't parse provider CLI/response formats in the renderer or runtime.
- Don't force one provider's source expiry rules on all providers.
- Don't use a real provider account as the test fixture.

## CHECK
Run `cargo test --locked features::usage` from the root.
