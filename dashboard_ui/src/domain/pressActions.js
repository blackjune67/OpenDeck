// Layout keys carry their hold when moved, duplicated or restored. Plain taps
// retain the existing storage format until a hold is actually assigned.
export const tapOf = (item) => item?.type === "press" ? item.tap : item;

export function withHold(item, action) {
  const tap = tapOf(item);
  if (typeof tap === "string") return action ? { long_press: action, tap, type: "press" } : tap;
  const { long_press, ...rest } = tap;
  return action ? { ...rest, long_press: action } : rest;
}

// Only shared display keys (11–14) store the hold on the profile.
export function setHold(base, slot, value) {
  const holds = { ...base.holds };
  if (value) holds[slot] = value;
  else delete holds[slot];
  return { ...base, holds };
}

export const wideHoldUp = (assignments, holds) =>
  holds?.["btn:13"] ? holds["btn:13"] === "up" : !assignments?.["btn:13"];
