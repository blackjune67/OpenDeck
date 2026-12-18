// The profile screen under live device events, as in the app: state arrives over the event
// stream (LiveProvider) separately from the deck and screen reads, which lag behind it.
import assert from "node:assert/strict";
import test from "node:test";
import { choices, choose, isSelect } from "./select.mjs";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

const row = (...keys) => [...keys, ...Array(10 - keys.length).fill("")];
const work = { name: "Work", restoreId: "w", pages: [row("summary"), row("stocks")] };
const actions = ["none", "page", "up", "home", "volume_up", "volume_down"].map((id) => ({ id, label: id, prefix: id === "page" }));
const at = (view_id, folder_path = [], layout_page = 0, page = 0) => ({ profile_id: "A", page, folder_path, layout_page, view_id });
const liveAt = (view) => ({ active_profile: view.profile_id, page: view.page, connected: true, model: "D200", view });
const deckState = (view, extra) => ({
  actions, revision: 1, slots: [], global_assignments: {}, live: liveAt(view),
  model: extra ? { model: "D200X", source: "manual", extra_inputs: true } : { model: "D200", source: "manual", extra_inputs: false },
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
  const server = { deck: deckState(at("v1"), extra), screen: screenAt(at("v1")), puts: [], answers: [] };
  globalThis.fetch = async (url, init = {}) => {
    if (init.method === "PUT") {
      server.puts.push(JSON.parse(init.body));
      const { status = 200, body = server.deck, lost } = server.answers.shift() || {};
      if (lost) throw new TypeError("network error"); // the request may still have landed
      return { ok: status < 300, status, json: async () => body };
    }
    if (url === "api/apps/missing") return { ok: true, status: 200, json: async () => [] };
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
    async event(name) {
      await act(async () => { source.listeners[name]({ data: "{}" }); await tick(); await tick(); });
    },
    // Move the deck: the event stream first, then the reads catch up.
    async move(view) {
      server.deck = { ...server.deck, live: liveAt(view) };
      server.screen = screenAt(view);
      await this.state(view);
      await this.settle();
    },
    // A Select is opened and a choice clicked; other fields get their change event.
    async change(node, value) {
      if (isSelect(node)) return choose(node, value, ui.root);
      await act(async () => { node.props.onChange({ target: { value } }); });
    },
    all: (pred) => ui.root.findAll((n) => typeof n.type === "string" && pred(n.props)),
    async settle() { await act(async () => { await tick(); await tick(); }); },
    async click(node) { await act(async () => { await node.props.onClick?.({ preventDefault() {} }); }); },
    text: (node) => { const f = (n) => typeof n === "string" ? n : (n.children || []).map(f).join(""); return f(node); },
  };
}

test("a new place id on the first home page never takes the keys away while reads catch up", async (t) => {
  const s = await setup(t);
  await s.state(at("v1"));
  assert.equal(s.cls("home-key").length, 10);
  assert.doesNotMatch(s.text(s.cls("page-head")[0]), /Home|홈/);
  // A save or a reconnect gives the same place a new id; the reads still answer v1.
  for (const id of ["v2", "v3"]) {
    await s.state(at(id));
    assert.equal(s.cls("home-key").length, 10, `${id}: still editable`);
    assert.equal(s.cls("protected-keys").length, 0, `${id}: never syncing`);
  }
  s.server.deck = deckState(at("v3"));
  s.server.screen = screenAt(at("v3"));
  await s.settle();
  assert.equal(s.cls("home-key").length, 10);
});

test("a folder waits for its own reads, then opens in the editor; D200 shows no hardware there", async (t) => {
  const s = await setup(t);
  const folder = at("f1", [[0, 4]], 1);
  await s.state(folder);
  assert.equal(s.cls("home-key").length, 0);
  assert.equal(s.cls("preview-key").length, 0);
  assert.equal(s.cls("protected-keys").length, 1, "syncing");
  assert.equal(s.cls("extras").length, 0);
  assert.doesNotMatch(s.text(s.cls("protected-keys")[0]), /노브|knob/i);
  s.server.deck = deckState(folder);
  s.server.screen = screenAt(folder);
  await s.state(folder);
  await s.settle();
  assert.equal(s.cls("transfer-up").length, 1, "inside Work");
  assert.equal(s.cls("transfer-page")[1].props["aria-current"], "page", "on its second page");
  assert.match(s.text(s.cls("home-key")[0]), /Stocks|주식/);
  assert.equal(s.cls("extras").length, 0, "no D200X controls on a D200");
  assert.equal(s.cls("phys").length, 0);
  assert.equal(s.cls("knob-dial").length, 0);
});

test("a failed sync is not a dead end: the reason, a retry and Edit Home", async (t) => {
  const s = await setup(t);
  const folder = at("f1", [[0, 4]], 1);
  await s.state(folder); // the reads keep answering the old place
  for (let i = 0; i < 50 && !s.cls("switch-deck-view").length; i++) await act(async () => { await new Promise((r) => setTimeout(r, 100)); });
  assert.equal(s.cls("home-key").length, 0);
  assert.match(s.text(s.cls("deck")[0]), /could not be confirmed/, "says it could not catch up");
  assert.ok(s.cls("deck-heading")[0].findAll((n) => n.type === "button").length === 2, "retry and Edit Home");

  const editHome = s.cls("switch-deck-view")[0];
  assert.ok(editHome, "Edit Home is offered once the sync gives up");
  await s.click(editHome);
  assert.equal(s.cls("home-key").length, 10, "the first home page opens");
});

test("the same folder on a D200X keeps its buttons and knobs editable next to its keys", async (t) => {
  const s = await setup(t, { extra: true });
  const folder = at("f1", [[0, 4]], 0);
  s.server.deck = deckState(folder, true);
  s.server.screen = screenAt(folder);
  await s.state(folder);
  await s.settle();
  assert.equal(s.cls("transfer-up").length, 1);
  assert.equal(s.cls("extras").length, 1);
  await s.click(s.cls("phys")[0]);
  assert.ok(s.all((p) => p["aria-label"] === "phys:0")[0], "the input's own inspector");
  assert.equal(s.cls("transfer-up").length, 1, "the folder stays on screen");
});

const devAndMedia = () => {
  const dev = { name: "Dev", restoreId: "d", pages: [row({ type: "app", name: "IDEA", path: "/Applications/IDEA.app" })] };
  const media = { name: "Media", restoreId: "m", pages: [row("media_prev", "media_play", "media_next", "mute")] };
  return [row(dev, media)];
};
const withHome = (state, home_pages, token = "t1", extra = {}) => ({
  ...state,
  profiles: {
    ...state.profiles,
    items: [{ ...state.profiles.items[0], home_pages, ...extra }],
    base_tokens: { A: token },
  },
});
const functionSelect = (s) => s.all((p) => p.className === "home-inspector")[0].findAll((n) => isSelect(n))[0];
const saveButton = (s) => s.cls("action-bar")[0].findAll((n) => n.type === "button")[1];
const dialogButtons = (s) => s.all((p) => p.role === "dialog")[0]?.findAll((n) => n.type === "button") || [];

test("T04: editing the Dev folder while the deck moves to Media saves Dev only, then follows the deck", async (t) => {
  const s = await setup(t);
  const dev = at("d1", [[0, 0]]);
  s.server.deck = withHome(deckState(dev), devAndMedia());
  s.server.screen = screenAt(dev);
  await s.move(dev);
  // Following: the home editor shows the folder the deck shows.
  assert.equal(s.cls("transfer-up").length, 1);
  assert.match(s.text(s.cls("home-key")[0]), /IDEA/);
  await s.click(s.cls("home-key")[3]);
  await s.change(functionSelect(s), "summary");
  // The deck moves to Media after the change to Dev key 4.
  await s.move(at("m1", [[0, 1]]));
  assert.match(s.text(s.cls("home-key")[0]), /IDEA/, "still the Dev folder");
  assert.ok(s.cls("home-key")[3].props.className.includes("is-selected"));
  const saved = withHome(s.server.deck, (() => { const h = devAndMedia(); h[0][0].pages[0][3] = "summary"; return h; })(), "t2");
  s.server.answers.push({ body: saved });
  s.server.deck = saved;
  await s.click(saveButton(s));
  await s.settle();
  const put = s.server.puts[0];
  assert.equal(put.profile_id, "A");
  assert.equal(put.base_token, "t1");
  assert.equal(put.home_pages[0][0].pages[0][3], "summary", "Dev key 4");
  assert.deepEqual(put.home_pages[0][1].pages, devAndMedia()[0][1].pages, "Media untouched");
  // Back with the deck, in Media.
  assert.match(s.text(s.cls("home-key")[0]), /이전|Previous|prev/i);
});

test("T06: a save from an old base is refused and compared; the draft survives and can be applied again", async (t) => {
  const s = await setup(t);
  const home = at("v1");
  s.server.deck = withHome(deckState(home), [row()]);
  await s.move(home);
  await s.click(s.cls("home-key")[2]);
  const pick = () => s.all((p) => p["aria-label"] === "btn:2")[0];
  await s.change(pick(), "volume_up");
  // Another window saves key 6 meanwhile; this window refetches on the event.
  const theirs = withHome(s.server.deck, [row()], "t2", { assignments: { "btn:5": "volume_down" } });
  s.server.deck = theirs;
  await s.event("assignments");
  assert.ok(s.cls("draft-stale").length === 1, "told before saving");
  s.server.answers.push({ status: 409, body: { error: "profile_changed", message: "profile A changed since it was read" } });
  await s.click(saveButton(s));
  await s.settle();
  assert.equal(s.server.puts[0].base_token, "t1", "the base the draft started from, not the refetched one");
  assert.ok(s.all((p) => p.role === "dialog").length === 1, "conflict shown");
  assert.equal(s.cls("action-bar")[0].props.className.includes("is-dirty"), true, "draft kept");
  // Apply mine again on top of theirs, then save from the new base.
  await s.click(dialogButtons(s)[0]);
  const merged = withHome(theirs, [row()], "t3", { assignments: { "btn:5": "volume_down", "btn:2": "volume_up" } });
  s.server.answers.push({ body: merged });
  s.server.deck = merged;
  await s.click(saveButton(s));
  await s.settle();
  assert.equal(s.server.puts[1].base_token, "t2");
  assert.deepEqual(s.server.puts[1].assignments, { "btn:5": "volume_down", "btn:2": "volume_up" }, "theirs kept, mine added");
  assert.equal(s.cls("action-bar")[0].props.className.includes("is-dirty"), false);
});

test("T06: a retry after a lost answer is not saved twice", async (t) => {
  const s = await setup(t);
  const home = at("v1");
  s.server.deck = withHome(deckState(home), [row()]);
  await s.move(home);
  await s.click(s.cls("home-key")[2]);
  await s.change(s.all((p) => p["aria-label"] === "btn:2")[0], "volume_up");
  // The first save landed but its answer was lost.
  s.server.answers.push({ lost: true });
  await s.click(saveButton(s));
  await s.settle();
  assert.equal(s.cls("action-bar")[0].props.className.includes("is-dirty"), true, "a failure keeps the draft");
  s.server.deck = withHome(s.server.deck, [row()], "t2", { assignments: { "btn:2": "volume_up" } });
  s.server.answers.push({ status: 409, body: { error: "profile_changed" } });
  await s.click(saveButton(s));
  await s.settle();
  assert.equal(s.server.puts.length, 2);
  assert.equal(s.all((p) => p.role === "dialog").length, 0, "nothing to resolve");
  assert.equal(s.cls("action-bar")[0].props.className.includes("is-dirty"), false, "treated as saved");
});

test("T05: the deck switching profiles mid-edit neither moves the edit nor switches the deck back", async (t) => {
  const s = await setup(t);
  const twoProfiles = (state, active) => ({
    ...state,
    profiles: {
      ...state.profiles, active,
      items: [state.profiles.items[0], { ...state.profiles.items[0], id: "B", name: "PB" }],
      base_tokens: { A: "a1", B: "b1" },
    },
  });
  const home = at("v1");
  s.server.deck = twoProfiles(deckState(home), "A");
  await s.move(home);
  await s.click(s.cls("home-key")[2]);
  await s.change(s.all((p) => p["aria-label"] === "btn:2")[0], "volume_up");
  // The deck switches to B.
  const onB = { ...at("b1"), profile_id: "B" };
  s.server.deck = twoProfiles(deckState(onB), "B");
  s.server.screen = screenAt(onB);
  await s.state(onB);
  await s.settle();
  assert.ok(s.cls("profile-tab")[0].props.className.includes("is-selected"), "still editing A");
  assert.equal(s.all((p) => p["aria-label"] === "btn:2")[0].props.value, "volume_up");
  // Discard keeps A as stored, and since A is not on the deck the editor stays on A.
  await s.click(s.cls("action-bar")[0].findAll((n) => n.type === "button")[0]);
  assert.equal(s.cls("action-bar")[0].props.className.includes("is-dirty"), false);
  assert.ok(s.cls("profile-tab")[0].props.className.includes("is-selected"));
  assert.equal(s.server.puts.length, 0);
  // Edit A again and save: A only, and no profile switch is requested.
  await s.click(s.cls("home-key")[3]);
  await s.change(s.all((p) => p["aria-label"] === "btn:3")[0], "volume_down");
  await s.click(saveButton(s));
  await s.settle();
  assert.equal(s.server.puts.length, 1);
  assert.equal(s.server.puts[0].profile_id, "A");
  assert.ok(s.cls("profile-tab")[0].props.className.includes("is-selected"), "stays on the inactive profile it saved");
});

test("a held folder that disappears falls back to the nearest place that exists, never a dead end", async (t) => {
  const s = await setup(t);
  const home = at("v1");
  const withB = (state, bHome, tokens) => ({
    ...state,
    profiles: { ...state.profiles, items: [state.profiles.items[0], { ...state.profiles.items[0], id: "B", name: "PB", home_pages: bHome }], base_tokens: tokens },
  });
  s.server.deck = withB(deckState(home), devAndMedia(), { A: "a1", B: "b1" });
  await s.move(home);
  // Edit B (not on the deck): open its Dev folder and change key 4.
  await s.click(s.cls("profile-tab")[1]);
  await s.click(s.cls("home-key")[0]);
  await s.click(s.cls("folder-open")[0]);
  assert.equal(s.cls("transfer-up").length, 1);
  await s.click(s.cls("home-key")[3]);
  await s.change(functionSelect(s), "summary");
  // Another window removes B's Dev folder meanwhile.
  s.server.deck = withB(s.server.deck, [row("", devAndMedia()[0][1])], { A: "a1", B: "b2" });
  await s.event("assignments");
  assert.equal(s.cls("transfer-up").length, 1, "the draft still has its folder");
  // Discard: B stays open (it is not on the deck), and the gone folder gives way to home.
  await s.click(s.cls("action-bar")[0].findAll((n) => n.type === "button")[0]);
  await s.settle();
  assert.ok(s.cls("profile-tab")[1].props.className.includes("is-selected"));
  assert.equal(s.cls("transfer-up").length, 0);
  assert.equal(s.cls("home-key").length, 10, "an editable page, not the syncing line");
});

test("a draft whose profile was deleted can be copied to a new profile and saved there", async (t) => {
  const s = await setup(t);
  const home = at("v1");
  const two = (state, items, tokens) => ({ ...state, profiles: { ...state.profiles, items, base_tokens: tokens } });
  const a = deckState(home).profiles.items[0];
  const b = { ...a, id: "B", name: "PB" };
  s.server.deck = two(deckState(home), [a, b], { A: "a1", B: "b1" });
  await s.move(home);
  await s.click(s.cls("profile-tab")[1]);
  await s.click(s.cls("home-key")[2]);
  await s.change(s.all((p) => p["aria-label"] === "btn:2")[0], "volume_up");
  s.server.deck = two(s.server.deck, [a], { A: "a1" });
  await s.event("assignments");
  const banner = s.cls("draft-missing")[0];
  assert.ok(banner, "the draft is kept and the loss is said");
  // Copy: the server creates C; the draft moves there.
  const c = { ...a, id: "C", name: "PC", assignments: {} };
  const created = { ...two(s.server.deck, [a, c], { A: "a1", C: "c1" }), profile: c };
  globalThis.fetch = ((inner) => async (url, init = {}) => (init.method === "POST" && url === "api/profiles"
    ? { ok: true, status: 201, json: async () => created }
    : inner(url, init)))(globalThis.fetch);
  s.server.deck = created;
  await s.click(banner.findAll((n) => n.type === "button")[0]);
  await s.settle();
  assert.ok(s.cls("profile-tab")[1].props.className.includes("is-selected"), "editing the copy");
  assert.equal(s.cls("draft-missing").length, 0);
  await s.click(saveButton(s));
  await s.settle();
  const put = s.server.puts.at(-1);
  assert.equal(put.profile_id, "C");
  assert.equal(put.base_token, "c1");
  assert.equal(put.assignments["btn:2"], "volume_up");
});

test("a save into a profile created again under the same id keeps the draft, says so, and can copy it", async (t) => {
  const s = await setup(t);
  const home = at("v1");
  const a = deckState(home).profiles.items[0];
  const b = { ...a, id: "B", name: "PB" };
  const two = (state, items, tokens) => ({ ...state, profiles: { ...state.profiles, items, base_tokens: tokens } });
  s.server.deck = two(deckState(home), [a, b], { A: "a1", B: "b1" });
  await s.move(home);
  await s.click(s.cls("profile-tab")[1]);
  await s.click(s.cls("home-key")[2]);
  await s.change(s.all((p) => p["aria-label"] === "btn:2")[0], "volume_up");
  s.server.answers.push({ status: 409, body: { error: "profile_replaced" } });
  await s.click(saveButton(s));
  await s.settle();
  assert.equal(s.cls("draft-missing").length, 1, "said, with the draft kept");
  assert.equal(s.all((p) => p["aria-label"] === "btn:2")[0].props.value, "volume_up");
  // Leaving with Discard ends it; coming back shows a clean profile without the notice.
  await s.click(s.cls("profile-tab")[0]);
  await s.click(dialogButtons(s)[1]);
  await s.click(s.cls("profile-tab")[1]);
  assert.equal(s.cls("draft-missing").length, 0);
});

test("browsing a page or folder resumes on the next physical move, even within page zero", async (t) => {
  const s = await setup(t, { extra: true });
  const home = at("home");
  const [dev, media] = devAndMedia()[0];
  s.server.deck = withHome(deckState(home, true), [row("summary", "", "", media, dev), row("stocks")]);
  await s.move(home);
  const status = () => s.text(s.cls("edit-where")[0]);
  const page = (i) => s.cls("transfer-page")[i];
  await s.click(page(0));
  assert.match(status(), /following/);
  await s.click(page(1));
  assert.match(status(), /Browsing/);
  await s.move(at("same-location"));
  assert.match(s.text(s.cls("home-key")[0]), /Stocks/);
  await s.click(page(0));
  assert.match(status(), /following/);
  await s.click(s.cls("home-key")[3]);
  await s.click(s.cls("folder-open")[0]);
  assert.match(s.text(s.cls("home-path")[0]), /Media/);
  await s.click(s.cls("home-key")[2]);
  const folder = at("dev", [[0, 4]]);
  s.server.deck = { ...s.server.deck, live: liveAt(folder) };
  await s.state(folder);
  assert.equal(s.cls("home-key").length, 0, "wait for the correct picture");
  s.server.screen = screenAt(folder);
  s.server.screen.keys[13].icon = true;
  await s.event("screen");
  assert.match(status(), /following/);
  assert.match(s.text(s.cls("home-path")[0]), /Dev/);
  assert.match(s.text(s.cls("home-key")[0]), /IDEA/);
  assert.match(s.cls("is-wide")[0].findByType("img").props.src, /screen\/icon\/13\.png/);
  await s.move(at("back"));
  assert.equal(s.cls("transfer-up").length, 0, "no old browser location on return");
  await s.click(page(1));
  await s.move(at("dev2", [[0, 4]]));
  assert.match(s.text(s.cls("home-key")[0]), /IDEA/);
  assert.equal(s.server.puts.length, 0);
});

test("an edit in a browsed folder holds its target until discarded", async (t) => {
  const s = await setup(t);
  await s.move(at("home"));
  await s.click(s.cls("home-key")[4]);
  await s.click(s.cls("folder-open")[0]);
  await s.click(s.cls("home-key")[2]);
  await s.change(functionSelect(s), "stocks");
  await s.move(at("feature", [], 0, 6));
  assert.match(s.text(s.cls("home-path")[0]), /Work/);
  assert.match(s.text(s.cls("home-key")[2]), /Stocks/);
  await s.click(s.cls("action-bar")[0].findAllByType("button")[0]);
  assert.equal(s.cls("preview-key").length, 14);
});

test("inspecting Media on home follows the device into Dev, including its apps and clock", async (t) => {
  const s = await setup(t, { extra: true });
  const [dev, media] = devAndMedia()[0];
  const pages = [row("summary", "stocks", "machines", media, dev)];
  const home = at("root");
  s.server.deck = withHome(deckState(home, true), pages);
  const show = async (view) => {
    s.server.deck = { ...s.server.deck, live: liveAt(view) };
    s.server.screen = screenAt(view);
    s.server.screen.keys[13].icon = true;
    await s.state(view);
    await s.settle();
  };
  await show(home);
  await s.click(s.cls("home-key")[3]);
  assert.ok(s.cls("home-key")[3].props["aria-pressed"]);
  assert.equal(s.cls("edit-where")[0].findAllByType("button").length, 0);
  await show(at("dev", [[0, 4]]));
  assert.match(s.text(s.cls("home-path")[0]), /Dev/);
  assert.match(s.text(s.cls("home-key")[0]), /IDEA/);
  assert.equal(s.cls("home-key")[3].props["aria-pressed"], false);
  assert.match(s.cls("is-wide")[0].findByType("img").props.src, /screen\/icon\/13\.png/);
  for (const selector of ["is-wide", "phys", "knob-dial"]) {
    await s.click(s.cls(selector)[0]);
    assert.equal(s.cls("edit-where")[0].findAllByType("button").length, 0);
  }
  await show(at("media", [[0, 3]]));
  assert.match(s.text(s.cls("home-path")[0]), /Media/);
  assert.equal(s.server.puts.length, 0);
});

test("a late screen after retries refreshes only the missing layout once", async (t) => {
  const s = await setup(t);
  const folder = at("late", [[0, 4]], 1);
  await s.state(folder);
  for (let i = 0; i < 55 && !s.cls("switch-deck-view").length; i++) {
    await act(async () => { await new Promise((r) => setTimeout(r, 100)); });
  }
  assert.equal(s.cls("switch-deck-view").length, 1);
  const read = globalThis.fetch;
  let reads = 0;
  globalThis.fetch = (...args) => {
    if (args[0] === "api/deck") reads++;
    return read(...args);
  };
  t.after(() => { globalThis.fetch = read; });
  s.server.screen = screenAt(folder);
  s.server.deck = deckState(folder);
  await s.event("screen");
  await s.settle();
  assert.equal(s.cls("transfer-up").length, 1);
  assert.match(s.text(s.cls("home-key")[0]), /Stocks/);
  await s.event("screen");
  assert.equal(reads, 1);
  assert.equal(s.server.puts.length, 0);
});

test("a live deck move during page confirmation cannot redirect a folder deletion", async t => {
  const s = await setup(t, { extra: true });
  const dev = at("dev-page2", [[0, 0]], 1);
  const rows = devAndMedia();
  rows[0][0].pages.push(row("stocks"));
  s.server.deck = withHome(deckState(dev, true), rows);
  await s.move(dev);
  await s.click(s.cls("is-remove")[0]);
  await s.move(at("media", [[0, 1]]));
  assert.match(s.text(s.cls("dialog")[0]), /Dev.*2/);
  await s.click(dialogButtons(s)[0]);
  assert.match(s.text(s.cls("home-key")[0]), /IDEA/);
  assert.equal(s.cls("is-remove")[0].props.disabled, true);
  assert.equal(s.server.puts.length, 0);

  s.server.deck = withHome(s.server.deck, devAndMedia(), "t2");
  await s.click(saveButton(s));
  await s.click(dialogButtons(s)[0]);
  await s.settle();
  assert.deepEqual(s.server.puts[0].home_pages, devAndMedia());
  assert.match(s.text(s.cls("home-key")[0]), /이전|Previous|prev/i);
  await s.move(at("feature", [], 0, 6));
  assert.equal(s.cls("is-remove").length, 0);
});

test("an open transfer list holds the folder until dismissed without moving anything", async t => {
  const s = await setup(t);
  const dev = at("dev-list", [[0, 0]]);
  s.server.deck = withHome(deckState(dev), devAndMedia());
  await s.move(dev);
  const destination = () => s.cls("transfer-destination")[0].findByProps({ role: "combobox" });
  await s.click(destination());
  await s.move(at("media-list", [[0, 1]]));
  assert.match(s.text(s.cls("home-key")[0]), /IDEA/);
  assert.equal(destination().props["aria-expanded"], true);
  await act(async () => destination().props.onKeyDown({ key: "Escape", preventDefault() {}, stopPropagation() {} }));
  assert.match(s.text(s.cls("home-key")[0]), /이전|Previous|prev/i);
  assert.equal(s.server.puts.length, 0);
});
