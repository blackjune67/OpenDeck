// The settings screen's pure rules: tab placement, draft diffs, dependencies, checks, chips.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  META, addChip, blockedBy, buildTabs, changedPaths, dashboardChange, draftProblems, matches, placeOf, splitChips, validate, withValue,
} from "../src/domain/settingsForm.js";
import * as en from "../src/shared/i18n/en.js";
import * as ko from "../src/shared/i18n/ko.js";

const schema = JSON.parse(readFileSync(new URL("../../src/dashboard/schema.json", import.meta.url), "utf8"));

test("every server setting is shown exactly once and every one has screen metadata and text", () => {
  const tabs = buildTabs(schema);
  const shown = tabs.flatMap((t) => [...t.items, ...t.advanced].map((s) => s.path));
  assert.deepEqual([...shown].sort(), schema.map((s) => s.path).sort());
  for (const s of schema) {
    assert.ok(META[s.path], `META is missing ${s.path}`);
    assert.ok(ko.SETTINGS[s.path] && en.SETTINGS[s.path], `label is missing for ${s.path}`);
    assert.ok(ko.HELP[s.path] && en.HELP[s.path], `help is missing for ${s.path}`);
  }
  for (const t of tabs) assert.ok(ko.TABS[t.id] && en.TABS[t.id], `tab text is missing for ${t.id}`);
  assert.deepEqual(Object.keys(META).filter((p) => !schema.some((s) => s.path === p)), [], "META names settings the server no longer has");
});

test("tabs follow the screen layout, with developer values under Advanced", () => {
  const tabs = buildTabs(schema);
  assert.deepEqual(tabs.map((t) => t.id), ["general", "device", "dashboard", "machines", "market", "integrations"]);
  assert.deepEqual(placeOf(tabs, "log_level"), { tab: "dashboard", advanced: true });
  assert.deepEqual(placeOf(tabs, "device.vid"), { tab: "device", advanced: true });
  assert.deepEqual(placeOf(tabs, "device_brightness"), { tab: "device", advanced: false });
  assert.equal(tabs.find((t) => t.id === "general").items[0].path, "ui_lang");
});

test("D200X button and knob settings are shown only when the deck has them", () => {
  const d200x = ["d200x_wire.phys_base", "d200x_wire.knob_base", "debug_input"];
  const paths = (tabs) => tabs.flatMap((t) => [...t.items, ...t.advanced].map((s) => s.path));
  const d200 = buildTabs(schema, { extraInputs: false });
  for (const p of d200x) assert.equal(placeOf(d200, p), null, p);
  assert.deepEqual(paths(d200).sort(), schema.map((s) => s.path).filter((p) => !d200x.includes(p)).sort());
  for (const p of d200x) assert.deepEqual(placeOf(buildTabs(schema, { extraInputs: true }), p), { tab: "device", advanced: true }, p);
});

test("a setting the screen does not know stays visible in its server group or its own tab", () => {
  const extra = [...schema, { path: "market.region", type: "string", group: "market" }, { path: "lights.on", type: "bool", group: "lights" }];
  const tabs = buildTabs(extra);
  assert.deepEqual(placeOf(tabs, "market.region"), { tab: "market", advanced: false });
  assert.deepEqual(placeOf(tabs, "lights.on"), { tab: "lights", advanced: false });
  assert.equal(tabs.at(-1).known, false);
});

test("the draft holds only values that differ from where the edit started", () => {
  const base = { a: 1, list: ["x"], none: null };
  let d = withValue({}, base, "a", 2);
  assert.deepEqual(d, { a: 2 });
  d = withValue(d, base, "a", 1);
  assert.deepEqual(d, {});
  assert.deepEqual(withValue({}, base, "list", ["x"]), {});
  assert.deepEqual(withValue({}, base, "none", ""), { none: "" }, "an empty string is not null");
  assert.deepEqual(changedPaths(base, { ...base, a: 3 }, ["a", "list"]), ["a"]);
});

test("dependent settings wait for their switch; independent switches do not", () => {
  assert.equal(placeOf(buildTabs(schema), "agy.host").tab, "integrations");
  assert.equal(placeOf(buildTabs(schema), "agy.enabled").tab, "integrations");
  assert.equal(blockedBy("market.sectors", { "market.enabled": false }), "market.enabled");
  for (const p of ["codex.enabled", "parcels.enabled"]) assert.equal(blockedBy(p, {}), null, p);
  // The agent and studio settings were removed with their pages.
  for (const p of ["agent_source", "hooks.hosts", "studio.host", "studio.worktree_globs"]) assert.equal(placeOf(buildTabs(schema), p), null, p);
});

test("settings the deck never used are gone from the schema, the screen and both languages", () => {
  for (const p of ["screensaver_min", "screensaver_scene", "aquarium_fish", "sound.enabled", "sound.volume", "flow.enabled", "higgsfield.enabled"]) {
    assert.ok(!schema.some((s) => s.path === p), p);
    assert.equal(placeOf(buildTabs(schema), p), null, p);
    assert.ok(!(p in META) && !(p in ko.SETTINGS) && !(p in en.SETTINGS) && !(p in ko.HELP) && !(p in en.HELP), p);
  }
  assert.ok(!schema.some((s) => s.group === "sound"));
  assert.ok(!("screensaver_scene" in ko.OPTIONS) && !("screensaver_scene" in en.OPTIONS));
  assert.ok(!("sound" in ko.TABS) && !("sound" in en.TABS));
  assert.ok(!Object.values(META).some((m) => "inactive" in m));
});

test("numbers are checked by type and range before saving", () => {
  const iface = schema.find((s) => s.path === "device.interface");
  const ratio = { path: "ratio", type: "number", min: 0, max: 1 };
  assert.equal(validate(iface, 14), null);
  assert.equal(validate(iface, 1.5), "must be an integer");
  assert.equal(validate(iface, ""), "must be an integer");
  assert.equal(validate(iface, Number.NaN), "must be an integer");
  assert.equal(validate(iface, 256), "must be <= 255");
  assert.equal(validate(iface, -1), "must be >= 0");
  assert.equal(validate(ratio, 0.55), null);
  assert.equal(validate(ratio, ""), "must be a number");
  assert.deepEqual(draftProblems(schema, { "device.interface": 300, ui_lang: "ko" }), { "device.interface": "must be <= 255" });
});

test("chips trim, skip empty and duplicate items, and split on commas", () => {
  assert.deepEqual(addChip(["a"], "  b "), ["a", "b"]);
  const same = ["a"];
  assert.equal(addChip(same, "a"), same);
  assert.equal(addChip(same, "   "), same);
  assert.deepEqual(splitChips([], "a, b,c"), { list: ["a", "b"], rest: "c" });
  assert.deepEqual(splitChips([null], "x,"), { list: [null, "x"], rest: "" });
});

test("search matches labels in either language, help text and the config key", () => {
  assert.ok(matches("brightness", "device_brightness", ["기기 밝기"]));
  assert.ok(matches("밝기", "device_brightness", ["Device brightness", "기기 밝기"]));
  assert.ok(matches("DEVICE_BRI", "device_brightness", []));
  assert.ok(!matches("volume", "device_brightness", ["기기 밝기"]));
  assert.ok(matches("  ", "anything", []));
});

test("saving a dashboard switch-off or port change is recognised", () => {
  const base = { "dashboard_web.enabled": true, "dashboard_web.port": 8765 };
  assert.deepEqual(dashboardChange({ "dashboard_web.enabled": false }, base), { kind: "off" });
  assert.deepEqual(dashboardChange({ "dashboard_web.port": 9000 }, base), { kind: "port", port: 9000 });
  assert.equal(dashboardChange({ ui_lang: "ko" }, base), null);
  assert.equal(dashboardChange({ "dashboard_web.port": "" }, base), null);
});
