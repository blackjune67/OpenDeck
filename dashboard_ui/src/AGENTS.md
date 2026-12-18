# Dashboard source

## OVERVIEW
Composes the dashboard pages and separates browser components from pure editor rules (score 11: multi-layer UI source tree).

## STRUCTURE
```text
src/
├── app/       # Router, providers and shell
├── domain/    # Pure draft, layout, and settings transforms
├── features/  # Status, profiles and settings
├── fonts/     # Dashboard font assets
├── shared/    # Browser integration and reusable pieces
└── styles/    # Explicitly ordered CSS entry
```

## WHERE TO LOOK
| Change | Location |
|---|---|
| Route tree, provider order, page shell | `app/main.jsx`, `app/Layout.jsx` |
| Live status and deck preview | `features/status/StatusPage.jsx`, `shared/deck/ScreenPreview.jsx` |
| Profile commands and draft ownership | `features/profiles/ProfilesPage.jsx`, `features/profiles/useProfileDraft.js` |
| The one device-shaped profile editor | `features/profiles/DeviceEditor.jsx` composes `home-editor/` (keys 1–10, folders, pages, trash, quick setup) and `deck-inputs/` (keys 11–14, clock, buttons, knobs); `app-picker/` is shared |
| Where a selection applies, which keys may trade places | `domain/deviceEditor.js` |
| Device place, edit place, save conflicts | `domain/deckView.js`, `domain/editorView.js`, `domain/draftConflict.js` |
| Settings UI and value conversion | `features/settings/`, `domain/settingsForm.js` |
| Draft shape, transfers, navigation preflight | `domain/profileDraft.js`, `domain/folderTransfer.js`, `domain/navigation.js` |
| CSS imports and overrides | `styles/styles.css` |

## CONVENTIONS
- Follow `app → features → shared → domain`; callers can skip layers but cannot import upward. Only `app`/`styles` may import styles.
- Keep shared profile draft data at the feature root. The edited profile ID is distinct from the physical deck's active profile.
- Keep the deck's place (live `view`), the edit place (following or pinned) and the draft apart. Any interaction pins the place before it changes anything; device moves never move a pinned editor or reset a draft.
- Keys 1–10 belong to the page on screen, 11–14 to the profile's home and folders, buttons and knobs to the profile. In layout format 1 (`deck.layout_format` absent or 1) a device action on 1–10 exists only on the first home page, on an empty slot or one that already has one; never let it cover a slot. In format 2 any slot of any page or folder holds an action in the layout itself (`domain/deviceEditor.js`: `isLayoutAction`), and keys 1–10 are never sent as profile keys. `LayoutMigration.jsx` offers the one-time move in format 1, disabled while the draft has changes; `domain/layoutMigration.js` keeps its choices consistent. A format newer than 2 is read-only.
- Render D200X buttons and knobs only when `extra_inputs === true`.
- Keep CSS import order: the responsive and narrow-shell rules intentionally override earlier files.
- Treat folder reachability checks in this UI as early feedback; also check the Rust rule when changing navigation.

## ANTI-PATTERNS
- Don't import across top-level features or directly between `home-editor/` and `deck-inputs/`; the feature root hands pieces across through props.
- Don't bring back tabs or a stored tab choice: one grid shows one place.
- Don't use React, network, page, or storage APIs from `domain/`; pass data or generated IDs in.
- Don't reset an unsaved draft merely because live device state triggered a refetch.
