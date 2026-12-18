import { tapOf } from "./pressActions.js";
import { containsName, isFolder } from "./folderTransfer.js";

// Quick setup offers two groups. Feature keys go straight into an empty home slot, as one key;
// folders gather several keys. Folders made by older presets (such as 모니터링) are left alone.
export const featureSetups = ["summary", "stocks", "machines"];
export const presets = {
  // An app folder: only the apps you pick. Every folder preset needs one app (see addSetup).
  "개발": [],
  "미디어": ["media_previous", "media_play_pause", "media_next", "media_mute"],
};
export const isFeatureSetup = (name) => featureSetups.includes(name);
// An empty folder with a name no other folder of the profile uses: the way to start without an app.
export const EMPTY_FOLDER = "empty";
export const needsApp = (name) => !!presets[name];
export const folderSetups = [...Object.keys(presets), EMPTY_FOLDER];

// `base`, or `base 1`, `base 2`… the first that no folder of `pages` (nested included) uses.
export function uniqueName(pages, base) {
  const used = new Set();
  (function walk(rows) {
    for (const key of rows.flat()) if (isFolder(key)) { used.add(key.name); walk(key.pages); }
  })(pages);
  if (!used.has(base)) return base;
  for (let n = 1; ; n++) if (!used.has(`${base} ${n}`)) return `${base} ${n}`;
}

// The slot to select once a setup is added: the feature key itself (on its home page), or
// the first empty slot of the new folder (after its preset keys and app).
export function createdSlot(name, app) {
  if (isFeatureSetup(name) || name === EMPTY_FOLDER) return 0;
  return presets[name].length + (app?.type === "app" && app.path ? 1 : 0);
}

export const blankPage = () => Array(10).fill("");

// New folders start empty. Holding the unassigned wide key goes up on the deck, so no Up key
// is added; the save check still asks for an exit when the wide key is covered.
export function newFolder(name) {
  return { name, pages: [blankPage()] };
}

function findFolder(pages, name) {
  for (const [p, page] of pages.entries()) {
    for (const [i, key] of page.entries()) {
      if (!isFolder(key)) continue;
      if (key.name === name) return [[p, i]];
      const child = findFolder(key.pages, name);
      if (child) return [[p, i], ...child];
    }
  }
}

// A feature key already on a home page (not inside a folder): [page, slot].
function findHomeKey(pages, id) {
  for (const [p, page] of pages.entries()) {
    const i = page.findIndex(k => tapOf(k) === id);
    if (i >= 0) return [p, i];
  }
}

export function planSetup(pages, assignments, name) {
  if (isFeatureSetup(name)) {
    const at = findHomeKey(pages, name);
    if (at) return { existing: [], at };
  } else if (name !== EMPTY_FOLDER) {
    const existing = findFolder(pages, name);
    if (existing) return { existing };
  }
  for (const [page, row] of pages.entries()) {
    const slot = row.findIndex((key, i) => key === "" && (page > 0 || !assignments[`btn:${i}`]));
    if (slot >= 0) return { page, slot };
  }
  return { page: pages.length, slot: 0 };
}

// `folderName`: the name of an empty folder (EMPTY_FOLDER). It must be one no folder uses.
export function addSetup(pages, assignments, name, app, folderName) {
  const { existing, page, slot } = planSetup(pages, assignments, name);
  if (existing || (needsApp(name) && (app?.type !== "app" || !app.path))) return pages;
  if (name === EMPTY_FOLDER) {
    if (!folderName || containsName(pages, folderName)) return pages;
    const next = pages.slice();
    next[page] = pages[page]?.slice() ?? blankPage();
    next[page][slot] = newFolder(folderName);
    return next;
  }
  if (isFeatureSetup(name)) {
    const next = pages.slice();
    next[page] = pages[page]?.slice() ?? blankPage();
    next[page][slot] = name;
    return next;
  }
  const folder = newFolder(name);
  const keys = presets[name];
  Object.assign(folder.pages[0], keys);
  if (app?.type === "app" && app.path) folder.pages[0][keys.length] = app;
  const next = pages.slice();
  next[page] = pages[page]?.slice() ?? blankPage();
  next[page][slot] = folder;
  return next;
}
