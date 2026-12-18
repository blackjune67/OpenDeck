// What a save would take away: existing functions that this draft replaces, clears, hides or deletes.
// The profile screen asks once before saving when this list is not empty.
//
// A function counts as lost only when it is gone from the whole draft. Swapping two keys, or
// moving a shortcut or folder elsewhere, keeps every function and is not reported. A first
// assignment to an empty slot loses nothing, and neither does "none" (a key or input that was off).
import { withHold } from "./pressActions.js";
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

// Compare taps and holds independently. Adding a hold never replaces the tap.
const shortAction = item => item?.long_press ? withHold(item, "") : item;
const longAction = item => item?.long_press || "";

function* actions(pages, action) {
  for (const row of pages) for (const item of row) {
    if (isFolder(item)) yield* actions(item.pages, action);
    const value = action(item);
    if (value && !isFolder(value)) yield value;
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
function lostHome(before, after, action) {
  if (!before || !after) return [];
  const left = counts(actions(after, action));
  const had = counts(actions(before, action));
  const out = [];
  (function walk(pages, path, folders) {
    for (const [page, row] of pages.entries()) {
      for (const [slot, item] of row.entries()) {
        if (isFolder(item)) walk(item.pages, [...path, [page, slot]], [...folders, item.name]);
        const from = action(item);
        if (!from || isFolder(from)) continue;
        const parent = itemAt(after, path);
        if (!parent) continue; // the enclosing folder went to the trash; reported there
        const to = action(parent.pages?.[page]?.[slot] ?? "");
        if (sameJson(from, to)) continue;
        if ((left.get(key(from)) || 0) >= (had.get(key(from)) || 0)) continue;
        left.set(key(from), (left.get(key(from)) || 0) + 1);
        out.push({ kind: action === longAction ? "homeHold" : "home", where: { folders, page, slot }, from, to });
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
    ...lostAssignments(profile.long_press, view.holds ?? profile.long_press).map(c => ({ ...c, kind: "hold" })),
    ...lostHome(profile.home_pages, pages, shortAction),
    ...lostHome(profile.home_pages, pages, longAction),
    ...covers.map((c) => ({ kind: "cover", ...c })),
    ...trashed.map((e) => ({ kind: "trash", ...deletionScope(e.folder) })),
    ...(view.emptied || []).map((e) => ({ kind: "purge", ...deletionScope(e.folder) })),
  ];
}
