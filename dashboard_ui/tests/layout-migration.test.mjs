// Layout format 2 and the one-time move of keys 1–10 into the home layout: the choice rules
// (domain) and the profile screen in both formats.
import assert from "node:assert/strict";
import test from "node:test";
import { choices, choose as chooseIn, isSelect } from "./select.mjs";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";
import { choose, defaultChoices, destinations, moveTo, ready, resolutions } from "../src/domain/layoutMigration.js";
import { isLayoutAction, offersLayoutActions } from "../src/domain/deviceEditor.js";

const both = { key: "items:A:0", bucket: "items", profile: "A", slot: 0, case: "both", assigned: "volume_up", item: "summary",
  free: [{ page: 0, slot: 4 }, { page: 1, slot: 0 }], pages: 2 };
const off = { key: "items:A:1", bucket: "items", profile: "A", slot: 1, case: "none_over", assigned: "none", item: "limits",
  free: [{ page: 0, slot: 4 }, { page: 1, slot: 0 }], pages: 2 };
const other = { ...both, key: "items:B:0", profile: "B" };

test("default choices keep what the deck does now and never share a destination within a profile", () => {
  const entries = [both, off, other, { key: "items:A:6", case: "move", bucket: "items", profile: "A", slot: 6 }];
  const choices = defaultChoices(entries);
  assert.deepEqual(choices["items:A:0"], { keep: "assigned", to: { page: 0, slot: 4 } });
  assert.deepEqual(choices["items:A:1"], { keep: "assigned", to: { page: 1, slot: 0 } });
  assert.deepEqual(choices["items:B:0"], { keep: "assigned", to: { page: 0, slot: 4 } }, "another profile has its own slots");
  assert.ok(ready(entries, choices));
  // A destination taken by another choice is not offered; the new page is always last.
  assert.deepEqual(destinations(off, entries, choices).map((o) => `${o.page}:${o.slot}${o.new_page ? "+" : ""}`), ["1:0", "2:0+"]);
  // Two choices on one slot are not ready.
  assert.equal(ready(entries, moveTo(choices, "items:A:1", { page: 0, slot: 4 })), false);
  // Showing the item again needs no destination and frees its slot.
  const shown = choose(entries, choices, "items:A:1", "show");
  assert.deepEqual(shown["items:A:1"], { keep: "show" });
  assert.deepEqual(resolutions(entries, shown), {
    "items:A:0": { keep: "assigned", to: { page: 0, slot: 4 } },
    "items:A:1": { keep: "show" },
    "items:B:0": { keep: "assigned", to: { page: 0, slot: 4 } },
  });
  // Out of empty slots: a new page the user confirmed by choosing it.
  const full = [{ ...both, free: [] }, { ...off, free: [] }];
  const r = resolutions(full, defaultChoices(full));
  assert.deepEqual(r["items:A:0"], { keep: "assigned", to: { page: 2, slot: 0 }, new_page: true });
  assert.deepEqual(r["items:A:1"], { keep: "assigned", to: { page: 2, slot: 1 }, new_page: true });
  // Keys an older version wrote back (format 2): the deck shows the slot's item, so it stays.
  const back = defaultChoices([both, off], { leftover: true });
  assert.deepEqual(back["items:A:0"], { keep: "item", to: { page: 0, slot: 4 } });
  assert.deepEqual(back["items:A:1"], { keep: "show" });
  assert.ok(ready([both, off], back));
  // A held value blocks the whole move.
  assert.equal(ready([...entries, { key: "items:A:7", case: "hold", bucket: "items", profile: "A", slot: 7 }], choices), false);
});

test("in format 2 a layout slot may hold an action, but not over a folder or an app", () => {
  assert.ok(isLayoutAction("volume_up"));
  assert.ok(isLayoutAction("page:4"));
  for (const id of ["", "summary", "up", "media_mute", "page_next"]) assert.equal(isLayoutAction(id), false, id);
  assert.ok(offersLayoutActions(""));
  assert.ok(offersLayoutActions("profile_next"));
  assert.equal(offersLayoutActions("summary"), false);
  assert.equal(offersLayoutActions({ type: "app", path: "/A.app" }), false);
  assert.equal(offersLayoutActions({ name: "F", pages: [] }), false);
});

// ---- the profile screen ----

const row = (...keys) => [...keys, ...Array(10 - keys.length).fill("")];
const actions = ["none", "page", "up", "home", "page_next", "page_prev", "volume_up", "volume_down", "profile"].map((id) => ({
  id, label: id, prefix: id === "page" || id === "profile", directional: ["none", "volume_up", "volume_down"].includes(id),
}));
const work = { name: "Work", pages: [row("summary", "", "", "", "", "", "", "", "", "up")] };
const D200 = { model: "D200", source: "manual", extra_inputs: false };
const state = (format, extra = {}) => ({
  actions, revision: 1, slots: [], global_assignments: {}, live: null, model: D200,
  ...(format ? { layout_format: format } : {}),
  profiles: {
    active: "A", trash: [], max_active: 5, max_trash: 5, base_tokens: { A: `t.s.0.f${format ?? 1}` },
    items: [{ id: "A", name: "PA", assignments: format === 2 ? {} : { "btn:0": "volume_up" }, physical: {},
      home_pages: [row(format === 2 ? "volume_up" : "summary", "", "", "", "", "", work)] }],
  },
  ...extra,
});

globalThis.sessionStorage = { store: {}, getItem(k) { return this.store[k] ?? null; }, setItem(k, v) { this.store[k] = v; } };
globalThis.window = { addEventListener() {}, removeEventListener() {} };
globalThis.document ??= { addEventListener() {}, removeEventListener() {}, getElementById() { return null; } };

const text = (n) => (typeof n === "string" ? n : (n.children || []).map(text).join(""));

async function setup(t, deck) {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: Page } = await vite.ssrLoadModule("/src/features/profiles/ProfilesPage.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false, refetchInterval: false } } });
  client.setQueryData(["deck"], deck);
  client.setQueryData(["deck-screen"], { page: null, page_name: null, rev: 0, keys: [] });
  const requests = [];
  const answers = [];
  globalThis.fetch = async (url, init = {}) => {
    if (url === "api/apps") return { ok: true, status: 200, json: async () => [] };
    if (url === "api/apps/missing") return { ok: true, status: 200, json: async () => [] };
    requests.push({ url, method: init.method || "GET", body: init.body === undefined ? undefined : JSON.parse(init.body) });
    const { status = 200, body = [] } = answers.shift() || {};
    return { ok: status < 300, status, json: async () => body };
  };
  let ui;
  await act(async () => { ui = create(h(QueryClientProvider, { client }, h(Page))); });
  t.after(() => act(() => ui.unmount()));
  const all = (pred) => ui.root.findAll((n) => typeof n.type === "string" && pred(n.props));
  const cls = (name) => all((p) => p.className?.split(" ").includes(name));
  return {
    ui, client, requests, answers, cls, all,
    async click(node) { await act(async () => { await node.props.onClick?.({ preventDefault() {}, target: {} }); await new Promise((r) => setTimeout(r, 5)); }); },
    // A Select is opened and a choice clicked; other fields get their change event.
    async change(node, value) {
      if (isSelect(node)) return chooseIn(node, value, ui.root);
      await act(async () => { node.props.onChange({ target: { value } }); });
    },
    dialog: () => all((p) => p.role === "dialog")[0],
    saveButton: () => cls("action-bar")[0].findAll((n) => n.type === "button")[1],
    dirty: () => cls("action-bar")[0].props.className.includes("is-dirty"),
  };
}

test("format 2: any slot, folders included, takes an action; keys 1–10 are never sent as profile keys", async (t) => {
  const s = await setup(t, state(2));
  assert.equal(s.cls("migration-banner").length, 0, "nothing to move");
  assert.equal(s.cls("is-reserved").length, 0);
  const keys = () => s.cls("home-key");
  assert.match(text(keys()[0]), /volume_up/, "the slot shows its action");
  // Open the folder and give its empty slot 2 an action.
  await s.click(keys()[6]);
  await s.click(s.cls("folder-open")[0]);
  await s.click(keys()[1]);
  const picker = s.cls("slot-action")[0].findAll(isSelect)[0];
  await s.change(picker, "volume_down");
  assert.match(text(keys()[1]), /volume_down/);
  // An empty-slot option, and no "key off" in a layout slot.
  const options = choices(picker, s.ui.root).map((o) => o.value);
  assert.ok(options.includes(""));
  assert.equal(options.includes("none"), false);
  s.answers.push({ body: state(2) });
  await act(async () => { await s.saveButton().props.onClick(); });
  const d = s.dialog();
  if (d) await act(async () => { await d.findAll((n) => n.type === "button")[0].props.onClick(); });
  const put = s.requests.find((r) => r.method === "PUT");
  assert.equal(put.body.home_pages[0][6].pages[0][1], "volume_down");
  assert.equal(put.body.base_token, "t.s.0.f2");
  assert.ok(Object.keys(put.body.assignments || {}).every((k) => !/^btn:[0-9]$/.test(k)));
});

test("format 1: the move is offered, blocked while there are unsaved changes, previewed and applied once", async (t) => {
  const s = await setup(t, state(null));
  const banner = () => s.cls("migration-banner")[0];
  assert.ok(banner());
  // Unsaved changes first: the preview cannot open.
  await s.click(s.cls("home-key")[2]);
  await s.change(s.cls("home-inspector")[0].findAll(isSelect)[0], "stocks");
  assert.ok(s.dirty());
  assert.equal(banner().findByType("button").props.disabled, true);
  await s.click(s.cls("action-bar")[0].findAll((n) => n.type === "button")[0]);
  assert.equal(banner().findByType("button").props.disabled, false);

  s.answers.push({ body: { format: 1, target: 2, basis: "b1", entries: [
    { key: "items:A:0", bucket: "items", profile: "A", name: "PA", slot: 0, case: "both", assigned: "volume_up", item: "summary",
      free: [{ page: 0, slot: 1 }], pages: 1 },
  ] } });
  await s.click(banner().findByType("button"));
  const dialog = s.dialog();
  assert.ok(dialog);
  // D200: the dialog is about keys 1–10 only; no buttons or knobs anywhere.
  assert.equal(s.cls("phys").length + s.cls("knob").length, 0);
  assert.doesNotMatch(text(dialog), /B1|B2|knob|노브|버튼 1/);
  const apply = dialog.findAll((n) => n.type === "button" && n.props.role !== "combobox")[0];
  assert.equal(apply.props.disabled, false);
  const after = state(2, { backup: "/cfg/config.json.backups/config-before.json" });
  s.answers.push({ body: after });
  await s.click(apply);
  const post = s.requests.find((r) => r.method === "POST" && r.url === "api/deck/migration");
  assert.deepEqual(post.body, { basis: "b1", resolutions: { "items:A:0": { keep: "assigned", to: { page: 0, slot: 1 } } } });
  assert.equal(s.cls("migration-banner").length, 0, "applied once: no more offer");
  assert.equal(s.dialog(), undefined);
});

test("format 1: a value that cannot move blocks the apply and says how to fix it", async (t) => {
  const s = await setup(t, state(null));
  s.answers.push({ body: { format: 1, target: 2, basis: "b1", entries: [
    { key: "items:A:0", bucket: "items", profile: "A", name: "A", slot: 0, case: "hold", reason: "unknown_action", assigned: "retired_action", item: "" },
  ] } });
  await s.click(s.cls("migration-banner")[0].findByType("button"));
  const dialog = s.dialog();
  assert.equal(dialog.findAll((n) => n.type === "button" && n.props.role !== "combobox")[0].props.disabled, true);
  assert.ok(s.cls("is-held").length === 1);
});

test("a save from before the migration asks for a reload; a newer format is read-only", async (t) => {
  const s = await setup(t, state(null));
  await s.click(s.cls("home-key")[2]);
  await s.change(s.cls("home-inspector")[0].findAll(isSelect)[0], "stocks");
  s.answers.push({ status: 409, body: { error: "format_changed" } });
  await act(async () => { await s.saveButton().props.onClick(); });
  assert.ok(s.dirty(), "the draft is kept");
  assert.ok(s.all((p) => p.role === "alert").some((n) => /format|형식/.test(text(n))));

  const f = await setup(t, state(3));
  assert.equal(f.cls("migration-banner").length, 0);
  await f.click(f.cls("home-key")[2]);
  await f.change(f.cls("home-inspector")[0].findAll(isSelect)[0], "stocks");
  assert.equal(f.saveButton().props.disabled, true);
});

test("a trashed profile's dead reference is shown as removed and does not block the move", async (t) => {
  const s = await setup(t, state(null));
  s.answers.push({ body: { format: 1, target: 2, basis: "b1", entries: [
    { key: "items:A:6", bucket: "items", profile: "A", name: "A", slot: 6, case: "move", assigned: "volume_up", item: "" },
    { key: "trash:T:0", bucket: "trash", profile: "T", name: "Old", slot: 0, case: "drop", reason: "unknown_action", assigned: "retired_action", item: "summary" },
  ] } });
  await s.click(s.cls("migration-banner")[0].findByType("button"));
  const dialog = s.dialog();
  assert.equal(dialog.findAll((n) => n.type === "button" && n.props.role !== "combobox")[0].props.disabled, false);
  assert.equal(s.cls("is-held").length, 0);
  const dropped = s.cls("is-dropped");
  assert.equal(dropped.length, 1);
  assert.match(text(dropped[0]), /removed .*unknown action|removed \(/);
  assert.match(text(dropped[0]), /backup/);
  assert.match(text(dropped[0]), /keeps Summary/);
});

test("format 2: keys an older version wrote back are offered to move again, without 'once' wording", async (t) => {
  const none = await setup(t, state(2));
  assert.equal(none.cls("migration-banner").length, 0, "nothing left: no banner");
  const s = await setup(t, state(2, { layout_leftovers: 1 }));
  const banner = s.cls("migration-banner")[0];
  assert.match(text(banner), /older version/);
  s.answers.push({ body: { format: 2, target: 2, basis: "b2", entries: [
    { key: "items:A:4", bucket: "items", profile: "A", name: "A", slot: 4, case: "move", assigned: "volume_up", item: "" },
    { key: "items:A:0", bucket: "items", profile: "A", name: "A", slot: 0, case: "both", assigned: "volume_down", item: "summary",
      free: [{ page: 0, slot: 7 }], pages: 1 },
  ] } });
  await s.click(banner.findByType("button"));
  const dialog = s.dialog();
  assert.doesNotMatch(text(dialog), /will not be asked again/);
  assert.match(text(dialog), /older version/);
  // The side the deck shows now is the home slot's item; it is the one chosen first.
  const radios = dialog.findAll((n) => n.type === "input" && n.props.type === "radio");
  const label = (r) => text(r.parent);
  const checked = radios.find((r) => r.props.checked);
  assert.match(label(checked), /^Keep Summary in this slot and move volume_down \(as the deck is now\)$/);
  assert.equal(radios.filter((r) => /as the deck is now/.test(label(r))).length, 1);
  assert.match(text(dialog), /The deck shows Summary now/);
  // The target list is named by its visible text and, open in the dialog, Escape closes only it.
  const target = () => s.dialog().findAll(isSelect)[0];
  assert.equal(target().props["aria-labelledby"] !== undefined, true);
  assert.equal(s.dialog().findAll((n) => n.type === "label" && n.findAll(isSelect).length).length, 0);
  await act(async () => { target().props.onClick(); });
  let stopped = false;
  await act(async () => { target().props.onKeyDown({ key: "Escape", preventDefault() {}, stopPropagation() { stopped = true; } }); });
  assert.equal(stopped, true, "the dialog never sees this Escape");
  assert.equal(target().props["aria-expanded"], false);
  assert.ok(s.dialog());
  s.answers.push({ body: { ...state(2), backup: "/x/config.json.backups/c.json" } });
  await s.click(dialog.findAll((n) => n.type === "button" && n.props.role !== "combobox")[0]);
  const post = s.requests.find((r) => r.method === "POST");
  assert.deepEqual(post.body, { basis: "b2", resolutions: { "items:A:0": { keep: "item", to: { page: 0, slot: 7 } } } });
});
