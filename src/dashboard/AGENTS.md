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
- New profiles start with unassigned physical inputs. Only `profile_next` cycles through profiles. Normalization removes retired `profile:ID` shortcuts, including in trashed profiles and folders.
- `layout_format` (`domain/format.rs`): 1 (field absent) keeps keys 1–10 of the first home page twice, the layout slot and a profile key `assignments["btn:0–9"]` over it; 2 keeps only the layout, whose slots then also take actions (`volume_up`, `page:4`, `profile_next`) on any page and in folders. Only a brand-new config (no profiles, no legacy fields) starts at 2; nothing else ever writes the field except the migration, and `ConfigFile::write` refuses a format newer than this build. The token gains `.f{format}`: a page loaded before the migration gets 409 `format_changed`, and a format-2 save without `profile_id` and `base_token` gets 409 `refresh_required`; `btn:0–9` in a format-2 save is a field error.
- `GET /api/deck/migration` plans the move (`domain/migration.rs`: move, same, none, none_over, both, hold per covered slot, items and trash). `POST` with `{basis, resolutions}` builds the result on a copy, checks it (`verify`, and that no profile that saved before stops saving), backs up the raw file to `<config>.backups/` (dir 0700, file 0600, create-new, unique name) and then writes; a refused plan writes nothing and makes no backup, a failed backup stops before the write. A migrated config answers 409 `already_migrated`.
- Deleting a profile empties layout slots and deleted folders (`folder_trash`) that switch to it, and turns off or empties references to it in every profile, trashed ones included, so a later profile reusing the id is never picked up; the delete plan lists layout slots as `in_layout`. Restoring a profile empties its references to profiles deleted meanwhile.
- In format 2 a layout `page:N` must name a screen (`Rules::valid_page`); a key 1–10 holding an unknown screen is held by the migration (`invalid_page`). Key 11–14 and input assignments keep their old, looser check.
- A value that would be held where the user cannot fix it first is a `drop` case instead: in a **trashed** profile, and any key written back into a format-2 config (hidden from editors, unused by the deck). The preview shows it, the move removes it, the slot keeps its item, the backup keeps the value. In format 1, holds in active profiles still block the move. A config newer than format 2 plans nothing and refuses the move (`format_newer`).
- Format 2 can still carry keys 1–10 an older OpenDeck wrote back (`format::leftovers`). The deck ignores them, `/api/deck` hides them from profiles and reports `layout_leftovers`, a save keeps them as stored (unchanged values pass, changed ones are field errors), and the migration endpoints plan and apply only those keys; `already_migrated` means format 2 with none left.
- `Screen::clear` hides the previous screen and icons when it is no longer valid.
- Profile mutations reconcile the active view; real assignment changes can emit their own live notification.
- When modifying response shape or status, check the HTTP integration tests as well as the facade test.

## ANTI-PATTERNS
- Do not let file or HTTP adapters become a second owner of editable live config.
- Application code can depend only on itself and domain; keep runtime types, HTTP types, direct I/O, and crates other than `std`/`serde_json` out.
- Do not flatten response distinctions between reading a missing profile and failed profile commands without updating the public contract.

## CHECK
From the root: `cargo test --locked --test architecture --test dashboard_http`.
