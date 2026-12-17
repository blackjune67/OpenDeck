// The profile screen under live device events, as in the app: state arrives over the event
// stream (LiveProvider) separately from the deck and screen reads, which lag behind it.
import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

const row = (...keys) => [...keys, ...Array(10 - keys.length).fill("")];
const work = { name: "Work", restoreId: "w", pages: [row("summary"), row("stocks")] };
const actions = ["none", "page", "up", "home", "volume_up", "volume_down"].map((id) => ({ id, label: id, prefix: id === "page" }));
const at = (view_id, folder_path = [], layout_page = 0, page = 0) => ({ profile_id: "A", page, folder_path, layout_page, view_id });
const liveAt = (view) => ({ active_profile: "A", page: view.page, connected: true, model: "D200", view });
const deckState = (view, extra) => ({
  actions, revision: 1, slots: [], global_assignments: {}, live: liveAt(view),
  model: extra ? { model: "D200X", source: "auto", extra_inputs: true } : { model: "D200", source: "auto", extra_inputs: false },
  profiles: {
    active: "A", trash: [], max_active: 5, max_trash: 5,
    items: [{ id: "A", name: "PA", assignments: {}, physical: { "phys:0": "volume_up" }, home_pages: [row("", "", "", "", work)] }],
  },
});
const screenAt = (view) => ({
  page: view.page, page_name: "Home", rev: 1, view,
  keys: Array.from({ length: 14 }, (_, i) => ({ slot: `btn:${i}`, icon: false, title: `K${i}`, rev: 1 })),
});

globalThis.sessionStorage = { store: {}, getItem(k) { return this.store[k] ?? null; }, setItem(k, v) { this.store[k] = v; } };
globalThis.window = { addEventListener() {}, removeEventListener() {} };

async function setup(t, { extra = false } = {}) {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: Page } = await vite.ssrLoadModule("/src/features/profiles/ProfilesPage.jsx");
  const { LiveProvider } = await vite.ssrLoadModule("/src/shared/live/live.jsx");
  // What the server answers to reads; tests move these behind or ahead of the event stream.
  const server = { deck: deckState(at("v1"), extra), screen: screenAt(at("v1")) };
  globalThis.fetch = async (url) => {
    const body = url.startsWith("api/deck/screen") ? server.screen : url === "api/deck" ? server.deck : {};
    return { ok: true, status: 200, json: async () => body };
  };
  let source;
  globalThis.EventSource = class {
    constructor() { this.listeners = {}; source = this; }
    addEventListener(name, fn) { this.listeners[name] = fn; }
    close() {}
  };
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } });
  client.setQueryData(["deck"], server.deck);
  client.setQueryData(["deck-screen"], server.screen);
  let ui;
  await act(async () => { ui = create(h(QueryClientProvider, { client }, h(LiveProvider, null, h(Page)))); });
  t.after(() => act(() => ui.unmount()));
  const cls = (name) => ui.root.findAll((n) => typeof n.type === "string" && n.props.className?.split(" ").includes(name));
  const tick = () => new Promise((r) => setTimeout(r, 5));
  return {
    server, cls,
    async state(view) {
      await act(async () => { source.listeners.state({ data: JSON.stringify({ live: liveAt(view) }) }); await tick(); });
    },
    async settle() { await act(async () => { await tick(); await tick(); }); },
    async click(node) { await act(async () => { await node.props.onClick?.({ preventDefault() {} }); }); },
    text: (node) => { const f = (n) => typeof n === "string" ? n : (n.children || []).map(f).join(""); return f(node); },
  };
}

test("a new place id on the first home page never takes the keys away while reads catch up", async (t) => {
  const s = await setup(t);
  await s.state(at("v1"));
  await s.click(s.cls("view-tab")[1]);
  assert.equal(s.cls("key").length, 14);
  // A save or a reconnect gives the same place a new id; the reads still answer v1.
  for (const id of ["v2", "v3"]) {
    await s.state(at(id));
    assert.equal(s.cls("key").length, 14, `${id}: still editable`);
    assert.equal(s.cls("protected-keys").length, 0, `${id}: never syncing`);
  }
  s.server.deck = deckState(at("v3"));
  s.server.screen = screenAt(at("v3"));
  await s.settle();
  assert.equal(s.cls("key").length, 14);
});

test("a folder waits for its own reads, then shows it; D200 shows no hardware there", async (t) => {
  const s = await setup(t);
  await s.click(s.cls("view-tab")[1]);
  const folder = at("f1", [[0, 4]], 1);
  await s.state(folder);
  assert.equal(s.cls("key").length, 0);
  assert.equal(s.cls("preview-key").length, 0);
  assert.equal(s.cls("protected-keys").length, 1, "syncing");
  assert.equal(s.cls("extras").length, 0);
  assert.doesNotMatch(s.text(s.cls("protected-keys")[0]), /노브|knob/i);
  s.server.deck = deckState(folder);
  s.server.screen = screenAt(folder);
  await s.state(folder);
  await s.settle();
  assert.equal(s.cls("place-keys").length, 1, "the folder's second page");
  assert.equal(s.cls("preview-key").length, 14);
  assert.equal(s.cls("extras").length, 0, "no D200X controls on a D200");
  assert.equal(s.cls("phys").length, 0);
  assert.equal(s.cls("knob-dial").length, 0);
});

test("the same folder on a D200X keeps its buttons and knobs editable", async (t) => {
  const s = await setup(t, { extra: true });
  await s.click(s.cls("view-tab")[1]);
  const folder = at("f1", [[0, 4]], 0);
  s.server.deck = deckState(folder, true);
  s.server.screen = screenAt(folder);
  await s.state(folder);
  await s.settle();
  assert.equal(s.cls("place-keys").length, 1);
  assert.equal(s.cls("extras").length, 1);
  await s.click(s.cls("phys")[0]);
  assert.equal(s.cls("place-keys").length, 0, "the hardware inspector replaces the place one");
});
