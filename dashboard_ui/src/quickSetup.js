import { isFolder } from "./folderTransfer.js";

export const presets = {
  "개발": ["summary", "agents", "machines"],
  "미디어": ["media_previous", "media_play_pause", "media_next"],
  "모니터링": ["machines"],
  "주식": ["stocks"],
};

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

export function planSetup(pages, assignments, name) {
  const existing = findFolder(pages, name);
  if (existing) return { existing };
  for (const [page, row] of pages.entries()) {
    const slot = row.findIndex((key, i) => key === "" && (page > 0 || !assignments[`btn:${i}`]));
    if (slot >= 0) return { page, slot };
  }
  return { page: pages.length, slot: 0 };
}

export function addSetup(pages, assignments, name, app) {
  const { existing, page, slot } = planSetup(pages, assignments, name);
  if (existing || (name === "미디어" && (app?.type !== "app" || !app.path))) return pages;
  const folder = newFolder(name);
  const keys = presets[name];
  Object.assign(folder.pages[0], keys);
  if (app?.type === "app" && app.path) folder.pages[0][keys.length] = app;
  const next = pages.slice();
  next[page] = pages[page]?.slice() ?? blankPage();
  next[page][slot] = folder;
  return next;
}
