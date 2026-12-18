import assert from "node:assert/strict";
import test from "node:test";
import { transferKey, transferTo } from "../src/domain/folderTransfer.js";

const app = { type: "app", name: "Demo", icon: "cached", path: "/Demo.app" };
const full = () => Array(10).fill("summary");
const folder = (name, ...pages) => ({ name, pages });
const page = (...keys) => [...keys, ...Array(10 - keys.length).fill("")];

test("move clears only the source and fills the first available slot across pages", () => {
  for (const key of [app, "machines", "play_pause", folder("Child", page(app, "up"))]) {
    const target = folder("Target", full(), page("up", "", "stocks"), page());
    const pages = [page("limits"), page(target, "", key)];
    const expected = structuredClone(pages);
    expected[1][2] = "";
    expected[1][0].pages[1][1] = key;
    assert.deepEqual(transferKey(pages, [], 1, 2, 0).pages, expected);
    assert.deepEqual(pages[1][2], key);
    assert.equal(target.pages[1][1], "");
  }
});

test("nested move and explicit duplicate preserve other pages and independent app data", () => {
  const pages = [page(folder("Parent", full(), page(app, folder("Child", page("up")))))];
  for (const duplicate of [false, true]) {
    const result = transferKey(pages, [[0, 0]], 1, 0, 1, duplicate);
    const [first, row] = result.pages[0][0].pages;
    assert.deepEqual(first, full());
    assert.deepEqual(row[0], duplicate ? app : "");
    assert.deepEqual(row[1].pages[0][1], app);
    assert.notEqual(row[1].pages[0][1], row[0]);
  }
});

test("folder copies have unique names and cannot introduce a third level", () => {
  const child = folder("Child", page(app));
  const pages = [page(child, folder("Target", page())), page(folder("Child 2", page()))];
  const copy = transferKey(pages, [], 0, 0, 1, true).pages;
  assert.deepEqual(copy[0][1].pages[0][0], { ...child, name: "Child 3" });
  assert.deepEqual(copy[0][0], child);
  assert.equal(transferKey(copy, [], 0, 1, 0).error, "home.folderDepth");
});

test("all pages full blocks both actions without editing either side or adding a page", () => {
  for (const key of [app, "machines", folder("Child", page("up"))]) {
    const pages = [page(key, folder("Target", full(), full(), full()))];
    const before = structuredClone(pages);
    for (const duplicate of [false, true]) {
      assert.deepEqual(transferKey(pages, [], 0, 0, 1, duplicate), { error: "home.folderFull" });
      assert.deepEqual(pages, before);
    }
  }
});

test("self drop, blank source and non-folder targets are ignored", () => {
  const pages = [page(folder("Target", page()), app)];
  for (const [from, to] of [[0, 0], [2, 0], [0, 1]]) {
    assert.equal(transferKey(pages, [], 0, from, to), null);
  }
});

const parent = [[0, 0]];
const nested = [...parent, [0, 1]];
const source = { path: nested, page: 0, slot: 0 };
const tree = () => [page(folder("Parent", page("up", folder("Child", page(app, "up")))),
  "", folder("Other", full(), page("up"))), page()];

test("nested keys move or duplicate to Home, parent and unrelated folders", () => {
  const pages = tree();
  for (const duplicate of [true, false]) {
    for (const [to, read] of [
      [{ path: [] }, root => root[0][3]],
      [{ path: [], page: 1 }, root => root[1][0]],
      [{ path: parent }, root => root[0][0].pages[0][2]],
      [{ path: [[0, 2]] }, root => root[0][2].pages[1][1]],
    ]) {
      const result = transferTo(pages, source, to, duplicate, { "btn:1": "summary" }).pages;
      assert.deepEqual(read(result), app);
      const original = result[0][0].pages[0][1].pages[0][0];
      assert.deepEqual(original, duplicate ? app : "");
      assert.notEqual(original, read(result));
      assert.equal(result[0][1], "");
    }
  }
  assert.deepEqual(pages, tree());
});

test("explicit page stays full even when other pages have space", () => {
  const pages = tree();
  for (const duplicate of [true, false]) {
    assert.deepEqual(transferTo(pages, source, { path: [[0, 2]], page: 0 }, duplicate),
      { error: "home.destinationFull" });
    assert.equal(transferTo(pages, source, { path: parent, page: 0, slot: 0 }, duplicate), null);
  }
  assert.deepEqual(pages, tree());
});

test("explicit drops swap Up, folders and apps across slots or pages, including full pages", () => {
  const pages = tree();
  const rows = pages[0][0].pages;
  rows.push(full());
  const from = { path: parent, page: 0, slot: 1 };
  for (const [p, i] of [[0, 0], [0, 9], [1, 3]]) {
    const to = { path: parent, page: p, slot: i };
    const result = transferTo(pages, from, to).pages[0][0].pages;
    assert.deepEqual(result[p][i], rows[0][1]);
    assert.equal(result[0][1], rows[p][i]);
    if (rows[p][i]) assert.equal(transferTo(pages, from, to, true), null);
  }
  assert.deepEqual(transferTo(pages, source, { ...source, slot: 1 }).pages[0][0].pages[0][1].pages[0],
    page("up", app));
});

test("reserved Home slots block both directions and cannot count as free space", () => {
  const pages = tree();
  pages[0].fill("stocks", 3);
  const assignments = { "btn:1": "machines", "btn:3": "limits" };
  const home = { path: [], page: 0, slot: 3 };
  const free = { ...home, slot: 1 };
  assert.equal(transferTo(pages, home, { path: parent }, false, assignments), null);
  assert.equal(transferTo(pages, source, free, false, assignments), null);
  assert.equal(transferTo(pages, { ...home, slot: 4 }, home, false, assignments), null);
  assert.equal(transferTo(pages, source, { path: [], page: 0 }, false, assignments).error, "home.destinationFull");
  assert.deepEqual(transferTo(pages, source, { path: [] }, false, assignments).pages[1][0], app);
});

test("whole-tree copies rename descendants and discard restore identities", () => {
  const pages = tree();
  pages[0][0].restoreId = "a";
  pages[0][0].pages[0][1].restoreId = "b";
  pages[1][0] = folder("Child 2", page());
  const from = { path: [], page: 0, slot: 0 };
  const copy = transferTo(pages, from, { path: [], page: 1 }, true).pages[1][1];
  assert.deepEqual(copy, folder("Parent 2", page("up", folder("Child 3", page(app, "up")))));
  assert.equal(transferTo(pages, from, { path: [[0, 2]] }).error, "home.folderDepth");
});

test("moves and copies reject the source subtree even when a root folder would fit inside itself", () => {
  const pages = tree();
  for (const duplicate of [false, true]) {
    for (const [from, path] of [
      [{ path: [], page: 0, slot: 0 }, parent],
      [{ path: [], page: 0, slot: 0 }, nested],
      [{ path: [], page: 0, slot: 2 }, [[0, 2]]],
      [{ path: parent, page: 0, slot: 1 }, nested],
    ]) {
      assert.equal(transferTo(pages, from, { path, page: 0 }, duplicate), null);
    }
  }
  assert.deepEqual(pages, tree());
});
