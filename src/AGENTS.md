# Rust application

## OVERVIEW
The binary assembles deck navigation, device output, native services, and the local dashboard (score 11: central Rust source tree).

## STRUCTURE
```text
src/
├── app/           # Deck state transitions and intents
├── dashboard/     # Web-facing rules and runtime facade
├── deck/          # Device graphics and transfer
├── features/     # Usage and market models, catalogs and rules
├── integrations/ # External data and Claude status-line setup
├── presentation/ # Page layout, tiles, clocks, overlays
├── runtime/      # Device loop and side-effect execution
└── system/       # Native apps, controls, and screen output
```

## WHERE TO LOOK
| Change | Location |
|---|---|
| Mode selection, CLI error precedence | `main.rs`, `cli.rs` |
| Reading user configuration | `config.rs` |
| Device-free render path | `snapshot.rs`; invocation tests in `../tests/cli.rs` |
| Tile rendering and HID transport | `deck.rs`, `deck/graphics.rs`, `deck/transfer.rs` |
| Rendered page composition | `presentation/layout.rs`, `presentation/keys.rs`, `presentation/overlay.rs`, `presentation/clock.rs` |
| Native deck strings | `locale.rs`, `translations.json` (not the dashboard dictionaries) |

## CONVENTIONS
- Follow [the shared architecture rules](../docs/public/architecture.md). When adding a child file to a leaf module, move `name.rs` to `name/mod.rs` and keep the existing parent declaration. See `integrations/claude_statusline/`.
- Keep related tests beside small units or in the module's `tests.rs` behind `#[cfg(test)]`. Use root `tests/` for public contracts.
- Keep snapshot and status-line mode selection ahead of live-runtime startup.
- Trace device changes across `app` (intent), `runtime` (execution), and `system` or `deck` (I/O).
- Device-only integration tests belong with `hardware_tests.rs`; the attached-device test is ignored by default.

## ANTI-PATTERNS
- Do not use a real USB deck to exercise a change covered by snapshots or state tests.
- Do not assume a browser translation change also updates the text rendered onto physical keys.
