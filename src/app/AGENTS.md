# Deck state and navigation

## OVERVIEW
Owns active deck state and translates input and worker updates into state changes and follow-up work (score 8: distinct state-machine boundary).

## WHERE TO LOOK
| Change | Location |
|---|---|
| Active config, navigation state, transient UI state | `state.rs` |
| Physical/display bindings, press timing, action dispatch | `input.rs` |
| Home and folder paths, page stepping, restored position | `navigation.rs` |
| Numeric page IDs and conversions | `page.rs` |
| Effect and feed vocabulary | `intent.rs` |
| Background result reduction | `update.rs` |
| Pure state and input regressions | `tests.rs` |

## CONVENTIONS
- `App::handle` produces `Intent`s; the runtime executes them. `App::receive` applies an `Update` and returns any `Followup`s.
- Compare `display_binding` and actual press handling when changing a key: the rendered affordance and executed action should agree.
- `reconcile_view` compares the previous config with the current one; use it when reasoning about a saved profile/layout change.
- Look at both `step_page` and shared folder-exit rules when modifying navigation, not just the key labels.
- `set_extra_inputs` represents the current deck capabilities; don't treat the D200 as having the D200X controls.

## ANTI-PATTERNS
- Don't execute external commands or perform device writes while deriving an intent.
- Don't treat a profile layout position or folder path as durable across arbitrary config edits.
- Don't reuse a retired Home item as a new action ID without considering legacy migration.

## CHECK
Run `cargo test --locked app::tests` from the repository root.
