import { isFolder } from "./folderTransfer.js";

// Quick setup offers two groups. Feature keys go straight into an empty home slot, as one key;
// folders gather several keys. Folders made by older presets (such as 모니터링) are left alone.
export const featureSetups = ["summary", "stocks", "machines"];
export const presets = {
  "개발": ["summary", "machines"],
  "미디어": ["media_previous", "media_play_pause", "media_next", "media_mute"],
};
export const isFeatureSetup = (name) => featureSetups.includes(name);

export const blankPage = () => Array(10).fill("");

export function newFolder(name) {
  const first = blankPage();
  first[9] = "up";
  return { name, pages: [first] };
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
    const i = page.indexOf(id);
    if (i >= 0) return [p, i];
  }
}

export function planSetup(pages, assignments, name) {
  if (isFeatureSetup(name)) {
    const at = findHomeKey(pages, name);
    if (at) return { existing: [], at };
  } else {
    const existing = findFolder(pages, name);
    if (existing) return { existing };
  }
  for (const [page, row] of pages.entries()) {
    const slot = row.findIndex((key, i) => key === "" && (page > 0 || !assignments[`btn:${i}`]));
    if (slot >= 0) return { page, slot };
  }
  return { page: pages.length, slot: 0 };
}

export function addSetup(pages, assignments, name, app) {
  const { existing, page, slot } = planSetup(pages, assignments, name);
  if (existing || (name === "미디어" && (app?.type !== "app" || !app.path))) return pages;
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
