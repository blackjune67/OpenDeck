# Dashboard domain rules

## OVERVIEW
Owns pure config transformations and validation for profile, layout, navigation, and settings (score 8: independent rule boundary).

## WHERE TO LOOK
| Change | Location |
|---|---|
| Cross-system facts injected into rules | `mod.rs`: `Rules`; assembly in `../mod.rs` |
| Legacy config normalization, profile limits and lifecycle | `profile.rs` |
| Home pages, folder trash, assignment validity | `layout.rs` |
| Reachable folder exits | `navigation.rs` |
| Schema snapshots, validation and patches | `settings.rs`, `../schema.json` |
| Domain failures | `error.rs`; HTTP translation is in `../adapters/http/reply.rs` |

## CONVENTIONS
- Model capabilities are explicit inputs to rules that validate assignment slots.
- `Rules` provides action metadata, home shortcuts, app-key validity, and related facts owned outside this directory.
- Validating the stored app key does not require that the app be installed now.
- Check `../../../dashboard_ui/src/domain/navigation.js` when editing folder reachability; the editor provides its own early feedback.
- Treat normalizing older persisted configs separately from validating a fresh edit.
- `MAX_ACTIVE` and `MAX_TRASH` are separate profile limits; folder trash rules live in `layout.rs`.

## ANTI-PATTERNS
- Do not import runtime modules, OS APIs, clocks, or HTTP here. Only domain files, `std` and `serde_json` are allowed; no I/O or printing.
- Do not duplicate the native action catalog as domain constants.
- Do not turn a `DomainError` into a response code inside the rules.

## CHECK
Check both `cargo test --locked --test architecture` and `cargo test --locked dashboard` from the root.
