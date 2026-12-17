// The settings screen's rules, kept apart from React so they can be tested alone:
// which tab and section each setting is shown in, which switch a setting depends on,
// what has changed against the values the edit started from, and the checks the
// browser can make before the server sees a value.
//
// The server's schema (src/dashboard/schema.json) stays the source of truth for paths,
// types, defaults and ranges. Everything here is presentation: a setting the table
// does not know still appears, in the tab of its server group.

// Tabs in display order. `groups` are the server groups whose unknown settings land here.
export const TABS = [
  { id: "general", icon: "sliders", groups: ["general"] },
  { id: "device", icon: "cpu", groups: ["device"] },
  { id: "dashboard", icon: "activity", groups: ["server"] },
  { id: "agents", icon: "sparkles", groups: ["agents"] },
  { id: "machines", icon: "layers", groups: ["machines"] },
  { id: "studio", icon: "folder", groups: ["studio"] },
  { id: "market", icon: "hash", groups: ["market"] },
  { id: "sound", icon: "zap", groups: ["sound"] },
  { id: "integrations", icon: "plus", groups: ["extras"] },
];

// Known settings, in display order inside their tab.
//   advanced: shown in the collapsed "Advanced" section
//   dependsOn: a bool setting that must be on for this one to be editable
//   widget: a control other than the type's default
//   unit: a unit shown after a number
//   restart: takes effect the next time OpenDeck starts
//   inactive: saved but not used by OpenDeck yet (README "Known limitations")
export const META = {
  ui_lang: { tab: "general" },
  screensaver_min: { tab: "general", unit: "min", inactive: true },
  screensaver_scene: { tab: "general", inactive: true },
  aquarium_fish: { tab: "general", inactive: true },

  device_brightness: { tab: "device", widget: "segmented" },
  device_model: { tab: "device" },
  "device.vid": { tab: "device", advanced: true, restart: true },
  "device.pid": { tab: "device", advanced: true, restart: true },
  "device.interface": { tab: "device", advanced: true, restart: true },
  "d200x_wire.phys_base": { tab: "device", advanced: true },
  "d200x_wire.knob_base": { tab: "device", advanced: true },
  debug_input: { tab: "device", advanced: true },

  "dashboard_web.enabled": { tab: "dashboard", restart: true },
  "dashboard_web.port": { tab: "dashboard", restart: true },
  log_level: { tab: "dashboard", advanced: true },

  agent_source: { tab: "agents", inactive: true },
  "hooks.hosts": { tab: "agents", widget: "chips" },

  machines: { tab: "machines" },
  external_drives: { tab: "machines" },

  // The studio host and paths are used even with the switch off once a host is set
  // (src/integrations/worktrees.rs), so they do not depend on it.
  "studio.enabled": { tab: "studio" },
  "studio.host": { tab: "studio" },
  "studio.tower_space": { tab: "studio" },
  "studio.tower_main_tab": { tab: "studio", inactive: true },
  "studio.lead_pane": { tab: "studio" },
  "studio.worktree_globs": { tab: "studio", widget: "chips" },

  "market.enabled": { tab: "market" },
  "market.portfolio": { tab: "market", widget: "chips", dependsOn: "market.enabled" },
  "market.sectors": { tab: "market", widget: "chips", dependsOn: "market.enabled" },

  "sound.enabled": { tab: "sound", inactive: true },
  "sound.volume": { tab: "sound", widget: "percent", dependsOn: "sound.enabled", inactive: true },

  "codex.enabled": { tab: "integrations", connection: "usage" },
  "agy.enabled": { tab: "integrations", connection: "usage" },
  "agy.host": { tab: "integrations", connection: "agyHost" },
  "flow.enabled": { tab: "integrations", connection: "usage", inactive: true },
  "higgsfield.enabled": { tab: "integrations", connection: "usage", inactive: true },
  "parcels.enabled": { tab: "integrations", connection: "parcels" },
};

const ORDER = Object.keys(META);

// The tabs to show for a schema: each { id, icon, known, items, advanced } where items and
// advanced are schema entries. A setting missing from META joins the tab that lists its
// server group, or a tab named after that group. Every schema entry appears exactly once.
export function buildTabs(schema) {
  const tabs = TABS.map((t) => ({ ...t, known: true, items: [], advanced: [] }));
  const byId = new Map(tabs.map((t) => [t.id, t]));
  const rank = (p) => (p in META ? ORDER.indexOf(p) : ORDER.length);
  const sorted = [...schema].sort((a, b) => rank(a.path) - rank(b.path));
  for (const spec of sorted) {
    const meta = META[spec.path];
    let tab = meta && byId.get(meta.tab);
    if (!tab) tab = tabs.find((t) => t.groups?.includes(spec.group));
    if (!tab) {
      tab = { id: spec.group, icon: "sliders", groups: [spec.group], known: false, items: [], advanced: [] };
      tabs.push(tab);
      byId.set(tab.id, tab);
    }
    (meta?.advanced ? tab.advanced : tab.items).push(spec);
  }
  return tabs.filter((t) => t.items.length || t.advanced.length);
}

// Where a path is shown: { tab, advanced }.
export function placeOf(tabs, path) {
  for (const t of tabs) {
    if (t.items.some((s) => s.path === path)) return { tab: t.id, advanced: false };
    if (t.advanced.some((s) => s.path === path)) return { tab: t.id, advanced: true };
  }
  return null;
}

export const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// The draft after setting one value: a value equal to the starting one leaves the draft.
export function withValue(draft, base, path, value) {
  const next = { ...draft };
  if (same(value, base[path])) delete next[path];
  else next[path] = value;
  return next;
}

// The paths whose current values differ from the base the edit started from.
export function changedPaths(base, current, paths) {
  return paths.filter((p) => !same(base[p], current[p]));
}

// The setting this one waits for, when that switch is off in the given values.
export function blockedBy(path, values) {
  const on = META[path]?.dependsOn;
  return on && values[on] !== true ? on : null;
}

// A browser-side check before saving, worded like the server's errors so the same
// translations apply. Returns null when the value is fine.
export function validate(spec, value) {
  if (spec.type === "int" || spec.type === "number") {
    if (value === "" || value === null || value === undefined || typeof value !== "number" || Number.isNaN(value))
      return spec.type === "int" ? "must be an integer" : "must be a number";
    if (spec.type === "int" && !Number.isInteger(value)) return "must be an integer";
    if (spec.min !== undefined && value < spec.min) return `must be >= ${spec.min}`;
    if (spec.max !== undefined && value > spec.max) return `must be <= ${spec.max}`;
    return null;
  }
  if (spec.type === "object_list" && Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      for (const f of spec.fields || []) {
        const problem = validate(f, value[i]?.[f.path]);
        if (problem) return `item ${i + 1} ${f.path}: ${problem}`;
      }
    }
  }
  return null;
}

// Problems for every changed path: { path: message }.
export function draftProblems(schema, draft) {
  const out = {};
  for (const spec of schema) {
    if (!(spec.path in draft)) continue;
    const problem = validate(spec, draft[spec.path]);
    if (problem) out[spec.path] = problem;
  }
  return out;
}

// Adds one chip to a list: trims it and skips empty text and duplicates.
export function addChip(list, text) {
  const item = String(text).trim();
  if (!item || list.includes(item)) return list;
  return [...list, item];
}

// Splits typed text on commas into chips, keeping what follows the last comma as text.
export function splitChips(list, text) {
  const parts = String(text).split(",");
  const rest = parts.pop();
  return { list: parts.reduce(addChip, list), rest };
}

// Search: does a setting match the query? `texts` are the strings to search
// (labels and help in either language); the path always counts.
export function matches(query, path, texts) {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return [path, ...texts].some((s) => String(s || "").toLowerCase().includes(q));
}

// Whether saving `draft` changes how the dashboard itself is reached.
export function dashboardChange(draft, base) {
  if ("dashboard_web.enabled" in draft && draft["dashboard_web.enabled"] === false && base["dashboard_web.enabled"] !== false)
    return { kind: "off" };
  if ("dashboard_web.port" in draft && typeof draft["dashboard_web.port"] === "number")
    return { kind: "port", port: draft["dashboard_web.port"] };
  return null;
}
