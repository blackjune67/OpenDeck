# PROJECT KNOWLEDGE BASE

- **Generated:** 2026-12-17
- **Commit:** `8fee694`
- **Branch:** `develop`

## OVERVIEW
OpenDeck turns an Ulanzi D200/D200X into a macOS status board and launcher. The Rust binary drives the USB device and serves an embedded React dashboard for status, profiles, and settings.

## ARCHITECTURE
Read [docs/public/architecture.md](docs/public/architecture.md) before planning, implementing or reviewing structural changes. Also read the nested `AGENTS.md` files along each affected path.

- Use `name.rs` for a leaf and `name/mod.rs` for a new module with child files. Preserve the caller's Rust module path when splitting a file.
- Keep pure rules, external I/O, state transitions and rendering separate. Plans should show the target tree, responsibility of each module, dependency direction and verification steps.
- Keep shared rules in this repository. Local plans under `docs/` are ignored by Git and may be absent in another checkout.

## STRUCTURE
```text
OpenDeck/
├── src/           # Single Rust binary; start at main.rs
├── dashboard_ui/  # Dashboard source plus browser-side tests
├── dashboard_dist/ # Tracked build output embedded by Rust
├── tests/         # Rust subprocess, HTTP and architecture contracts
└── assets/        # Bundled deck font
```

## WHERE TO LOOK
| Task | Location | Notes |
|---|---|---|
| Trace app startup or a deck-side change | `src/AGENTS.md` | CLI, state, native execution, rendering |
| Change an API response or settings rule | `src/dashboard/AGENTS.md` | API, domain, adapters, persistence |
| Change browser behavior or layout | `dashboard_ui/src/AGENTS.md` | Pages, editor rules, styles |
| Build or test dashboard sources | `dashboard_ui/AGENTS.md` | Dev proxy, import rules, embed contract |
| Change public CLI behavior | `src/cli.rs`, `tests/cli.rs` | Test the binary and its output |
| Change shipped config examples | `config.example.json`, `README.md`, `README.en.md` | Match runtime defaults and user-facing instructions |

## CODE MAP
Reference centrality unmeasured; entry points and imports mapped from source syntax.

| Symbol | Type | Location | Refs | Role |
|---|---|---|---|---|
| `main_result` | function | `src/main.rs` | — | Select help, status-line, snapshot or live mode |
| `App` | struct | `src/app/state.rs` | — | Own active config and deck state |
| `run` | function | `src/runtime/event_loop.rs` | — | Assemble and drive the live device loop |
| `Dashboard::api` | method | `src/dashboard/mod.rs` | — | Handle runtime-bound web requests |
| `router` | module-local value | `dashboard_ui/src/app/main.jsx` | — | Compose the status, settings, and profiles routes |

## FEATURE WORKFLOW
- Before starting a new feature, fetch the latest `origin/develop` and create a dedicated branch and Git worktree for that feature. Use a different base if the user specifies one.
- Make and test feature changes in that worktree. Before integration, check for new upstream commits and verify the combined changes. If a dashboard bundle conflicts, merge the sources and regenerate the tracked bundle.

## CONVENTIONS
- Rust owns the live config; the browser edits drafts and submits changes through the local API.
- A UI source change must be rebuilt into the tracked bundle before rebuilding the distributed binary. The embed contract uses `index.html`, `assets/index.js`, and `assets/index.css`.
- Accept deckless development: the dashboard can run without USB, and snapshots exercise rendering outside the live runtime.

## ANTI-PATTERNS (THIS PROJECT)
- Do not add a Node or Python runtime dependency to serve the installed dashboard.
- Do not commit personal `config.json` or use it as a regression fixture; it can contain machine and integration settings.
- Do not seek faster UI updates by bypassing the runtime's ownership of device and profile state.

## UNIQUE STYLES
- The deck and browser have separate localization paths; check which surface owns a changed string.
- D200X adds physical buttons and knobs, not a different set of display slots. Verify both capability branches for input changes.

## COMMANDS
```sh
cargo test --locked
(cd dashboard_ui && npm ci && npm test)
(cd dashboard_ui && npm run build)  # after dashboard changes
cargo build --locked --release
./target/release/opendeck --config config.example.json --snapshot 6 --view macro
```

## NOTES
- The dashboard defaults to `127.0.0.1:8765`; `dashboard_web` enablement and port are startup settings.
- For live testing, point `--config` at a scratch copy: the dashboard persists changes to the selected file. Quit Ulanzi Studio before attaching a deck.
- If building with an explicit Apple Silicon target, use `target/aarch64-apple-darwin/release/opendeck` instead of `target/release/opendeck`.
