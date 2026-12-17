// The choices of the layout migration preview (GET/POST api/deck/migration). The server plans
// and checks; this only keeps the user's choices consistent before they are sent.
//
// An entry is one covered first-home slot of a profile: { key, bucket, profile, slot, case,
// assigned, item, free?, pages?, reason? }. Cases: move, same, none (nothing to choose),
// none_over and both (a choice and, unless the item is shown again, a destination), hold
// (cannot move: apply is blocked until it is fixed), drop (cannot move and cannot be fixed:
// removed, shown in the preview).

export const needsChoice = (entry) => entry.case === "none_over" || entry.case === "both";
export const isHeld = (entry) => entry.case === "hold";

const owner = (e) => `${e.bucket}:${e.profile}`;
const at = (to) => `${to.page}:${to.slot}`;

// Every slot `entry` may move a value to, given the other choices: its profile's empty slots,
// then the first free slot of one new page after the last. A slot another choice of the same
// profile already took is left out.
export function destinations(entry, entries, choices) {
  const taken = new Set(
    entries
      .filter((e) => e.key !== entry.key && owner(e) === owner(entry) && choices[e.key]?.to)
      .map((e) => at(choices[e.key].to)),
  );
  const out = (entry.free || []).filter((to) => !taken.has(at(to))).map((to) => ({ ...to }));
  const page = entry.pages ?? 1;
  for (let slot = 0; slot < 10; slot++) {
    if (!taken.has(at({ page, slot }))) {
      out.push({ page, slot, new_page: true });
      break;
    }
  }
  return out;
}

// The first choice for every entry that needs one: the deck keeps doing what it does now.
// Format 1 (the first move): the key's action covers the slot, so it stays (or the slot stays
// empty for a key that is off) and the slot's item moves to the first free slot. Leftovers
// in format 2 (`leftover`): the deck already shows the slot's item and ignores the written-back
// key, so the item stays and the key's value moves (or a key that is off just goes).
// Entries are filled in order, so no two take the same slot.
export function defaultChoices(entries, { leftover = false } = {}) {
  const choices = {};
  for (const e of entries.filter(needsChoice)) {
    if (leftover && e.case === "none_over") {
      choices[e.key] = { keep: "show" };
      continue;
    }
    const [to] = destinations(e, entries, choices);
    choices[e.key] = { keep: leftover ? "item" : "assigned", to };
  }
  return choices;
}

// Change one choice. Moving a value elsewhere picks the first slot still free when the old one
// is gone or taken.
export function choose(entries, choices, key, keep) {
  const entry = entries.find((e) => e.key === key);
  if (keep === "show") return { ...choices, [key]: { keep } };
  const rest = { ...choices, [key]: { keep } };
  const options = destinations(entry, entries, rest);
  const old = choices[key]?.to;
  const to = old && options.find((o) => at(o) === at(old)) ? old : options[0];
  return { ...choices, [key]: { keep, to } };
}

export function moveTo(choices, key, to) {
  return { ...choices, [key]: { ...choices[key], to } };
}

// The POST body's resolutions: { keep, to?, new_page? } per entry that needs a choice.
export function resolutions(entries, choices) {
  const out = {};
  for (const e of entries.filter(needsChoice)) {
    const c = choices[e.key];
    if (!c) continue;
    if (c.keep === "show") out[e.key] = { keep: "show" };
    else out[e.key] = { keep: c.keep, to: { page: c.to.page, slot: c.to.slot }, ...(c.to.new_page ? { new_page: true } : {}) };
  }
  return out;
}

// Whether the choices can be sent: nothing is held and every choice that moves a value has a
// destination no other choice of the same profile shares.
export function ready(entries, choices) {
  if (entries.some(isHeld)) return false;
  const seen = new Set();
  for (const e of entries.filter(needsChoice)) {
    const c = choices[e.key];
    if (!c) return false;
    if (c.keep === "show") continue;
    if (!c.to) return false;
    const spot = `${owner(e)}@${at(c.to)}`;
    if (seen.has(spot)) return false;
    seen.add(spot);
  }
  return true;
}
