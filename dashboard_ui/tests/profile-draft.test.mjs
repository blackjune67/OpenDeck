import assert from "node:assert/strict";
import test from "node:test";
import {
  canDrop, coveredSlots, displayContext, draftBase, identifyFolders, isDirty, movable, saveBody, setSlot, setSlots, swapKeys, viewOf,
} from "../src/domain/profileDraft.js";
import { draftChanges } from "../src/domain/draftChanges.js";
import { currentRotation, rotationFunctions, split } from "../src/domain/deckSlots.js";

const row = (...keys) => [...keys, ...Array(10 - keys.length).fill("")];
const profile = {
  id: "A", assignments: { "btn:1": "page:2" }, physical: { "phys:0": "volume_up" },
  home_pages: [row("summary", "limits", "", "", "", "", "", "", "", "up")],
};

test("the view is the server profile until the first edit copies it into a draft", () => {
  assert.equal(viewOf(null, profile).assignments, profile.assignments);
  const base = draftBase(null, profile);
  assert.notEqual(base.assignments, profile.assignments);
  assert.deepEqual(base, { assignments: profile.assignments, global: profile.physical });
  assert.equal(isDirty(null, profile), false);
  assert.equal(isDirty(base, profile), false);
});

test("slot edits: keys go to assignments (empty removes), phys and knob go to global", () => {
  const base = draftBase(null, profile);
  assert.deepEqual(setSlot(base, "btn:0", "home").assignments, { "btn:1": "page:2", "btn:0": "home" });
  assert.deepEqual(setSlot(base, "btn:1", "").assignments, {});
  assert.deepEqual(setSlot(base, "knob:0:press", "home").global, { "phys:0": "volume_up", "knob:0:press": "home" });
  const turned = setSlots(base, { "knob:1:left": "volume_down", "knob:1:right": "volume_up" });
  assert.equal(isDirty(turned, profile), true);
  assert.deepEqual(base.global, profile.physical, "edits never mutate the base");
});

test("dirty: an untouched trash or pages field does not count, an emptied trash does", () => {
  const base = draftBase(null, profile);
  assert.equal(isDirty({ ...base, pages: profile.home_pages }, profile), false);
  assert.equal(isDirty({ ...base, trash: [] }, profile), false);
  assert.ok(isDirty({ ...base, trash: [{ name: "x" }] }, profile));
});

test("only Home is editable, including when device state and the last screen arrive separately", () => {
  const home = { page: 0 };
  const hidden = { mode: "home", screen: null };
  assert.deepEqual(displayContext({ active: true, live: home, screen: home }), { mode: "home", screen: home });
  for (const page of [1, 2, 4, 6, 17]) {
    const ctx = { active: true, live: { page, connected: true }, screen: { page } };
    assert.deepEqual(displayContext(ctx), { mode: "preview", screen: ctx.screen });
    assert.deepEqual(displayContext({ ...ctx, screen: home }), { mode: "preview", screen: null });
    assert.deepEqual(displayContext({ ...ctx, live: home }), { mode: "preview", screen: null });
    assert.deepEqual(displayContext({ ...ctx, editHome: true }), { mode: "editHome", screen: null });
    assert.deepEqual(displayContext({ ...ctx, active: false }), hidden);
    assert.deepEqual(displayContext({ ...ctx, live: { page, connected: false } }), hidden);
  }
});

test("only the home editor accepts key drags and swaps", () => {
  const view = { assignments: { "btn:1": "page:2", "btn:4": { type: "app" } }, global: {} };
  const home = profile.home_pages[0];
  const ctx = { view, onHome: true, home };
  assert.equal(canDrop(ctx, 1, 2), true, "a set key can move to an empty one");
  assert.equal(canDrop(ctx, 0, 2), true, "home shortcuts move on the home page");
  assert.equal(canDrop({ ...ctx, onHome: false }, 0, 2), false, "but not off it");
  assert.equal(canDrop(ctx, 1, 1), false);
  assert.equal(canDrop(ctx, null, 1), false);
  assert.equal(canDrop(ctx, 4, 13), false, "an app cannot land on the wide key");
  assert.equal(canDrop(ctx, 13, 4), false, "from either side of the swap");
  assert.equal(canDrop(ctx, 1, 13), true, "other actions can");
});

test("swapping on the home page swaps shortcuts and the icon preview order too", () => {
  const view = viewOf(null, profile);
  const ctx = { view, onHome: true, home: profile.home_pages[0], pages: profile.home_pages };
  const next = swapKeys(draftBase(null, profile), ctx, 1, 3);
  assert.deepEqual(next.assignments, { "btn:3": "page:2" });
  assert.deepEqual(next.pages[0].slice(0, 4), ["summary", "", "", "limits"]);
  assert.deepEqual(next.iconMap.slice(0, 4), [0, 3, 2, 1]);
  assert.equal(swapKeys(draftBase(null, profile), ctx, 2, 4), null, "two empty keys do not swap");
  const off = swapKeys(draftBase(null, profile), { ...ctx, onHome: false }, 1, 3);
  assert.equal(off, null);
  assert.equal(movable({ ...ctx, onHome: false }, 1), false);
});

test("save body: unchanged parts are left out; preview state never leaks", () => {
  let n = 0;
  const newId = () => `id${++n}`;
  const folder = { name: "Work", pages: [row({ name: "Sub", pages: [row("up")] }, "up")] };
  const view = {
    assignments: profile.assignments, global: { ...profile.physical, "phys:1": "home" },
    pages: [row(folder)], iconMap: [1, 0], quickPages: [[]], emptied: ["x"],
  };
  const body = JSON.parse(JSON.stringify(saveBody({ view, profile, profileId: "A", extra: true, newId })));
  assert.deepEqual(Object.keys(body).sort(), ["global_assignments", "home_pages", "profile_id"]);
  assert.deepEqual(body.global_assignments, { "phys:1": "home" });
  assert.equal(body.home_pages[0][0].restoreId, "id1");
  assert.equal(body.home_pages[0][0].pages[0][0].restoreId, "id2");
  const noExtra = saveBody({ view: { ...view, pages: undefined, trash: [] }, profile, profileId: "A", extra: false, newId });
  assert.deepEqual(noExtra.global_assignments, {}, "D200 sends an empty object, not nothing");
  assert.deepEqual(noExtra.folder_trash, [], "an emptied trash is sent as []");
});

test("identifyFolders keeps existing ids and does not touch plain keys", () => {
  const pages = [row({ name: "A", restoreId: "keep", pages: [row("up")] }, "home")];
  const out = identifyFolders(pages, () => "new");
  assert.equal(out[0][0].restoreId, "keep");
  assert.equal(out[0][1], "home");
});

test("deck slot helpers: action args and knob rotation pairs", () => {
  assert.deepEqual(split("page:3"), ["page", "3"]);
  assert.deepEqual(split(undefined), ["none", ""]);
  const deck = { actions: [
    { id: "none", directional: true }, { id: "volume_up", directional: true }, { id: "volume_down", directional: true },
    { id: "media_next", directional: true }, { id: "solo", directional: true }, { id: "page", directional: true, prefix: true },
  ] };
  const fns = rotationFunctions(deck);
  assert.deepEqual(fns.map((f) => f.id), ["volume", "media_next", "solo"]);
  assert.equal(currentRotation(0, { global: { "knob:0:left": "volume_down", "knob:0:right": "volume_up" } }, fns).kind, "fn");
  assert.equal(currentRotation(0, { global: { "knob:0:left": "solo" } }, fns).kind, "custom");
  assert.equal(currentRotation(0, { global: {} }, fns).kind, "none");
});

test("profile keys cover home slots 1–10 with something in them, None included", () => {
  const dev = { name: "Dev", pages: [[]] };
  const home = ["summary", "", dev, ...Array(7).fill("")];
  assert.deepEqual(coveredSlots({ "btn:0": "none", "btn:1": "volume_up", "btn:2": { type: "app", name: "Radio" }, "btn:10": "home" }, home).map((c) => c.i), [0, 2]);
});

test("draftChanges lists functions a save takes away, not moves, swaps or first assignments", () => {
  const row = (...k) => [...k, ...Array(10 - k.length).fill("")];
  const app = { type: "app", name: "Chrome", path: "/Applications/Chrome.app" };
  const dev = { name: "Dev", pages: [row(app, "up")] };
  const profile = {
    assignments: { "btn:0": "volume_up", "btn:10": "page_prev" }, physical: { "phys:0": "volume_up", "knob:0:press": "none" },
    home_pages: [row("", "stocks", dev, "summary")], folder_trash: [],
  };
  const kinds = (view) => draftChanges({ assignments: profile.assignments, global: profile.physical, ...view }, profile).map((c) => c.kind + ":" + (c.slot || c.name || JSON.stringify(c.where || c.i)));
  assert.deepEqual(kinds({}), [], "nothing changed");
  assert.deepEqual(kinds({ assignments: { ...profile.assignments, "btn:5": "home" } }), [], "first assignment to an empty key");
  assert.deepEqual(kinds({ assignments: { "btn:0": "page_prev", "btn:10": "volume_up" } }), [], "two keys swapped");
  assert.deepEqual(kinds({ global: { "phys:0": "volume_up", "knob:0:press": "home" } }), [], "a knob that was off gets an action");
  assert.deepEqual(kinds({ assignments: { "btn:10": "page_prev" } }), ["assign:btn:0"], "page default clears a function");
  assert.deepEqual(kinds({ global: { "phys:0": "profile_next" } }), ["assign:phys:0"]);
  assert.deepEqual(kinds({ pages: [row("", "", dev, "summary", "stocks")] }), [], "a shortcut moved to another slot");
  assert.deepEqual(kinds({ pages: [row("", "machines", dev, "summary")] }), ['home:{"folders":[],"page":0,"slot":1}']);
  assert.deepEqual(kinds({ pages: [row("", "stocks", { ...dev, pages: [row("", "up")] }, "summary")] }), ['home:{"folders":["Dev"],"page":0,"slot":0}'], "inside a folder");
  assert.deepEqual(kinds({ pages: [row("", "stocks", "", "summary", "", "", "", dev)] }), [], "a folder moved");
  assert.deepEqual(kinds({ assignments: { ...profile.assignments, "btn:2": "none" } }), ["cover:2"], "a key that hides the folder");
  assert.deepEqual(kinds({ pages: [row("", "stocks", "", "summary")], trash: [{ id: "t1", folder: dev }] }), ["trash:Dev"]);
  const c = draftChanges({ ...profile, global: profile.physical, pages: [row("", "stocks", "", "summary")], trash: [{ id: "t1", folder: dev }] }, profile)[0];
  assert.deepEqual([c.folders, c.buttons], [0, 2], "the trash line counts what goes with the folder");
  assert.deepEqual(kinds({ emptied: [{ id: "t0", folder: dev }] }), ["purge:Dev"]);
});
