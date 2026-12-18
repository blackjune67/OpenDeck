# External service integrations

## OVERVIEW
Owns external machine and market data, and the Claude Code status-line connection (score 8: integration boundary).

## WHERE TO LOOK
| Change | Location |
|---|---|
| Local/SSH machines, volumes, Mole collection and action | `machines.rs` |
| Machines/Device Detail presentation | `machines.rs`: `render`, `detail` |
| Market views, fetching, and Stocks tiles | `../features/market/catalog.rs`, `market/mod.rs`, `../presentation/market.rs` |
| SSH connection, failure reasons, host trust, one-time key install | `ssh.rs` |
| Status-line input, cache age and pass-through | `claude_statusline/mod.rs` |
| Status-line setup, restoration, and renamed binary handling | `claude_statusline/connection.rs` |
| Intent execution and worker deduplication | `../runtime/executor.rs` |
| Wide-key GIF conversion, the profile media folder | `wide_gif/mod.rs`, `wide_gif/store.rs`; limits in `../features/wide_gif/` |

## CONVENTIONS
- Follow [docs/public/architecture.md](../../docs/public/architecture.md) for new integration modules. Keep the shared industry cache in `market/cache.rs`. The web worker and deck collectors share one `Market` instance through `Live`. Never hold a lock during a network call.
- Machine summary, detail collection, dry-run preview, and actual cleanup are different paths; test the one you changed.
- Market view indices are stable across `VIEWS`, feeds, cached data, and `--snapshot 6 --view`. Only `Settings::views` changes with the user’s preferred order.
- Machine inventory starts at `configured`; `collect` also accepts a device selector for narrower refreshes.
- Usage rendering consumes the cache through `../features/usage/providers/claude.rs`, not through the setup handler.
- Preserve an existing Claude status-line command when connecting; the pass-through path is also a CLI mode.
- Every SSH call first runs the command OpenDeck always used; only after `Permission denied`, and only if `~/.ssh/opendeck_ed25519` exists, it retries with `-i` and `IdentitiesOnly=yes` and remembers per host in memory which worked. Never add `-i`, `UserKnownHostsFile` or `accept-new` to the first attempt.
- `ssh::trust` appends one line it builds from a fresh scan to `~/.ssh/known_hosts`, only for the fingerprint the person saw and only when `ssh-keygen -F` finds no key for that host (hashed lines included). It never edits or removes lines.
- The key install password reaches ssh only through `SSH_ASKPASS` (this binary, `OPENDECK_ASKPASS` = a socket path in a 0700 folder, same-user peers, one read, 25 s). Never put it in arguments, environment, files, logs or answers; wipe it after use.
- `follow_rename` handles the same-folder binary rename; it is invoked from normal startup, not snapshot mode.

## ANTI-PATTERNS
- Do not accept a command or path from HTTP callers of the Claude connection handler.
- Do not treat a Mole preview as authority to run an actual cleanup.
- Do not require live SSH, market data, or personal Claude settings for a rendering regression.

## CHECK
Use fixtures for snapshot regressions and `cargo test --locked integrations` for module tests.
