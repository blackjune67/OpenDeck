// Where the deck is, and whether a completed screen and the profile data belong to that place.
//
// The server gives `view` with live state, the deck response and the completed screen:
// { profile_id, page, folder_path: [[page, slot], ...], layout_page, view_id }.
// The home and every folder share page 0, so the folder path and layout page say which
// keys the deck shows. A new view_id comes with every move, reconnect, profile switch or
// saved layout change, so a screen or profile read belongs to the live place only when
// its view_id is the same.

export const HOME_PAGE = 0;

export const sameView = (a, b) => !!a?.view_id && a.view_id === b?.view_id;

// The keys at a home location: { path, page, names, row, pageCount }, or null when the
// path or page does not exist in these pages (a stale or out-of-range location).
export function locate(pages, path = [], page = 0) {
  let rows = pages;
  const names = [];
  for (const [p, s] of path) {
    const item = rows?.[p]?.[s];
    if (!Array.isArray(item?.pages)) return null;
    names.push(item.name);
    rows = item.pages;
  }
  const row = rows?.[page];
  if (!Array.isArray(row)) return null;
  return { path, page, names, row, pageCount: rows.length };
}

export const isRootHome = (view) => view?.page === HOME_PAGE && !view.folder_path?.length && !view.layout_page;

// What the profile screen shows for the deck's live place.
// - home:     the saved first home page, editable (no live place, another profile, or the deck is there)
// - editHome: the user chose to edit the saved home while the deck shows something else
// - preview:  a feature screen; its 14 keys are locked
// - location: another home page or a folder; shown as the deck draws it, edited through the home editor
// - syncing:  the screen or the profile data does not match the live place yet; nothing is editable
// `screen` is the completed screen only when it belongs to the live place; `place` is the
// location's keys from locate().
export function displayContext({ active, live, screen, editHome, pages, deckView }) {
  const view = live?.view;
  if (!active || live?.connected === false || !view) return { mode: "home", screen: null };
  if (editHome) return { mode: "editHome", screen: null };
  const matched = sameView(view, screen?.view) ? screen : null;
  if (view.page !== HOME_PAGE) return matched ? { mode: "preview", screen: matched } : { mode: "syncing", screen: null };
  // The first home page cannot be mis-targeted: stay editable while reads catch up.
  if (isRootHome(view)) return { mode: "home", screen: matched };
  // Other coordinates are only meaningful in the layout the deck read them from.
  const current = deckView === undefined || sameView(view, deckView);
  const place = current ? locate(pages, view.folder_path, view.layout_page) : null;
  if (!place) return { mode: "syncing", screen: null };
  return matched ? { mode: "location", screen: matched, place } : { mode: "syncing", screen: null };
}

// Every folder in a layout with its path: [{ folder, path }].
function folders(pages, path = []) {
  return (pages || []).flatMap((row, p) => (row || []).flatMap((item, s) => Array.isArray(item?.pages)
    ? [{ folder: item, path: [...path, [p, s]] }, ...folders(item.pages, [...path, [p, s]])]
    : []));
}

// The deck's place (coordinates in the saved layout) in a draft that may have moved
// folders: { path, page }, or null when it cannot be found without guessing. A folder is
// followed by its restoreId, or by its name when that name is unique on both sides.
export function placeInDraft(saved, draft, path, page) {
  if (saved === draft) return locate(draft, path, page) ? { path, page } : null;
  if (!path.length) return draft?.[page] ? { path, page } : null;
  const target = locate(saved, path.slice(0, -1), path.at(-1)[0])?.row[path.at(-1)[1]];
  if (!target) return null;
  const all = folders(draft);
  const named = (list, name) => list.filter((f) => f.folder.name === name);
  const match = target.restoreId
    ? all.filter((f) => f.folder.restoreId === target.restoreId)
    : named(folders(saved), target.name).length === 1 ? named(all, target.name) : [];
  if (match.length !== 1 || !Array.isArray(match[0].folder.pages?.[page])) return null;
  return { path: match[0].path, page };
}

// The nearest existing place: the location itself, else its closest parent folder (on the
// page that holds it), else the first home page.
export function nearest(pages, path, page) {
  if (locate(pages, path, page)) return { path, page };
  for (let depth = path.length - 1; depth >= 0; depth--) {
    const up = path.slice(0, depth);
    if (locate(pages, up, path[depth][0])) return { path: up, page: path[depth][0] };
  }
  return { path: [], page: 0 };
}
