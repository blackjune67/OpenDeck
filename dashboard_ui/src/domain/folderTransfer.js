export const isFolder = key => Array.isArray(key?.pages);

export function containsName(pages, name, except) {
  return pages.some(page => page.some(key => isFolder(key) &&
    ((key !== except && key.name === name) || containsName(key.pages, name, except))));
}

export function reservedSlot(assignments, path, page, slot) {
  return !path.length && page === 0 && !!assignments[`btn:${slot}`];
}

function locate(pages, path) {
  return path.reduce((list, [p, i]) => list?.[p]?.[i]?.pages, pages);
}

function fits(item, depth) {
  return !isFolder(item) || (depth < 2 && item.pages.every(row =>
    row.every(child => fits(child, depth + 1))));
}

function renameCopy(item, pages, used = new Set()) {
  if (!isFolder(item)) return;
  delete item.restoreId;
  let suffix = 2;
  let name;
  do {
    name = item.name + " " + suffix++;
  } while (used.has(name) || containsName(pages, name));
  item.name = name;
  used.add(name);
  for (const row of item.pages) for (const child of row) renameCopy(child, pages, used);
}

// An omitted page searches all pages. Only an explicit slot drop within
// the same container can exchange two occupied buttons.
export function transferTo(pages, from, to, duplicate = false, assignments = {}) {
  const source = locate(pages, from.path)?.[from.page]?.[from.slot];
  const target = locate(pages, to.path);
  if (!source || !target || reservedSlot(assignments, from.path, from.page, from.slot)) return null;
  // A folder's own address is the prefix of every route into its subtree.
  if (isFolder(source) && [...from.path, [from.page, from.slot]].every(([p, i], depth) =>
    to.path[depth]?.[0] === p && to.path[depth]?.[1] === i)) return null;
  if (!fits(source, to.path.length)) return { error: "home.folderDepth" };

  let { page, slot } = to;
  if (slot === undefined) {
    const free = (row, p) => row.findIndex((key, i) =>
      key === "" && !reservedSlot(assignments, to.path, p, i));
    if (page === undefined) page = target.findIndex((row, p) => free(row, p) >= 0);
    if (!target[page] || (slot = free(target[page], page)) < 0)
      return { error: to.page === undefined && to.path.length ? "home.folderFull" : "home.destinationFull" };
  }
  const existing = target[page]?.[slot];
  if (existing === undefined || reservedSlot(assignments, to.path, page, slot)) return null;
  const same = target === locate(pages, from.path);
  if (same && page === from.page && slot === from.slot) return null;
  if (existing && (duplicate || !same)) return null;

  const next = structuredClone(pages);
  const row = locate(next, from.path)[from.page];
  const destination = locate(next, to.path)[page];
  const item = duplicate ? structuredClone(source) : row[from.slot];
  if (duplicate) renameCopy(item, pages);
  else row[from.slot] = destination[slot];
  destination[slot] = item;
  return { pages: next };
}

// Preserve the child-folder drop API used by the profile grid.
export function transferKey(pages, path, page, from, to, duplicate = false) {
  if (from === to || !isFolder(locate(pages, path)?.[page]?.[to])) return null;
  return transferTo(pages, { path, page, slot: from }, { path: [...path, [page, to]] }, duplicate);
}
