// The profile screen's unsaved draft, shared by the home tab and the keys tab.
// A draft is null until the first edit; then it holds the combined state of both tabs:
// { assignments, global, holds?, clockStyle?, pages?, trash?, emptied?, quickPages?, iconMap? }.
// iconMap, quickPages and emptied are preview/UI state and never reach the PUT body.
import { tapOf } from "./pressActions.js";
import { IDENTITY, WIDE_KEY, isSet } from "./deckSlots.js";

export const sameJson = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// What the screen shows: the draft, or the server's profile as it is.
export const viewOf = (draft, profile) => draft || { assignments: profile.assignments, global: profile.physical, ...(profile.long_press && { holds: profile.long_press }) };

// The draft to edit: the draft, or a fresh copy of the server's profile.
export const draftBase = (draft, profile) =>
  draft || { assignments: { ...profile.assignments }, global: { ...profile.physical }, ...(profile.long_press && { holds: { ...profile.long_press } }) };

const changedHolds = (draft, profile) => draft.holds && !sameJson(draft.holds, profile.long_press || {});

const changedClock = (draft, profile) =>
  draft.clockStyle !== undefined && draft.clockStyle !== (profile.clock_style ?? "classic");

export const isDirty = (draft, profile) =>
  !!draft && !!profile &&
  (changedClock(draft, profile) || changedHolds(draft, profile) ||
    !sameJson(draft.assignments, profile.assignments) || !sameJson(draft.global, profile.physical) ||
    (draft.trash && !sameJson(draft.trash, profile.folder_trash || [])) ||
    (!!draft.pages && !sameJson(draft.pages, profile.home_pages)));

export function setSlot(base, slot, v) {
  const isGlobal = slot.startsWith("phys:") || slot.startsWith("knob:");
  if (isGlobal) return { ...base, global: { ...base.global, [slot]: v } };
  const assignments = { ...base.assignments };
  if (v) assignments[slot] = v;
  else delete assignments[slot];
  return { ...base, assignments };
}

// 노브 회전처럼 여러 물리 입력(knob:/phys:)을 한 번의 편집으로 바꾼다 (되돌리기·저장도 한 번에)
export const setSlots = (base, updates) => ({ ...base, global: { ...base.global, ...updates } });

// Home slots that a profile key covers. A profile key (assignments["btn:i"], "none" included)
// wins over the first home page's keys 1–10 on the device, so the folder, app or shortcut
// under it stays saved but cannot be pressed. Returns [{ i, item, value }].
export function coveredSlots(assignments, home) {
  return (home || []).slice(0, 10).flatMap((item, i) => {
    const value = assignments?.[`btn:${i}`];
    return tapOf(item) && value ? [{ i, item: tapOf(item), value }] : [];
  });
}

// Which screen and mode belong to the deck's live place: see deckView.js.
export { displayContext } from "./deckView.js";

export const canDrop = ({ view, onHome, home }, a, b) =>
  onHome && a !== b && a != null &&
  !(a === WIDE_KEY && view.assignments[`btn:${b}`]?.type === "app") &&
  !(b === WIDE_KEY && view.assignments[`btn:${a}`]?.type === "app") &&
  (isSet(view.assignments[`btn:${a}`]) || isSet(view.assignments[`btn:${b}`]) ||
    (a < 10 && b < 10 && (!!home[a] || !!home[b])));

export const movable = ({ view, onHome, home }, i) =>
  onHome && (isSet(view.assignments[`btn:${i}`]) || (i < 10 && !!home[i]));

// Swap keys a and b. ctx adds pages (all home pages). Returns the next draft, or null if not allowed.
export function swapKeys(base, ctx, a, b) {
  if (!canDrop(ctx, a, b)) return null;
  const { home, pages } = ctx;
  const A = `btn:${a}`, B = `btn:${b}`;
  const assignments = { ...base.assignments };
  const va = assignments[A], vb = assignments[B];
  delete assignments[A];
  delete assignments[B];
  if (vb !== undefined) assignments[A] = vb;
  if (va !== undefined) assignments[B] = va;
  const next = { ...base, assignments };
  if (a < 10 && b < 10) {
    const h = [...home];
    [h[a], h[b]] = [h[b], h[a]];
    const m = [...(base.iconMap || IDENTITY)];
    [m[a], m[b]] = [m[b], m[a]];
    next.pages = [h, ...pages.slice(1)];
    next.iconMap = m;
  }
  return next;
}

// Keep an identity through moves and renames, including folders that have
// never had a child restored. Duplicate actions discard the source identity.
// newId is passed in so this stays free of crypto.
export function identifyFolders(pages, newId) {
  return pages.map((row) => row.map((key) => key?.pages ? {
    ...key, restoreId: key.restoreId ?? newId(),
    pages: identifyFolders(key.pages, newId),
  } : key));
}

// The PUT api/deck/assignments body. Fields left undefined are dropped by JSON.stringify:
// unchanged assignments, untouched home pages and an untouched folder trash are not sent.
// `profile` is the profile the draft started from and `baseToken` its save base, so the
// server refuses the save if the stored profile changed since. The profile is always named.
export const saveBody = ({ view, profile, profileId, extra, newId, baseToken }) => ({
  profile_id: profileId,
  base_token: baseToken ?? undefined,
  clock_style: changedClock(view, profile) ? view.clockStyle : undefined,
  ...(changedHolds(view, profile) && { long_press: view.holds }),
  assignments: sameJson(view.assignments, profile.assignments) ? undefined : view.assignments,
  home_pages: view.pages && identifyFolders(view.pages, newId),
  folder_trash: view.trash,
  global_assignments: extra ? Object.fromEntries(Object.entries(view.global).filter(([k, v]) => profile.physical[k] !== v)) : {},
});
