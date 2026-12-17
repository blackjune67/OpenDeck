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
| Profile tabs and reusable app picker | `features/profiles/{home-editor,deck-inputs,app-picker}/` |
| Settings UI and value conversion | `features/settings/`, `domain/settingsForm.js` |
| Draft shape, transfers, navigation preflight | `domain/profileDraft.js`, `domain/folderTransfer.js`, `domain/navigation.js` |
| CSS imports and overrides | `styles/styles.css` |

## CONVENTIONS
- Follow `app → features → shared → domain`; callers can skip layers but cannot import upward. Only `app`/`styles` may import styles.
- Keep shared profile draft data at the feature root. The edited profile ID is distinct from the physical deck's active profile.
- Keep CSS import order: the responsive and narrow-shell rules intentionally override earlier files.
- Treat folder reachability checks in this UI as early feedback; also check the Rust rule when changing navigation.

## ANTI-PATTERNS
- Don't import across top-level features or directly between the Home editor and Deck Inputs tabs.
- Don't use React, network, page, or storage APIs from `domain/`; pass data or generated IDs in.
- Don't reset an unsaved draft merely because live device state triggered a refetch.
