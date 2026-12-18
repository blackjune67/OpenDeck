// The profile screen: one device-shaped editor (no tabs) over one draft. The PUT body omits
// unchanged parts; failures keep the draft; refetches do not reset it.
import assert from "node:assert/strict";
import test from "node:test";
import { choices, choose, isSelect, appMenu } from "./select.mjs";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

const PAGE = "/src/features/profiles/ProfilesPage.jsx";
const text = (n) => (typeof n === "string" ? n : (n.children || []).map(text).join(""));
const row = (...keys) => [...keys, ...Array(10 - keys.length).fill("")];
const folder = { name: "Work", color: "#f7768e", pages: [row("summary", "", "", "", "", "", "", "", "", "up")] };
const actions = ["none", "page", "up", "home", "page_next", "page_prev", "volume_up", "volume_down", "profile"].map((id) => ({
  id, label: id, prefix: id === "page" || id === "profile", directional: ["none", "volume_up", "volume_down"].includes(id),
}));
const profile = (id, extra = {}) => ({
  id, name: `P${id}`, assignments: { "btn:1": "page:2" }, physical: { "phys:0": "volume_up" },
  home_pages: [row("summary", "limits", "agents", "machines", "stocks", "up", folder)], ...extra,
});
// The deck's live place, as the server reports it with every deck read (null: no deck).
let live = null;
const place = (page, folder_path = [], layout_page = 0, view_id = `v${page}`) =>
  ({ profile_id: "A", page, folder_path, layout_page, view_id });
const deckState = (items = [profile("A"), profile("B")]) => ({
  actions, revision: 1, slots: [], global_assignments: {}, live,
  model: { model: "D200X", source: "manual", extra_inputs: true },
  profiles: { active: "A", items, trash: [], max_active: 5, max_trash: 5 },
});

globalThis.sessionStorage = { store: {}, getItem(k) { return this.store[k] ?? null; }, setItem(k, v) { this.store[k] = v; } };
globalThis.window = { addEventListener() {}, removeEventListener() {} };
globalThis.document ??= { addEventListener() {}, removeEventListener() {}, getElementById() { return null; } };

async function setup(t, { toasts = false } = {}) {
  live = null;
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: Page } = await vite.ssrLoadModule(PAGE);
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false, refetchInterval: false } } });
  client.setQueryData(["deck"], deckState());
  client.setQueryData(["deck-screen"], { page: null, page_name: null, rev: 0, keys: [] });
  const requests = [];
  const answers = [];
  globalThis.fetch = async (url, init = {}) => {
    // The app picker's own reads answer from the catalog, outside the queued answers.
    if (url === "api/apps") return { ok: true, status: 200, json: async () => [{ path: "/Applications/IDEA.app", group: "mine" }] };
    if (url === "api/apps/missing") return { ok: true, status: 200, json: async () => [] };
    if (url === "api/apps/pick") {
      const { path } = JSON.parse(init.body);
      return { ok: true, status: 200, json: async () => ({ type: "app", path, name: "IDEA", icon: "" }) };
    }
    // A GIF upload sends the file itself, not JSON.
    const sent = typeof init.body === "string" ? JSON.parse(init.body) : init.body;
    requests.push({ url, method: init.method || "GET", body: sent });
    const { status = 200, body = [] } = answers.shift() || {};
    return { ok: status < 300, status, json: async () => body };
  };
  let ui;
  const { ToastProvider } = await vite.ssrLoadModule("/src/shared/ui/Toast.jsx");
  if (toasts) {
    window.setTimeout = (...args) => setTimeout(...args).unref();
    window.clearTimeout = clearTimeout;
  }
  await act(async () => { ui = create(h(QueryClientProvider, { client }, toasts ? h(ToastProvider, null, h(Page)) : h(Page))); });
  t.after(() => act(() => ui.unmount()));
  const all = (pred) => ui.root.findAll((n) => typeof n.type === "string" && pred(n.props));
  const cls = (name) => all((p) => p.className?.split(" ").includes(name));
  return {
    ui, client, requests, answers, Page,
    // react-query notifies observers on a timer; let it run inside act.
    async serverUpdate(state) {
      await act(async () => { client.setQueryData(["deck"], state); await new Promise((r) => setTimeout(r, 5)); });
    },
    // The deck moves to `page` (or a home location) and finishes drawing it.
    async screen(page, view = place(page), { drawn = true } = {}) {
      const keys = Array.from({ length: 14 }, (_, i) => ({ slot: `btn:${i}`, icon: true, title: `Quote ${i}`, rev: page }));
      live = { active_profile: "A", page, connected: true, view };
      await act(async () => {
        client.setQueryData(["deck"], { ...client.getQueryData(["deck"]), live });
        if (drawn) client.setQueryData(["deck-screen"], { page, page_name: page === 6 ? "Stocks" : null, keys, view });
        await new Promise((r) => setTimeout(r, 5));
      });
    },
    cls,
    one: (name) => cls(name)[0],
    select: (label) => all((p) => p["aria-label"] === label)[0],
    async click(node) { await act(async () => { await node.props.onClick?.({ preventDefault() {}, target: {} }); }); },
    // A Select is opened and a choice clicked; other fields get their change event.
    async change(node, value) {
      if (isSelect(node)) return choose(node, value, ui.root);
      await act(async () => { node.props.onChange({ target: { value } }); });
    },
    dirty: () => cls("action-bar")[0].props.className.includes("is-dirty"),
    homeKeys: () => cls("home-key"),
    // Keys 11–14 (shared by the profile's home and folders), under the 1–10 grid.
    shared: () => cls("key"),
    scope: () => text(all((p) => p.className?.split(" ").includes("inspector-scope"))[0] ?? ""),
    saveButton: () => cls("action-bar")[0].findAll((n) => n.type === "button")[1],
    dialog: () => all((p) => p.role === "dialog")[0],
    // Save, accepting the "home keys will be hidden" question when a draft covers a home slot.
    async save() {
      await act(async () => { await cls("action-bar")[0].findAll((n) => n.type === "button")[1].props.onClick(); });
      const d = all((p) => p.role === "dialog")[0];
      if (d) await act(async () => { await d.findAll((n) => n.type === "button")[0].props.onClick(); await new Promise((r) => setTimeout(r, 5)); });
    },
    discardButton: () => cls("action-bar")[0].findAll((n) => n.type === "button")[0],
  };
}

const D200 = { model: "D200", source: "manual", extra_inputs: false };
const fnSelect = (s) => s.cls("home-inspector")[0].findAll((n) => isSelect(n))[0];
const drag = { preventDefault() {}, dataTransfer: { setData() {}, effectAllowed: "", dropEffect: "" } };

test("one editor, no tabs: the grid, the shared keys and the D200X inputs are on one screen", async (t) => {
  const s = await setup(t);
  assert.equal(s.cls("view-tab").length, 0);
  assert.equal(s.cls("view-tabs").length, 0);
  assert.equal(s.homeKeys().length, 10);
  assert.equal(s.shared().length, 4);
  assert.ok(s.shared()[3].props.className.includes("is-wide"));
  assert.equal(s.cls("phys").length, 2);
  assert.equal(s.cls("knob").length, 3);
  assert.ok(Object.keys(globalThis.sessionStorage.store).every((k) => k !== "opendeck.profileTab"));
});

test("feature previews protect all keys while hardware and explicit Home editing stay available", async (t) => {
  const s = await setup(t);
  await s.screen(6);
  assert.equal(s.homeKeys().length, 0);
  assert.equal(s.shared().length, 0);
  assert.equal(s.cls("preview-key").length, 14);
  assert.equal(s.cls("protected-keys").length, 1);
  assert.equal(s.select("btn:0"), undefined);
  assert.equal(s.cls("swap").length, 0);
  for (const key of s.cls("preview-key")) {
    assert.equal(key.props.onClick, undefined);
    assert.equal(key.props.onDrop, undefined);
    assert.equal(key.props.onDragOver, undefined);
    assert.equal(key.findByType("img").props.draggable, false);
  }
  // Hardware stays editable on a feature screen; changing it holds the place.
  await s.click(s.cls("phys")[1]);
  await s.change(s.select("phys:1"), "volume_down");
  await s.click(s.cls("knob-dial")[0]);
  await s.change(s.select("knob:0:press"), "up");
  assert.equal(s.cls("preview-key").length, 14, "the 14 keys stay locked while an input is edited");
  // Edit Home opens the saved first home page while the deck keeps showing the feature.
  await s.click(s.one("switch-deck-view"));
  assert.equal(s.homeKeys().length, 10);
  assert.equal(s.cls("key-icon").length, 0, "no picture from a screen the deck is not showing");
  await s.click(s.homeKeys()[7]);
  await s.change(s.select("btn:7"), "volume_up");
  // Going back to the deck's screen with changes asks first; keep editing stays here.
  await s.click(s.one("edit-where").findAll((n) => n.type === "button")[0]);
  const ask = s.dialog();
  assert.ok(ask);
  await s.click(ask.findAll((n) => n.type === "button")[2]);
  assert.equal(s.dialog(), undefined);
  assert.equal(s.select("btn:7").props.value, "volume_up");
  assert.equal(s.requests.filter(r => r.method === "PUT").length, 0);
  s.answers.push({ body: deckState() });
  await s.save();
  assert.deepEqual(s.requests.find(r => r.method === "PUT").body, {
    profile_id: "A", assignments: { "btn:1": "page:2", "btn:7": "volume_up" },
    global_assignments: { "phys:1": "volume_down", "knob:0:press": "up" },
  });
  // Saved on the active profile of a connected deck: back to the deck's screen.
  assert.equal(s.cls("preview-key").length, 14);
  await s.screen(0);
  assert.equal(s.homeKeys().length, 10);
  assert.equal(s.cls("switch-deck-view").length, 0);
});

test("D200 feature screens stay read-only and inactive profiles never show their icons", async (t) => {
  const s = await setup(t);
  await s.serverUpdate({ ...deckState(), model: D200 });
  for (const page of [1, 2, 4, 6, 17]) {
    await s.screen(page);
    assert.equal(s.cls("preview-key").length, 14);
    assert.equal(s.homeKeys().length, 0);
    assert.equal(s.cls("extras").length, 0);
    assert.equal(s.cls("phys").length, 0);
  }
  await s.click(s.cls("profile-tab")[1]);
  assert.equal(s.homeKeys().length, 10);
  assert.equal(s.cls("key-icon").length, 0);
  assert.equal(s.dirty(), false);
});

test("a folder on the deck opens in the editor once its own picture arrives, and a selection still follows the deck", async (t) => {
  const s = await setup(t);
  // The deck opens the Work folder (home slot 7). Its picture is still the home page.
  const work = place(0, [[0, 6]], 0, "work");
  await s.screen(0, work, { drawn: false });
  assert.equal(s.homeKeys().length, 0, "never the first home page's keys");
  assert.equal(s.cls("protected-keys").length, 1, "waits for the sync");
  await s.screen(0, work);
  assert.equal(s.cls("transfer-up").length, 1, "inside the folder");
  assert.match(text(s.homeKeys()[0]), /Summary/);
  assert.match(text(s.homeKeys()[9]), /Up/);
  // Another folder that looks the same is a different place until its own picture arrives.
  await s.screen(0, place(0, [[0, 6]], 0, "work-again"), { drawn: false });
  assert.equal(s.homeKeys().length, 0);
  await s.screen(0, place(0, [[0, 6]], 0, "work-again"));
  assert.equal(s.homeKeys().length, 10);
  // Inspecting a slot keeps following the device.
  await s.click(s.homeKeys()[9]);
  assert.equal(s.dirty(), false);
  assert.ok(s.homeKeys()[9].props.className.includes("is-selected"));
  assert.match(s.scope(), /Work/);
  await s.screen(0, place(0));
  assert.equal(s.one("edit-where").findAllByType("button").length, 0);
  assert.equal(s.homeKeys()[9].props["aria-pressed"], false);
  assert.equal(s.dialog(), undefined);
  assert.equal(s.cls("transfer-up").length, 0);
});

test("wide clock choices follow the profile draft and never replace a key action", async (t) => {
  const s = await setup(t);
  const deck = { ...deckState(), clock_styles: ["classic", "dial", "flip", "matrix", "calendar", "progress"] };
  await s.serverUpdate(deck);
  assert.equal(s.cls("clock-picker").length, 0);
  await s.click(s.shared()[3]);
  const radio = i => s.cls("clock-choice")[i].findByType("input");
  assert.equal(s.cls("clock-choice").length, 6);
  for (const choice of s.cls("clock-choice")) {
    assert.match(choice.findByType("img").props.src, /^api\/clocks\/en\/\w+\.png$/);
    assert.equal(choice.findAllByType("source").length, 0);
  }
  assert.equal(radio(0).props.checked, true);
  await s.change(radio(1), "dial");
  assert.equal(s.dirty(), true);
  await s.change(radio(0), "classic");
  assert.equal(s.dirty(), false);
  await s.change(radio(2), "flip");
  await s.change(s.select("btn:13"), "up");
  assert.equal(s.cls("clock-picker").length, 0);
  await s.change(s.select("btn:13"), "");
  assert.equal(radio(2).props.checked, true);
  await s.click(s.discardButton());
  await s.click(s.shared()[3]);
  assert.equal(radio(0).props.checked, true);
  await s.change(radio(3), "matrix");
  s.answers.push({ body: { ...deck, profiles: { ...deck.profiles, items: [profile("A", { clock_style: "matrix" })] } } });
  await s.save();
  assert.deepEqual(s.requests.find(r => r.method === "PUT").body,
    { profile_id: "A", clock_style: "matrix", global_assignments: {} });
  assert.equal(s.dirty(), false);
  await s.click(s.shared()[3]);
  assert.equal(radio(3).props.checked, true);
});

test("the GIF face uploads when there is none, chooses a kept one, then replaces it; problems stay in view", async (t) => {
  const s = await setup(t);
  const deck = { ...deckState(), clock_styles: ["classic", "dial", "gif"], wide_gif: null };
  await s.serverUpdate(deck);
  s.answers.push({ status: 404, body: { error: "missing" } });
  await s.click(s.shared()[3]);
  await act(async () => { await new Promise((r) => setTimeout(r, 5)); });
  assert.deepEqual(s.requests.at(-1), { url: "api/media/wide-gif/A", method: "GET", body: undefined });
  const faces = () => s.cls("clock-choice");
  assert.equal(faces().length, 3);
  const gif = () => faces()[2];
  const inputs = () => gif().findAll((n) => n.type === "input");
  // The file input comes first, so a click anywhere on the card opens the dialog.
  assert.equal(inputs()[0].props.type, "file");
  assert.equal(inputs()[0].props.accept, "image/gif");
  assert.match(inputs()[0].props["aria-label"], /Upload GIF/);
  assert.equal(inputs()[1].props.checked, false);
  assert.equal(inputs()[1].props.tabIndex, -1);
  assert.equal(s.cls("gif-placeholder").length, 1);
  // The size and limits are a tooltip described by the card's input, not text below.
  const tip = s.one("gif-tip");
  assert.equal(tip.props.role, "tooltip");
  assert.equal(inputs()[0].props["aria-describedby"], tip.props.id);
  assert.match(text(tip), /458×196 \(or 916×392\)/);
  assert.match(text(tip), /Up to 10 MB/);
  assert.equal(s.cls("gif-upload").length, 0, "nothing else to say yet");
  // Clicking the card reaches the file input: the dialog opens unless the click only chooses.
  const click = async () => {
    let prevented = false;
    await act(async () => { inputs()[0].props.onClick({ preventDefault() { prevented = true; } }); });
    return !prevented;
  };
  assert.equal(await click(), true, "no GIF yet: the dialog opens to upload one");
  const choose = async (files) => {
    await act(async () => { await inputs()[0].props.onChange({ target: { files, value: "" } }); });
  };

  // A cancelled dialog changes nothing.
  const asked = s.requests.length;
  await choose([]);
  assert.equal(s.requests.length, asked);
  assert.equal(s.dirty(), false);

  s.answers.push({ status: 422, body: { error: "frames_too_large", average_bytes: 90 * 1024 } });
  await choose([{ name: "big.gif" }]);
  assert.deepEqual(s.requests.at(-1), { url: "api/media/wide-gif/A", method: "POST", body: { name: "big.gif" } });
  assert.match(text(s.one("gif-upload")), /average 90 KB, limit 80 KB/);
  assert.equal(inputs()[1].props.checked, false);
  assert.equal(s.dirty(), false, "a refused file changes nothing");

  const preview = "data:image/png;base64,AAAA";
  s.answers.push({ body: { file: "wide.gif", frames: 6, loop_ms: 420, speed: "slow", fps: 12, preview } });
  await choose([{ name: "bear.gif" }]);
  assert.equal(inputs()[1].props.checked, true, "an upload picks the GIF");
  assert.equal(gif().findByType("img").props.src, preview);
  assert.match(inputs()[0].props["aria-label"], /Replace GIF/, "the same click now replaces it");
  assert.match(text(s.one("gif-tip")), /replace it with another GIF/);
  assert.equal(await click(), true, "the chosen GIF: the dialog opens to replace it");

  // Another face, then the kept GIF: a click only chooses it, without the dialog.
  await s.change(faces()[1].findByType("input"), "dial");
  assert.equal(inputs()[1].props.checked, false);
  assert.match(inputs()[0].props["aria-label"], /Choose GIF/);
  assert.match(text(s.one("gif-tip")), /click again to replace it/);
  const before = s.requests.length;
  assert.equal(await click(), false, "a kept GIF is chosen, not replaced");
  assert.equal(inputs()[1].props.checked, true);
  assert.equal(s.requests.length, before, "nothing is uploaded");
  assert.match(inputs()[0].props["aria-label"], /Replace GIF/);
  assert.match(text(s.one("gif-upload")), /6 frames · 0\.4 s/);
  assert.match(text(s.one("gif-upload")), /about 12 per second/);
  assert.doesNotMatch(text(s.one("gif-upload")), /80 KB|458×196/);
  // The wide key previews the first frame as the deck shows it.
  assert.equal(s.shared()[3].findByType("img").props.src, preview);
  assert.equal(s.dirty(), true);

  s.answers.push({ body: { ...deck, profiles: { ...deck.profiles, items: [profile("A", { clock_style: "gif", wide_gif: "wide.gif" })] } } });
  await s.save();
  assert.deepEqual(s.requests.find((r) => r.method === "PUT").body,
    { profile_id: "A", clock_style: "gif", global_assignments: {} });

  // The deck could not play it: say so where the GIF is chosen.
  await s.serverUpdate({ ...client(s), wide_gif: { profile: "A", file: "wide.gif", state: "missing" } });
  await s.click(s.shared()[3]);
  assert.match(text(s.one("gif-upload")), /deck shows the classic clock/);
});

test("a kept GIF that no longer reads opens the dialog to upload again", async (t) => {
  const s = await setup(t);
  await s.serverUpdate({ ...deckState(), clock_styles: ["classic", "gif"], wide_gif: null });
  s.answers.push({ status: 422, body: { error: "broken_gif" } });
  await s.click(s.shared()[3]);
  await act(async () => { await new Promise((r) => setTimeout(r, 5)); });
  const file = s.cls("gif-face")[0].findAll((n) => n.type === "input")[0];
  assert.match(file.props["aria-label"], /Upload GIF/);
  let prevented = false;
  await act(async () => { file.props.onClick({ preventDefault() { prevented = true; } }); });
  assert.equal(prevented, false);
  assert.match(text(s.one("gif-upload")), /can't be read/);
});

const client = (s) => s.client.getQueryData(["deck"]);

test("one draft: a first-home action, a home slot and a shared key go out in one PUT with only what changed", async (t) => {
  const s = await setup(t);
  assert.equal(s.dirty(), false);
  // A slot that holds something never offers a device action: nothing new may cover it.
  assert.equal(s.select("btn:0"), undefined);
  // An empty first-home slot does; the slot then shows the action over it.
  await s.click(s.homeKeys()[7]);
  await s.change(s.select("btn:7"), "home");
  assert.equal(s.dirty(), true);
  assert.ok(s.homeKeys()[7].props.className.includes("is-reserved"));
  // Slot 3 holds the retired Agents shortcut: it is shown as retired so it can be replaced.
  await s.click(s.homeKeys()[2]);
  const fn = fnSelect(s);
  assert.equal(fn.props.value, "agents");
  assert.ok(choices(fn, s.ui.root).some((o) => o.value === "agents" && o.label === "Agents (retired)"));
  await s.change(fn, "home");
  await s.click(s.shared()[0]);
  await s.change(s.select("btn:10"), "volume_up");
  s.answers.push({ body: deckState() });
  await s.save();
  const put = s.requests.find((r) => r.method === "PUT");
  assert.equal(put.url, "api/deck/assignments");
  assert.deepEqual(Object.keys(put.body).sort(), ["assignments", "global_assignments", "home_pages", "profile_id"]);
  assert.equal(put.body.profile_id, "A");
  assert.deepEqual(put.body.assignments, { "btn:1": "page:2", "btn:7": "home", "btn:10": "volume_up" });
  assert.deepEqual(put.body.global_assignments, {});
  assert.equal(put.body.home_pages[0][2], "home");
  // Folders gain a restore identity when saved; nothing else in them changes.
  const saved = put.body.home_pages[0][6];
  assert.equal(typeof saved.restoreId, "string");
  assert.deepEqual({ ...saved, restoreId: undefined, pages: undefined }, { ...folder, restoreId: undefined, pages: undefined });
  assert.equal(s.dirty(), false);
});

test("D200X buttons are round keys with their name and function under them, as knobs have", async (t) => {
  const s = await setup(t);
  const inputs = s.cls("phys-input");
  assert.equal(inputs.length, 2);
  // The round button holds no text; the name, then the function chip, sit under it.
  const button = (i) => inputs[i].findAll((n) => n.type === "button")[0];
  assert.equal(button(0).props.className.split(" ")[0], "phys");
  assert.equal(button(0).children.length, 0);
  const lines = (i) => inputs[i].children.slice(1).map((n) => [n.props.className, text(n)]);
  await s.click(button(1));
  await s.change(s.select("phys:1"), "home");
  assert.deepEqual(lines(1), [["knob-name", "B2"], ["knob-caps", "home"]]); // the fixture names actions by id
  assert.ok(button(1).props.className.includes("is-selected"));
  // Not assigned: the chip line stays empty, as a knob's does.
  assert.equal(lines(0)[0][1], "B1");
  assert.equal(lines(0)[1][0], "knob-caps");
});

test("device actions exist only on the first home page; other pages and folders edit the layout", async (t) => {
  const s = await setup(t);
  // The Work folder: an empty slot offers apps and functions, not a device action.
  await s.click(s.homeKeys()[6]);
  await s.click(s.one("folder-open"));
  await s.click(s.homeKeys()[3]);
  assert.equal(s.select("btn:3"), undefined);
  assert.ok(fnSelect(s));
  // A second home page: the same.
  await s.click(s.one("transfer-up"));
  await s.click(s.cls("transfer-page")[1]); // add page 2
  await s.click(s.homeKeys()[0]);
  assert.equal(s.select("btn:0"), undefined);
});

test("double-clicking a folder key opens it like its Open button; a click only selects, other keys ignore it", async (t) => {
  const s = await setup(t);
  const dbl = async (node) => { await act(async () => { node.props.onDoubleClick?.({ preventDefault() {}, target: {} }); }); };
  const inside = () => s.cls("transfer-up").length > 0;
  const selected = () => s.homeKeys().findIndex((k) => k.props["aria-pressed"]);
  // A pending edit stays, as with the Open button: entering a folder does not ask to save.
  await s.click(s.cls("phys")[1]);
  await s.change(s.select("phys:1"), "volume_down");
  assert.equal(s.dirty(), true);
  // A click on a folder key selects it and stays on Home.
  await s.click(s.homeKeys()[6]);
  assert.equal(selected(), 6);
  assert.equal(inside(), false);
  assert.match(s.homeKeys()[6].props.title, /Work/);
  // A double click on a key that is not a folder does nothing.
  await s.click(s.homeKeys()[2]);
  await dbl(s.homeKeys()[2]);
  assert.equal(inside(), false);
  assert.equal(selected(), 2);
  assert.equal(s.homeKeys()[2].props.title, undefined, "only folder keys get the hint");
  // A double click on the folder key opens it at its first page and slot.
  await s.click(s.homeKeys()[6]);
  await dbl(s.homeKeys()[6]);
  assert.equal(inside(), true);
  assert.equal(selected(), 0);
  assert.match(text(s.one("home-path")), /\/ Work/);
  assert.equal(s.dirty(), true, "the pending edit is kept");
});

test("a folder's panel opens it first, then its settings, a fixed short press and one long press; saves and discards like any edit", async (t) => {
  const s = await setup(t);
  await s.serverUpdate({ ...deckState(), layout_format: 2 });
  await s.click(s.homeKeys()[6]);
  const panel = () => s.one("home-inspector");
  const order = () => panel().findAll((n) => typeof n.type === "string" && ["folder-open", "folder-section", "folder-manage", "danger-zone"]
    .some((c) => n.props.className?.split(" ").includes(c))).map((n) => n.props.className.split(" ").find((c) => c.startsWith("folder-") || c === "danger-zone"));
  assert.deepEqual(order(), ["folder-open", "folder-section", "folder-section", "folder-manage", "danger-zone"]);
  assert.equal(s.cls("folder-open").length, 1, "one open button");
  assert.deepEqual(s.cls("folder-section-title").map(text), ["Folder settings", "Button actions"]);
  // The short press is read-only text with a described lock; only the long press is a picker.
  const fixed = s.one("folder-fixed");
  assert.match(text(fixed), /Short press.*Open folder/);
  assert.equal(fixed.findAll((n) => ["select", "button", "input"].includes(n.type)).length, 0);
  assert.equal(fixed.findAll((n) => n.props["aria-label"] === "Fixed action").length, 1);
  assert.equal(s.cls("press-hold").length, 1, "one long-press picker");
  assert.ok(s.one("folder-actions").findAll((n) => n.props.className?.includes("press-hold")).length > 0);
  assert.equal(s.one("folder-manage").props.open, false);

  // Rename, recolor and a long press, then save: all three go out and the folder keeps its keys.
  const nameInput = panel().findAll((n) => n.type === "input" && n.props.placeholder === "Work")[0];
  await s.change(nameInput, "Dev");
  await act(async () => { panel().findByType("form").props.onSubmit({ preventDefault() {} }); });
  assert.match(text(s.one("folder-open")), /Open Dev/);
  const color = panel().findAll((n) => n.type === "input" && n.props.type === "color")[0];
  await s.change(color, "#123456");
  await s.change(s.one("press-hold").findAll(isSelect)[0], "home");
  assert.equal(s.dirty(), true);
  const savedFolder = { ...folder, name: "Dev", color: "#123456", long_press: "home" };
  s.answers.push({ body: { ...deckState([profile("A", { home_pages: [row("summary", "limits", "agents", "machines", "stocks", "up", savedFolder)] }), profile("B")]), layout_format: 2 } });
  await s.save();
  const sent = s.requests.find((r) => r.method === "PUT").body.home_pages[0][6];
  assert.equal(sent.name, "Dev");
  assert.equal(sent.color, "#123456");
  assert.equal(sent.long_press, "home");
  assert.equal(sent.pages[0][0], "summary");

  // A folder that already has a long press keeps it while it is decorated.
  await s.click(s.homeKeys()[6]);
  await s.change(panel().findAll((n) => n.type === "input" && n.props.type === "color")[0], "#abcdef");
  await act(async () => {
    await panel().findAll((n) => n.type === "input" && n.props.type === "file")[0]
      .props.onChange({ target: { files: [{ type: "image/png" }], value: "x" } });
    await new Promise((r) => setTimeout(r, 5));
  });
  const decorated = () => s.client.getQueryData(["deck"]);
  assert.equal(s.dirty(), true);
  assert.equal(s.one("press-hold").findAll(isSelect)[0].props.value, "home");
  // A live deck update with the section open leaves it open and the draft as it was.
  await act(async () => { s.one("folder-manage").props.onToggle({ currentTarget: { open: true } }); });
  await s.screen(0);
  assert.equal(s.one("folder-manage").props.open, true);
  assert.equal(s.dirty(), true);
  assert.equal(decorated().profiles.items[0].home_pages[0][6].name, "Dev", "the saved folder is untouched");
  await s.click(s.discardButton());

  // Discard puts everything back.
  await s.click(s.homeKeys()[6]);
  await s.change(s.one("press-hold").findAll(isSelect)[0], "up");
  await s.click(s.discardButton());
  await s.click(s.homeKeys()[6]);
  assert.equal(s.one("press-hold").findAll(isSelect)[0].props.value, "home", "back to the saved long press");
  // Other keys keep their own panel.
  await s.click(s.homeKeys()[0]);
  assert.equal(s.cls("folder-section").length + s.cls("folder-manage").length + s.cls("folder-open").length, 0);
  assert.ok(s.cls("transfer-destination").length === 1);
});

test("unchanged parts are omitted: a hardware-only edit sends only the changed global", async (t) => {
  const s = await setup(t);
  await s.click(s.cls("phys")[1]);
  await s.change(s.select("phys:1"), "volume_down");
  s.answers.push({ body: deckState() });
  await s.save();
  const put = s.requests.find((r) => r.method === "PUT");
  assert.deepEqual(put.body, { profile_id: "A", global_assignments: { "phys:1": "volume_down" } });
});

test("T07: where each input applies, on a D200X and on a D200 that keeps the hidden inputs", async (t) => {
  const s = await setup(t);
  await s.click(s.homeKeys()[0]);
  assert.match(s.scope(), /Home.*1/, "key 1: this page");
  await s.click(s.shared()[0]);
  assert.match(s.scope(), /home and every folder/, "key 11: shared");
  await s.click(s.shared()[3]);
  assert.match(s.scope(), /home and every folder/, "key 14: shared");
  await s.click(s.cls("phys")[0]);
  assert.match(s.scope(), /this profile/i, "buttons: the profile");
  await s.click(s.cls("knob-dial")[1]);
  assert.match(s.scope(), /this profile/i, "knobs: the profile");
  await s.click(s.discardButton());
  // D200: no buttons or knobs anywhere, and a save neither sends nor drops the stored ones.
  await s.serverUpdate({ ...deckState(), model: D200 });
  assert.equal(s.cls("phys").length, 0);
  assert.equal(s.cls("knob").length, 0);
  assert.equal(s.cls("extras").length, 0);
  assert.equal(s.cls("deck-note").length, 1);
  await s.click(s.shared()[1]);
  await s.change(s.select("btn:11"), "home");
  s.answers.push({ body: deckState() });
  await s.save();
  assert.deepEqual(s.requests.find((r) => r.method === "PUT").body.global_assignments, {});
});

test("a failed save keeps the draft and shows the server's field errors", async (t) => {
  const s = await setup(t);
  await s.click(s.shared()[0]);
  await s.change(s.select("btn:10"), "home");
  s.answers.push({ status: 422, body: { error: "invalid", errors: { "btn:10": "bad" } } });
  await s.save();
  assert.equal(s.dirty(), true);
  assert.equal(s.cls("errors").length, 1);
  await s.click(s.discardButton());
  assert.equal(s.dirty(), false);
  assert.equal(s.cls("errors").length, 0);
});

test("a refetch keeps the draft; deleting the edited profile keeps it too, until the user decides", async (t) => {
  const s = await setup(t);
  await s.click(s.cls("profile-tab")[1]); // edit B, not the device's active A
  await s.click(s.shared()[0]);
  await s.change(s.select("btn:10"), "home");
  await s.serverUpdate({ ...deckState(), revision: 2 });
  assert.equal(s.dirty(), true);
  await s.serverUpdate(deckState([profile("A")]));
  assert.equal(s.dirty(), true, "a deleted profile does not take the draft with it");
  const missing = s.one("draft-missing");
  assert.ok(missing);
  assert.equal(s.select("btn:10").props.value, "home");
  // Discarding returns to the deck's profile.
  await s.click(missing.findAll((n) => n.type === "button").at(-1));
  assert.equal(s.dirty(), false);
  assert.equal(s.cls("draft-missing").length, 0);
  assert.ok(s.cls("profile-tab")[0].props.className.includes("is-selected"));
});

test("switching profiles with unsaved edits asks first; Discard switches and drops the draft", async (t) => {
  const s = await setup(t);
  await s.click(s.shared()[0]);
  await s.change(s.select("btn:10"), "home");
  await s.click(s.cls("profile-tab")[1]);
  const dialog = s.cls("dialog")[0];
  assert.ok(dialog);
  const discard = dialog.findAll((n) => n.type === "button")[1];
  await s.click(discard);
  assert.equal(s.cls("dialog").length, 0);
  assert.equal(s.dirty(), false);
  assert.ok(s.cls("profile-tab")[1].props.className.includes("is-selected"));
});

test("shared keys trade places among themselves; a key 1–10 never lands on them, and says why", async (t) => {
  const s = await setup(t);
  await s.serverUpdate(deckState([profile("A", { assignments: { "btn:1": "page:2", "btn:10": "volume_up" } }), profile("B")]));
  assert.equal(s.shared()[1].props.draggable, true, "11 holds an action: it can move");
  await act(async () => { s.shared()[0].props.onDragStart(drag); });
  assert.match(text(s.one("scope-hint")), /cannot trade places/);
  await act(async () => { s.shared()[2].props.onDrop(drag); });
  // A key 1–10 dragged over a shared key: refused, with the reason under the grid.
  await act(async () => { s.homeKeys()[0].props.onDragStart(drag); });
  let accepted = false;
  await act(async () => { s.shared()[1].props.onDragOver({ ...drag, preventDefault() { accepted = true; } }); });
  assert.equal(accepted, false);
  assert.ok(s.one("scope-hint").props.className.includes("is-alert"));
  assert.equal(s.one("scope-hint").props.role, "alert");
  s.answers.push({ body: deckState() });
  await s.save();
  const put = s.requests.find((r) => r.method === "PUT");
  assert.deepEqual(put.body.assignments, { "btn:1": "page:2", "btn:12": "volume_up" });
  assert.equal(put.body.home_pages, undefined, "the home layout did not move");
});

test("an existing first-home action shows both sides and clears to Page default; None saves a key that is off", async (t) => {
  const s = await setup(t);
  s.answers.push({ body: deckState() }, { body: deckState() });
  // Key 2 holds Limits under the profile key page:2.
  await s.click(s.homeKeys()[1]);
  assert.ok(s.homeKeys()[1].props.className.includes("is-reserved"));
  assert.match(text(s.one("hidden-under")), /Limits/);
  assert.match(text(s.one("cover-warning")), /key 2/i);
  await s.change(s.select("btn:1"), "");
  assert.equal(s.dirty(), true);
  assert.equal(s.homeKeys()[1].props.className.includes("is-reserved"), false, "Limits shows again");
  assert.equal(s.select("btn:1"), undefined, "and cannot be covered again");
  await s.save();
  assert.deepEqual(s.requests.at(-1).body.assignments, {}, "page:2 is removed, not replaced with none");
  await s.click(s.shared()[1]);
  await s.change(s.select("btn:11"), "none");
  await s.save();
  assert.deepEqual(s.requests.at(-1).body.assignments, { "btn:1": "page:2", "btn:11": "none" });
});

test("replacing an existing key function lists it before saving; a first assignment does not ask", async (t) => {
  const s = await setup(t);
  s.answers.push({ body: deckState() });
  await s.click(s.homeKeys()[1]);
  await s.change(s.select("btn:1"), "page:3");
  await act(async () => { await s.saveButton().props.onClick(); });
  assert.match(text(s.dialog()), /Key 2: .* → /, "page:2 is replaced");
  await act(async () => { s.dialog().findAll((n) => n.type === "button")[1].props.onClick(); });
  await s.change(s.select("btn:1"), "page:2");
  await s.click(s.homeKeys()[8]);
  await s.change(s.select("btn:8"), "home");
  await act(async () => { await s.saveButton().props.onClick(); });
  assert.equal(s.dialog(), undefined, "key 9 was empty on home and had no assignment");
  assert.deepEqual(s.requests.at(-1).body.assignments, { "btn:1": "page:2", "btn:8": "home" });
});

test("trashing a home folder says its contents go to the trash too", async (t) => {
  const s = await setup(t);
  await s.click(s.homeKeys()[6]);
  await s.click(s.ui.root.find((n) => n.type === "button" && n.props.className === "btn btn-sm btn-quiet btn-danger"));
  await act(async () => { await s.saveButton().props.onClick(); });
  assert.match(text(s.dialog()), /‘Work’ folder → trash\. Its 0 subfolders and 2 buttons go to the trash/);
});

test("covering the wide key warns when its long press was a folder page's only exit", async (t) => {
  const s = await setup(t);
  const app = { type: "app", name: "Example", path: "/Applications/Example.app" };
  const trapped = { name: "Dev", pages: [row("up"), row()] };
  trapped.pages[0][8] = "page_next";
  const items = [profile("A", { assignments: { "btn:10": app, "btn:11": app, "btn:12": app }, home_pages: [row(...Array(7).fill(""), trapped)] }), profile("B")];
  await s.serverUpdate(deckState(items));
  await s.click(s.shared()[3]);
  assert.equal(s.cls("cover-warning").length, 0);
  await s.change(s.select("btn:13"), "volume_up");
  assert.match(text(s.one("cover-warning")), /turns off holding it to go up, so ‘Dev’ page 2 has no way out/);
  assert.equal(s.saveButton().props.disabled, true, "the save stays blocked as before");
  await s.change(s.select("btn:13"), "");
  assert.equal(s.cls("cover-warning").length, 0);
  await s.click(s.shared()[0]);
  await s.change(s.select("btn:10"), "page_prev");
  await s.click(s.shared()[3]);
  await s.change(s.select("btn:13"), "volume_up");
  assert.equal(s.cls("cover-warning").length, 0, "page 2 can page back to Up: no warning");
});

test("stage 3 done: without a tab, a Dev app, a Media key, a shared key, the clock and a knob in one save", async (t) => {
  const s = await setup(t);
  const dev = { name: "Dev", restoreId: "d", pages: [row({ type: "app", name: "Code", path: "/Applications/Code.app" })] };
  const media = { name: "Media", restoreId: "m", pages: [row("media_previous", "", "media_next", "media_mute")] };
  const deck = { ...deckState([profile("A", { home_pages: [row(dev, media)] })]), clock_styles: ["classic", "dial"] };
  await s.serverUpdate(deck);
  // Dev: pick an app for the empty key 2.
  await s.click(s.homeKeys()[0]);
  await s.click(s.one("folder-open"));
  await s.click(s.homeKeys()[1]);
  await act(async () => { appMenu(s.ui.root).props.onClick(); await new Promise((r) => setTimeout(r, 10)); });
  await act(async () => { s.ui.root.findAll((n) => n.type === "li" && n.props.className?.includes("app-menu-item"))[0].props.onClick(); await new Promise((r) => setTimeout(r, 10)); });
  assert.match(text(s.homeKeys()[1]), /IDEA/);
  // Media: the play key 2.
  await s.click(s.one("transfer-up"));
  await s.click(s.homeKeys()[1]);
  await s.click(s.one("folder-open"));
  await s.click(s.homeKeys()[1]);
  await s.change(fnSelect(s), "media_play_pause");
  // A bottom key, the clock and a knob.
  await s.click(s.shared()[2]);
  await s.change(s.select("btn:12"), "volume_up");
  await s.click(s.shared()[3]);
  await s.change(s.cls("clock-choice")[1].findByType("input"), "dial");
  await s.click(s.cls("knob-dial")[2]);
  await s.change(s.select("knob:2:press"), "home");
  s.answers.push({ body: deck });
  await s.save();
  const puts = s.requests.filter((r) => r.method === "PUT");
  assert.equal(puts.length, 1);
  const body = puts[0].body;
  assert.equal(body.home_pages[0][0].pages[0][1].path, "/Applications/IDEA.app");
  assert.equal(body.home_pages[0][1].pages[0][1], "media_play_pause");
  assert.equal(body.assignments["btn:12"], "volume_up");
  assert.equal(body.clock_style, "dial");
  assert.deepEqual(body.global_assignments, { "knob:2:press": "home" });
});

test("quick setup follows while browsing, holds unfinished input and releases on cancel", async (t) => {
  const s = await setup(t);
  const button = (label) => s.one("quick-setup").findAll((n) => n.type === "button" && (n.props["aria-label"] ?? text(n)) === label)[0];
  const work = place(0, [[0, 6]], 0, "work");
  await s.screen(0);
  await s.click(button("New folder"));
  await s.screen(0, work);
  assert.equal(s.cls("transfer-up").length, 1);
  await s.change(s.one("setup-field").findByType("input"), "Dev");
  const source = s.homeKeys()[0];
  await act(async () => source.props.onDragStart(drag));
  await s.screen(0);
  await act(async () => source.props.onDragEnd());
  assert.equal(s.cls("transfer-up").length, 1, "typing keeps the folder open");
  assert.equal(s.one("setup-field").findByType("input").props.value, "Dev");
  await s.click(button("Cancel"));
  assert.equal(s.cls("transfer-up").length, 0);
  assert.equal(s.dirty(), false);

  await s.click(button("New folder"));
  await s.change(s.one("setup-field").findByType("input"), "Dev");
  await s.click(button("Add New folder"));
  await s.screen(0, work);
  assert.match(text(s.one("home-path")), /Dev/, "adding and navigating in one click keeps the draft");
  assert.equal(s.dirty(), true);
  await s.click(s.discardButton());
  assert.match(text(s.one("home-path")), /Work/);
});

test("a picker opened while browsing resumes the deck when cancelled after a move", async (t) => {
  const s = await setup(t);
  await s.screen(0);
  await s.click(s.homeKeys()[6]);
  await s.click(s.one("folder-open"));
  await s.click(s.homeKeys()[3]);
  const menu = () => appMenu(s.ui.root);
  await s.click(menu());
  await s.screen(6);
  assert.equal(s.cls("app-menu").length, 1);
  assert.match(text(s.one("home-path")), /Work/);
  await s.click(menu());
  assert.equal(s.cls("preview-key").length, 14);
});

test("after a save ends the session, the first edit from an open quick setup is kept", async (t) => {
  const s = await setup(t);
  // The quick setup choice is open before the save.
  const chip = s.ui.root.findAll((n) => n.type === "button" && text(n) === "New folder")[0];
  await s.click(chip);
  // A save ends the edit session; nothing is pinned until the next interaction.
  await s.click(s.shared()[0]);
  await s.change(s.select("btn:10"), "volume_up");
  s.answers.push({ body: deckState() });
  await s.save();
  assert.equal(s.dirty(), false);
  // No focus event (as in Safari): the add itself must start the session and keep the folder.
  const add = s.ui.root.findAll((n) => n.type === "button" && n.props["aria-label"] === "Add New folder")[0];
  await s.click(add);
  assert.equal(s.dirty(), true, "the new folder is in the draft");
  assert.ok(s.ui.root.findAll((n) => n.type === "span" && text(n) === " / New folder").length > 0, "its folder opened");
});

test("after going back to the deck's screen, the first add is kept", async (t) => {
  const s = await setup(t);
  await s.screen(0, place(0));
  // Pin the editor in a folder, then go back to the deck's screen: the session ends there.
  await s.click(s.homeKeys()[6]);
  await s.click(s.one("folder-open"));
  const toDeck = s.ui.root.findAll((n) => n.type === "button" && text(n) === "Go to deck screen")[0];
  assert.ok(toDeck, "the go-back button");
  const chip = s.ui.root.findAll((n) => n.type === "button" && text(n) === "New folder")[0];
  await s.click(chip);
  await s.click(toDeck);
  const add = s.ui.root.findAll((n) => n.type === "button" && n.props["aria-label"] === "Add New folder")[0];
  await s.click(add);
  assert.equal(s.dirty(), true, "the new folder is in the draft");
});

test("an edit made while a save is in flight stays as a change on top of what was saved", async (t) => {
  const s = await setup(t);
  await s.click(s.shared()[0]);
  await s.change(s.select("btn:10"), "volume_up");
  let release;
  const gate = new Promise((r) => { release = r; });
  const real = globalThis.fetch;
  globalThis.fetch = async (url, init = {}) => { if (init.method === "PUT") await gate; return real(url, init); };
  t.after(() => { globalThis.fetch = real; });
  const saved = profile("A", { assignments: { "btn:1": "page:2", "btn:10": "volume_up" } });
  s.answers.push({ body: deckState([saved, profile("B")]) });
  let pending;
  await act(async () => { pending = s.saveButton().props.onClick(); });
  // The second shared key changes before the answer arrives.
  await s.click(s.shared()[1]);
  await s.change(s.select("btn:11"), "volume_down");
  release();
  await act(async () => { await pending; await new Promise((r) => setTimeout(r, 5)); });
  assert.equal(s.dirty(), true, "the later edit is still unsaved");
  s.answers.push({ body: deckState() });
  await s.save();
  const puts = s.requests.filter((r) => r.method === "PUT");
  assert.equal(puts.length, 2);
  assert.deepEqual(puts[1].body.assignments, { "btn:1": "page:2", "btn:10": "volume_up", "btn:11": "volume_down" });
});

test("right after a save, an inspector edit without a focus event (Safari) is kept", async (t) => {
  const s = await setup(t);
  // The Work folder stays selected through a save of its own name.
  await s.click(s.homeKeys()[6]);
  const inspector = () => s.cls("home-inspector")[0];
  const name = inspector().findAll((n) => n.type === "input" && String(n.props.id || "").endsWith("name"))[0];
  assert.ok(name, "the folder name field");
  await s.change(name, "Work 2");
  await act(async () => { inspector().findAll((n) => n.type === "form")[0].props.onSubmit({ preventDefault() {} }); });
  assert.equal(s.dirty(), true, "renamed");
  s.answers.push({ body: deckState([profile("A", { home_pages: [row("summary", "limits", "agents", "machines", "stocks", "up", { ...folder, name: "Work 2" })] }), profile("B")]) });
  await s.save();
  assert.equal(s.dirty(), false);
  // Without any click or focus first, the inspector's delete is the first interaction.
  const del = s.cls("home-inspector")[0].findAll((n) => n.type === "button" && n.props.className?.includes("btn-danger"))[0];
  assert.ok(del, "the folder is still selected");
  await s.click(del);
  assert.equal(s.dirty(), true, "the folder delete is in the draft");
});
test("save and go: an edit made while that save is in flight keeps the user on the profile", async (t) => {
  const s = await setup(t);
  await s.click(s.shared()[0]);
  await s.change(s.select("btn:10"), "volume_up");
  await s.click(s.cls("profile-tab")[1]);
  const saveAndGo = s.cls("dialog")[0].findAll((n) => n.type === "button")[0];
  assert.equal(text(saveAndGo), "Save and go");
  let release;
  const gate = new Promise((r) => { release = r; });
  const real = globalThis.fetch;
  globalThis.fetch = async (url, init = {}) => { if (init.method === "PUT") await gate; return real(url, init); };
  t.after(() => { globalThis.fetch = real; });
  s.answers.push({ body: deckState([profile("A", { assignments: { "btn:1": "page:2", "btn:10": "volume_up" } }), profile("B")]) });
  let pending;
  await act(async () => { pending = saveAndGo.props.onClick(); });
  await s.click(s.shared()[1]);
  await s.change(s.select("btn:11"), "volume_down");
  release();
  await act(async () => { await pending; await new Promise((r) => setTimeout(r, 5)); });
  assert.equal(s.dirty(), true, "the later edit is kept");
  assert.ok(s.cls("profile-tab")[0].props.className.includes("is-selected"), "still on A");
});

test("leaving the page with save and go: an edit made during that save stays, and the page stays", async (t) => {
  const s = await setup(t);
  await s.click(s.shared()[0]);
  await s.change(s.select("btn:10"), "volume_up");
  const calls = [];
  const leave = (status) => ({ status, proceed: () => calls.push("proceed"), reset: () => calls.push("reset") });
  await act(async () => { s.ui.update(h(QueryClientProvider, { client: s.client }, h(s.Page, { leave: leave("blocked") }))); });
  const saveAndGo = s.cls("dialog")[0].findAll((n) => n.type === "button")[0];
  assert.equal(text(saveAndGo), "Save and go");
  let release;
  const gate = new Promise((r) => { release = r; });
  const real = globalThis.fetch;
  globalThis.fetch = async (url, init = {}) => { if (init.method === "PUT") await gate; return real(url, init); };
  t.after(() => { globalThis.fetch = real; });
  s.answers.push({ body: deckState([profile("A", { assignments: { "btn:1": "page:2", "btn:10": "volume_up" } }), profile("B")]) });
  let pending;
  await act(async () => { pending = saveAndGo.props.onClick(); });
  await s.click(s.shared()[1]);
  await s.change(s.select("btn:11"), "volume_down");
  release();
  await act(async () => { await pending; await new Promise((r) => setTimeout(r, 5)); });
  assert.deepEqual(calls, ["reset"], "the router is told to stay");
  assert.equal(s.dirty(), true);
});

test("an app picker holds its target through device moves, resumes on cancel and keeps a real change", async (t) => {
  const s = await setup(t);
  const work = place(0, [[0, 6]], 0, "work");
  const menu = () => appMenu(s.ui.root);
  const open = async () => {
    await s.click(s.homeKeys()[7]);
    await s.click(menu());
  };
  await s.screen(0);
  await open();
  await s.screen(0, work);
  assert.equal(s.cls("transfer-up").length, 0);
  assert.equal(s.cls("app-menu").length, 1);
  await s.click(menu());
  assert.equal(s.cls("transfer-up").length, 1);
  assert.equal(s.dirty(), false);
  await s.screen(0);
  await open();
  await s.screen(0, work);
  await s.click(s.ui.root.findAll((n) => n.type === "li" && n.props.className?.includes("app-menu-item"))[0]);
  assert.equal(s.cls("app-menu").length, 0);
  assert.match(text(s.homeKeys()[7]), /IDEA/);
  assert.equal(s.dirty(), true);
  await s.click(s.discardButton());
  assert.equal(s.cls("transfer-up").length, 1);
});

test("dragging holds the current view until dragend, while a drop keeps its draft", async (t) => {
  const s = await setup(t);
  const work = place(0, [[0, 6]], 0, "work");
  for (const drop of [false, true]) {
    await s.screen(0);
    const source = s.homeKeys()[0];
    await act(async () => source.props.onDragStart(drag));
    await s.screen(0, work);
    assert.equal(s.cls("transfer-up").length, 0);
    if (drop) await act(async () => s.homeKeys()[7].props.onDrop(drag));
    await act(async () => source.props.onDragEnd());
    assert.equal(s.cls("transfer-up").length, drop ? 0 : 1);
    assert.equal(s.dirty(), drop);
    if (drop) assert.match(text(s.homeKeys()[7]), /Summary/);
  }
});

test("a pinned editor shows its own static clock, respects a draft or off key and resumes live on discard", async (t) => {
  const s = await setup(t);
  const deck = { ...deckState([profile("A", { clock_style: "calendar" })]), clock_styles: ["classic", "calendar", "dial"] };
  await s.serverUpdate(deck);
  await s.screen(0);
  const wide = () => s.shared()[3];
  const src = () => wide().findByType("img").props.src;
  assert.match(src(), /screen\/icon\/13\.png/);
  await s.click(s.homeKeys()[7]);
  await s.change(fnSelect(s), "stocks");
  await s.screen(6);
  assert.equal(src(), "api/clocks/en/calendar.png");
  assert.match(text(wide()), /Clock preview/);
  await s.click(wide());
  await s.change(s.cls("clock-choice")[2].findByType("input"), "dial");
  assert.equal(src(), "api/clocks/en/dial.png");
  await s.change(s.select("btn:13"), "none");
  assert.equal(wide().findAllByType("img").length, 0);
  await s.change(s.select("btn:13"), "");
  assert.equal(src(), "api/clocks/en/dial.png");
  await s.click(s.discardButton());
  assert.equal(s.cls("preview-key").length, 14);
  await s.screen(0);
  assert.match(src(), /screen\/icon\/13\.png/);
});

test("tap and hold edit independently on all display keys and never on hardware or feature previews", async t => {
  const s = await setup(t);
  const p = profile("A", { assignments: {}, home_pages: [row("summary", "machines", "stocks", folder)] });
  const state = { ...deckState([p]), layout_format: 2 };
  await s.serverUpdate(state);
  const picker = () => s.one("press-hold")?.findAll(isSelect)[0];
  for (let i = 0; i < 14; i++) {
    await s.click(i < 10 ? s.homeKeys()[i] : s.shared()[i - 10]);
    assert.ok(picker(), `key ${i + 1}`);
    const values = choices(picker(), s.ui.root).map(o => o.value);
    assert.ok(values.includes("volume_up") && values.includes(""));
    assert.ok(!values.includes("app") && !values.includes("none") && !values.includes("profile:"));
  }
  await s.change(picker(), "volume_down");
  await s.click(s.homeKeys()[0]);
  await s.change(picker(), "volume_up");
  assert.equal(fnSelect(s).props.value, "summary");
  assert.equal(s.cls("hold-badge").length, 2);
  await s.click(s.homeKeys()[3]);
  await s.change(picker(), "up");
  await s.click(s.one("folder-open"));
  assert.equal(picker().props.value, "");
  await s.change(picker(), "home");
  await s.click(s.cls("phys")[0]);
  assert.equal(picker(), undefined);
  await s.click(s.cls("knob-dial")[0]);
  assert.equal(picker(), undefined);
  s.answers.push({ status: 422, body: { errors: { _: "test" } } });
  await s.click(s.saveButton());
  assert.equal(s.dialog(), undefined, "adding holds never overwrites a tap");
  const sent = s.requests.at(-1).body;
  assert.equal(sent.assignments, undefined);
  assert.deepEqual(sent.global_assignments, {});
  assert.deepEqual(sent.long_press, { "btn:13": "volume_down" });
  assert.deepEqual(sent.home_pages[0][0], { type: "press", tap: "summary", long_press: "volume_up" });
  assert.equal(sent.home_pages[0][3].long_press, "up");
  assert.equal(sent.home_pages[0][3].pages[0][0].long_press, "home");
  assert.equal(sent.home_pages[0][3].pages[0][0].tap, "summary");
});

test("feature screens and details never offer a hold picker", async t => {
  const s = await setup(t);
  for (const page of [1, 2, 4, 6, 17]) {
    await s.screen(page);
    assert.equal(s.cls("preview-key").length, 14);
    assert.equal(s.cls("press-hold").length, 0);
  }
});

test("empty page removal is local, suppresses double clicks and undo restores the earlier draft", async t => {
  const s = await setup(t, { toasts: true });
  assert.equal(s.one("is-remove").props.disabled, true);
  await s.click(s.select("Add page"));
  await s.click(s.select("Add page"));
  await s.click(s.one("is-remove"));
  assert.equal(s.dialog(), undefined);
  assert.equal(s.cls("transfer-page").length, 4);
  assert.equal(s.cls("transfer-page")[1].props["aria-current"], "page");
  await s.click(s.one("is-remove")); // rapid repeat
  assert.equal(s.cls("transfer-page").length, 4);
  await s.click(s.one("toast-action"));
  assert.equal(s.cls("transfer-page")[2].props["aria-current"], "page");
  assert.ok(s.dirty());
  assert.equal(s.requests.length, 0);
  await s.click(s.discardButton());
  assert.equal(s.one("is-remove").props.disabled, true);
  assert.equal(s.one("toast-action"), undefined);
});

test("deleting an occupied middle page confirms the exact target, selects its successor and saves only the layout", async t => {
  const s = await setup(t, { toasts: true });
  const a = profile("A", { assignments: { "btn:12": "page:3" }, home_pages: [row("summary"), row(folder), row("stocks")] });
  await s.serverUpdate(deckState([a]));
  await s.click(s.cls("transfer-page")[1]);
  await s.click(s.one("is-remove"));
  assert.match(s.dialog().props["aria-label"], /Home page 2/);
  let focused;
  const buttons = [0, 1].map(i => ({ focus: () => { focused = i; } }));
  for (const shiftKey of [true, false]) {
    s.dialog().props.onKeyDown({ key: "Tab", shiftKey, target: buttons[shiftKey ? 0 : 1],
      currentTarget: { querySelectorAll: () => buttons }, preventDefault() {} });
    assert.equal(focused, shiftKey ? 1 : 0);
  }
  assert.match(text(s.dialog()), /Folders.*× 1.*buttons × 2/);
  await act(async () => s.dialog().props.onKeyDown({ key: "Escape" }));
  assert.equal(s.dirty(), false);
  await s.click(s.one("is-remove"));
  await s.click(s.dialog().findAllByType("button")[0]);
  assert.ok(s.one("toast-action"));
  assert.match(text(s.homeKeys()[0]), /Stocks/);
  assert.equal(s.cls("transfer-page")[1].props["aria-current"], "page");
  assert.equal(s.requests.length, 0);
  s.answers.push({ status: 422, body: { error: "failed" } });
  await s.save();
  assert.equal(s.one("toast-action"), undefined);
  assert.ok(s.dirty());
  assert.deepEqual(s.requests[0].body, {
    profile_id: "A", home_pages: [row("summary"), row("stocks")], global_assignments: {},
  });
});

test("a changed base invalidates the page dialog, and editing after removal expires undo", async t => {
  const s = await setup(t, { toasts: true });
  const a = profile("A", { assignments: {}, home_pages: [row("summary"), row("stocks")] });
  await s.serverUpdate(deckState([a]));
  await s.click(s.one("is-remove"));
  assert.ok(s.dialog());
  await s.serverUpdate(deckState([{ ...a, home_pages: [row("machines"), row("stocks")] }]));
  assert.equal(s.dialog(), undefined);
  assert.equal(s.dirty(), false);
  await s.click(s.select("Add page"));
  await s.click(s.one("is-remove"));
  assert.ok(s.one("toast-action"));
  await s.click(s.select("Add page"));
  assert.equal(s.one("toast-action"), undefined);
});

test("the swap list trades a shared key once for a real choice; its empty row and closing change nothing", async (t) => {
  const s = await setup(t);
  await s.serverUpdate(deckState([profile("A", { assignments: { "btn:10": "volume_up" } }), profile("B")]));
  await s.click(s.shared()[0]);
  const swap = () => s.ui.root.findByProps({ className: "swap" }).findAll(isSelect)[0];
  assert.ok(swap().props["aria-labelledby"], "named by its visible text, not a wrapping label");
  assert.deepEqual(choices(swap(), s.ui.root).map((c) => String(c.value)), ["", "11", "12", "13"]);
  await choose(swap(), "", s.ui.root);
  await act(async () => { swap().props.onClick(); });
  await act(async () => { swap().props.onKeyDown({ key: "Escape", preventDefault() {}, stopPropagation() {} }); });
  await choose(swap(), "11", s.ui.root);
  s.answers.push({ body: deckState() });
  await s.save();
  const put = s.requests.find((r) => r.method === "PUT");
  assert.deepEqual(put.body.assignments, { "btn:11": "volume_up" });
});

test("a knob's custom turn pair is shown as the current choice and kept until another turn is picked", async (t) => {
  const s = await setup(t);
  await s.serverUpdate(deckState([profile("A", { physical: { "phys:0": "volume_up", "knob:1:left": "volume_up", "knob:1:right": "volume_up" } }), profile("B")]));
  await s.click(s.cls("knob-dial")[1]);
  const turn = () => s.select("knob:1:rotate") ?? s.ui.root.findAll((n) => isSelect(n) && /knob 2|Knob 2/i.test(n.props["aria-label"] ?? ""))[0];
  const list = choices(turn(), s.ui.root);
  const custom = list.find((c) => c.value === "custom");
  assert.ok(custom, list.map((c) => c.value).join());
  assert.equal(turn().props.value, "custom");
  await choose(turn(), "custom", s.ui.root);
  await choose(turn(), "none", s.ui.root);
  s.answers.push({ body: deckState() });
  await s.save();
  const put = s.requests.find((r) => r.method === "PUT");
  assert.deepEqual(put.body.global_assignments, { "knob:1:left": "none", "knob:1:right": "none" });
});
