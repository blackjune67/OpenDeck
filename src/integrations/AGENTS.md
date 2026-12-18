# External service integrations

## OVERVIEW
Owns external machine and market data, and the Claude Code status-line connection (score 8: integration boundary).

## WHERE TO LOOK
| Change | Location |
|---|---|
| Local/SSH machines, volumes, Mole collection and action | `machines.rs` |
| Machines/Device Detail presentation | `machines.rs`: `render`, `detail` |
| Market views, fetching, and Stocks tiles | `market.rs`: `VIEWS`, `Market::refresh`, `render` |
| Status-line input, cache age and pass-through | `claude_statusline/mod.rs` |
| Status-line setup, restoration, and renamed binary handling | `claude_statusline/connection.rs` |
| Intent execution and worker deduplication | `../runtime/executor.rs` |

## CONVENTIONS
- Follow [ARCHITECTURE.md](../../ARCHITECTURE.md) for new integration modules. When splitting `market.rs`, move the entry to `market/mod.rs`, keep provider I/O, parsing and caching here, and move pure rules to `features/market/` and deck rendering to `presentation/market.rs`.
- Machine summary, detail collection, dry-run preview, and actual cleanup are different paths; test the one you changed.
- Market view indices connect `VIEWS`, layout rendering, and `--snapshot 6 --view`; review the CLI when reordering them.
- Machine inventory starts at `configured`; `collect` also accepts a device selector for narrower refreshes.
- Usage rendering consumes the cache through `../features/usage/providers/claude.rs`, not through the setup handler.
- Preserve an existing Claude status-line command when connecting; the pass-through path is also a CLI mode.
- `follow_rename` handles the same-folder binary rename; it is invoked from normal startup, not snapshot mode.

## ANTI-PATTERNS
- Do not accept a command or path from HTTP callers of the Claude connection handler.
- Do not treat a Mole preview as authority to run an actual cleanup.
- Do not require live SSH, market data, or personal Claude settings for a rendering regression.

## CHECK
Use fixtures for snapshot regressions and `cargo test --locked integrations` for module tests.
