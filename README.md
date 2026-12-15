# OpenDeck

A Rust port of [agentdeck](https://github.com/blackjune67/agentdeck) for Apple Silicon Macs and the Ulanzi D200.

It ports six features of the Python agentdeck (branch `ooo/orch_19f21adc4a25`):
LLM limits, agent status, worktrees, machines and device detail, the stock
heatmap, and dashboard controls. It reads `config.json` from the current
directory (copy `config.example.json` to start), the same format agentdeck uses. Stop the Python dashboard and quit Ulanzi Studio before
opening the USB device.

```sh
cargo build --locked --release --target aarch64-apple-darwin
target/aarch64-apple-darwin/release/agentdeck
```

Pass `--config PATH` to select another configuration. The binary needs macOS and
a D200 connected over USB. D200X knobs and physical buttons use the reference
wire mapping, with overrides from `d200x_wire`. An ambiguous USB product name
can be resolved with `"device_model": "D200X"`.

| Dashboard page | Controls and data |
| --- | --- |
| 1 · Summary and 2 · Limits | Claude's statusline snapshot, Codex live limits and log fallback, and the agy SSH collector or CLI. Summary shows the recommendation, the next reset, and weekly pace. |
| 3 · Agent status | Reads the existing hook records. Press a project to focus its local session. Press repeatedly within 30 seconds to cycle its sessions. The wide tile opens worktrees. |
| 4 · Machines | Local and SSH resource probes, external volumes, and Mole health where configured. Press a machine to open device detail. |
| 6 · Stocks | Uses Naver's stock data when `market.enabled` is true. Tap the center button to change the view or any quote position to open a Chrome tab for HeatTab. |
| 16 · Worktrees | Uses `studio.host` and `studio.worktree_globs`. Hold a tile to open it in Herdr. Tap twice to remove an eligible worktree or send a cleanup request to its lead. |
| 17 · Device detail | CPU, memory, disk, health, and Mole cleanup. Hold the same cleanup button twice within ten seconds to run it. |

Hold the center button to cycle deck brightness through 20, 50, 80, and 100.
Action bindings come from the active profile and `input_actions`. Display
assignments in older `input_actions` configurations work with no profile
migration step. Screen and volume controls use the native macOS key path with
Accessibility permission and the CoreAudio and DisplayServices path without
it. Media actions route through the system's Now Playing session when
Accessibility is unavailable.

To inspect button text and wide-tile contents without USB, use
`--snapshot PAGE`. For example, the following reads live Naver data and
prints the six-view dashboard's macro page as JSON.

```sh
target/aarch64-apple-darwin/release/agentdeck --snapshot 6 --view macro
cargo test --locked
```

`tests/reference_parity.py` compares the Rust snapshots with the Python
renderers. It must sit at `rust/tests/` inside an agentdeck checkout with the
Python dependencies installed:

```sh
python rust/tests/reference_parity.py rust/target/release/agentdeck
```
