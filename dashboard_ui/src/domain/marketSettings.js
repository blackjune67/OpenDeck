// Catalogs and limits come from the settings schema. Keep invalid legacy data
// intact until this specific field is edited.
export const details = {
  movers: "market.movers_count", portfolio: "market.portfolio",
  sectors: "market.sectors", macro: "market.macro",
};

export function marketProblem(spec, value) {
  if (!Array.isArray(value)) return "must be a list of text";
  if (value.length < spec.min) return "select at least one item";
  if (value.length > spec.max) return "too many items";
  const seen = new Set();
  for (const item of value) {
    if (typeof item !== "string" || !item.trim()) return "empty or invalid item";
    if (seen.has(item)) return "duplicate item";
    seen.add(item);
    if (spec.path === "market.portfolio" && !/^[0-9]{6}$/.test(item)) return "expected six digits";
    if (spec.options && !spec.options.includes(item)) return "unknown selection";
  }
  return null;
}

export function effective(spec, value) {
  if (spec.type === "int")
    return Number.isInteger(value) && value >= spec.min && value <= spec.max ? value : spec.default;
  if (!Array.isArray(value)) return spec.default;
  if (!spec.options) return value;
  const known = [...new Set(value.filter((id) => spec.options.includes(id)))];
  return known.length ? known : spec.default;
}

export function move(items, from, to) {
  if (from === to || from < 0 || to < 0 || from >= items.length || to >= items.length) return items;
  const next = [...items];
  next.splice(to, 0, ...next.splice(from, 1));
  return next;
}

export function toggle(items, id, spec) {
  if (items.includes(id)) return items.length <= (spec.min || 0) ? items : items.filter((item) => item !== id);
  return items.length >= spec.max ? items : [...items, id];
}

export function sectorChoices(source, defaults, saved, selected, query) {
  const terms = [...(source?.names || []), ...defaults, ...(Array.isArray(saved) ? saved : []), ...selected];
  const q = query.trim().toLowerCase();
  return [...new Set(terms)].filter((item) => typeof item === "string" && item && item.toLowerCase().includes(q));
}
