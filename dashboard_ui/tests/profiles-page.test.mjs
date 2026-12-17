// Characterization of the profile screen's draft behaviour, written before it was split
// up. Both tabs edit one draft; the
// PUT body omits unchanged parts; failures keep the draft; refetches do not reset it.
import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

const PAGE = "/src/features/profiles/ProfilesPage.jsx";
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

async function setup(t) {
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
    ui, client, requests, answers,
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
    async change(node, value) { await act(async () => { node.props.onChange({ target: { value } }); }); },
    dirty: () => cls("action-bar")[0].props.className.includes("is-dirty"),
    homeKeys: () => cls("home-key"),
    deckKeys: () => cls("key"),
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

test("feature previews protect all keys while hardware and explicit Home editing stay available", async (t) => {
  const s = await setup(t);
  await s.click(s.cls("view-tab")[1]);
  await s.screen(6);
  assert.equal(s.deckKeys().length, 0);
  assert.equal(s.cls("preview-key").length, 14);
  assert.equal(s.cls("protected-keys").length, 1);
  assert.equal(s.select("btn:0"), undefined);
  assert.equal(s.cls("swap").length, 0);
  for (const key of s.cls("preview-key")) {
    assert.equal(key.props.onClick, undefined);
    assert.equal(key.props.onDrop, undefined);
    assert.equal(key.findByType("img").props.draggable, false);
  }
  // Hardware stays editable on a feature screen; picking it holds the place.
  await s.click(s.cls("phys")[1]);
  await s.change(s.select("phys:1"), "volume_down");
  await s.click(s.cls("knob-dial")[0]);
  await s.change(s.select("knob:0:press"), "up");
  assert.equal(s.cls("preview-key").length, 14);
  // Edit Home opens the saved first home page while the deck keeps showing the feature.
  await s.click(s.one("switch-deck-view"));
  assert.equal(s.deckKeys().length, 14);
  assert.equal(s.cls("key-icon").length, 0);
  await s.click(s.deckKeys()[0]);
  await s.change(s.select("btn:0"), "volume_up");
  // Going back to the deck's screen with changes asks first; keep editing stays here.
  await s.click(s.one("edit-where").findAll((n) => n.type === "button")[0]);
  const ask = s.dialog();
  assert.ok(ask);
  await s.click(ask.findAll((n) => n.type === "button")[2]);
  assert.equal(s.dialog(), undefined);
  assert.equal(s.select("btn:0").props.value, "volume_up");
  assert.equal(s.requests.filter(r => r.method === "PUT").length, 0);
  s.answers.push({ body: deckState() });
  await s.save();
  assert.deepEqual(s.requests.find(r => r.method === "PUT").body, {
    profile_id: "A", assignments: { "btn:0": "volume_up", "btn:1": "page:2" },
    global_assignments: { "phys:1": "volume_down", "knob:0:press": "up" },
  });
  // Saved on the active profile of a connected deck: back to the deck's screen.
  assert.equal(s.cls("preview-key").length, 14);
  await s.screen(0);
  assert.equal(s.deckKeys().length, 14);
  assert.equal(s.cls("switch-deck-view").length, 0);
});

test("D200 feature screens stay read-only and inactive profiles never show their icons", async (t) => {
  const s = await setup(t);
  await s.serverUpdate({ ...deckState(), model: { model: "D200", source: "manual", extra_inputs: false } });
  await s.click(s.cls("view-tab")[1]);
  for (const page of [1, 2, 4, 6, 17]) {
    await s.screen(page);
    assert.equal(s.cls("preview-key").length, 14);
    assert.equal(s.deckKeys().length, 0);
    assert.equal(s.cls("extras").length, 0);
  }
  await s.click(s.cls("profile-tab")[1]);
  assert.equal(s.deckKeys().length, 14);
  assert.equal(s.cls("key-icon").length, 0);
  assert.equal(s.dirty(), false);
});

test("a folder on the deck shows that folder's keys and opens the home editor there", async (t) => {
  const s = await setup(t);
  await s.click(s.cls("view-tab")[1]);
  // The deck opens the Work folder (home slot 7). Its picture is still the home page.
  const work = place(0, [[0, 6]], 0, "work");
  await s.screen(0, work, { drawn: false });
  assert.equal(s.deckKeys().length, 0, "never the first home page's keys");
  assert.equal(s.cls("preview-key").length, 0, "nor a picture from another place");
  assert.equal(s.cls("place-keys").length, 0);
  assert.ok(s.cls("protected-keys").length === 1, "screen keys wait for the sync");
  await s.screen(0, work);
  assert.equal(s.deckKeys().length, 0);
  assert.equal(s.cls("preview-key").length, 14);
  assert.equal(s.cls("is-pickable").length, 14, "the keys can be inspected");
  assert.equal(s.cls("place-keys").length, 1);
  // Another folder that looks the same is a different place until its own picture arrives.
  await s.screen(0, place(0, [[0, 6]], 0, "work-again"), { drawn: false });
  assert.equal(s.cls("place-keys").length, 0);
  assert.equal(s.cls("preview-key").length, 0);
  await s.screen(0, place(0, [[0, 6]], 0, "work-again"));
  await s.click(s.cls("preview-key")[9]);
  const text = (node) => typeof node === "string" ? node : (node.children || []).map(text).join("");
  const inspected = text(s.one("place-keys"));
  assert.match(inspected, /10/, "key 10 of the folder");
  assert.match(inspected, /Work/, "named by its place");
  assert.doesNotMatch(inspected, /Quote/, "the folder's own key, not the picture's text");
  // Looking is not a change.
  assert.equal(s.dirty(), false);
  const edit = s.one("place-keys").findAll((n) => n.type === "button")[0];
  await s.click(edit);
  assert.equal(s.cls("view-tab")[0].props["aria-selected"], true, "the home editor opens");
  assert.equal(s.cls("transfer-up").length, 1, "inside the folder, not at the home root");
  assert.ok(s.homeKeys()[9].props.className.includes("is-selected"), "on the inspected key");
  // The edit place is held while the deck moves on.
  await s.screen(0, place(0));
  assert.equal(s.cls("transfer-up").length, 1);
  await s.click(s.cls("view-tab")[1]);
  assert.equal(s.cls("place-keys").length, 1, "still the folder, drawn from the layout");
  assert.equal(s.deckKeys().length, 0);
  // Going back to the deck: nothing changed, so no question.
  await s.click(s.one("edit-where").findAll((n) => n.type === "button")[0]);
  assert.equal(s.dialog(), undefined);
  assert.equal(s.deckKeys().length, 14);
});

test("wide clock choices follow the profile draft and never replace a key action", async (t) => {
  const s = await setup(t);
  const deck = { ...deckState(), clock_styles: ["classic", "dial", "flip", "matrix", "calendar", "progress"] };
  await s.serverUpdate(deck);
  await s.click(s.cls("view-tab")[1]);
  assert.equal(s.cls("clock-picker").length, 0);
  await s.click(s.deckKeys()[13]);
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
  assert.equal(radio(0).props.checked, true);
  await s.change(radio(3), "matrix");
  s.answers.push({ body: { ...deck, profiles: { ...deck.profiles, items: [profile("A", { clock_style: "matrix" })] } } });
  await s.save();
  assert.deepEqual(s.requests.find(r => r.method === "PUT").body,
    { profile_id: "A", clock_style: "matrix", global_assignments: {} });
  assert.equal(s.dirty(), false);
  assert.equal(radio(3).props.checked, true);
});

test("both tabs edit one draft and the PUT body carries only what changed", async (t) => {
  const s = await setup(t);
  assert.equal(s.dirty(), false);
  // Keys tab: give key 1 a fixed action. The home tab now shows that slot as reserved.
  await s.change(s.select("btn:0"), "home");
  assert.equal(s.dirty(), true);
  assert.ok(s.homeKeys()[0].props.className.includes("is-reserved"));
  // Home tab: change slot 3's function in the same draft.
  await s.click(s.homeKeys()[2]);
  const fn = s.cls("home-inspector")[0].findAll((n) => n.type === "select")[0];
  // Slot 3 holds the retired Agents shortcut: it is shown as retired so it can be replaced.
  assert.equal(fn.props.value, "agents");
  assert.ok(fn.findAll((n) => n.type === "option" && n.props.value === "agents").some((o) => [o.props.children].flat().join("") === "Agents (retired)"));
  await s.change(fn, "home");
  s.answers.push({ body: deckState() });
  await s.save();
  const put = s.requests.find((r) => r.method === "PUT");
  assert.equal(put.url, "api/deck/assignments");
  assert.deepEqual(Object.keys(put.body).sort(), ["assignments", "global_assignments", "home_pages", "profile_id"]);
  assert.equal(put.body.profile_id, "A");
  assert.deepEqual(put.body.assignments, { "btn:1": "page:2", "btn:0": "home" });
  assert.deepEqual(put.body.global_assignments, {});
  assert.equal(put.body.home_pages[0][2], "home");
  // Folders gain a restore identity when saved; nothing else in them changes.
  const saved = put.body.home_pages[0][6];
  assert.equal(typeof saved.restoreId, "string");
  assert.deepEqual({ ...saved, restoreId: undefined, pages: undefined }, { ...folder, restoreId: undefined, pages: undefined });
  assert.equal(s.dirty(), false);
});

test("unchanged parts are omitted: a hardware-only edit sends only the changed global", async (t) => {
  const s = await setup(t);
  await s.click(s.cls("view-tab")[1]);
  await s.click(s.cls("phys")[1]);
  await s.change(s.select("phys:1"), "volume_down");
  s.answers.push({ body: deckState() });
  await s.save();
  const put = s.requests.find((r) => r.method === "PUT");
  assert.deepEqual(put.body, { profile_id: "A", global_assignments: { "phys:1": "volume_down" } });
});

test("a failed save keeps the draft and shows the server's field errors", async (t) => {
  const s = await setup(t);
  await s.change(s.select("btn:0"), "home");
  s.answers.push({ status: 422, body: { error: "invalid", errors: { "btn:0": "bad" } } });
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
  await s.change(s.select("btn:0"), "home");
  await s.serverUpdate({ ...deckState(), revision: 2 });
  assert.equal(s.dirty(), true);
  await s.serverUpdate(deckState([profile("A")]));
  assert.equal(s.dirty(), true, "a deleted profile does not take the draft with it");
  const missing = s.one("draft-missing");
  assert.ok(missing);
  assert.equal(s.select("btn:0").props.value, "home");
  // Discarding returns to the deck's profile.
  await s.click(missing.findAll((n) => n.type === "button").at(-1));
  assert.equal(s.dirty(), false);
  assert.equal(s.cls("draft-missing").length, 0);
  assert.ok(s.cls("profile-tab")[0].props.className.includes("is-selected"));
});

test("switching profiles with unsaved edits asks first; Discard switches and drops the draft", async (t) => {
  const s = await setup(t);
  await s.change(s.select("btn:0"), "home");
  await s.click(s.cls("profile-tab")[1]);
  const dialog = s.cls("dialog")[0];
  assert.ok(dialog);
  const discard = dialog.findAll((n) => n.type === "button")[1];
  await s.click(discard);
  assert.equal(s.cls("dialog").length, 0);
  assert.equal(s.dirty(), false);
  assert.ok(s.cls("profile-tab")[1].props.className.includes("is-selected"));
});

test("dragging one deck key onto another swaps actions and, on home, the shortcuts", async (t) => {
  const s = await setup(t);
  const ev = { preventDefault() {}, dataTransfer: { setData() {}, effectAllowed: "", dropEffect: "" } };
  await act(async () => { s.deckKeys()[1].props.onDragStart(ev); });
  await act(async () => { s.deckKeys()[3].props.onDrop(ev); });
  s.answers.push({ body: deckState() });
  await s.save();
  const put = s.requests.find((r) => r.method === "PUT");
  assert.deepEqual(put.body.assignments, { "btn:3": "page:2" });
  // The retired Agents slot stays in the saved layout until it is cleared.
  assert.deepEqual(put.body.home_pages[0].slice(0, 4), ["summary", "machines", "agents", "limits"]);
});

const text = (n) => (typeof n === "string" ? n : (n.children || []).map(text).join(""));

test("Page default clears a key's profile assignment; None saves a key that is off", async (t) => {
  const s = await setup(t);
  s.answers.push({ body: deckState() }, { body: deckState() });
  await s.click(s.cls("view-tab")[1]);
  await s.click(s.deckKeys()[1]);
  await s.change(s.select("btn:1"), "");
  assert.equal(s.dirty(), true);
  await s.save();
  assert.deepEqual(s.requests.at(-1).body.assignments, {}, "page:2 is removed, not replaced with none");
  await s.change(s.select("btn:1"), "none");
  await s.save();
  assert.deepEqual(s.requests.at(-1).body.assignments, { "btn:1": "none" });
});

test("a profile key that would hide a home folder warns in the inspector and asks before saving", async (t) => {
  const s = await setup(t);
  s.answers.push({ body: deckState() });
  await s.click(s.cls("view-tab")[1]);
  await s.click(s.deckKeys()[6]);
  assert.equal(s.cls("cover-warning").length, 0, "nothing covers the folder yet");
  await s.change(s.select("btn:6"), "none");
  assert.match(text(s.one("cover-warning")), /Assigning key 7 hides the ‘Work’ folder/);
  const before = s.requests.length;
  await act(async () => { await s.saveButton().props.onClick(); });
  assert.match(text(s.dialog()), /Existing functions will change.*Assigning key 7 hides the ‘Work’ folder/s);
  const [saveAnyway, cancel] = s.dialog().findAll((n) => n.type === "button");
  assert.equal(saveAnyway.children.join(""), "Save");
  await act(async () => { cancel.props.onClick(); });
  assert.equal(s.dialog(), undefined);
  assert.equal(s.requests.length, before, "Cancel saves nothing");
  assert.equal(s.dirty(), true, "and keeps the draft");
  await act(async () => { await s.saveButton().props.onClick(); });
  await act(async () => { await s.dialog().findAll((n) => n.type === "button")[0].props.onClick(); await new Promise((r) => setTimeout(r, 5)); });
  assert.deepEqual(s.requests.at(-1).body.assignments, { "btn:1": "page:2", "btn:6": "none" });
});

test("replacing an existing key function lists it before saving; a first assignment does not ask", async (t) => {
  const s = await setup(t);
  s.answers.push({ body: deckState() });
  await s.click(s.cls("view-tab")[1]);
  await s.click(s.deckKeys()[1]);
  await s.change(s.select("btn:1"), "page:3");
  await act(async () => { await s.saveButton().props.onClick(); });
  assert.match(text(s.dialog()), /Key 2: .* → /, "page:2 is replaced");
  await act(async () => { s.dialog().findAll((n) => n.type === "button")[1].props.onClick(); });
  await s.change(s.select("btn:1"), "page:2");
  await s.click(s.deckKeys()[3]);
  await s.change(s.select("btn:3"), "home");
  assert.equal(s.cls("cover-warning").length, 1, "the inspector still warns that Machines is hidden");
  await s.change(s.select("btn:3"), "");
  await s.click(s.deckKeys()[8]);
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
  await s.click(s.cls("view-tab")[1]);
  await s.click(s.deckKeys()[13]);
  assert.equal(s.cls("cover-warning").length, 0);
  await s.change(s.select("btn:13"), "volume_up");
  assert.match(text(s.one("cover-warning")), /turns off holding it to go up, so ‘Dev’ page 2 has no way out/);
  assert.equal(s.saveButton().props.disabled, true, "the save stays blocked as before");
  await s.change(s.select("btn:13"), "");
  assert.equal(s.cls("cover-warning").length, 0);
  await s.click(s.deckKeys()[10]);
  await s.change(s.select("btn:10"), "page_prev");
  await s.click(s.deckKeys()[13]);
  await s.change(s.select("btn:13"), "volume_up");
  assert.equal(s.cls("cover-warning").length, 0, "page 2 can page back to Up: no warning");
});
