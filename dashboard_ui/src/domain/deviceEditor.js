// Rules of the one device-shaped editor: what a selected input edits and how far it reaches.
// Keys 1–10 belong to the page on screen (home or a folder), 11–14 to the whole profile's home
// and folders, buttons and knobs (D200X only) to the profile. Feature screens lock all 14 keys.
import { WIDE_KEY, isSet } from "./deckSlots.js";
import { presets } from "./quickSetup.js";

// The layout format this dashboard edits. Format 1 keeps device actions for keys 1–10 as
// profile keys over the first home page; format 2 keeps them in the layout of any page.
export const LAYOUT_FORMAT = 2;
export const layoutFormat = (deck) => deck?.layout_format ?? 1;

// Home ids the folder editor's function list names itself; any other string in a layout slot
// is a device action (format 2).
export const HOME_ITEM_IDS = new Set([
  "summary", "limits", "machines", "stocks", "agents", ...presets["미디어"], "page_prev", "page_next", "up", "home",
]);
export const isLayoutAction = (item) => typeof item === "string" && item !== "" && !HOME_ITEM_IDS.has(item);

const index = (slot) => Number(slot.split(":")[1]);

// selected: "btn:3", "phys:0", "knob:1:press"…; place: { path, page, feature }.
// Returns { kind: "slot" | "shared" | "input" | "locked" | "hidden", ... }.
export function slotScope(selected, { path = [], page = 0, feature = null } = {}, extra = false, assignments = {}) {
  if (selected.startsWith("phys:") || selected.startsWith("knob:")) {
    return extra === true ? { kind: "input", scope: "profile" } : { kind: "hidden" };
  }
  if (feature != null) return { kind: "locked" };
  const i = index(selected);
  if (i >= 10) return { kind: "shared", scope: "shared", wide: i === WIDE_KEY };
  const firstHome = !path.length && page === 0;
  return { kind: "slot", scope: "page", firstHome, legacy: firstHome && !!assignments[selected] };
}

// Keys 11–14 trade places only among themselves. The wide key cannot hold an app, and two
// keys that both use the page default have nothing to trade.
export function sharedSwap(assignments, a, b, holds) {
  if (a === b || a < 10 || b < 10 || a > WIDE_KEY || b > WIDE_KEY) return false;
  const A = assignments[`btn:${a}`], B = assignments[`btn:${b}`];
  if ((a === WIDE_KEY && B?.type === "app") || (b === WIDE_KEY && A?.type === "app")) return false;
  return isSet(A) || isSet(B) || !!holds?.[`btn:${a}`] || !!holds?.[`btn:${b}`];
}

// 1–10 and 11–14 apply to different places, so a drag between them is refused.
export const crossScope = (a, b) => (a < 10) !== (b < 10);

export function swapShared(base, a, b) {
  if (!sharedSwap(base.assignments, a, b, base.holds)) return null;
  const A = `btn:${a}`, B = `btn:${b}`;
  const swap = (map) => {
    const next = { ...map };
    delete next[A];
    delete next[B];
    if (map[B] !== undefined) next[A] = map[B];
    if (map[A] !== undefined) next[B] = map[A];
    return next;
  };
  return { ...base, assignments: swap(base.assignments), ...(base.holds && { holds: swap(base.holds) }) };
}

// In format 2 any slot of any page may hold an action, unless it holds a folder or an app.
export const offersLayoutActions = (item) => !item || isLayoutAction(item);

// Until the layout migration, a device action on keys 1–10 is the old fixed-key format: it
// exists only on the first home page and covers the slot under it. Such an action is offered
// where it covers nothing (an empty slot) or already exists (to change or clear it).
export const offersActions = (item, assignments, { path = [], page = 0 }, i) =>
  !path.length && page === 0 && i < 10 && (!item || !!assignments[`btn:${i}`]);
