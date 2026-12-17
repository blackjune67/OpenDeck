import assert from "node:assert/strict";
import test from "node:test";
import {
  canDrop, coveredSlots, displayContext, draftBase, identifyFolders, isDirty, movable, saveBody, setSlot, setSlots, swapKeys, viewOf,
} from "../src/domain/profileDraft.js";
import { draftChanges } from "../src/domain/draftChanges.js";
import { isRootHome, locate, placeInDraft, sameView } from "../src/domain/deckView.js";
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

test("only the deck's own place is editable, including when device state and the last screen arrive separately", () => {
  const at = (page, folder_path = [], layout_page = 0, view_id = `v${page}`) =>
    ({ profile_id: "A", page, folder_path, layout_page, view_id });
  const live = (view) => ({ page: view.page, connected: true, view });
  const pages = profile.home_pages;
  const ctx = (view, screenView = view, extra = {}) =>
    ({ active: true, live: live(view), screen: { page: view.page, view: screenView }, pages, deckView: view, ...extra });
  const hidden = { mode: "home", screen: null };
  const home = at(0);
  assert.deepEqual(displayContext(ctx(home)), { mode: "home", screen: { page: 0, view: home } });
  // The deck is home but its picture is still the previous place: edit the home, without that picture.
  assert.deepEqual(displayContext(ctx(home, at(6))), { mode: "home", screen: null });
  for (const page of [1, 2, 4, 6, 17]) {
    const view = at(page);
    assert.deepEqual(displayContext(ctx(view)), { mode: "preview", screen: { page, view } });
    assert.deepEqual(displayContext(ctx(view, home)), { mode: "syncing", screen: null }, "a home picture is not a feature screen");
    assert.deepEqual(displayContext({ ...ctx(view), screen: null }), { mode: "syncing", screen: null });
    assert.deepEqual(displayContext(ctx(view, view, { editHome: true })), { mode: "editHome", screen: null });
    assert.deepEqual(displayContext(ctx(view, view, { active: false })), hidden);
    assert.deepEqual(displayContext({ ...ctx(view), live: { ...live(view), connected: false } }), hidden);
  }
  assert.deepEqual(displayContext({ active: true, live: { page: 6, connected: true }, screen: { page: 6 } }), hidden,
    "without a place there is nothing live to show");
});

test("folders and later home pages open where the deck is, never on the first home page", () => {
  const work = { name: "Work", pages: [row("summary"), row("", "stocks")] };
  const pages = [row("", "", "", "", work), row("machines")];
  const at = (folder_path, layout_page, view_id) => ({ profile_id: "A", page: 0, folder_path, layout_page, view_id });
  const show = (view, screenView = view, deckView = view) =>
    displayContext({ active: true, live: { page: 0, connected: true, view }, screen: { view: screenView }, pages, deckView });
  const second = show(at([[0, 4]], 1, "a"));
  assert.equal(second.mode, "location");
  assert.deepEqual(second.place, { path: [[0, 4]], page: 1, names: ["Work"], row: row("", "stocks"), pageCount: 2 });
  assert.deepEqual(show(at([], 1, "b")).place.row, row("machines"), "the second home page");
  // Two folders can look alike: only the place id tells the pictures apart.
  assert.equal(show(at([[0, 4]], 0, "c"), at([[0, 4]], 0, "old")).mode, "syncing");
  // Profile data from before the deck moved cannot place it.
  assert.equal(show(at([[0, 4]], 0, "d"), at([[0, 4]], 0, "d"), at([], 0, "old")).mode, "syncing");
  // A place that is not in this layout (stale or out of range) is never shown as another one.
  assert.equal(show(at([[0, 4]], 2, "e")).mode, "syncing");
  assert.equal(show(at([[0, 0]], 0, "f")).mode, "syncing");
  assert.equal(locate(pages, [[0, 4], [0, 0]], 0), null, "summary is not a folder");
  assert.equal(isRootHome(at([], 0, "g")), true);
  assert.equal(isRootHome(at([], 1, "g")), false);
  assert.equal(sameView({ view_id: "x" }, { view_id: "x" }), true);
  assert.equal(sameView(null, null), false);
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

test("the deck's folder is found in a draft that moved it, or not at all", () => {
  const work = (extra = {}) => ({ name: "Work", pages: [row("summary"), row()], ...extra });
  const saved = [row("", "", "", "", work({ restoreId: "w" }))];
  const moved = [row(work({ restoreId: "w" })), row()];
  assert.deepEqual(placeInDraft(saved, saved, [[0, 4]], 1), { path: [[0, 4]], page: 1 });
  assert.deepEqual(placeInDraft(saved, moved, [[0, 4]], 1), { path: [[0, 0]], page: 1 }, "followed by restoreId");
  // Without a restoreId only a unique name is trusted.
  const legacy = [row("", "", "", "", work())];
  assert.deepEqual(placeInDraft(legacy, [row(work())], [[0, 4]], 0), { path: [[0, 0]], page: 0 });
  assert.equal(placeInDraft(legacy, [row(work(), work())], [[0, 4]], 0), null, "two candidates: no guess");
  assert.equal(placeInDraft(saved, [row()], [[0, 4]], 0), null, "deleted in the draft");
  assert.equal(placeInDraft(saved, [row(work({ restoreId: "w", pages: [row()] }))], [[0, 4]], 1), null, "page gone");
  assert.deepEqual(placeInDraft(saved, moved, [], 1), { path: [], page: 1 }, "a later home page");
  assert.equal(placeInDraft(saved, [row()], [], 1), null);
});

test("editor places: following reads the deck, pinning holds, relocation follows folder identity", async () => {
  const { deviceOf, editorPlace, following, pin, openPlace, deckIsThere, relocate } = await import("../src/domain/editorView.js");
  const view = { profile_id: "A", page: 0, folder_path: [[0, 4]], layout_page: 1, view_id: "x" };
  const device = deviceOf({ connected: true, active_profile: "A", view });
  const followed = editorPlace(following, device, "Z");
  assert.deepEqual([followed.profileId, followed.path, followed.page, followed.feature], ["A", [[0, 4]], 1, null]);
  assert.equal(editorPlace(following, deviceOf({ connected: false, view }), "Z").profileId, "Z", "no deck: the stored active profile's home");
  assert.deepEqual(editorPlace(following, deviceOf({ connected: false, active_profile: "B", view }), "Z").path, []);
  const held = pin(followed, { selected: "btn:3" });
  assert.equal(held.follow, false);
  const moved = deviceOf({ connected: true, active_profile: "A", view: { ...view, folder_path: [[0, 5]], view_id: "y" } });
  assert.equal(editorPlace(held, moved), held, "a pinned place ignores deck moves");
  assert.equal(deckIsThere(held, device), true);
  assert.equal(deckIsThere(held, moved), false);
  const feature = editorPlace(following, deviceOf({ connected: true, active_profile: "A", view: { ...view, page: 6 } }));
  assert.equal(feature.feature, 6);
  assert.equal(openPlace(feature, [], 0).feature, null, "browsing leaves the feature screen");

  const work = { name: "Work", restoreId: "w", pages: [row(), row()] };
  const before = [row("", "", "", "", work)];
  const editor = openPlace(followed, [[0, 4]], 1, "btn:2");
  assert.equal(relocate(editor, before, before), editor, "unchanged");
  const after = [row(work)];
  assert.deepEqual([relocate(editor, before, after).path, relocate(editor, before, after).selected], [[[0, 0]], null], "moved");
  assert.deepEqual(relocate(editor, before, [row()]).path, [], "deleted: home");
  const nested = openPlace(followed, [[0, 4], [1, 0]], 0);
  const withChild = [row("", "", "", "", { ...work, pages: [row(), row({ name: "Kid", restoreId: "k", pages: [row()] })] })];
  const childGone = [row("", "", "", "", work)];
  assert.deepEqual(relocate(nested, withChild, childGone).path, [[0, 4]], "the nearest parent that exists");
  assert.equal(relocate(following, before, after), following);
});

test("save conflicts: units, what landed, and applying mine again on the latest", async () => {
  const { conflict, reapply } = await import("../src/domain/draftConflict.js");
  const origin = { assignments: { "btn:1": "page:2" }, physical: { "phys:0": "volume_up" }, home_pages: [row("summary")], folder_trash: [] };
  const latest = { ...origin, assignments: { "btn:1": "page:2", "btn:5": "home" } };
  const draft = { assignments: { "btn:1": "page:2", "btn:2": "volume_up" }, global: { "phys:0": "mute" }, clockStyle: "dial" };
  const c = conflict(origin, latest, draft);
  assert.deepEqual(c.mine, ["key:btn:2", "input:phys:0", "clock"]);
  assert.deepEqual(c.theirs, ["key:btn:5"]);
  assert.deepEqual(c.both, []);
  assert.equal(c.landed, false);
  const next = reapply(origin, latest, draft, ["key:btn:2", "clock"]);
  assert.deepEqual(next.assignments, { "btn:1": "page:2", "btn:5": "home", "btn:2": "volume_up" });
  assert.deepEqual(next.global, origin.physical, "the input change was not chosen");
  assert.equal(next.clockStyle, "dial");
  assert.equal(next.pages, undefined, "the home layout stays the latest");
  // Same key changed on both sides to different values.
  const clash = conflict(origin, { ...origin, assignments: { "btn:1": "home" } }, { assignments: { "btn:1": "mute" }, global: origin.physical });
  assert.deepEqual(clash.both, ["key:btn:1"]);
  // Removing a key is a change too, and reapplying removes it.
  const removed = reapply(origin, latest, { assignments: {}, global: origin.physical }, ["key:btn:1"]);
  assert.deepEqual(removed.assignments, { "btn:5": "home" });
  // Everything of mine already stored: landed.
  assert.equal(conflict(origin, { ...latest, assignments: { ...latest.assignments, "btn:2": "volume_up" }, physical: { "phys:0": "mute" }, clock_style: "dial" }, draft).landed, true);
  // Home and trash are whole units.
  const home = conflict(origin, origin, { assignments: origin.assignments, global: origin.physical, pages: [row("stocks")] });
  assert.deepEqual(home.mine, ["home"]);
});

test("one device editor: what a selection edits, where it applies, and which keys trade places", async () => {
  const { slotScope, sharedSwap, crossScope, swapShared, offersActions } = await import("../src/domain/deviceEditor.js");
  const home = { path: [], page: 0, feature: null };
  const folder = { path: [[0, 4]], page: 1, feature: null };
  const feature = { path: [], page: 0, feature: 6 };
  const legacy = { "btn:2": "volume_up" };
  assert.deepEqual(slotScope("btn:2", home, true, legacy), { kind: "slot", scope: "page", firstHome: true, legacy: true });
  assert.deepEqual(slotScope("btn:2", folder, true, legacy), { kind: "slot", scope: "page", firstHome: false, legacy: false });
  assert.deepEqual(slotScope("btn:10", folder), { kind: "shared", scope: "shared", wide: false });
  assert.equal(slotScope("btn:13", home).wide, true);
  for (const btn of ["btn:0", "btn:10", "btn:13"]) assert.deepEqual(slotScope(btn, feature, true), { kind: "locked" });
  // Buttons and knobs: the profile on a D200X; never on a D200 or an unknown model, feature screens included.
  assert.deepEqual(slotScope("knob:1:press", feature, true), { kind: "input", scope: "profile" });
  for (const extra of [false, undefined, null, "true"]) assert.deepEqual(slotScope("phys:0", home, extra), { kind: "hidden" });
  // 11–14 trade only among themselves; the wide key takes no app; two empty keys have nothing to trade.
  const app = { type: "app", name: "A", path: "/A.app" };
  assert.equal(sharedSwap({ "btn:10": "home" }, 10, 12), true);
  assert.equal(sharedSwap({ "btn:10": "home" }, 10, 3), false);
  assert.equal(sharedSwap({}, 10, 11), false);
  assert.equal(sharedSwap({ "btn:10": app }, 10, 13), false);
  assert.equal(sharedSwap({ "btn:13": "home", "btn:11": app }, 13, 11), false);
  assert.equal(crossScope(3, 10), true);
  assert.equal(crossScope(10, 13), false);
  assert.deepEqual(swapShared({ assignments: { "btn:10": "home", "btn:1": "x" } }, 10, 13).assignments, { "btn:1": "x", "btn:13": "home" });
  assert.equal(swapShared({ assignments: { "btn:10": "home" } }, 10, 2), null);
  // Device actions on 1–10: first home page only, on an empty slot or one that already has one.
  assert.equal(offersActions("", {}, home, 7), true);
  assert.equal(offersActions("summary", {}, home, 0), false, "never covers a slot that holds something");
  assert.equal(offersActions("summary", { "btn:0": "home" }, home, 0), true, "an existing cover can be changed or cleared");
  assert.equal(offersActions("", {}, folder, 7), false);
  assert.equal(offersActions("", {}, { path: [], page: 1 }, 7), false);
  assert.equal(offersActions("", {}, home, 10), false);
});

test("save conflicts: a folder delete or restore takes its home layout and trash together", async (t) => {
  const { conflict, reapply } = await import("../src/domain/draftConflict.js");
  const work = { name: "Work", restoreId: "w", pages: [row("summary")] };
  const origin = { assignments: {}, physical: {}, home_pages: [row("summary", work)], folder_trash: [] };
  // Elsewhere: a key changed. Here: Work went to the trash.
  const latest = { ...origin, assignments: { "btn:5": "home" } };
  const mineEntry = { id: "e1", parentId: null, page: 0, slot: 1, folder: work };
  const draft = { assignments: {}, global: {}, pages: [row("summary")], trash: [mineEntry] };
  const c = conflict(origin, latest, draft);
  assert.deepEqual(c.mine, ["home", "trash"]);
  assert.deepEqual(c.linked, [["home", "trash"]]);
  // Picking either one applies both: the folder is in the trash and not in the layout.
  for (const picked of [["home"], ["trash"], ["home", "trash"]]) {
    const next = reapply(origin, latest, draft, picked);
    assert.deepEqual(next.pages, [row("summary")], String(picked));
    assert.deepEqual(next.trash, [mineEntry], String(picked));
    assert.deepEqual(next.assignments, { "btn:5": "home" });
  }
  // Picking neither keeps the latest of both: the folder stays in the layout only.
  const none = reapply(origin, latest, draft, []);
  assert.equal(none.pages, undefined);
  assert.equal(none.trash, undefined);
  // Both sides deleted it: taking mine leaves one trash entry, not two, and no folder.
  const theirsEntry = { ...mineEntry, id: "e2" };
  const alsoGone = { ...latest, home_pages: [row("summary")], folder_trash: [theirsEntry] };
  const twice = reapply(origin, alsoGone, draft, ["home"]);
  assert.deepEqual(twice.trash, [mineEntry]);
  assert.deepEqual(twice.pages, [row("summary")]);
  // A restore is linked too.
  const trashed = { ...origin, home_pages: [row("summary")], folder_trash: [mineEntry] };
  const restored = conflict(trashed, { ...trashed, assignments: { "btn:5": "home" } }, { assignments: {}, global: {}, pages: [row("summary", work)], trash: [] });
  assert.deepEqual(restored.linked, [["home", "trash"]]);
  // Deleting a trash entry for good next to an unrelated layout edit: not linked.
  const unrelated = conflict(trashed, trashed, { assignments: {}, global: {}, pages: [row("stocks")], trash: [] });
  assert.deepEqual(unrelated.mine, ["home", "trash"]);
  assert.deepEqual(unrelated.linked, []);

  // The other way: Work was deleted elsewhere. My unrelated layout edit, taken alone, would
  // put Work back while the latest trash also holds it; mine comes as a whole instead.
  const gone = { ...origin, home_pages: [row("summary")], folder_trash: [theirsEntry] };
  const myEdit = { assignments: {}, global: {}, pages: [row("stocks", work)] };
  const other = conflict(origin, gone, myEdit);
  assert.deepEqual(other.mine, ["home"]);
  assert.deepEqual(other.linked, [["home", "trash"]]);
  const whole = reapply(origin, gone, myEdit, ["home"]);
  assert.deepEqual(whole.pages, [row("stocks", work)]);
  assert.deepEqual(whole.trash, [], "Work is in the layout only");
  // My permanent delete of an old trash entry, next to Work deleted elsewhere: Work is kept
  // somewhere, not lost.
  const old = { id: "old", parentId: null, page: 0, slot: 9, folder: { name: "Old", pages: [row()] } };
  const withOld = { ...origin, folder_trash: [old] };
  const goneToo = { ...withOld, home_pages: [row("summary")], folder_trash: [old, theirsEntry] };
  const purge = { assignments: {}, global: {}, trash: [] };
  const purged = reapply(withOld, goneToo, purge, ["trash"]);
  const count = (v) => JSON.stringify(v ?? null).split('"restoreId":"w"').length - 1;
  assert.equal(count(purged.pages ?? goneToo.home_pages) + count(purged.trash ?? goneToo.folder_trash), 1, "Work exactly once");
  // Neither side moved a folder: nothing is linked.
  assert.deepEqual(conflict(origin, latest, myEdit).linked, []);

  // The dialog turns the two on and off together.
  const { createElement: h } = await import("react");
  const { act, create } = await import("react-test-renderer");
  const { createServer } = await import("vite");
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: ConflictDialog } = await vite.ssrLoadModule("/src/features/profiles/ConflictDialog.jsx");
  let sent = null;
  let ui;
  await act(async () => { ui = create(h(ConflictDialog, { clash: c, onReapply: (ids) => { sent = ids; }, onLatest() {}, onKeep() {} })); });
  const boxes = () => ui.root.findAll((n) => n.type === "input" && n.props.type === "checkbox");
  assert.deepEqual(boxes().map((b) => b.props.checked), [true, true]);
  await act(async () => { boxes()[0].props.onChange(); });
  assert.deepEqual(boxes().map((b) => b.props.checked), [false, false]);
  await act(async () => { boxes()[1].props.onChange(); });
  assert.deepEqual(boxes().map((b) => b.props.checked), [true, true]);
  const reapplyButton = ui.root.findAll((n) => n.type === "button")[0];
  await act(async () => { reapplyButton.props.onClick(); });
  assert.deepEqual([...sent].sort(), ["home", "trash"]);
  act(() => ui.unmount());
});
