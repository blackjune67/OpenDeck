// Where the user edits, kept apart from where the deck is.
//
// DeviceView (server and live events): { connected, active, view } where view is the deck's
// place ({ profile_id, page, folder_path, layout_page, view_id }) or null.
// EditorView (user actions only): either following the deck, or pinned to a place:
//   { follow: true }
//   { follow: false, profileId, path, page, feature, viewId, selected }
// `feature` is the feature page id when pinned on a feature screen (its keys stay locked),
// `viewId` the deck place it was pinned from, if any. Browsing folders pins the place
// without changing anything, so pinning and unsaved changes are separate.
import { locate, placeInDraft } from "./deckView.js";

export const following = { follow: true };

export const deviceOf = (live) => ({
  connected: live?.connected === true,
  active: live?.active_profile ?? null,
  view: live?.connected === true ? live?.view ?? null : null,
});

// The place the editor shows now. Following: the deck's place, or the saved home of the
// active profile when there is no deck. `fallback` names that profile when live state is
// not known yet.
export function editorPlace(editor, device, fallback) {
  if (!editor.follow) return editor;
  const v = device.view;
  if (!v) return { follow: true, profileId: device.active ?? fallback, path: [], page: 0, feature: null, viewId: null, selected: null };
  return {
    follow: true, profileId: v.profile_id, path: v.folder_path, page: v.layout_page,
    feature: v.page === 0 ? null : v.page, viewId: v.view_id, selected: null,
  };
}

// Pin the current place, with changes (a selection, a folder, another page...).
export const pin = (place, changes = {}) => ({
  follow: false, profileId: place.profileId, path: place.path, page: place.page,
  feature: place.feature ?? null, viewId: place.viewId ?? null, selected: place.selected ?? null, ...changes,
});

// Open a home location of a profile (browsing). Leaves any feature screen.
export const openPlace = (place, path, page, selected = null) =>
  pin(place, { path, page, feature: null, viewId: null, selected });

// Open a profile's saved first home page (an inactive profile, or one without a deck).
export const openProfile = (profileId) =>
  ({ follow: false, profileId, path: [], page: 0, feature: null, viewId: null, selected: null });

// The deck shows the pinned place right now.
export const deckIsThere = (place, device) => {
  const v = device.view;
  if (!v || v.profile_id !== place.profileId) return false;
  if (place.feature != null) return v.page === place.feature && v.view_id === place.viewId;
  return v.page === 0 && v.layout_page === place.page && JSON.stringify(v.folder_path) === JSON.stringify(place.path);
};

// After the stored layout changed (a save, another window, the file), find the pinned
// home location again: by folder identity, else the nearest existing parent, else home.
// Returns the editor unchanged when the place still exists, or a new one with the
// selection cleared when it moved or vanished.
export function relocate(editor, before, after) {
  if (editor.follow || editor.feature != null) return editor;
  if (before === after && locate(after, editor.path, editor.page)) return editor;
  const found = placeInDraft(before, after, editor.path, editor.page);
  if (found) {
    const same = JSON.stringify(found.path) === JSON.stringify(editor.path) && found.page === editor.page;
    return same ? editor : { ...editor, ...found, selected: null };
  }
  for (let depth = editor.path.length - 1; depth >= 0; depth--) {
    const parent = placeInDraft(before, after, editor.path.slice(0, depth), editor.path[depth][0]);
    if (parent) return { ...editor, ...parent, selected: null };
  }
  return { ...editor, path: [], page: 0, selected: null };
}
