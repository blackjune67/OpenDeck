# Dashboard UI workspace

## OVERVIEW
Browser dashboard source, build, and UI test tooling (score 10: self-contained JavaScript workspace).

## WHERE TO LOOK
| Change | Location |
|---|---|
| Page composition, editor rules, styles | `src/AGENTS.md` |
| Vite base, development proxy, output names | `vite.config.js` |
| Writing changed bundle files | `build.mjs` |
| Build and artifact regression | `tests/build.test.mjs` |
| Layer test and rule definitions | `tests/architecture.test.mjs`, `tests/architecture.rules.mjs` |
| Node test entry point | `package.json` |
| Rust-side artifact embedding | `../src/dashboard/adapters/http/server.rs` |

## CONVENTIONS
- Run commands from `dashboard_ui/`. `npm run dev` proxies `/api` to a running local OpenDeck server on port 8765.
- The production entry is `index.html`; Vite uses a relative base and inlines the dashboard webfonts.
- Keep `build.mjs` byte-comparing outputs so rebuilding identical bytes does not rewrite tracked files.
- Focus a test with `node --test tests/<name>.test.mjs`; `npm test` uses the repository's serial test command.
- On import-rule changes, read the fixture assertions as well as the rules themselves; they detect rules that stopped matching.

## ANTI-PATTERNS
- Don't hand-edit `../dashboard_dist/` to fix a source issue.
- Don't add a runtime static asset without supporting it in the Rust embed/serve path.
- Don't expect a Vite preview alone to exercise the Rust API or completed hardware frames.

## CHECK
Run `npm test` and, for UI source changes, `npm run build` before building the Rust binary.
