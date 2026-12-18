# Troubleshooting and uninstalling

[Back to OpenDeck](../../README.en.md) · [한국어](troubleshooting.md)

## The deck shows as disconnected

Only one app can control the deck at a time. Quit Ulanzi Studio and any extra copies of OpenDeck. Select your model at the top right, reconnect the USB cable and check **Status**.

## The deck responds slowly and the log shows `warning: slow HID`

OpenDeck slows the clock animation automatically when sending data to the deck takes too long. If warnings persist, connect the deck directly to the Mac without a USB hub. [Find the log](configuration.en.md)

## Usage shows “Unavailable”

This can appear before the first reading arrives. Check the message next to your service under **Settings → Integrations → Usage**.

- **Claude Code** — Run Claude Code in a terminal on this Mac, connect it and start a conversation. Web or desktop use alone cannot update the status line.
- **Codex** — Sign in to Codex on this Mac and use it once. If the live lookup fails, you may see the most recent session record.
- **Agy** — Sign in with `agy` on the selected host and check whether `agy usage --json` returns your limits. A blank host uses this Mac.

## Update checks fail

The update feed may be unavailable before the first public release. Local test builds disable automatic checks. After release, update manually once if your version has no update menu.

- **Homebrew** users can quit OpenDeck and run the following commands.

  ```sh
  brew update
  brew upgrade --cask opendeck
  ```

- **DMG** users can quit OpenDeck, [verify the new DMG](../../README.en.md#dmg) and replace the app in Applications.

## How do I uninstall OpenDeck?

1. If you connected Claude Code, go to **Settings → Integrations → Usage**, turn off its switch and choose **Disconnect** to restore your original status line command.
2. Choose **Quit OpenDeck** from the menu bar.
3. For Homebrew, run `brew uninstall --cask opendeck`. For a DMG installation, move **OpenDeck** from Applications to the Trash.

Your [personal settings](configuration.en.md) remain in place.
