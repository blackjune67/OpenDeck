# OpenDeck

A Rust port of [agentdeck](https://github.com/blackjune67/agentdeck) for Apple Silicon Macs and the Ulanzi D200.

It ports four features of the Python agentdeck (branch `ooo/orch_19f21adc4a25`):
LLM limits, machines and device detail, the stock heatmap, and dashboard
controls. Agent status and worktrees were removed; they are handled outside
OpenDeck. It reads `config.json` from the current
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
| 1 · Summary | Compare Claude Code, Codex and Agy usage and weekly pace. Tap a service or its pace tile to open Limits. |
| 2 · Limits | The selected column is highlighted. The wide display shows its 5-hour and weekly balances and resets. Tap another column to switch services. Back, Previous or Up returns to Summary when opened from there. |
| 4 · Machines | Local and SSH resource probes, external volumes, and Mole health where configured. Press a machine to open device detail. |
| 6 · Stocks | Uses Naver's stock data when `market.enabled` is true. Tap the center button to change the view or any quote position to open a Chrome tab for HeatTab. |
| 17 · Device detail | CPU, memory, disk, health, and Mole cleanup. Hold the same cleanup button twice within ten seconds to run it. |

Hold the default center button to cycle deck brightness through 20, 50, 80, and 100.

In **Profiles & inputs → Keys, buttons & knobs**, select wide key 14 and leave
its action on **Page default**. Pick a clock face and save the profile. While
the clock is visible, hold the key for at least 0.8 seconds and release to
go up one level. Stocks, limit details, machine details and notifications
keep their own displays. An explicit key assignment takes priority.

Clock faces animate at up to three frames per second. The profile editor
loops a short sample for each face and shows still previews when the
browser requests reduced motion. The device follows the Mac's local time.

The default home leaves the second slot free. Existing Limits shortcuts and
`page:2` bindings still open the full comparison grid directly.
Summary reserves one column per service, up to five. The fourth column
replaces the recommendation, and the fifth replaces the next reset and
refresh time. Previous and Next cycle Summary, Machines and Stocks.
Saved `agents` home slots and `page:3` or `page:16` bindings from older
configs stay in the file but do nothing; the dashboard labels such a slot as
retired so it can be cleared. OpenDeck no longer reads `agent_source`,
`hooks` or `studio`, and leaves them in `config.json` as they are.
Each profile owns its screen, physical button and knob bindings. On first
startup, OpenDeck imports legacy physical bindings into existing profiles.
If there are no profiles, it creates A with the legacy display bindings.
Screen and volume controls use the native macOS key path with
Accessibility permission, which also shows the macOS volume and brightness
overlay. Without it they use the CoreAudio and DisplayServices path, which
changes the level without the overlay; the first such change prints a warning
and opens the macOS permission request. A process started from a terminal is
judged by that terminal app, so allow the terminal (or the app that starts
agentdeck) in System Settings > Privacy & Security > Accessibility, then
restart agentdeck. Media actions route through the system's Now Playing
session when Accessibility is unavailable.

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

### Connect Claude Code usage on each Mac

1. Put OpenDeck in its permanent location. Run Claude Code in a trusted
   terminal workspace and sign in with a subscription that reports plan limits.
2. Open **Settings → Integrations → Usage → Claude Code → Connect** in the
   local dashboard. Confirm once. This updates Claude Code's user settings
   immediately, independently of the dashboard's Save button.
3. Get a response in Claude Code. The integration card shows the last receipt
   time and the remaining percentages. Summary and Limits pick them up on the
   next refresh (normally within 30 seconds).

The [Claude Code status line](https://code.claude.com/docs/en/statusline)
provides the usage data after the first response. Web or Desktop activity
alone cannot update the snapshot. If the card keeps waiting, check that
Claude Code reports subscription limits and that project or managed settings
have not overridden the user status line. A missing window is marked unavailable.
OpenDeck ignores a window after its reset and hides snapshots older than one hour.

OpenDeck uses the running binary's absolute path. It backs up the original
`statusLine` in `~/.claude/.opendeck-statusline.json` and forwards the same
input to your existing command. Without a custom command, it shows the
directory, Git branch, model and context usage. The helper saves only usage
percentages, reset times and receipt time in `~/.cache/d200/claude_status.json`
using an atomic replacement with mode `0600`. For a custom profile, start both
programs with the same absolute `CLAUDE_CONFIG_DIR`. Settings and backup then
live there and the cache is `.opendeck-usage.json` in that directory.

Choose **Disconnect** before uninstalling to restore the previous status
line and clear the backup and cache. If you move OpenDeck, disconnect and
reconnect from the new location. OpenDeck leaves manually configured
`--claude-statusline` commands and externally modified status lines alone.

### Codex usage

Open **Settings → Integrations → Usage → Codex** to check the remaining
5-hour and weekly allowances and the last update time. Collection is on by
default. Choose **Disconnect** and confirm to stop Codex lookups and
remove Codex from Summary and Limits. This keeps you signed in to Codex.
Both **Connect** and **Disconnect** apply immediately after confirmation
and leave other unsaved settings alone.

OpenDeck uses the existing Codex sign-in on this Mac. When a live lookup
is unavailable, the card labels the most recent local Codex session record
and shows its timestamp. Expired windows are hidden. The card refreshes
every 30 seconds and shares a short-lived in-memory result with the deck.

### Agy usage

Run `agy` to sign in, then choose **Settings → Integrations → Usage → Agy →
Connect**. Leave the SSH host blank to use the Antigravity CLI on this Mac.
To use a remote installation, enter its SSH host instead. Disconnect and
reconnect to change hosts. Disconnecting leaves the CLI signed in.

OpenDeck uses [`agy usage --json`](https://antigravity.google/docs/cli/commands/usage/)
on CLI 1.5.22 and later, with the older `/usage` command for supported
earlier versions. On remote hosts it first checks the existing collector
cache. Each window shows the lowest remaining percentage among active
model groups. Missing windows stay unavailable. The deck and dashboard
share the result for 25 seconds.

### Editing folders and shortcuts

Open **Profiles & inputs** (프로필 및 입력). On the first run with an older
configuration, only the active profile inherits the shared home. Other
profiles keep their key assignments. New profiles start with a blank home.
Duplicate a profile to copy its layout and controls independently. The
**Home screen** tab arranges shortcuts, apps and folders; the **Keys, buttons
& knobs** tab sets fixed actions that override a home shortcut.

- Choose **Quick setup** to add 개발, 미디어, 모니터링 or 주식. Review the
  proposed home page and slot before saving. For 미디어, pick an installed
  app to go with the three playback controls. Monitoring includes network
  receive and transmit rates.
- Select an empty slot to add a built-in action, a Mac app or a folder.
  Folders can be nested two levels below Home. Names are unique per profile.
  The app picker saves the app path and icon. Pick the app again if it moves.
- Drag a key onto a folder or breadcrumb to move it. Use the destination
  selector to move or duplicate it across pages. Add a page manually if the
  destination is full. Deleted folders stay in the profile's folder trash
  until you empty it. Restoring needs a free slot in the original parent.
- Assign Previous, Next, Home or Up to screen keys or D200X controls.
  Up returns to the parent or the folder that opened a feature. Home returns
  to the first home page. Each folder page needs a reachable exit.
- Choose **Save / Apply** to commit the draft. The device loads the latest
  saved layout on reconnect. Run `npm test` in `dashboard_ui` to check the
  editor and `cargo test --locked` at the repository root to check the backend.

### Known limitations

- OpenDeck saves `screensaver_min`, `screensaver_scene`, `aquarium_fish`,
  `sound.enabled`, `sound.volume`, `flow.enabled`, and `higgsfield.enabled`
  without runtime effect.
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
