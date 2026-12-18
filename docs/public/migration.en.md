# Backups and migration

[Back to OpenDeck](../../README.en.md) · [한국어](migration.md)

## Before launching a new version

Choose **Show Settings File and Log** from the menu bar, then **Quit OpenDeck**. Copy `~/Library/Application Support/OpenDeck/config.json` to another folder. If you ran from source, keep a separate copy of the config you used there.

> [!IMPORTANT]
> Loading an older config removes shortcuts to specific profiles (`profile:ID`). Home and folder slots with those shortcuts become empty. Keys with overrides revert to their underlying actions. This also applies to physical buttons, knobs and items in the trash. Assign **Switch profile** (`profile_next`) to cycle through profiles.

## Import a config from a source build

The installed app does not automatically import your command-line config.

1. If you connected Claude Code in the old dashboard, turn off its switch and choose **Disconnect** to restore the status line.
2. Quit both versions. Check that you have backups of both files, then copy the source build’s config into the installed app folder above as `config.json`.
3. Open the installed app, check **Profiles & inputs** and reconnect Claude Code if needed.

## Switch from DMG to Homebrew

Quit OpenDeck and move the existing **OpenDeck.app** out of Applications. Leave your settings folder in place and run the [Homebrew install command](../../README.en.md#homebrew).

## Migrate or restore a key layout

If **Profiles & inputs** offers a layout migration, preview the affected keys before confirming. Just before converting to the new Home layout format, the installed app saves a backup here.

`~/Library/Application Support/OpenDeck/config.json.backups/config-before-layout-format-2-<timestamp>.json`

This backup captures the state immediately before layout conversion. To recover direct profile shortcuts, use the manual copy you made before launching the new version.

To roll back, quit OpenDeck and keep a separate copy of the current config. Restore the backup as `config.json`, then open the older version. Avoid opening a converted config in an older version.
