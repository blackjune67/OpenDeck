import assert from "node:assert/strict";
import test from "node:test";
import { pageRemovalScope, removePage } from "../src/domain/pageManagement.js";
import { conflict, reapply } from "../src/domain/draftConflict.js";
import { restoreFolder, restorePlan } from "../src/domain/folderTrash.js";
import { blockedFolder } from "../src/domain/navigation.js";
import { withHold } from "../src/domain/pressActions.js";
import { blankPage } from "../src/domain/quickSetup.js";

const row = (...items) => Object.assign(blankPage(), items);
const folder = { name: "Dev", restoreId: "dev", pages: [row("up"), row("page:6"), row("none")] };

test("first, middle and last removals keep the next page or the previous last, without rewriting shortcuts", () => {
  const pages = folder.pages;
  for (const [index, selection] of [[0, 0], [1, 1], [2, 1]]) {
    const result = removePage({ pages, assignments: { "btn:10": "page:3" } }, [], index);
    assert.equal(result.page, selection);
    assert.deepEqual(result.change, { pages: pages.filter((_, i) => i !== index) });
  }
  assert.equal(pages.length, 3);
});

test("last pages, missing targets and legacy overlays are protected at the mutation boundary", () => {
  const data = { pages: [row(folder), row()], assignments: { "btn:9": "none" } };
  for (const [path, index] of [[[], 0], [[], -1], [[], 2], [[[0, 2]], 0]]) {
    assert.equal(removePage(data, path, index), null);
  }
  assert.ok(removePage(data, [], 1));
  assert.ok(removePage(data, [[0, 0]], 0));
  assert.equal(removePage({ pages: [row()] }, [], 0), null);
  assert.equal(removePage({ pages: [row({ pages: [row()] })] }, [[0, 0]], 0), null);
});

test("only ten empty strings skip confirmation, including when a hold has no tap", () => {
  assert.equal(pageRemovalScope(row()), null);
  assert.deepEqual(pageRemovalScope(row(withHold("", "volume_up"))), { folders: 0, buttons: 1 });
  assert.deepEqual(pageRemovalScope(row({ name: "Tools", pages: [
    row(folder, withHold("summary", "up")), row({ pages: [row()] }),
  ] }, "none")), { folders: 3, buttons: 5 });
});

test("home removal remaps quick setup and trash, including an alternate restore after save", () => {
  const entry = { id: "id", parentId: null, page: 1, slot: 5, folder };
  const trash = [entry, { ...entry, id: "other", page: 2 }, { ...entry, id: "child", parentId: "other" }];
  const pages = [row(), row(), row("summary")];
  const quickPages = [{ page: 1, name: "Dev" }, { page: 2, name: "summary" }];
  const { change } = removePage({ pages, trash, quickPages }, [], 1);
  assert.deepEqual(change.quickPages, [{ page: 1, name: "summary" }]);
  assert.equal(change.trash[1].page, 1);
  assert.equal(change.trash[2], trash[2]);
  assert.equal(restorePlan(change.pages, {}, change.trash[0]).alternate, true);
  assert.equal(restorePlan(change.pages, {}, change.trash[1]).alternate, false);
  const before = { home_pages: pages, folder_trash: trash };
  assert.deepEqual(conflict(before, before, change).linked, [["home", "trash"]]);
  assert.equal(trash[1].page, 2);
});

test("deleting a folder page leaves its siblings unchanged and still checks the last exit", () => {
  const pages = [row("stocks", folder), row("machines")];
  const assignments = { "btn:11": "none", "btn:13": "none" };
  const trash = [{ parentId: "dev", page: 2 }, { parentId: null, page: 1 }];
  assert.equal(blockedFolder(pages, assignments, {}, false), null);
  const { change } = removePage({ pages, assignments, trash, quickPages: [] }, [[0, 1]], 0);
  assert.equal(change.quickPages, undefined);
  assert.deepEqual(change.trash.map(e => e.page), [1, 1]);
  assert.deepEqual(change.pages[1], pages[1]);
  assert.equal(change.pages[0][0], "stocks");
  assert.deepEqual(blockedFolder(change.pages, assignments, {}, false), { name: "Dev", page: 1 });
});

test("deleting the parent page keeps previously trashed children restorable on home", () => {
  const child = { name: "Child", pages: [row("up")] };
  const entry = { id: "child", folder: child, parentId: "dev", page: 0, slot: 1, pageRemoved: true };
  const pages = [row("summary"), row(folder)];
  const { change } = removePage({ pages, trash: [entry] }, [], 1);
  const [saved] = change.trash;
  assert.equal(saved.parentId, null);
  assert.equal(entry.parentId, "dev");
  assert.equal(restorePlan(change.pages, {}, saved).alternate, true);
  const restored = restoreFolder(change.pages, change.trash, {}, saved, []);
  assert.deepEqual(restored.pages, [row("summary", child)]);
  const before = { home_pages: pages, folder_trash: [entry] };
  assert.deepEqual(conflict(before, before, change).linked, [["home", "trash"]]);
});

test("reapplying page deletion cannot resurrect an entry purged in another window", () => {
  const pages = [row(), row(), row("summary")];
  const entry = { id: "old", parentId: null, page: 2, slot: 1, folder };
  const before = { home_pages: pages, folder_trash: [entry] };
  const { change } = removePage({ pages, trash: [entry] }, [], 1);
  const latest = { ...before, folder_trash: [] };
  assert.deepEqual(reapply(before, latest, change, ["home"]).trash, []);
  assert.equal(reapply(before, before, change, ["home"]).trash[0].page, 1);
  const added = { ...entry, id: "local", folder: { name: "New", pages: [row()] } };
  const draft = { ...change, trash: [...change.trash, added] };
  assert.deepEqual(reapply(before, latest, draft, ["home"]).trash, [added]);
});
