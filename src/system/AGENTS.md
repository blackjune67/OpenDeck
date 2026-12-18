# Native system services

## OVERVIEW
Owns OS-facing application lookup, native controls, and deck frame output (score 8: distinct native I/O boundary).

## WHERE TO LOOK
| Change | Location |
|---|---|
| App discovery/grouping, app key and icon handling, launch | `apps.rs` |
| Product/model selection and HID event decoding | `controls.rs`: `model_info`, `decode` |
| Action IDs, capabilities, and display labels | `controls.rs`: `ACTIONS`, `action_spec`, `action_tile` |
| Volume, brightness, and media job execution | `controls.rs`: `System`, `Job` |
| Render submission, clock animation, completed frames | `screen.rs`: `Output`, `Frame`, `Sent` |
| Wide-key GIF playback and its size-aware pacing | `screen/gif.rs` |
| Low-level transfer and packet behavior | `../deck.rs`, `../deck/transfer.rs` |
| Device-free page composition | `../presentation/layout.rs`, `../snapshot.rs` |

## CONVENTIONS
- Check model capability and input direction when adding an action: decoded presses and rotations are not interchangeable.
- The action catalog feeds backend validation and dashboard presentation; keep stable identifiers separate from localized labels.
- App-key format validity, current installation, picker listing, and launch success are separate checks.
- The completed screen path carries the original tile description and icon data alongside the transfer result.
- Verify overlay behavior separately from a change to the underlying volume/brightness action.

## ANTI-PATTERNS
- Don't test a native app/device action against personal state when pure decoding or tile tests suffice.
- Don't add a parallel copy of `ACTIONS` in the dashboard domain.
- Don't publish an in-progress frame as the deck's current screen.

## CHECK
Run `cargo test --locked system` for native module tests; use the hardware test only with an attached, exclusively accessible deck.
