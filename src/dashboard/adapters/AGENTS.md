# Dashboard adapters

## OVERVIEW
Owns the HTTP boundary, disk persistence, and installed-app lookup (score 8: distinct I/O boundary).

## WHERE TO LOOK
| Change | Location |
|---|---|
| Request classification, JSON body policy, command mapping | `http/router.rs` |
| Listener, static files, live events, dispatch callback | `http/server.rs` |
| HTTP error/byte/JSON responses | `http/reply.rs` |
| Persistent writes and outside edit detection | `config_file.rs` |
| Adapter for OS app discovery | `app_catalog.rs` |
| Wide-key GIF upload and profile media folders | `http/media.rs`, `media.rs` |
| Browser consumption of events | `../../../dashboard_ui/src/shared/live/live.jsx` |

## CONVENTIONS
- `web_route` classifies before body parsing; `api_route` then chooses a web-thread handler or runtime dispatch; `endpoint` maps runtime requests.
- `/api/machines/{check,trust,install-key}` run on the request's own thread (one at a time, 409 `busy`), never through the runtime queue; the raw body is zeroed after parsing because it may hold a password.
- Status, SSE, and app lookups need not wait on the device loop. Keep expensive app lookup off the loop.
- Unknown paths in selected API prefixes still pass through body checks and runtime routing. Do not silently send API misses through the single-page fallback.
- `/api/media/wide-gif/<id>` runs on the request's own thread, one conversion at a time (an upload answers 409 `busy`, a read waits). It is the one raw-body write: the GIF itself, up to 10 MB, never JSON. It checks every limit while converting, saves only a file that passes, and bumps that profile's count in `MediaFiles` so the runtime reloads only that GIF.
- `confirm_trash_full` reads the last nonempty query value; only `1` or `true` confirm.
- Config replacement is atomic, preserves existing permissions and writes a trailing newline. Change detection uses modification time and size.
- `ConfigFile::changed` records a changed file signature even if parsing fails; the same broken edit is not retried every poll.

## ANTI-PATTERNS
- Do not bind the local dashboard server to a non-loopback address.
- Do not route writes around the body policy; `DELETE /api/settings` has a specific no-body exception.
- Do not collapse `state`, `screen`, and `assignments` events into one signal without accounting for their different subscribers.

## CHECK
Exercise wire behavior from the repository root with `cargo test --locked --test dashboard_http`.
