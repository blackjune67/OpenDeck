// The settings screen: one tab at a time, search across tabs, dependent and advanced
// settings, browser-side checks, the draft against outside changes, and the PUT body.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { choices, choose, isSelect } from "./select.mjs";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

const schema = JSON.parse(readFileSync(new URL("../../src/dashboard/schema.json", import.meta.url), "utf8"));
// The Rust facade adds the feature's catalog to these fields at runtime.
const viewIds = ["top", "kosdaq", "movers", "portfolio", "sectors", "macro"];
Object.assign(schema.find(s => s.path === "market.views"), { options: viewIds, default: viewIds });
Object.assign(schema.find(s => s.path === "market.sectors"), { default: ["자동차", "제약"] });
Object.assign(schema.find(s => s.path === "market.macro"), {
  default: ["gold", "wti"], options: ["gold", "wti"],
  indicators: [{ id: "gold", group: "commodity", label: "Gold" }, { id: "wti", group: "commodity", label: "WTI" }],
});
const values = () => Object.fromEntries(schema.map((s) => [s.path, structuredClone(s.default)]));
const settings = (over = {}) => ({ revision: 1, schema, values: { ...values(), ...over } });

const store = {};
globalThis.localStorage = { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = String(v); } };

let vite;
test.before(async () => { vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" }); });
test.after(() => vite.close());

async function setup(t, data = settings(), model = { model: "D200X", extra_inputs: true }) {
  const { SettingsView } = await vite.ssrLoadModule("/src/features/settings/SettingsPage.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false, refetchInterval: false } } });
  client.setQueryData(["settings"], data);
  client.setQueryData(["deck"], { model }); // the deck model decides whether D200X-only settings show
  const requests = [];
  const answers = [];
  const permissionRequests = [], permissionAnswers = [];
  globalThis.fetch = async (url, init = {}) => {
    if (url === "api/control-permission") {
      permissionRequests.push({ method: init.method, body: init.body && JSON.parse(init.body) });
      const { status = 200, body = { granted: false, pane: "override", packaged: true } } = permissionAnswers.shift() || {};
      return { ok: status < 300, status, json: async () => body };
    }
    requests.push({ url, method: init.method || "GET", body: init.body === undefined ? undefined : JSON.parse(init.body) });
    const { status = 200, body = data } = answers.shift() || {};
    return { ok: status < 300, status, json: async () => body };
  };
  let ui;
  await act(async () => { ui = create(h(QueryClientProvider, { client }, h(SettingsView))); });
  t.after(() => act(() => ui.unmount()));
  const all = (pred) => ui.root.findAll((n) => typeof n.type === "string" && pred(n.props));
  const text = (n) => (typeof n === "string" ? n : (n.children || []).map(text).join(""));
  const rowPaths = () => all((p) => p["data-path"] && !p.hidden).filter((n) => !hiddenAbove(n)).map((n) => n.props["data-path"]);
  const hiddenAbove = (n) => { for (let p = n.parent; p; p = p.parent) if (p.props?.hidden) return true; return false; };
  const control = (path) => all((p) => p.id === `setting-${path.replace(/[^a-zA-Z0-9_-]/g, "-")}`)[0];
  const button = (label) => all((p) => p.type === "button" || p.role === "tab").find((n) => text(n).includes(label) || n.props["aria-label"] === label);
  return {
    ui, client, requests, answers, permissionRequests, permissionAnswers, all, text, rowPaths, control, button,
    service: (name) => all((p) => p.role === "switch" && p["aria-label"] === name)[0],
    tab: (id) => all((p) => p.id === `settings-tab-${id}`)[0],
    async click(node) { await act(async () => { await node.props.onClick?.({ preventDefault() {} }); }); },
    async key(node, key) { await act(async () => { node.props.onKeyDown({ key, preventDefault() {} }); }); },
    // A Select is opened and a choice clicked; other fields get their change event.
    async change(node, value) {
      if (isSelect(node)) return choose(node, value, ui.root);
      await act(async () => { node.props.onChange({ target: { value, checked: value } }); });
    },
    async server(state) { await act(async () => { client.setQueryData(["settings"], state); await new Promise((r) => setTimeout(r, 5)); }); },
    save: () => all((p) => p.className === "btn btn-primary")[0],
    dirty: () => all((p) => p.className?.startsWith("action-bar"))[0].props.className.includes("is-dirty"),
  };
}

test("only one tab shows at a time; a new visitor starts on General and the last tab is remembered", async (t) => {
  delete store["opendeck.settingsTab"];
  const s = await setup(t);
  assert.deepEqual(s.rowPaths(), ["ui_lang"]);
  assert.equal(s.tab("general").props["aria-selected"], true);
  assert.equal(s.tab("device").props.tabIndex, -1);
  await s.click(s.tab("device"));
  assert.deepEqual(s.rowPaths(), ["device_brightness"]);
  assert.equal(store["opendeck.settingsTab"], "device");
  await s.key(s.tab("device"), "ArrowDown");
  assert.equal(s.tab("dashboard").props["aria-selected"], true);
  await s.key(s.tab("dashboard"), "End");
  assert.equal(s.tab("integrations").props["aria-selected"], true);
  await s.key(s.tab("integrations"), "Home");
  assert.equal(s.tab("general").props["aria-selected"], true);
});

test("Claude usage is searchable, requires confirmation and never saves a settings draft", async (t) => {
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t);
  await s.change(s.control("ui_lang"), "ko");
  s.answers.push({ body: { state: "off" } });
  await s.change(s.all((p) => p.type === "search")[0], "클로드");
  const settle = () => act(async () => { await new Promise((r) => setTimeout(r, 20)); });
  await settle();
  const toggle = () => s.service("Claude Code");
  assert.equal(toggle().props.checked, false);
  await s.change(toggle(), true);
  await s.click(s.button("Cancel"));
  assert.equal(toggle().props.checked, false);
  assert.equal(s.requests.length, 1);
  const confirm = async (checked, body) => {
    s.answers.push({ body });
    await s.change(toggle(), checked);
    await s.click(s.all((p) => p.role === "dialog")[0].findAllByType("button")[0]);
    await settle();
    assert.equal(toggle().props.checked, checked);
  };
  await confirm(true, { state: "linked", checked: 1000, five: 0, week: 25 });
  assert.match(s.text(s.ui.root), /5h remaining100%Weekly remaining75%/);
  await confirm(false, { state: "off" });
  assert.deepEqual(s.requests.slice(1), ["connect", "disconnect"].map((action) => ({
    method: "PUT", url: "api/claude", body: { action },
  })));
  assert.ok(s.dirty());
});

test("three services share the usage card, parcels stay separate and all use the settings switch", async (t) => {
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t);
  await s.change(s.control("ui_lang"), "ko");
  s.answers.push({ body: { state: "linked", checked: 1000, five: 0, week: 25 } },
    { body: { state: "live", checked: 1000, five: 25, week: 100 } });
  await s.click(s.tab("integrations"));
  await act(async () => { await new Promise((r) => setTimeout(r, 20)); });
  const cards = s.all((p) => p["aria-label"] === "Usage");
  assert.equal(cards.length, 1);
  const rows = cards[0].findAllByProps({ className: "usage-row" });
  assert.deepEqual(rows.map((r) => r.props["aria-label"]), ["Claude Code", "Codex", "Agy"]);
  const allRows = s.all((p) => p.className === "usage-row");
  assert.equal(allRows.length, 4);
  assert.equal(allRows[3].props["aria-label"], "Parcel tracking");
  assert.deepEqual(s.rowPaths(), []);
  for (const r of allRows) {
    const toggle = r.findByProps({ role: "switch" });
    assert.equal(toggle.props.className, "switch");
    assert.equal(toggle.props["aria-label"], r.props["aria-label"]);
    assert.equal(toggle.props.checked, r === rows[0] || r === rows[1]);
    assert.equal(r.findAllByType("button").length, 0);
  }
  for (const r of rows.slice(0, 3)) {
    assert.deepEqual(r.findAllByType("dt").map(s.text), ["5h remaining", "Weekly remaining", "Last updated"]);
  }
  assert.match(s.text(rows[1]), /5h remaining75%Weekly remaining0%/);
  assert.equal(s.control("codex.enabled"), undefined);
  await s.change(s.service("Codex"), false);
  await s.click(s.button("Cancel"));
  assert.equal(s.service("Codex").props.checked, true);
  assert.deepEqual(s.requests.map((r) => r.url), ["api/claude", "api/codex"]);
  await s.change(s.service("Codex"), false);
  s.answers.push({ body: settings({ "codex.enabled": false }) });
  await s.click(s.all((p) => p.role === "dialog")[0].findAllByType("button")[0]);
  await act(async () => { await new Promise((r) => setTimeout(r, 20)); });
  assert.deepEqual(s.requests.at(-1), { method: "PUT", url: "api/settings", body: { values: { "codex.enabled": false } } });
  assert.equal(s.service("Codex").props.checked, false);
  assert.ok(s.dirty());
  assert.equal(s.all((p) => p.className?.includes("conflict")).length, 0);
  await s.click(s.tab("general"));
  assert.equal(s.control("ui_lang").props.value, "ko");
});

test("search and confirmation for preferences never request usage or save other edits", async (t) => {
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t);
  await s.change(s.control("ui_lang"), "ko");
  const search = s.all((p) => p.type === "search")[0];
  const state = {};
  for (const [q, path, next] of [["택배", "parcels.enabled", true], ["parcels.enabled", "parcels.enabled", false]]) {
    await s.change(search, q);
    const rows = s.all((p) => p.className === "usage-row");
    assert.equal(rows.length, 1);
    assert.equal(s.all((p) => p["aria-label"] === "Usage").length, 0);
    assert.deepEqual(s.rowPaths(), []);
    const toggle = () => rows[0].findByProps({ role: "switch" });
    assert.equal(toggle().props.checked, !next);
    await s.change(toggle(), next);
    await s.click(s.button("Cancel"));
    assert.equal(s.requests.length, 0);
    await s.change(toggle(), next);
    state[path] = next;
    s.answers.push({ body: settings(state) });
    await s.click(s.all((p) => p.role === "dialog")[0].findAllByType("button")[0]);
    await act(async () => { await new Promise((r) => setTimeout(r, 20)); });
    assert.deepEqual(s.requests.splice(0), [{ method: "PUT", url: "api/settings", body: { values: { [path]: next } } }]);
    assert.equal(toggle().props.checked, next);
    assert.match(s.text(rows[0]), next ? /Setting on/ : /Setting off/);
    assert.ok(s.dirty());
    assert.equal(s.all((p) => p.className?.includes("conflict")).length, 0);
  }
  await s.change(search, "");
  assert.equal(s.control("ui_lang").props.value, "ko");
});

test("search finds disabled Codex without a usage request", async (t) => {
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t, settings({ "codex.enabled": false }));
  await s.change(s.all((p) => p.type === "search")[0], "코덱스");
  assert.equal(s.all((p) => p.className === "usage-row").length, 1);
  await s.change(s.service("Codex"), true);
  assert.equal(s.requests.length, 0);
  s.answers.push({ body: settings() }, { body: { state: "waiting" } });
  await s.click(s.all((p) => p.role === "dialog")[0].findAllByType("button")[0]);
  await act(async () => { await new Promise((r) => setTimeout(r, 20)); });
  assert.deepEqual(s.requests.map((r) => r.url), ["api/settings", "api/codex"]);
  assert.deepEqual(s.requests[0].body, { values: { "codex.enabled": true } });
});

test("weekly-only Codex accounts show the missing 5h limit as unavailable", async (t) => {
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t);
  s.answers.push({ body: { state: "live", checked: 1000, five: null, week: 42 } });
  await s.change(s.all((p) => p.type === "search")[0], "Codex");
  await act(async () => { await new Promise((r) => setTimeout(r, 20)); });
  assert.match(s.text(s.ui.root), /5h remainingUnavailableWeekly remaining58%/);
});

test("on a D200, or before the model is known, D200X button and knob settings never show and are never sent", async (t) => {
  for (const model of [{ model: "D200", extra_inputs: false }, null]) {
    store["opendeck.settingsTab"] = "device";
    const s = await setup(t, settings(), model);
    for (const q of ["d200x_wire", "debug_input", "노브"]) {
      await s.change(s.all((p) => p.type === "search")[0], q);
      assert.deepEqual(s.rowPaths().filter((p) => p.startsWith("d200x_wire") || p === "debug_input"), [], `${q} finds nothing`);
    }
    await s.change(s.all((p) => p.type === "search")[0], "");
    await s.click(s.all((p) => p.className === "advanced-toggle")[0]);
    assert.ok(s.rowPaths().includes("device.pid"), "other advanced device settings stay");
    assert.ok(!s.rowPaths().some((p) => p.startsWith("d200x_wire") || p === "debug_input"));
    assert.equal(s.requests.length, 0, "hiding changes nothing on disk");
    await act(async () => s.ui.unmount());
  }
});

test("advanced settings stay folded until opened, and open by themselves when changed", async (t) => {
  store["opendeck.settingsTab"] = "device";
  const s = await setup(t);
  const toggle = s.all((p) => p.className === "advanced-toggle")[0];
  assert.equal(toggle.props["aria-expanded"], false);
  await s.click(toggle);
  assert.ok(s.rowPaths().includes("device.vid"));
  await s.change(s.control("device.vid"), 1234);
  await s.click(s.all((p) => p.className === "advanced-toggle")[0]);
  assert.equal(s.all((p) => p.className === "advanced-toggle")[0].props["aria-expanded"], true, "a changed advanced value keeps it open");
  assert.equal(s.tab("device").findAll((n) => n.props.className?.startsWith?.("dot-count")).length, 1);
});

test("search shows matches from every tab, by either language or the key, and clearing returns to the tab", async (t) => {
  store["opendeck.settingsTab"] = "market";
  const s = await setup(t);
  const search = s.all((p) => p.type === "search")[0];
  await s.change(search, "brightness");
  assert.deepEqual(s.rowPaths(), ["device_brightness"]);
  await s.change(s.all((p) => p.type === "search")[0], "포트");
  assert.deepEqual(s.rowPaths(), ["dashboard_web.port"]);
  await s.change(s.all((p) => p.type === "search")[0], "d200x_wire");
  assert.deepEqual(s.rowPaths(), ["d200x_wire.phys_base", "d200x_wire.knob_base"], "advanced settings are found too");
  await s.change(s.all((p) => p.type === "search")[0], "zzz");
  assert.ok(s.button("Clear search"));
  await s.change(s.all((p) => p.type === "search")[0], "");
  assert.equal(s.tab("market").props["aria-selected"], true);
  await s.change(s.all((p) => p.type === "search")[0], "ui_lang");
  await s.click(s.all((p) => p.className === "row-name row-jump")[0]);
  assert.equal(s.tab("general").props["aria-selected"], true, "a result opens its tab");
  assert.equal(s.all((p) => p.type === "search")[0].props.value, "");
});

test("Agy connects locally or over SSH, and cancel and disconnect never start a lookup", async (t) => {
  // Start outside the integrations tab so only search shows the Agy card and no status lookup runs.
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t, settings({ "agy.host": "studio-host" }));
  assert.ok(!s.rowPaths().includes("agy.enabled") && !s.rowPaths().includes("agy.host"));
  const search = s.all((p) => p.type === "search")[0];
  for (const q of ["agy.host", "안티그래비티", "Antigravity", "agy"]) {
    await s.change(search, q);
    assert.equal(s.all((p) => p.className === "usage-row").length, 1);
  }
  const host = () => s.all((p) => p.placeholder === "This Mac")[0];
  const confirm = async (...responses) => {
    s.answers.push(...responses.map(body => ({ body })));
    await s.click(s.all((p) => p.role === "dialog")[0].findAllByType("button")[0]);
    await act(async () => { await new Promise((r) => setTimeout(r, 20)); });
  };
  await s.change(s.service("Agy"), true);
  await s.change(host(), "cancelled");
  await s.click(s.button("Cancel"));
  assert.equal(s.requests.length, 0);
  await s.change(s.service("Agy"), true);
  assert.equal(host().props.value, "");
  await confirm(settings({ "agy.enabled": true }), { state: "login" });
  assert.deepEqual(s.requests[0].body.values, { "agy.enabled": true, "agy.host": "" });
  assert.match(s.text(s.ui.root), /Run agy.*sign in/);
  assert.equal(s.service("Agy").props.checked, true);
  await s.change(s.service("Agy"), false);
  await confirm(settings());
  assert.deepEqual(s.requests[2].body.values, { "agy.enabled": false });
  await s.change(s.service("Agy"), true);
  await s.change(host(), " mac-lab ");
  const remote = { "agy.enabled": true, "agy.host": "mac-lab" };
  await confirm(settings(remote), { state: "live", checked: 100, five: 20, week: 60 });
  assert.deepEqual(s.requests[3].body.values, remote);
  assert.deepEqual(s.requests.map(r => r.url), ["api/settings", "api/agy", "api/settings", "api/settings", "api/agy"]);
  assert.match(s.text(s.ui.root), /5h remaining80%Weekly remaining40%.*mac-lab/);
});

test("a dependent setting is locked while its switch is off and keeps its draft when switched back off", async (t) => {
  store["opendeck.settingsTab"] = "market";
  const s = await setup(t, settings({ "market.enabled": false, "market.portfolio": ["005930"] }));
  const chips = () => s.all((p) => p.className === "market-chip").map(s.text).join(" ");
  assert.equal(s.button("My portfolio").props.disabled, true);
  await s.change(s.control("market.enabled"), true);
  await s.click(s.button("My portfolio"));
  assert.equal(s.control("market.portfolio").props.disabled, false);
  await s.change(s.control("market.portfolio"), "000660");
  await s.key(s.control("market.portfolio"), "Enter");
  await s.change(s.control("market.enabled"), false);
  assert.equal(s.control("market.portfolio").props.disabled, true);
  assert.match(chips(), /005930.*000660/);
});

test("out-of-range numbers block saving; putting a value back clears the change", async (t) => {
  store["opendeck.settingsTab"] = "dashboard";
  const s = await setup(t);
  await s.change(s.control("dashboard_web.port"), 70000);
  assert.equal(s.save().props.disabled, true);
  assert.ok(s.all((p) => p.id === "setting-dashboard_web-port-error").length === 1);
  assert.equal(s.tab("dashboard").findAll((n) => n.props.className === "dot-count is-error").length, 1);
  await s.change(s.control("dashboard_web.port"), 8765);
  assert.equal(s.dirty(), false);
});

test("save sends only changed settings; a server error opens the setting's tab", async (t) => {
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t);
  await s.change(s.control("ui_lang"), "ko");
  await s.click(s.tab("device"));
  await s.click(s.all((p) => p.className === "advanced-toggle")[0]);
  await s.change(s.control("device.pid"), 26);
  await s.click(s.tab("market"));
  s.answers.push({ status: 400, body: { error: "invalid", errors: { "device.pid": "must be <= 10" } } });
  await s.click(s.save());
  assert.deepEqual(s.requests.at(-1), { url: "api/settings", method: "PUT", body: { values: { ui_lang: "ko", "device.pid": 26 } } });
  assert.equal(s.tab("device").props["aria-selected"], true);
  assert.ok(s.rowPaths().includes("device.pid"), "the advanced section opened");
  assert.equal(s.dirty(), true, "a failed save keeps the draft");
  const saved = settings({ ui_lang: "ko", "device.pid": 26 });
  s.answers.push({ body: saved });
  await s.change(s.control("device.pid"), 26);
  await s.click(s.save());
  assert.equal(s.dirty(), false);
});

test("an outside change during an edit warns instead of replacing the start values", async (t) => {
  store["opendeck.settingsTab"] = "device";
  const s = await setup(t);
  await s.server(settings({ device_brightness: 20 }));
  const level = () => s.control("device_brightness").findAll((n) => n.props.role === "radio" && n.props["aria-checked"] === true).map((n) => n.props["data-value"]);
  assert.deepEqual(level(), [20], "without a draft the screen follows the server");
  await s.click(s.tab("general"));
  await s.change(s.control("ui_lang"), "ko");
  await s.click(s.tab("device"));
  await s.server(settings({ device_brightness: 50 }));
  assert.deepEqual(level(), [20]);
  assert.ok(s.button("Load new values (drop my changes)"));
  await s.click(s.button("Load new values (drop my changes)"));
  assert.equal(s.dirty(), false);
  assert.deepEqual(level(), [50]);
});

test("changing the dashboard port asks first and names the new address", async (t) => {
  store["opendeck.settingsTab"] = "dashboard";
  const s = await setup(t);
  await s.change(s.control("dashboard_web.port"), 9000);
  await s.click(s.save());
  assert.equal(s.requests.length, 0, "nothing is sent before confirming");
  const dialog = s.all((p) => p.role === "dialog")[0];
  assert.ok(s.text(dialog).includes(":9000/"));
  s.answers.push({ body: settings({ "dashboard_web.port": 9000 }) });
  await s.click(dialog.findAll((n) => n.type === "button")[0]);
  assert.deepEqual(s.requests.at(-1).body, { values: { "dashboard_web.port": 9000 } });
});

test("chips add on Enter and skip duplicates", async (t) => {
  store["opendeck.settingsTab"] = "market";
  const s = await setup(t, settings({ "market.enabled": true, "market.portfolio": ["005930"] }));
  await s.click(s.button("My portfolio"));
  const input = () => s.control("market.portfolio");
  await s.change(input(), "000660");
  await s.key(input(), "Enter");
  await s.change(input(), "000660");
  await s.key(input(), "Enter");
  await s.click(s.save());
  assert.deepEqual(s.requests.at(-1).body, { values: { "market.portfolio": ["005930", "000660"] } });
});

test("a saved tab that no longer exists opens General", async (t) => {
  for (const gone of ["agents", "sound"]) {
    store["opendeck.settingsTab"] = gone;
    const s = await setup(t);
    assert.equal(s.tab("general").props["aria-selected"], true, gone);
    assert.equal(s.tab(gone), undefined, gone);
    await act(async () => s.ui.unmount());
  }
});

test("macOS update preferences stay out of HTTP settings and draft changes reach the app", async (t) => {
  delete store["opendeck.settingsTab"];
  const messages = [];
  const state = { enabled: true, checks: false, downloads: false, version: "1.2.3" };
  const browser = globalThis.window;
  globalThis.window = { addEventListener() {}, removeEventListener() {} };
  globalThis.webkit = { messageHandlers: { openDeckUpdates: {
    async postMessage(message) {
      messages.push(message);
      if (["checks", "downloads"].includes(message.action)) state[message.action] = message.value;
      return { ...state };
    },
  } } };
  const s = await setup(t);
  t.after(() => { delete globalThis.webkit; globalThis.window = browser; });
  const toggle = id => s.all(p => p.id === "update-" + id)[0];
  assert.equal(toggle("downloads").props.disabled, true);
  await s.change(toggle("checks"), true);
  assert.equal(toggle("downloads").props.disabled, false);
  await s.change(toggle("downloads"), true);
  assert.equal(toggle("downloads").props.checked, true);
  assert.equal(s.dirty(), false);
  assert.equal(s.requests.length, 0);
  await s.click(s.tab("general"));
  await s.change(s.control("ui_lang"), "ko");
  assert.ok(messages.some(m => m.action === "draft" && m.value));
});

test("switching Market off disables and unchecks every view without changing the rotation", async (t) => {
  store["opendeck.settingsTab"] = "market";
  const saved = ["macro", "portfolio"];
  const s = await setup(t, settings({ "market.enabled": true, "market.views": saved }));
  const switches = () => s.all((p) => p.role === "switch" && p.id?.startsWith("view-"));
  const selected = () => switches().filter((n) => n.props.checked).map((n) => n.props.id.slice(5));
  const checkOff = () => {
    assert.equal(switches().length, viewIds.length);
    assert.ok(switches().every((n) => n.props.disabled && !n.props.checked));
    assert.doesNotMatch(s.text(s.ui.root), /\d+ active/);
  };
  assert.deepEqual(selected(), saved);
  await s.change(s.control("market.enabled"), false);
  checkOff();
  s.answers.push({ body: settings({ "market.enabled": false, "market.views": saved }) });
  await s.click(s.save());
  assert.deepEqual(s.requests.at(-1).body.values, { "market.enabled": false });
  checkOff();
  await s.change(s.control("market.enabled"), true);
  assert.deepEqual(selected(), saved);
  assert.ok(switches().every((n) => !n.props.disabled));
  await s.change(s.all((p) => p.id === "view-sectors")[0], true);
  await s.change(s.control("market.enabled"), false);
  await s.change(s.control("market.enabled"), true);
  assert.deepEqual(selected(), [...saved, "sectors"]);
});

test("market rotation keeps one view, appends re-enabled views and saves only changed paths", async (t) => {
  store["opendeck.settingsTab"] = "market";
  const s = await setup(t, settings({ "market.enabled": true, "market.views": ["macro", "portfolio"] }));
  const toggle = (id) => s.all((p) => p.id === "view-" + id)[0];
  await s.change(toggle("macro"), false);
  assert.equal(toggle("portfolio").props.disabled, true);
  await s.change(toggle("macro"), true);
  await s.change(toggle("sectors"), true);
  await s.click(s.button("Move Watched sectors up"));
  await s.click(s.button("Sector movers"));
  await s.change(s.control("market.movers_count"), "3");
  assert.equal(s.requests.length, 0);
  await s.click(s.save());
  assert.deepEqual(s.requests.at(-1).body.values, {
    "market.views": ["portfolio", "sectors", "macro"], "market.movers_count": 3,
  });
});

test("sector search keeps commas, ignores IME Enter, and never fetches for an unsaved enable", async (t) => {
  store["opendeck.settingsTab"] = "market";
  const sector = "호텔,레스토랑,레저";
  const s = await setup(t, settings({ "market.enabled": true, "market.sectors": [] }));
  assert.equal(s.requests.length, 0);
  s.answers.push({ body: { state: "fresh", complete: true, names: [sector] } });
  await s.click(s.button("Watched sectors"));
  await act(async () => { await new Promise((r) => setTimeout(r, 10)); });
  const search = () => s.control("market.sectors");
  await s.change(search(), "호텔");
  await act(async () => search().props.onKeyDown({ key: "Enter", nativeEvent: { isComposing: true } }));
  assert.equal(s.dirty(), false);
  await s.key(search(), "Enter");
  assert.deepEqual(s.requests.map((r) => r.url), ["api/market/sectors"]);
  await s.click(s.save());
  assert.deepEqual(s.requests.at(-1).body.values, { "market.sectors": [sector] });
});

test("a first draft can select sectors offline and errors reopen a collapsed row", async (t) => {
  store["opendeck.settingsTab"] = "market";
  const s = await setup(t, settings({ "market.enabled": false, "market.sectors": [] }));
  await s.change(s.control("market.enabled"), true);
  await s.click(s.button("Watched sectors"));
  await s.change(s.control("market.sectors"), "자동차");
  await s.key(s.control("market.sectors"), "Enter");
  await s.click(s.button("Watched sectors"));
  assert.equal(s.requests.length, 0);
  s.answers.push({ status: 422, body: { errors: { "market.sectors": "duplicate item" } } });
  await s.click(s.save());
  assert.equal(s.requests.length, 1);
  assert.ok(s.control("market.sectors"));
  assert.equal(s.dirty(), true);
  assert.ok(s.button("Remove 자동차"));
});

test("an indicator can move first without editing an existing invalid portfolio", async (t) => {
  store["opendeck.settingsTab"] = "market";
  const s = await setup(t, settings({ "market.enabled": true, "market.portfolio": ["old"] }));
  await s.click(s.button("Currencies, commodities and rates"));
  await s.click(s.button("Move WTI up"));
  await s.click(s.save());
  assert.deepEqual(s.requests.at(-1).body.values, { "market.macro": ["wti", "gold"] });
});

test("device permission is opt-in, picked up on focus and independent of the settings draft", async (t) => {
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t);
  const settle = () => act(async () => { await new Promise(r => setTimeout(r, 20)); });
  const oldWindow = globalThis.window;
  globalThis.window = new EventTarget();
  t.after(() => { globalThis.window = oldWindow; });
  assert.equal(s.permissionRequests.length, 0);
  await s.click(s.tab("device"));
  await settle();
  assert.deepEqual(s.permissionRequests, [{ method: "GET", body: undefined }]);
  assert.match(s.text(s.ui.root), /Not allowed/);
  await s.click(s.button("Request access"));
  await settle();
  assert.match(s.text(s.ui.root), /System & App Protection Override/);
  assert.deepEqual(s.permissionRequests.slice(1), [
    { method: "PUT", body: { action: "request" } },
    { method: "PUT", body: { action: "settings" } },
  ]);
  const focus = async (granted) => {
    s.permissionAnswers.push({ body: { granted, pane: "override", packaged: true } });
    await act(async () => { window.dispatchEvent(new Event("focus")); });
    await settle();
  };
  await focus(true);
  assert.match(s.text(s.ui.root), /Allowed/);
  assert.equal(s.button("Request access"), undefined);
  await focus(false);
  assert.ok(s.button("Request access"));
  await s.click(s.tab("general"));
  const count = s.permissionRequests.length;
  await focus(true);
  assert.equal(s.permissionRequests.length, count);
  assert.equal(s.dirty(), false);
  assert.deepEqual(s.requests, []);
});

test("macOS access is searchable on D200 and a failed read can be retried without prompting", async (t) => {
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t, settings(), { model: "D200", extra_inputs: false });
  const settle = () => act(async () => { await new Promise(r => setTimeout(r, 20)); });
  s.permissionAnswers.push({ status: 503 });
  await s.change(s.all((p) => p.type === "search")[0], "손쉬운 사용");
  await settle();
  assert.match(s.text(s.ui.root), /Status unavailable/);
  assert.equal(s.button("Request access"), undefined);
  await s.click(s.button("Retry"));
  await settle();
  assert.deepEqual(s.permissionRequests.map(r => r.method), ["GET", "GET"]);
  s.permissionAnswers.push({ status: 503 });
  await s.click(s.button("Open System Settings"));
  assert.match(s.text(s.ui.root), /Could not complete/);
  const cli = { body: { granted: false, pane: "accessibility", packaged: false } };
  s.permissionAnswers.push(cli, cli);
  await s.click(s.button("Request access"));
  await settle();
  assert.match(s.text(s.ui.root), /terminal app.*Accessibility/);
  assert.equal(s.dirty(), false);
});

test("single choices keep their types: language as text, the sector count as a number; off, the count does not open", async (t) => {
  store["opendeck.settingsTab"] = "general";
  const s = await setup(t, settings({ "market.enabled": true, "market.views": ["top", "movers"] }));
  const lang = s.control("ui_lang");
  assert.equal(lang.props.role, "combobox");
  assert.ok(lang.props["aria-describedby"], "help stays tied to the field");
  // Opening and closing changes nothing.
  await act(async () => { lang.props.onClick(); });
  await act(async () => { s.control("ui_lang").props.onKeyDown({ key: "Escape", preventDefault() {}, stopPropagation() {} }); });
  assert.equal(s.save().props.disabled, true, "nothing to save after only looking");
  await s.change(s.control("ui_lang"), "en");
  await s.click(s.tab("market"));
  await s.click(s.button("Sector movers"));
  const count = () => s.control("market.movers_count");
  assert.deepEqual(choices(count(), s.ui.root).map((c) => c.label), [1, 2, 3, 4, 5].map((n) => `Top and bottom ${n}`));
  await s.change(count(), 3);
  await s.click(s.save());
  assert.deepEqual(s.requests.at(-1).body, { values: { ui_lang: "en", "market.movers_count": 3 } });
  // With the market off the count cannot be edited, and its list does not open.
  await s.change(s.control("market.enabled"), false);
  if (count()) {
    assert.equal(count().props.disabled, true);
    await act(async () => { count().props.onClick(); });
    assert.equal(count().props["aria-expanded"], false);
  }
});
