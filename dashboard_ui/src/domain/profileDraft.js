// The profile screen's unsaved draft, shared by the home tab and the keys tab.
// A draft is null until the first edit; then it holds the combined state of both tabs:
// { assignments, global, clockStyle?, pages?, trash?, emptied?, quickPages?, iconMap? }.
// iconMap, quickPages and emptied are preview/UI state and never reach the PUT body.
import { IDENTITY, WIDE_KEY, isSet } from "./deckSlots.js";

export const sameJson = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// What the screen shows: the draft, or the server's profile as it is.
export const viewOf = (draft, profile) => draft || { assignments: profile.assignments, global: profile.physical };

// The draft to edit: the draft, or a fresh copy of the server's profile.
export const draftBase = (draft, profile) =>
  draft || { assignments: { ...profile.assignments }, global: { ...profile.physical } };

const changedClock = (draft, profile) =>
  draft.clockStyle !== undefined && draft.clockStyle !== (profile.clock_style ?? "classic");

export const isDirty = (draft, profile) =>
  !!draft && !!profile &&
  (changedClock(draft, profile) || !sameJson(draft.assignments, profile.assignments) || !sameJson(draft.global, profile.physical) ||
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

// ---- 키 끌어 옮기기: 두 키의 지정 기능을 맞바꾼다. 덱이 홈 화면이면 홈 바로 가기 자리도 함께 ----
// ctx = { view, onHome, home } where home is the first home page row.
// Moved verbatim: the home-layout branch is joined to the earlier conditions by a separate ||.
// Whether that is intended is a separate question.
export const canDrop = ({ view, onHome, home }, a, b) =>
  !(a === WIDE_KEY && view.assignments[`btn:${b}`]?.type === "app") &&
  !(b === WIDE_KEY && view.assignments[`btn:${a}`]?.type === "app") &&
  a !== b && a != null && (isSet(view.assignments[`btn:${a}`]) || isSet(view.assignments[`btn:${b}`]) ||
    (onHome && a < 10 && b < 10 && (!!home[a] || !!home[b])));

export const movable = ({ view, onHome, home }, i) => isSet(view.assignments[`btn:${i}`]) || (onHome && i < 10 && !!home[i]);

// Swap keys a and b. ctx adds pages (all home pages). Returns the next draft, or null if not allowed.
export function swapKeys(base, ctx, a, b) {
  if (!canDrop(ctx, a, b)) return null;
  const { onHome, home, pages } = ctx;
  const A = `btn:${a}`, B = `btn:${b}`;
  const assignments = { ...base.assignments };
  const va = assignments[A], vb = assignments[B];
  delete assignments[A];
  delete assignments[B];
  if (vb !== undefined) assignments[A] = vb;
  if (va !== undefined) assignments[B] = va;
  const next = { ...base, assignments };
  if (onHome && a < 10 && b < 10) {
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
export const saveBody = ({ view, profile, profileId, extra, newId }) => ({
  profile_id: profileId,
  clock_style: changedClock(view, profile) ? view.clockStyle : undefined,
  assignments: sameJson(view.assignments, profile.assignments) ? undefined : view.assignments,
  home_pages: view.pages && identifyFolders(view.pages, newId),
  folder_trash: view.trash,
  global_assignments: extra ? Object.fromEntries(Object.entries(view.global).filter(([k, v]) => profile.physical[k] !== v)) : {},
});
