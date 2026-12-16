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

Pass `--config PATH` to select another configuration. The binary runs on macOS.
To use the physical controls, connect a D200 or D200X over USB. D200X knobs and
physical buttons use the reference wire mapping, with overrides from
`d200x_wire`. An ambiguous USB product name can be resolved with
`"device_model": "D200X"`.

OpenDeck reads buttons and writes the display through separate HID handles.
One worker sends all display, brightness and clock commands. Rapid navigation
can skip intermediate pages. The dashboard's live page follows input, while
the key preview shows the last successfully transmitted screen. A successful
write does not confirm that the device has finished drawing it.

Run one instance per device. OpenDeck uses a local file lock to prevent
concurrent writes from other OpenDeck instances. Quit other controller apps
before testing. To cycle 301 screens on a connected device, stop the app and
run `cargo test --locked --release --bin agentdeck sustained_page_writes -- --ignored --nocapture`.
The test ends on Home and reports slow transfers and write errors.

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
assignments in older `input_actions` configurations migrate automatically to
profile A. Screen and volume controls use the native macOS key path with
Accessibility permission and the CoreAudio and DisplayServices path without
it. Media actions route through the system's Now Playing session when
Accessibility is unavailable.

## Local web dashboard

With `agentdeck` running, open [http://127.0.0.1:8765](http://127.0.0.1:8765).
The binary embeds the prebuilt React files in `dashboard_dist/`, so running
the dashboard requires neither Python nor Node. The source is in
`dashboard_ui/`; after editing it, run `npm ci && npm run build` there and
rebuild the binary (the bundle names `assets/index.js` and `assets/index.css`
are fixed because the binary includes them). The server listens
only on IPv4 loopback. Set `dashboard_web.enabled` to `false` to disable it,
or set `dashboard_web.port` to use another port. These options are read at
startup. If the listener fails to start, OpenDeck logs a warning and
continues running the deck.

Changes saved in the dashboard are written to the configuration file selected
by `--config` (default `config.json`). Use the Deck screen to edit assignments,
switch profiles, and see the current key images. Without USB hardware, the
dashboard still lets you edit settings and profiles. The live state shows the
deck as disconnected and the current screen is empty until a device connects.

### Known limitations

- OpenDeck saves `screensaver_min`, `screensaver_scene`, `aquarium_fish`,
  `sound.enabled`, `sound.volume`, `agent_source`, `studio.tower_main_tab`,
  `flow.enabled`, and `higgsfield.enabled` without runtime effect.
- `log_level` controls input diagnostics through `DEBUG`. The other levels
  do not filter OpenDeck's console output. `parcels.enabled` affects the page
  count label only. USB selectors (`device.vid`, `device.pid`, and
  `device.interface`) apply the next time OpenDeck opens the device.
- Live events report `scene: null` and `saver_active: false`. The dashboard
  can save page assignments for the Python app's extra pages. OpenDeck can
  open only the pages listed above and the home screen.
- The dashboard shows the PNGs generated by OpenDeck's renderer, so the key
  images can differ from the Python app's images.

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
