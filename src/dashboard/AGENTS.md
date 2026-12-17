# Rust dashboard facade

## OVERVIEW
Connects web requests and dashboard use cases to the live deck state (score 8: layered server boundary).

## WHERE TO LOOK
| Change | Location |
|---|---|
| Runtime-facing API, config revision, screen projection | `mod.rs`: `Dashboard`, `Screen` |
| Settings fields and defaults | `schema.json`, `domain/settings.rs` |
| Persistence transaction and its result | `application/service.rs`, `application/ports.rs` |
| Transport, file replacement, app lookup | `adapters/AGENTS.md` |
| Profile and layout rules | `domain/AGENTS.md` |
| Dashboard regressions | `tests.rs`, `../../tests/dashboard_http.rs` |

## CONVENTIONS
- `Dashboard::api` applies successful settings or profile results to the live `App`; its boolean result is a runtime reload signal, not a general success flag.
- Application use cases work on a config copy and return changed state only after the store accepts it. An unchanged profile switch is a no-op.
- Keep the UI-visible config revision separate from the completed screen revision and per-key icon revisions.
- `view` (live state, SSE `state`, `/api/deck/screen`) is the deck's place: profile, page, folder path, layout page and `view_id`. `App::sync_view` mints a new `view_id` only when the place, connection, active profile or shown layout changes; a completed screen carries the view its frame was built for. Both are `null` while disconnected.
- A screen icon request with `?rev=` that no longer matches the key answers 409 instead of another screen's picture.
- `profiles.base_tokens` (in `/api/deck` answers only, never stored) is each profile's save base: a digest of its content without `name`, plus the process session and a per-id generation kept in memory. `PUT /api/deck/assignments` with `base_token` refuses a stale base with 409 `profile_changed`, `profile_trashed`, `profile_deleted`, or `profile_replaced` (deleted and created again under the same id) before writing. Switching profiles, brightness, renames and other profiles' edits keep it; after a restart only content is compared. A request without `base_token` saves as before.
- `Screen::clear` hides the previous screen and icons when it is no longer valid.
- Profile mutations reconcile the active view; real assignment changes can emit their own live notification.
- When modifying response shape or status, check the HTTP integration tests as well as the facade test.

## ANTI-PATTERNS
- Do not let file or HTTP adapters become a second owner of editable live config.
- Application code can depend only on itself and domain; keep runtime types, HTTP types, direct I/O, and crates other than `std`/`serde_json` out.
- Do not flatten response distinctions between reading a missing profile and failed profile commands without updating the public contract.

## CHECK
From the root: `cargo test --locked --test architecture --test dashboard_http`.
