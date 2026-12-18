// Where the user edits, kept apart from where the deck is.
//
// DeviceView (server and live events): { connected, active, view } where view is the deck's
// place ({ profile_id, page, folder_path, layout_page, view_id }) or null.
// EditorView: following the deck, browsing until it moves, or editing a fixed place:
//   { follow: true, profileId?, viewId?, selected? }
//   { follow: false, profileId, path, page, feature, viewId, selected, browseFrom?, resume? }
// `feature` is the feature page id when pinned on a feature screen (its keys stay locked),
// `browseFrom` remembers the device location when browsing began. Starting an edit
// removes it. A picker or drag keeps the previous editor in `resume` until cancelled.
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
  const profileId = v?.profile_id ?? device.active ?? fallback;
  const viewId = v?.view_id ?? null;
  // Inspection belongs to one device view, never to the same key number on the next page.
  const selected = editor.profileId === profileId && editor.viewId === viewId ? editor.selected : null;
  return {
    follow: true, profileId, path: v?.folder_path ?? [], page: v?.layout_page ?? 0,
    feature: v?.page || null, viewId, selected,
  };
}

// Pin the current place, with changes (a selection, a folder, another page...).
export const pin = (place, changes = {}) => ({
  follow: false, profileId: place.profileId, path: place.path, page: place.page,
  feature: place.feature ?? null, viewId: place.viewId ?? null, selected: place.selected ?? null, ...changes,
});

// Inspection never starts or ends an edit, including a selection queued by a swap.
export const inspectSlot = (current, place, selected) => current.follow
  ? { follow: true, profileId: place.profileId, viewId: place.viewId, selected }
  : { ...current, selected };

// Starting an edit removes any temporary holds. Their later cleanup must
// never release a draft, including one created by a drop or picker selection.
export const startEdit = (current, place) =>
  current.follow || current.browseFrom || current.resume ? pin(place) : current;

// Holds can overlap, e.g. a drag while typing a quick-setup folder name.
export function interaction(current, place, active) {
  if (!active) return current.resume ?? current;
  const held = startEdit(current, place);
  return held === current ? current : { ...held, resume: current };
}

// Open a home location of a profile. Leaves any feature screen.
export const openPlace = (place, path, page, selected = null) =>
  pin(place, { path, page, feature: null, viewId: null, selected });

// Use the queued editor here: adding a page or a folder can start a draft and
// navigate in the same click. Such navigation must stay in the new draft.
export function browse(current, target, device) {
  if (current.resume) return { ...target, resume: current.resume };
  if (!current.follow && !current.browseFrom) return target;
  if (!device.view || device.view.profile_id !== target.profileId) return target;
  if (deckIsThere(target, device)) {
    return { follow: true, profileId: target.profileId, viewId: device.view.view_id, selected: target.selected };
  }
  return { ...target, browseFrom: device.view };
}

// Layout saves also issue a new view_id. Only a change of physical location
// ends browsing; image refreshes and same-location saves keep it in place.
export function followOnMove(editor, device) {
  const from = editor.browseFrom;
  const to = device.view;
  if (!from || !to) return editor;
  return from.profile_id === to.profile_id && from.page === to.page &&
    from.layout_page === to.layout_page && JSON.stringify(from.folder_path) === JSON.stringify(to.folder_path)
    ? editor : following;
}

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
