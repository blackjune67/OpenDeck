# Settings and permissions

[Back to OpenDeck](../../README.en.md) · [한국어](configuration.md)

## Open settings and locate files

Choose **Settings…** from the OpenDeck menu bar icon to reopen the window. Choose **Show Settings File and Log** to open this folder in Finder.

`~/Library/Application Support/OpenDeck/`

- `config.json` stores profiles, key layouts, device settings and integrations.
- `OpenDeck.log` records startup errors and device communication warnings.

These files can contain personal paths and integration details. Avoid posting them publicly. Before editing the file directly, choose **Quit OpenDeck** and [back up the config](migration.en.md).

## Local dashboard

The settings window uses a dashboard available only on this Mac. Its default address is [http://127.0.0.1:8765](http://127.0.0.1:8765). You can do the usual setup in the app.

Under `dashboard_web` in `config.json`, `port` sets the port and `enabled` controls whether the server starts. Restart OpenDeck to apply changes. Keep `enabled` set to `true` to use the settings window.

## Volume and brightness permission

Go to **Settings → Device → macOS control permission** and choose **Request access**. If access is still pending, check the indicated permission in System Settings.

Granting access lets macOS show its overlay when you change volume or display brightness. Without access, OpenDeck can still control supported hardware directly without the overlay. Deck brightness works either way.
