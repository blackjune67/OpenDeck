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
  if (kind === "clock") return units.clockStyle;
  if (kind === "home") return units.pages;
  return units.trash;
};

// The units that differ between a and b (both in full draft shape): ["key:btn:3", "input:phys:0", "clock", "home", "trash"].
function unitsBetween(a, b) {
  const keys = (x, y) => [...new Set([...Object.keys(x), ...Object.keys(y)])].filter((k) => !sameJson(x[k], y[k]));
  return [
    ...keys(a.assignments, b.assignments).map((slot) => `key:${slot}`),
    ...keys(a.global, b.global).map((slot) => `input:${slot}`),
    ...(a.clockStyle !== b.clockStyle ? ["clock"] : []),
    ...(!sameJson(a.pages, b.pages) ? ["home"] : []),
    ...(!sameJson(a.trash, b.trash) ? ["trash"] : []),
  ];
}

// What a save conflict looks like: { mine, theirs, both, landed }.
// mine: units the draft changed; theirs: units changed elsewhere since the draft started;
// both: changed on both sides to different values; landed: every change of mine is
// already stored as is (a lost response, or the same edit made twice), so nothing is lost.
export function conflict(origin, latest, draft) {
  const start = asDraft(origin);
  const now = asDraft(latest);
  const edit = filled(draft, origin);
  const mine = unitsBetween(start, edit);
  const theirs = unitsBetween(start, now);
  const both = mine.filter((id) => theirs.includes(id) && !sameJson(value(edit, id), value(now, id)));
  const landed = mine.every((id) => sameJson(value(edit, id), value(now, id)));
  return { mine, theirs, both, landed };
}

// A new draft on top of the latest profile with the chosen units of mine applied again.
export function reapply(origin, latest, draft, chosen) {
  const edit = filled(draft, origin);
  const next = { assignments: { ...(latest.assignments || {}) }, global: { ...(latest.physical || {}) } };
  for (const id of chosen) {
    const [kind, ...rest] = id.split(":");
    const slot = rest.join(":");
    if (kind === "key" || kind === "input") {
      const target = kind === "key" ? next.assignments : next.global;
      const v = value(edit, id);
      if (v === undefined) delete target[slot];
      else target[slot] = v;
    } else if (kind === "clock") next.clockStyle = edit.clockStyle;
    else if (kind === "home") next.pages = edit.pages;
    else if (kind === "trash") { next.trash = edit.trash; next.pages ??= latest.home_pages; }
  }
  return next;
}
