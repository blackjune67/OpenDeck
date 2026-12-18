# Shared browser infrastructure

## OVERVIEW
Owns API calls, query keys, live updates, localization, and UI primitives (score 8: distinct cross-feature browser boundary).

## STRUCTURE
```text
shared/
├── api/    # JSON transport and API errors
├── deck/   # Deck queries, labels and preview
├── i18n/   # Language selection and dictionaries
├── id/     # Browser-side ID generation
├── live/   # SSE subscription
├── theme/  # Browser theme state
└── ui/     # Reusable dialogs, icons, toast and skeleton
```

## WHERE TO LOOK
| Change | Location |
|---|---|
| JSON fetches, error handling | `api/client.js` |
| Deck and screen query keys | `deck/queries.js` |
| Browser/device live updates | `live/live.jsx` |
| Screen icon URLs, revision and rendering | `deck/ScreenPreview.jsx` |
| Shared slot labels and model hints | `deck/slotLabels.js`, `deck/DevicePicker.jsx` |
| English/Korean strings and language preference | `i18n/{en,ko}.js`, `i18n/i18n.jsx` |
| A single-choice field and where its list opens | `ui/Select.jsx`, `ui/listPlacement.js` (pure), `ui/useListPlacement.js`; feature code owns the choices and their values |

## CONVENTIONS
- Follow the relative `api/...` paths used by the dashboard entry.
- Invalidate the central deck or screen query key from SSE listeners rather than doing an independent fetch in each page.
- `state` updates the live context and refreshes deck, screen and settings; `screen` and `assignments` have narrower invalidations.
- When adding a UI string, keep the two dictionaries in sync and use the shared translation hook.

## ANTI-PATTERNS
- Don't infer whether USB is connected from whether the SSE connection is healthy.
- Don't import page-specific feature components or editor state into shared infrastructure.
- Don't add a native `<select>` for a single choice; use `ui/Select.jsx` so every list opens under its field.
