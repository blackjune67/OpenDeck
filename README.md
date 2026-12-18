# OpenDeck

**English** | [한국어](README.ko.md)

> Inspired by [AgentDeck](https://github.com/blackjune67/agentdeck). OpenDeck began as its Rust port.

OpenDeck turns an Ulanzi **D200** or **D200X** stream deck into a status board and launcher for your Mac. Its keys show AI coding usage, machine health, stocks and a clock. You arrange keys, profiles and settings in a local web dashboard.

- **AI usage at a glance**: remaining 5-hour and weekly allowances for Claude Code, Codex and Agy, with weekly pace.
- **Machines**: CPU, memory, disk and external volumes for this Mac and SSH hosts, plus Mole cleanup.
- **Stocks**: a Korean market heatmap and portfolio from Naver data.
- **Launcher**: Mac apps, built-in actions and nested folders on the home pages. You can keep up to five profiles.
- **D200X controls**: assign actions to the two physical buttons and three knobs. The D200 has keys only, so the dashboard shows only keys for it.
- **Wide clock key**: animated clock faces, chosen per profile.
- **Web dashboard**: live deck preview, profile editor and settings at `http://127.0.0.1:8765`. It has auto, dark and light themes, in Korean and English.

## Requirements

- A Mac with Apple Silicon
- An Ulanzi D200 or D200X connected over USB. The dashboard also works without a device.
- [Rust](https://rustup.rs) (stable) to build. You need Node.js only to change the dashboard source.

## Quick start

```sh
git clone https://github.com/blackjune67/OpenDeck.git
cd OpenDeck
cp config.example.json config.json
cargo build --locked --release
./target/release/opendeck
```

Then open [http://127.0.0.1:8765](http://127.0.0.1:8765).

- **Quit Ulanzi Studio first.** Only one app can drive the deck at a time. A file lock also keeps a second OpenDeck from writing to the same device.
- OpenDeck reads `config.json` from the current directory. Use `--config PATH` to pick another file. Changes saved in the dashboard are written back to that file.
- If you build with `--target aarch64-apple-darwin`, the binary is at `target/aarch64-apple-darwin/release/opendeck` instead. Run the binary from the same build you just made.

### Permissions

Brightness and volume keys work best with **Accessibility** permission, which also shows the macOS overlay. If you start OpenDeck from a terminal, allow that terminal in **System Settings → Privacy & Security → Accessibility**, then restart OpenDeck. Without the permission, brightness and volume still change, but the overlay does not appear.

## Using the deck

| Page | What it shows |
| --- | --- |
| Home | Your shortcuts, apps and folders (slots 1–10), plus profile keys 11–14 |
| Summary | Claude Code, Codex and Agy usage side by side, with weekly pace |
| Limits | 5-hour and weekly balances and reset times for one service |
| Machines | Local and SSH machines, external volumes, Mole health |
| Stocks | Market heatmap and portfolio |
| Device detail | CPU, memory, disk and Mole cleanup for one machine |

- In **Profiles & inputs**, you can browse the active profile’s pages and folders. The dashboard follows the next screen change on the deck. Unsaved edits keep the editor in place until you save or discard them.
- Summary, Limits, Machines, Device detail and Stocks each control all 14 display keys. In **Profiles & inputs**, choose **Edit Home** to change Home keys without leaving the current screen on the deck. D200X physical buttons and knobs keep their profile actions on every screen.
- Any of slots 1–10, on any Home page or in a folder, can hold an action such as volume, brightness or a page. A config from an older OpenDeck keeps working as before; **Profiles & inputs** offers to move its key actions into the layout once, after a preview, and first copies the config file to a `.backups` folder next to it.

  > **After the move, do not run an older OpenDeck on the same config.** An older version does not know the new layout: actions moved into Home slots would not work or show correctly there. To go back to an older version, quit OpenDeck, copy the backup (`<config>.backups/<name>-before-layout-format-2-<time>.json`, for example `config.json.backups/config-before-layout-format-2-20261218-030120.358775.json`) over the config file, then start the older version. If an older version did save keys 1–10 again, nothing is lost: the deck ignores them and **Profiles & inputs** offers to move them, with a new backup.
- By default, Previous and Next keep you on the current Summary, Machines or Stocks screen. To move directly between them, turn on **Settings → Device → Switch screens with Previous and Next** and save. Home and folder paging work either way.
- Hold the center key to cycle brightness through 20, 50, 80 and 100.
- On Stocks, tap the wide key to cycle through the same six views as the center key.
- When the wide key (14) shows the clock or stock indices, hold it for 0.8 seconds and release to go up one level.
- Folder clocks animate on the deck. Animation pauses for 350 ms after a screen change and while you hold the wide key. The dashboard clock updates once a minute. If a partial write fails, the deck also uses minute updates until it reconnects.

`warning: slow HID` means your Mac is taking longer than expected to send data to the deck. OpenDeck slows the clock animation from 15 to 5 to 1 fps and pauses it during severe delays. When you navigate, OpenDeck sends the new screen ahead of routine connection checks once the current transfer succeeds. If a write fails, it checks the connection first. If warnings persist, try connecting the deck directly to your Mac without a USB hub.

## Web dashboard

| Screen | Use it to |
| --- | --- |
| Status | See whether the deck is connected and what it shows right now. On a D200X, the buttons and knobs appear with their actions. |
| Profiles & inputs | Arrange home pages, apps and folders, and assign keys, buttons and knobs per profile. **Quick setup** adds ready-made sets. Deleted profiles go to a trash. |
| Settings | Device, dashboard, machines, stocks and integrations |

The server listens only on `127.0.0.1`. To turn it off, set `dashboard_web.enabled` to `false`. To use another port, change `dashboard_web.port`. OpenDeck reads both at startup.

### Integrations

Open **Settings → Integrations**.

- **Claude Code**: choose **Connect** once. OpenDeck adds itself to Claude Code's status line and keeps your existing status line command. Usage appears after your next Claude Code response. Before uninstalling, choose **Disconnect** to restore the original setting.
- **Codex**: on by default. It uses the Codex sign-in already on this Mac.
- **Agy**: run `agy` to sign in, then choose **Connect**. Leave the SSH host blank to use this Mac, or enter a host to read a remote install.

## Development

```sh
# Rebuild the dashboard after editing dashboard_ui/ (output goes to dashboard_dist/)
cd dashboard_ui && npm ci && npm run build && cd ..

# Rebuild the binary, which embeds dashboard_dist/
cargo build --locked --release

# Tests
cargo test --locked
(cd dashboard_ui && npm test)
```

- The binary embeds `dashboard_dist/`, so running the dashboard needs neither Node nor Python. Keep the bundle names `assets/index.js` and `assets/index.css`.
- `./target/release/opendeck --snapshot PAGE` prints a page as JSON without a device, for example `--snapshot 6 --view macro`.

## License

MIT. The D200 protocol work is based on [redphx/strmdck](https://github.com/redphx/strmdck) and [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200). See [NOTICE](NOTICE).
