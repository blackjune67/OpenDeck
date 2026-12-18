import assert from "node:assert/strict";
import test from "node:test";
import { tapOf, withHold, setHold } from "../src/domain/pressActions.js";
import { blockedFolder } from "../src/domain/navigation.js";
import { swapShared } from "../src/domain/deviceEditor.js";
import { draftBase, isDirty, saveBody } from "../src/domain/profileDraft.js";
import { draftChanges } from "../src/domain/draftChanges.js";
import { conflict, reapply } from "../src/domain/draftConflict.js";
import { planSetup } from "../src/domain/quickSetup.js";
import { transferTo } from "../src/domain/folderTransfer.js";

test("holds move with shortcuts, round-trip without changing taps, and do not duplicate quick setup", () => {
  const app = { type: "app", path: "/Applications/Notes.app", name: "Notes" };
  const folder = { name: "Dev", pages: [["up"]] };
  for (const key of ["", "summary", "media_mute", "page:4", folder, app]) {
    const both = withHold(key, "volume_up");
    assert.deepEqual(withHold(both, ""), key);
    assert.equal(both.long_press, "volume_up");
    assert.deepEqual(draftChanges({ pages: [[both]] }, { home_pages: [[key]] }), []);
    assert.equal(draftChanges({ pages: [[key]] }, { home_pages: [[both]] })[0].kind, "homeHold");
  }
  const page = [[withHold("summary", "up"), ""]];
  const moved = transferTo(page, { path: [], page: 0, slot: 0 }, { path: [], page: 0, slot: 1 });
  assert.equal(tapOf(moved.pages[0][1]), "summary");
  assert.equal(moved.pages[0][1].long_press, "up");
  assert.deepEqual(planSetup(moved.pages, {}, "summary").at, [0, 1]);
  assert.deepEqual(draftChanges(moved, { home_pages: page }), []);
});

test("shared holds follow swaps and survive independent edits and conflicts", () => {
  const profile = { assignments: {}, physical: {}, long_press: { "btn:10": "up" } };
  const base = draftBase(null, profile);
  const moved = swapShared(base, 10, 12);
  assert.deepEqual(moved.holds, { "btn:12": "up" });
  assert.equal(isDirty(moved, profile), true);
  const mine = setHold(base, "btn:10", "home");
  const latest = { ...profile, assignments: { "btn:10": "volume_up" }, long_press: { "btn:10": "volume_down", "btn:13": "up" } };
  const c = conflict(profile, latest, mine);
  assert.deepEqual(c.both, ["hold:btn:10"]);
  const retry = reapply(profile, latest, mine, c.mine);
  assert.deepEqual(retry.holds, { "btn:10": "home", "btn:13": "up" });
  assert.deepEqual(retry.assignments, latest.assignments);
  assert.deepEqual(saveBody({ view: setHold(base, "btn:10", ""), profile }).long_press, {});
});

test("overriding the clock hold requires another way out, including a hold in the folder", () => {
  const page = [withHold("volume_up", "media_mute")];
  const pages = [[{ name: "Dev", pages: [page] }]];
  const assigned = { "btn:11": "none" };
  assert.equal(blockedFolder(pages, assigned, {}, false), null);
  const holds = { "btn:13": "refresh" };
  assert.deepEqual(blockedFolder(pages, assigned, {}, false, holds), { name: "Dev", page: 1 });
  assert.equal(blockedFolder(pages, assigned, {}, false, { ...holds, "btn:12": "home" }), null);
  page[0] = withHold("volume_up", "up");
  assert.equal(blockedFolder(pages, assigned, {}, false, holds), null);
  page[0] = withHold("home", "volume_up");
  assert.equal(blockedFolder(pages, assigned, {}, false, holds), null);
});
