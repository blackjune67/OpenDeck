# OpenDeck

**English** | [한국어](README.ko.md)

OpenDeck turns your **Ulanzi D200 or D200X** into a Mac launcher and status display. Open a folder of work apps, check how much Claude Code or Codex usage you have left, or glance at your Mac’s CPU load without switching windows. You can set up the entire layout in the OpenDeck settings window before plugging in a deck.

> A big thank-you to [@jakeparkcolde](https://github.com/jakeparkcolde) for creating [AgentDeck](https://github.com/jakeparkcolde/agentdeck). OpenDeck began as a Rust port of AgentDeck.

## Installation

OpenDeck supports **Apple Silicon Macs running macOS 26 or 27**. Quit Ulanzi Studio and any running copy of OpenDeck. Choose one installation method. Both use the same community DMG, which has not been notarized by Apple.

### DMG

1. Download the DMG and `SHA256SUMS` from the same [GitHub release](https://github.com/blackjune67/OpenDeck/releases). Run `grep 'arm64[.]dmg$' SHA256SUMS | shasum -a 256 -c -` in the download directory to check the file.
2. Open the DMG, drag **OpenDeck** to **Applications** and eject the disk image.
3. To update manually, choose **Quit OpenDeck** from the menu bar and replace the app from a new DMG.

### Homebrew

Available after the first public release. With [Homebrew](https://brew.sh/) installed, add the [project tap](https://github.com/blackjune67/homebrew-tap), review the Cask and trust just OpenDeck. If switching from a DMG, quit OpenDeck and move the existing app out of Applications first. Leave the settings directory in place.

```sh
brew tap blackjune67/tap
brew trust --cask blackjune67/tap/opendeck
brew install --cask opendeck
```

To update from the terminal, quit OpenDeck and run the following commands. Homebrew verifies the DMG checksum.

```sh
brew update
brew upgrade --cask opendeck
```

Remove the app with `brew uninstall --cask opendeck`. Your settings are preserved.

### Automatic updates

Both DMG and Homebrew installs support **Check for Updates…** in the menu bar. In **Settings → General → App updates**, enable **Automatically check for updates** for daily checks. Enable **Automatically download and install** to apply verified updates when OpenDeck quits. Closing the settings window keeps the app running. Use **Quit OpenDeck** in the menu bar.

If the installed version has no update menu, install the new version manually once. Checks may fail until the first public release supplies the update feed.

### First launch

Open **OpenDeck** from Applications once. If macOS blocks the launch because it cannot verify the developer, check the source and proceed only if you trust the download. Go to **System Settings → Privacy & Security → Security → Open Anyway**. Confirm that the app is OpenDeck. Do not override malware or damaged-file alerts. [Apple’s guide to opening apps safely](https://support.apple.com/en-us/102445)

On a fresh installation, OpenDeck explains the optional permission for macOS volume and brightness overlays. Choose **Request access** to ask macOS. System Settings opens automatically if access is still missing. Choose **Not now** to skip this step. You can revisit this under **Settings → Device → macOS control permission**.

Closing the settings window leaves the deck running. Choose **Settings…** from the menu bar grid icon to reopen it.

The app uses `~/Library/Application Support/OpenDeck/config.json`. It starts with default settings and never imports the CLI file automatically. To reuse a CLI layout, quit both versions, back up the app’s config, then copy your CLI config into that folder as `config.json`. If Claude Code is linked to the CLI, disconnect it there before switching and reconnect it from the installed app.

Continue with [your first app key](#2-save-your-first-app-key). To build a disk image yourself, see [Build a DMG](#build-a-dmg).

## Quick start

### 1. Run from source and test in a browser

You’ll need an Apple Silicon Mac, Git and [stable Rust](https://rustup.rs). The dashboard is bundled with OpenDeck. You only need Node.js if you change the dashboard source.

You can leave the deck unplugged. If it’s already connected, quit **Ulanzi Studio** first. Quit the installed app before running the following commands. These commands build the `develop` branch described in this guide.

```sh
git clone --branch develop https://github.com/blackjune67/OpenDeck.git
cd OpenDeck
cp -n config.example.json config.json
cargo build --locked --release
./target/release/opendeck
```

Keep the terminal open and visit [http://127.0.0.1:8765](http://127.0.0.1:8765). **Status** shows whether a deck is connected. You can continue even if it says **Disconnected**.

OpenDeck saves your changes to `config.json` in the current directory. The example includes sample SSH hosts and stocks. Replace or remove them in **Settings** to match your setup. To stop OpenDeck, press `Ctrl+C`. To start it again, run `./target/release/opendeck` from the same directory.

### 2. Save your first app key

1. Open **Profiles & inputs** and select an empty Home slot from 1 to 10. The starter profile (**기본프로필**) puts Summary, Machines and Stocks in slots 1–3. Slot 4 is the first empty slot.
2. Choose **Pick installed app**, then select an app you use often.
3. Click **Save / Apply**. Switch to another screen and back to check that the app is still in that slot.

The active profile syncs when you connect the deck. Press that key to launch the app.

### 3. Check usage for one AI service

Go to **Settings → Integrations → Usage**. Pick a service you already use. If its switch is off, turn it on and confirm with **Connect**. The change takes effect immediately.

| Service | How to get the first reading |
| --- | --- |
| Claude Code | Run Claude Code in a terminal on this Mac. After connecting, send a prompt and wait for the next response. The web and desktop apps alone do not update this reading. |
| Codex | Sign in to Codex on this Mac and use it once. OpenDeck enables Codex by default and can read recent session records if the live lookup fails. |
| Agy | Sign in with `agy`. When connecting, leave the SSH host blank for this Mac or enter the host where you run Agy. |

Check **5h remaining**, **Weekly remaining** and **Last updated** in the service row. If a value is **Unavailable**, check the message in that row. A missing reading does not mean you’ve used up your allowance.

**Claude Code users** — OpenDeck backs up your status line command and keeps it running. Before uninstalling OpenDeck, turn off the Claude Code switch and confirm **Disconnect** to restore the original command.

## Connect and use the deck

Quit Ulanzi Studio, connect the D200 or D200X over USB and check **Status**. Only one app can control the deck at a time. A file lock prevents a second OpenDeck process from writing to the same device.

Click **Choose device** at the top right and select **D200** or **D200X**. OpenDeck saves your choice immediately. Only screen keys are available until you choose a model. To change it later, click the model name in the same spot.

Choose **Show Settings File and Log** from the menu bar to locate `config.json` and the current launch’s `OpenDeck.log` in Finder.

### What to press

| On the deck | What you can do |
| --- | --- |
| Home | Launch apps and open folders or features with keys 1–10. Keys 11–14 use the profile’s assignments or page defaults. |
| Summary → Limits | Press key 14 to switch between the clock and a recommended service, next reset, last refresh time and refresh interval. Select a service to see its 5-hour and weekly balances and reset times. Press key 14 in the detail view to return to Summary. |
| Machines → Device detail | Check CPU, memory, disks and external volumes on this Mac or an SSH host. Select a machine for details and Mole cleanup. |
| Stocks | View the Korean market heatmap and your portfolio using Naver data. Press key 14 to cycle through enabled views in your chosen order. The top right of the wide key shows the current view number. |

- **Settings → Market** lets you enable views and reorder them by dragging or using the arrows. Choose 1–5 movers per row and up to 10 each of six-digit stock codes, sectors and indicators. Save to apply your choices across profiles. After enabling Market and saving, expand Watched sectors to load the full list.

- **Leave a folder** by holding the clock on key 14 for at least 0.8 seconds and releasing it.
- **Change pages** with keys 11 and 13 between Summary (1/3), Machines (2/3) and Stocks (3/3). The dimmed arrow at either end keeps you on the current page. Tap key 12 to return to Home.
- **Change brightness** by holding key 12 on Machines or Stocks. The key shows the current level and cycles through 20, 50, 80 and 100. This also works on Home when key 12 uses its default action.

### Customize your layout

In **Profiles & inputs**, create up to five profiles. Use **Quick setup** to add feature keys or folders, or assign individual apps and actions. Deleted profiles go to the trash.

- **Home and folders** — Browsing a folder in the dashboard lets you inspect its keys. The editor follows the next move on the deck unless you have unsaved changes. Save or discard them to resume following.
- **Feature screens** — Summary, Limits, Machines, Device detail and Stocks control all 14 display keys. Choose **Edit Home** to change shortcuts while the deck stays on its current screen.
- **D200X** — The two physical buttons and three knobs start unassigned. Choose actions for presses and turns as needed. They keep their profile actions across screens. The D200 has display keys only.
- **Clock** — Select key 14 on Home, leave it on **Page default** and choose one of six designs under **Clock face**. The clock animates on the deck, including in folders. The dashboard preview updates once a minute.

### Permissions

For the macOS volume and display brightness overlays, choose **Settings → Device → macOS control permission → Request access**. System Settings opens if access is still missing. Choose **Open System Settings** to return to it later. Look for OpenDeck or, for command-line launches, your terminal app. OpenDeck checks permission on the next input. Direct control without the overlay remains available on supported hardware. Deck brightness needs no macOS permission.

## Settings and troubleshooting

The dashboard supports English and Korean. Under **Appearance**, choose **Auto**, **Dark** or **Light**.

OpenDeck serves the dashboard only on `127.0.0.1`. Set `dashboard_web.port` to change the port or `dashboard_web.enabled` to `false` to turn it off. Restart OpenDeck after changing either setting. Keep the local server enabled to use the installed app’s settings window.

- **Using a different config** — Run `./target/release/opendeck --config PATH`. Dashboard changes are saved to that file.
- **Built with `--target aarch64-apple-darwin`** — Run `./target/aarch64-apple-darwin/release/opendeck`.
- **Clock pauses** — Animation pauses for 350 ms after a screen change and while you hold the wide key. If a partial write fails, the clock updates once a minute until the deck reconnects.

`warning: slow HID` means your Mac is taking longer than expected to send data to the deck. OpenDeck slows the clock animation from 15 to 5 to 1 fps and pauses it during severe delays. When you navigate, OpenDeck sends the new screen ahead of routine connection checks once the current transfer succeeds. If a write fails, it checks the connection first. If warnings persist, try connecting the deck directly to your Mac without a USB hub.

### Moving an older layout

- Any of slots 1–10, on any Home page or in a folder, can hold an action such as volume, brightness or a page. A config from an older OpenDeck keeps working as before; **Profiles & inputs** offers to move its key actions into the layout once, after a preview, and first copies the config file to a `.backups` folder next to it.

  > **After the move, do not run an older OpenDeck on the same config.** An older version does not know the new layout: actions moved into Home slots would not work or show correctly there. To go back to an older version, quit OpenDeck, copy the backup (`<config>.backups/<name>-before-layout-format-2-<time>.json`, for example `config.json.backups/config-before-layout-format-2-20261218-030120.358775.json`) over the config file, then start the older version. If an older version did save keys 1–10 again, nothing is lost: the deck ignores them and **Profiles & inputs** offers to move them, with a new backup.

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

### Build a DMG

On an Apple Silicon Mac with stable Rust and the Xcode Command Line Tools, run the following from the repository root. The script embeds the tracked dashboard bundle. Rebuild it first if you edited the UI.

```sh
./packaging/macos/build.sh
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
./packaging/macos/verify.sh "target/dmg/OpenDeck-${version}-arm64.dmg"
```

The filename uses the version in `Cargo.toml`. See the [versioning and release policy (Korean)](docs/public/versioning.md). Verification mounts the image, copies the app into a temporary folder and tests the packaged service with isolated settings and no physical deck.

Run `./packaging/macos/build.sh --community` to build the community DMG and Homebrew Cask together. Publishing, signing and notarization are handled by the maintainer.

## License

MIT. The D200 protocol work is based on [redphx/strmdck](https://github.com/redphx/strmdck) and [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200). See [NOTICE](NOTICE).
