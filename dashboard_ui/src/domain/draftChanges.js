// What a save would take away: existing functions that this draft replaces, clears, hides or deletes.
// The profile screen asks once before saving when this list is not empty.
//
// A function counts as lost only when it is gone from the whole draft. Swapping two keys, or
// moving a shortcut or folder elsewhere, keeps every function and is not reported. A first
// assignment to an empty slot loses nothing, and neither does "none" (a key or input that was off).
import { isFolder } from "./folderTransfer.js";
import { deletionScope } from "./folderTrash.js";
import { coveredSlots, sameJson } from "./profileDraft.js";

const key = (v) => JSON.stringify(v);
function counts(values) {
  const m = new Map();
  for (const v of values) m.set(key(v), (m.get(key(v)) || 0) + 1);
  return m;
}

// Fixed assignments (keys, or buttons and knobs): { slot, from, to } for each lost function.
function lostAssignments(before = {}, after = {}) {
  const set = (v) => !!v && v !== "none";
  const left = counts(Object.values(after).filter(set));
  const had = counts(Object.values(before).filter(set));
  const out = [];
  for (const [slot, from] of Object.entries(before)) {
    const to = after[slot];
    if (!set(from) || sameJson(from, to)) continue;
    // Fewer copies of this function remain than before: this slot is one that lost it.
    if ((left.get(key(from)) || 0) >= (had.get(key(from)) || 0)) continue;
    left.set(key(from), (left.get(key(from)) || 0) + 1);
    out.push({ kind: "assign", slot, from, to: to ?? "" });
  }
  return out;
}

// Every non-folder home entry with where it sits: [{ where, item }].
// where = { folders: [names of enclosing folders], page, slot }.
function* leaves(pages, folders = []) {
  for (const [page, row] of (pages || []).entries()) {
    for (const [slot, item] of row.entries()) {
      if (isFolder(item)) yield* leaves(item.pages, [...folders, item.name]);
      else if (item) yield { where: { folders, page, slot }, item };
    }
  }
}

function itemAt(pages, path) {
  let node = { pages };
  for (const [p, i] of path) {
    node = node?.pages?.[p]?.[i];
    if (!isFolder(node)) return undefined;
  }
  return node;
}

// Home shortcuts and features that are no longer anywhere on the home screen or in a folder.
function lostHome(before, after) {
  if (!before || !after) return [];
  const left = counts(Array.from(leaves(after), (l) => l.item));
  const had = counts(Array.from(leaves(before), (l) => l.item));
  const out = [];
  (function walk(pages, path, folders) {
    for (const [page, row] of pages.entries()) {
      for (const [slot, from] of row.entries()) {
        if (isFolder(from)) { walk(from.pages, [...path, [page, slot]], [...folders, from.name]); continue; }
        if (!from) continue;
        const parent = itemAt(after, path);
        if (!parent) continue; // the enclosing folder went to the trash; reported there
        const to = parent.pages?.[page]?.[slot] ?? "";
        if (sameJson(from, to)) continue;
        if ((left.get(key(from)) || 0) >= (had.get(key(from)) || 0)) continue;
        left.set(key(from), (left.get(key(from)) || 0) + 1);
        out.push({ kind: "home", where: { folders, page, slot }, from, to });
      }
    }
  })(before, [], []);
  return out;
}

export function draftChanges(view, profile) {
  if (!view || !profile) return [];
  const pages = view.pages || profile.home_pages;
  const savedTrash = profile.folder_trash || [];
  const trashed = (view.trash || []).filter((e) => !savedTrash.some((s) => s.id === e.id));
  const covers = coveredSlots(view.assignments, pages?.[0])
    .filter((c) => !coveredSlots(profile.assignments, profile.home_pages?.[0]).some((s) => s.i === c.i && sameJson(s.item, c.item)));
  return [
    ...lostAssignments(profile.assignments, view.assignments),
    ...lostAssignments(profile.physical, view.global),
    ...lostHome(profile.home_pages, pages),
    ...covers.map((c) => ({ kind: "cover", ...c })),
    ...trashed.map((e) => ({ kind: "trash", ...deletionScope(e.folder) })),
    ...(view.emptied || []).map((e) => ({ kind: "purge", ...deletionScope(e.folder) })),
  ];
}
