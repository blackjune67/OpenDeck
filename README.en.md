<h1 align="center">OpenDeck</h1>

<p align="center"><strong>An open-source app that turns the Ulanzi D200 and D200X into a Mac launcher and status board</strong><br/>One Rust app drives the deck directly and serves a built-in dashboard for layouts and settings.</p>

<div align="center">
    <a href="https://github.com/blackjune67/OpenDeck/actions/workflows/ci.yml">
    <img alt="CI" src="https://img.shields.io/github/actions/workflow/status/blackjune67/OpenDeck/ci.yml?branch=develop&style=flat&label=CI"></a>
    <a href="#license">
    <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue?style=flat"></a>
    <img alt="macOS 26 | 27" src="https://img.shields.io/badge/macOS-26%20%7C%2027-black?style=flat&logo=apple">
    <img alt="Apple Silicon" src="https://img.shields.io/badge/Apple%20Silicon-arm64-555?style=flat">
    <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-orange?style=flat&logo=rust">
</div>

<p align="center"><a href="README.md">한국어</a> | <b>English</b></p>

> [!NOTE]
> OpenDeck began as a Rust port of [AgentDeck](https://github.com/jakeparkcolde/agentdeck) by [@jakeparkcolde](https://github.com/jakeparkcolde). Thank you for the great starting point.

---

## Features

- **Launcher** — Put your favorite apps and folders on keys, and switch between up to five profiles.
- **AI usage** — See 5-hour and weekly balances and reset times for Claude Code, Codex and Agy on the deck.
- **Machine status** — CPU, memory, disks and external volumes for this Mac and SSH hosts.
- **Korean market** — Heatmaps, a portfolio and indicators from Naver data.
- **Clock** — Six clock designs for the wide key.
- **D200X inputs** — Assign press and turn actions to two physical buttons and three knobs.
- **Local dashboard** — Lay out keys before you plug in a deck. Available in English and Korean, with dark and light modes.

## Requirements

| Item | Supported |
| --- | --- |
| Device | Ulanzi **D200**, **D200X** |
| Mac | **Apple Silicon** |
| macOS | **26, 27** |

> [!IMPORTANT]
> Only one app can control the deck at a time. **Quit Ulanzi Studio** before installing or running OpenDeck.

## Installation

Quit Ulanzi Studio and any running copy of OpenDeck, then choose one method. Both use the same community DMG, which has not been notarized by Apple.

### DMG

1. Download the DMG and `SHA256SUMS` from the same [GitHub release](https://github.com/blackjune67/OpenDeck/releases).
2. Check the file in the download directory.

   ```sh
   grep 'arm64[.]dmg$' SHA256SUMS | shasum -a 256 -c -
   ```

3. Open the DMG, drag **OpenDeck** to **Applications** and eject the disk image.

### Homebrew

Available after the first public release. Add the [project tap](https://github.com/blackjune67/homebrew-tap), review the Cask and trust just OpenDeck.

```sh
brew tap blackjune67/tap
brew trust --cask blackjune67/tap/opendeck
brew install --cask opendeck
```

If switching from a DMG, quit OpenDeck and move the existing app out of Applications first. Leave the settings directory in place.

## First launch

1. Open **OpenDeck** from Applications. If macOS blocks it because it cannot verify the developer, proceed only if you trust the download: go to **System Settings → Privacy & Security → Security → Open Anyway**. Do not override malware or damaged-file alerts. ([Apple’s guide to opening apps safely](https://support.apple.com/en-us/102445))
2. On first launch, OpenDeck explains the **optional permission** for macOS volume and brightness overlays. Choose **Request access** to ask macOS, or **Not now** to start right away. You can revisit it under **Settings → Device → macOS control permission**. Without it, supported hardware is still controlled directly without the overlay. Deck brightness needs no permission.
3. Connect the D200 or D200X over USB and check **Status**. Choose your model under **Choose device** at the top right. The choice is saved immediately.
4. In **Profiles & inputs**, select an empty Home slot, choose **Pick installed app**, then **Save / Apply**. The starter profile puts Summary, Machines and Stocks in slots 1–3, so slot 4 is the first empty one.

Closing the settings window leaves the deck running. Reopen it with **Settings…** from the menu bar grid icon. Choose **Quit OpenDeck** to stop the app.

### Dashboard and settings file

| Item | Location |
| --- | --- |
| Dashboard | [http://127.0.0.1:8765](http://127.0.0.1:8765) (this Mac only) |
| Settings file | `~/Library/Application Support/OpenDeck/config.json` |
| Settings file and log | Menu bar → **Show Settings File and Log** |

Change the port with `dashboard_web.port`, or set `dashboard_web.enabled` to `false` to turn the dashboard off. Restart OpenDeck after changing either. The settings window uses the same local server, so keep it enabled to use the window.

## Usage

| Screen | What you can do |
| --- | --- |
| Home | Launch apps and open folders or features with keys 1–10. Keys 11–14 use the profile’s assignments or page defaults. |
| Summary → Limits | Check balances and reset times for each AI service. |
| Machines → Device detail | Check this Mac and SSH hosts. Select a machine for details and Mole cleanup. |
| Stocks | Press key 14 to cycle through enabled views in your chosen order. Pick and order views in **Settings → Market**. |

- **Change pages** with keys 11 and 13 between Summary, Machines and Stocks. Tap key 12 to return to Home.
- **Leave a folder** by holding the clock on key 14 for at least 0.8 seconds and releasing it.
- **Deck brightness** — Hold key 12 on Machines or Stocks to cycle through 20, 50, 80 and 100.

To track AI usage, go to **Settings → Integrations → Usage**, turn a service on and confirm with **Connect**. Claude Code readings update when you use Claude Code in a terminal on this Mac. The web and desktop apps alone do not update them.

## Updates

- **In the app** — Choose **Check for Updates…** from the menu bar. In **Settings → General → App updates**, enable **Automatically check for updates** for daily checks, and **Automatically download and install** to apply verified updates when OpenDeck quits.
- **Homebrew** — Quit OpenDeck, then run the commands below. Homebrew verifies the DMG checksum.

  ```sh
  brew update
  brew upgrade --cask opendeck
  ```

- **Manual DMG** — Choose **Quit OpenDeck** from the menu bar and replace the app from a new DMG.

If the installed version has no update menu, install the new version manually once. Checks may fail until the first public release supplies the update feed.

## Troubleshooting

- **The deck shows as Disconnected** — Quit Ulanzi Studio if it is running. A file lock keeps a second OpenDeck process from writing to the same deck.
- **The log shows `warning: slow HID`** — Sending data to the deck is taking longer than expected, and OpenDeck slows the clock animation automatically. If warnings persist, connect the deck directly to your Mac without a USB hub.
- **Usage shows Unavailable** — This also appears before the first reading arrives. Use the service once on this Mac and check the message in its row.
- **Uninstalling OpenDeck** — If you linked Claude Code, turn off its switch and confirm **Disconnect** first to restore your original status line command. Homebrew users can run `brew uninstall --cask opendeck`. Your settings are preserved.

<details>
<summary>Moving a source-build config to the installed app</summary>

The installed app starts with default settings and never imports a command-line config automatically. To reuse a layout, quit both versions, back up the app’s config, then copy your existing config into `~/Library/Application Support/OpenDeck/` as `config.json`. If Claude Code is linked to the command-line build, disconnect it there and reconnect it from the installed app.

A config from an older OpenDeck keeps working. **Profiles & inputs** offers to move its key actions into the new Home layout once, after a preview, and first copies the config to a `.backups` folder next to it. After the move, do not run an older OpenDeck on the same config. To go back, quit OpenDeck, copy the backup (`<config>.backups/<name>-before-layout-format-2-<time>.json`) over the config file, then start the older version.

</details>

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for running from source, building the dashboard, tests and building a DMG. Open pull requests against `develop`.

- [Architecture rules (Korean)](docs/public/architecture.md)
- [Versioning and release policy (Korean)](docs/public/versioning.md)

## License

OpenDeck is released under the [MIT License](LICENSE). Full third-party notices are in [NOTICE](NOTICE).

- The D200 protocol implementation is based on [redphx/strmdck](https://github.com/redphx/strmdck) (MIT) and the protocol notes in [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200).
- The deck key font is [Pretendard](https://github.com/orioncactus/pretendard) SemiBold (SIL Open Font License 1.1).

## Acknowledgements

- [AgentDeck](https://github.com/jakeparkcolde/agentdeck) by [@jakeparkcolde](https://github.com/jakeparkcolde) — the project OpenDeck started from.
- [redphx/strmdck](https://github.com/redphx/strmdck) and [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200) — for documenting how the D200 talks.
