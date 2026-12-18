<h1 align="center">OpenDeck</h1>

<p align="center"><strong>An open-source launcher and status board for Ulanzi D200 and D200X on Mac</strong></p>

<div align="center">
    <a href="https://github.com/blackjune67/OpenDeck/actions/workflows/ci.yml">
    <img alt="CI" src="https://img.shields.io/github/actions/workflow/status/blackjune67/OpenDeck/ci.yml?branch=develop&style=flat&label=CI"></a>
    <a href="#license">
    <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue?style=flat"></a>
    <img alt="macOS 26 | 27" src="https://img.shields.io/badge/macOS-26%20%7C%2027-black?style=flat&logo=apple">
    <img alt="Apple Silicon" src="https://img.shields.io/badge/Apple%20Silicon-arm64-555?style=flat">
</div>

<p align="center"><a href="README.md">한국어</a> | <b>English</b></p>

> [!NOTE]
> OpenDeck began as a Rust port of [AgentDeck](https://github.com/jakeparkcolde/agentdeck) by [@jakeparkcolde](https://github.com/jakeparkcolde). Thank you for the great starting point.

Launch apps and check AI usage, Mac performance and Korean stocks from your deck. You can arrange the keys in the dashboard before connecting a device.

![D200X dashboard with app and folder keys and the Flip clock selected for the wide key](docs/public/images/dashboard-en.jpg)

*Example D200X layout with custom apps, folders, two physical buttons and three knobs.*

## Installation

OpenDeck requires an **Apple Silicon Mac running macOS 26 or 27**. It supports the Ulanzi D200 and D200X.

Until the first public release, [run from source](CONTRIBUTING.md#run-from-source). Homebrew and DMG installation will be available then. If you already use OpenDeck, [back up your settings](docs/public/migration.en.md) before launching a new version.

### Homebrew

```sh
brew install --cask blackjune67/tap/opendeck
```

### DMG

1. Download the DMG and `SHA256SUMS` from the same [GitHub release](https://github.com/blackjune67/OpenDeck/releases).
2. Run this command in the download folder and check that the result says `OK`.

   ```sh
   grep 'arm64[.]dmg$' SHA256SUMS | shasum -a 256 -c -
   ```

3. Open the DMG, drag **OpenDeck** to **Applications** and eject the disk image.

## First launch

Open **OpenDeck** from Applications. Choose **Request access** to see the macOS overlay when adjusting volume or display brightness. Choose **Not now** to start without it.

> [!IMPORTANT]
> Both installers use the same community build, which has no Apple notarization. If macOS cannot verify the developer, choose **System Settings → Privacy & Security → Security → Open Anyway** only if you trust the download. Stop if you see a malware or damaged-file warning. [Apple’s guide](https://support.apple.com/en-us/102445)

### Set up your first app key

1. In **Profiles & inputs**, select empty slot **4** on Home. Slots 1–3 start with Summary, Machines and Stocks.
2. Choose **Pick installed app** and select an app you use often, such as Notes.
3. When the icon appears in slot 4, click **Save / Apply** at the bottom.

<details>
<summary>Show Notes assigned to key 4 on a D200</summary>

![Notes in slot 4 with the Save / Apply button at the bottom](docs/public/images/first-key-en.jpg)

</details>

### Check AI usage

1. Open **Settings → Integrations → Usage**. Turn on Claude Code, Codex or Agy and click **Connect**.
2. Use the service once, then check the same panel for your remaining 5-hour and weekly allowances. Claude Code reports usage through its status line when you run it in a terminal on this Mac.

## Connect and use the deck

**Quit Ulanzi Studio** and connect your deck over USB. Select your model under **Choose device** at the top right and check the connection in **Status**. Press key 4 on Home to launch the app you just assigned.

In **Profiles & inputs**, select a display key (1–14) on Home or in a folder to set **Short press** and **Long press** separately. For example, tap to play or pause, or hold for at least 0.8 seconds and release to mute. Keys 1–10 belong to the current page. Keys 11–14 apply across Home and all folders in the profile. Feature screens and their details keep their own controls.

| Screen | Controls |
| --- | --- |
| Home | Keys 1–10 open apps, folders and feature screens. In **Profiles & inputs**, create up to five profiles and choose from six clock faces for key 14. |
| Summary | Select a service for limits and reset times. Press 14 to return to Summary. Press it again to switch between the clock and a panel showing the recommended service, next reset and last update. |
| Machines | Select this Mac or an SSH host to check CPU, memory and disk usage. |
| Stocks | Choose and reorder market views in **Settings → Market**. Press key 14 to cycle through them. |

Use **11** and **13** to move between Summary, Machines and Stocks. Press **12** to go Home. On Machines and Stocks, hold 12 to cycle deck brightness through 20 → 50 → 80 → 100.

### Connect another Mac over SSH (Tailscale)

The Machines page can also show another Mac. [Tailscale](https://tailscale.com) is the easiest way to reach a Mac outside your home network. The other Mac must run **macOS**.

1. Sign in to Tailscale with the same account on both Macs and note the other Mac's Tailscale address (`100.x.y.z`).
2. On **the other Mac**, turn on **System Settings → General → Sharing → Remote Login**. Turn it on there, not on the Mac running OpenDeck.
3. In OpenDeck, open **Settings → Machines**, add a machine, enter `user@100.x.y.z` under **SSH** and click **Check connection**.
4. The first time, you'll see **Unknown host**. On the other Mac, run `ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub`. If the fingerprint matches, click **Trust this Mac**.
5. If you see **Key needed**, click **Install key** and enter the other Mac's account password once. OpenDeck creates its own key (`~/.ssh/opendeck_ed25519`) and adds it to the other Mac. It never stores the password and leaves your existing SSH keys alone.

| Status | What to check |
| --- | --- |
| Remote Login off | Remote Login is off on the other Mac. If it already looks on, turn it off and on again and check that your account is allowed. |
| No response | The other Mac is asleep or Tailscale is disconnected. |
| Host key changed | Make sure it's the same Mac. OpenDeck never accepts a changed key on its own. |
| Password login blocked | Add the public key shown on screen to `~/.ssh/authorized_keys` on the other Mac yourself. |

To undo, delete the line ending in `opendeck` from `~/.ssh/authorized_keys` on the other Mac.

## Updates and help

Closing the settings window keeps the deck running. Use the OpenDeck menu bar icon to reopen **Settings…** or **Check for Updates…**.

In **Settings → General → App updates**, enable **Automatically check for updates** for daily checks. Enable **Automatically download and install** to install updates when you quit OpenDeck.

[Settings and permissions](docs/public/configuration.en.md) · [Backups and migration](docs/public/migration.en.md) · [Troubleshooting and uninstalling](docs/public/troubleshooting.en.md)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for running from source, building the dashboard, tests and building a DMG. Open pull requests against `develop`.

- [Architecture rules (Korean)](docs/public/architecture.md)
- [Versioning and release policy (Korean)](docs/public/versioning.md)

## License

OpenDeck is released under the [MIT License](LICENSE). Full third-party notices are in [NOTICE](NOTICE).

- The D200 protocol implementation is based on [redphx/strmdck](https://github.com/redphx/strmdck) (MIT) and the protocol notes in [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200).
- The deck key font is [Pretendard](https://github.com/orioncactus/pretendard) SemiBold (SIL Open Font License 1.1).
