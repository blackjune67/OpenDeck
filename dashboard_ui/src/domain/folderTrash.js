import { isFolder } from "./folderTransfer.js";

function* tree(folder) {
  yield folder;
  for (const page of folder.pages) {
    for (const key of page) if (isFolder(key)) yield* tree(key);
  }
}

export function deletionScope(folder) {
  let folders = 0, buttons = 0;
  for (const node of tree(folder)) {
    if (node !== folder) folders++;
    for (const page of node.pages) {
      for (const key of page) if (key && !isFolder(key)) buttons++;
    }
  }
  return { name: folder.name, folders, buttons };
}

// newId makes the trash entry id and, when needed, the parent folder's restoreId.
export function trashFolder(pages, trash, path, page, slot, newId) {
  const next = structuredClone(pages);
  const parent = path.reduce((node, [p, i]) => node.pages[p][i], { pages: next });
  const folder = parent.pages[page][slot];
  // A parent can be renamed or moved while its child is in trash.
  const parentId = path.length ? (parent.restoreId ??= newId()) : null;
  parent.pages[page][slot] = "";
  return { pages: next, trash: [...trash, { id: newId(), parentId, page, slot, folder }] };
}

export function restorePlan(pages, assignments, entry) {
  const home = { pages };
  const parent = entry.parentId === null ? home :
    pages.flat().find(key => isFolder(key) && key.restoreId === entry.parentId);
  if (!parent) return { error: "bin.parentMissing" };

  const free = (p, i) => parent.pages[p]?.[i] === "" &&
    !(parent === home && p === 0 && assignments[`btn:${i}`]);
  let { page, slot } = entry;
  const alternate = !!entry.pageRemoved || !free(page, slot);
  if (alternate) {
    page = parent.pages.findIndex((row, p) => row.some((_, i) => free(p, i)));
    if (page < 0) return { error: "bin.full" };
    slot = parent.pages[page].findIndex((_, i) => free(page, i));
  }
  const used = new Set(Array.from(tree(home), node => node.name));
  const conflicts = Array.from(tree(entry.folder), node => node.name).filter(name => used.has(name));
  return { page, slot, alternate, parent: parent.name, conflicts };
}

export function restoreFolder(pages, trash, assignments, entry, names) {
  const next = structuredClone(pages);
  const plan = restorePlan(next, assignments, entry);
  if (plan.error) return plan;
  const folder = structuredClone(entry.folder);
  const used = new Set(Array.from(tree({ pages }), node => node.name));
  for (const node of tree(folder)) {
    const index = plan.conflicts.indexOf(node.name);
    if (index >= 0) node.name = names[index]?.trim();
    if (!node.name || used.has(node.name)) return { error: "home.duplicate" };
    used.add(node.name);
  }
  const target = entry.parentId === null ? next :
    next.flat().find(key => isFolder(key) && key.restoreId === entry.parentId).pages;
  target[plan.page][plan.slot] = folder;
  return { pages: next, trash: trash.filter(item => item.id !== entry.id) };
}
