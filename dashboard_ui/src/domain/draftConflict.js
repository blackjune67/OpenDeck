// Comparing a draft with the profile it started from and the latest stored one, in units a
// user can choose between after a save conflict: one key or input assignment, the clock
// style, the home layout (all pages and folders), and the folder trash.
// Profiles use the server shape ({ assignments, physical, clock_style, home_pages,
// folder_trash }); drafts the editor shape ({ assignments, global, clockStyle?, pages?, trash? }).
import { sameJson } from "./profileDraft.js";

const CLASSIC = "classic";

// Every unit of a profile, in draft shape.
export const asDraft = (profile) => ({
  assignments: profile.assignments || {},
  global: profile.physical || {},
  holds: profile.long_press || {},
  clockStyle: profile.clock_style ?? CLASSIC,
  pages: profile.home_pages,
  trash: profile.folder_trash || [],
});

// A draft's units, taking whatever it leaves out from the profile it started from.
const filled = (draft, origin) => {
  const base = asDraft(origin);
  return {
    assignments: draft.assignments ?? base.assignments,
    global: draft.global ?? base.global,
    holds: draft.holds ?? base.holds,
    clockStyle: draft.clockStyle ?? base.clockStyle,
    pages: draft.pages ?? base.pages,
    trash: draft.trash ?? base.trash,
  };
};

const value = (units, id) => {
  const [kind, ...rest] = id.split(":");
  const slot = rest.join(":");
  if (kind === "key") return units.assignments[slot];
  if (kind === "input") return units.global[slot];
  if (kind === "hold") return units.holds[slot];
  if (kind === "clock") return units.clockStyle;
  if (kind === "home") return units.pages;
  return units.trash;
};

// The units that differ between a and b (both in full draft shape): ["key:btn:3", "input:phys:0", "clock", "home", "trash"].
function unitsBetween(a, b) {
  const keys = (x, y) => [...new Set([...Object.keys(x), ...Object.keys(y)])].filter((k) => !sameJson(x[k], y[k]));
  return [
    ...keys(a.assignments, b.assignments).map((slot) => `key:${slot}`),
    ...keys(a.holds, b.holds).map((slot) => `hold:${slot}`),
    ...keys(a.global, b.global).map((slot) => `input:${slot}`),
    ...(a.clockStyle !== b.clockStyle ? ["clock"] : []),
    ...(!sameJson(a.pages, b.pages) ? ["home"] : []),
    ...(!sameJson(a.trash, b.trash) ? ["trash"] : []),
  ];
}

// Every folder restoreId anywhere in a value.
function restoreIds(v, out = new Set()) {
  if (Array.isArray(v)) v.forEach((x) => restoreIds(x, out));
  else if (v && typeof v === "object") {
    if (typeof v.restoreId === "string") out.add(v.restoreId);
    Object.values(v).forEach((x) => restoreIds(x, out));
  }
  return out;
}

// Did a side move a folder between the layout and the folder trash (a delete or a restore)?
// Then the home layout and the trash are one change: taking mine for one and the latest for
// the other would leave the folder in neither place, or in both. It counts for either side:
// a folder deleted elsewhere is in the latest trash and not in its layout, so my layout with
// the latest trash would hold it twice.
function movesFolders(start, edit) {
  // A deleted page also moves the original restore addresses of existing entries.
  const original = new Map((start.trash || []).map(e => [e.id, e]));
  for (const entry of edit.trash) {
    const old = original.get(entry.id);
    if (!old || old.parentId !== entry.parentId || old.page !== entry.page || old.pageRemoved !== entry.pageRemoved) return true;
  }
  const after = new Set(edit.trash.map(e => e.id));
  const inLayout = restoreIds(edit.pages);
  // A trash entry gone because its folder came back; one deleted for good is not.
  return (start.trash || []).some((e) => !after.has(e.id) && (!e.folder?.restoreId || inLayout.has(e.folder.restoreId)));
}

// Units that must be chosen together, as groups of unit ids.
const LINKED = [["home", "trash"]];

// What a save conflict looks like: { mine, theirs, both, landed, linked }.
// mine: units the draft changed; theirs: units changed elsewhere since the draft started;
// both: changed on both sides to different values; landed: every change of mine is
// already stored as is (a lost response, or the same edit made twice), so nothing is lost;
// linked: groups of mine that are applied again together or not at all.
export function conflict(origin, latest, draft) {
  const start = asDraft(origin);
  const now = asDraft(latest);
  const edit = filled(draft, origin);
  const mine = unitsBetween(start, edit);
  const theirs = unitsBetween(start, now);
  const both = mine.filter((id) => theirs.includes(id) && !sameJson(value(edit, id), value(now, id)));
  const landed = mine.every((id) => sameJson(value(edit, id), value(now, id)));
  const linked = movesFolders(start, edit) || movesFolders(start, now)
    ? LINKED.filter((g) => g.some((id) => mine.includes(id)))
    : [];
  return { mine, theirs, both, landed, linked };
}

// The choice with every linked group made whole: choosing one unit of a group chooses all.
export function withLinked(chosen, linked = []) {
  const out = new Set(chosen);
  for (const group of linked) if (group.some((id) => out.has(id))) group.forEach((id) => out.add(id));
  return [...out];
}

// A new draft on top of the latest profile with the chosen units of mine applied again.
// Units linked by a folder delete or restore are applied together (see conflict).
export function reapply(origin, latest, draft, picked) {
  const edit = filled(draft, origin);
  const start = asDraft(origin);
  const linked = movesFolders(start, edit) || movesFolders(start, asDraft(latest)) ? LINKED : [];
  const chosen = withLinked(picked, linked);
  const next = { assignments: { ...(latest.assignments || {}) }, global: { ...(latest.physical || {}) } };
  if (latest.long_press) next.holds = { ...latest.long_press };
  for (const id of chosen) {
    const [kind, ...rest] = id.split(":");
    const slot = rest.join(":");
    if (kind === "key" || kind === "input" || kind === "hold") {
      const target = kind === "hold" ? (next.holds ??= {}) : kind === "key" ? next.assignments : next.global;
      const v = value(edit, id);
      if (v === undefined) delete target[slot];
      else target[slot] = v;
    } else if (kind === "clock") next.clockStyle = edit.clockStyle;
    else if (kind === "home") next.pages = edit.pages;
    else if (kind === "trash") {
      // A coordinate adjustment must not bring back an entry purged elsewhere.
      // Keep local additions and any actual restores that our layout supersedes.
      const original = new Set(start.trash.map(entry => entry.id));
      const remaining = new Set((latest.folder_trash || []).map(entry => entry.id));
      const restored = restoreIds(latest.home_pages);
      next.trash = edit.trash.filter(entry => !original.has(entry.id) || remaining.has(entry.id) ||
        restored.has(entry.folder?.restoreId));
      next.pages ??= latest.home_pages;
    }
  }
  return next;
}
